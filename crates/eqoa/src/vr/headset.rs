//! The headset as the game's frame loop uses it (the VR Headset row, or
//! `EQOA_VR=1`), over the
//! OpenXR session (`xr`): opened with the graphics device, polled each turn
//! of the loop, and each frame begun, shown the world or the flat picture,
//! and ended. A failure is said once and ends VR; the game goes on flat.

use super::blit::{Blit, filled, fitted};
use super::eyes::Eye;
use super::hands::Hands;
use super::panel::{self, Panel};
use super::pointer::Board;
use super::xr::{self, EyeFov, XrApi, XrEnd, XrError, XrFrame, XrPanel, XrSession, XrStatus, XrSystem};
use super::Opened;
use crate::viewer::WorldTarget;
use glam::{Quat, Vec3};
use render::wgpu;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// the renderer's pipelines are made for one format, the eyes' too
const _: () = assert!(matches!((xr::EYE_FORMAT, render::TARGET_FORMAT), (wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::Rgba8Unorm)));

/// The flat picture in the headset: its width and how far ahead of the seat
/// it stands, in metres, at eye height.
const PANEL_WIDTH: f32 = 2.4;
const PANEL_AHEAD: f32 = 2.5;

/// Whether the headset draws (`showing`).
static SHOWING: AtomicBool = AtomicBool::new(false);

/// Whether the headset draws and paces the frames: between the runtime's
/// start and stop of the session.
pub fn showing() -> bool {
    SHOWING.load(Ordering::Relaxed)
}

/// Whether the headset has drawn and VR is not over (`drawn`).
static DRAWN: AtomicBool = AtomicBool::new(false);

/// Whether the headset draws, or did and is only paused: what is off for two
/// eyes stays off until VR ends (Improved Water on again took DirectX 12
/// seconds of making pipelines, each time the headset was put down).
pub fn drawn() -> bool {
    DRAWN.load(Ordering::Relaxed)
}

/// What the frame begun shows once ended.
#[derive(Default)]
enum Shown {
    #[default]
    Nothing,
    World,
    /// The world with the 2D layer before it.
    WorldAndPanel(XrPanel),
    Picture(XrPanel),
}

/// A start that dies or hangs inside the headset's runtime, where no error
/// comes back (as `gpustart`'s in the graphics driver): a file in the config
/// directory from before the runtime is loaded until the headset's first
/// picture, or VR's end some other way. One found at a start is a start that
/// got to neither: that start is on the screen alone, and the next tries the
/// headset again. One name for every window: only the first takes the
/// headset (`wanted`).
struct Marker(Option<PathBuf>);

impl Marker {
    fn file() -> Option<PathBuf> {
        crate::settings::config_dir().map(|d| d.join("vr-start.txt"))
    }

    /// None where the start before left its own, taken away now.
    fn begin(file: Option<PathBuf>) -> Option<Marker> {
        if let Some(f) = &file {
            if f.exists() {
                let _ = std::fs::remove_file(f);
                return None;
            }
            let _ = std::fs::write(f, "starting the headset");
        }
        Some(Marker(file))
    }
}

impl Drop for Marker {
    fn drop(&mut self) {
        // (a panic on the way is a start that died too)
        if let Some(f) = self.0.take()
            && !std::thread::panicking()
        {
            let _ = std::fs::remove_file(f);
        }
    }
}

pub struct Headset {
    session: XrSession,
    blit: Blit,
    /// Each eye's depth, of the eyes' size.
    depth: [wgpu::TextureView; 2],
    /// The flat frame's picture, laid into the panel and the window.
    picture: Option<wgpu::Texture>,
    frame: Option<XrFrame>,
    shown: Shown,
    /// Where the last frame's flat picture was, for the pointer.
    board: Option<Board>,
    /// View Lock on (`lock`).
    locked: bool,
    /// A failure said: VR is over at the next `poll`.
    over: bool,
    /// Until the first picture is shown.
    marker: Option<Marker>,
}

/// Whether to start with the headset: `EQOA_VR` (`given`) 1 or 0, else the
/// VR Headset row, for the first of the client's windows open alone (`place`,
/// `multibox::place`'s, from 0): there is one headset. Another says so.
fn wanted(given: Option<&str>, row: impl FnOnce() -> bool, place: impl FnOnce() -> usize) -> bool {
    match given.map(str::trim) {
        Some("1") => return true,
        Some("0") => return false,
        _ if !row() => return false,
        _ => {}
    }
    let place = place();
    if place != 0 {
        crate::say(&format!("VR: only the first game window uses the headset. This is window {}: it starts on the screen alone.", place + 1));
    }
    place == 0
}

/// Where VR is wanted (`wanted`): the headset's runtime, and the graphics device made on its
/// card, drawing in `window` too (none offscreen): Vulkan's (only it traces
/// rays, and shadow maps for two eyes are quicker on it too), DirectX 12's
/// where that fails (`EQOA_VR_API`: `vulkan` or `dx12` alone, for a test). None where it is not, or, said why, where none starts.
pub fn open(display: &winit::event_loop::OwnedDisplayHandle, window: Option<&Arc<winit::window::Window>>) -> Option<Opened> {
    if !wanted(std::env::var("EQOA_VR").ok().as_deref(), || crate::settings::client().vr_headset, crate::multibox::place) {
        return None;
    }
    // (asked for by hand, it is tried whatever came of the last)
    let by_hand = std::env::var("EQOA_VR").is_ok_and(|v| v.trim() == "1");
    let Some(marker) = Marker::begin(if by_hand { None } else { Marker::file() }) else {
        crate::say("VR: the last start with the headset stopped before its first picture: this one is on the screen alone, and the next tries the headset again.");
        return None;
    };
    let forced = std::env::var("EQOA_VR_API").ok();
    let started = tries(forced.as_deref()).and_then(|t| first_to_start(&t, |api| start(display, window, api)));
    match started {
        Ok(((mut o, what), why)) => {
            o.headset.marker = Some(marker);
            let why = if forced.is_some() { "EQOA_VR_API".to_string() } else { why };
            crate::say(&format!("VR: {what} ({why})"));
            if !o.headset.session.colours_exact() {
                crate::say("VR: the runtime takes no sRGB picture: colours may look washed out");
            }
            Some(o)
        }
        Err(why) => {
            crate::say(&format!("VR: {why} The game starts on the screen alone."));
            None
        }
    }
}

/// The APIs to start on in turn.
fn tries(forced: Option<&str>) -> Result<Vec<XrApi>, String> {
    match forced.map(str::trim) {
        None | Some("") => Ok(vec![XrApi::Vulkan, XrApi::Dx12]),
        Some("vulkan") => Ok(vec![XrApi::Vulkan]),
        Some("dx12") => Ok(vec![XrApi::Dx12]),
        Some(other) => Err(format!("EQOA_VR_API is {other:?}, not vulkan or dx12.")),
    }
}

/// The first of `tries` that `start`s, and why it is that one; else why none
/// did. What one made is let go before the next is tried; no runtime or no
/// headset is the same on any.
fn first_to_start<T>(tries: &[XrApi], mut start: impl FnMut(XrApi) -> Result<T, XrError>) -> Result<(T, String), String> {
    let mut failed = String::new();
    for &api in tries {
        match start(api) {
            Ok(t) => return Ok((t, if failed.is_empty() { "the first choice".into() } else { failed })),
            Err(e @ (XrError::NoRuntime | XrError::RuntimeLoad(_) | XrError::NoHeadset)) => return Err(e.to_string()),
            Err(e) => {
                if !failed.is_empty() {
                    failed.push(' ');
                }
                failed += &e.to_string();
            }
        }
    }
    Err(failed)
}

/// VR on `api`, and what it runs on, for the log.
fn start(display: &winit::event_loop::OwnedDisplayHandle, window: Option<&Arc<winit::window::Window>>, api: XrApi) -> Result<(Opened, String), XrError> {
    let system = XrSystem::start("EQOA", api)?;
    let desc = match window {
        Some(_) => wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display.clone())),
        None => wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
    };
    let made = system.make_graphics(desc, window.map(|w| w.clone().into()), |adapter| {
        // rays for the shadows whatever the Ray Tracing row says (`traces`),
        // and what the row's others ask, for when VR is over
        render::rt::note_adapter(adapter);
        render::rt::set_wanted(true);
        render::rt::set_gi(crate::viewer::traced_gi());
        render::rt::set_reflect(crate::viewer::traced_reflect());
        render::packed::device_descriptor(adapter)
    })?;
    if let Some(s) = &made.surface {
        let formats = s.get_capabilities(&made.adapter).formats;
        if !formats.contains(&xr::EYE_FORMAT) {
            return Err(XrError::Graphics(format!("the window doesn't take the headset's picture format, only {formats:?}")));
        }
    }
    let headset = Headset::new(system.open_session(&made.device, &made.queue, 1.0)?, &made.device);
    let (w, h) = headset.session.eye_size();
    let name = match api {
        XrApi::Vulkan => "Vulkan",
        XrApi::Dx12 => "DirectX 12",
    };
    let what = format!("{} on {}, {w}x{h} an eye, {name}, {}", system.runtime_name, made.adapter.get_info().name, if render::rt::device_has(&made.device) { "which traces rays" } else { "which traces no rays: shadow maps" });
    Ok((Opened { instance: made.instance, surface: made.surface, adapter: made.adapter, device: made.device, queue: made.queue, headset }, what))
}

/// An eye as the runtime gives it, for the game's cameras: both are in metres
/// with +X right, +Y up and -Z ahead.
fn eye(fov: EyeFov, position: Vec3, orientation: Quat) -> Eye {
    Eye { tan: [fov.left, fov.right, fov.up, fov.down], offset: position, turn: orientation }
}

impl Headset {
    fn new(session: XrSession, device: &wgpu::Device) -> Headset {
        let (w, h) = session.eye_size();
        Headset {
            blit: Blit::new(device, xr::EYE_FORMAT),
            depth: [0, 1].map(|_| render::depth_view(device, w, h)),
            picture: None,
            frame: None,
            shown: Shown::Nothing,
            board: None,
            locked: false,
            over: false,
            marker: None,
            session,
        }
    }

    /// The runtime's events, once a turn of the loop, between frames: whether
    /// the headset draws now, or None once VR is over (said): drop this.
    pub fn poll(&mut self) -> Option<bool> {
        self.end();
        let status = self.session.poll();
        for s in self.session.take_states() {
            eprintln!("VR: session {s}");
        }
        if let XrStatus::Ended(why) = &status
            && !self.over
        {
            self.over = true;
            self.marker = None;
            crate::say(&match why {
                XrEnd::Exited => "VR closed: the game goes on on the screen".to_string(),
                XrEnd::Lost => "VR: the headset or its runtime went away: the game goes on on the screen".to_string(),
                XrEnd::Failed(e) => format!("VR: {e} The game goes on on the screen."),
            });
        }
        if status == XrStatus::Running
            && let Some(c) = self.session.take_controllers()
        {
            eprintln!("VR: controllers: {c}");
        }
        let on = !self.over && status == XrStatus::Running;
        DRAWN.store(!self.over && (on || drawn()), Ordering::Relaxed);
        if SHOWING.swap(on, Ordering::Relaxed) != on && !self.over {
            crate::say(if on { "VR: the headset draws" } else { "VR: the headset is paused" });
        }
        (!self.over).then_some(on)
    }

    fn fail(&mut self, e: XrError) {
        if !std::mem::replace(&mut self.over, true) {
            crate::say(&format!("VR: {e} The game goes on on the screen."));
        }
        self.marker = None;
        SHOWING.store(false, Ordering::Relaxed);
        DRAWN.store(false, Ordering::Relaxed);
    }

    /// A frame begun, once the headset wants one (this paces the loop).
    /// `end` must follow, whatever is drawn.
    pub fn begin(&mut self) {
        self.end();
        if self.over || !showing() {
            return;
        }
        match self.session.begin_frame(self.locked) {
            Ok(f) => self.frame = Some(f),
            Err(e) => self.fail(e),
        }
    }

    /// Whether a frame is begun and not ended.
    pub fn begun(&self) -> bool {
        self.frame.is_some()
    }

    /// When the frame begun is to be shown (ns, by the runtime's clock).
    pub fn shown_at(&self) -> Option<i64> {
        self.frame.as_ref().map(|f| f.display_time_ns)
    }

    /// The frame's eyes; None where the headset would not show them.
    pub fn eyes(&self) -> Option<[Eye; 2]> {
        let f = self.frame.as_ref().filter(|f| f.should_render)?;
        Some(f.eyes.each_ref().map(|e| eye(e.fov, e.position, e.orientation)))
    }

    /// The motion controllers in the frame begun.
    pub fn hands(&self) -> Hands {
        self.frame.as_ref().map(|f| f.hands).unwrap_or_default()
    }

    /// The flat picture the last frame showed, the 2D layer's panel or the
    /// whole frame: what a hand can point at.
    pub fn board(&self) -> Option<Board> {
        self.board
    }

    /// The controllers shaken as a pad's motors are (`Gamepads::rumble`): the
    /// small one on or off, the large one's level.
    pub fn rumble(&self, act: [u8; 2], ms: i64) {
        self.shake((act[1] as f32 / 255.0).max(if act[0] != 0 { 0.35 } else { 0.0 }), ms);
    }

    pub fn shake(&self, strength: f32, ms: i64) {
        self.session.rumble(strength, ms);
    }

    /// Where the frame's eyes are drawn.
    pub fn targets(&self) -> Option<[WorldTarget<'_>; 2]> {
        let f = self.frame.as_ref()?;
        Some([0, 1].map(|k| WorldTarget { color: &f.eyes[k].view, depth: &self.depth[k], size: f.eyes[k].size, format: xr::EYE_FORMAT }))
    }

    /// Where a flat frame of `size` is drawn, for `show_picture`.
    pub fn picture(&mut self, device: &wgpu::Device, size: (u32, u32)) -> wgpu::TextureView {
        let size = wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 };
        let kept = self.picture.take().filter(|t| t.size() == size);
        let t = kept.unwrap_or_else(|| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("vr flat frame"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: xr::EYE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        });
        let view = t.create_view(&Default::default());
        self.picture = Some(t);
        view
    }

    /// The world, drawn into `targets`, shown by this frame, the 2D layer
    /// (`panel`, none with nothing on it) before it, and the left eye of both
    /// in the window (`window`, its size; none covered): all of it, or with
    /// `fill` as much as covers the window, the panel's middle in its middle.
    pub fn show_world(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, window: Option<(&wgpu::TextureView, (u32, u32))>, panel: Option<&Panel>, fill: bool) {
        let Some(f) = &self.frame else { return };
        if let Some(w) = window {
            let e = &f.eyes[0];
            let seen = eye(e.fov, e.position, e.orientation);
            let at = if fill { filled(e.size, w.1, panel::seen_at(seen.tan), device.limits().max_texture_dimension_2d) } else { fitted(e.size, w.1) };
            self.blit.lay_at(device, enc, &e.view, w.0, at);
            if let Some(p) = panel {
                p.draw_over(device, enc, w.0, at, &seen);
            }
        }
        self.shown = Shown::World;
        let Some(p) = panel else { return };
        match self.session.make_panel(panel::SIZE.0, panel::SIZE.1) {
            Ok(to) => {
                self.blit.lay_over(device, enc, &p.color, &to, (to.texture().width(), to.texture().height()), self.session.colours_exact());
                self.shown = Shown::WorldAndPanel(XrPanel { position: panel::middle(), orientation: Quat::IDENTITY, size: panel::metres(), premultiplied: true });
            }
            Err(e) => self.fail(e),
        }
    }

    /// The flat picture (`picture`) shown by this frame on a panel ahead of
    /// the player, and in the window.
    pub fn show_picture(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, window: Option<(&wgpu::TextureView, (u32, u32))>) {
        let Some(t) = &self.picture else { return };
        let (from, size) = (t.create_view(&Default::default()), (t.width(), t.height()));
        if let Some(w) = window {
            self.blit.lay(device, enc, (&from, size), w);
        }
        if !self.frame.as_ref().is_some_and(|f| f.should_render) {
            return;
        }
        match self.session.make_panel(size.0, size.1) {
            Ok(panel) => {
                self.blit.lay(device, enc, (&from, size), (&panel, (panel.texture().width(), panel.texture().height())));
                self.shown = Shown::Picture(XrPanel {
                    position: Vec3::new(0.0, 0.0, -PANEL_AHEAD),
                    orientation: Quat::IDENTITY,
                    size: (PANEL_WIDTH, PANEL_WIDTH * size.1 as f32 / size.0 as f32),
                    premultiplied: true,
                });
            }
            Err(e) => self.fail(e),
        }
    }

    /// The frame ended, if one is begun, with what it was shown; the drawing
    /// must be submitted before.
    pub fn end(&mut self) {
        let Some(frame) = self.frame.take() else { return };
        let pixels = if let Shown::Picture(_) = self.shown { self.picture.as_ref().map_or((1, 1), |t| (t.width(), t.height())) } else { panel::SIZE };
        let (world, panel) = match std::mem::take(&mut self.shown) {
            Shown::Nothing => (false, None),
            Shown::World => (true, None),
            Shown::WorldAndPanel(p) => (true, Some(p)),
            Shown::Picture(p) => (false, Some(p)),
        };
        self.board = panel.map(|p| Board { centre: p.position, size: p.size, pixels });
        let shown = world || panel.is_some();
        match self.session.end_frame(frame, world, panel) {
            Ok(()) if shown => self.marker = None,
            Ok(()) => {}
            Err(e) => self.fail(e),
        }
    }

    /// Where the player looks now made "ahead", and the head's place the
    /// seat's, from the next frame (the first frame does so by itself).
    pub fn recentre(&mut self) {
        self.session.recentre();
    }

    /// View Lock (`vr::lock`) on or off, from the next frame begun. Off, the
    /// player may have moved a long way since: where they look is ahead.
    pub fn lock(&mut self, on: bool) {
        if std::mem::replace(&mut self.locked, on) && !on {
            self.recentre();
        }
    }

    /// The game quits: the runtime asked to close the session, and empty
    /// frames given it while it does, a second at most.
    pub fn quit(mut self) {
        self.end();
        if !showing() || self.session.request_exit().is_err() {
            return;
        }
        let asked = Instant::now();
        while asked.elapsed() < Duration::from_secs(1) {
            match self.session.poll() {
                XrStatus::Ended(_) => break,
                XrStatus::Waiting => std::thread::sleep(Duration::from_millis(5)),
                XrStatus::Running => {
                    let ended = self.session.begin_frame(false).and_then(|f| self.session.end_frame(f, false, None));
                    if ended.is_err() {
                        break;
                    }
                }
            }
        }
    }
}

impl Drop for Headset {
    fn drop(&mut self) {
        // nothing copied: the device may be lost
        self.shown = Shown::Nothing;
        self.end();
        SHOWING.store(false, Ordering::Relaxed);
        DRAWN.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
#[path = "headset_tests.rs"]
mod tests;
