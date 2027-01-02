//! The viewer, on wgpu + winit: one model at a time (orbit camera) or a zone
//! (fly camera). `shot` renders the same view offscreen to a PNG.
//!
//! Models: drag to orbit, scroll to zoom, ←/→ for the previous/next model.
//! Zones: drag to look, WASD to move, Q/E down/up, Shift ×5.
//! Walking: WASD is the left stick, ←/→ orbit and ↑/↓ zoom (the right stick),
//! drag orbits too. Esc quits.

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub mod cutscene_preview;

use crate::scene::{self, Scene};
use crate::stream::{self, Streamer};
use crate::walker::{Controls, Placing, Spawn, Walker};
use esf::{Library, Ref};
use glam::Vec3;
use render::{GpuModel, Renderer, View, wgpu};
use std::collections::HashSet;
use std::sync::Arc;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, KeyCode, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

type Error = Box<dyn std::error::Error>;

/// The hour of day: `EQOA_HOUR` if set, else 10:00 (InitTimeOfDay's) moving
/// at the game's 24 hours an hour from when the viewer started.
fn hour(start: Instant) -> f32 {
    match std::env::var("EQOA_HOUR").ok().and_then(|h| h.parse::<f32>().ok()) {
        Some(h) => h,
        None => (10.0 + start.elapsed().as_secs_f32() / 150.0) % 24.0,
    }
}

/// The hour of a game: `EQOA_HOUR` if set; else the server's, as
/// `VIClient::UpdateTimeOfDay` keeps it (`Session::time_of_day`: 0x0013's
/// clock B on the local timer); else, before the server set it, `hour`'s.
pub fn game_hour(play: Option<&crate::play::Play>, start: Instant) -> f32 {
    // night over the New Year's show while the ball drops (`newyear`)
    crate::newyear::hour(play, clock_hour(play, start))
}

fn clock_hour(play: Option<&crate::play::Play>, start: Instant) -> f32 {
    // the GM's day-night entry stopped `UpdateTimeOfDay` (`adminplay`)
    if std::env::var_os("EQOA_HOUR").is_none()
        && let Some(h) = play.and_then(|p| p.frozen_hour())
    {
        return h;
    }
    if std::env::var_os("EQOA_HOUR").is_none()
        && let Some(h) = play.and_then(|p| p.session.time_of_day())
    {
        return h.0;
    }
    hour(start)
}

/// A frame's lights, fog and sky out of the time of day, for the camera at
/// `eye` in `world` (its terrain profiles and env flags), if any, under the
/// atmosphere's `weather`: its overcast (scaled by the profiles' for the
/// lights), its lightning flash, and the sky colour and Lavastorm handed back
/// to it.
pub fn lit(
    proj: glam::Mat4,
    view: glam::Mat4,
    hour_now: f32,
    eye: Option<(Vec3, &vi::world::World<vi::fpu::Ee>)>,
    mut weather: Option<&mut crate::weather::Weather>,
) -> (View, Option<crate::sky::SkyFrame>) {
    let view_proj = proj * view;
    let mut rot = view;
    rot.w_axis = glam::Vec4::W;
    use vi::fpu::{Ee, F};
    let tod = vi::tod::TimeOfDay::<Ee>::new();
    let hour = F::new(hour_now);
    let blend = eye.and_then(|(at, w)| w.grid.as_ref().map(|g| (g.profile_blend(&vi::vect::Vect3::of(at.x, at.y, at.z)), at, w)));
    let o = weather.as_deref().map_or(F::ZERO, |w| w.atm.overcast_interp());
    let k = blend.as_ref().map_or(F::ZERO, |(b, _, _)| vi::tod::overcast_weight(o, b));
    let (amb, mut sun, mut dir) = tod.lights(hour, k);
    // where the sun is, whatever a lightning flash does to its light
    let sun_at = -Vec3::from(dir.to_array());
    let outdoors = weather.as_deref().map_or(F::ONE, |w| w.outdoors.intensity);
    if let Some(flash) = weather.as_deref_mut().and_then(|w| w.lightning()) {
        (sun, dir) = tod.flash(&sun, flash, outdoors);
    }
    // Advanced Weather's strike lights the world from where it stands
    let struck = weather.as_deref().and_then(|w| w.tempest.flash_light());
    let rgb = |c: [F<Ee>; 3]| Vec3::new(c[0].0, c[1].0, c[2].0);
    let mut v = View {
        view_proj,
        camera: Some((proj, view)),
        // the camera, which the models are drawn relative to
        eye: view.inverse().w_axis.truncate(),
        sun_dir: struck.unwrap_or(Vec3::from(dir.to_array())),
        sun: rgb(sun),
        ambient: rgb(amb),
        fog: None,
        point: None,
        clear: Vec3::new(0.18, 0.2, 0.24),
        sky_view_proj: None,
        sky_fog: 0.0,
        storm_fog: 0.0,
        lights: None,
    };
    let mut sky = None;
    let mut look = None;
    let mut storm_far = None;
    if let Some((b, at, w)) = &blend {
        let at = vi::vect::Vect3::of(at.x, at.y, at.z);
        let flags = w.env_flags(&at);
        // (Improved Water has a haze of its own: `undersea`)
        let wet = flags & 0xF != 0 && !crate::undersea::drawn_in(flags);
        let fog = tod.fog(hour, o, b, if wet { flags } else { 0 }, &sun);
        let color = Vec3::new(fog.color[0].0, fog.color[1].0, fog.color[2].0);
        // the distance fog through the Extended page's Fog; inside a liquid
        // (env flags 1, 2, 4, 8) the game's own
        v.fog = if wet {
            Some((fog.near.0, fog.far.0, color))
        } else {
            crate::fog::distances(crate::settings::fog(), fog.near.0, fog.far.0).map(|(n, f)| (n, f, color))
        };
        // a server's regional weather (`weather_zones`, board entry #1550):
        // the storms' fog, never farther than the fog it replaces, its colour
        // moved to by the weather's intensity, the sun dimmed; under a roof
        // nearer fog is kept off and the far is four times, eased in and out
        // (`weather_zones::roofed`); none in a liquid (a leaf missed is none:
        // `weather_zones::in_liquid`)
        let storm = weather.as_deref().filter(|_| !crate::weather_zones::in_liquid(flags)).and_then(|w| crate::weather_zones::fog(&w.regional, hour_now).map(|f| (f, w.roof_share)));
        if let Some((f, roof)) = storm {
            let (near, far) = crate::weather_zones::roofed(f.near, f.far, roof);
            let wc = Vec3::from(f.color);
            // as much as the storm's look (`weather_zones::look`: none at its
            // faintest, all of it from a light storm): from the fog it
            // replaces (none, with the Extended page's Fog off: a fog as far
            // as the sky's) to the storm's, never farther than that one
            let (n0, f0, c0) = v.fog.unwrap_or((crate::fog::SKY_FAR, crate::fog::SKY_FAR, wc));
            // none of the clear night's violet in it, nor in the sun's light
            let veiled = |c: Vec3| Vec3::from(crate::weather_zones::veiled(c.into(), f.color, f.look));
            let c0 = veiled(c0);
            v.sun = veiled(v.sun);
            let (n1, f1) = (n0.min(near), f0.min(far));
            v.fog = Some((n0 + (n1 - n0) * f.look, f0 + (f1 - f0) * f.look, c0.lerp(wc, f.intensity)));
            // the far plane in to the storm's fog (`fog::set_storm_far`)
            storm_far = v.fog.map(|(_, fa, _)| fa);
            // and measured from the eye, per fragment, as much as its look
            // (`View::storm_fog`)
            v.storm_fog = f.look;
            v.sun *= 1.0 - 0.8 * f.intensity;
            // the sky into the storm too: its horizon is not the world's,
            // past the far plane, and the distance fog leaves it be
            v.sky_fog = f.sky;
        }
        // Advanced Weather's air stops at a liquid's surface
        if let Some(w) = weather.as_deref_mut() {
            w.tempest.under = crate::weather_zones::in_liquid(flags);
        }
        let mut c = tod.sky(hour, o, b);
        // the sky (the dome's colour and the clear) toward the storm's by its
        // sand and whiteout
        if let Some((f, _)) = storm {
            let own = crate::weather_zones::veiled(c.map(|v| v as f32), f.color, f.look);
            for i in 0..3 {
                c[i] = (own[i] + (f.color[i] * 255.0 - own[i]) * f.sky).round().clamp(0.0, 255.0) as u8;
            }
        }
        v.clear = Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0;
        // in a storm, past the far plane its fog pulled in (a wall left out)
        // is fog, not sky: the clear is the fog's colour (the dome, drawn over
        // it, is all fog low: `render::storm_sky_share`)
        if let (Some((f, _)), Some((_, _, fc))) = (storm, v.fog) {
            v.clear = v.clear.lerp(fc, f.look);
        }
        // the sky through a far plane of its own: the world's is the fog's
        v.sky_view_proj = Some(crate::fog::with_far(proj, crate::fog::SKY_FAR) * rot);
        if let Some(wx) = weather {
            wx.sky_colour(c, vi::tod::lavastorm_weight(b));
            let a = &wx.atm;
            sky = Some(crate::sky::SkyFrame {
                plane: a.p618,
                lights: a.p618 == 0 && a.overcast != 0,
                storm: storm.map_or(0.0, |(f, _)| f.sky),
                rot: vi::atmosphere::SkyRotations { sun: a.sky_rot, corona: a.corona_rot, moon: a.moon_rot },
                pals: (0..5).map(|k| a.pals.get(&k).cloned().unwrap_or_default()).collect(),
            });
        }
        // Improved Sky (`render::skyglow`): the hour's sky colour shaded
        // across the dome, under the plane of sky with a sun and moon; its
        // halos and bands as clear as the overcast and a storm overhead leave
        look = crate::sky::improved().filter(|_| sky.as_ref().is_some_and(|s| s.plane == 0)).map(|strength| render::skyglow::SkyLook {
            sky: v.clear,
            to_sun: sun_at.normalize_or(Vec3::NEG_Y),
            sun: v.sun,
            strength,
            clear: (1.0 - k.0.clamp(0.0, 1.0)) * (1.0 - storm.map_or(0.0, |(f, _)| f.sky.clamp(0.0, 1.0))),
            band: 1.0,
        });
    }
    crate::fog::set_storm_far(storm_far);
    render::skyglow::set_look(look);
    (v, sky)
}

/// What is on screen.
pub enum Source {
    /// The models listed and the one shown, in a server's body tint when
    /// given one (`npctint`: `eqoa shot ... tint=RRGGBBAA`).
    Models { list: Vec<(i32, Ref)>, index: usize, tint: Option<crate::npctint::Tint> },
    Zone { file: usize, zone: esf::NodeId, index: usize },
    /// A zone with the character in it, walking: at `spawn` when a server
    /// gave the place.
    Walk { file: usize, index: usize, character: Ref, spawn: Option<Spawn> },
}

/// The human (model ids by race; the wire value is the DictID).
pub const HUMAN: i32 = 0x70D898C6;

impl Source {
    pub fn scene(&self, lib: &Library) -> Scene {
        match self {
            // the model as the library's view has it now (`era`: F9 turns a
            // listed model to the 2002 disc's record of its DictID), built
            // whole in that view
            Source::Models { list, index, tint } => {
                let (id, r) = list[*index];
                let mut m = lib.with_view(lib.view_for(id), || lib.build_model(lib.lookup(id).unwrap_or(r))).unwrap_or_default();
                if let Some(t) = tint {
                    crate::npctint::apply(&mut m, *t);
                }
                // `EQOA_PROP_POSE=<arm radians>,<rolled>[,<dye 1>,<dye 2>]`: a pet
                // prop's parts posed (`petart::posed`), and dyed in its two
                // areas (`petart::dye`, RRGGBBAA; the catapult's)
                if let Ok(v) = std::env::var("EQOA_PROP_POSE") {
                    let w: Vec<&str> = v.split(',').map(str::trim).collect();
                    let num = |i: usize| w.get(i).and_then(|t| t.parse::<f32>().ok()).unwrap_or(0.0);
                    let hex = |i: usize| w.get(i).and_then(|t| u32::from_str_radix(t, 16).ok()).unwrap_or(0);
                    crate::petart::dye(&mut m, [hex(2), hex(3)], crate::petart::CATAPULT_IRON);
                    crate::petart::posed(&mut m, num(1), num(0));
                }
                scene::model(id, m)
            }
            Source::Zone { file, zone, index } => scene::zone(lib, *file, *zone, *index),
            // Only for the spawn point: a walk's zones are streamed. (A world
            // left on the disc must have this zone in already.)
            Source::Walk { file, index, .. } => match lib.zone(*file, *index) {
                Some((zf, z)) => scene::zone(lib, zf, z, *index),
                None => scene::zones(lib, *file, &[], &format!("zone {index} (not in)"), false),
            },
        }
    }

    /// For a walk: the character in the middle of the zone, on the game's own
    /// collision world (a world left on the disc has the zones round the
    /// spawn read first, `stream::fill`; one read whole has every zone), and
    /// a streamer for the zones to read and draw.
    pub fn walker(&self, lib: &mut Library, s: &Scene) -> Option<(Walker, esf::Model, Streamer)> {
        let Source::Walk { file, character, spawn: given, .. } = self else { return None };
        // `EQOA_SPAWN=x,z[,heading[,y]]` (in a page, `?spawn=`) picks the
        // spot; else the server's place, else near the middle. With a height
        // the character stands there as `Respawn` places it (on the floor
        // within 3 of it, not the first floor a probe from above meets:
        // Neriak's plaza is under a roof).
        let c = (s.bounds.0 + s.bounds.1) * 0.5;
        #[cfg(target_arch = "wasm32")]
        let spawn = crate::web::page_value("spawn");
        #[cfg(not(target_arch = "wasm32"))]
        let spawn = std::env::var("EQOA_SPAWN").ok();
        let spawn: Vec<f32> = spawn.map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect()).unwrap_or_default();
        let spawn = match (spawn.as_slice(), given) {
            ([x, z], _) => Spawn::ground(*x, *z, 0.0),
            ([x, z, h], _) => Spawn::ground(*x, *z, *h),
            ([x, z, h, y, ..], _) => Spawn { pos: [*x, *y, *z], heading: *h, placing: Placing::Respawn },
            (_, Some(at)) => *at,
            _ => Spawn::ground(c.x - 40.0, c.z + 40.0, 0.0),
        };
        let [x, _, z] = spawn.pos;
        let mut source = stream::source_for(lib, *file);
        let mut pending = Vec::new();
        if let Some(src) = source.as_mut() {
            let t = Instant::now();
            pending = stream::fill(lib, *file, x, z, src.as_mut());
            eprintln!("zones round the spawn read in {:.2?}{}", t.elapsed(), if pending.is_empty() { String::new() } else { format!(", {} still coming", pending.len()) });
        }
        let t = Instant::now();
        let world = vi::world::World::load(lib, *file)?;
        eprintln!(
            "collision world: {} zones ({} in), {} buffers, {} actors, in {:.2?}",
            world.zones.len(),
            world.loaded.iter().filter(|&&l| l).count(),
            world.buffers.len(),
            world.actors.len(),
            t.elapsed()
        );
        let mut w = Walker::arrive(world, spawn);
        w.set_character(lib, *character);
        Some((w, lib.build_model(*character)?, Streamer::new(*file, source, pending)))
    }

    pub fn camera(&self, bounds: (Vec3, Vec3)) -> Camera {
        match self {
            Source::Models { .. } => Camera::Orbit { yaw: 0.6, pitch: 0.3, zoom: 1.0 },
            // Above the middle of the zone, looking down across it.
            Source::Zone { .. } | Source::Walk { .. } => {
                let c = (bounds.0 + bounds.1) * 0.5;
                Camera::Fly { pos: Vec3::new(c.x, bounds.1.y + 150.0, bounds.0.z - 100.0), yaw: 0.0, pitch: -0.5 }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Camera {
    Orbit { yaw: f32, pitch: f32, zoom: f32 },
    Fly { pos: Vec3, yaw: f32, pitch: f32 },
}

/// An edit box's Enter in the game's codes, as `VIKeyboard` makes it: 13
/// (done, or a new line in a box of lines: a mail's body, a petition's), and
/// with Shift 4, done in every box (`editbox`), which the box's legend says
/// ("Shift+Enter = End"; a GM's petition 1626). Tab is done too.
fn enter_key(shift: bool) -> i32 {
    if shift { 4 } else { 13 }
}

fn direction(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos())
}

impl Camera {
    /// Y is up (checked by eye on the human model, 0x70D898C6).
    pub fn view(&self, bounds: (Vec3, Vec3), aspect: f32) -> View {
        let fov = 45f32.to_radians();
        let (eye, target, near, far) = match *self {
            Camera::Orbit { yaw, pitch, zoom } => {
                let center = (bounds.0 + bounds.1) * 0.5;
                let radius = ((bounds.1 - bounds.0).length() * 0.5).max(0.01);
                let dist = radius * 2.6 * zoom;
                (center + direction(yaw, pitch) * dist, center, dist * 0.01, dist * 10.0)
            }
            Camera::Fly { pos, yaw, pitch } => (pos, pos + direction(yaw, pitch), 0.5, 6000.0),
        };
        let proj = glam::camera::rh::proj::directx::perspective(fov, aspect, near, far);
        lit(proj, glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y), hour(Instant::now()), None, None).0
    }

    fn drag(&mut self, dx: f32, dy: f32) {
        match self {
            Camera::Orbit { yaw, pitch, .. } => {
                *yaw -= dx * 0.01;
                *pitch = (*pitch - dy * 0.01).clamp(-1.5, 1.5);
            }
            Camera::Fly { yaw, pitch, .. } => {
                *yaw -= dx * 0.005;
                *pitch = (*pitch - dy * 0.005).clamp(-1.5, 1.5);
            }
        }
    }
}

fn upload(renderer: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue, lib: &Library, s: &Scene) -> Vec<GpuModel> {
    let textures = render::library_textures(lib);
    s.parts
        .iter()
        .zip(&s.statics)
        .zip(&s.baked)
        .map(|(((m, mats), st), &baked)| {
            let mut gm = renderer.upload(device, queue, m, mats, &textures);
            renderer.set_static_lights(queue, &gm, st);
            gm.baked = baked;
            gm
        })
        .collect()
}

/// A world change in a playshot: the world file replaced, and a walker and
/// streamer for it at the arrival.
fn change_world(lib: &mut Library, file: &str, at: Spawn) -> Result<(Walker, Streamer), Error> {
    let o = stream::open_world(file, at.pos[0], at.pos[2]).borrow_mut().take().ok_or("the world is not read yet")??;
    for (zi, b) in stream::put_world(lib, 0, file, o) {
        stream::install(lib, 0, zi, b)?;
    }
    let index = vi::world::World::<vi::fpu::Ee>::zone_at(lib.file(0), at.pos[0], at.pos[2]).ok_or("no zone at the arrival")?;
    stream::load_zone_now(lib, 0, index)?;
    let character = lib.lookup(HUMAN).ok_or("no human model")?;
    let src = Source::Walk { file: 0, index, character, spawn: Some(at) };
    let s = src.scene(lib);
    let (w, _, st) = src.walker(lib, &s).ok_or("no walker")?;
    Ok((w, st))
}

/// The font name plates use (`VICSprite::FontResourceID`, "Arial"), if a
/// loaded file has it.
pub(crate) fn arial(lib: &Library) -> Option<esf::font::Font> {
    let id = vi::hsprite::hash_ref_id("Arial");
    if let Some(r) = lib.lookup(id)
        && lib.file(r.file).node(r.node).ty == 0x7000
    {
        return esf::font::read(lib.file(r.file), r.node);
    }
    lib.files.iter().find_map(|(_, c)| {
        (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(c, i).filter(|f| f.id == id))
    })
}

fn report(renderer: &Renderer) {
    if !renderer.missing_textures.is_empty() {
        eprintln!("{} texture DictIDs resolve to nothing in the loaded files", renderer.missing_textures.len());
    }
}

/// `EQOA_GPU_REPORT`: what the renderer keeps on the GPU (its textures,
/// a pack's among them, the particles' and strips' buffers) and, where the
/// backend keeps one (Vulkan, DX12), the device's own allocator's count.
pub fn gpu_report(renderer: &Renderer, device: &wgpu::Device) -> String {
    let mb = |b: u64| b as f64 / (1 << 20) as f64;
    let (n, bytes, pn, pbytes) = renderer.texture_memory();
    let mut s = format!("gpu: {n} textures {:.1} MB (a pack's larger: {pn}, {:.1} MB), billboard buffers {:.1} MB", mb(bytes), mb(pbytes), mb(renderer.billboard_memory()));
    if let Some(r) = device.generate_allocator_report() {
        s += &format!(", device allocated {:.1} MB reserved {:.1} MB in {} blocks", mb(r.total_allocated_bytes), mb(r.total_reserved_bytes), r.blocks.len());
    }
    s
}

/// A scripted walk for `shot`: hold `controls` for `ms` of game time.
#[derive(Clone, Copy, Debug)]
pub struct Script {
    pub ms: i64,
    pub controls: Controls,
}

/// Renders one view to a PNG, with no window.
pub fn shot(
    lib: &mut Library,
    source: &Source,
    cam: Option<Camera>,
    script: Option<Script>,
    (w, h): (u32, u32),
    out: &str,
) -> Result<(), Error> {
    shot_with(lib, source, cam, script, (w, h), out, None)
}

/// `shot`, playing on a server: the script's time passes in REAL time,
/// 16 ms a frame, with the session pumped every frame.
pub fn shot_with(
    lib: &mut Library,
    source: &Source,
    cam: Option<Camera>,
    script: Option<Script>,
    (w, h): (u32, u32),
    out: &str,
    mut play: Option<crate::play::Play>,
) -> Result<(), Error> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    // `WGPU_POWER_PREF` (`high`: a laptop's gaming card) chooses, as in a game window
    let power_preference = wgpu::PowerPreference::from_env().unwrap_or_default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference, ..Default::default() }))?;
    // a device that traces rays while Ray Tracing is on (`render::rt`)
    render::rt::note_adapter(&adapter);
    render::rt::set_wanted(crate::settings::client().ray_tracing);
    // the look test (`EQOA_LOOK`), before the device: it asks for more
    let look = look_from_env();
    render::rt::set_look(look.map(|l| l.1));
    // and Traced Light (`EQOA_GI`), before the device too, Torches Only as
    // the spawn's place has it (`darkzones`)
    let gi = gi_from_env(shot_place(lib, source));
    render::rt::set_gi(gi.map(|g| g.1).or_else(traced_gi));
    render::rt::set_reflect(traced_reflect());
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter)))?;
    let mut renderer = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    configure_world_renderer(&mut renderer, &device, &adapter);
    renderer.scroll_time = Some(script.as_ref().map_or(0, |s| s.ms) as f32 / 1000.0);
    // the options' Texture Packs and Dump Textures (kept only under
    // `$EQOA_CONFIG` for a shot), before a texture is made, every stand-in
    // read as it is asked for (a shot's one frame waits for its textures)
    crate::texpack::sync_now();
    crate::letters::sync_now();
    if let Some(f) = arial(lib) {
        renderer.set_font(&device, &queue, &f);
        if let Some(t) = renderer.text.as_mut() {
            crate::letters::follow_plates(t, &f);
        }
    }
    if let Some(p) = play.as_mut() {
        p.attach_ui(&mut renderer, &device, &queue, render::TARGET_FORMAT, lib);
    }
    let s = source.scene(lib);
    let walking = matches!(source, Source::Walk { .. });
    let mut gpu = if walking { Vec::new() } else { upload(&mut renderer, &device, &queue, lib, &s) };
    let mut streamed = None;
    let mut batches: Vec<render::billboard::Batch> = Vec::new();
    let mut billboard_view: Option<(glam::Mat4, glam::Mat4)> = None;
    let mut sky_billboards: Option<(glam::Mat4, glam::Mat4, Vec<render::billboard::Batch>)> = None;
    // the effect volumes round the walk (`fx.rs`), and the radial flora
    // (`flora.rs`), grown at the shot's camera
    let mut fx: Option<crate::fx::Fx> = None;
    let mut flora: Option<crate::flora::Flora> = None;
    let cam = cam.unwrap_or_else(|| source.camera(s.bounds));
    let aspect = w as f32 / h as f32;
    let mut view = cam.view(s.bounds, aspect);
    if let Some((mut walker, body, mut streamer)) = source.walker(lib, &s) {
        // a race's body jumping as on a server with jumps (`EQOA_JUMP`): the
        // fall and the landing the race table gives it
        if std::env::var_os("EQOA_JUMP").is_some()
            && let Some(cs) = walker.sprite.as_mut()
        {
            crate::raceemote::grant_air(lib, cs, &mut walker.anims, shot_body(), true, true);
        }
        // a race's body swimming as on a server with races of its own
        // (`EQOA_SWIM`): the human's swim on a body with none of its own
        // (`raceemote::put_swim`), but the pixie's and the fairy's
        // (`SWIM_NONE`), whatever the race table says of the body (a shot has
        // no race options to map another body of a race to its own)
        if std::env::var_os("EQOA_SWIM").is_some()
            && !crate::raceemote::SWIM_NONE.contains(&shot_body())
            && let Some(cs) = walker.sprite.as_mut()
        {
            crate::raceemote::put_swim(lib, cs, &mut walker.anims, [crate::raceemote::Pose::Human; 2]);
        }
        // 60 frames a second of game time, the controls held throughout.
        let script = script.unwrap_or(Script { ms: 0, controls: Controls::default() });
        let mut t = 0;
        let mut point = None;
        let say = std::env::var("EQOA_SAY").ok();
        let tab = std::env::var_os("EQOA_TAB").is_some();
        let mut parts = crate::particles::Particles::new(&walker.scene, 0);
        let mut held_fx: Option<crate::particles::Held> = None;
        // the last frame's spell bolts and weapon trails, drawn by the shot
        let mut shot_bolts: Vec<render::billboard::Strips> = Vec::new();
        // and Dynamic Lighting's lights of the moment, held through the
        // walk's frames as the window's frames hold them (`lights::Moment`)
        let mut moment_lights: Vec<(u64, render::PointLight)> = Vec::new();
        let mut shot_trails: Vec<render::billboard::Strips> = Vec::new();
        fx = crate::fx::enabled().then(crate::fx::Fx::new);
        // `EQOA_SPELL=n`: SPELLFX's n-th effect, cast by the character at a
        // stand-in 6 ahead of it at EQOA_AT (offline, no server).
        let mut trial = std::env::var("EQOA_SPELL").ok().and_then(|v| v.parse::<usize>().ok()).filter(|_| play.is_none()).map(|n| {
            // and ITEM.ESF, where the hands' projectiles are
            for f in ["SPELLFX.CSF", "FX.CSF", "ITEM.ESF"] {
                if lib.files.iter().all(|(name, _)| name != f)
                    && let Ok(b) = crate::disc(None).and_then(|mut d| Ok(d.read(f)?))
                    && let Ok(c) = esf::Container::open(b)
                {
                    lib.add(f, c);
                }
            }
            (crate::spells::Spells::load(lib, 0), n, vi::csprite::Rand(1))
        });
        // `EQOA_RANGED=7` (a bow), `9` (a crossbow) or `10:<DictID>` (that
        // item thrown): the trial's caster holds it in its second hand and
        // nothing in its first, as a bow is worn, so a ranged swing's
        // projectile flies (`spells::hand_projectiles`)
        let ranged: Option<(i32, u32)> = std::env::var("EQOA_RANGED").ok().and_then(|v| {
            let (ty, id) = v.split_once(':').unwrap_or((&v, "0"));
            let id = id.strip_prefix("0x").map_or_else(|| id.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
            Some((ty.parse().ok()?, id))
        });
        let mut weather = crate::weather::Weather::new(lib, 0);
        // `EQOA_AT=ms`: when the target (and then Q, attack) steps happen.
        let at: i64 = std::env::var("EQOA_AT").ok().and_then(|v| v.parse().ok()).map_or(2000, |v: i64| v / 16 * 16);
        let attack = std::env::var_os("EQOA_ATTACK").is_some();
        let trace_walk: Option<i64> = std::env::var("EQOA_TRACE_WALK").ok().and_then(|v| v.parse::<i64>().ok()).map(|v| (v / 16 * 16).max(16));
        // `EQOA_JUMP=<ms>[;<ms>...]`: the jump key then (`Walker::ask_jump`); with
        // no server, as though one had offered it and the walk stood
        let jump_at: Vec<i64> = std::env::var("EQOA_JUMP").map(|s| s.split(';').filter_map(|ms| ms.trim().parse().ok()).collect()).unwrap_or_default();
        let walk = walk_script();
        // `EQOA_FIRST_PERSON`: the walk seen in first person (P's
        // `InitCameraStyle` from the orbit), as a player sees it so
        if std::env::var_os("EQOA_FIRST_PERSON").is_some() {
            crate::camstyle::cycle(&mut walker.cam, false, None, &mut walker.scene);
        }
        // `EQOA_FRAME_MS=n`: frames of n ms instead of 16 (a display's rate:
        // 6 is about 165 a second, 33 the console's 30)
        let frame_ms: i64 = std::env::var("EQOA_FRAME_MS").ok().and_then(|v| v.parse().ok()).filter(|&v: &i64| v > 0).unwrap_or(16);
        // the game's frames among them (`frames.rs`), and how many since `at`
        let mut frames = crate::frames::Frames::default();
        let mut game_frames = 0usize;
        let mut hud_drawn = false;
        // Extended's Footprints, each frame's (`footprints`)
        let mut footprints = crate::footprints::Footprints::default();
        // `EQOA_PAD`: a pad by script, through the game's pad path;
        // `EQOA_MOUSE`: the mouse's, through the window's
        let pad_script = crate::input::Script::from_env();
        let mut console = crate::input::Console::new();
        let mut pad_edge = crate::binds::PadEdge::default();
        let mut one_axis = crate::input::OneAxis::default();
        let mut run_hold = crate::input::RunHold::default();
        let mouse_script = crate::mouse::script();
        let mut mouse = crate::mouse::Mouse::default();
        let mut last_view: Option<glam::Mat4> = None;
        // `EQOA_TOUCH=1` and `EQOA_TOUCHES`: the touch screen's pad
        let touch_script = crate::touch::script();
        let mut touch = crate::touch::TouchPad::new(touch_first());
        while t < script.ms {
            t += frame_ms;
            let game_frame = frames.due(t as f64);
            let controls = match &walk {
                Some(segs) => segs.iter().find(|s| t <= s.1).map_or(Controls::default(), |s| s.0),
                None => script.controls,
            };
            let mut sticks = controls.axes();
            // `EQOA_MAP=ms`: the map opened then (M)
            if let Some(p) = play.as_mut()
                && std::env::var("EQOA_MAP").ok().and_then(|v| v.parse::<i64>().ok()).is_some_and(|ms| ms / 16 * 16 == t)
            {
                p.map.show();
            }
            touch.window = play.as_ref().is_some_and(|p| p.window_up() || p.map.open);
            touch.opts = crate::settings::touch_options((w, h));
            touch.set_edit(crate::touch::editing() && play.is_some() && !touch.window);
            for (_, id, phase, at) in touch_script.iter().filter(|e| e.0 == t) {
                if play.as_mut().is_some_and(|p| p.map.touch_button(*id, *phase, *at, (w, h))) {
                    continue;
                }
                touch.touch(*id, *phase, *at, Instant::now(), (w, h));
                touch.save_if_requested(crate::settings::keep_touch_options);
            }
            // `EQOA_TAP=<name>@<ms>`: a tap where that creature is drawn
            if let Ok(spec) = std::env::var("EQOA_TAP")
                && let Some((name, ms)) = spec.rsplit_once('@')
                && ms.parse::<i64>().is_ok_and(|ms| ms / 16 * 16 == t)
                && let (Some(p), Some(vp)) = (play.as_ref(), last_view)
                && let Some((x, y)) = p.screen_of(name, (w, h), vp)
            {
                eprintln!("tap {name} at ({x:.0}, {y:.0})");
                touch.touch(99, crate::touch::Phase::Started, [x as f32, y as f32], Instant::now(), (w, h));
                touch.touch(99, crate::touch::Phase::Ended, [x as f32, y as f32], Instant::now(), (w, h));
            }
            if pad_script.is_some() || touch.used {
                let dead = play.as_ref().is_some_and(|p| p.is_dead());
                let mut report = pad_script.as_ref().map_or_else(Default::default, |s| s.at(t));
                // the script stands for a controller: the player's own
                // buttons (`binds`), and a capture's, as the window's
                let capturing = play.as_ref().is_some_and(|p| p.capturing().is_some());
                if let Some(p) = play.as_mut() {
                    p.hud_pad(&mut report, (w, h), t, capturing);
                }
                let window = play.as_ref().is_some_and(|p| p.window_up() && !p.map.open);
                let f = crate::settings::with_hand_binds(|b| pad_edge.frame(report.buttons, capturing, window, b));
                let menus = play.as_ref().is_some_and(|p| matches!(p.mode, 0 | 38) && !p.map.open);
                report.buttons = one_axis.frame(f.fields, menus);
                if let (Some(i), Some(p)) = (f.took, play.as_mut()) {
                    eprintln!("pad: button {} taken by the Controls page", crate::binds::BUTTONS[i as usize].0);
                    p.capture_button(i);
                }
                // a button on a row of the client's keys: a window's (`App::pad_rows`)
                for (row, down) in f.rows {
                    eprintln!("pad: {}'s button {} (a window's key; not in a playshot)", crate::binds::ROWS[row].id, if down { "down" } else { "up" });
                }
                report.merge(&touch.report());
                // dead, the pad still reaches a loot roll's strips (`Play::pad_frozen`)
                let frozen = play.as_ref().is_some_and(|p| p.pad_frozen());
                let keys = console.poll(report, true, false, frozen);
                if let Some(p) = play.as_mut() {
                    p.pad_mode(console.mode());
                    p.fishing_pad(console.sticks());
                    p.dyepick_pad(console.sticks());
                    for (k, down) in keys {
                        eprintln!("pad key {k} {}", if down { "down" } else { "up" });
                        p.set_key(k, down, &mut walker, aspect);
                    }
                }
                if !dead {
                    for (a, p) in sticks.iter_mut().zip(console.sticks()) {
                        if p * p > *a * *a {
                            *a = p;
                        }
                    }
                }
            }
            touch.holds = play.as_ref().is_some_and(|p| p.map.open || p.wants_holds());
            for at in touch.take_holds(Instant::now()) {
                if let Some(p) = play.as_mut().filter(|p| p.map.open) {
                    eprintln!("touch long press at ({:.0}, {:.0}): {}", at[0], at[1], p.map.long_press(at));
                } else if let Some(p) = play.as_mut() {
                    // a bar's ability: its auto turned (`autocast`); else the
                    // tap it would have been
                    let on_bar = p.hud_hold(at, (w, h));
                    eprintln!("touch long press at ({:.0}, {:.0}): {}", at[0], at[1], if on_bar { "auto turned" } else { "a tap" });
                    if !on_bar && let Some(vp) = last_view {
                        let c = crate::mouse::Click::Target(at[0] as f64, at[1] as f64);
                        if !p.point(c, (w, h), true) {
                            let id = p.creature_at(c.at(), (w, h), vp);
                            p.click(id, false);
                        }
                    }
                }
            }
            for c in touch.take_clicks() {
                if let (Some(p), Some(vp)) = (play.as_mut(), last_view) {
                    let mode = p.mode;
                    if p.point(c, (w, h), true) {
                        eprintln!("touch tap: {c:?} on a window (mode {mode})");
                        continue;
                    }
                    let id = p.creature_at_for(c.at(), (w, h), vp, !matches!(c, crate::mouse::Click::Target(..)));
                    eprintln!("touch tap: {c:?} on {id:?}");
                    p.click(id, !matches!(c, crate::mouse::Click::Target(..)));
                }
            }
            for (_, step) in mouse_script.iter().filter(|s| s.0 == t) {
                // `ctrl down|up`: Ctrl held or let go, as the window's modifiers
                // say it (the map's: a GM's click then travels)
                if let Some(how) = step.strip_prefix("ctrl ") {
                    if let Some(p) = play.as_mut() {
                        p.map.ctrl = how.trim() == "down";
                        eprintln!("mouse {step}: the map's Ctrl {}", if p.map.ctrl { "held" } else { "let go" });
                    }
                    continue;
                }
                // `hud press X Y`, `hud move X Y`, `hud release`: Move HUD's
                // press, drag and let go at window pixels (`hudlayout`), as
                // the window's left button gives them
                if let (Some(rest), Some(p)) = (step.strip_prefix("hud "), play.as_mut()) {
                    let words: Vec<&str> = rest.split_whitespace().collect();
                    let at = || Some([words.get(1)?.parse::<f32>().ok()?, words.get(2)?.parse::<f32>().ok()?]);
                    let took = match (words.first().copied(), at()) {
                        (Some("press"), Some(a)) => p.hud_press(a, (w, h)),
                        (Some("move"), Some(a)) => p.hud_drag(a, (w, h)),
                        (Some("release"), _) => p.hud_release(),
                        _ => false,
                    };
                    eprintln!("mouse {step}: Move HUD's {}", if took { "(taken)" } else { "(not taken)" });
                    continue;
                }
                // `eqoa press|move|release X Y`: the left button on the EQOA
                // button and its panel (`eqoamenu`), as the window gives it
                if let (Some(rest), Some(p)) = (step.strip_prefix("eqoa "), play.as_mut()) {
                    let words: Vec<&str> = rest.split_whitespace().collect();
                    let num = |i: usize| words.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                    let at = [num(1), num(2)];
                    p.pointer = Some((at[0].into(), at[1].into()));
                    let took = words[0] != "move" && p.eqoa_mouse(false, words[0] == "press", at, (w, h));
                    eprintln!("mouse {step}: the EQOA button's {}", if took { "(taken)" } else { "(not taken)" });
                    continue;
                }
                // `click @<name>`: at the creature called that, where it is drawn
                let mut step = step.clone();
                // `linkclick [k]`: at the newest item link the chat box drew, or
                // the `k`th before it (`itemlink`)
                if let Some(k) = step.trim().strip_prefix("linkclick").map(|k| k.trim().parse::<usize>().unwrap_or(0)) {
                    match play.as_ref().and_then(|p| p.link_on_screen((w, h), k)) {
                        Some((x, y)) => step = format!("click {x:.0} {y:.0}"),
                        None => eprintln!("mouse {step}: no link drawn"),
                    }
                }
                if let Some((verb, name)) = step.split_once(" @")
                    && let (Some(p), Some(vp)) = (play.as_ref(), last_view)
                {
                    match p.screen_of(name, (w, h), vp) {
                        Some((x, y)) => step = format!("{verb} {x:.0} {y:.0}"),
                        None => eprintln!("mouse {step}: not on screen"),
                    }
                }
                // the wheel over the minimap: its zoom, as the window's (`mini_wheel`)
                let at = [mouse.cursor.0 as f32, mouse.cursor.1 as f32];
                if let (Some(n), Some(p)) = (step.strip_prefix("wheel ").and_then(|n| n.trim().parse::<f32>().ok()), play.as_mut())
                    && p.map.mini_contains(at)
                {
                    p.map.mini_wheel(n);
                    eprintln!("mouse {step}: the minimap's zoom, {} units a frame pixel", p.map.mini.scale);
                    continue;
                }
                // a click and the wheel go to the chat box first, as the window's
                // own do (`chat_button`, `MouseWheel`): a click on an item link
                // opens it (`itemlink`), the wheel steps the history it holds
                if let Some(p) = play.as_mut() {
                    let words: Vec<&str> = step.split_whitespace().collect();
                    let num = |i: usize| words.get(i).and_then(|v| v.parse::<f64>().ok());
                    match (words.first().copied(), num(1), num(2)) {
                        (Some("click"), Some(x), Some(y)) if p.chat_press((x, y), (w, h), true) => match p.chat_release() {
                            crate::chat::Let::Click(..) | crate::chat::Let::NotHeld => {}
                            got => {
                                eprintln!("mouse {step}: the chat box's ({got:?}; a link opened, or a selection)");
                                continue;
                            }
                        },
                        (Some("wheel"), Some(n), _) if p.chat_wheel(mouse.cursor, (w, h), n as f32) => {
                            eprintln!("mouse {step}: the chat box's history");
                            continue;
                        }
                        (Some("wheel"), Some(n), _) if p.roll_wheel(mouse.cursor, (w, h), n as f32) => {
                            eprintln!("mouse {step}: the loot rolls' strips");
                            continue;
                        }
                        _ => {}
                    }
                }
                let click = mouse.play(&step, (w, h), Instant::now());
                // the map up: the script's cursor is its pointer too (a hover's tooltip)
                if let Some(p) = play.as_mut().filter(|p| p.map.open) {
                    p.map.mouse_moved([mouse.cursor.0 as f32, mouse.cursor.1 as f32]);
                }
                if let (Some(c), Some(p), Some(vp)) = (click, play.as_mut(), last_view) {
                    let mode = p.mode;
                    if p.point(c, (w, h), false) {
                        eprintln!("mouse {step}: {c:?} on a window (mode {mode})");
                        continue;
                    }
                    let id = p.creature_at_for(c.at(), (w, h), vp, !matches!(c, crate::mouse::Click::Target(..)));
                    eprintln!("mouse {step}: {:?} on {id:?}", c);
                    p.click(id, !matches!(c, crate::mouse::Click::Target(..)));
                }
            }
            // the scripted pointer over the minimap: a mark's tooltip, as the window's
            if !mouse_script.is_empty()
                && let Some(p) = play.as_mut()
            {
                p.map.mini_hover(Some([mouse.cursor.0 as f32, mouse.cursor.1 as f32]));
            }
            // the pointer as a window holds it for a drag (`mouse::Grab`)
            let look_free = !play.as_ref().is_some_and(|p| p.is_dead()) && play.as_ref().is_none_or(|p| p.look_free());
            if let Some(on) = mouse.grab_change(look_free) {
                mouse.set_grab(if on { crate::mouse::Grab::Held } else { crate::mouse::Grab::Free });
                eprintln!("mouse: pointer {}", if on { "held" } else { "let go" });
            }
            // the pointers' looks, taken every frame, applied only in play
            // with the camera free
            let (tx, ty, pinch) = touch.take_look();
            if let Some(p) = play.as_mut().filter(|p| p.map.open) {
                // the map up: a finger's drag and pinch, the wheel, its; the
                // pad's sticks go to it (`map_frame`), the walk stands
                p.map.touch(tx, ty, pinch);
                p.map.wheel(mouse.take_wheel(), None);
                mouse.discard();
                sticks = [0.0; 4];
            } else if look_free {
                let inverted = play.as_ref().is_some_and(|p| p.options.inverted != 0);
                let frame_s = frame_ms as f32 / 1000.0;
                // the keys' and the pad's sticks are in `sticks` already
                mouse.moving = crate::mouse::moving(&sticks, &[0.0; 4], play.as_ref().is_some_and(|p| p.autorun));
                // A and D turn both buttons' run (`Mouse::side`)
                mouse.side = sticks[2];
                // the look turns the walk as the last console frame left it
                // (`Walker::rewind`)
                walker.rewind();
                let (look, zoom) = mouse.look(&mut walker, inverted, frame_s);
                if let Some(p) = play.as_mut() {
                    p.wheel_style(&mut walker, zoom, &mut mouse.back);
                }
                let feel = crate::mouse::look(&mut walker, tx, ty, pinch, inverted, frame_s);
                for i in 0..2 {
                    for m in [look[i], feel[i]] {
                        if m * m > sticks[i] * sticks[i] {
                            sticks[i] = m;
                        }
                    }
                }
                // both mouse buttons: run forward, the keys' and the sticks'
                // walk left out (`Mouse::running`, `mouse::both_run`)
                if mouse.running() {
                    crate::mouse::both_run(&mut sticks);
                }
            } else {
                // a window up: the wheel and a finger's drag are its up and down
                let lines = mouse.take_wheel() + crate::touch::drag_lines(ty, (w, h));
                mouse.discard();
                if let Some(p) = play.as_mut() {
                    p.window_wheel(lines);
                }
            }
            let mut client = play.as_ref().filter(|p| !p.is_dead()).map(|p| p.control_client()).unwrap_or_default();
            client.steer = look_free && mouse.steer(walker.cam.camera_mode);
            client.lean = mouse.lean();
            // the view the walk keeps while the left button looks round on
            // the move (`Mouse::walk_view`)
            client.walk_view = mouse.walk_view().filter(|_| look_free);
            if play.is_none() && !jump_at.is_empty() {
                (client.jumps, client.stood_sent) = (true, true);
            }
            if jump_at.iter().any(|&ms| t - frame_ms < ms && ms <= t) {
                walker.ask_jump_as(crate::walker::JumpArc::of(play.as_ref().map_or(0, |p| p.dump.player.race)));
            }
            // a stick that ran runs until it comes back well under the
            // threshold (`input::RunHold`), as the window's
            run_hold.apply(&mut sticks);
            // a frame come late while following (`EQOA_FRAME_MS` over the
            // console's 33): the console frames it is late by, each a frame
            if let Some(p) = play.as_mut() {
                client = follow_catch_up(&mut walker, p, sticks, t, client);
            }
            let changed = walker.frame_with(sticks, t, &client, game_frame);
            if let Some(p) = play.as_mut() {
                p.controls_changed(changed);
            }
            // `EQOA_TRACE_WALK=ms`: the body and the camera every that often
            if let Some(every) = trace_walk
                && t / every != (t - frame_ms) / every
            {
                let v = walker.cam.walk.phys.velocity;
                eprintln!("walk {t} ms: {} vel ({:.4}, {:.4}, {:.4}) orbit {:.4} sticks {sticks:?} anim {:?}", walker.describe(), v.x.0, v.y.0, v.z.0, walker.cam.cur.orbit.x.0, walker.sprite.as_ref().map(|s| s.action));
            }
            let (proj, v) = walker.view(aspect);
            last_view = Some(proj * v);
            // the zones it walks toward, read as the game's loader reads them
            streamer.fetch(Vec3::from(walker.cam.walk.phys.position.to_array()), &walker.scene, lib);
            // and those whose art a server's decoration wears (`decorlights`)
            if let Some(p) = play.as_ref() {
                for z in p.decor_zones() {
                    streamer.want(z, &walker.scene, lib);
                }
            }
            if let Some(first) = streamer.install(lib, &mut walker.scene) {
                parts.add_from(&walker.scene, first);
            }
            if let Some(p) = &mut play {
                // `EQOA_SAY=<text>[@ms][;<text>@ms...]`: each line said at its
                // time (a second in without one).
                if let Some(lines) = &say {
                    for spec in lines.split(';') {
                        let (line, ms) = match spec.rsplit_once('@') {
                            Some((l, ms)) if ms.parse::<i64>().is_ok() => (l, ms.parse::<i64>().unwrap() / 16 * 16),
                            _ => (spec, 1008),
                        };
                        if t == ms {
                            p.chat_line(line);
                        }
                    }
                }
                // `EQOA_TAB`: Tab two seconds in.
                // `EQOA_TARGET=<name>[@ms][;<name>@ms...]`: that creature
                // targeted then (two seconds in without a time).
                if let Ok(spec) = std::env::var("EQOA_TARGET") {
                    for part in spec.split(';') {
                        let (name, ms) = match part.rsplit_once('@') {
                            Some((n, ms)) if ms.parse::<i64>().is_ok() => (n, ms.parse::<i64>().unwrap() / 16 * 16),
                            _ => (part, at),
                        };
                        if t == ms {
                            let found = p.target_by_name(name);
                            eprintln!("target {name}: {found}");
                            if !found {
                                eprintln!("  in view: {}", p.entity_names().join(", "));
                            }
                        }
                    }
                }
                // `EQOA_PET=<name>`: that creature made the pet then (as 0x007E).
                if t == at
                    && let Ok(name) = std::env::var("EQOA_PET")
                {
                    eprintln!("pet {name}: {}", p.pet_by_name(&name));
                }
                // `EQOA_P=<ms>`: the P key then (first person and back)
                if std::env::var("EQOA_P").ok().and_then(|v| v.parse::<i64>().ok()).is_some_and(|ms| ms / 16 * 16 == t) {
                    p.camera_style_key(&mut walker);
                }
                // `EQOA_HIDE_UI=<ms>[;<ms>...]`: the Hide UI key then (`hideui`)
                if std::env::var("EQOA_HIDE_UI").is_ok_and(|s| s.split(';').filter_map(|ms| ms.trim().parse::<i64>().ok()).any(|ms| ms / 16 * 16 == t)) {
                    crate::hideui::toggle();
                }
                if t == at && tab {
                    p.cycle_target_from(false, &mut walker, aspect);
                }
                // `EQOA_BOX=text|option|...`: a dialog box then; `EQOA_BOX_KEYS`
                // (u, d, e, x) pressed one a frame after it.
                if t == at
                    && let Ok(spec) = std::env::var("EQOA_BOX")
                {
                    p.fake_dialog_box(&spec);
                }
                // `EQOA_ROLL=<id>@<ms>[;...]`: a loot roll offered then, as a
                // server's 0x7E45 (`raidplay::fake_roll`)
                if let Ok(spec) = std::env::var("EQOA_ROLL") {
                    for part in spec.split(';') {
                        if let Some((id, ms)) = part.split_once('@')
                            && let (Ok(id), Ok(ms)) = (id.trim().parse::<u32>(), ms.trim().parse::<i64>())
                            && t == ms / 16 * 16
                        {
                            p.fake_roll(id);
                        }
                    }
                }
                if t > at
                    && let Ok(keys) = std::env::var("EQOA_BOX_KEYS")
                    && let Some(k) = keys.chars().nth(((t - at) / 16 - 1) as usize)
                {
                    use crate::dialog::Key as D;
                    let k = match k {
                        'u' => Some(D::Up),
                        'd' => Some(D::Down),
                        'e' => Some(D::Enter),
                        'x' => Some(D::Escape),
                        _ => None,
                    };
                    if let Some(k) = k {
                        p.dialog_key(k);
                    }
                }
                // `EQOA_HUD_KEYS` (u, d, l, r, e): the HUD's quick-menu keys, one a
                // frame from then on.
                if t > at
                    && let Ok(keys) = std::env::var("EQOA_HUD_KEYS")
                    && let Some(k) = keys.chars().nth(((t - at) / 16 - 1) as usize)
                {
                    use crate::hudmenu::Key as H;
                    let k = match k {
                        'u' => Some(H::Up),
                        'd' => Some(H::Down),
                        'l' => Some(H::Left),
                        'r' => Some(H::Right),
                        'e' => Some(H::Use),
                        _ => None,
                    };
                    if let Some(k) = k {
                        p.note_hud_key(k, true);
                        p.hud_key(k);
                        p.note_hud_key(k, false);
                    }
                }
                // `EQOA_START_KEYS` (o open, u d l r e x, s square, c circle, t R1, any
                // other character a pause):
                // the start menu's
                // keys, the spell book's while it is up, each held for a frame of
                // the game's (pressed, then released on the next: the menus'
                // auto-repeat pulses once a frame of the game's while a key is down).
                if t > at && game_frame {
                    game_frames += 1;
                }
                let step = game_frames.saturating_sub(1);
                if t > at
                    && game_frame
                    && let Ok(keys) = std::env::var("EQOA_START_KEYS")
                    && let Some(k) = keys.chars().nth(step / 2)
                {
                    let down = step.is_multiple_of(2);
                    use crate::startmenu::keys as K;
                    let k = match k {
                        'o' => {
                            if down {
                                p.open_start_menu(true);
                            }
                            None
                        }
                        'u' => Some(K::UP),
                        'd' => Some(K::DOWN),
                        'l' => Some(K::LEFT),
                        'r' => Some(K::RIGHT),
                        'e' => Some(K::CROSS),
                        'x' => Some(K::ESCAPE),
                        's' => Some(133),
                        'c' => Some(135),
                        't' => Some(142),
                        _ => None,
                    };
                    let k = if keys.chars().nth(step / 2) == Some('a') { Some(113) } else { k };
                    if let Some(k) = k {
                        if p.search_open() {
                            p.search_key(k, down);
                        } else if p.lfg_owns() {
                            p.lfg_key(k, down);
                        } else if p.group_finder_owns() {
                            p.group_finder_key(k, down);
                        } else if p.chess_owns() {
                            p.chess_key(k, down);
                        } else if p.guild_list_owns() {
                            p.guild_list_key(k, down);
                        } else if p.bank_owns() {
                            p.bank_key(k, down);
                        } else if p.npcw_owns() {
                            p.npcw_key(k, down);
                        } else if p.duel_owns() {
                            p.duel_key(k, down);
                        } else if p.support_owns() {
                            p.support_key(k, down);
                        } else if p.mode == 5 {
                            p.book_key(k, down);
                        } else if p.mode == 35 && !p.mail_owns() {
                            p.who_key(k, down);
                        } else if p.char_window() {
                            p.char_key(k, down);
                        } else if p.mail_owns() {
                            p.mail_key(k, down);
                        } else if p.panel_up() {
                            p.panel_key(k, down);
                        } else {
                            p.start_key(k, down);
                        }
                    }
                }
                // `EQOA_MAIL_TEXT=a|b|c`: the mail and tell forms' fields, one
                // into each editor as it opens.
                p.mail_script_step();
                // `EQOA_CS_TEXT`: the CS request's text, into its editor.
                p.support_script_step();
                // `EQOA_EDIT_TEXT`: typed into the edit box, a character a frame
                // once it is up, then Enter, each `|`-separated piece into the
                // next box that opens (a community marker's name, then its
                // note); the same into the quick-chat editor's own
                // (`EQOA_QUICK_TEXT`, each piece into the next one that opens).
                if p.mode == 2
                    && let Ok(text) = std::env::var("EQOA_EDIT_TEXT")
                {
                    let mut k = p.edit_typed;
                    p.edit_typed += 1;
                    for piece in text.split('|') {
                        let n = piece.chars().count();
                        if k < n {
                            p.edit_key(piece.chars().nth(k).unwrap_or(' ') as i32, true);
                            break;
                        }
                        if k == n {
                            p.edit_key(13, true);
                            break;
                        }
                        k -= n + 1;
                    }
                }
                if let Ok(text) = std::env::var("EQOA_QUICK_TEXT") {
                    p.quick_script_step(&text);
                }
                // `EQOA_QUESTS=a|b|...`: quests as if 0x007C had brought them.
                if t == at
                    && let Ok(q) = std::env::var("EQOA_QUESTS")
                {
                    p.fake_quests(&q);
                }
                // `EQOA_DAMAGE=<attacker>,<amount>,<defender>[,<tag>]@ms;...`:
                // 0x00DBs then (self, target or a hex id), a fourth field the
                // number's tag in hex (`numcolor`: 05 a proc, 86 the pet's heal),
                // read as from a server that offered tags.
                // `EQOA_DIE=ms`: the player dies then, as 0x005E says.
                if let Ok(v) = std::env::var("EQOA_DIE")
                    && let Ok(ms) = v.parse::<i64>()
                    && t == ms / 16 * 16
                {
                    p.fake_death(&mut walker);
                }
                if let Ok(spec) = std::env::var("EQOA_DAMAGE") {
                    for part in spec.split(';') {
                        if let Some((hit, ms)) = part.rsplit_once('@')
                            && let Ok(ms) = ms.parse::<i64>()
                            && t == ms / 16 * 16
                            && let [a, n, d, ref tag @ ..] = hit.split(',').collect::<Vec<_>>()[..]
                            && let Ok(n) = n.parse::<i64>()
                        {
                            let tag = tag.first().and_then(|t| u8::from_str_radix(t.trim().trim_start_matches("0x"), 16).ok());
                            p.fake_damage_tagged(a, n, d, tag, walker.cam.camera_mode);
                        }
                    }
                }
                // `EQOA_EFFECTS=<icon>:<name>|...`: effects as if channel 0x43
                // had brought them.
                if t == at
                    && let Ok(fx) = std::env::var("EQOA_EFFECTS")
                {
                    p.fake_effects(&fx);
                }
                // `EQOA_INVITE`: the target invited just after targeting
                // (`DoAction(0x07010000)`); `EQOA_ACCEPT`: any message box
                // answered Yes (left, then X).
                if t == at + 96 && std::env::var_os("EQOA_INVITE").is_some() {
                    p.group_action(0x0701_0000);
                }
                // `EQOA_ACTION=<hex>[,<arg>]@<ms>[;...]`: a start-menu
                // entry's message then (`DoAction`, its argument 0 unless
                // given; 0B060000 asks the target to trade, 0B0E0006 is
                // Assist Target, 0B030003 Ignore Shouts and with 1 Restore).
                if let Ok(spec) = std::env::var("EQOA_ACTION") {
                    for part in spec.split(';') {
                        if let Some((a, ms)) = part.split_once('@') {
                            let (a, arg) = a.split_once(',').unwrap_or((a, "0"));
                            if let (Ok(a), Ok(arg), Ok(ms)) = (u32::from_str_radix(a.trim().trim_start_matches("0x"), 16), arg.trim().parse::<i32>(), ms.trim().parse::<i64>())
                                && t == ms / 16 * 16
                            {
                                p.do_action(a, arg);
                            }
                        }
                    }
                }
                // `EQOA_USE=<item name>@<ms>[;...]`: the inventory's item of that
                // name used then, as the item menu's Use or Equip sends it
                // (0x003E; worn, the same takes it off)
                if let Ok(spec) = std::env::var("EQOA_USE") {
                    for part in spec.split(';') {
                        if let Some((name, ms)) = part.rsplit_once('@')
                            && let Ok(ms) = ms.trim().parse::<i64>()
                            && t == ms / 16 * 16
                        {
                            eprintln!("use {name}: {}", p.use_item_named(name));
                        }
                    }
                }
                // `EQOA_GROUP_ACTION=<hex>@<ms>`: a start-menu group action then.
                if let Ok(spec) = std::env::var("EQOA_GROUP_ACTION")
                    && let Some((a, ms)) = spec.split_once('@')
                    && let (Ok(a), Ok(ms)) = (u32::from_str_radix(a.trim_start_matches("0x"), 16), ms.parse::<i64>())
                    && t == ms / 16 * 16
                {
                    p.group_action(a);
                }
                if p.mode == 14 && std::env::var_os("EQOA_ACCEPT").is_some() {
                    p.dialog_key(crate::dialog::Key::Left);
                    p.dialog_key(crate::dialog::Key::Enter);
                }
                // `EQOA_GUILD=create <name>@ms;invite <name>@ms`: the guild's
                // Create (past the client's group and tunar checks, which a
                // two-account test cannot meet) and Invite sent then.
                if let Ok(spec) = std::env::var("EQOA_GUILD") {
                    for part in spec.split(';') {
                        if let Some((cmd, ms)) = part.rsplit_once('@')
                            && let Ok(ms) = ms.parse::<i64>()
                            && t == ms / 16 * 16
                        {
                            p.guild_test(cmd);
                        }
                    }
                }
                // and a buddy request's box (mode 17), a guild invitation's (20)
                if matches!(p.mode, 17 | 20) && std::env::var_os("EQOA_ACCEPT").is_some() {
                    use crate::startmenu::keys as K;
                    for k in [K::LEFT, K::CROSS] {
                        p.panel_key(k, true);
                        p.panel_key(k, false);
                    }
                }
                // `EQOA_INTERACT[=ms]`: Q just after targeting, or at that time.
                if let Ok(v) = std::env::var("EQOA_INTERACT")
                    && t == v.parse::<i64>().map_or(at + 96, |ms| ms / 16 * 16)
                {
                    p.interact_with_target();
                }
                // `EQOA_ATTACK`: attack held from just after that to the end.
                if t == at + 96 && attack {
                    p.attack_press();
                }
                let gpu = crate::play::Gpu { renderer: &mut renderer, device: &device, queue: &queue };
                if let Some(model) = p.frame(&mut walker, &*lib, gpu, t, game_frame, None).0
                    && let Some(r) = lib.lookup(model as i32)
                {
                    eprintln!("the server names the player's model {model:#010x}");
                    walker.set_character(lib, r);
                }
                // the HUD, once SUPPORT's atlas has come
                p.attach_ui(&mut renderer, &device, &queue, render::TARGET_FORMAT, lib);
                // the atmosphere's orders in the messages' order
                let pending = p.world_pending();
                weather.take(&mut p.weather, &walker.scene, &walker.eye, pending);
                // The HUD steps each of the game's frames (its glows, the
                // name's scroll).
                if let Some(u) = renderer.ui.as_mut() {
                    let (proj, v) = walker.view(w as f32 / h as f32);
                    p.hud(u, &walker, t, proj * v, (w, h), game_frame);
                    hud_drawn |= game_frame;
                }
                // TrackTarget too (the rings' clock); the last frame's are drawn
                let (proj, v) = walker.view(w as f32 / h as f32);
                p.draw_rings(&mut renderer, &device, &queue, &walker, proj * v, lib, game_frame);
                // the map (`map.rs`): its build, and its view while up
                p.map_frame(&walker, lib, &device, &queue, render::TARGET_FORMAT, (w, h), frame_ms as f32 / 1000.0, console.sticks());
                // the frame's sends leave at its end (`Play::flush`)
                p.flush();
                // A teleport into another world: that world's file in place
                // of this one, and the walk begun again there.
                if let Some((file, at)) = p.take_world_change() {
                    match change_world(lib, &file, at) {
                        Ok((w, s2)) => {
                            walker = w;
                            streamer = s2;
                            // the particles named the old world's actors
                            parts = crate::particles::Particles::new(&walker.scene, t);
                            fx = crate::fx::enabled().then(crate::fx::Fx::new);
                        }
                        Err(e) => eprintln!("world change to {file}: {e}"),
                    }
                    p.world_entered(&mut walker);
                }
                // under the loading screen the zones go up at once (the
                // shot's own go up at its end), and it comes down once they are
                if p.loading() {
                    let at = Vec3::from(walker.cam.walk.phys.position.to_array());
                    streamer.update(at, &mut walker.scene, lib, stream::Gpu { renderer: &mut renderer, device: &device, queue: &queue }, None);
                    let settled = p.loading_at().is_some_and(|a| streamer.settled(a, &walker.scene, lib));
                    p.loading_step(&mut walker, settled);
                }
                if p.cutscene.loading() && !p.loading() {
                    let at = Vec3::from(walker.cam.walk.phys.position.to_array());
                    p.cutscene_ready(streamer.settled(at,&walker.scene,lib), t, false);
                }
                std::thread::sleep(std::time::Duration::from_millis(frame_ms as u64));
            }
            // UpdateSprite runs every frame in the game.
            let (self_m, _) = walker.pose();
            if footprints.begin(lib, &walker.scene, streamer.file(), Vec3::from(walker.cam.walk.phys.position.to_array()), t) {
                match play.as_ref() {
                    Some(p) => p.footprint_bodies(&mut walker, lib, &mut footprints),
                    None => footprints.walker(&mut walker, true, lib),
                }
                footprints.finish(walker.eye_position());
            }
            let (proj, v) = walker.view(aspect);
            batches = parts.frame(&walker.scene, lib, walker.eye_position(), proj * v, t);
            // where the world's particles end (the spells', the held items'
            // after them: Dynamic Lighting's lights of the moment)
            let world_end = batches.len();
            if let Some((sp, n, rand)) = trial.as_mut() {
                use crate::spells::{Body, Cast, SELF};
                use vi::fpu::{Ee, F};
                use vi::geom::Matrix44;
                use vi::vect::Vect3;
                let phys = &walker.cam.walk.phys;
                let heading = phys.angles.x;
                let actor = Matrix44::<Ee>::transform(&Vect3::new(heading, F::ZERO, F::ZERO), F::ONE, &phys.smooth_location());
                let ahead = actor.mul_point(&Vect3::of(0.0, 0.0, 6.0));
                let target = Matrix44::<Ee>::transform(&Vect3::new(heading, F::ZERO, F::ZERO), F::ONE, &ahead);
                let anims = &walker.anims;
                let (sprite, centre) = match walker.sprite.as_mut() {
                    Some(cs) => {
                        let c = cs.h.calc_trans_about_center(&actor, anims);
                        (Some((cs, anims, &mut *rand)), c)
                    }
                    None => (None, actor),
                };
                let (attack, projectile) = ranged.map_or(([0, 0], [None; 2]), |(ty, id)| ([11, ty], [None, Some(crate::spells::second_model(ty, id))]));
                let mut bodies = vec![Body { actor: SELF, sprite, transform: actor, centre, attack, projectile, wisp: None }, Body { actor: 1, sprite: None, transform: target, centre: target, attack: [0, 0], projectile: [None; 2], wisp: None }];
                let mut casts = Vec::new();
                if t == at && let Some(effect) = sp.nth(*n) {
                    eprintln!("spell effect {n} ({effect:#010x}) cast");
                    casts.push((Cast { effect, time: 1500, caster: 0, target: 1, targets: Vec::new() }, SELF, 1, Vec::new()));
                }
                sp.frame(&mut bodies, &casts, SELF, Some(&mut walker.cam.effect), t, &walker.eye, lib, None);
                batches.append(&mut sp.batches);
                shot_bolts = std::mem::take(&mut sp.strips);
            }
            if let Some(sp) = play.as_mut().and_then(|p| p.spells.as_mut()) {
                batches.append(&mut sp.batches);
                shot_bolts = std::mem::take(&mut sp.strips);
            }
            // the particles of the items in hands (an epic weapon's)
            let mut bulbs_at = usize::MAX;
            if let Some(p) = play.as_ref() {
                let held = held_fx.get_or_insert_with(|| crate::particles::Held::new(t));
                batches.extend(held.frame(lib, &p.in_hand(lib, &walker, self_m), &walker.eye.position, t));
                // the bulbs from here (`lights::from_bulbs`):
                // a server's decorations' lights (`decorlights`)
                bulbs_at = batches.len();
                batches.extend(p.decor_batches(walker.eye_position().to_array(), t));
                // the Strings of Lights worn (`toys`)
                batches.extend(p.worn_light_batches(&walker, self_m, walker.eye_position().to_array(), t));
            }
            let bulbs_at = bulbs_at.min(batches.len());
            // the weapon trails (VITrailFxRender) after them
            if let Some(p) = play.as_mut() {
                shot_trails = std::mem::take(&mut p.trail_strips);
            }
            if renderer.dynamic_lighting() {
                let mut raw = Vec::new();
                crate::lights::from_batches(&batches[world_end.min(bulbs_at)..bulbs_at], &mut raw);
                crate::lights::from_strips(&shot_bolts, &mut raw);
                moment_lights.clear();
                parts.lighting.moment.frame(&raw, t, &mut moment_lights);
                // the strings' as the window holds them (`lights::Lighting`)
                let mut strung = Vec::new();
                crate::lights::from_bulbs(&batches[bulbs_at..], render::hdr(), &mut strung);
                parts.lighting.bulbs.frame_as(&strung, t, &mut moment_lights, true, crate::lights::BULB_KEY);
            }
            // the atmosphere every frame; the last frame's lights and render
            // are the shot's
            let e = walker.cam.walk.phys.position;
            weather.set_regional(play.as_ref().map(|p| p.weather_sample(e.x.0, e.z.0)), t);
            weather.set_squares(play.as_ref().map(|p| p.rain_squares(e.x.0, e.z.0)), e.x.0, e.z.0, t);
            if let Some(p) = play.as_mut() {
                p.weather_fog = crate::weather_zones::fog(&weather.regional, game_hour(Some(&*p), Instant::now())).map(|f| (f.near, f.far, f.look));
            }
            weather.frame(&mut walker.scene, None, &walker.eye, &e, t, game_hour(play.as_ref(), Instant::now()));
            // the effect volumes, stepped as the scene rasters them
            if let Some(fx) = fx.as_mut().filter(|_| crate::settings::client().environment > 0) {
                fx.stream(Vec3::from(walker.cam.walk.phys.position.to_array()), &walker.scene, lib);
                let cam = crate::fx::camera(walker.eye.position, walker.eye.direction);
                fx.lod_eye = Some(crate::lod::eye(&walker.cam, &walker.eye.position));
                fx.frame(&walker.scene, lib, &cam, proj * v, walker.eye_position(), t, game_hour(play.as_ref(), Instant::now()));
            }
            if t < script.ms {
                let _ = lit(proj, v, game_hour(play.as_ref(), Instant::now()), Some((walker.eye_position(), &walker.scene)), Some(&mut weather));
                if let Some(p) = play.as_mut() {
                    point = p.point_light(&walker, t, game_hour(Some(p), Instant::now()), Some(&weather));
                }
                let _ = weather.render(&walker.eye);
            }
        }
        if script.ms == 0 {
            weather.set_regional(None, 0);
            let at = walker.cam.walk.phys.position;
            weather.frame(&mut walker.scene, None, &walker.eye, &at, 0, game_hour(play.as_ref(), Instant::now()));
        }
        eprintln!("{}", parts.describe());
        renderer.wetness = weather.wetness();
        renderer.sea = weather.waves.sea();
        crate::undersea::set_drawn(renderer.draws_undersea());
        let eye = walker.eye_position();
        renderer.under = weather.under(&mut walker.scene, eye, None, 0);
        eprintln!("{}", weather.describe());
        if let Some(fx) = &fx {
            eprintln!("{}", fx.describe());
        }
        if let Some((sp, _, _)) = &trial {
            eprintln!("{}", sp.describe());
        }
        if let Some(h) = &held_fx {
            eprintln!("{}", h.describe());
        }
        // `EQOA_INV`: the inventory as the client holds it at the end
        if let Some(p) = play.as_ref().filter(|_| std::env::var_os("EQOA_INV").is_some()) {
            eprintln!("{}", p.describe());
        }
        let body = match play.as_ref().and_then(|p| p.self_model).and_then(|m| lib.lookup(m as i32)).and_then(|r| lib.build_model(r)) {
            Some(m) => m,
            None => body,
        };
        let (model, palette) = walker.pose();
        eprintln!("after {} ms: {}", script.ms, walker.describe());
        let textures = render::library_textures(lib);
        let mut g = renderer.upload(&device, &queue, &body, &[model], &textures);
        renderer.set_palette(&queue, &g, &palette);
        crate::play::place_body(&mut g, &walker, model);
        if let Some(p) = play.as_mut() {
            if p.has_self() {
                p.place_self(&walker, model, &palette, &renderer, &queue);
            }
            g.visible &= crate::play::plain_body_shown(Some(&*p));
        }
        gpu.push(g);
        // the trial's projectiles where the last frame left them, and the
        // meshes its animated sprites carry (`Spells::meshes`)
        if let Some((sp, _, _)) = &trial {
            for (id, m) in &sp.flying {
                if let Some(model) = lib.lookup(*id as i32).and_then(|r| lib.build_model(r)) {
                    gpu.push(renderer.upload(&device, &queue, &model, &[m.to_cols()], &textures));
                }
            }
            for (id, m, palette) in &sp.meshes {
                if let Some(model) = lib.lookup(*id as i32).and_then(|r| lib.build_model(r)) {
                    let g = renderer.upload(&device, &queue, &model, &[m.to_cols()], &textures);
                    if !palette.is_empty() {
                        renderer.set_palette(&queue, &g, palette);
                    }
                    gpu.push(g);
                }
            }
        }
        let at = Vec3::from(walker.cam.walk.phys.position.to_array());
        // every zone World Distance draws, at once: the shot has no frames
        // after this for the farther ones (`stream::upload_count`)
        streamer.update(at, &mut walker.scene, lib, stream::Gpu { renderer: &mut renderer, device: &device, queue: &queue }, Some(usize::MAX));
        streamer.animate(&mut walker.scene, &renderer, &queue);
        eprintln!("{}", streamer.describe());
        let (mut proj, mut v) = walker.view(aspect);
        // where the camera looks from, as the window's frame has it
        renderer.set_camera_focus(Some(walker.head()));
        let mut shot_eye = walker.eye_position();
        let mut shot_dir = walker.eye.direction;
        // where the levels and the name plates go by (`lod::eye`): the
        // walker's camera, or the offset's below
        let mut shot_lod_eye = crate::lod::eye(&walker.cam, &walker.eye.position);
        let mut shot_override = false;
        // `EQOA_SHOT_EYE=dx,dy,dz`: look at the character from that offset
        // instead of through the game's camera (for checking poses).
        let eye: Vec<f32> = std::env::var("EQOA_SHOT_EYE")
            .ok()
            .map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect())
            .unwrap_or_default();
        // `EQOA_SHOT_AT=x,y,z`: look at that point (from the EYE offset) instead.
        let at: Vec<f32> = std::env::var("EQOA_SHOT_AT")
            .ok()
            .map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect())
            .unwrap_or_default();
        if let [dx, dy, dz] = eye.as_slice() {
            let p = match at.as_slice() {
                [x, y, z] => Vec3::new(*x, *y, *z),
                _ => Vec3::from(walker.cam.walk.phys.position.to_array()) + Vec3::Y,
            };
            let at = p + Vec3::new(*dx, *dy, *dz);
            let far = crate::fog::far_plane(&walker.scene, at, crate::settings::fog());
            proj = glam::camera::rh::proj::directx::perspective(40f32.to_radians(), aspect, 0.1, far);
            shot_eye = at;
            shot_lod_eye = vi::vect::Vect3::of(at.x, at.y, at.z);
            shot_override = true;
            shot_dir = vi::vect::Vect3::of(p.x - at.x, p.y - at.y, p.z - at.z);
            v = glam::camera::rh::view::look_at_mat4(at, p, Vec3::Y);
        }
        billboard_view = Some((v, proj));
        let shot_hour = game_hour(play.as_ref(), Instant::now());
        let server = std::env::var_os("EQOA_HOUR").is_none() && play.as_ref().is_some_and(|p| p.session.clock_b.ready);
        eprintln!("hour {shot_hour:.2}{}", if server { " (the server's)" } else { "" });
        let mut frame = lit(proj, v, shot_hour, Some((shot_eye, &walker.scene)), Some(&mut weather));
        frame.0.point = point;
        // `EQOA_LANTERN`: with no server's session (whose `Play` steps it),
        // the personal light as it is by night, 3 over the walker at its
        // full 20 (`vi::tod::PersonalLight`'s), for looking at what it lights
        if frame.0.point.is_none() && std::env::var_os("EQOA_LANTERN").is_some() {
            let p = walker.cam.walk.phys.position;
            frame.0.point = Some((Vec3::new(p.x.0, p.y.0 + 3.0, p.z.0), 20.0, Vec3::new(1.0, 0.69, 0.36)));
        }
        // Dynamic Lighting's, as the window's frame has them
        if renderer.dynamic_lighting() {
            let mut found = Vec::new();
            // the lamps as far as the frame draws them (Torches Only's reach)
            let reach = crate::lights::lamp_reach(render::rt::gi());
            parts.fixed.lights(&walker.scene, lib, shot_eye, t, reach, &mut found);
            found.extend(moment_lights.iter().map(|&(_, l)| l));
            frame.0.lights = Some(crate::lights::choose(&found, shot_eye, frame.0.view_proj, reach));
            eprintln!("dynamic lighting: {} fixed lights made, {} found, {} drawn", parts.fixed.len(), found.len(), frame.0.lights.map_or(0, |l| l.len()));
            if std::env::var_os("EQOA_LIGHTS_TRACE").is_some() {
                eprintln!("  eye {shot_eye:?}");
                for l in frame.0.lights.map(|l| l.as_slice().to_vec()).unwrap_or_default() {
                    eprintln!("  light at {:?} range {:.1} colour {:?} fixed {} ({:.1} from the eye)", l.at, l.range, l.color, l.fixed, (l.at - shot_eye).length());
                }
            }
        }
        let (sky_bb, world_bb) = weather.render(&walker.eye);
        renderer.particles_end = batches.len();
        batches.extend(world_bb);
        let mut rot = v;
        rot.w_axis = glam::Vec4::W;
        sky_billboards = Some((rot, proj, sky_bb));
        if let (Some(f), Some(at)) = (&frame.1, crate::sky::upload(&mut renderer, &device, &queue, lib, &mut gpu)) {
            let textures = render::library_textures(lib);
            crate::sky::update(&mut renderer, &device, &queue, &mut gpu, at, f, &textures);
        }
        view = frame.0;
        storm_to(&mut renderer, Some(&mut weather), &view);
        // the last frame's bolts lit by the shot's lights, its trails unlit
        // after them (`spells::light_bolts`)
        crate::spells::light_bolts(&mut shot_bolts, &view, fx.as_ref().map_or(Vec3::ZERO, |f| f.raster_normal()));
        // a server's decorations' cords (`decorlights`), lit as matte wire
        if let Some(p) = play.as_ref() {
            // toward the camera the frame is taken from (`EQOA_SHOT_EYE` may
            // have moved it off the walker's)
            let eye = shot_eye.to_array();
            let mut cords = p.decor_cords(eye);
            let (pose, _) = walker.pose();
            cords.extend(p.worn_light_cords(&walker, pose, eye));
            cords.extend(p.decor_presents(eye));
            crate::decorlights::light_cords(&mut cords, &view);
            // the model bulbs, unlit: a bulb is its own light
            renderer.set_decor(render::billboard::Decorations {
                cords_and_presents: cords,
                globes: p.decor_globes(eye, t),
                worn_glass: p.worn_light_glass(&walker, pose, t),
            });
        }
        renderer.strips = shot_bolts;
        renderer.strips.append(&mut shot_trails);
        if let Some(p) = play.as_mut() {
            crate::cinderpool::Pool::draw(&mut p.cinder_pool, &mut walker.scene, p.player.world, &mut renderer.strips);
            p.rime.draw(&mut walker.scene, p.player.world, &mut renderer.strips);
        }
        // the sandstorm's dust (`sanddust`), in the storm's colour
        if let Some(f) = crate::weather_zones::fog(&weather.regional, shot_hour) {
            renderer.strips.extend(weather.dust_strips(shot_eye, f.color));
        }
        // the volumes as the shot's camera sees them (the walk's clock does
        // not move: nothing steps again)
        if let Some(fx) = fx.as_mut().filter(|_| crate::settings::client().environment > 0) {
            fx.stream(Vec3::from(walker.cam.walk.phys.position.to_array()), &walker.scene, lib);
            let cam = crate::fx::camera(vi::vect::Vect3::of(shot_eye.x, shot_eye.y, shot_eye.z), shot_dir);
            fx.lod_eye = Some(shot_lod_eye);
            fx.frame(&walker.scene, lib, &cam, view.view_proj, view.eye, t, game_hour(play.as_ref(), Instant::now()));
            fx.upload(&mut renderer, &device, &queue, lib);
            eprintln!("{}", fx.describe());
        }
        // the flora at the shot's camera: a swatch grows the same plants
        // whenever it is made, so the walk's frames need not have grown it
        if crate::settings::client().flora > 0 {
            let fl = flora.insert(crate::flora::Flora::new());
            // Foliage Reacts' bodies, as a frame of the walk has them
            let movers = match play.as_ref() {
                _ if !crate::settings::client().foliage_reacts => Vec::new(),
                Some(p) => p.flora_movers(&walker),
                None => {
                    let at = walker.cam.walk.phys.position;
                    vec![crate::flora::Mover { at: [at.x.0, at.y.0, at.z.0], reach: 1.2 }]
                }
            };
            fl.frame(&mut walker.scene, &vi::vect::Vect3::of(shot_eye.x, shot_eye.y, shot_eye.z), view.view_proj, &movers, true);
            fl.upload(&mut renderer, &device, &queue, lib, &walker.scene);
            eprintln!("{}", fl.describe());
        }
        // the characters' blob shadows at the shot's camera (`shadows`),
        // after the particle system's batches
        if crate::settings::client().shadows {
            let casters = match play.as_ref() {
                Some(p) => p.shadow_casters(&mut walker, lib),
                None => crate::shadows::walker_caster(&mut walker, lib, None).into_iter().collect(),
            };
            let mut sh = crate::shadows::Shadows::new();
            sh.frame(&mut walker.scene, lib, &casters, &shot_lod_eye, view.view_proj, view.eye);
            sh.upload(&mut renderer, &device, &queue, lib, &proj);
            eprintln!("{}", sh.describe());
        }
        if crate::settings::client().footprints {
            footprints.finish(view.eye);
            footprints.upload(&mut renderer, &device, &queue, &proj, view.eye, Vec3::from(shot_lod_eye.to_array()));
            eprintln!("{}", footprints.describe());
        }
        streamed = Some(streamer);
        if let Some(p) = &mut play {
            // Hide UI (`hideui`), as the window's frame has it
            let hide = crate::hideui::frame(p.wants_ui()) && !p.loading_up();
            if let Some(u) = renderer.ui.as_mut() {
                // the last of the game's frames' HUD (made now if none came)
                p.hud(u, &walker, t, view.view_proj, (w, h), !hud_drawn);
                if hide {
                    u.quads.clear();
                }
                p.draw_touch(u, &device, &queue, &mut touch, (w, h));
                p.draw_dungeon_announcement(u, t);
            }
            let mut plates = p.plates();
            if let Some(t) = renderer.text.as_mut() {
                // the walker's camera's (`PlateView::of`), or from the offset's
                // eye at the game's size
                let mut pv = crate::play::PlateView::of(&walker.cam, &walker.eye.position, (w, h));
                pv.fog = p.weather_fog;
                // (asked for, then drawn: a shot's one frame waits for them)
                for _ in 0..2 {
                    crate::letters::pump_plates(t, &device, &queue);
                    crate::play::in_language(&mut plates, t);
                }
                if shot_override {
                    (pv.eye, pv.scale) = (shot_eye, crate::settings::client().display_ui().nameplate_scale as f32 / 100.0);
                }
                t.plates = crate::play::labels(&plates, &pv, view.world_to_clip(), t);
                t.plate_scale = pv.scale;
                t.labels = crate::play::chat_labels(p, t, (w, h));
                if hide {
                    t.plates.clear();
                    t.labels.clear();
                } else if let Some(u) = renderer.ui.as_mut() {
                    // Debuff Icons under the plates kept (petition 2997)
                    let marks = crate::play::debuff_marks(&plates, &pv, view.world_to_clip(), t);
                    p.draw_debuffs(u, &marks, (w, h));
                    // icons over creatures' heads (a boss's rat)
                    let heads = crate::play::head_icons(&plates, &pv, view.world_to_clip(), t);
                    p.draw_head_icons(u, &heads, (w, h));
                }
            }
        }
        if let Some(p) = &play {
            eprintln!("play: {}", p.describe());
            for e in p.entities.slots.iter().flatten() {
                let name = e.creature.as_ref().map(|c| c.name.as_str()).unwrap_or("");
                let two = if e.model2 != 0 || e.drawn_model != e.model { format!(" model2 {:#010x} drawn {:#010x}", e.model2, e.drawn_model) } else { String::new() };
                eprintln!("  entity {:#x} {name:24} model {:#010x}{two} at ({:.1}, {:.1}, {:.1})", e.id, e.model, e.pos[0], e.pos[1], e.pos[2]);
            }
        }
    }
    // the loading screen in place of the scene: its gears through its own view
    let loading = play.as_ref().and_then(|p| p.loading_scene((w, h)));
    // the name plates are the scene's: none under the loading screen
    if loading.is_some()
        && let Some(t) = renderer.text.as_mut()
    {
        t.plates.clear();
    }
    let refs: Vec<render::Draw> = match &loading {
        Some((_, gears)) => gears.iter().map(|&m| render::Draw::Model(m)).collect(),
        None => gpu
            .iter()
            .map(render::Draw::Model)
            .chain(streamed.iter().flat_map(|s| s.draws()))
            .chain(flora.iter().flat_map(|f| f.draws()))
            .chain(play.iter().flat_map(|p| p.models()).map(render::Draw::Model))
            .chain(fx.iter().filter(|_| crate::settings::client().environment > 0).flat_map(|f| f.models()).map(render::Draw::Model))
            .collect(),
    };
    let textures = render::library_textures(lib);
    let particles = billboard_view.filter(|_| loading.is_none()).map(|(v, p)| (v, p, batches.as_slice(), &textures as &render::Textures));
    let sky = sky_billboards.as_ref().filter(|_| loading.is_none()).map(|(v, p, b)| (*v, *p, b.as_slice(), &textures as &render::Textures));
    // the options' Brightness, Text, HUD and Mipmaps (kept only
    // under `$EQOA_CONFIG` for a shot)
    let picture = crate::settings::client();
    renderer.curve.set(crate::settings::levels(picture.brightness, picture.max_brightness));
    renderer.curve.set_saturation(picture.saturation);
    render::ui::set_text_filter(crate::settings::client().text);
    render::ui::set_hud_filter(crate::settings::client().hud);
    render::set_mipmaps(crate::settings::client().mipmaps);
    // its Texture Filtering, HDR Lighting, Edge Smoothing and Glow
    image_finish(&mut renderer, loading.is_none());
    // and its Ambient Occlusion, over the world (not the loading screen's gears)
    renderer.ao.set(if loading.is_none() { ambient_occlusion() } else { render::ao::Settings::OFF });
    // the minimap between the names and the HUD, as the window's frame has
    // it: laid out on the window, drawn into the frame
    let mini = play.as_ref();
    let mut rgba = render::capture_around(&device, &queue, &mut renderer, w, h, loading.as_ref().map_or(&view, |l| &l.0), &refs, particles, sky, |enc, tv, depth, size| {
        if let Some(p) = mini {
            p.map.draw_mini(&device, enc, tv, depth, (w, h), size);
        }
    });
    // the map up covers the frame: the picture is the map's
    if let Some(p) = play.as_ref().filter(|p| p.map.open) {
        rgba = crate::map::tool::capture(&p.map, &device, &queue, (w, h))?;
        eprintln!("{}", p.map.describe());
    }
    // Traced Light: the same frame drawn again, its light gathered over the
    // frames as a still view in play gathers it, the last picture kept
    if let Some((frames, g)) = gi {
        let t = Instant::now();
        for _ in 1..frames {
            rgba = render::capture_around(&device, &queue, &mut renderer, w, h, loading.as_ref().map_or(&view, |l| &l.0), &refs, particles, sky, |_, _, _, _| {});
        }
        let v = loading.as_ref().map_or(&view, |l| &l.0);
        eprintln!(
            "traced light: {frames} frames of {g:?} in {:.1} s; runs {}; traced {:?}; sun {} dir {} ambient {} clear {} fog {:?}",
            t.elapsed().as_secs_f64(),
            renderer.traced_light(),
            renderer.ray_traced(),
            v.sun,
            v.sun_dir,
            v.ambient,
            v.clear,
            v.fog
        );
    }
    // the look test: the same frame traced again, each with a new seed, and
    // the pictures averaged (`render::rt::Look`)
    if let Some((frames, l)) = look {
        let t = Instant::now();
        let mut sum: Vec<f32> = rgba.iter().map(|&c| c as f32).collect();
        for _ in 1..frames {
            let more = render::capture_around(&device, &queue, &mut renderer, w, h, loading.as_ref().map_or(&view, |l| &l.0), &refs, particles, sky, |_, _, _, _| {});
            for (s, c) in sum.iter_mut().zip(&more) {
                *s += *c as f32;
            }
        }
        rgba = sum.iter().map(|&s| (s / frames as f32).round().clamp(0.0, 255.0) as u8).collect();
        let v = loading.as_ref().map_or(&view, |l| &l.0);
        eprintln!("look: {frames} frames of {l:?} in {:.1} s; traced {:?}; sun {} dir {} ambient {} clear {} fog {:?} lights {}", t.elapsed().as_secs_f64(), renderer.ray_traced(), v.sun, v.sun_dir, v.ambient, v.clear, v.fog, v.lights.map_or(0, |l| l.len()));
    }
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(out)?), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgba)?;
    eprintln!("{out}: {} ({cam:?})", s.summary);
    // `EQOA_BENCH=<frames>`: the same frame drawn again that many times, each
    // waited for (its picture read back, as above), and what each cost: the
    // options' lighting compared on one view (Ray Tracing's, `render::rt`)
    if let Some(n) = std::env::var("EQOA_BENCH").ok().and_then(|v| v.parse::<u32>().ok()).filter(|&n| n > 0) {
        let mut times = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let t = Instant::now();
            render::capture_around(&device, &queue, &mut renderer, w, h, loading.as_ref().map_or(&view, |l| &l.0), &refs, particles, sky, |_, _, _, _| {});
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        let (models, draws) = renderer.drawn.get();
        eprintln!(
            "bench: {n} frames at {w}x{h}: mean {mean:.2} ms, median {:.2}, best {:.2}; world {models} models {draws} draws; sun map {:?} (bundles, draws); traced {:?} ({:?})",
            times[times.len() / 2],
            times[0],
            renderer.sun_shadow_drawn(),
            renderer.ray_traced(),
            render::device_info(&device).name,
        );
    }
    report(&renderer);
    if std::env::var_os("EQOA_GPU_REPORT").is_some() {
        eprintln!("{}", gpu_report(&renderer, &device));
    }
    crate::texpack::flush();
    Ok(())
}

/// The look test of a shot (`render::rt::Look`): `EQOA_LOOK=<frames>`
/// averaged, each `EQOA_LOOK_PATHS` paths (2) of `EQOA_LOOK_BOUNCES`
/// bounces (3) a fragment, at `EQOA_LOOK_EXPOSURE` (1.4), with the sky's
/// (`EQOA_LOOK_SKY`, 2.5 times the zone's ambient), the sun's, the point
/// lights' and the glow's strengths (`_SUN`/`_POINTS`/`_GLOW`, 1.0 each),
/// the point lights' reach (`_REACH`, 1.0 times theirs), the painted light
/// kept as fill (`_FILL`, 0), the white balance (`_BALANCE`, 0.7) and a
/// debug view (`EQOA_LOOK_DEBUG`, 0). Needs Dynamic Lighting, Sun Shadows and Ray
/// Tracing on (the receivers it changes).
fn look_from_env() -> Option<(u32, render::rt::Look)> {
    let frames = std::env::var("EQOA_LOOK").ok()?.parse::<u32>().ok().filter(|&n| n > 0)?;
    let f = |k: &str, d: f32| std::env::var(format!("EQOA_LOOK_{k}")).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
    Some((
        frames,
        render::rt::Look {
            paths: f("PATHS", 2.0) as u32,
            bounces: f("BOUNCES", 3.0) as u32,
            exposure: f("EXPOSURE", 1.4),
            sky: f("SKY", 2.5),
            sun: f("SUN", 1.0),
            points: f("POINTS", 1.0),
            emissive: f("GLOW", 1.0),
            reach: f("REACH", 1.0),
            fill: f("FILL", 0.0),
            balance: f("BALANCE", 0.7),
            debug: f("DEBUG", 0.0) as u32,
        },
    ))
}

/// Traced Light for a shot (`render::rt::Gi`): `EQOA_GI=sky` or `bounce`
/// (`off` none), drawn `EQOA_GI_FRAMES` times (24) and the last kept; Sky
/// Light's `EQOA_GI_STRENGTH` (0.8) and `_RADIUS` (8), Bounce Light's
/// `_EXPOSURE` (1.4), `_SKY` (2.5), `_SUN`, `_POINTS`, `_GLOW`, `_REACH`
/// (1.0 each) and `_BALANCE` (0.7), and `EQOA_GI_DEBUG` (1: the traced term
/// alone; 3 the dark places' shares; 4 the eye's values, near fragments its
/// exposure over 10). Dark places as a player's Dark Places
/// with `EQOA_GI_DARK=fill` or `torches` (else neither, as Bounce Light was
/// first built), their knobs after: `_FILL`, `_INDOOR` (the exposure
/// indoors), `_KEY`; Torches Only's as the place at `at` (world, x, z) has
/// them (`darkzones`: Klick'Anon's, Guk's), before the knobs given. Needs
/// Dynamic Lighting, Sun Shadows and Ray Tracing on, Light Shadows off (the
/// receivers it changes).
fn gi_from_env(at: Option<(i32, f32, f32)>) -> Option<(u32, render::rt::Gi)> {
    let mode = match std::env::var("EQOA_GI").ok()?.as_str() {
        "sky" | "1" => render::rt::GiMode::Sky,
        "bounce" | "2" => render::rt::GiMode::Bounce,
        _ => return None,
    };
    let f = |k: &str, d: f32| std::env::var(format!("EQOA_GI_{k}")).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
    let mut g = render::rt::Gi::with(mode);
    match std::env::var("EQOA_GI_DARK").as_deref() {
        Ok("fill") => g = g.dark(render::rt::Dark::Fill),
        Ok("torches") => g = g.dark(render::rt::Dark::Torches),
        _ => {}
    }
    if let Some((w, x, z)) = at {
        g = crate::darkzones::at_place(g, w, x, z);
    }
    g.indoor = f("INDOOR", g.indoor);
    g.key = f("KEY", g.key);
    g.light.fill = f("FILL", g.light.fill);
    g.strength = f("STRENGTH", g.strength);
    g.radius = f("RADIUS", g.radius);
    let l = &mut g.light;
    l.exposure = f("EXPOSURE", l.exposure);
    l.sky = f("SKY", l.sky);
    l.sun = f("SUN", l.sun);
    l.points = f("POINTS", l.points);
    l.emissive = f("GLOW", l.emissive);
    l.reach = f("REACH", l.reach);
    l.balance = f("BALANCE", l.balance);
    g.debug = f("DEBUG", 0.0) as u32;
    Some((f("FRAMES", 24.0).max(1.0) as u32, g))
}

/// Where a shot's walk stands, for Dark Places' zones (`darkzones`): its
/// world by its file's name, at `EQOA_SPAWN`'s x and z, else the server's
/// place; `None` for a shot of no walk or of no world.
fn shot_place(lib: &Library, source: &Source) -> Option<(i32, f32, f32)> {
    let Source::Walk { file, spawn, .. } = source else { return None };
    let world = crate::darkzones::world_of_file(lib.file_name(*file))?;
    let given: Vec<f32> = std::env::var("EQOA_SPAWN").ok().map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect()).unwrap_or_default();
    match (given.as_slice(), spawn) {
        ([x, z, ..], _) => Some((world, *x, *z)),
        (_, Some(s)) => Some((world, s.pos[0], s.pos[2])),
        _ => None,
    }
}

/// The window's picture this frame, or the offscreen one; none covered.
fn window_view(frame: &Option<wgpu::SurfaceTexture>, offscreen: &Option<wgpu::Texture>) -> Option<wgpu::TextureView> {
    let t = frame.as_ref().map(|f| &f.texture).or(offscreen.as_ref())?;
    Some(t.create_view(&Default::default()))
}

/// What a new renderer's graphics refused of it (Improved Sky, on a page's
/// WebGL2): said, and left off.
fn say_refused(renderer: &mut Renderer) {
    for r in renderer.refusals() {
        crate::say(&format!("graphics refused by the browser's WebGL2: {r}"));
        #[cfg(target_arch = "wasm32")]
        {
            let (what, why) = r.split_once(": ").unwrap_or((r.as_str(), ""));
            crate::web::problem("sky", &format!("{what} left off: this browser's graphics (WebGL2) would not take it ({why}). The rest of the game draws as before."));
        }
    }
}

/// The texture an `EQOA_OFFSCREEN` run draws into (read back for
/// `EQOA_SHOTS`).
fn offscreen_target(device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen"),
        size: wgpu::Extent3d { width: config.width, height: config.height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: config.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// `EQOA_SHOTS`: the shots due at `now` taken off the offscreen target,
/// each once.
fn shoot(shots: &mut Vec<(i64, String)>, g: &Gfx, now: i64, what: &str) {
    let due: Vec<String> = shots.iter().filter(|s| s.0 <= now).map(|s| s.1.clone()).collect();
    if due.is_empty() {
        return;
    }
    shots.retain(|s| s.0 > now);
    let Some(t) = &g.offscreen else {
        crate::say("EQOA_SHOTS needs EQOA_OFFSCREEN");
        return;
    };
    let rgba = read_back(&g.device, &g.queue, t);
    for f in due {
        match write_png(&f, g.config.width, g.config.height, &rgba) {
            Ok(()) => crate::say(&format!("shot {f} at {now} ms ({what})")),
            Err(e) => crate::say(&format!("shot {f}: {e}")),
        }
    }
}

/// A texture's RGBA8 rows, read back (waits for the GPU).
fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<u8> {
    let (w, h) = (t.width(), t.height());
    let row = (w * 4).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("shot"), size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map the shot"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let data = buf.slice(..).get_mapped_range().expect("the shot's bytes");
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        out.extend_from_slice(&data[y * row as usize..y * row as usize + w as usize * 4]);
    }
    out
}

pub(crate) fn write_png(path: &str, w: u32, h: u32, rgba: &[u8]) -> Result<(), Error> {
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// The bestiary's keys on the keyboard (`bestiaryplay`): the arrows left and
/// right its pages, Escape or Backspace its close (triangle).
pub(crate) fn bestiary_key_of(key: &Key) -> Option<i32> {
    use crate::startmenu::keys as K;
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
        Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
        Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
        _ => None,
    }
}

/// A mercenary's windows' keys on the keyboard (`mercplay`): its spell book
/// (mode 62) as the player's spell book (mode 5) takes them, the arrows
/// left and right its tabs and Page Up and Down the description's lines;
/// its inventory (mode 61) as the start menu's item menu does.
pub(crate) fn merc_key_of(key: &Key, mode: i32) -> Option<i32> {
    use crate::startmenu::keys as K;
    let spells = mode == 62; // mercplay::SPELLS_MODE
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(K::UP),
        Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
        Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
        Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
        Key::Named(NamedKey::PageUp) if spells => Some(142),
        Key::Named(NamedKey::PageDown) if spells => Some(143),
        // the spell window's Sets (L2, the game's Z)
        Key::Character(c) if spells && c.eq_ignore_ascii_case("z") => Some(141),
        Key::Named(NamedKey::Enter) => Some(K::CROSS),
        Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
        Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
        _ => None,
    }
}

/// The corpse, merchant and trade windows' keys (modes 1, 10, 15, 16) on
/// the keyboard, as the game's keys and pad buttons: the arrows the d-pad,
/// Enter or E ✕, Escape or Backspace △, Q □ (a trade's accept, as the
/// game's 81/113), the attack's key (G; Space too while the jump's row has
/// it, `binds::KeyEdge::space_attacks`, which hands it here as G) the game's
/// 32 (a trade's chat line, as R3, Space's in the game's keyboard table) but
/// in the corpse's window, where it is ✕: on the pad the attack (✕) opens a
/// corpse and in its window takes the row chosen (`VIWndList::OnKeyDown`:
/// LEAVE ALL closes it, an item takes it, TAKE ALL takes everything), while
/// 32 there is nothing to the game (`VIWndLoot::OnKeyDown` takes 27, 132 and
/// 134), so the key that opened it did nothing in it (F3 20261029-024647:
/// "spacebar can open loot, it should also allow you to close or loot the
/// items as well").
pub(crate) fn npcw_key_of(key: &Key, mode: i32) -> Option<i32> {
    use crate::startmenu::keys as K;
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(K::UP),
        Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
        Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
        Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
        Key::Named(NamedKey::Enter) => Some(K::CROSS),
        Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
        Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(113),
        Key::Character(c) if c.eq_ignore_ascii_case("g") && mode == 1 => Some(K::CROSS),
        Key::Character(c) if c.eq_ignore_ascii_case("g") => Some(32),
        Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
        _ => None,
    }
}

/// What the chat line opens with for a key of the trade's or the wager's own
/// window (`Play::window_chat`), as the key opens the chat line in play:
/// Enter empty, `/` with it, T `/tell `, R `/reply ` (with a tell to reply
/// to, `replies`); any other key is the window's.
pub(crate) fn window_chat_key(key: &Key, replies: bool) -> Option<&'static str> {
    match key {
        Key::Named(NamedKey::Enter) => Some(""),
        Key::Character(c) if c.as_str() == "/" => Some("/"),
        Key::Character(c) if c.eq_ignore_ascii_case("t") => Some("/tell "),
        Key::Character(c) if c.eq_ignore_ascii_case("r") && replies => Some("/reply "),
        _ => None,
    }
}

/// The group finder's key for a keyboard's: the note's edit box's while it is
/// typed (its letters come as text), else the window's.
fn group_finder_key_of(key: &Key, typing: bool) -> Option<i32> {
    use crate::startmenu::keys as K;
    if typing {
        return match key {
            Key::Named(NamedKey::Backspace) => Some(8),
            Key::Named(NamedKey::Escape) => Some(27),
            Key::Named(NamedKey::Enter) => Some(13),
            Key::Named(NamedKey::ArrowLeft) => Some(17),
            Key::Named(NamedKey::ArrowRight) => Some(18),
            _ => None,
        };
    }
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(K::UP),
        Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
        Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
        Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
        Key::Named(NamedKey::Enter) => Some(K::CROSS),
        Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
        Key::Named(NamedKey::Tab) => Some(crate::pointer::key::CIRCLE),
        Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
        Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(crate::pointer::key::SQUARE),
        Key::Character(c) if c.eq_ignore_ascii_case("c") => Some(crate::pointer::key::CIRCLE),
        _ => None,
    }
}

/// A key as the game's keyboard gives it (`VIKeyboard::Read`): 13 Enter,
/// 27 Escape, 8 Backspace, 9 Tab, 17-20 the cursor keys (left, right, up,
/// down), 21-24 Page Up, Page Down, End, Home; a character as itself.
fn pregame_key(key: &Key) -> Option<i32> {
    Some(match key {
        Key::Named(NamedKey::Enter) => 13,
        Key::Named(NamedKey::Escape) => 27,
        Key::Named(NamedKey::Backspace) => 8,
        Key::Named(NamedKey::Tab) => 9,
        Key::Named(NamedKey::Space) => 32,
        Key::Named(NamedKey::ArrowLeft) => 17,
        Key::Named(NamedKey::ArrowRight) => 18,
        Key::Named(NamedKey::ArrowUp) => 19,
        Key::Named(NamedKey::ArrowDown) => 20,
        Key::Named(NamedKey::PageUp) => 21,
        Key::Named(NamedKey::PageDown) => 22,
        Key::Named(NamedKey::End) => 23,
        Key::Named(NamedKey::Home) => 24,
        Key::Character(s) => {
            let c = s.chars().next()?;
            if !c.is_ascii() || c.is_ascii_control() {
                return None;
            }
            c as i32
        }
        _ => return None,
    })
}

/// A key from the device's own keyboard (a phone's or a tablet's, in a page:
/// `web::device_keyboard`), which leaves the touch screen's pad where it is,
/// where a keyboard's key hides it.
fn device_keyboard() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::web::device_keyboard();
    #[cfg(target_os = "android")]
    return crate::android::device_keyboard();
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    false
}

/// Name a physical chord as Controls captures it and play dispatches it.
/// While typing, preserve the logical character produced by the keyboard.
pub(crate) fn binding_input_name(logical: &Key, base: Option<&str>, mods: (bool, bool, bool), capture: bool, typing: bool, binds: &crate::binds::Binds, pc: bool) -> Option<String> {
    let plain = crate::binds::name_of(logical)?;
    let (ctrl, alt, shift) = mods;
    if (ctrl || alt || shift) && !typing {
        let combo = crate::binds::combo_name(ctrl, alt, shift, base.unwrap_or(&plain));
        if capture || binds.profile_alias(&combo, pc) != crate::binds::Alias::Same { return Some(combo); }
    }
    Some(plain)
}

/// Resolve the pre-login art and Settings shortcuts, including a remapped chord.
fn title_shortcut(event: &KeyIn, mods: (bool, bool, bool)) -> Option<String> {
    use crate::binds::Alias;
    let plain = crate::binds::name_of(&event.logical_key)?;
    let (ctrl, alt, shift) = mods;
    crate::settings::with_binds(|bindings| {
        let pc = crate::binds::pc_shortcuts();
        let chord = crate::binds::combo_name(ctrl, alt, shift, event.code.and_then(crate::binds::base_name).unwrap_or(&plain));
        let name = if (ctrl || alt || shift) && bindings.profile_alias(&chord, pc) != Alias::Same { chord } else { plain };
        match bindings.profile_alias(&name, pc) {
            Alias::Same => Some(name),
            Alias::To(key) => Some(key.to_string()),
            _ => None,
        }
    })
}

/// A test script's times (`EQOA_COVERED`, `EQOA_UNFOCUS`):
/// `<from>-<to>;...` in ms on the window's clock.
fn ranges_from_env(var: &str) -> Vec<(i64, i64)> {
    std::env::var(var)
        .map(|v| v.split(';').filter_map(|t| t.split_once('-').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)))).collect())
        .unwrap_or_default()
}

/// Whether the touch screen's pad shows from the start: in a page on a
/// touch-first device (`window.eqoaTouchFirst`), on Android, or with
/// `EQOA_TOUCH=1` (and Settings Transfer's device, `acctsettings::Device`).
pub(crate) fn touch_first() -> bool {
    #[cfg(target_arch = "wasm32")]
    if crate::web::touch_first() {
        return true;
    }
    cfg!(target_os = "android") || std::env::var("EQOA_TOUCH").is_ok_and(|v| v == "1")
}

/// A key as the keyboard's dispatch takes it (`App::keyboard`): what it reads
/// of winit's `KeyEvent`, so the client can send it a key of its own, which
/// winit gives no way to make.
#[derive(Clone, Debug, PartialEq)]
struct KeyIn {
    logical_key: Key,
    state: ElementState,
    repeat: bool,
    text: Option<winit::keyboard::SmolStr>,
    code: Option<KeyCode>,
}

#[derive(Eq, Hash, PartialEq)]
enum PressKey {
    Physical(KeyCode),
    Logical(String),
}

impl KeyIn {
    fn of(e: &KeyEvent) -> KeyIn {
        let code = match e.physical_key {
            winit::keyboard::PhysicalKey::Code(c) => Some(c),
            _ => None,
        };
        KeyIn { logical_key: e.logical_key.clone(), state: e.state, repeat: e.repeat, text: e.text.clone(), code }
    }

    /// The key `binds::name_of` names `name`, pressed or let go by the client
    /// itself: no repeat, no text.
    fn named(name: &str, down: bool) -> KeyIn {
        KeyIn { logical_key: crate::binds::key_of(name), state: if down { ElementState::Pressed } else { ElementState::Released }, repeat: false, text: None, code: None }
    }

    /// Text the system's input method finished, as a key that types it.
    #[cfg(any(test, target_os = "linux", target_os = "macos", windows))]
    fn typed(text: &str) -> KeyIn {
        KeyIn { logical_key: Key::Character(text.into()), state: ElementState::Pressed, repeat: false, text: Some(text.into()), code: None }
    }

    /// In play, a key of a layout with no Latin letters (Russian; and
    /// Turkish's two i's) as the US layout's in its place, where it did
    /// nothing: without it such a player walks only after changing the
    /// keyboard's language, and changes it back for each line of chat. A key
    /// the player bound (`bound`), and any that types a Latin letter or a
    /// mark, is as it was.
    fn by_place(self, bound: impl Fn(&str) -> bool) -> KeyIn {
        let Key::Character(c) = &self.logical_key else { return self };
        if !c.chars().next().is_some_and(|c| c as u32 >= 0x370 || matches!(c, 'ı' | 'İ')) || crate::binds::name_of(&self.logical_key).is_some_and(|n| bound(&n)) {
            return self;
        }
        match self.code.and_then(crate::binds::base_name) {
            Some(name) => KeyIn { logical_key: crate::binds::key_of(name), text: None, ..self },
            None => self,
        }
    }

    /// A release can carry a different logical key or no key name at all.
    /// Find the press by its physical key code when one is available.
    fn binding_name(
        &self,
        names: &mut std::collections::HashMap<PressKey, String>,
        name_for_press: impl FnOnce() -> Option<String>,
    ) -> Option<String> {
        let plain = crate::binds::name_of(&self.logical_key);
        let own = self.code.map(PressKey::Physical).or_else(|| plain.clone().map(PressKey::Logical))?;
        if self.state == ElementState::Released {
            return names.remove(&own).or(plain);
        }
        if self.repeat
            && let Some(name) = names.get(&own)
        {
            return Some(name.clone());
        }
        let name = name_for_press()?;
        names.insert(own, name.clone());
        Some(name)
    }

    /// Keep the text of an unmapped press. Gameplay repeats and releases
    /// use the action that received the original press.
    fn bound(self, from: &str, to: &str, typing: bool) -> Self {
        if self.state == ElementState::Pressed && from == to
            && (!self.repeat || typing || crate::binds::name_of(&self.logical_key).as_deref() == Some(to))
        {
            self
        } else {
            Self { logical_key: crate::binds::key_of(to), text: None, ..self }
        }
    }
}

/// An input method's event with an edit box up for it or not (`up`): what it
/// shows kept for the box (`ime::compose`), and the key that types what it
/// finished. With no box up, nothing: a method turned off with text half made
/// may still hand it over.
#[cfg(any(test, target_os = "linux", target_os = "macos", windows))]
fn ime_text(e: &winit::event::Ime, up: bool) -> Option<KeyIn> {
    use winit::event::Ime;
    match e {
        Ime::Preedit(text, cursor) if up => crate::ime::compose(text, *cursor),
        _ => crate::ime::compose("", None),
    }
    match e {
        Ime::Commit(text) if up && !text.is_empty() => Some(KeyIn::typed(text)),
        _ => None,
    }
}

/// A key's name in the held set (`App::held`): the cursor block's, Space
/// and Shift by name, a character as itself in lower case.
fn held_name(k: &Key) -> Option<String> {
    Some(match k {
        Key::Named(NamedKey::Shift) => "shift".to_string(),
        Key::Named(NamedKey::Space) => "space".to_string(),
        Key::Named(NamedKey::ArrowLeft) => "left".to_string(),
        Key::Named(NamedKey::ArrowRight) => "right".to_string(),
        Key::Named(NamedKey::ArrowUp) => "up".to_string(),
        Key::Named(NamedKey::ArrowDown) => "down".to_string(),
        Key::Named(NamedKey::PageUp) => "pageup".to_string(),
        Key::Named(NamedKey::PageDown) => "pagedown".to_string(),
        Key::Named(NamedKey::End) => "end".to_string(),
        Key::Named(NamedKey::Home) => "home".to_string(),
        Key::Character(c) => c.to_lowercase(),
        _ => return None,
    })
}

/// `EQOA_BODY=<DictID>` (hex, 0x optional): the body a walk shot plays,
/// the human's (`HUMAN`) unless said. With `EQOA_JUMP`, as on a server with
/// jumps: a body the race table lists falls and lands as it has it
/// (`raceemote::grant_air`); with `EQOA_SWIM`, as on a server with races of
/// its own: one with no swim of its own swims as the human (`raceemote::put_swim`).
pub fn shot_body() -> u32 {
    std::env::var("EQOA_BODY").ok().and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok()).unwrap_or(HUMAN as u32)
}

/// The walker's controls from the keys `held` (by their default names, the
/// Controls page's moves undone): W/S forward, A/D strafe, I/J/K/L a right
/// stick. With `ad_turn` (A/D Keys at Turn, petition 2909, and the mouse not
/// steering) A and D are the right stick's push to the side too: first person
/// and the Follow camera turn the body, the orbits swing round. It is the push
/// D makes, the one that turns the view to the right: in the orbits the
/// stick's own push to the right turns it to the left, which J and L keep, and
/// a player whose D turned left (Live petition 7854) had to turn the Camera
/// Pitch Axis round, and the mouse with it.
pub(crate) fn key_controls(held: impl Fn(&str) -> bool, ad_turn: Option<f32>) -> Controls {
    let k = |a: &str, b: &str| held(a) as i32 as f32 - held(b) as i32 as f32;
    if let Some(right) = ad_turn {
        return Controls { fwd: k("w", "s"), strafe: 0.0, orbit: (k("l", "j") + k("d", "a") * right).clamp(-1.0, 1.0), pitch: k("k", "i") };
    }
    Controls { fwd: k("w", "s"), strafe: k("d", "a"), orbit: k("l", "j"), pitch: k("k", "i") }
}

/// `EQOA_WALK=fwd,strafe,orbit,ms[;...]`: each set of controls held for its
/// ms, one after another, then none (`shot`'s script, in the window too).
fn walk_script() -> Option<Vec<(Controls, i64)>> {
    std::env::var("EQOA_WALK").ok().map(|w| {
        let mut end = 0;
        w.split(';')
            .filter_map(|seg| {
                let v: Vec<f32> = seg.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                (v.len() == 4).then(|| {
                    end += v[3] as i64;
                    (Controls { fwd: v[0], strafe: v[1], orbit: v[2], pitch: 0.0 }, end)
                })
            })
            .collect()
    })
}

/// `Perf::mark`, when measuring.
fn mark(perf: &mut Option<Perf>, phase: usize) {
    if let Some(p) = perf {
        p.mark(phase);
    }
}

/// Frames drawn so far (the browser page's rate readout).
pub static FRAMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Apply the world lighting options before an offscreen capture uploads its zones.
fn configure_world_renderer(renderer: &mut Renderer, device: &wgpu::Device, adapter: &wgpu::Adapter) {
    let c = crate::settings::client();
    renderer.set_dynamic_lighting(device, c.dynamic_lighting);
    renderer.set_sun_shadows(device, c.sun_shadows);
    renderer.set_ray_tracing(device, c.ray_tracing);
    renderer.set_light_shadows(device, c.light_shadows);
    renderer.set_shadow_distance(crate::settings::shadow_scale());
    renderer.set_ps2_sums(render::fog16::supported(adapter));
    renderer.set_ps2_sequential(fog_sequential());
    renderer.set_ps2_particles(c.ps2_particles);
}

/// `EQOA_FOG16=sequential` (natively): the ground fog a PS2 frame keeps drawn
/// a fan at a time, the GS's arithmetic exactly (`render::fog16`'s reference,
/// to measure its sums against: slow).
fn fog_sequential() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    return std::env::var("EQOA_FOG16").is_ok_and(|v| v == "sequential");
    #[cfg(target_arch = "wasm32")]
    false
}

/// The options' Texture Filtering and HDR Lighting (`render::set_anisotropy`,
/// `render::set_hdr`), the world's from this frame, and its Edge Smoothing
/// and Glow (`render::finish`) over the world's scene (`world`: not the
/// loading screen's gears).
fn image_finish(r: &mut render::Renderer, world: bool) {
    let c = crate::settings::client();
    render::set_anisotropy(c.texture_filtering);
    render::set_hdr(c.hdr_lighting);
    r.material_detail = world && c.material_detail;
    // Advanced Weather soaks the ground itself (`render::tempest`)
    if !world || !c.wet_surfaces || crate::tempest::on() {
        r.wetness = 0.0;
    }
    r.curve.finish.set(world && c.edge_smoothing, if world { c.glow } else { render::finish::GlowLook::Off });
    // and a glass of New Year's champagne (`newyear`)
    r.curve.finish.woozy = if world { crate::newyear::woozy(c.screen_shake) } else { None };
}

/// What a page's WebGL2 refused of the lighting and the weather since last
/// asked: said, and left off (`Renderer::refusals`).
fn say_refusals(r: &mut Renderer) {
    for r in r.refusals() {
        crate::say(&format!("lighting refused by the browser's WebGL2: {r}"));
        #[cfg(target_arch = "wasm32")]
        {
            let (what, why) = r.split_once(": ").unwrap_or((r.as_str(), ""));
            crate::web::problem(
                "lighting",
                &format!("{what} left off: this browser's graphics (WebGL2) would not take it ({why}). The rest of the game draws as before."),
            );
        }
    }
}

/// Advanced Weather (`tempest`) for the frame `view`: the storm and the
/// shelter map to the renderer, or none.
fn storm_to(r: &mut Renderer, weather: Option<&mut crate::weather::Weather>, view: &View) {
    let storm = weather.as_deref().and_then(|w| w.tempest.storm(view));
    if storm.is_some()
        && let Some(cells) = weather.and_then(|w| w.tempest.shelter.take_new(r.tempest.unsheltered()))
    {
        r.tempest.set_shelter(cells);
    }
    r.tempest.set(storm);
}

/// The options' Ambient Occlusion, unless `EQOA_AO` (in a page, `?ao=`)
/// names a mode instead: on, off, factor (the factor alone), depth or
/// normals (`render::ao::Mode`). `EQOA_AO_RADIUS` and `EQOA_AO_INTENSITY`
/// (`?ao_radius=`, `?ao_intensity=`) change those two, for tuning.
fn ambient_occlusion() -> render::ao::Settings {
    use render::ao::{Mode, Settings};
    static GIVEN: std::sync::OnceLock<(Option<Mode>, Settings)> = std::sync::OnceLock::new();
    let (mode, s) = *GIVEN.get_or_init(|| {
        #[cfg(target_arch = "wasm32")]
        let value = |name: &str| crate::web::page_value(name);
        #[cfg(not(target_arch = "wasm32"))]
        let value = |name: &str| std::env::var(format!("EQOA_{}", name.to_uppercase())).ok();
        let number = |name: &str, default: f32| value(name).and_then(|v| v.parse().ok()).unwrap_or(default);
        let s = Settings { radius: number("ao_radius", Settings::RADIUS), intensity: number("ao_intensity", Settings::INTENSITY), ..Settings::OFF };
        (value("ao").and_then(|v| Mode::named(&v)), s)
    });
    let chosen = if crate::settings::client().ambient_occlusion { Mode::On } else { Mode::Off };
    Settings { mode: mode.unwrap_or(chosen), ..s }
}

/// Where one view of the world is drawn: the window's, or an eye's. `format`
/// is the renderer's (`Renderer::format`: its pipelines are made for it).
#[derive(Clone, Copy)]
pub(crate) struct WorldTarget<'a> {
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub size: (u32, u32),
    pub format: wgpu::TextureFormat,
}

/// What a frame's world is drawn from, the same for each eye.
pub(crate) struct WorldFrame<'a> {
    pub items: &'a [render::Draw<'a>],
    pub textures: &'a render::Textures<'a>,
    pub sky: &'a [render::billboard::Batch],
    pub batches: &'a [render::billboard::Batch],
    /// The world, not the loading screen's gears.
    pub world: bool,
}

/// The 3D world into `t` through `view`: the models, the sky's billboards,
/// the decorations, the effect volumes, the particles and the shadows (the
/// last four through `billboards`, none without it), and with `plates` the
/// names over heads. What is left of the curve's passes is the caller's.
#[allow(clippy::too_many_arguments)]
fn draw_world(
    r: &mut Renderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    enc: &mut wgpu::CommandEncoder,
    t: &WorldTarget,
    view: &View,
    billboards: Option<crate::vr::eyes::Camera>,
    w: &WorldFrame,
    plates: bool,
) {
    debug_assert_eq!(t.format, r.format(), "the renderer's pipelines are for its own format");
    r.draw(queue, enc, t.color, t.depth, view, w.items);
    if let Some(c) = billboards.as_ref().filter(|_| !r.submerged()) {
        r.draw_sky_billboards(device, queue, enc, t.color, t.depth, c.sky_view(), c.lens, w.sky, w.textures);
    }
    // a server's decorations' cords and presents, solid, with the
    // world: before the effect volumes and the name plates, which
    // they painted over when drawn after them
    match &billboards {
        Some(c) => r.draw_decor(device, queue, enc, t.color, t.depth, c.view, c.proj, w.textures),
        None => r.set_decor(Default::default()),
    }
    // the effect volumes' fans, then the particles over them,
    // all in the scene (the Brightness curve takes them too)
    let finishing = r.curve.finishing();
    let stormy = w.world && r.tempest.over_plates();
    let diving = w.world && r.under.is_some();
    if w.world {
        r.draw_fans(device, queue, enc, t.color, t.depth, view);
        // the name plates where VIScene::Render draws them: the
        // particles and the rest after, over them; with Edge
        // Smoothing or Glow after their passes, over the
        // particles, so a name is neither blurred nor glows
        if !finishing && !stormy && !diving && plates {
            r.draw_plates(device, enc, t.color, t.depth, t.size);
        }
    }
    if let Some(c) = &billboards {
        r.draw_billboards_and_shadows(device, queue, enc, t.color, t.depth, c.view, c.proj, w.batches, w.textures, view);
    }
    // the names over the water are seen from in it (`render::undersea`)
    if w.world {
        r.end_undersea(enc, t.depth);
    }
    // Advanced Weather's air, and past Edge Smoothing what falls in it
    if stormy {
        r.draw_tempest(enc, t.color, t.depth);
    }
    if finishing || stormy {
        r.curve.finish_scene(queue, enc);
        let over = r.curve.scene_now();
        let color = over.as_ref().unwrap_or(t.color);
        if stormy {
            r.draw_tempest_drops(enc, color, t.depth);
        }
        if plates {
            r.draw_plates(device, enc, color, t.depth, t.size);
        }
    } else if diving && plates {
        r.draw_plates(device, enc, t.color, t.depth, t.size);
    }
}

/// The 2D layer over `color` (`size`, laid out on a `window` one): the screen's
/// text, then the minimap (`map::mini`: over the names, under the HUD and its
/// windows), then the HUD, a mercenary's portrait and the map up. The encoder
/// given back follows `enc`, which may have been submitted.
#[allow(clippy::too_many_arguments)]
fn draw_flat(
    r: &Renderer,
    play: Option<&crate::play::Play>,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut enc: wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    window: (u32, u32),
    size: (u32, u32),
) -> wgpu::CommandEncoder {
    r.draw_text_around(device, &mut enc, color, depth, size, |enc| {
        if let Some(p) = play {
            p.map.draw_mini(device, enc, color, depth, window, size);
        }
    });
    if let Some(p) = play.filter(|p| p.mercenary_portrait_visible()) {
        // The preview writes the renderer's camera uniform: a view of
        // its own, so that write cannot change the world's camera.
        render::pieces::next_view(device, queue, &mut enc);
        p.draw_mercenary_portrait(r, device, queue, &mut enc, color, depth, size);
    }
    // the map up, over the whole frame (laid out on the window
    // as the minimap is)
    if let Some(p) = play {
        p.map.draw(device, &mut enc, color, depth, window, size);
    }
    // and the touch pad over it, while the map is up (`Ui::lifted`)
    if let Some(range) = r.ui.as_ref().and_then(|u| u.lifted.clone()) {
        r.draw_ui(device, &mut enc, color, depth, size, range);
    }
    enc
}

/// The world drawn for each of `rig`'s eyes into its target, the left first,
/// `view` the frame's (its lights, fog and eye). Each eye is a view of its own
/// (`render::pieces::next_view`), as the next one's uniforms are written over
/// its own; `enc` goes with the first, and the encoder given back follows the last. `particles`: the
/// frame has the billboards' view. `standing` lies before each as it sees it.
#[allow(clippy::too_many_arguments)]
fn draw_eyes(
    r: &mut Renderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut enc: wgpu::CommandEncoder,
    targets: &[WorldTarget; 2],
    rig: &crate::vr::Rig,
    view: &View,
    particles: bool,
    w: &WorldFrame,
    standing: &crate::vr::standing::Standing,
) -> wgpu::CommandEncoder {
    r.curve.set_through(false);
    let (proj, both) = rig.cull();
    for (k, t) in targets.iter().enumerate() {
        let camera = rig.camera(k);
        r.set_eye(k as u32, targets.len() as u32, Some(proj * both));
        let scene = r.curve.scene_target(device, t.size);
        let into = WorldTarget { color: scene.as_ref().unwrap_or(t.color), ..*t };
        let view = camera.view_of(view);
        let to_clip = view.world_to_clip();
        if let Some(text) = r.text.as_mut() {
            text.through = to_clip;
        }
        draw_world(r, device, queue, &mut enc, &into, &view, particles.then_some(camera), w, true);
        r.curve.apply(queue, &mut enc, t.color);
        r.set_overlay(device, queue, view.from_eye(), &standing.rings, w.textures);
        r.draw_before_eye(device, &mut enc, t.color, t.depth, t.size, &standing.seen(&to_clip, t.size));
        render::pieces::next_view(device, queue, &mut enc);
    }
    r.set_eye(0, 1, None);
    enc
}

/// The motion controllers between frames: what they press (`vr::hands`) and
/// where the main one points (`vr::pointer`).
#[derive(Default)]
struct VrHands {
    controls: crate::vr::hands::Controls,
    steady: crate::vr::pointer::Steady,
    /// This frame's, for the pad's port.
    report: crate::input::Report,
    live: bool,
    /// Seen, and the headset not gone since: a pad plugged in, though the
    /// headset's own menu has them for now (the game tells of one pulled out).
    there: bool,
    /// The seat's place in the world the last frame drawn (`vr::Rig::base`).
    base: Option<glam::DMat4>,
    /// The main hand's place and way from the seat.
    aim: Option<(glam::Vec3, glam::Vec3)>,
    /// Pointing at the panel: the pixel, and how far off.
    on_panel: Option<([f32; 2], f32)>,
    /// A creature pointed at.
    over: Option<u32>,
    /// That creature where the world does not hide it: a tick, a gold beam.
    lit: Option<u32>,
    /// In a world with no mouse (`App::pointer_shut`): it points at nothing
    /// but the update's notice.
    shut: bool,
    looked: Option<Instant>,
    /// How far off the world is solid that way.
    solid: Option<f32>,
    /// The trigger's press, whose it is until it is let go.
    pull: Option<Hold>,
    /// The head's place from the seat, and the way it looks.
    head: Option<(glam::Vec3, glam::Vec3)>,
    /// The panel this frame.
    board: Option<crate::vr::pointer::Board>,
    /// The spell ring up: its page, the slot picked and its place from the seat.
    ring: Option<(crate::vr::ring::Page, Option<usize>, glam::Vec3)>,
    /// `EQOA_VR_HANDS`
    script: Option<crate::vr::hands::Script>,
}

/// The headset's View Lock and Voice Commands between frames (`vr::lock`,
/// `vr::voice`).
#[derive(Default)]
struct VrExtras {
    held: crate::vr::lock::Held,
    talk: crate::vr::voice::Talk,
    /// The voice key is down, and the motion controllers' button.
    key: bool,
    hand: bool,
    /// The motion controllers' stick is up, as it jumps (`App::jump_held`).
    jump: bool,
    /// A command's pad button, and until when it is tapped.
    tap: Option<(u16, i64)>,
    /// `EQOA_VOICE=<phrase>@<ms>[;...]`: commands as if they were heard then,
    /// for a scripted run (Voice Commands on or off, no microphone).
    script: Vec<(i64, usize)>,
}

impl VrExtras {
    fn from_env() -> VrExtras {
        let all = std::env::var("EQOA_VOICE").unwrap_or_default();
        let one = |s: &str| {
            let (say, at) = s.rsplit_once('@')?;
            let i = crate::vr::voice::phrases().find(|p| p.1 == say.trim())?.0;
            Some((at.trim().parse().ok()?, i))
        };
        VrExtras { script: all.split(';').filter_map(one).collect(), ..Default::default() }
    }
}

/// How long a command holds its pad button, in ms (`vr::hands`' tap).
const VR_VOICE_TAP: i64 = 70;

impl VrHands {
    /// The controllers and the panel to go by this frame: the headset's
    /// (`seen`); with it gone, none once, or as long as anything of theirs is
    /// still held, so that all of it is let go; then nothing to do.
    fn given(&mut self, seen: Option<(crate::vr::hands::Hands, Option<crate::vr::pointer::Board>)>) -> Option<(crate::vr::hands::Hands, Option<crate::vr::pointer::Board>)> {
        let idle = !self.live && !self.there && self.pull.is_none() && self.aim.is_none();
        self.there &= seen.is_some();
        seen.or((!idle).then(Default::default))
    }

    /// A frame's controllers: what goes on the pad's port, and where the main
    /// hand points; all of it nothing without them.
    fn take(&mut self, now: i64, hands: &crate::vr::hands::Hands, main: crate::vr::hands::Main, place: crate::vr::hands::Place) -> crate::vr::hands::Out {
        use crate::vr::hands::Main;
        let out = self.controls.frame(now, hands, main, place);
        self.report = out.report;
        self.live = hands.live && main != Main::Off;
        self.there = self.live || (self.there && main != Main::Off);
        let aim = hands.hand[(main != Main::Left) as usize].aim.filter(|_| self.live);
        let turn = self.steady.frame(aim.map(|a| a.1));
        self.aim = aim.zip(turn).map(|((at, _), turn)| (at, turn * glam::Vec3::NEG_Z));
        out
    }
}

/// What a press of the trigger holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    /// the screens' before the world, and the update's question
    Host,
    Map,
    Hud,
    Chat,
    Gem,
    /// a click, where it came down
    Click([f32; 2]),
    /// the world's (done as it came down), or nothing's
    Done,
}

/// Voice Commands' ears, where the system has some (`vr::listen`).
fn ears() -> Box<dyn crate::vr::voice::Ears> {
    #[cfg(windows)]
    return Box::new(crate::vr::listen::Mic::open());
    #[cfg(not(windows))]
    Box::new(crate::vr::voice::Deaf::default())
}

/// How far the pointer may slide between a press and its let-go for it to be
/// a click, in the panel's pixels: a trigger's pull moves the hand.
const VR_CLICK_SLIDE: f32 = 36.0;
/// Whether the pointer on the panel is the game's there: on the update's
/// notice (`offer`), or on what else of the game's it is (`ui`), or with a
/// press held (`pull`); in a world with no mouse (`shut`) the notice's alone.
fn vr_takes(shut: bool, pull: Option<Hold>, offer: bool, ui: bool) -> bool {
    offer || if shut { pull == Some(Hold::Host) } else { ui || !matches!(pull, None | Some(Hold::Done)) }
}

/// Whether what is `solid` along the beam hides a creature `there` along it,
/// `body` big: clearly nearer, and not its own body, which is solid too.
fn vr_hidden(there: f32, body: f32, solid: Option<f32>) -> bool {
    solid.is_some_and(|s| s + body.max(2.0) < there)
}

/// The quads of the HUD in the circle `c`, and those of its `pieces` (x0, y0,
/// x1, y1) that come into it, made nothing: a piece goes whole, not cut in
/// two. They keep their places in the list, which others count by.
fn clear_before(quads: &mut [render::ui::Quad], pieces: &[[f32; 4]], c: ([f32; 2], f32)) {
    let gone: Vec<_> = pieces.iter().filter(|r| crate::vr::ring::meets(**r, c)).collect();
    for q in quads {
        let m = [0, 1].map(|k| q.pos.iter().map(|p| p[k]).sum::<f32>() / 4.0);
        let within = |r: &&[f32; 4]| (r[0]..=r[2]).contains(&m[0]) && (r[1]..=r[3]).contains(&m[1]);
        if (m[0] - c.0[0]).hypot(m[1] - c.0[1]) < c.1 || gone.iter().any(|r| within(r)) {
            q.pos = [q.pos[0]; 4];
        }
    }
}

/// How often a creature is looked for along the beam: the search goes over
/// every body in view.
const VR_LOOK_MS: u128 = 50;
/// How far the beam reaches with nothing in its way, in metres.
const VR_BEAM_FAR: f32 = 60.0;

/// A surface and device made before the event loop: a browser's, where the
/// adapter is the canvas's own (WebGL2) and asking for it is asynchronous.
/// `attrs` puts the window on the same canvas.
pub struct PendingGfx {
    pub attrs: winit::window::WindowAttributes,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// the adapter can add up the ground fog's sums (`render::fog16`)
    pub ps2_sums: bool,
    /// a lost device's replacement on a fresh canvas (`web::remake`'s
    /// fallback to WebGL2): the window made again on it from `attrs`
    pub new_window: bool,
}

struct Gfx {
    pc_cursor: Option<(crate::pc_cursor::Choice, bool)>,
    window: Arc<Window>,
    /// None under `EQOA_OFFSCREEN`: frames go to `offscreen` and are never
    /// presented.
    surface: Option<wgpu::Surface<'static>>,
    offscreen: Option<wgpu::Texture>,
    /// The last offscreen frame's submission, waited for before the next is
    /// sent (one frame in flight, as a swap chain keeps it).
    in_flight: Option<wgpu::SubmissionIndex>,
    /// The two eyes' pictures, while the world is drawn for two (`vr`).
    pair: Option<crate::vr::pair::Pair>,
    /// The 2D layer's panel before them, and whether the last frame's 2D layer
    /// was laid out on it (`hud_size`).
    panel: Option<crate::vr::panel::Panel>,
    on_panel: bool,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth: wgpu::TextureView,
    renderer: Renderer,
    models: Vec<GpuModel>,
    /// The window's title as last set (`title`).
    title: String,
    /// The present modes the surface offers (none offscreen or in a page),
    /// for VSync to pick from (`present_mode`).
    present_modes: Vec<wgpu::PresentMode>,
    /// The window's size changed (`resize`): `config` has the new one, and
    /// the surface and `depth` take it as the next frame drawn begins
    /// (`apply_size`).
    resized: bool,
    /// The window's whole size while the frame is drawn in its top, less
    /// than the window (Android: above the device's keyboard,
    /// `fit_keyboard`); None while the frame is the window's size.
    whole: Option<(u32, u32)>,
    /// Where the window's surface stands (`surface`): acquired from only once
    /// configured without an error.
    surface_state: crate::surface::State,
    /// When a surface that failed to be made again may be tried again
    /// (`surface::RETRY`).
    surface_retry: Option<Instant>,
    /// The surface was just made again (`remake_surface`): its configuring says so in the log.
    remade: bool,
    /// The instance the surface was made on, natively, to make it again from
    /// the window (`remake_surface`).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    instance: Option<wgpu::Instance>,
}

/// Android: the activity's side of the window (`App::android`).
#[cfg(target_os = "android")]
#[derive(Default)]
struct AndroidWindow {
    /// the instance the window's surface was made on, to make it again
    /// after the background (`App::android_surface`)
    instance: Option<wgpu::Instance>,
    /// the disc was asked for (the activity's picker)
    disc_asked: bool,
    /// a disc that is not Frontiers, waiting for the player's answer
    disc_asking: Option<String>,
    /// while the activity is hidden, the next frame's time (`App::turn`)
    next_tick: Option<Instant>,
}

/// The present mode for VSync (`settings::vsync`) out of what the surface
/// offers: on, `Fifo` (a frame shown only at the display's refresh, so none
/// tears; every surface has it); off, `Immediate` (shown at once, tearing
/// allowed), else `Mailbox` (the newest frame at the next refresh), else
/// `Fifo`.
pub fn present_mode(offered: &[wgpu::PresentMode], vsync: bool) -> wgpu::PresentMode {
    use wgpu::PresentMode::{Fifo, Immediate, Mailbox};
    match () {
        _ if vsync => Fifo,
        _ if offered.contains(&Immediate) => Immediate,
        _ if offered.contains(&Mailbox) => Mailbox,
        _ => Fifo,
    }
}

/// The window's title (F3 20261023-045744, Liav: several windows told
/// apart): "EQOA <n>", `n` this window's place among the client's windows
/// open, from 1 (`multibox::place`, the order Controller Focus's Auto reads
/// the controllers in), and in the world " - <character>". It never changes
/// while a window stays where it is.
fn title(name: Option<&str>) -> String {
    let n = crate::multibox::place() + 1;
    match name.filter(|s| !s.is_empty()) {
        Some(name) => format!("EQOA {n} - {name}"),
        None => format!("EQOA {n}"),
    }
}

impl Gfx {
    /// What the 2D layer is laid out on: the frame, or for two eyes the panel
    /// before them (`vr::panel`).
    fn hud_size(&self) -> (u32, u32) {
        if self.on_panel { crate::vr::panel::SIZE } else { (self.config.width, self.config.height) }
    }

    /// A point of the window on what the 2D layer is laid out on: its corners
    /// are the panel's.
    fn on_hud(&self, (x, y): (f64, f64)) -> (f64, f64) {
        if !self.on_panel {
            return (x, y);
        }
        let (w, h) = self.hud_size();
        (x * w as f64 / self.config.width.max(1) as f64, y * h as f64 / self.config.height.max(1) as f64)
    }

    /// `on_hud` undone.
    fn from_hud(&self, (x, y): (f64, f64)) -> (f64, f64) {
        if !self.on_panel {
            return (x, y);
        }
        let (w, h) = self.hud_size();
        (x * self.config.width as f64 / w as f64, y * self.config.height as f64 / h as f64)
    }

    /// The window's new size (`Resized`), for the next frame drawn to take
    /// (`apply_size`) rather than at once: configuring the surface sizes a
    /// page's canvas, which clears it, and a browser says the canvas was
    /// resized after the animation frame's drawing and before it paints, so
    /// a canvas configured there was painted empty until a frame was drawn
    /// on it, a frame or more later (a phone's keyboard, coming up for a
    /// chat line and going down after it, resizes the page a step a frame
    /// as it slides: the screen blanked out each time, a player's report of
    /// 2026-11-02, "whenever I type a msg it blanks out the screen
    /// briefly"). Until then the canvas shows the last frame drawn,
    /// stretched to its new size. Natively the same: one configure a frame
    /// drawn, however many sizes the system sent since.
    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        self.whole = None;
        self.renderer.scale.set_into_top(false);
        self.resized = true;
        self.window.request_redraw();
    }

    /// The surface's configuration: the frame's, at the window's whole size
    /// (`whole`: the frame drawn in its top).
    fn surface_config(&self) -> wgpu::SurfaceConfiguration {
        let mut c = self.config.clone();
        if let Some((w, h)) = self.whole {
            c.width = w;
            c.height = h;
        }
        c
    }

    /// Android: the frame drawn above the device's keyboard while it is up
    /// (`keyboard` pixels of the window's bottom, `android::keyboard_height`),
    /// as a page's is when its browser shrinks it for the keyboard: the
    /// frame the window's width and the height above it (never less than a
    /// quarter of the window), laid into the window's top (`Scale::set_into_top`),
    /// the rest black under the keyboard.
    #[cfg(target_os = "android")]
    fn fit_keyboard(&mut self, keyboard: u32) {
        if self.surface.is_none() {
            return;
        }
        let s = self.window.inner_size();
        let (w, h) = (s.width.max(1), s.height.max(1));
        let fh = h.saturating_sub(keyboard).max(h / 4).max(1);
        let whole = (fh != h).then_some((w, h));
        if (self.config.width, self.config.height) != (w, fh) || self.whole != whole {
            self.config.width = w;
            self.config.height = fh;
            self.whole = whole;
            self.renderer.scale.set_into_top(whole.is_some());
            self.resized = true;
            crate::say(&format!("android: the frame {w}x{fh}{}", if whole.is_some() { format!(", above the device's keyboard ({keyboard} high)") } else { String::new() }));
        }
    }

    /// A frame about to be drawn: the surface and the depth buffer at the
    /// window's size, if it changed since the last (`resize`).
    fn apply_size(&mut self) {
        if !std::mem::take(&mut self.resized) {
            return;
        }
        if self.surface.is_some() {
            self.configure_surface();
        }
        self.depth = render::depth_view(&self.device, self.config.width, self.config.height);
    }

    /// VSync on the surface as the Extended page has it now: the present mode
    /// picked again and the surface configured when the row moved (a surface
    /// a page or `EQOA_OFFSCREEN` made is left as it is).
    fn apply_vsync(&mut self) {
        if self.surface.is_none() || self.present_modes.is_empty() {
            return;
        }
        // (a headset paces the loop: the window's copy never waits)
        let vsync = crate::settings::vsync() && !crate::vr::headset::showing();
        let want = present_mode(&self.present_modes, vsync);
        if self.config.present_mode != want {
            self.config.present_mode = want;
            self.configure_surface();
            crate::settings::set_display_refresh(self.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()));
            eprintln!("present mode {want:?} (vsync {})", if vsync { "on" } else { "off" });
        }
    }

    /// Names the window `t` (`title`), only when that is new; in a page the
    /// tab too.
    fn set_title(&mut self, t: String) {
        if self.title != t {
            self.window.set_title(&t);
            #[cfg(target_arch = "wasm32")]
            crate::web::set_title(&t);
            self.title = t;
        }
    }

    /// The window's texture to draw this frame on (`Ok(None)`: frames are
    /// drawn offscreen), or `Err` when it gives none: covered (`Err(true)`:
    /// on macOS wgpu answers `Occluded` at once while no part of the window
    /// can be seen, a full-screen window behind another; `covered`, a test's
    /// script's; minimised, its size nothing, as Windows has it; or a
    /// surface that failed, waiting to be made again), or (`Err(false)`)
    /// timed out, or its surface outdated (configured again), lost or
    /// refusing (made again from the window, `surface`): wgpu waits a second
    /// for one before it says timed out, and a frame that waited so is a
    /// stall's (`stall`). The frame's uploads are submitted all the same:
    /// wgpu keeps every queued write until a submission takes it, and a
    /// window left behind another grew by each frame's until the machine ran
    /// out of memory (F3 20261024-093648: two windows on a Mac).
    fn acquire(&mut self, covered: bool) -> Result<Option<wgpu::SurfaceTexture>, bool> {
        use crate::surface::{Refused, State, Step};
        if self.surface.is_none() && !covered {
            return Ok(None);
        }
        if crate::gpulost::take_surface_failed() {
            self.surface_state = State::Remake;
        }
        let step = if covered { Step::Skip } else { crate::surface::step(self.surface_state, self.window_size(), self.surface_retry.is_none_or(|t| Instant::now() >= t)) };
        match step {
            Step::Skip => {
                self.queue.submit(std::iter::empty());
                return Err(true);
            }
            Step::Remake => {
                crate::freeze::doing("the window's surface made again");
                self.remake_surface()
            }
            Step::Configure => {
                crate::freeze::doing("the window's surface configured");
                self.configure_surface();
            }
            Step::Acquire => {}
        }
        if self.surface_state != State::Ready {
            self.queue.submit(std::iter::empty());
            return Err(true);
        }
        let Some(surface) = &self.surface else { return Ok(None) };
        crate::freeze::doing("the window's next picture");
        #[cfg(not(target_arch = "wasm32"))]
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        // natively, an acquire from a surface never configured panics, with no
        // handler to tell (`surface::is_unconfigured`): caught, the device
        // taken as lost, and its recovery makes the new device and surface
        #[cfg(not(target_arch = "wasm32"))]
        let got = match crate::logfile::caught(|| surface.get_current_texture()) {
            Ok(got) => got,
            Err(m) if crate::surface::is_unconfigured(&m) => {
                let _ = pollster::block_on(scope.pop());
                crate::gpulost::mark("the window's surface was never configured: the device failed its configure unsaid");
                self.surface_state = State::Remake;
                self.surface_retry = Some(Instant::now() + crate::surface::RETRY);
                self.queue.submit(std::iter::empty());
                return Err(true);
            }
            Err(m) => panic!("{m}"),
        };
        #[cfg(target_arch = "wasm32")]
        let got = surface.get_current_texture();
        #[cfg(not(target_arch = "wasm32"))]
        let refused = pollster::block_on(scope.pop());
        #[cfg(target_arch = "wasm32")]
        let refused: Option<wgpu::Error> = None;
        let r = match got {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) if refused.is_none() => return Ok(Some(f)),
            wgpu::CurrentSurfaceTexture::Success(_) | wgpu::CurrentSurfaceTexture::Suboptimal(_) => Refused::Validation,
            wgpu::CurrentSurfaceTexture::Timeout => Refused::Timeout,
            wgpu::CurrentSurfaceTexture::Occluded => Refused::Occluded,
            wgpu::CurrentSurfaceTexture::Outdated => Refused::Outdated,
            wgpu::CurrentSurfaceTexture::Lost => Refused::Lost,
            wgpu::CurrentSurfaceTexture::Validation => Refused::Validation,
        };
        if let Some(e) = &refused {
            self.surface_refused(&format!("acquire: {e}"));
        } else if matches!(r, Refused::Lost | Refused::Validation) {
            self.surface_refused(&format!("acquire: {r:?}"));
        }
        self.queue.submit(std::iter::empty());
        self.surface_state = crate::surface::after_refused(r);
        // outdated: configured again at once, as before
        if self.surface_state == State::Configure && crate::surface::step(State::Configure, self.window_size(), true) == Step::Configure {
            self.configure_surface();
        }
        Err(r == Refused::Occluded)
    }

    /// The window's size, natively (a minimised window's is nothing on
    /// Windows); a page's canvas is taken as it is configured.
    fn window_size(&self) -> (u32, u32) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let s = self.window.inner_size();
            (s.width, s.height)
        }
        #[cfg(target_arch = "wasm32")]
        (self.config.width.max(1), self.config.height.max(1))
    }

    /// The surface configured at the frame's size (`surface_config`), the
    /// error it raises caught (natively, an error scope) and taken as the
    /// surface's to be made again, never a panic (`surface`). A minimised
    /// window's is left to be configured when it has a size. Whether it was.
    fn configure_surface(&mut self) -> bool {
        use crate::surface::State;
        if self.surface.is_none() {
            return false;
        }
        // a surface to be made again is, not configured as it is (`surface::configures`)
        if !crate::surface::configures(self.surface_state) {
            self.remake_surface();
            return self.surface_state == State::Ready;
        }
        let Some(surface) = &self.surface else { return false };
        let c = self.surface_config();
        let size = self.window_size();
        if c.width == 0 || c.height == 0 || size.0 == 0 || size.1 == 0 {
            if self.surface_state == State::Ready {
                self.surface_state = State::Configure;
            }
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        // natively, wgpu-hal's panic for a swap chain still held by a frame
        // (`surface::is_swapchain_held`) is caught: the surface is let go
        // without its teardown (that would panic again), the device taken as
        // lost, and its recovery makes the new device and surface
        #[cfg(not(target_arch = "wasm32"))]
        let held = match crate::logfile::caught(|| surface.configure(&self.device, &c)) {
            Ok(()) => false,
            Err(m) if crate::surface::is_swapchain_held(&m) => true,
            Err(m) => panic!("{m}"),
        };
        #[cfg(target_arch = "wasm32")]
        surface.configure(&self.device, &c);
        #[cfg(not(target_arch = "wasm32"))]
        if held {
            let _ = pollster::block_on(scope.pop());
            if let Some(s) = self.surface.take() {
                std::mem::forget(s);
            }
            crate::gpulost::mark("the window's swap chain was still held by a frame as it was configured");
            self.surface_state = State::Remake;
            self.surface_retry = Some(Instant::now() + crate::surface::RETRY);
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let error = pollster::block_on(scope.pop());
        #[cfg(target_arch = "wasm32")]
        let error: Option<wgpu::Error> = None;
        if let Some(e) = &error {
            self.surface_refused(&format!("configure: {e}"));
        } else if self.remade {
            crate::say(&format!("graphics: the window's surface made again ({}x{})", c.width, c.height));
        }
        self.remade = false;
        self.surface_state = crate::surface::after_configure(error.is_some());
        if error.is_some() {
            self.surface_retry = Some(Instant::now() + crate::surface::RETRY);
        } else {
            self.surface_retry = None;
        }
        error.is_none()
    }

    /// The surface refused a call (`why`): said in the log the first time
    /// of a run of failures, not each second it fails again.
    fn surface_refused(&self, why: &str) {
        if self.surface_state != crate::surface::State::Remake {
            let line = why.split_whitespace().collect::<Vec<_>>().join(" ");
            crate::say(&format!("graphics: the window's surface refused a call ({line}): it is made again"));
        }
    }

    /// A surface made again from the window in place of one lost or refusing
    /// (natively; a page's canvas is configured again), then configured. The
    /// new one is made before the old is let go (a surface failing to be made
    /// keeps the old to try again from), and the old let go before the new
    /// is configured (a window keeps one swap chain).
    fn remake_surface(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(instance) = &self.instance {
            // Android's window takes one surface at a time (`App::remake`)
            #[cfg(target_os = "android")]
            if let Some(old) = self.surface.take()
                && let_go_surface(old)
            {
                crate::gpulost::mark("the window's swap chain was still held by a frame as its surface was made again");
            }
            match instance.create_surface(self.window.clone()) {
                Ok(s) => {
                    if let Some(old) = self.surface.take()
                        && let_go_surface(old)
                    {
                        crate::gpulost::mark("the window's swap chain was still held by a frame as its surface was made again");
                    }
                    self.surface = Some(s);
                }
                Err(e) => {
                    if self.surface_retry.is_none() {
                        crate::say(&format!("graphics: the window's surface could not be made again ({e}): tried again each second"));
                    }
                    self.surface_retry = Some(Instant::now() + crate::surface::RETRY);
                    return;
                }
            }
        }
        // the new surface (a page's canvas: the same one) configured as it is
        self.surface_state = crate::surface::State::Configure;
        self.remade = true;
        self.configure_surface();
    }
}

/// A configured surface let go: natively, wgpu-hal's panic as it tears down
/// a swap chain a frame still holds (`surface::is_swapchain_held`, Heirloom
/// 4150) is caught, the rest of that teardown left undone, and true is
/// returned; any other panic goes on as it was.
fn let_go_surface(old: wgpu::Surface<'static>) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        match crate::logfile::caught(move || drop(old)) {
            Ok(()) => false,
            Err(m) if crate::surface::is_swapchain_held(&m) => true,
            Err(m) => panic!("{m}"),
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        drop(old);
        false
    }
}

/// While a window gives nothing to draw on (`Gfx::acquire`), its frames come
/// at the game's own 30 a second, the game going on, not as fast as they can
/// be skipped.
const HIDDEN_GAP: std::time::Duration = std::time::Duration::from_millis(33);

/// A frame come late while following (a hidden page's ticks held up, a
/// covered or busy window's): each console frame it would step on one steer
/// (`Walker::frames_behind`) is a frame of its own first, with its own
/// `UpdateControls`, the member found where it was then (`Play::follow_back`),
/// as the console would have stepped them. Returns the client for the frame's
/// own (`client`, its follow from where they left the player).
fn follow_catch_up(w: &mut Walker, p: &mut crate::play::Play, sticks: [f32; 4], now: i64, client: crate::controls::Client) -> crate::controls::Client {
    if p.is_dead() || client.follow == crate::controls::Follow::Off {
        return client;
    }
    let behind = w.frames_behind(now, CATCH_UP_FRAMES);
    if behind.is_empty() {
        return client;
    }
    for &t in &behind {
        let me = w.cam.walk.phys.smooth_location().to_array();
        let c = crate::controls::Client { follow: p.follow_back(now - t, me), ..client };
        let changed = w.frame_with(sticks, t, &c, false);
        p.controls_changed(changed);
    }
    // (the follow ended by one of them, or not)
    let me = w.cam.walk.phys.smooth_location().to_array();
    crate::controls::Client { follow: p.follow_back(0, me), run_speed: p.control_client().run_speed, ..client }
}

/// The most console frames a frame come late steps one at a time while
/// following (`Walker::frames_behind`): two seconds of them; a longer gap's
/// earlier frames are one long frame, as before.
const CATCH_UP_FRAMES: usize = 60;

/// When a window that gave nothing to draw on takes its next frame: at
/// `HIDDEN_GAP` with this window's Slow in Background on (the default, as a
/// window merely not in front: `settings::frame_gap`; a GM's petition 1634
/// had it off when a box in the back slowed so far its follow went wrong,
/// before `follow_catch_up`), else at its Frame Rate as in front
/// (`settings::awake_gap`);
/// a hidden page's come from its ticker at `HIDDEN_GAP` (`web::hidden_tick`),
/// none held back.
fn hidden_gap() -> Option<Instant> {
    let gap = if crate::settings::slow_unfocused() { HIDDEN_GAP } else { crate::settings::awake_gap() };
    (!page_hidden()).then(|| Instant::now() + gap)
}

/// Whether the window is a page that is hidden (`web::page_hidden`), or an
/// Android activity paused or without its surface (`android::hidden`): its
/// frames are drawn on nothing, as a covered window's.
fn page_hidden() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::web::page_hidden();
    #[cfg(target_os = "android")]
    return crate::android::hidden();
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    false
}

/// Each frame's CPU time in the world by phase, summed over five seconds:
/// printed under `EQOA_PERF=1` (in a page, `?perf`; `EQOA_QUIT=<s>` ends the
/// run after that many seconds), and this frame's phases for a stall's line
/// (`stall`).
struct Perf {
    /// printed every five seconds
    print: bool,
    since: Instant,
    mark: Instant,
    frames: u32,
    worst: f64,
    /// frames of 50 ms or more, and of 100 ms or more, since `since` (a
    /// texture pack's stand-ins read as they are first drawn stalled them:
    /// `texpack`)
    slow: (u32, u32),
    /// seconds per phase since `since`
    total: [f64; Perf::NAMES.len()],
    /// this frame's seconds per phase (from `begin`), for a stall's line
    /// (`stall`)
    frame: [f64; Perf::NAMES.len()],
    /// the last frame's models and draw calls
    drawn: (u32, u32),
    /// Peak bytes and CPU time for replacement uploads in this interval.
    upload_peak: (u64, f64),
    /// the last frame's start; none after a pause (the pregame, a hidden
    /// window), and the next frame then starts the five seconds again
    last_start: Option<Instant>,
}

impl Perf {
    const NAMES: [&str; 21] = [
        "stream", "walk", "play", "pose", "zones", "sound", "weather", "particles", "lights", "acquire", "hud", "encode", "submit",
        "gpu wait", "volumes", "flora", "shadows", "pads", "textures", "packets", "creatures",
    ];

    /// Always made; printed under `EQOA_PERF` (`?perf`).
    fn from_env() -> Option<Perf> {
        #[cfg(target_arch = "wasm32")]
        let on = crate::web::page_flag("perf");
        #[cfg(not(target_arch = "wasm32"))]
        let on = std::env::var_os("EQOA_PERF").is_some();
        Some(Perf::new(on))
    }

    fn new(print: bool) -> Perf {
        let now = Instant::now();
        Perf { print, since: now, mark: now, frames: 0, worst: 0.0, slow: (0, 0), total: [0.0; Perf::NAMES.len()], frame: [0.0; Perf::NAMES.len()], drawn: (0, 0), upload_peak: (0, 0.0), last_start: None }
    }

    /// Five seconds begun again at `now`.
    fn restart(&mut self, now: Instant) {
        *self = Perf { since: now, mark: now, last_start: self.last_start, ..Perf::new(self.print) };
    }

    fn begin(&mut self) {
        let now = Instant::now();
        if self.last_start.is_none() {
            self.restart(now);
        }
        self.mark = now;
        self.frame = [0.0; Perf::NAMES.len()];
    }

    /// A frame not drawn in the world (the pregame's, a hidden window's):
    /// the next one drawn starts the five seconds again.
    fn away(&mut self) {
        self.last_start = None;
    }

    /// The time since the last mark goes to phase `i`.
    fn mark(&mut self, i: usize) {
        crate::freeze::passed(Perf::NAMES[i]);
        let now = Instant::now();
        let t = (now - self.mark).as_secs_f64();
        self.total[i] += t;
        self.frame[i] += t;
        self.mark = now;
    }

    fn split_play(&mut self, times: crate::play::FrameTimings) {
        for (phase, took) in [(19, times.packets), (20, times.creatures)] {
            self.total[2] -= took;
            self.frame[2] -= took;
            self.total[phase] += took;
            self.frame[phase] += took;
        }
    }

    /// This frame's phases so far, by name (`stall::Watch::end`).
    fn frame_phases(&self) -> Vec<(&'static str, f64)> {
        Perf::NAMES.iter().copied().zip(self.frame).collect()
    }

    fn end(&mut self, frame_start: Instant) {
        crate::freeze::in_world();
        self.frames += 1;
        let took = frame_start.elapsed().as_secs_f64();
        self.worst = self.worst.max(took);
        self.slow.0 += (took >= 0.05) as u32;
        self.slow.1 += (took >= 0.1) as u32;
        self.last_start = Some(frame_start);
        let span = self.since.elapsed().as_secs_f64();
        if span < 5.0 {
            return;
        }
        if self.print {
            let n = self.frames as f64;
            let cpu: f64 = self.total.iter().sum();
            let phases: Vec<String> = Perf::NAMES
                .iter()
                .zip(&self.total)
                .filter(|(_, t)| **t * 1e3 / n >= 0.005)
                .map(|(name, t)| format!("{name} {:.2}", t * 1e3 / n))
                .collect();
            crate::say(&format!(
                "perf: {:.1} fps, cpu {:.2} ms/frame (worst {:.1}, {} of 50 ms or more, {} of 100), {} models in {} draws: {}",
                n / span,
                cpu * 1e3 / n,
                self.worst * 1e3,
                self.slow.0,
                self.slow.1,
                self.drawn.0,
                self.drawn.1,
                phases.join(", ")
            ));
            // and what Ray Tracing traced through (`render::rt`)
            if let Some(t) = render::rt::last() {
                crate::say(&format!(
                    "perf: ray tracing {} instances ({} groups', {} models'), {} bottom levels built, {} posed, update {} us (builds {} us)",
                    t.instances, t.group_instances, t.model_instances, t.built, t.posed, t.update_us, t.tlas_us
                ));
            }
            // a texture pack's memory with it (`texpack`)
            if let Some(p) = crate::texpack::pack() {
                let (m, s) = (render::pack_memory(), p.stats());
                crate::say(&format!(
                    "perf: pack textures {} MB ({} of them, {} let go), memory {} MB ({} files, {} BCn, {} MB mapped), {} cached, {} decoded, {} queued, upload peaks {:.2} MiB and {:.2} ms/frame",
                    m.used >> 20, m.textures, m.evicted, s.ram_used >> 20, s.ram_files, s.compressed, s.ram_shared >> 20, s.cached, s.decoded, s.queued,
                    self.upload_peak.0 as f64 / (1 << 20) as f64, self.upload_peak.1 * 1000.0
                ));
            }
        }
        self.restart(Instant::now());
    }
}

struct App {
    lib: Library,
    source: Source,
    bounds: (Vec3, Vec3),
    summary: String,
    camera: Camera,
    drag: Option<(f64, f64)>,
    cursor: (f64, f64),
    held: HashSet<String>,
    last: Instant,
    walker: Option<Walker>,
    /// On a server: the session and the entities it brings.
    play: Option<crate::play::Play>,
    /// The walk's zones, streamed around the character.
    streamer: Option<Streamer>,
    /// The game's sound, once walking (`EQOA_AUDIO=0`: driven, not heard).
    sound: Option<crate::sound::Sound>,
    /// The walking character's sounds, shared while it is the character.
    walker_sounds: Vec<u32>,
    /// Dark Places' Torches Only as the named zone the player stands in has
    /// it, eased from one place's to the next (`darkzones`: Klick'Anon's, Guk's).
    dark_ease: crate::darkzones::Ease,
    /// The world's particles, and this frame's billboards.
    particles: Option<crate::particles::Particles>,
    /// The particles of the items in creatures' hands.
    held_fx: Option<crate::particles::Held>,
    batches: Vec<render::billboard::Batch>,
    /// The effect volumes round the walk (`fx.rs`).
    fx: Option<crate::fx::Fx>,
    /// The radial flora round the walk (`flora.rs`).
    flora: Option<crate::flora::Flora>,
    /// The characters' blob shadows (`shadows.rs`).
    shadows: crate::shadows::Shadows,
    /// Extended's Footprints (`footprints.rs`).
    footprints: crate::footprints::Footprints,
    /// The sky and the weather (made once, kept across worlds as the
    /// scene's is), and this frame's sky billboards.
    weather: Option<crate::weather::Weather>,
    sky_batches: Vec<render::billboard::Batch>,
    /// Index in `Gfx::models` of the character.
    body_at: usize,
    /// The character's model as last uploaded there, for a new graphics
    /// device to take (`recover`).
    body_model: Option<esf::Model>,
    /// The instance the window's device was made on, for a new device in
    /// place of a lost one (`recover`); none in a page (`web::remake`).
    instance: Option<wgpu::Instance>,
    /// The window's start on its graphics API (`gpustart`), done once its
    /// pipelines are made (`attach`).
    #[cfg(not(target_arch = "wasm32"))]
    gpu_start: Option<crate::gpustart::Start>,
    /// Ray Tracing's try of Vulkan (`look_at_vulkan`): Vulkan's instance,
    /// whose adapter traces, for the planned remake to make the device on
    /// (`recover`), and the try's marker (`gpustart::Retry`).
    #[cfg(not(target_arch = "wasm32"))]
    vulkan_try: Option<(wgpu::Instance, crate::gpustart::Retry)>,
    /// Where the sky's models start in `Gfx::models`.
    sky_at: Option<usize>,
    /// A world change under way: the world's file, the arrival, and its
    /// reads (`stream::open_world`), entered once they are in, and their
    /// clock (`loading::Reads`: begun again, then given up).
    entering: Option<(String, Spawn, crate::stream::Arrival, crate::loading::Reads)>,
    /// The world off the other art's disc (F9, `swap_world_art`): its file
    /// and its reads, put in place of the world drawn once they are in.
    swapping: Option<(String, crate::stream::Arrival)>,
    clock: Instant,
    /// The headset (`vr::headset`), let go before the device it draws with.
    headset: Option<crate::vr::headset::Headset>,
    gfx: Option<Gfx>,
    /// Made before the loop (a browser's), taken when it resumes.
    pending: Option<PendingGfx>,
    display: winit::event_loop::OwnedDisplayHandle,
    perf: Option<Perf>,
    /// `EQOA_QUIT`: when the run ends (s on `clock`)
    quit_at: Option<f64>,
    walk: Option<Vec<(Controls, i64)>>,
    /// The pad the game reads (`VIConsole`'s), the controllers behind it,
    /// and `EQOA_PAD`'s script.
    console: crate::input::Console,
    pads: crate::input::Gamepads,
    /// macOS: ⌘ held (`ModifiersChanged`), for ⌘, as a key (`macos::ask`)
    #[cfg(target_os = "macos")]
    super_held: bool,
    /// Alt held (`ModifiersChanged`), for Alt+Enter (`display`), and an
    /// Enter it took, whose release is its too
    alt_held: bool,
    /// Shift held (`ModifiersChanged`), for Shift+Enter in an edit box: the
    /// game's key 4, done (`enter_key`)
    shift_held: bool,
    /// Ctrl held (`ModifiersChanged`), for the clipboard's keys (`clipboard_key`)
    #[cfg(any(target_os = "linux", windows))]
    ctrl_held: bool,
    /// Ctrl, Alt and Shift held (`ModifiersChanged`), on every platform: a
    /// key pressed with them is named with them where that name is bound
    /// (`key_name`, ticket 1950)
    mods: (bool, bool, bool),
    /// the name each key down was pressed as (by its own name), so it is let
    /// go as that whatever modifiers were let go first
    key_names: std::collections::HashMap<PressKey, String>,
    /// The key a clipboard's press took, until it is let go.
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    clip_key: Option<winit::keyboard::PhysicalKey>,
    alt_enter_down: bool,
    pad_script: Option<crate::input::Script>,
    /// The player's own keys and buttons (`binds`) at the input's edge: what
    /// each key pressed was made, and the controllers' buttons a capture took.
    keys_edge: crate::binds::KeyEdge,
    /// The mouse's inputs pressed as their rows' keys (`mouse_bind`), by
    /// name: each let go as it was pressed, wherever the pointer went
    mouse_keys: Vec<String>,
    /// The wheel's motion toward whole notches for the bindings
    wheel_notches: crate::binds::WheelNotches,
    pad_edge: crate::binds::PadEdge,
    /// the d-pad one axis at a time for the HUD's quick menus
    one_axis: crate::input::OneAxis,
    /// One-Handed Mode's half controller (`onehand`), and the way its stick is pushed
    pad_hand: crate::onehand::PadHand,
    /// Select down, and the tutorial's card's (`tutorial`)
    tutorial_select: bool,
    tutorial_has: bool,
    pad_pushed: Option<usize>,
    /// keys it holds down for a moment, until when
    hand_holds: Vec<(&'static str, Instant)>,
    /// the player's macros running (`macros`), and whether this frame drawn
    /// is one of the game's (they act at those, two fields each)
    macro_run: crate::macros::Run,
    macro_frame: bool,
    /// The left stick held past the walk's run threshold once past it
    /// (`input::RunHold`).
    run_hold: crate::input::RunHold,
    /// The headset's Snap Turn (`vr::snap`).
    snap: crate::vr::snap::Snap,
    /// Whether it took this frame's turning.
    snapping: bool,
    /// Its View Lock and Voice Commands (`vr_frame`).
    extras: VrExtras,
    /// The headset's motion controllers (`vr_hands`).
    hands: VrHands,
    /// the window's coming to the front, said in the log once (`arrival`),
    /// and the controllers' buttons the last frame read (its first press)
    arrival: crate::arrival::Arrival,
    /// Frames a second or more apart, and where the time went (`stall`).
    stall: crate::stall::Watch,
    pad_down: u16,
    /// The mouse in play (`mouse.rs`), and the last frame's view (what a
    /// click picks through).
    mouse: crate::mouse::Mouse,
    last_view: Option<glam::Mat4>,
    /// The touch screen's pad (`touch.rs`).
    touch: crate::touch::TouchPad,
    /// A finger where the pointer is taken instead of the pad (`touch::Taps`:
    /// before the world, the client's dialogs), and whose each finger down
    /// is, from where it came down (`finger`).
    taps: crate::touch::Taps,
    fingers: Vec<(u64, Finger)>,
    /// `EQOA_TOUCHES` in a window: finger events at ms on `clock`.
    touch_script: Vec<(i64, u64, crate::touch::Phase, [f32; 2])>,
    /// Whether an editor has the keys and whether browser controller chat is active.
    typing: (bool, bool),
    /// Android: a controller's button was used more lately than the screen
    /// (`note_typing`).
    #[cfg(target_os = "android")]
    pad_last: bool,
    /// The system's input method: on, and where it was last told the caret is
    /// (`sync_ime`).
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    ime: (bool, Option<[i32; 4]>),
    /// The game's frames among those drawn (`frames.rs`): what the game
    /// counts in frames steps on these.
    frames: crate::frames::Frames,
    /// When the last frame was drawn, and how long it was (s): a mouse's
    /// drag pushes the stick for a time, not a frame (`mouse::look`).
    drawn_at: Option<Instant>,
    frame_s: f32,
    /// The time of a headset's frames (`vr::pace`).
    pace: crate::vr::pace::Pace,
    /// The game before the world (`pregame`): the loading screens, the
    /// title, Station's login, the server list and character select; gone
    /// once the world is entered.
    host: Option<crate::pregame::host::Host>,
    /// In a world entered from the game's own boot: the account and the
    /// server, for the way back (a logout, a lost connection).
    booted: Option<crate::pregame::Shared>,
    /// `EQOA_SHOTS` (`ms=file.png,...`): what was drawn then, as PNGs, under
    /// `EQOA_OFFSCREEN` (the pregame's frames and play's alike).
    shots: Vec<(i64, String)>,
    /// The 2002 disc's files being read for its art (`era`, F9), put in the
    /// library and drawn when they come.
    era_loading: Option<crate::era::Loading>,
    /// `EQOA_ART_AT`: when a test's script presses F9 (ms on `clock`).
    art_script: Vec<i64>,
    /// `EQOA_SAY=<line>@<ms>[;...]`: what a test's script says in the
    /// world's chat line then (ms on `clock`), as a playshot's does.
    say_script: Vec<(i64, String)>,
    /// `EQOA_TARGET=<name>@<ms>[;...]`: the creature of that name targeted
    /// then (ms on `clock`), as a playshot's does.
    target_script: Vec<(i64, String)>,
    /// `EQOA_ACTION=<hex>[,<arg>]@<ms>[;...]`: a start-menu entry's message
    /// then (`DoAction`; ms on `clock`), as a playshot's does.
    action_script: Vec<(i64, u32, i32)>,
    /// `EQOA_PLAY_KEYS=<key>@<ms>[;...]`: keys a test's script presses then
    /// (ms on `clock`; a key by its `keys.opt` name), down and up through the
    /// keyboard's dispatch, as a controller's button on a key's row is
    /// (`pad_rows`).
    key_script: Vec<(i64, String)>,
    /// `EQOA_CLICKS=<x> <y>@<ms>[;...]`: a click at that window point then (ms on
    /// `clock`), as the mouse's.
    click_script: Vec<(i64, f64, f64)>,
    /// `EQOA_VSYNC_AT=<ms>;<ms>...`: when a test's script turns VSync over
    /// (ms on `clock`), as the Extended page's row does.
    vsync_script: Vec<i64>,
    /// While the window gives nothing to draw on, when its next frame is due
    /// (`HIDDEN_GAP`); `EQOA_COVERED=<from>-<to>;...`: when a test's script
    /// counts it as covered (ms on `clock`), as macOS does a window that
    /// cannot be seen.
    hidden_until: Option<Instant>,
    covered_script: Vec<(i64, i64)>,
    /// The window's size and place on the desktop, kept between runs
    /// (`winplace`).
    winplace: crate::winplace::Keeper,
    /// Android: the activity's side of the window (`android`).
    #[cfg(target_os = "android")]
    android: AndroidWindow,
    /// The pregame's keys down (the game's codes), let go of when the window
    /// loses the keys (`let_go_keys`).
    host_keys: Vec<i32>,
    /// `EQOA_UNFOCUS=<from>-<to>;...`: when a test's script takes the focus
    /// away as Wayland does, with no release for a key down (ms on `clock`);
    /// whether it has it now.
    unfocus_script: Vec<(i64, i64)>,
    unfocused: bool,
    /// The art last applied (`apply_era`), against which the art in effect
    /// is seen to move (`poll_era`).
    art_drawn: esf::Era,
    /// The art as last chosen (`settings::art`), against which the Extended
    /// page's row is seen to move.
    art_chosen: esf::Era,
    /// Item Art as last chosen, the disc its items were last asked for off
    /// (`era::items`), and whether the 2002 disc was asked for it (a page's
    /// comes later: `era::take_asked`).
    items_chosen: Option<esf::Era>,
    items_wanted: Option<esf::Era>,
    items_asked: bool,
    /// The textures last drawn with (`texpack::generation`), against which a
    /// texture pack turned on or off is seen (`poll_textures`).
    textures_drawn: u64,
}

/// Whose a finger is, from where it came down (`App::finger`): the touch
/// screen's pad's (in the world and on the game's screens before it), the
/// pointer's (on the update's question), or the
/// update's question's list's, which it drags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Finger {
    Pad,
    Pointer,
    OfferList,
    /// Move HUD's (`hudlayout`): a piece it picked up, dragged, or the bar's button
    Hud,
    /// the loot rolls' strips' (`rollwnd`, entry 1757): a drag scrolls them, a
    /// tap is a click there; the window pixels' y it was last at
    Rolls(i32),
}

pub fn run(lib: Library, source: Source) -> Result<(), Error> {
    run_with(lib, source, None)
}

/// `run`, with a game session to play on.
pub fn run_with(lib: Library, source: Source, play: Option<crate::play::Play>) -> Result<(), Error> {
    run_with_gfx(lib, source, play, None)
}

/// The game from its boot (`pregame`): the window opens on the launcher's
/// loading screen and plays on into the world.
pub fn run_boot(server: Option<String>) -> Result<(), Error> {
    run_boot_gfx(server, None)
}

/// `run_boot` on a surface made beforehand (a page's).
pub fn run_boot_gfx(server: Option<String>, pending: Option<PendingGfx>) -> Result<(), Error> {
    let host = crate::pregame::host::Host::new(crate::pregame::Pregame::new(server), 0);
    run_app(Library::new(), Source::Models { list: Vec::new(), index: 0, tint: None }, None, pending, Some(host))
}

/// `run_with` on a surface made beforehand. In a browser the loop is handed
/// to the page and this returns at once.
pub fn run_with_gfx(lib: Library, source: Source, play: Option<crate::play::Play>, pending: Option<PendingGfx>) -> Result<(), Error> {
    run_app(lib, source, play, pending, None)
}

fn run_app(lib: Library, source: Source, play: Option<crate::play::Play>, pending: Option<PendingGfx>, host: Option<crate::pregame::host::Host>) -> Result<(), Error> {
    // the pipelines compiled in an earlier run kept on the disk, before
    // the first device (`render::pipecache`)
    #[cfg(not(target_arch = "wasm32"))]
    render::pipecache::set_folder(pipeline_cache_dir());
    // Android: the loop the activity's app runs (`android`), woken when the
    // activity hands something over
    #[cfg(target_os = "android")]
    let event_loop = {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        let el = EventLoop::builder().with_android_app(crate::android::app()).build()?;
        crate::android::set_waker(el.create_proxy());
        el
    };
    #[cfg(not(target_os = "android"))]
    let event_loop = EventLoop::new()?;
    let display = event_loop.owned_display_handle();
    // what the library shows: a run begun in the other art turns it at the
    // first frame (`poll_era`)
    let art_drawn = lib.view();
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut app = App {
        lib,
        source,
        bounds: (Vec3::ZERO, Vec3::ONE),
        summary: String::new(),
        camera: Camera::Orbit { yaw: 0.0, pitch: 0.0, zoom: 1.0 },
        drag: None,
        cursor: (0.0, 0.0),
        held: HashSet::new(),
        last: Instant::now(),
        walker: None,
        play,
        streamer: None,
        sound: None,
        walker_sounds: Vec::new(),
        dark_ease: crate::darkzones::Ease::default(),
        particles: None,
        held_fx: None,
        batches: Vec::new(),
        fx: None,
        flora: None,
        shadows: Default::default(),
        footprints: Default::default(),
        weather: None,
        sky_batches: Vec::new(),
        body_at: 0,
        body_model: None,
        instance: None,
        #[cfg(not(target_arch = "wasm32"))]
        gpu_start: None,
        #[cfg(not(target_arch = "wasm32"))]
        vulkan_try: None,
        sky_at: None,
        entering: None,
        swapping: None,
        clock: Instant::now(),
        headset: None,
        gfx: None,
        pending,
        display,
        perf: Perf::from_env(),
        quit_at: std::env::var("EQOA_QUIT").ok().and_then(|s| s.parse().ok()),
        walk: walk_script(),
        console: crate::input::Console::new(),
        pads: crate::input::Gamepads::new(),
        #[cfg(target_os = "macos")]
        super_held: false,
        alt_held: false,
        shift_held: false,
        mods: (false, false, false),
        key_names: std::collections::HashMap::new(),
        #[cfg(any(target_os = "linux", windows))]
        ctrl_held: false,
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        clip_key: None,
        alt_enter_down: false,
        pad_script: crate::input::Script::from_env(),
        keys_edge: Default::default(),
        mouse_keys: Vec::new(),
        wheel_notches: Default::default(),
        pad_edge: Default::default(),
        one_axis: Default::default(), pad_hand: Default::default(), tutorial_select: false, tutorial_has: false, pad_pushed: None, hand_holds: Vec::new(),
        macro_run: Default::default(),
        macro_frame: false,
        run_hold: Default::default(),
        snap: Default::default(),
        snapping: false,
        extras: VrExtras::from_env(),
        hands: VrHands { script: crate::vr::hands::Script::from_env(), ..Default::default() },
        arrival: Default::default(),
        stall: Default::default(),
        pad_down: 0,
        mouse: crate::mouse::Mouse::default(),
        last_view: None,
        touch: crate::touch::TouchPad::new(touch_first()),
        taps: Default::default(),
        fingers: Vec::new(),
        touch_script: {
            let mut s = crate::touch::script();
            s.sort_by_key(|e| e.0);
            s
        },
        typing: (false, false),
        #[cfg(target_os = "android")]
        pad_last: false,
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        ime: (false, None),
        frames: crate::frames::Frames::default(),
        drawn_at: None,
        frame_s: 1.0 / 60.0,
        pace: Default::default(),
        host,
        booted: None,
        shots: crate::pregame::host::shot_script(),
        era_loading: None,
        art_script: std::env::var("EQOA_ART_AT").map(|v| v.split(';').filter_map(|t| t.trim().parse().ok()).collect()).unwrap_or_default(),
        say_script: std::env::var("EQOA_SAY")
            .map(|v| v.split(';').filter_map(|s| s.rsplit_once('@').and_then(|(l, t)| Some((t.trim().parse().ok()?, l.to_string())))).collect())
            .unwrap_or_default(),
        action_script: {
            let mut a: Vec<(i64, u32, i32)> = std::env::var("EQOA_ACTION")
                .map(|v| {
                    v.split(';')
                        .filter_map(|s| {
                            let (a, ms) = s.split_once('@')?;
                            let (a, arg) = a.split_once(',').unwrap_or((a, "0"));
                            Some((ms.trim().parse().ok()?, u32::from_str_radix(a.trim().trim_start_matches("0x"), 16).ok()?, arg.trim().parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default();
            a.sort_by_key(|e| e.0);
            a
        },
        target_script: std::env::var("EQOA_TARGET")
            .map(|v| v.split(';').filter_map(|s| s.rsplit_once('@').and_then(|(l, t)| Some((t.trim().parse().ok()?, l.to_string())))).collect())
            .unwrap_or_default(),
        click_script: std::env::var("EQOA_CLICKS")
            .map(|v| {
                v.split(';')
                    .filter_map(|s| {
                        let (at, t) = s.rsplit_once('@')?;
                        let (x, y) = at.trim().split_once(' ')?;
                        Some((t.trim().parse().ok()?, x.parse().ok()?, y.trim().parse().ok()?))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        key_script: std::env::var("EQOA_PLAY_KEYS")
            .map(|v| v.split(';').filter_map(|s| s.rsplit_once('@').and_then(|(k, t)| Some((t.trim().parse().ok()?, k.trim().to_string())))).collect())
            .unwrap_or_default(),
        vsync_script: std::env::var("EQOA_VSYNC_AT").map(|v| v.split(';').filter_map(|t| t.trim().parse().ok()).collect()).unwrap_or_default(),
        hidden_until: None,
        covered_script: ranges_from_env("EQOA_COVERED"),
        host_keys: Vec::new(),
        unfocus_script: ranges_from_env("EQOA_UNFOCUS"),
        unfocused: false,
        art_drawn,
        art_chosen: crate::settings::art(),
        items_chosen: crate::settings::client().item_art,
        items_wanted: None,
        items_asked: false,
        textures_drawn: crate::texpack::generation(),
        winplace: Default::default(),
        #[cfg(target_os = "android")]
        android: Default::default(),
    };
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        // a hidden page's frames come through it (`web::hidden_tick`)
        crate::web::set_waker(event_loop.create_proxy());
        // counted, so an exception that unwinds past it stops the client (`web::Guarded`)
        event_loop.spawn_app(crate::web::Guarded(app));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let ran = event_loop.run_app(&mut app);
        if ran.is_ok() {
            // the window out of sight first: what follows takes its time, the
            // world's end with it where the computer has put it out on its disk
            // (`letgo`), and a window left up says that it does not respond
            if let Some(g) = app.gfx.as_ref() {
                g.window.set_visible(false);
            }
            // the dumps the writer still holds (`texpack`), written
            crate::texpack::flush();
            // a driver still compiling for the world (`render::ahead`) waited for
            if render::ahead::at_work() {
                render::ahead::finish();
            }
            // and the pipelines made since the cache was last written
            render::pipecache::flush();
            // a world just let go: its thread is not left inside the graphics
            // driver
            crate::letgo::wait(std::time::Duration::from_secs(3));
        }
        app.let_go_at_exit();
        ran?;
    }
    Ok(())
}

/// The folder the game keeps its compiled pipelines in between runs
/// (`render::pipecache`): `$EQOA_PIPECACHE` (`off`: none kept); else
/// `pipelines` beside the texture packs' cache folder (`texcache::dir`:
/// `eqoa-rs` in the platform's cache directory, or `$EQOA_CACHE`).
#[cfg(not(target_arch = "wasm32"))]
fn pipeline_cache_dir() -> Option<std::path::PathBuf> {
    match std::env::var_os("EQOA_PIPECACHE") {
        Some(v) if v == "off" || v == "0" || v.is_empty() => None,
        Some(v) => Some(std::path::PathBuf::from(v)),
        None => crate::texcache::dir()?.parent().map(|p| p.join("pipelines")),
    }
}

impl App {
    /// (Re)builds the scene for the current source and uploads it.
    fn load(&mut self) {
        let s = self.source.scene(&self.lib);
        eprintln!("{}", s.summary);
        self.bounds = s.bounds;
        self.summary = s.summary.clone();
        if !matches!(self.camera, Camera::Orbit { .. }) || matches!(self.source, Source::Zone { .. }) || self.gfx.is_none() {
            self.camera = self.source.camera(s.bounds);
        }
        let walker = self.source.walker(&mut self.lib, &s);
        if let Some(g) = &mut self.gfx {
            g.models = if walker.is_some() { Vec::new() } else { upload(&mut g.renderer, &g.device, &g.queue, &self.lib, &s) };
            self.streamer = None;
            self.walker = walker.map(|(w, body, mut streamer)| {
                let textures = render::library_textures(&self.lib);
                let mut w = w;
                let (model, _) = w.pose();
                self.body_at = g.models.len();
                g.models.push(g.renderer.upload(&g.device, &g.queue, &body, &[model], &textures));
                self.body_model = Some(body);
                let at = Vec3::from(w.cam.walk.phys.position.to_array());
                let gpu = stream::Gpu { renderer: &mut g.renderer, device: &g.device, queue: &g.queue };
                streamer.update(at, &mut w.scene, &self.lib, gpu, None);
                eprintln!("{}", streamer.describe());
                self.streamer = Some(streamer);
                self.particles = Some(crate::particles::Particles::new(&w.scene, 0));
                self.fx = crate::fx::enabled().then(crate::fx::Fx::new);
                self.flora = Some(crate::flora::Flora::new());
                w
            });
            self.sky_at = None;
            if self.walker.is_some() {
                self.sky_at = crate::sky::upload(&mut g.renderer, &g.device, &g.queue, &self.lib, &mut g.models);
                if self.weather.is_none() {
                    self.weather = Some(crate::weather::Weather::new(&mut self.lib, 0));
                }
                match &mut self.sound {
                    Some(s) => s.world_changed(),
                    None => self.sound = crate::sound::make(std::path::Path::new(&crate::disc_path(None))),
                }
            }
            // On a server the game's clock runs on through a world change, as
            // VITimer does: what plays was started on it (the creatures'
            // animations), and going back would put them before their start.
            // The walk skips the gap since its spawn, as the console's does.
            if self.play.is_none() {
                self.clock = Instant::now();
            }
            report(&g.renderer);
            g.set_title(title(self.play.as_ref().map(|p| p.player.name.as_str())));
            g.window.request_redraw();
        }
    }

    /// A world change in the window, once its reads are in
    /// (`stream::open_world`): the file replaces the world's, the zones read
    /// round the arrival go in, and `load` begins the walk again there.
    fn enter_world(&mut self, file: &str, o: stream::Opened, at: Spawn) -> Result<(), Error> {
        let zones = stream::put_world(&mut self.lib, 0, file, o);
        for (zi, b) in zones {
            stream::install(&mut self.lib, 0, zi, b)?;
        }
        let index = vi::world::World::<vi::fpu::Ee>::zone_at(self.lib.file(0), at.pos[0], at.pos[2]).ok_or("no zone at the arrival")?;
        stream::load_zone_now(&mut self.lib, 0, index)?;
        let Source::Walk { character, .. } = self.source else { return Err("not walking".into()) };
        self.source = Source::Walk { file: 0, index, character, spawn: Some(at) };
        self.load();
        Ok(())
    }

    /// F9 (`era`): the art swapped between Frontiers' and the 2002 disc's,
    /// wherever the window is, and the choice kept. With no 2002 disc at hand
    /// it is asked for first (natively the file dialog, in a page the
    /// page's), and nothing changes without one.
    fn toggle_era(&mut self) {
        let want = crate::era::other(crate::era::current());
        self.items_asked = false;
        if want == esf::Era::Y2002 && !crate::era::available() && !self.ask_disc() {
            return;
        }
        // what was held is let go: a dialog may have taken the release
        self.held.clear();
        self.keys_edge.clear();
        self.key_names.clear();
        crate::era::set(want);
        crate::say(&format!("art: {}", crate::era::line(want)));
        self.art_chosen = crate::settings::art();
        self.art_drawn = crate::era::current();
        self.apply_era();
    }

    /// The 2002 art asked for with no 2002 disc at hand: the disc asked for
    /// (`era::ask`), whether one is at hand after. Natively not in the world:
    /// the desktop's file dialog holds the window's loop while it is open, the
    /// session's with it, and a server lets a silent session go within
    /// seconds (go-eqoa-server's in-game timeout is 10 s); the chat says where
    /// to choose it instead, the title or character select, and nothing
    /// changes. A page's ask holds nothing.
    fn ask_disc(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = self.play.as_mut() {
            p.no_2002_disc();
            return false;
        }
        crate::era::ask()
    }

    /// The art `era::current` names, drawn: in the world (or a model
    /// viewer) the library's view turned and what is drawn made again in it,
    /// the 2002 disc's files read first when the library has none of them
    /// yet (`poll_era` comes back here once they are in); before the world,
    /// the pregame's (`Host::art_changed`).
    fn apply_era(&mut self) {
        let want = crate::era::current();
        if let Some(h) = self.host.as_mut() {
            h.art_changed(want);
            return;
        }
        // the 2002 view with none of the 2002 disc's files in yet: read
        // first (with no disc at hand, nothing changes)
        if want == esf::Era::Y2002 && !self.lib.has_2002() {
            if crate::era::available() && self.era_loading.is_none() {
                self.era_loading = Some(crate::era::load(crate::era::names_of(&self.lib)));
            }
            return;
        }
        if self.lib.view() == want {
            return;
        }
        self.lib.set_view(want);
        self.rebuild_art(want);
    }

    /// The 2002 disc's files, once read: stood in for their namesakes, then
    /// the art applied. `EQOA_ART_AT=<ms>;<ms>...` (a test's script) presses
    /// F9 at those times on the client's clock.
    fn poll_era(&mut self) {
        let now = self.clock.elapsed().as_millis() as i64;
        if self.art_script.first().is_some_and(|&t| t <= now) {
            self.art_script.remove(0);
            self.toggle_era();
        }
        // a page's 2002 disc, handed over after F9 asked for it: the 2002 art
        // that F9 was pressed for
        if crate::era::take_asked() {
            if std::mem::take(&mut self.items_asked) {
                let mut c = crate::settings::client();
                c.item_art = Some(esf::Era::Y2002);
                crate::settings::set_client(c);
                self.items_chosen = c.item_art;
            } else {
                crate::era::set(esf::Era::Y2002);
                self.art_chosen = esf::Era::Y2002;
            }
        }
        // the Extended page's Art as it moves (Triangle puts it back): the
        // 2002 disc asked for the first time, the row back on Frontiers'
        // while there is none (a page's comes later, `take_asked`)
        let chosen = crate::settings::art();
        if chosen != self.art_chosen {
            self.art_chosen = chosen;
            self.items_asked = false;
            if chosen == esf::Era::Y2002 && !crate::era::available() && !self.ask_disc() {
                let mut c = crate::settings::client();
                c.art = esf::Era::Frontiers;
                crate::settings::set_client(c);
                self.art_chosen = esf::Era::Frontiers;
            }
        }
        // Item Art as it moves, the disc asked for as Art's row asks
        let chosen = crate::settings::client().item_art;
        if chosen != self.items_chosen {
            self.items_chosen = chosen;
            self.items_asked = chosen == Some(esf::Era::Y2002) && !crate::era::available();
            if self.items_asked && !self.ask_disc() {
                let mut c = crate::settings::client();
                c.item_art = None;
                crate::settings::set_client(c);
                self.items_chosen = None;
            }
        }
        // the art in effect (`era::current`), drawn
        let want = crate::era::current();
        if want != self.art_drawn {
            self.art_drawn = want;
            self.apply_era();
        }
        self.apply_items();
        let Some(r) = self.era_loading.as_mut().and_then(|l| l.poll()) else { return };
        self.era_loading = None;
        match r {
            Ok(art) => {
                let n = crate::era::install(&mut self.lib, art);
                crate::say(&format!("art: {n} of the 2002 disc's files stand in for Frontiers'"));
                self.apply_era();
            }
            Err(e) => crate::say(&format!("art: the 2002 disc could not be read: {e}")),
        }
    }

    /// The items drawn off the disc `era::items` names, every frame (nothing
    /// done while nothing changed): before the world the pregame's; in it, the
    /// 2002 disc's files read first the once when the library has none, then
    /// what is drawn of them made again (`era::dress`): the creatures and the
    /// HUD's icons as they are next applied, and a model viewer's scene.
    fn apply_items(&mut self) {
        let want = crate::era::items();
        let moved = std::mem::replace(&mut self.items_wanted, want) != want;
        if let Some(h) = self.host.as_mut() {
            h.items(want);
            return;
        }
        if moved && want == Some(esf::Era::Y2002) && !self.lib.has_2002() && self.era_loading.is_none() {
            self.era_loading = Some(crate::era::load(crate::era::names_of(&self.lib)));
        }
        if crate::era::dress(&mut self.lib, want) {
            match self.play.as_mut() {
                Some(p) => p.items_changed(),
                None if self.walker.is_none() => self.load(),
                None => {}
            }
        }
    }

    /// The options' Texture Packs and Dump Textures carried out
    /// (`texpack::sync`), and once what stands in for the game's textures has
    /// changed, everything drawn made again with it (`retexture`).
    fn poll_textures(&mut self) {
        crate::texpack::sync();
        // the stand-ins read since, written over their placeholders at this
        // frame's start (`render::standin`)
        if let Some(g) = self.gfx.as_mut() {
            g.renderer.take_stand_ins(&g.device, &g.queue);
        }
        let g = crate::texpack::generation();
        if g != self.textures_drawn {
            self.textures_drawn = g;
            self.retexture(false);
        }
    }

    /// What is drawn made again with the textures as they are now (a texture
    /// pack turned on or off, `texpack`), the art as it is: before the world
    /// the pregame's 2D layer and stages (`Host::retexture`); in it the HUD's
    /// layer, the creatures, the player's own body, the spell effects, the
    /// rings and the gears (`Play::retexture`), the sky, flora and the
    /// effect volumes. The streamer rebinds zones as it draws them, or
    /// immediately recreates their geometry on a replacement device.
    fn retexture(&mut self, new_device: bool) {
        if let Some(h) = self.host.as_mut() {
            h.retexture();
            return;
        }
        if let Some(p) = self.play.as_mut() {
            p.retexture();
        }
        if let (Some(at), Some(g)) = (self.sky_at, self.gfx.as_mut()) {
            let mut fresh = Vec::new();
            if crate::sky::upload(&mut g.renderer, &g.device, &g.queue, &self.lib, &mut fresh).is_some() {
                for (k, m) in fresh.into_iter().enumerate() {
                    if let Some(slot) = g.models.get_mut(at + k) {
                        *slot = m;
                    }
                }
            }
        }
        if self.walker.is_none() {
            self.load();
            return;
        }
        if new_device && let (Some(s), Some(w), Some(g)) = (self.streamer.as_mut(), self.walker.as_mut(), self.gfx.as_mut()) {
            s.device_changed(&mut w.scene, &self.lib, stream::Gpu { renderer: &mut g.renderer, device: &g.device, queue: &g.queue });
        }
        if self.flora.is_some() {
            self.flora = Some(crate::flora::Flora::new());
        }
        if self.fx.is_some() {
            self.fx = crate::fx::enabled().then(crate::fx::Fx::new);
        }
    }

    /// What is drawn made again in the art `era`, the library's view already
    /// turned: the creatures as they are next applied, with the HUD's art,
    /// the rings and the spell effects (`Play::art_changed`), the sky, the
    /// world (`swap_world_art`); a model viewer's scene at once.
    fn rebuild_art(&mut self, era: esf::Era) {
        if let Some(p) = self.play.as_mut() {
            p.art_changed(era);
        }
        // the sky's sprites uploaded again in their places, their textures
        // the art's now (the weather re-points their layers by DictID)
        if let (Some(at), Some(g)) = (self.sky_at, self.gfx.as_mut()) {
            let mut fresh = Vec::new();
            if crate::sky::upload(&mut g.renderer, &g.device, &g.queue, &self.lib, &mut fresh).is_some() {
                for (k, m) in fresh.into_iter().enumerate() {
                    if let Some(slot) = g.models.get_mut(at + k) {
                        *slot = m;
                    }
                }
            }
        }
        if self.walker.is_some() {
            self.swap_world_art(era);
        } else {
            self.load();
        }
    }

    /// The world itself in the art now: the world file off the disc of the
    /// art drawn when that disc has it (`era::world_era`: Tunaria off the
    /// 2002 disc, its own ground, lighting, props and textures, and no effect
    /// volumes), read round the walk (`stream::open_world`: at once natively,
    /// a frame or more later in a page) and put in place of the world drawn
    /// once it is in (`take_world_art`), the old one drawn meanwhile. A world
    /// the 2002 disc does not have stays as it is; a swap back before the
    /// reads came is no swap.
    fn swap_world_art(&mut self, _era: esf::Era) {
        // a world change under way: its world is looked at once it is entered
        if self.entering.is_some() {
            return;
        }
        let (Source::Walk { file, .. }, Some(w)) = (&self.source, self.walker.as_ref()) else { return };
        let name = self.lib.files[*file].0.clone();
        let want = crate::era::world_era(&name);
        if self.lib.era_of(*file) == want {
            self.swapping = None;
            return;
        }
        let p = w.cam.walk.phys.position;
        self.swapping = Some((name.clone(), stream::open_world(&name, p.x.0, p.z.0)));
    }

    /// The world off the other art's disc in place (`swap_world_art`), the walk
    /// going on where it is (its place, heading, motion and camera are the
    /// walk control's, which keeps nothing of the world but what it collides
    /// with each frame): the library's world file, the zones round the walk
    /// read off that disc, the collision world made again from them, then the
    /// streamer and its zones on the GPU at once, the world's particles, the
    /// effect volumes and the sound's world.
    fn take_world_art(&mut self, name: &str, o: stream::Opened) -> Result<(), Error> {
        let t = Instant::now();
        let Source::Walk { file, .. } = self.source else { return Err("not walking".into()) };
        let era = o.era;
        let w = self.walker.as_mut().ok_or("not walking")?;
        let at = Vec3::from(w.cam.walk.phys.position.to_array());
        let (mut world, source, pending) = stream::reopen(&mut self.lib, file, name, o, at)?;
        world.time = w.scene.time;
        w.scene = world;
        let mut streamer = Streamer::new(file, source, pending);
        if let Some(g) = &mut self.gfx {
            let gpu = stream::Gpu { renderer: &mut g.renderer, device: &g.device, queue: &g.queue };
            streamer.update(at, &mut w.scene, &self.lib, gpu, None);
        }
        self.streamer = Some(streamer);
        let now = self.clock.elapsed().as_millis() as i64;
        self.particles = Some(crate::particles::Particles::new(&w.scene, now));
        self.fx = crate::fx::enabled().then(crate::fx::Fx::new);
        self.flora = Some(crate::flora::Flora::new());
        if let Some(s) = self.sound.as_mut() {
            s.world_changed();
        }
        crate::say(&format!(
            "art: {name} off the {} disc at {:?} in {:.2?} ({} zones in)",
            match era {
                esf::Era::Y2002 => "2002",
                esf::Era::Frontiers => "Frontiers",
            },
            at.to_array(),
            t.elapsed(),
            w.scene.loaded.iter().filter(|&&l| l).count()
        ));
        Ok(())
    }

    fn step(&mut self, by: isize) {
        if let Source::Models { list, index, .. } = &mut self.source {
            *index = (*index as isize + by).rem_euclid(list.len() as isize) as usize;
            self.load();
        }
    }

    /// The keyboard's axes `UpdateControls` reads (`m_keys[17..=24]`, the
    /// codes `VIKeyboard::Read` gives the cursor block: 17 left, 18 right,
    /// 19 up, 20 down, 21 page up, 22 page down, 23 end, 24 home), held or
    /// not: Home and End orbit the follow camera, Page Up and Page Down pitch
    /// or zoom. The arrows, which walk and turn in the game, stay 0: here
    /// WASD walks and the arrows are the quick menus' d-pad (the user's
    /// choice, 2026-10-20; the game has W/S/A/D on the quick menus).
    fn game_keys(&self) -> [f32; 8] {
        // dead, or Freecam's (`freecam`: Page Up and Page Down fly
        // its camera)
        if self.play.as_ref().is_some_and(|p| p.is_dead()) || crate::freecam::on() {
            return [0.0; 8];
        }
        let h = |k: &str| self.held.contains(k) as i32 as f32;
        [0.0, 0.0, 0.0, 0.0, h("pageup"), h("pagedown"), h("end"), h("home")]
    }

    /// Whether the jump's key is down (Space or V as the dispatch has them, so
    /// a moved key or a button on its row too, or a motion controller's stick
    /// up), in play alone: in a liquid it swims up (`controls`).
    fn jump_held(&self) -> bool {
        !crate::freecam::on()
            && self.play.as_ref().is_some_and(|p| p.mode == 0 && !p.is_dead())
            && (self.held.contains("space") || self.held.contains("v") || self.extras.jump)
    }

    /// The walker's controls from the held keys (a pad's sticks): W/S
    /// forward, A/D strafe (or turn, A/D Keys), the client's own; I/J/K/L a right stick (orbit
    /// and zoom), which the game's keyboard leaves free (its own camera keys
    /// are Home, End, Page Up and Page Down, `game_keys`).
    fn controls(&self) -> Controls {
        // dead: `UpdateControls` is not run
        if self.play.as_ref().is_some_and(|p| p.is_dead()) {
            return Controls::default();
        }
        if let Some(segs) = &self.walk {
            let t = self.clock.elapsed().as_millis() as i64;
            return segs.iter().find(|s| t <= s.1).map_or(Controls::default(), |s| s.0);
        }
        let mode = self.walker.as_ref().map(|w| w.cam.camera_mode);
        let steering = mode.is_some_and(|m| self.mouse.steer(m));
        // the push D makes: the view's to the right in every camera, whichever
        // way the Camera Pitch Axis is (`mouse::pad_turn`)
        let right = (crate::settings::ad_turn() && !steering).then(|| {
            let looks = crate::freecam::on() || self.play.as_ref().is_some_and(|p| p.aiming());
            let inverted = self.play.as_ref().is_some_and(|p| p.options.inverted != 0);
            crate::mouse::pad_turn(1.0, true, looks, mode.unwrap_or(0), inverted)
        });
        key_controls(|k| self.held.contains(k), right)
    }

    /// The game's UI sounds asked for outside a window of its own (the
    /// update's question's).
    #[cfg(not(target_arch = "wasm32"))]
    fn ui_cues(&mut self, cues: Vec<i32>) {
        if let Some(s) = self.sound.as_mut() {
            for c in cues {
                s.cue(&crate::sound::Cue::Ui(c));
            }
        }
    }

    /// A press on the update's notice (a choice, its list to drag, or the
    /// rest of it): true when it was on it.
    #[cfg(not(target_arch = "wasm32"))]
    fn offer_click(&mut self) -> bool {
        let Some(g) = &self.gfx else { return false };
        let p = render::ui::frame_from_window(g.hud_size(), [self.cursor.0 as f32, self.cursor.1 as f32]);
        let Some(cues) = crate::update::offer_click(p, self.clock.elapsed().as_millis() as i64) else { return false };
        self.ui_cues(cues);
        true
    }

    /// Whether the pointer is on the update's notice (`update::offer_part`,
    /// none while it is down).
    #[cfg(not(target_arch = "wasm32"))]
    fn on_offer(&self) -> bool {
        let Some(g) = &self.gfx else { return false };
        let p = render::ui::frame_from_window(g.hud_size(), [self.cursor.0 as f32, self.cursor.1 as f32]);
        crate::update::offer_part(p).is_some()
    }

    /// The pointer moved: the update's notice's list dragged, if a press
    /// began a drag on it. True while it does.
    #[cfg(not(target_arch = "wasm32"))]
    fn offer_drag(&mut self) -> bool {
        let Some(g) = &self.gfx else { return false };
        let p = render::ui::frame_from_window(g.hud_size(), [self.cursor.0 as f32, self.cursor.1 as f32]);
        crate::update::offer_drag(p, self.clock.elapsed().as_millis() as i64)
    }

    /// The window lost the keys: a release that may never come is made here.
    /// Controller Focus's Window reads the controllers only in front.
    fn focus_lost(&mut self, el: &ActiveEventLoop) {
        self.pads.focused = false;
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            self.clip_key = None;
        }
        if let Some(p) = self.play.as_mut() {
            p.chat_let_go();
            p.eqoa_let_go();
        }
        if let Some(line) = self.arrival.lost(Instant::now()) {
            crate::say(&line);
        }
        self.let_go_keys(el);
        self.let_go_pointer();
        // a finger down as the focus goes: its lift is no tap
        self.taps.forget();
        self.touch.cancel_edit();
        if let Some(p) = self.play.as_mut() {
            p.map.let_go();
            // Ctrl's release may never come (Wayland's): no click travels
            // until it is pressed again
            p.map.ctrl = false;
        }
    }

    /// Every key the keyboard has down let go, as its release would be: a
    /// window that has lost the keys is sent no release (Wayland sends none
    /// at all; X11 and Windows one for a key still down as it goes, and
    /// none while a dialog of the client's has them). So a hold would hold
    /// on for good (F3 20261024-085139: the aim, Tab held as the window
    /// went, still up when it came back): the aim or its wait (Tab, `), the
    /// chat box's history (C), the target's window (Q), the attack (G, or
    /// Space as it), a walk or a turn, a key moved onto a button's row, and
    /// the pregame's.
    fn let_go_keys(&mut self, el: &ActiveEventLoop) {
        use crate::binds::Sent;
        let aspect = self.gfx.as_ref().map_or(4.0 / 3.0, |g| g.config.width as f32 / g.config.height as f32);
        self.mouse_keys.clear();
        self.key_names.clear();
        for sent in self.keys_edge.let_go() {
            match sent {
                Sent::Key(to) => self.keyboard(el, KeyIn::named(&to, false)),
                Sent::Button(b) => {
                    if let (Some(p), Some(w), Some(k)) = (self.play.as_mut(), self.walker.as_mut(), crate::binds::pad_key(b)) {
                        p.set_key(k, false, w, aspect);
                    }
                }
                Sent::Macro(name) => {
                    let now = self.clock.elapsed().as_secs_f64() * 1000.0;
                    crate::settings::with_hand_binds(|b| self.macro_run.key(&name, false, now, b));
                }
                // a bar's slot, a menu: each acts on its press alone
                Sent::Slot(..) | Sent::Open(..) => {}
            }
        }
        // a toggled macro does not run on behind a window that lost the keys
        self.macro_run.let_go();
        for k in std::mem::take(&mut self.host_keys) {
            if let Some(h) = self.host.as_mut() {
                h.key(k, false);
            }
        }
        self.held.clear();
    }

    /// `EQOA_UNFOCUS`: the focus taken away and given back by a test's script
    /// at its times, the way Wayland takes it (no release sent).
    fn unfocus_script(&mut self, el: &ActiveEventLoop) {
        let now = self.clock.elapsed().as_millis() as i64;
        let away = self.unfocus_script.iter().any(|&(a, b)| (a..b).contains(&now));
        if away != self.unfocused {
            self.unfocused = away;
            crate::say(&format!("focus: {} (EQOA_UNFOCUS)", if away { "lost" } else { "back" }));
            if away {
                self.focus_lost(el);
            } else {
                self.pads.focused = true;
            }
        }
    }

    /// The controllers' buttons this frame read (`Gamepads::poll`): one
    /// newly down is the first press since the window came to the front,
    /// said once (`arrival`), with whether it was pressed and let go between
    /// two frames (`input::Latch`).
    fn arrival_pad(&mut self, buttons: u16) {
        let fresh = buttons & !std::mem::replace(&mut self.pad_down, buttons);
        if fresh == 0 {
            return;
        }
        let tapped = if fresh & self.pads.between != 0 { ", pressed and let go between two frames" } else { "" };
        if let Some(line) = self.arrival.press(Instant::now(), &format!("the controller's {}{tapped}", crate::input::bit::name(fresh))) {
            crate::say(&line);
        }
    }

    /// The pad, once a frame: every source as libpad's one port
    /// (`VIPad::Read`), its mode to the client (`UpdateControls`' opening),
    /// and `PadKeys`' keys to the window that has them (`SetKey`).
    fn poll_pad(&mut self, el: &ActiveEventLoop) {
        let (mut report, mut connected, motors) = self.pads.poll();
        self.arrival_pad(report.buttons);
        #[cfg(target_os = "android")]
        if report.buttons != 0 {
            self.pad_last = true;
        }
        // Read the physical buttons before adding the touchscreen's pad.
        #[cfg(any(target_arch = "wasm32", target_os = "android"))]
        let may_open_controller_chat = report.buttons != 0 && self.play.as_ref().is_some_and(|p| p.mode != 2);
        // a controller in use: the touch screen's pad goes
        if report.buttons != 0 || report.sticks.iter().any(|v| v.abs() > 0.5) {
            self.touch.hide();
            crate::tutorial::used(crate::tutorial::Device::Pad);
        }
        if let Some(s) = &self.pad_script {
            report.merge(&s.at(self.clock.elapsed().as_millis() as i64));
            connected = true;
        }
        // the player's own buttons (`binds`, the client's): the controllers'
        // (and a script's, which stands for one) on the game's fields; while
        // the Controls or Macros page waits for a button the ones pressed
        // are its, and the game sees nothing of them. The touch screen's
        // pad draws the game's glyphs, and stays as it is.
        let capture = self.play.as_ref().and_then(|p| p.capturing());
        let capturing = capture.is_some();
        if let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref()) {
            p.hud_pad(&mut report, (g.config.width, g.config.height), self.clock.elapsed().as_millis() as i64, capturing);
        }
        // Select while the tutorial's card is up: the card's (`tutorial`)
        let select = !capturing && report.buttons & crate::input::bit::SELECT != 0;
        if select != self.tutorial_select {
            self.tutorial_select = select;
            let now = self.clock.elapsed().as_millis() as i64;
            self.tutorial_has = self.play.as_mut().is_some_and(|p| p.tutorial_button(select, now)) && select;
        }
        if self.tutorial_has {
            report.buttons &= !crate::input::bit::SELECT;
        }
        // a one-handed layout's half (`onehand::PadHand`): its stick walks, and
        // with a window up its buttons are the window's
        let layout = crate::onehand::hand();
        self.pad_hand.capture(layout, &mut report, capturing);
        let hand_window = !capturing && self.play.as_mut().is_some_and(|p| p.hand_window() || p.keyboard_typing());
        let windows = !capturing && self.pad_hand.frame(layout, &mut report, hand_window, self.play.as_ref().is_some_and(|p| p.map.open));
        self.pad_way(layout, &report);
        // (a window up, the d-pad's ways are its, whatever the page made of
        // them; the map keeps the player's, whose own key can be on one)
        let window = self.play.as_ref().is_some_and(|p| p.window_up() && !p.map.open);
        let f = if windows { self.pad_edge.frame(report.buttons, capturing, window, &crate::binds::Binds::default()) } else { crate::settings::with_hand_binds(|b| self.pad_edge.frame(report.buttons, capturing, window, b)) };
        // the macros' triggers read the controllers as they hold them
        let held = crate::macros::Held { buttons: f.held, sticks: report.sticks, triggers: report.triggers };
        // the HUD's quick menus get one axis of the d-pad at a time
        // (`input::OneAxis`); windows, the map and macros get both
        let menus = self.play.as_ref().is_some_and(|p| matches!(p.mode, 0 | 38) && !p.map.open);
        report.buttons = self.one_axis.frame(f.fields, menus);
        // a stick's way in a macro's trigger is the trigger's, not the game's
        report.sticks = crate::settings::with_hand_binds(|b| b.mask_ways(report.sticks));
        // every button a capture took, in order (a trigger takes them all;
        // any other capture the first, and is done), those it took let go
        // (a trigger is kept at the first), and the sticks for a trigger
        if let Some(p) = self.play.as_mut() {
            for i in (0..16u8).filter(|i| f.caught & (1 << i) != 0) {
                p.capture_button(i);
            }
            if capture == Some(crate::bindpage::Column::Trigger) {
                for i in (0..16u8).filter(|i| f.let_go & (1 << i) != 0) {
                    p.capture_button_up(i);
                }
                p.capture_axes(held.sticks);
            }
        }
        if self.touch.used {
            report.merge(&self.touch.report());
            connected = true;
        }
        // the headset's motion controllers, laid out by `vr::hands`
        if self.hands.there {
            report.merge(&self.hands.report);
            connected = true;
        }
        // the headset's View Lock and Voice Commands (none without one)
        if self.vr_buttons(&mut report) {
            connected = true;
        }
        // the player's macros (`macros`, the client's): the pad as they and
        // every source set it (PCSX2's), the game's frames their clock;
        // none while a page waits for a key, a button or a trigger
        let now = self.clock.elapsed().as_secs_f64() * 1000.0;
        let game_frame = self.macro_frame;
        let before = report.buttons;
        report = crate::settings::with_hand_binds(|b| self.macro_run.frame(now, game_frame, capturing, &held, &report, b));
        if report.buttons != before && crate::input::trace() {
            crate::say(&format!("[pad] macros: {:#06x} (the sources {before:#06x})", report.buttons));
        }
        // ○ pressed by a macro alone (no source holds it) never turns a
        // slot's auto (Heirloom petition 4859: a macro's ○ held a second did)
        let macro_circle = report.buttons & crate::input::bit::CIRCLE != 0 && before & crate::input::bit::CIRCLE == 0;
        if let Some(p) = self.play.as_mut() {
            p.macro_circle = macro_circle;
            p.button_macro = self.macro_run.pressing(now);
        }
        // a macro set up: the pad is there from then on, controller or none
        connected |= self.macro_run.connects();
        // dead, the pad still reaches a loot roll's strips (`Play::pad_frozen`)
        let frozen = self.play.as_ref().is_some_and(|p| p.pad_frozen());
        let keys = self.console.poll(report, connected, motors, frozen);
        // `EQOA_PAD_TRACE=1`: every pad key, as the game gets it
        if crate::input::trace() {
            for &(k, down) in &keys {
                crate::say(&format!("[pad] {} {}", crate::input::key_name(k), if down { "down" } else { "up" }));
            }
        }
        let aspect = self.gfx.as_ref().map_or(4.0 / 3.0, |g| g.config.width as f32 / g.config.height as f32);
        if let (Some(p), Some(w)) = (self.play.as_mut(), self.walker.as_mut()) {
            p.pad_mode(self.console.mode());
            p.fishing_pad(self.console.sticks());
            p.dyepick_pad(self.console.sticks());
            for (k, down) in keys {
                p.set_key(k, down, w, aspect);
            }
        }
        self.pad_rows(el, &f.rows);
        #[cfg(any(target_arch = "wasm32", target_os = "android"))]
        if may_open_controller_chat && self.play.as_mut().is_some_and(|p| p.note_controller_chat()) {
            self.note_typing();
        }
    }

    /// One of the four ways pushed on a half controller's stick, told once
    /// (`Play::one_hand_way`).
    fn pad_way(&mut self, layout: crate::onehand::Layout, report: &crate::input::Report) {
        if !layout.pad() {
            return;
        }
        let [_, _, x, y] = report.sticks;
        let way = if y.abs().max(x.abs()) < 0.6 { None } else if y.abs() >= x.abs() { Some((y > 0.0) as usize) } else { Some(2 + (x > 0.0) as usize) };
        if way != std::mem::replace(&mut self.pad_pushed, way)
            && let (Some(w), Some(p)) = (way, self.play.as_mut())
        {
            p.one_hand_way(w);
        }
    }

    /// One-Handed Mode's frame (`onehand`): whether this window is in front,
    /// and the keys its on-screen buttons pressed, each a key pressed and let
    /// go to the dispatch below the player's own keys.
    fn one_hand(&mut self, el: &ActiveEventLoop) {
        let front = self.pads.focused && !self.unfocused;
        let locked = self.mouse.steer_locked();
        if let Some(p) = self.play.as_mut() {
            p.one_hand_front(front);
            p.steer_locked = locked;
        }
        while let Some(k) = self.play.as_mut().and_then(|p| p.one_hand_key()) {
            for down in [true, false] {
                self.keyboard(el, KeyIn::named(k, down));
            }
        }
        // a key held a moment (`onehand::Press::Hold`)
        let now = Instant::now();
        while let Some((k, ms)) = self.play.as_mut().and_then(|p| p.one_hand_hold()) {
            // (one the player holds already is the player's to let go)
            if self.held.insert(k.to_string()) || self.hand_holds.iter().any(|h| h.0 == k) {
                self.hand_holds.retain(|h| h.0 != k);
                self.hand_holds.push((k, now + std::time::Duration::from_millis(ms)));
            }
        }
        let held = &mut self.held;
        self.hand_holds.retain(|(k, until)| {
            if now >= *until {
                held.remove(*k);
            }
            now < *until
        });
        // (a box they opened, a code pasted, is theirs)
        crate::onehand::options_up(self.play.as_ref().is_some_and(|p| p.mode == 34 || p.mode == 2 && crate::onehand::options_are_up()));
        // turned off while it was on
        if locked && !crate::onehand::on() {
            self.mouse.release_all();
        }
    }

    /// One-Handed Mode's own keys (`onehand`), and the Action Menu's while it
    /// is up. True when it was one of them.
    fn one_hand_keys(&mut self, event: &KeyIn) -> bool {
        use crate::onehand::{ACTIONS, GO, SMART, STEER};
        let down = event.state == ElementState::Pressed;
        let Some(p) = self.play.as_mut() else { return false };
        if let Key::Character(c) = &event.logical_key
            && crate::onehand::inner(c)
        {
            if c == SMART {
                if !event.repeat {
                    p.smart_button(down);
                }
            } else if down && !event.repeat {
                match c.as_str() {
                    ACTIONS => p.action_menu(),
                    GO => p.go_to_target(),
                    STEER if self.mouse.steer_locked() || (p.look_free() && !p.window_up() && crate::onehand::on()) => {
                        self.mouse.steer_lock(Instant::now());
                    }
                    _ => {}
                }
            }
            return true;
        }
        let way = |k: &Key| {
            Some(match crate::binds::name_of(k)?.as_str() {
                "up" => 0,
                "down" => 1,
                "left" => 2,
                "right" => 3,
                _ => return None,
            })
        };
        if p.action_menu_up() {
            let k = match &event.logical_key {
                Key::Named(NamedKey::Enter) => Some(134),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(134),
                Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(132),
                k => way(k).map(|w: usize| [138, 139, 136, 137][w]),
            };
            return k.is_some_and(|k| p.action_menu_key(k, down && !event.repeat));
        }
        if down && !event.repeat && p.mode == 0 {
            let walk = match &event.logical_key {
                Key::Character(c) => ["w", "s", "a", "d"].iter().position(|k| c.eq_ignore_ascii_case(k)),
                k => way(k),
            };
            if let Some(w) = walk {
                p.one_hand_way(w);
            }
        }
        false
    }

    /// A controller's buttons on rows of the client's keys (`binds`, the map
    /// on R3): each row's key, pressed and let go as the keyboard's is, to
    /// the dispatch below the player's keys (`keyboard`), as a controller's.
    fn pad_rows(&mut self, el: &ActiveEventLoop, rows: &[(usize, bool)]) {
        for &(row, down) in rows {
            let Some(&key) = crate::binds::ROWS.get(row).and_then(|r| r.keys.first()) else {
                // a window's row, which has no key of its own (the EQOA menu's)
                if let (true, Some(msg), Some(p)) = (down, crate::binds::menu_of(row), self.play.as_mut()) {
                    p.keyboard = false;
                    p.menu_key(msg);
                }
                continue;
            };
            if crate::input::trace() {
                crate::say(&format!("[pad] {}'s button {}: {key}", crate::binds::ROWS[row].id, if down { "down" } else { "up" }));
            }
            if let Some(p) = self.play.as_mut() {
                p.keyboard = false;
            }
            self.keyboard(el, KeyIn::named(key, down));
        }
    }

    /// What the game has up, as the headset's controllers and commands take it.
    fn vr_place(&mut self) -> crate::vr::hands::Place {
        use crate::vr::hands::Place;
        match self.play.as_mut() {
            _ if self.host.is_some() => Place::Window,
            None => Place::Window,
            Some(p) if p.map.open => Place::Map,
            Some(p) if p.mode == 30 => Place::Quick,
            Some(p) => if p.in_the_world() { Place::Play } else { Place::Window },
        }
    }

    /// The pad's report with a voice command's tap in it, and the camera's
    /// button held taken for View Lock (`vr::lock::Held`), in the headset in
    /// play. Whether a tap is in it.
    fn vr_buttons(&mut self, report: &mut crate::input::Report) -> bool {
        let now = self.clock.elapsed().as_millis() as i64;
        let vr = crate::vr::on();
        let tap = self.extras.tap.filter(|t| vr && now < t.1);
        let locks = vr && crate::vr::lock::seen(crate::vr::locked()) && self.vr_place() == crate::vr::hands::Place::Play;
        let (buttons, long) = self.extras.held.frame(now, report.buttons, locks);
        report.buttons = buttons | tap.map_or(0, |t| t.0);
        if long {
            self.vr_lock_press();
        }
        tap.is_some()
    }

    /// View Lock's key, its held button or its command (`vr::lock::press`).
    fn vr_lock_press(&mut self) {
        use crate::vr::lock::{self, Press};
        let on = crate::vr::locked();
        let line = match lock::press(on, lock::seen(on)) {
            Press::Leave => {
                crate::settings::set_vr_lock(false);
                "View Lock is off: the view follows your head again."
            }
            Press::Enter => {
                crate::settings::set_vr_lock(true);
                "View Lock is on: moving your head moves nothing. Hold the camera button to turn it off. Stop if you feel unwell."
            }
            Press::NotYet => "View Lock is off. To turn it on: Options > Extended > System > VR (Early Alpha).",
        };
        if let Some(p) = self.play.as_mut() {
            p.vr_line(line.to_string());
        }
    }

    /// The headset's frame but its controllers', after them and before the
    /// game reads its input: Voice Commands. A command is one press, as its
    /// key's or button's.
    fn vr_frame(&mut self, el: &ActiveEventLoop) {
        use crate::vr::voice::{self, Said};
        let vr = crate::vr::on();
        let locked = crate::vr::locked();
        crate::vr::lock::seen(locked);
        let now = self.clock.elapsed().as_millis() as i64;
        let on = vr && crate::settings::client().vr_voice && self.play.is_some();
        let held = self.extras.key || self.extras.hand;
        let mut said = self.extras.talk.frame(now, on, held, ears);
        if vr {
            said.extend(self.extras.script.extract_if(.., |s| s.0 <= now).map(|s| Said::Do(s.1)));
        }
        for said in said {
            let shake = |s: &App, strength, ms| {
                if let Some(h) = &s.headset {
                    h.shake(strength, ms);
                }
            };
            match said {
                Said::Listening => shake(self, 0.3, 30),
                Said::Unclear => self.vr_line("Voice: I didn't catch that. Say \"voice help\" for the list."),
                Said::Failed(why) => self.vr_line(&format!("Voice Commands stopped: {why} Turn them off and on to try again.")),
                Said::Do(i) => {
                    let c = &voice::COMMANDS[i];
                    let place = self.vr_place();
                    crate::say(&format!("voice: {}{}", c.say[0], if voice::fits(c, place) { "" } else { ": not here" }));
                    if voice::fits(c, place) {
                        shake(self, 0.5, 60);
                        self.vr_do(el, c.does);
                    }
                }
            }
        }
    }

    fn vr_line(&mut self, text: &str) {
        if let Some(p) = self.play.as_mut() {
            p.vr_line(text.to_string());
        }
    }

    /// A command's one press.
    fn vr_do(&mut self, el: &ActiveEventLoop, does: crate::vr::voice::Does) {
        use crate::input::bit;
        use crate::vr::voice::Does;
        let Some((fights, runs)) = self.play.as_ref().map(|p| (p.auto_attack, p.autorun)) else { return };
        let pad = match does {
            Does::Pad(b) => Some(b),
            Does::Attack(on) => (fights != on).then_some(bit::CROSS),
            Does::Run(on) => (runs != on).then_some(bit::L3),
            Does::Row(id) => {
                if let Some(row) = crate::binds::row_named(id) {
                    self.pad_rows(el, &[(row, true), (row, false)]);
                }
                None
            }
            Does::Slot(bar, slot) => {
                if let Some(p) = self.play.as_mut() {
                    p.bar_slot_key(bar, slot);
                }
                None
            }
            Does::Ui(hide) => {
                if crate::hideui::hidden() != hide {
                    crate::hideui::toggle();
                }
                None
            }
            Does::Lock(on) => {
                if crate::vr::locked() != on {
                    self.vr_lock_press();
                }
                None
            }
            Does::Help => {
                for l in crate::vr::voice::help() {
                    self.vr_line(&l);
                }
                None
            }
        };
        if let Some(b) = pad {
            self.extras.tap = Some((b, self.clock.elapsed().as_millis() as i64 + VR_VOICE_TAP));
        }
    }

    /// The motion controllers' frame: their buttons for the pad's port, the
    /// client's keys they press, and the main hand's pointer. On the panel it
    /// is a mouse there; past it, it points into the world itself. Before the
    /// game reads its input.
    /// Its mouse's events go to `handle_window_event`: after
    /// `window_event` the headset's frame, begun already, is ended.
    fn vr_hands(&mut self, el: &ActiveEventLoop) {
        use crate::vr::hands::Pull;
        let now = self.clock.elapsed().as_millis() as i64;
        let script = self.hands.script.as_ref().map(|s| s.at(now));
        let seen = match (self.headset.as_ref(), script) {
            (Some(h), s) => Some((s.unwrap_or_else(|| h.hands()), h.board())),
            // `EQOA_STEREO`'s eyes, with the hands played by script
            (None, Some(s)) if crate::vr::on() => Some((s, self.gfx.as_ref().filter(|g| g.on_panel).map(|_| crate::vr::pointer::Board::panel()))),
            _ => None,
        };
        let Some((hands, board)) = self.hands.given(seen) else { return };
        let c = crate::settings::client();
        let main = c.vr_hand;
        let place = self.vr_place();
        self.hands.controls.voice = c.vr_voice;
        let pages = self.play.as_ref().filter(|p| c.vr_ring && !p.loading_up()).map(|p| p.ring_pages()).unwrap_or_default();
        self.hands.controls.pages = pages.len();
        let out = self.hands.take(now, &hands, main, place);
        self.extras.hand = out.talk;
        self.extras.jump = out.jump && !self.play.as_ref().is_some_and(|p| p.aiming());
        if self.hands.live {
            self.touch.hide();
        }
        if out.recentre && let Some(h) = self.headset.as_mut() {
            h.recentre();
        }
        let aiming = self.play.as_ref().is_some_and(|p| p.aiming());
        // (a jump is nothing on a server that offers none, `Play::jump_key`;
        // under the manual camera its key is not the jump's)
        for id in out.rows.into_iter().filter(|id| *id != "jump" || !aiming) {
            if let Some(row) = crate::binds::row_named(id) {
                self.pad_rows(el, &[(row, true), (row, false)]);
            }
        }
        self.hands.board = board;
        self.vr_ring(out.ring, out.cast, &pages);
        self.vr_point(el, board.filter(|_| self.hands.ring.is_none()), out.pull == Some(Pull::Pulled));
        match out.pull {
            Some(Pull::Pulled) => self.vr_pull(el),
            Some(Pull::LetGo) => self.vr_let_go(el),
            Some(Pull::Taken) => self.vr_taken(el),
            None => {}
        }
    }

    /// The spell ring (`vr::ring`) as the controllers have it: where it opened
    /// it stays, and a slot of it used is that slot's key pressed, once.
    fn vr_ring(&mut self, ring: Option<crate::vr::ring::Open>, cast: Option<(usize, usize)>, pages: &[crate::vr::ring::Page]) {
        let was = self.hands.ring.take();
        let Some((open, &page)) = ring.and_then(|o| Some((o, pages.get(o.page)?))) else { return };
        let at = was.map(|w| w.2).unwrap_or_else(|| {
            let (head, ahead) = self.hands.head.unwrap_or((glam::Vec3::ZERO, glam::Vec3::NEG_Z));
            let left = crate::settings::client().vr_hand == crate::vr::hands::Main::Left;
            crate::vr::ring::place(self.hands.aim.map(|a| a.0), left, head, ahead)
        });
        self.hands.ring = Some((page, open.pick, at));
        let used = cast.zip(self.play.as_mut()).is_some_and(|((_, slot), p)| {
            // (a macro held for a slot goes on an empty one, `macrogems`)
            let holds = p.ring_slot(&page, slot) || p.macro_gems.held.is_some();
            if crate::input::trace() {
                crate::say(&format!("[vr] ring: {} slot {} used{}", page.title, slot + 1, if holds { "" } else { ", empty" }));
            }
            if holds {
                p.bar_slot_key(page.bar, page.first + slot);
            }
            holds
        });
        // a tick and the menus' sound as the pick or the page moves
        let moved = was.is_some_and(|w| w.0 != page || (open.pick.is_some() && w.1 != open.pick));
        if moved && let Some(p) = self.play.as_mut() {
            p.cues.push(crate::sound::Cue::Ui(11));
        }
        if let Some(h) = &self.headset {
            if used {
                h.shake(0.4, 25);
            } else if moved {
                h.shake(0.15, 12);
            }
        }
    }

    /// Where the main hand points: a pixel of the panel where the game has
    /// something (all of it with a window up), else a creature.
    /// Looked for `VR_LOOK_MS` apart, and as the trigger is pulled (`now`).
    fn vr_point(&mut self, el: &ActiveEventLoop, board: Option<crate::vr::pointer::Board>, now: bool) {
        let was = (self.hands.on_panel.is_some(), self.hands.over, self.hands.lit);
        let hit = self.hands.aim.zip(board).and_then(|((from, dir), b)| b.hit(from, dir));
        let shut = self.play.is_some() && crate::settings::qol::off(crate::settings::qol::NO_MOUSE);
        self.hands.shut = shut;
        self.hands.on_panel = hit.filter(|(at, _)| vr_takes(shut, self.hands.pull, self.vr_on_offer(*at), !shut && self.vr_ui_at(*at)));
        (self.hands.over, self.hands.lit) = (None, None);
        if let Some((at, _)) = self.hands.on_panel {
            if let Some((g, x)) = self.gfx.as_ref().map(|g| (g.window.id(), g.from_hud((at[0] as f64, at[1] as f64)))) {
                self.handle_window_event(el, g, WindowEvent::CursorMoved { device_id: winit::event::DeviceId::dummy(), position: x.into() });
            }
            return;
        }
        if was.0 && let Some(p) = self.play.as_mut() {
            p.spell_hover(None, (1, 1));
            p.map.mini_hover(None);
            p.pointer = None;
        }
        let ray = self.hands.aim.zip(self.hands.base).map(|((from, dir), base)| crate::vr::pointer::Ray::of(base, from, dir));
        let playing = !shut && self.hands.ring.is_none() && self.host.is_none() && self.play.as_mut().is_some_and(|p| p.in_the_world());
        if let (Some(ray), Some(p), true) = (ray, self.play.as_ref(), playing) {
            if now || self.hands.looked.is_none_or(|t| t.elapsed().as_millis() >= VR_LOOK_MS) {
                self.hands.looked = Some(Instant::now());
                self.hands.over = p.creature_pointed_at(ray.sight());
            } else {
                self.hands.over = was.1;
            }
            self.hands.lit = self.hands.over.filter(|&id| {
                let there = p.actor_pos(id).map(|c| (glam::Vec3::from(c).as_dvec3() - ray.from).dot(ray.dir) as f32);
                !there.is_some_and(|t| vr_hidden(t, p.body_size(id), self.hands.solid))
            });
        }
        // a tick in the hand as it comes onto a creature
        if self.hands.lit.is_some() && self.hands.lit != was.2 && let Some(h) = &self.headset {
            h.shake(0.15, 12);
        }
    }

    /// Whether the panel's pixel `at` is on the update's notice (none in a
    /// page).
    fn vr_on_offer(&self, at: [f32; 2]) -> bool {
        self.gfx.as_ref().is_some_and(|g| crate::update::offer_part(render::ui::frame_from_window(g.hud_size(), at)).is_some())
    }

    /// Whether the panel's pixel `at` is the game's and not a gap the world
    /// shows through.
    fn vr_ui_at(&mut self, at: [f32; 2]) -> bool {
        let Some(size) = self.gfx.as_ref().map(|g| g.hud_size()) else { return false };
        if self.host.is_some() {
            return true;
        }
        let Some(p) = self.play.as_mut() else { return true };
        if !p.mouse_binds_at((at[0] as f64, at[1] as f64), size) {
            return true;
        }
        let f = render::ui::frame_from_window(size, at);
        !crate::hideui::hidden()
            && crate::hudlayout::drawn_all().iter().any(|(piece, r)| !piece.clicks_through() && (r[0]..=r[2]).contains(&f[0]) && (r[1]..=r[3]).contains(&f[1]))
    }

    /// The trigger pulled: a press where the pointer is, as the mouse's left
    /// button there but for its gestures (the look, the run), which are the
    /// sticks'; on a creature, it targeted, and the one targeted talked to
    /// or its corpse opened.
    fn vr_pull(&mut self, el: &ActiveEventLoop) {
        let Some(at) = self.hands.on_panel.map(|h| h.0) else {
            self.hands.pull = Some(Hold::Done);
            let over = self.hands.over;
            if crate::input::trace() {
                crate::say(&format!("[vr] the world pointed at: {over:?}"));
            }
            if let (Some(p), Some(id)) = (self.play.as_mut(), over) {
                p.click(Some(id), id == p.target);
                if let Some(h) = &self.headset {
                    h.shake(0.4, 25);
                }
            }
            return;
        };
        if self.host.is_some() || self.vr_on_offer(at) {
            self.hands.pull = Some(Hold::Host);
            self.vr_button(el, ElementState::Pressed);
            return;
        }
        // a finger's: no keyboard at hand, so an edit box shows the game's own
        crate::editbox::screen_touched();
        let chat = self.play.as_ref().is_some_and(|p| !p.map.open) && {
            let hud = match (self.play.as_mut(), self.gfx.as_ref()) {
                (Some(p), Some(g)) => p.hud_press(at, g.hud_size()),
                _ => false,
            };
            if hud {
                self.hands.pull = Some(Hold::Hud);
                return;
            }
            self.chat_button(true, true)
        };
        let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref()) else { return };
        self.hands.pull = Some(if p.map.open {
            p.map.mouse_button(false, true, at);
            Hold::Map
        } else if chat {
            Hold::Chat
        } else if p.spell_gem_press(at, g.hud_size(), p.session.now()) {
            Hold::Gem
        } else {
            Hold::Click(at)
        });
    }

    /// The trigger let go: what its press began ended.
    fn vr_let_go(&mut self, el: &ActiveEventLoop) {
        let Some(pull) = self.hands.pull.take() else { return };
        let at = [self.cursor.0 as f32, self.cursor.1 as f32];
        let view = self.last_view;
        if crate::input::trace() {
            crate::say(&format!("[vr] let go at {at:.0?}: {pull:?}"));
        }
        match pull {
            Hold::Done => {}
            Hold::Host => self.vr_button(el, ElementState::Released),
            Hold::Chat => {
                self.chat_button(true, false);
                // (its click is a mouse's: the chat line it opened is typed on
                // the game's own keys here)
                if let Some(p) = self.play.as_mut() {
                    p.keyboard = false;
                }
            }
            Hold::Click(from) => {
                if (from[0] - at[0]).hypot(from[1] - at[1]) <= VR_CLICK_SLIDE {
                    self.vr_click(from);
                }
            }
            Hold::Map | Hold::Hud | Hold::Gem => {
                let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref()) else { return };
                let click = match pull {
                    Hold::Map => p.map.mouse_button(false, false, at).map(|c| c.at()),
                    Hold::Gem if !p.spell_gem_release(at, g.hud_size(), p.session.now(), view) => Some((at[0] as f64, at[1] as f64)),
                    Hold::Hud => {
                        p.hud_release();
                        None
                    }
                    _ => None,
                };
                if let Some((x, y)) = click {
                    self.vr_click([x as f32, y as f32]);
                }
            }
        }
    }

    /// The controllers gone with the trigger held: what its press held let go
    /// of as when the mouse's pointer leaves the window, and nothing clicked.
    fn vr_taken(&mut self, el: &ActiveEventLoop) {
        let Some(hold) = self.hands.pull.take() else { return };
        if crate::input::trace() {
            crate::say(&format!("[vr] taken away: {hold:?}"));
        }
        if let Some(id) = self.gfx.as_ref().map(|g| g.window.id()).filter(|_| hold != Hold::Done) {
            self.handle_window_event(el, id, WindowEvent::CursorLeft { device_id: winit::event::DeviceId::dummy() });
        }
    }

    /// A click on the panel: the windows' and the HUD's alone, never a
    /// creature's behind it (`click`).
    fn vr_click(&mut self, at: [f32; 2]) {
        let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref()) else { return };
        p.point(crate::mouse::Click::Target(at[0] as f64, at[1] as f64), g.hud_size(), true);
        if let Some(h) = &self.headset {
            h.shake(0.25, 15);
        }
    }

    fn vr_button(&mut self, el: &ActiveEventLoop, state: ElementState) {
        if let Some(id) = self.gfx.as_ref().map(|g| g.window.id()) {
            self.handle_window_event(el, id, WindowEvent::MouseInput { device_id: winit::event::DeviceId::dummy(), state, button: MouseButton::Left });
        }
    }

    /// The sticks `UpdateControls` reads: the keyboard's (`controls`), the
    /// pad's and the mouse's drag (`Mouse::look`, which moves an orbiting
    /// camera itself), axis by axis the one further from rest.
    fn sticks(&mut self) -> [f32; 4] {
        self.snapping = false;
        if self.play.as_ref().is_some_and(|p| p.cutscene.active()) {
            self.mouse.discard();
            self.touch.take_look();
            return [0.0; 4];
        }
        // the map up (`map.rs`): a finger's drag and pinch are its, the walk
        // stands (the pad's sticks go to it in `Play::map_frame`)
        if let Some(p) = self.play.as_mut().filter(|p| p.map.open) {
            let (tx, ty, pinch) = self.touch.take_look();
            p.map.touch(tx, ty, pinch);
            self.mouse.discard();
            return [0.0; 4];
        }
        let mut a = self.controls().axes();
        // the pointers' looks, taken every frame, applied only in play with
        // the camera free
        let (tx, ty, pinch) = self.touch.take_look();
        let dead = self.play.as_ref().is_some_and(|p| p.is_dead());
        // (the update's notice, `update`, takes none of it: the look and the
        // walk go on under it)
        let free = !dead && self.play.as_ref().is_none_or(|p| p.look_free());
        let aim = !dead && self.play.as_ref().is_some_and(|p| p.aiming());
        let inverted = self.play.as_ref().is_some_and(|p| p.options.inverted != 0);
        let mut pad = self.console.sticks();
        // half a controller has one stick: in first person and the Follow
        // camera, whose turn is the other's, its push to the side turns
        if crate::onehand::hand().pad() && self.walker.as_ref().is_some_and(|w| matches!(w.cam.camera_mode, 0 | 2)) {
            pad = [pad[2], pad[1], 0.0, pad[3]];
        }
        if let Some(w) = &self.walker {
            pad[0] = crate::mouse::pad_turn(pad[0], crate::mouse::right_is_right(), aim || crate::freecam::on(), w.cam.camera_mode, inverted);
        }
        // Snap Turn, for two eyes: the stick's and the keys' push to the side
        // (Home's and End's too, the follow orbit's) taken here, and turned a
        // step at a time below; smooth while aiming and in Freecam
        let step = crate::settings::client().snap_turn;
        let snaps = step != 0 && free && !crate::freecam::on() && crate::vr::on();
        let snap = if snaps {
            let k = self.game_keys();
            let ends = if self.walker.as_ref().is_some_and(|w| w.cam.camera_mode == 3) { k[6] - k[7] } else { 0.0 };
            let x = [a[0], pad[0], ends].into_iter().fold(0.0, |m: f32, v| if v.abs() > m.abs() { v } else { m });
            (a[0], pad[0]) = (0.0, 0.0);
            self.snap.frame(x, step, self.macro_frame)
        } else {
            0
        };
        self.snapping = snaps;
        // Freecam (`freecam`): Page Up and Page Down straight up and
        // down, Shift slower
        let freecam = crate::freecam::on();
        let held = |k: &str| self.held.contains(k) as i32 as f32;
        let (rise, slow) = (held("pageup") - held("pagedown"), self.held.contains("shift"));
        // the left button steers while the player moves (`Mouse::moving`)
        self.mouse.moving = crate::mouse::moving(&a, &pad, self.play.as_ref().is_some_and(|p| p.autorun));
        // A and D (or a stick to the side) turn both buttons' run
        // (`Mouse::side`)
        self.mouse.side = if pad[2].abs() > a[2].abs() { pad[2] } else { a[2] };
        let ((look, zoom), feel) = match self.walker.as_mut() {
            // Freecam: the keys', the sticks', the drags' and the
            // wheel's moves and looks are its camera's (`Walker::freecam`),
            // the walk's none
            Some(w) if freecam && free => {
                let ((dx, dy), wheel) = self.mouse.take_drag();
                // the keys' and the pad's, axis by axis the one further from rest
                let mut axes = a;
                for (k, p) in axes.iter_mut().zip(pad) {
                    if p * p > *k * *k {
                        *k = p;
                    }
                }
                if let Some(c) = w.freecam.as_mut() {
                    c.input = crate::freecam::Input { fwd: -axes[3], side: axes[2], rise, look: [axes[0], axes[1]], drag: [dx as f32 + tx, dy as f32 + ty], nudge: wheel + pinch, slow, inverted };
                }
                (([0.0; 2], crate::mouse::Zoom::None), [0.0; 2])
            }
            Some(w) if free => {
                // the looks turn the walk as the last console frame left it
                // (`Walker::rewind`), so the frame's walk steps on from them
                w.rewind();
                let looks = (self.mouse.look(w, inverted, self.frame_s), crate::mouse::look(w, tx, ty, pinch, inverted, self.frame_s));
                if snap != 0 {
                    let angle = crate::vr::snap::angle(step);
                    crate::mouse::turn_right(&mut w.cam, if snap > 0 { angle } else { -angle }, inverted);
                }
                looks
            }
            // the manual camera (L1 or R1 held): the mouse's and a finger's
            // drags look with it (the client's, `mouse::aim`); the wheel is
            // nothing
            Some(w) if aim => {
                let (dx, dy) = self.mouse.take_look();
                crate::mouse::aim(&mut w.cam, dx as f32 + tx, dy as f32 + ty, inverted);
                (([0.0; 2], crate::mouse::Zoom::None), [0.0; 2])
            }
            _ => {
                // a window up: the wheel and a finger's drag are its up and down
                let size = self.gfx.as_ref().map_or((640, 448), |g| (g.config.width, g.config.height));
                let lines = self.mouse.take_wheel() + crate::touch::drag_lines(ty, size);
                self.mouse.discard();
                if let Some(p) = self.play.as_mut() {
                    p.window_wheel(lines);
                }
                (([0.0; 2], crate::mouse::Zoom::None), [0.0; 2])
            }
        };
        // the wheel past the closest zoom: first person, and back
        if let (Some(p), Some(w)) = (self.play.as_mut(), self.walker.as_mut()) {
            p.wheel_style(w, zoom, &mut self.mouse.back);
        }
        // Freecam: the body stands, a window up or not
        if freecam {
            return [0.0; 4];
        }
        if dead {
            self.run_hold.apply(&mut a);
            return a;
        }
        for (i, a) in a.iter_mut().enumerate() {
            let (m, t) = if i < 2 { (look[i], feel[i]) } else { (0.0, 0.0) };
            for v in [pad[i], m, t] {
                if v * v > *a * *a {
                    *a = v;
                }
            }
        }
        // both mouse buttons: run forward, the keys' and the sticks' walk
        // left out (`Mouse::running`, `mouse::both_run`)
        if free && self.mouse.running() {
            crate::mouse::both_run(&mut a);
        }
        // a stick that ran runs until it comes back well under the threshold
        self.run_hold.apply(&mut a);
        a
    }

    /// The mouse look's hold on the pointer (`mouse::Grab`): taken while a
    /// held button drags in play with the camera free, given back when the
    /// drag ends or the look is taken (a window, the start menu, a death);
    /// once a frame (`frame`) a page's lock is looked at, which the browser
    /// ends itself on Escape.
    fn grab_pointer(&mut self, frame: bool) {
        let dead = self.play.as_ref().is_some_and(|p| p.is_dead());
        // natively, never taken by a window not in front (a press seen
        // while another window has the focus would hold the cursor there)
        let front = cfg!(target_arch = "wasm32") || self.pads.focused;
        let free = front && self.walker.is_some() && !dead && self.play.as_ref().is_none_or(|p| p.look_free() || p.aiming());
        let Some(g) = &self.gfx else { return };
        #[cfg(target_arch = "wasm32")]
        if frame && self.mouse.lock_seen(crate::web::pointer_locked(), Instant::now()) {
            crate::mouse::give_pointer(&g.window, Some(self.mouse.home()));
        }
        let _ = frame;
        match self.mouse.grab_change(free) {
            Some(true) => {
                let grab = crate::mouse::take_pointer(&g.window).unwrap_or(crate::mouse::Grab::Refused);
                self.mouse.set_grab(grab);
            }
            Some(false) => crate::mouse::give_pointer(&g.window, Some(self.mouse.home())),
            None => {}
        }
    }

    /// The focus gone (or the window minimised or covered): the mouse's
    /// holds let go and a held pointer given back where it is, not put home
    /// into this window (`Mouse::lose_focus`). Given back even when the
    /// mouse thought it free: on Windows a clip left by a grab the window
    /// no longer knows of would hold the cursor in it (`mouse::unclip`).
    fn let_go_pointer(&mut self) {
        if let Some(p) = self.play.as_mut() {
            p.spell_gem_leave();
        }
        // the voice key's let-go goes to another window
        self.extras.key = false;
        let held = self.mouse.lose_focus();
        if let Some(g) = &self.gfx {
            if held || cfg!(windows) {
                crate::mouse::give_pointer(&g.window, None);
            }
        }
    }

    /// Whether `event`, the mouse's or a finger's, does nothing: in the world
    /// of a server that says so for the session (`settings::qol::NO_MOUSE`,
    /// `NO_TOUCH`: go-eqoa-server's [OG] accounts; the owner, 2026-11-18:
    /// "only use the most basic upgrades like FPS, widescreen, no
    /// touchscreen, no mouse"), the keyboard and the controllers play. A
    /// button's press or release lets go of what the mouse held and gives
    /// the pointer back. A finger is `finger`'s (`touch_shut`). Before the
    /// world (the login, character select) and out of it both work as ever;
    /// on the update's notice too, and only there: the pointer's place is
    /// kept while it is up, and the left button and the wheel on it are its.
    fn pointer_shut(&mut self, event: &WindowEvent) -> bool {
        use crate::settings::qol;
        if self.play.is_none() {
            return false;
        }
        match event {
            WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::CursorMoved { .. } if qol::off(qol::NO_MOUSE) => {
                #[cfg(not(target_arch = "wasm32"))]
                if crate::update::offer_shown() {
                    if let WindowEvent::CursorMoved { position, .. } = event {
                        self.cursor = self.gfx.as_ref().map_or((position.x, position.y), |g| g.on_hud((position.x, position.y)));
                        self.offer_drag();
                    } else if matches!(event, WindowEvent::MouseInput { button: MouseButton::Left, .. } | WindowEvent::MouseWheel { .. }) && self.on_offer() {
                        return false;
                    }
                }
                if matches!(event, WindowEvent::MouseInput { .. }) {
                    #[cfg(not(target_arch = "wasm32"))]
                    crate::update::offer_release();
                    self.mouse.release_all();
                    self.mouse.discard();
                    self.grab_pointer(false);
                }
                true
            }
            _ => false,
        }
    }

    /// Whether a finger does nothing (`settings::qol::NO_TOUCH`, an [OG]
    /// account's world; `pointer_shut`'s rule): the touch pad hidden and every
    /// finger let go. (A finger on the update's notice is its, `finger`.)
    fn touch_shut(&mut self) -> bool {
        use crate::settings::qol;
        if self.play.is_none() || !qol::off(qol::NO_TOUCH) {
            return false;
        }
        self.touch.hide();
        self.fingers.clear();
        true
    }

    /// A finger's event (`WindowEvent::Touch`, or `EQOA_TOUCHES`'s) at
    /// window pixels `at`, to whose it is from where it came down: the touch
    /// screen's pad's, in the world and on the game's screens before it (a
    /// tap off its buttons there is a click for the screen, `host_frame`);
    /// on the update's question, the pointer's,
    /// as the mouse's is there: a tap is a click where it came down (`tap`),
    /// and a finger put down on the question's list drags it, as a press
    /// there does.
    fn finger(&mut self, id: u64, phase: crate::touch::Phase, at: [f32; 2], size: (u32, u32)) {
        use crate::touch::Phase;
        #[cfg(target_os = "android")]
        if phase == Phase::Started {
            self.pad_last = false;
        }
        crate::tutorial::used(crate::tutorial::Device::Touch);
        // A touch on a controller-opened chat's text brings the device's
        // keyboard up: a browser shows it only during the gesture, before a
        // queued touchpad click is handled in the next frame.
        #[cfg(any(target_arch = "wasm32", target_os = "android"))]
        if phase == Phase::Ended && !self.touch_edit() && self.play.as_ref().is_some_and(|p| p.controller_chat_text_at(render::ui::frame_from_window(size, at))) {
            #[cfg(target_arch = "wasm32")]
            crate::web::focus_touch_text();
            #[cfg(target_os = "android")]
            crate::android::want_text(true);
        }
        let p = render::ui::frame_from_window(size, at);
        // the update's notice: a finger put down on it is its on any account
        #[cfg(not(target_arch = "wasm32"))]
        let offer = crate::update::offer_part(p).is_some() || self.fingers.iter().any(|f| f.0 == id && matches!(f.1, Finger::OfferList | Finger::Pointer));
        #[cfg(target_arch = "wasm32")]
        let offer = false;
        if !offer && self.touch_shut() {
            return;
        }
        if let Some(p) = self.play.as_mut()
            && p.map.touch_button(id, phase, at, size)
        {
            p.keyboard = false;
            p.touched = true;
            return;
        }
        let editing = self.touch_edit();
        self.touch.set_edit(editing);
        let whose = match phase {
            Phase::Started => {
                // a touch screen's: no keyboard at hand until a key is pressed
                crate::editbox::screen_touched();
                // Move HUD: a finger on a piece takes it (`hudlayout`)
                let hud = !editing && self.play.as_mut().is_some_and(|pl| pl.hud_press(at, size));
                // on the loot rolls' strips: theirs (a drag scrolls them)
                let rolls = !editing && !hud && self.walker.is_some() && self.play.as_ref().is_some_and(|pl| pl.rolls_cover(at, size));
                let w = if hud {
                    Some(Finger::Hud)
                } else if rolls {
                    Some(Finger::Rolls(at[1].round() as i32))
                } else {
                    self.finger_on(p)
                };
                self.fingers.retain(|f| f.0 != id);
                if let Some(w) = w {
                    self.fingers.push((id, w));
                }
                w
            }
            // a finger whose press was not seen: whose one put down there now is
            _ => self.fingers.iter().find(|f| f.0 == id).map(|f| f.1).or_else(|| self.finger_on(p)),
        };
        let Some(whose) = whose else { return };
        if matches!(phase, Phase::Ended | Phase::Cancelled) {
            self.fingers.retain(|f| f.0 != id);
        }
        match whose {
            Finger::Hud => {
                if let Some(pl) = self.play.as_mut() {
                    match phase {
                        Phase::Started => {}
                        Phase::Moved => {
                            pl.hud_drag(at, size);
                        }
                        Phase::Ended | Phase::Cancelled => {
                            pl.hud_release();
                        }
                    }
                }
            }
            Finger::Pad => {
                // as the options have it now (the Extended page's touch rows),
                // edited by the fingers while Move Touch Pad is on in play
                self.touch.opts = crate::settings::touch_options(size);
                self.touch.touch(id, phase, at, Instant::now(), size);
                self.touch.save_if_requested(crate::settings::keep_touch_options);
                if let Some(p) = self.play.as_mut() {
                    p.keyboard = false;
                }
            }
            Finger::Pointer => {
                if let Some(down) = self.taps.touch(id, phase, at, size) {
                    self.tap(down, size);
                }
            }
            Finger::Rolls(was) => {
                if let Some(down) = self.taps.touch(id, phase, at, size) {
                    // a tap: a click where it came down (a choice, a count)
                    self.click(crate::mouse::Click::Target(down[0] as f64, down[1] as f64), true);
                } else if phase == Phase::Moved {
                    let lines = crate::touch::drag_lines(at[1].round() - was as f32, size);
                    let cur = (at[0] as f64, at[1] as f64);
                    if let Some(pl) = self.play.as_mut() {
                        pl.roll_wheel(cur, size, lines);
                    }
                    if let Some(f) = self.fingers.iter_mut().find(|f| f.0 == id) {
                        f.1 = Finger::Rolls(at[1].round() as i32);
                    }
                }
            }
            Finger::OfferList => {
                #[cfg(not(target_arch = "wasm32"))]
                match phase {
                    Phase::Started => {
                        if let Some(cues) = crate::update::offer_click(p, self.clock.elapsed().as_millis() as i64) {
                            self.ui_cues(cues);
                        }
                    }
                    Phase::Moved => {
                        crate::update::offer_drag(p, self.clock.elapsed().as_millis() as i64);
                    }
                    Phase::Ended | Phase::Cancelled => {
                        crate::update::offer_release();
                    }
                }
            }
        }
    }

    /// Whether the touch pad is edited now (Move Touch Pad, `touch::editing`):
    /// on, in play with nothing over the world.
    /// The window the touch screen's pad is laid out in, whose shape says
    /// which of its two layouts.
    fn touch_window(&self) -> (u32, u32) {
        self.gfx.as_ref().map_or((0, 0), |g| {
            let s = g.window.inner_size();
            (s.width, s.height)
        })
    }

    fn touch_edit(&self) -> bool {
        crate::touch::editing() && !crate::settings::qol::off(crate::settings::qol::NO_TOUCH)
            && self.play.as_ref().is_some_and(|p| !(p.window_up() || p.map.open))
    }

    /// Whose a finger put down at frame point `p` is now (`Finger`): none's
    /// in the viewer, which has neither a world nor the game's screens.
    fn finger_on(&self, p: [f32; 2]) -> Option<Finger> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            match crate::update::offer_part(p) {
                Some(crate::update::OfferPart::List) => return Some(Finger::OfferList),
                Some(crate::update::OfferPart::Window) => return Some(Finger::Pointer),
                None => {}
            }
        }
        let _ = p;
        (self.walker.is_some() || self.host.is_some()).then_some(Finger::Pad)
    }

    /// A finger's tap where the pointer is taken, at window pixels `at`
    /// (where it came down): the click the mouse's would be there, to the
    /// first that takes it, in the mouse's order: the update's question (its
    /// choices), the game's screens before the world.
    fn tap(&mut self, at: [f32; 2], size: (u32, u32)) {
        let p = render::ui::frame_from_window(size, at);
        #[cfg(not(target_arch = "wasm32"))]
        {
            if crate::update::offer_shown()
                && let Some(cues) = crate::update::offer_click(p, self.clock.elapsed().as_millis() as i64)
            {
                self.ui_cues(cues);
                return;
            }
        }
        if let Some(h) = self.host.as_mut() {
            h.tap(p);
        }
    }

    /// Whether an edit box of the game's has the keys (one of the screens'
    /// before the world, or play's: the chat line, and a window's, the
    /// trade's chat line among them, `Play::keyboard_typing`), told to a page
    /// or Android when it changes: a phone's or a tablet's own keyboard comes
    /// up for it there (`web::want_text`, `android::want_text`), but not for
    /// a controller-opened chat until its text is touched, nor on Android for
    /// any other box (mail, a report) while a controller is what was used
    /// last: the game's keyboard is its, and a touch brings the phone's.
    fn note_typing(&mut self) {
        let on = match self.host.as_ref() {
            Some(h) => h.pre.typing(),
            None => self.play.as_mut().is_some_and(|p| p.keyboard_typing()),
        };
        #[cfg(any(target_arch = "wasm32", target_os = "android"))]
        let controller_chat = self.play.as_ref().is_some_and(|p| p.controller_chat());
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        let controller_chat = false;
        // (petition 7091: both keyboards came up over mail and reports)
        #[cfg(target_os = "android")]
        let controller_chat = controller_chat || (on && self.pad_last);
        let typing = (on, controller_chat);
        if typing != std::mem::replace(&mut self.typing, typing) {
            #[cfg(target_arch = "wasm32")]
            crate::web::want_text(on, controller_chat);
            #[cfg(target_os = "android")]
            crate::android::want_text(on && !controller_chat);
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        self.sync_ime();
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        if !on && crate::ime::composing() {
            crate::ime::compose("", None);
        }
        #[cfg(target_arch = "wasm32")]
        crate::ime::note_window(self.gfx.as_ref().filter(|_| on).and_then(|g| crate::ime::caret_window(g.renderer.ui.as_ref()?, (g.config.width, g.config.height))));
    }

    /// The system's input method (Japanese, Korean, Chinese; a Mac's dead
    /// keys) on while an edit box that takes letters has the keys, and off
    /// again as it goes, with whatever was being put together: in play every
    /// key is the game's, whatever the keyboard's language. Its window opens
    /// beside the caret as last drawn.
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn sync_ime(&mut self) {
        // (`Play::typing`, the line before the HUD is up, has no edit box)
        let on = self.play.as_mut().is_some_and(|p| p.typing.is_none() && p.keyboard_typing()) && crate::editbox::field_takes_letters();
        if !on && crate::ime::composing() {
            crate::ime::compose("", None);
        }
        let Some(g) = &self.gfx else { return };
        if on != self.ime.0 {
            g.window.set_ime_allowed(on);
            self.ime = (on, None);
        }
        if on
            && let Some(at) = g.renderer.ui.as_ref().and_then(|ui| crate::ime::caret_window(ui, (g.config.width, g.config.height)))
            && self.ime.1 != Some(at)
        {
            self.ime.1 = Some(at);
            g.window.set_ime_cursor_area(winit::dpi::PhysicalPosition::new(at[0], at[1]), winit::dpi::PhysicalSize::new(at[2] as u32, at[3] as u32));
        }
    }

    /// What the input method says: what it shows so far, for the edit box to
    /// draw (`ime`), and the text it finished, which goes in once, as typed.
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn ime_event(&mut self, el: &ActiveEventLoop, e: &winit::event::Ime) {
        if let Some(k) = ime_text(e, self.ime.0 && self.play.as_mut().is_some_and(|p| p.typing.is_none() && p.keyboard_typing())) {
            self.keyboard(el, k);
        }
    }

    /// `EQOA_TOUCHES`' events due by now (ms on `clock`), as the window's.
    fn play_touches(&mut self) {
        let now = self.clock.elapsed().as_millis() as i64;
        let size = self.gfx.as_ref().map_or((1, 1), |g| g.hud_size());
        while self.touch_script.first().is_some_and(|e| e.0 <= now) {
            let (_, id, phase, at) = self.touch_script.remove(0);
            eprintln!("touch: {phase:?} {id} at ({:.0}, {:.0}), {now} ms", at[0], at[1]);
            self.finger(id, phase, at, size);
        }
    }

    /// A click in play (a finger's tap with `finger`): a window takes it
    /// first (`Play::point`); else the creature under it targeted (through
    /// the last frame's view), and with a double or right click talked to.
    fn click(&mut self, c: crate::mouse::Click, finger: bool) {
        let (Some(p), Some(g), Some(vp)) = (self.play.as_mut(), self.gfx.as_ref(), self.last_view) else { return };
        let size = g.hud_size();
        if !finger && matches!(c, crate::mouse::Click::Right(..)) && p.spell_gem_right(c.at(), size, vp) {
            return;
        }
        if p.point(c, size, finger) {
            return;
        }
        let interact = !matches!(c, crate::mouse::Click::Target(..));
        let at = p.creature_at_for(c.at(), size, vp, interact);
        // a right click on a monster, where the server offered its details:
        // its details window (`mobwnd`, Heirloom petition 3163)
        if !finger && matches!(c, crate::mouse::Click::Right(..)) && p.mob_details_click(at) {
            return;
        }
        p.click(at, interact);
    }

    /// A mouse button on the chat box's lines (`Play::chat_press`), true when it
    /// was the box's: a click on a line with no selection up, a click there as
    /// ever (the box's chat line). Phones have no such thing: no key to copy with.
    fn chat_button(&mut self, left: bool, down: bool) -> bool {
        if cfg!(target_os = "android") {
            return false;
        }
        let idle = self.mouse.idle();
        let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref()) else { return false };
        if down {
            return p.chat_press(self.cursor, g.hud_size(), left && idle);
        }
        if !left {
            return p.chat_dragging();
        }
        match p.chat_release() {
            crate::chat::Let::NotHeld => false,
            // a link's click was opened by the play (`itemlink`)
            crate::chat::Let::Done | crate::chat::Let::Link(..) | crate::chat::Let::Name(..) => true,
            crate::chat::Let::Click(x, y) => {
                self.click(crate::mouse::Click::Target(x, y), false);
                true
            }
        }
    }

    /// One of the mouse's bindable inputs (`binds::mouse_name`, a wheel's
    /// notch as `binds::wheel_name`: petition 3359) pressed or let go: true
    /// when the bindings took it (`binds::mouse_use`). A Controls or Macros
    /// page waiting for a key takes it as a key (Escape still gives up); in
    /// play, with the pointer on the world (`Play::mouse_binds_at`), one a
    /// row or a macro is on goes through the keyboard's dispatch as a key of
    /// that name (`key_input`), and is let go as it was pressed, wherever the
    /// pointer went. Anything else is the mouse's, as before (false).
    fn mouse_bind(&mut self, el: &ActiveEventLoop, name: &str, down: bool) -> bool {
        use crate::binds::MouseUse;
        if !down && let Some(i) = self.mouse_keys.iter().position(|k| k == name) {
            self.mouse_keys.remove(i);
            self.key_input(el, KeyIn::named(name, false), false);
            return true;
        }
        // the title's Options' Controls page waiting: the page's
        if let Some(h) = self.host.as_ref() {
            let Some(c) = h.pre.setup.capturing() else { return false };
            let Some(n) = self.key_name(&KeyIn::named(name, down), true, false) else { return false };
            let setup = &mut self.host.as_mut().unwrap().pre.setup;
            if down {
                setup.capture_key(&n);
            } else if c == crate::bindpage::Column::Trigger {
                setup.capture_key_up(&n);
            }
            return true;
        }
        if !down {
            return false;
        }
        match self.mouse_use(name) {
            MouseUse::Mouse => false,
            MouseUse::Capture | MouseUse::Key(_) => {
                self.mouse_keys.push(name.to_string());
                self.key_input(el, KeyIn::named(name, true), false);
                true
            }
        }
    }

    /// What `name` (one of the mouse's) pressed now is (`binds::mouse_use`):
    /// in play, a page's capture, a row's key on the world, or the mouse's.
    fn mouse_use(&mut self, name: &str) -> crate::binds::MouseUse {
        let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref()) else { return crate::binds::MouseUse::Mouse };
        let capturing = p.capturing().is_some();
        let on_world = self.host.is_none() && self.walker.is_some() && p.mouse_binds_at(self.cursor, g.hud_size());
        let mods = self.mods;
        crate::settings::with_hand_binds(|b| crate::binds::mouse_use(name, capturing, on_world, mods, b, crate::binds::pc_shortcuts()))
    }

    /// The wheel's `steps` (up positive) while a Controls or Macros page
    /// waits for a key: each whole notch its way's key (`mouse_bind`); true
    /// when one waits (the page's list does not scroll then).
    fn wheel_capture(&mut self, el: &ActiveEventLoop, steps: f32) -> bool {
        let waits = match self.host.as_ref() {
            Some(h) => h.pre.setup.capturing().is_some(),
            None => self.play.as_ref().is_some_and(|p| p.capturing().is_some()),
        };
        if !waits {
            return false;
        }
        if let crate::binds::WheelUse::Capture(Some(name)) = crate::binds::wheel_use(steps, &mut self.wheel_notches, true, false, self.mods, &Default::default(), false) {
            self.mouse_bind(el, name, true);
            self.mouse_bind(el, name, false);
        }
        true
    }

    /// The wheel's `steps` (up positive) on the world in play, nothing over
    /// it having taken them (`binds::wheel_use`): each whole notch its way's
    /// key pressed and let go, a tap, when a row or a macro is on it; true
    /// when one is (and the camera does not zoom).
    fn wheel_bind(&mut self, el: &ActiveEventLoop, steps: f32) -> bool {
        let name = crate::binds::wheel_name(steps > 0.0);
        let on = matches!(self.mouse_use(name), crate::binds::MouseUse::Key(_));
        let pc = crate::binds::pc_shortcuts();
        let mods = self.mods;
        let mut notches = self.wheel_notches;
        let used = crate::settings::with_hand_binds(|b| crate::binds::wheel_use(steps, &mut notches, false, on, mods, b, pc));
        self.wheel_notches = notches;
        match used {
            crate::binds::WheelUse::Keys(_, n) => {
                for _ in 0..n {
                    if self.mouse_bind(el, name, true) {
                        self.mouse_bind(el, name, false);
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Fly-camera movement from the held keys, scaled by frame time.
    fn fly(&mut self) -> bool {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        if self.walker.is_some() {
            return false;
        }
        let Camera::Fly { pos, yaw, pitch } = &mut self.camera else { return false };
        let fwd = direction(*yaw, *pitch);
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let mut v = Vec3::ZERO;
        for k in &self.held {
            v += match k.as_str() {
                "w" => fwd,
                "s" => -fwd,
                "d" => right,
                "a" => -right,
                "e" => Vec3::Y,
                "q" => -Vec3::Y,
                _ => Vec3::ZERO,
            };
        }
        let speed = if self.held.contains("shift") { 400.0 } else { 80.0 };
        *pos += v * speed * dt;
        v != Vec3::ZERO
    }

    /// F11, and natively Alt+Enter: full screen (borderless, on the window's
    /// monitor) and back, which the Extended page's Display shows
    /// (`display`).
    fn toggle_full_screen(&mut self) {
        if let Some(g) = &self.gfx {
            let full = g.window.fullscreen().is_none();
            g.window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
            crate::display::seen(full);
            crate::say(&format!("display: {} (a key)", if full { "full screen" } else { "a window" }));
        }
    }

    /// The renderer on a configured surface (or none: an offscreen target of
    /// the configuration's size), then the scene. `ps2_sums`: the adapter can
    /// add up the ground fog's sums, so the options' Ground Fog at PS2 blends
    /// it as a PS2 frame keeps it (`render::fog16`); without, as it is.
    fn attach(&mut self, window: Arc<Window>, surface: Option<wgpu::Surface<'static>>, config: wgpu::SurfaceConfiguration, device: wgpu::Device, queue: wgpu::Queue, ps2_sums: bool) {
        // in front or not as it opens: a window opened behind another (the
        // system can refuse a program the front) has no `Focused` to say so
        self.pads.focused = window.has_focus();
        // a device lost is made again (`gpulost`, `recover`)
        crate::gpulost::watch(&device, false);
        let mut renderer = Renderer::new(&device, &queue, config.format);
        say_refused(&mut renderer);
        renderer.set_ps2_sums(ps2_sums);
        renderer.set_ps2_sequential(fog_sequential());
        if !ps2_sums {
            eprintln!("ground fog: blended as it is (the adapter cannot add up its sums in float textures)");
        }
        if let Some(f) = arial(&self.lib) {
            renderer.set_font(&device, &queue, &f);
            if let Some(t) = renderer.text.as_mut() {
                crate::letters::follow_plates(t, &f);
            }
        }
        if let Some(p) = self.play.as_mut() {
            p.attach_ui(&mut renderer, &device, &queue, config.format, &self.lib);
        }
        // the window's pipelines are made: this API draws here (`gpustart`);
        // a start that dies making them tries the other the next time
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(s) = self.gpu_start.take() {
            s.done();
        }
        let depth = render::depth_view(&device, config.width, config.height);
        let offscreen = surface.is_none().then(|| offscreen_target(&device, &config));
        self.gfx = Some(Gfx { window, pc_cursor: None, surface, offscreen, in_flight: None, pair: None, panel: None, on_panel: false, device, queue, config, depth, renderer, models: Vec::new(), title: "EQOA".into(), present_modes: Vec::new(), resized: false, whole: None, surface_state: crate::surface::State::Ready, surface_retry: None, remade: false, instance: self.instance.clone() });
        // before the world there is nothing to load: the pregame draws
        if self.host.is_some() {
            if let Some(g) = &self.gfx {
                g.window.request_redraw();
            }
            return;
        }
        self.load();
    }

    /// The graphics device lost (`gpulost`): a new one made in its place and
    /// everything drawn made again on it (`reattach`), the game going on;
    /// natively at once, in a page once the browser gives one (`web::remake`,
    /// a frame or more later, the frames meanwhile drawing nothing). Where
    /// none can be had, or the new one is lost again within
    /// `gpulost::REPEAT`, or it refuses what was made on it: natively the
    /// window closes for the game to start again (`gpulost::give_up`, logged
    /// out first as the update's restart is: a login still held would refuse
    /// the next), a page says so and keeps WebGL2 for its next load
    /// (`web::give_up`). Whether the frame goes on.
    fn recover(&mut self, el: &ActiveEventLoop) -> bool {
        if !self.made_again(el) {
            return false;
        }
        if !crate::gpulost::lost() || self.gfx.is_none() {
            return true;
        }
        crate::freeze::doing("the graphics made again after a loss");
        // the headset's session is the lost device's: let go before it
        if self.headset.take().is_some() {
            crate::say("VR: the graphics device was lost: the game goes on on the screen");
        }
        // Android, in the back: no window to make a device's surface on until
        // `resumed`, and nothing drawn until then
        #[cfg(target_os = "android")]
        if self.gfx.as_ref().is_some_and(|g| g.surface.is_none()) {
            return true;
        }
        #[cfg(target_arch = "wasm32")]
        let webgl = crate::web::on_webgl();
        #[cfg(not(target_arch = "wasm32"))]
        let webgl = false;
        if crate::gpulost::again_soon(webgl) {
            let why = format!("the graphics device was lost again ({}) within {} s of the last time", crate::gpulost::why(), crate::gpulost::REPEAT.as_secs());
            self.give_up_gfx(el, &why);
            return false;
        }
        #[cfg(target_arch = "wasm32")]
        match crate::web::remake(self.gfx.as_ref().map(|g| &g.device)) {
            // the browser's answer to come: the game goes on, drawing nothing
            None => true,
            Some(Ok(p)) => {
                // WebGL2 after WebGPU, on a fresh canvas: winit's window (its
                // input, its size) made again on it, the old one let go
                let window = if p.new_window {
                    match el.create_window(p.attrs) {
                        Ok(w) => Some(Arc::new(w)),
                        Err(e) => {
                            self.give_up_gfx(el, &format!("no window on the fresh canvas ({e})"));
                            return false;
                        }
                    }
                } else {
                    None
                };
                self.reattach(window, Some(p.surface), p.config, p.device, p.queue, p.ps2_sums, Vec::new());
                self.made_again(el)
            }
            Some(Err(e)) => {
                self.give_up_gfx(el, &e);
                false
            }
        }
        // Ray Tracing's try of Vulkan (`look_at_vulkan`): the new device on
        // Vulkan's instance, kept for the next starts once it is on the
        // window; failing, on the old instance as before, and the failure
        // kept (`gpustart::Retry::failed`)
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((vulkan, retry)) = self.vulkan_try.take() {
            let old = self.instance.replace(vulkan);
            match self.remake() {
                Ok((surface, config, device, queue, ps2_sums, modes)) => {
                    self.reattach(None, surface, config, device, queue, ps2_sums, modes);
                    retry.done();
                    return self.made_again(el);
                }
                Err(e) => {
                    crate::say(&format!("graphics: Vulkan's device for Ray Tracing could not be made ({e}): made again on the API before"));
                    retry.failed();
                    self.instance = old;
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        match self.remake() {
            Ok((surface, config, device, queue, ps2_sums, modes)) => {
                self.reattach(None, surface, config, device, queue, ps2_sums, modes);
                self.made_again(el)
            }
            Err(e) => {
                self.give_up_gfx(el, &format!("no new graphics device ({e})"));
                false
            }
        }
    }

    /// A new device that would not make something made on it
    /// (`gpulost::refused`) draws nothing more: the game stops cleanly
    /// (`give_up_gfx`). Whether the frame goes on.
    fn made_again(&mut self, el: &ActiveEventLoop) -> bool {
        let Some(r) = crate::gpulost::refused() else { return true };
        self.give_up_gfx(el, &format!("the new graphics device refused what was made on it ({r})"));
        false
    }

    /// `recover` could not: natively the window closes for the game to start
    /// again (logged out first), a page stops with its notice (`web::give_up`).
    fn give_up_gfx(&mut self, el: &ActiveEventLoop, why: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        crate::gpulost::give_up(why);
        #[cfg(target_arch = "wasm32")]
        crate::web::give_up(why);
        if let Some(p) = self.play.as_mut() {
            p.log_out();
        }
        el.exit();
    }

    /// Natively, a new device on the window's surface (or offscreen, under
    /// `EQOA_OFFSCREEN`) of the instance it was made on, as `resumed` made
    /// the first.
    #[cfg(not(target_arch = "wasm32"))]
    #[allow(clippy::type_complexity)]
    fn remake(&mut self) -> Result<(Option<wgpu::Surface<'static>>, wgpu::SurfaceConfiguration, wgpu::Device, wgpu::Queue, bool, Vec<wgpu::PresentMode>), String> {
        let g = self.gfx.as_ref().ok_or("no window")?;
        let instance = self.instance.clone().ok_or("no instance")?;
        if g.surface.is_none() && g.offscreen.is_some() {
            let power_preference = wgpu::PowerPreference::from_env().unwrap_or_default();
            let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference, ..Default::default() })).map_err(|e| format!("adapter: {e}"))?;
            render::rt::note_adapter(&adapter);
            render::rt::set_wanted(crate::settings::client().ray_tracing);
            render::rt::set_gi(traced_gi());
            render::rt::set_reflect(traced_reflect());
            let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).map_err(|e| format!("device: {e}"))?;
            let info = adapter.get_info();
            crate::say(&format!("graphics: a new device on {} ({:?}), offscreen", info.name, info.backend));
            return Ok((None, g.config.clone(), device, queue, render::fog16::supported(&adapter), Vec::new()));
        }
        // Android: the window takes one surface at a time (another made while
        // the old stands is refused, ERROR_NATIVE_WINDOW_IN_USE_KHR, which
        // wgpu panics at: Heirloom 4385), so the old is let go first
        #[cfg(target_os = "android")]
        if let Some(old) = self.gfx.as_mut().and_then(|g| g.surface.take())
            && let_go_surface(old)
        {
            return Err("the window's swap chain was still held by a frame".into());
        }
        let g = self.gfx.as_ref().ok_or("no window")?;
        crate::freeze::doing("the graphics made again after a loss: the window's surface");
        let surface = instance.create_surface(g.window.clone()).map_err(|e| format!("surface: {e}"))?;
        // the card the first was made on (`resumed`): the faster of two, or
        // as `WGPU_POWER_PREF` says. Asked for neither, a laptop's new
        // device went to its built-in graphics, which a planned remake
        // (Traced Light turned on) then lost (2026-12-07, an RTX 5070
        // Laptop's Radeon)
        let power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance);
        crate::freeze::doing("the graphics made again after a loss: the graphics card asked for");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference, compatible_surface: Some(&surface), ..Default::default() })).map_err(|e| format!("adapter: {e}"))?;
        let info = adapter.get_info();
        crate::bugnote::set_graphics(&info);
        render::rt::note_adapter(&adapter);
        render::rt::set_wanted(crate::settings::client().ray_tracing);
        render::rt::set_gi(traced_gi());
        render::rt::set_reflect(traced_reflect());
        crate::freeze::doing("the graphics made again after a loss: the new device");
        let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).map_err(|e| format!("device: {e}"))?;
        crate::freeze::doing("the graphics made again after a loss: what the window can show");
        let size = g.window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("the surface cannot be configured")?;
        config.format = config.format.remove_srgb_suffix();
        let offered = surface.get_capabilities(&adapter).present_modes;
        config.present_mode = present_mode(&offered, crate::settings::vsync());
        crate::say(&format!("graphics: a new device on {} ({:?}, driver {} {})", info.name, info.backend, info.driver, info.driver_info));
        Ok((Some(surface), config, device, queue, render::fog16::supported(&adapter), offered))
    }

    /// The window on a new device in place of the lost one (`recover`): the
    /// old one's every object let go, a new renderer as `attach` makes it,
    /// and what the client keeps on the CPU made again on it: the character
    /// and the sky (`Gfx::models`), the HUD's layer (`Play::attach_ui`), the
    /// map's pictures (`Map::device_changed`); the rest as a texture pack's
    /// change makes it again (`texpack::redraw_all`, `retexture`): the
    /// creatures as they are next applied, the spell effects, the rings, the
    /// gears, the world's zones in place, the flora and the effect volumes,
    /// before the world the pregame's layer and stages. The session, the
    /// world, the walk and the windows are not touched; a page's window is
    /// replaced by `new_window` when the device is on a fresh canvas
    /// (`web::remake`'s fallback to WebGL2).
    #[allow(clippy::too_many_arguments)]
    fn reattach(&mut self, new_window: Option<Arc<Window>>, surface: Option<wgpu::Surface<'static>>, config: wgpu::SurfaceConfiguration, device: wgpu::Device, queue: wgpu::Queue, ps2_sums: bool, present_modes: Vec<wgpu::PresentMode>) {
        let Some(mut old) = self.gfx.take() else { return };
        // the old surface let go before the new one is configured: a window
        // keeps one swap chain, and the new surface's configuring failed
        // while the old one's was still there (Vulkan's "native window in
        // use", wgpu's "Invalid surface"), then acquired from (the crash
        // report of 2026-11-19, "Surface is not configured for
        // presentation"). The rest of the old goes at the end of this
        // function, as before.
        crate::freeze::doing("the graphics made again after a loss: the lost surface let go");
        if let Some(s) = old.surface.take()
            && let_go_surface(s)
        {
            crate::say("graphics: the lost device's swap chain was still held by a frame; let go without its teardown");
        }
        let Gfx { window, title, whole, config: old_config, .. } = old;
        let window = new_window.unwrap_or(window);
        crate::gpulost::watch(&device, true);
        crate::texpack::redraw_all();
        let mut config = config;
        // the size the window has now (a page's canvas keeps its own)
        if surface.is_some() && cfg!(not(target_arch = "wasm32")) {
            config.width = old_config.width;
            config.height = old_config.height;
        }
        crate::freeze::doing("the graphics made again after a loss: the renderer");
        let mut renderer = Renderer::new(&device, &queue, config.format);
        say_refused(&mut renderer);
        renderer.set_ps2_sums(ps2_sums);
        renderer.set_ps2_sequential(fog_sequential());
        if let Some(f) = arial(&self.lib) {
            renderer.set_font(&device, &queue, &f);
            if let Some(t) = renderer.text.as_mut() {
                crate::letters::follow_plates(t, &f);
            }
        }
        if let Some(p) = self.play.as_mut() {
            p.map.device_changed();
            p.attach_ui(&mut renderer, &device, &queue, config.format, &self.lib);
        }
        let depth = render::depth_view(&device, config.width, config.height);
        let offscreen = surface.is_none().then(|| offscreen_target(&device, &config));
        let mut g = Gfx { window, pc_cursor: None, surface, offscreen, in_flight: None, pair: None, panel: None, on_panel: false, device, queue, config, depth, renderer, models: Vec::new(), title, present_modes, resized: true, whole, surface_state: crate::surface::State::Configure, surface_retry: None, remade: false, instance: self.instance.clone() };
        // the character and the sky in their places (`load`'s order)
        if self.walker.is_some() {
            self.body_at = usize::MAX;
            // placed by the frame, as every frame places it
            if let Some(body) = self.body_model.as_ref() {
                let textures = render::library_textures(&self.lib);
                self.body_at = g.models.len();
                g.models.push(g.renderer.upload(&g.device, &g.queue, body, &[render::IDENTITY], &textures));
            }
            if self.sky_at.is_some() {
                self.sky_at = crate::sky::upload(&mut g.renderer, &g.device, &g.queue, &self.lib, &mut g.models);
            }
        }
        // configured here, or (a minimised window) as the first frame with a
        // size begins (`acquire`); an error not the new device's refusal
        // (`gpulost::refused`) but the surface's, made again (`surface`)
        if g.surface.is_some() {
            crate::freeze::doing("the graphics made again after a loss: the window's surface configured");
            g.configure_surface();
        }
        g.window.request_redraw();
        self.gfx = Some(g);
        self.textures_drawn = crate::texpack::generation();
        crate::freeze::doing("the graphics made again after a loss: the world's pictures");
        self.retexture(true);
        // said on the page with the loss's reason, before `recovered` lets it go
        #[cfg(target_arch = "wasm32")]
        crate::web::recovered();
        crate::gpulost::recovered();
        // what is left of `old` goes as this ends
        crate::freeze::doing("the graphics made again after a loss: the lost device let go");
    }

    /// The pad before the world: every source as libpad's one port, its keys
    /// to the pregame's window (`VIWindowManager::Update`'s 128..).
    fn poll_pad_host(&mut self) {
        crate::onehand::options_up(self.host.as_ref().is_some_and(|h| h.pre.setup.in_options()));
        let (mut report, mut connected, motors) = self.pads.poll();
        self.arrival_pad(report.buttons);
        if report.buttons != 0 || report.sticks.iter().any(|v| v.abs() > 0.5) {
            self.touch.hide();
            crate::tutorial::used(crate::tutorial::Device::Pad);
        }
        if let Some(s) = &self.pad_script {
            report.merge(&s.at(self.clock.elapsed().as_millis() as i64));
            connected = true;
        }
        // the player's own buttons, and a capture's for the title's Controls
        // and Macros pages (a trigger's: every button pressed, those let go,
        // the sticks)
        let capture = self.host.as_ref().and_then(|h| h.pre.setup.capturing());
        // half a controller works the title's windows (`onehand::PadHand`)
        self.pad_hand.capture(crate::onehand::hand(), &mut report, capture.is_some());
        let hand = capture.is_none() && self.pad_hand.frame(crate::onehand::hand(), &mut report, true, false);
        let f = if hand { self.pad_edge.frame(report.buttons, false, true, &crate::binds::Binds::default()) } else { crate::settings::with_hand_binds(|b| self.pad_edge.frame(report.buttons, capture.is_some(), true, b)) };
        if let Some(h) = self.host.as_mut() {
            for i in (0..16u8).filter(|i| f.caught & (1 << i) != 0) {
                h.pre.setup.capture_button(i);
            }
            if capture == Some(crate::bindpage::Column::Trigger) {
                for i in (0..16u8).filter(|i| f.let_go & (1 << i) != 0) {
                    h.pre.setup.capture_button_up(i);
                }
                h.pre.setup.capture_axes(report.sticks);
            }
        }
        report.buttons = f.fields;
        report.sticks = crate::settings::with_hand_binds(|b| b.mask_ways(report.sticks));
        // a button on F9's row: the art swapped, as F9 does before the world
        // (the other rows of the client's keys are play's)
        if f.rows.iter().any(|&(row, down)| down && crate::binds::ROWS[row].id == "art") {
            self.toggle_era();
        }
        if self.touch.used {
            report.merge(&self.touch.report());
            connected = true;
        }
        if self.hands.there {
            report.merge(&self.hands.report);
            connected = true;
        }
        let keys = self.console.poll(report, connected, motors, false);
        let Some(h) = self.host.as_mut() else { return };
        for (k, down) in keys {
            if crate::input::trace() {
                crate::say(&format!("[pad] {} {}", crate::input::key_name(k), if down { "down" } else { "up" }));
            }
            h.key(k, down);
        }
    }

    /// One frame before the world: the pregame's windows on the 2D layer
    /// over a black frame (the loading screen's gears while the world's files
    /// come), then the world entered once they are in.
    fn host_frame(&mut self, el: &ActiveEventLoop, game_frame: bool) {
        // the touch screen's pad over the game's screens as over a window of
        // the world's: every button the pad's, a stick only inside its ring,
        // and a tap off them a click for the screen (`Host::click`, as the
        // mouse's); its drags scroll the screen's list (character select's,
        // `Host::scroll`), in the frame's pixels
        self.touch.window = true;
        self.touch.opts = crate::settings::touch_options(self.touch_window());
        self.touch.set_edit(false);
        let taps = self.touch.take_clicks();
        let (_, look_y, _) = self.touch.take_look();
        if let (Some(h), Some(g)) = (self.host.as_mut(), self.gfx.as_ref()) {
            let size = (g.config.width, g.config.height);
            for c in taps {
                let (x, y) = c.at();
                h.tap(render::ui::frame_from_window(size, [x as f32, y as f32]));
            }
            if look_y != 0.0 {
                let dy = render::ui::frame_from_window(size, [0.0, look_y])[1] - render::ui::frame_from_window(size, [0.0, 0.0])[1];
                h.scroll(0.0, dy);
            }
        }
        self.poll_pad_host();
        if self.sound.is_none() {
            self.sound = crate::sound::make(std::path::Path::new(&crate::disc_path(None)));
        }
        let now = self.clock.elapsed().as_millis() as i64;
        let vr = self.headset.as_ref().is_some_and(|h| h.begun());
        let Some(g) = &mut self.gfx else { return };
        let Some(host) = self.host.as_mut() else { return };
        // what the world's lighting and water will draw with, compiled
        // meanwhile (`render::ahead`)
        let ahead = programs_wanted(&g.renderer, &g.device);
        g.renderer.programs_ready(&g.device, &g.queue, ahead);
        g.on_panel = false;
        let size = (g.config.width, g.config.height);
        let done = host.frame(&mut g.renderer, &g.device, &g.queue, g.config.format, size, now, game_frame, self.sound.as_mut());
        // the touch screen's pad over them (shown from the first touch; on a
        // touch-first device from the start), dimmed as over a window
        if self.touch.shown
            && let Some(ui) = g.renderer.ui.as_mut()
        {
            crate::touch::draw_pad(ui, &g.device, &g.queue, &mut self.touch, size, true, host.ui_parts());
        }
        // the update's question over the game's screens (`update`)
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some((vui, assets)), Some(ui)) = (host.ui_parts(), g.renderer.ui.as_mut()) {
            let mut r = assets.raster(ui);
            r.ui.anchor = render::ui::Anchor::Middle;
            let quiet = host.pre.quiet();
            crate::update::offer_frame(crate::update::Moment { quiet, plain: quiet, world: false, now });
            crate::update::offer_draw(vui, &mut r, now);
            // and Show FPS's count in the corner (`fpsmeter`)
            crate::fpsmeter::draw(&mut r);
            if let Some((at, _)) = self.hands.on_panel {
                crate::vr::pointer::draw(&mut r, render::ui::frame_from_window(size, at), self.hands.pull.is_some());
            }
        }
        g.set_title(title(None));
        let covered = self.covered_script.iter().any(|&(a, b)| (a..b).contains(&now)) || page_hidden() || crate::gpulost::lost();
        let frame = match g.acquire(covered) {
            Ok(f) => f,
            // covered: the headset's frame is drawn all the same
            Err(_) if vr && !crate::gpulost::lost() => None,
            Err(_) => {
                self.hidden_until = hidden_gap();
                return;
            }
        };
        self.hidden_until = None;
        let window = window_view(&frame, &g.offscreen);
        let target = match (self.headset.as_mut().filter(|_| vr), &window) {
            (Some(h), _) => h.picture(&g.device, size),
            (None, Some(w)) => w.clone(),
            (None, None) => return,
        };
        let mut enc = g.device.create_command_encoder(&Default::default());
        // the options' Text and HUD, every texture of the 2D layer drawn this
        // frame
        render::ui::set_text_filter(crate::settings::client().text);
        render::ui::set_hud_filter(crate::settings::client().hud);
        render::set_mipmaps(crate::settings::client().mipmaps);
        // Texture Filtering and HDR Lighting the world's (a window's 3D's
        // here); Edge Smoothing and Glow only over a world's scene
        image_finish(&mut g.renderer, false);
        let f = g.renderer.scale.targets(&g.device, &target, &g.depth, size);
        // the frame cleared black (`SetClearColor(0, 0, 0, 1)`), with CLIENT's
        // loading screen's gears in its corner while it is up
        let gears: Vec<render::Draw> = host.gears().into_iter().map(render::Draw::Model).collect();
        let view = if gears.is_empty() { render::View { clear: Vec3::ZERO, ..render::View::daylight(glam::Mat4::IDENTITY) } } else { crate::loading::view(size) };
        g.renderer.draw(&g.queue, &mut enc, &f.color, &f.depth, &view, &gears);
        // a window's 3D (character select's preview, creation's model): the
        // 2D made before it under it, the rest over it
        let split = g.renderer.ui.as_ref().and_then(|u| u.split.map(|s| (s, u.quads.len())));
        match (split, host.pre.scene()) {
            (Some((s, n)), Some(scene)) => {
                g.renderer.draw_ui(&g.device, &mut enc, &f.color, &f.depth, f.size, 0..s);
                // the pixels a 2D quad over the viewport covers: a plate over it hides all of it
                let [x, y, w, h] = crate::pregame::stage::viewport_pixels(f.size, scene.viewport);
                if w > 0 && h > 0 {
                    let draws: Vec<render::Draw> = scene.models.iter().map(|&m| render::Draw::Model(m)).collect();
                    g.renderer.draw_viewport(&g.queue, &mut enc, &f.color, &f.depth, &scene.view, &draws, [x, y, w, h]);
                    // then its particles (`VIParticleSystem::Render` after the actors)
                    if !scene.billboards.is_empty() {
                        let textures = render::library_textures(&host.pre.res.lib);
                        let (v, p) = scene.camera;
                        g.renderer.draw_billboards_viewport(&g.device, &g.queue, &mut enc, &f.color, &f.depth, v, p, &scene.billboards, &textures, [x, y, w, h]);
                    }
                }
                g.renderer.draw_ui(&g.device, &mut enc, &f.color, &f.depth, f.size, s..n);
            }
            _ => g.renderer.draw_text(&g.device, &mut enc, &f.color, &f.depth, f.size),
        }
        g.renderer.scale.resolve(&mut enc, &target);
        if let Some(h) = self.headset.as_mut().filter(|_| vr) {
            h.show_picture(&g.device, &mut enc, window.as_ref().map(|w| (w, size)));
        }
        g.queue.submit([enc.finish()]);
        if let Some(h) = self.headset.as_mut() {
            h.end();
        }
        shoot(&mut self.shots, g, now, &host.pre.describe());
        match frame {
            Some(f) => g.queue.present(f),
            None => {
                crate::gpulost::poll(&g.device, wgpu::PollType::wait_indefinitely());
            }
        }
        match done {
            crate::pregame::host::Done::Stay => {}
            crate::pregame::host::Done::Quit => el.exit(),
            crate::pregame::host::Done::Play(entered, lib, src) => self.begin_play(entered, lib, src),
        }
    }

    /// Back from the world to the game's own screens (`Msg0777Done`): the
    /// world let go (`UnloadWorld`), and the pregame at CLIENT again, its
    /// files read anew under its loading screen, then the server list (a
    /// logout) or the lost connection's notice.
    fn back_to_pregame(&mut self, shared: crate::pregame::Shared) {
        let disconnect = self.play.as_ref().and_then(|p| if p.quit { None } else { p.disconnected });
        crate::say(&match disconnect {
            None => "logged out: back to the server list".to_string(),
            Some(r) => format!("disconnected (reason {r}): back to the game's screens"),
        });
        // the creatures' sounds go with them, their loops stopped, and the
        // character's own body's
        if let (Some(p), Some(s)) = (self.play.as_mut(), self.sound.as_mut()) {
            p.let_go_sounds(s);
        }
        if let (Some(cs), Some(s)) = (self.walker.as_mut().and_then(|w| w.sprite.as_mut()), self.sound.as_mut()) {
            cs.stop_sounds(&mut s.sink());
        }
        // the weather's rain and wind (petition 4116: a storm's rain looped on
        // at character select)
        if let Some(wx) = self.weather.as_mut() {
            wx.silence(self.sound.as_mut());
        }
        self.touch.cancel_edit();
        // the world and all it drew go off this thread (`letgo`): freed here,
        // the window stood still for over a minute where the computer had put
        // them out on its disk (Live petition 8415)
        let play = self.play.as_mut().map(crate::play::Play::heavy);
        self.play = None;
        let zones = self.streamer.take().map(stream::Streamer::into_zones);
        let world = (self.walker.take(), self.particles.take(), self.held_fx.take(), self.fx.take(), self.flora.take());
        self.batches.clear();
        self.sky_batches.clear();
        self.entering = None;
        self.swapping = None;
        self.sky_at = None;
        if let Some(s) = self.sound.as_mut() {
            s.world_changed();
            // out of the world: the Music Player's track stops with it
            s.jukebox = None;
            s.battle_music(None);
            s.release_sounds(&self.walker_sounds);
        }
        self.walker_sounds.clear();
        let mut drawn = None;
        if let Some(g) = &mut self.gfx {
            drawn = Some((std::mem::take(&mut g.models), std::mem::take(&mut g.renderer.strips), g.renderer.ui.take()));
            if let Some(t) = g.renderer.text.as_mut() {
                t.labels.clear();
                t.plates.clear();
                t.standing.clear();
            }
            g.renderer.set_decor(Default::default());
            g.renderer.set_overlay(&g.device, &g.queue, glam::Mat4::IDENTITY, &[], &|_| None);
            g.window.request_redraw();
        }
        let lib = std::mem::replace(&mut self.lib, Library::new());
        // the graphics driver's first: done with, even at a slow disk, within
        // the wait at the program's end (`letgo::wait`)
        crate::letgo::let_go((drawn, play, zones, world, lib));
        // the pregame's own art, applied at the next frame (`poll_era`)
        self.art_drawn = self.lib.view();
        self.source = Source::Models { list: Vec::new(), index: 0, tint: None };
        self.grab_pointer(false);
        let now = self.clock.elapsed().as_millis() as i64;
        self.host = Some(crate::pregame::host::Host::new(crate::pregame::Pregame::back(shared, disconnect, now), now));
    }

    /// The world entered from the pregame: its library and walk (`main.rs`'s
    /// `world_library`), and `Play` on the session, as `eqoa play` starts
    /// them.
    fn begin_play(&mut self, entered: Box<crate::pregame::Entered>, lib: Library, src: Source) {
        let crate::pregame::Entered { session, player, dump } = *entered;
        crate::say(&format!("in the world as {} after the pregame", player.name));
        let mut play = crate::play::Play::new(session, player, dump);
        play.booted = true;
        // the game's words and the HUD's texture names, read with the pregame's files
        if let Some(h) = &self.host {
            // the server's folder's copy first (`s2`: the patcher's)
            play.words = crate::s2::get().words().or_else(|| h.pre.res.words.clone());
            play.ui_textures = h.pre.res.textures.clone();
        }
        if let (Some(h), Some(s)) = (self.host.as_mut(), self.sound.as_mut()) {
            h.stop_music(s);
        }
        self.booted = self.host.take().map(|h| h.pre.shared);
        self.host = None;
        self.lib = lib;
        // the art it was read in (`world_library`): turned at the next frame
        // if the window's is other (`poll_era`)
        self.art_drawn = self.lib.view();
        self.source = src;
        self.play = Some(play);
        if let Some(g) = &mut self.gfx {
            // the name plates' font, as `attach` sets it
            if let Some(f) = arial(&self.lib) {
                g.renderer.set_font(&g.device, &g.queue, &f);
                if let Some(t) = g.renderer.text.as_mut() {
                    crate::letters::follow_plates(t, &f);
                }
            }
            // the pregame's 2D layer goes; the HUD makes its own
            g.renderer.ui = None;
        }
        self.load();
    }

    /// Ctrl+V, Ctrl+C and Ctrl+X (⌘ on a Mac) while an edit box is on the screen:
    /// paste at its caret, copy what it holds, cut it (`clipboard`, `editbox`). With
    /// none up, Ctrl+C with a chat box on the screen copies its lines selected or
    /// its newest (`chat::copy_text`), and the rest are the keys they always were.
    /// A key this takes goes no further, its repeat and release too. A page's are
    /// the browser's (`web/main.js`).
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn clipboard_key(&mut self, e: &KeyEvent) -> bool {
        use winit::keyboard::{KeyCode, PhysicalKey};
        #[cfg(target_os = "macos")]
        let held = self.super_held;
        #[cfg(not(target_os = "macos"))]
        let held = self.ctrl_held;
        // the release of a key the copy took is the copy's too: it was never
        // pressed as far as the game knows (a C let go ends R2's history)
        if e.state != ElementState::Pressed {
            let ours = self.clip_key == Some(e.physical_key);
            if ours {
                self.clip_key = None;
            }
            return ours;
        }
        // its repeats too, Ctrl let go first or not
        if e.repeat && self.clip_key == Some(e.physical_key) {
            return true;
        }
        if !e.repeat {
            self.clip_key = None;
        }
        if !held {
            return false;
        }
        // by the letter, or where it is on a keyboard that has no Latin letters
        let which = match &e.logical_key {
            Key::Character(c) if c.is_ascii() => c.to_ascii_lowercase(),
            _ => match e.physical_key {
                PhysicalKey::Code(KeyCode::KeyV) => "v".to_string(),
                PhysicalKey::Code(KeyCode::KeyC) => "c".to_string(),
                PhysicalKey::Code(KeyCode::KeyX) => "x".to_string(),
                _ => return false,
            },
        };
        // no edit box up, Copy is the chat box's (`chat::copy_text`), when it is
        // on the screen with a line in it; the rest stay the game's keys
        let (field, lines) = (crate::editbox::field_up(), crate::chat::copy_text());
        if !matches!(which.as_str(), "v" | "c" | "x") || !(field || (which == "c" && lines.is_some())) {
            return false;
        }
        if e.repeat {
            return true;
        }
        self.clip_key = Some(e.physical_key);
        if !field {
            if let Some(text) = lines {
                crate::clipboard::copy(text);
                crate::chat::copied();
            }
            return true;
        }
        match which.as_str() {
            "v" => crate::clipboard::paste(),
            _ => {
                if let Some(text) = crate::editbox::field_text() {
                    crate::clipboard::copy(text);
                    if which == "x" {
                        crate::editbox::ask_cut();
                    }
                }
            }
        }
        true
    }

    /// The keyboard's dispatch below the player's own keys (`binds`): a key as
    /// the window's event gives it, or one the client sends itself (a
    /// release the system never sent, `let_go_keys`; a controller's button on
    /// a key's row, `pad_rows`), to the window that has the keys, else to
    /// play.
    fn keyboard(&mut self, el: &ActiveEventLoop, event: KeyIn) {
        // a key let go is let go of, whichever window takes the
        // event: an arrow held to walk and let go over the start
        // menu would walk on after it
        if event.state == ElementState::Released
            && let Some(n) = held_name(&event.logical_key)
        {
            self.held.remove(&n);
            // the voice key, whatever came up while it was held
            // (with Shift by then too)
            if n == ";" || n == ":" {
                self.extras.key = false;
            }
        }
        if crate::onehand::on() && self.one_hand_keys(&event) {
            return;
        }
        // Backspace, free in play: the tutorial's card's (`tutorial`)
        if event.logical_key == Key::Named(NamedKey::Backspace)
            && let Some(p) = self.play.as_mut()
            && (event.repeat && p.tutorial_up() || !event.repeat && p.tutorial_button(event.state == ElementState::Pressed, self.clock.elapsed().as_millis() as i64))
        {
            return;
        }
        // F9 (`era`): the art swapped, whatever window is up
        if event.state == ElementState::Pressed && !event.repeat && event.logical_key == Key::Named(NamedKey::F9) {
            self.toggle_era();
            return;
        }
        // F3: a bug report, Support's request form on Bug Report, from the
        // world on a server that offered bug reports (`Play::open_bug_report`)
        if event.logical_key == Key::Named(NamedKey::F3)
            && let Some(p) = self.play.as_mut()
            && p.session.bug_reports
        {
            if event.state == ElementState::Pressed && !event.repeat {
                p.open_bug_report();
            }
            return;
        }
        // F2: Freecam turned (the client's own, `freecam`; F2 makes
        // no code in the game's keyboard table), whatever window is up, so
        // the key its notice names always brings the camera back
        if event.logical_key == Key::Named(NamedKey::F2)
            && let Some(p) = self.play.as_mut()
        {
            if event.state == ElementState::Pressed && !event.repeat {
                p.toggle_freecam();
            }
            return;
        }
        // The map (`map.rs`), while it is up, takes every key.
        if let Some(p) = self.play.as_mut().filter(|p| p.map.open) {
            let name = match &event.logical_key {
                Key::Named(NamedKey::Escape) => Some("escape".to_string()),
                Key::Named(NamedKey::Backspace) => Some("backspace".to_string()),
                Key::Named(NamedKey::Enter) => Some("enter".to_string()),
                Key::Named(NamedKey::Space) => Some("space".to_string()),
                k => held_name(k),
            };
            if let Some(n) = name {
                p.map.keyboard_key(&n, event.state == ElementState::Pressed, event.repeat);
            }
            return;
        }
        // The edit box (mode 2) takes the keyboard: characters type,
        // Backspace, Escape (cancel), Enter (done; in a box of lines a new
        // line, and Shift+Enter done, `enter_key`), the arrows move the
        // caret (with the soft keyboard showing, its cursor; Insert
        // presses its key).
        // the number pad's layout types on the screen's keyboard
        if let Some(p) = self.play.as_mut()
            && (p.mode == 2 || p.quick_typing() || p.options_typing())
            && crate::onehand::hand() == crate::onehand::Layout::NumberPad
            && let Some(k) = event.code.and_then(crate::onehand::number_pad_name).and_then(crate::onehand::number_pad_types)
        {
            let down = event.state == ElementState::Pressed;
            if !(down && event.repeat) {
                if p.mode == 2 { p.edit_key(k, down) } else if p.options_typing() { p.panel_key(k, down) } else { p.quick_key(k, down) };
            }
            return;
        }
        if let Some(p) = self.play.as_mut()
            && p.mode == 2
        {
            let down = event.state == ElementState::Pressed;
            let soft = !p.edit_pad_only();
            if p.inline_editing() && event.repeat && event.logical_key == Key::Named(NamedKey::Enter) {
                return;
            }
            let named = match &event.logical_key {
                Key::Named(NamedKey::Backspace) => Some(8),
                Key::Named(NamedKey::Escape) => Some(27),
                Key::Named(NamedKey::Enter) => Some(enter_key(self.shift_held)),
                Key::Named(NamedKey::ArrowLeft) => Some(if soft { 136 } else { 17 }),
                Key::Named(NamedKey::ArrowRight) => Some(if soft { 137 } else { 18 }),
                Key::Named(NamedKey::ArrowUp) => Some(if soft { 138 } else { 19 }),
                Key::Named(NamedKey::ArrowDown) => Some(if soft { 139 } else { 20 }),
                Key::Named(NamedKey::Insert) => Some(134),
                _ => None,
            };
            if let Some(k) = named {
                p.edit_key(k, down);
            } else if down && let Some(t) = &event.text {
                for k in crate::editbox::typed_keys(t) {
                    p.edit_key(k, true);
                }
            }
            return;
        }
        // The quick-chat menus (mode 30): the arrows are the game's
        // cursor keys (17-20), its directions, held to edit (a key's
        // repeat would start the hold again, so it is dropped); Enter
        // (13) is the chat line over a menu and X in the editor, as
        // is E; Escape or Backspace (27) and Z (122) close a menu or
        // back out of the editor. The editor's edit box takes the
        // keyboard as the edit box does.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.mode == 30
        {
            let down = event.state == ElementState::Pressed;
            if p.quick_typing() {
                let soft = !p.edit_pad_only();
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(13),
                    Key::Named(NamedKey::ArrowLeft) => Some(if soft { 136 } else { 17 }),
                    Key::Named(NamedKey::ArrowRight) => Some(if soft { 137 } else { 18 }),
                    Key::Named(NamedKey::ArrowUp) => Some(if soft { 138 } else { 19 }),
                    Key::Named(NamedKey::ArrowDown) => Some(if soft { 139 } else { 20 }),
                    Key::Named(NamedKey::Insert) => Some(134),
                    _ => None,
                };
                if let Some(k) = named {
                    p.quick_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.quick_key(k, true);
                    }
                }
                return;
            }
            let k = match &event.logical_key {
                Key::Named(NamedKey::ArrowUp) => Some(19),
                Key::Named(NamedKey::ArrowLeft) => Some(17),
                Key::Named(NamedKey::ArrowRight) => Some(18),
                Key::Named(NamedKey::ArrowDown) => Some(20),
                Key::Named(NamedKey::Enter) => Some(13),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(134),
                Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(27),
                Key::Character(c) if c.eq_ignore_ascii_case("z") => Some(122),
                _ => None,
            };
            if let Some(k) = k {
                if !(down && event.repeat) {
                    p.quick_key(k, down);
                }
                return;
            }
        }
        // The dyers' colour picker (`dyeplay`), while it is up: the arrows
        // (the d-pad), Enter (OK on its buttons, a swatch taken), Escape
        // (Cancel), Tab (a row down), Page Up and Page Down (L1, R1: by ten),
        // and hex digits, '#' and Backspace (the colour typed). Every key is
        // its while it is up; held arrows repeat in the picker, not here.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.dyepick_owns()
        {
            let down = event.state == ElementState::Pressed;
            let k = match &event.logical_key {
                Key::Named(NamedKey::ArrowUp) => Some(19),
                Key::Named(NamedKey::ArrowDown) => Some(20),
                Key::Named(NamedKey::ArrowLeft) => Some(17),
                Key::Named(NamedKey::ArrowRight) => Some(18),
                Key::Named(NamedKey::Enter) => Some(13),
                Key::Named(NamedKey::Escape) => Some(27),
                Key::Named(NamedKey::Tab) => Some(9),
                Key::Named(NamedKey::PageUp) => Some(140),
                Key::Named(NamedKey::PageDown) => Some(142),
                _ => None,
            };
            if let Some(k) = k {
                if !(down && event.repeat) {
                    p.dyepick_key(k, down);
                }
            } else if down && matches!(&event.logical_key, Key::Named(NamedKey::Backspace)) {
                p.dyepick_char('\u{8}');
            } else if down && let Some(t) = &event.text {
                for c in t.chars().filter(|c| c.is_ascii_hexdigit() || *c == '#') {
                    p.dyepick_char(c);
                }
            }
            return;
        }
        // A server's player search (`searchwnd`), while it is up: the
        // arrows, Enter or E (X: Search, a tell), Escape or Backspace
        // (it closes), Q (square: an invite), ` and Tab (L1 and R1:
        // the column sorted by). Every other key goes to it too, for
        // nothing, as S2 takes `VIWndGame`'s keys.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.search_open()
        {
            use crate::startmenu::keys as K;
            let down = event.state == ElementState::Pressed;
            let k = match &event.logical_key {
                Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
                Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
                Key::Named(NamedKey::Enter) => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(133),
                Key::Character(c) if c.as_str() == "`" || c.as_str() == "~" => Some(140),
                Key::Named(NamedKey::Tab) => Some(142),
                Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                _ => None,
            };
            if let Some(k) = k
                && !(down && event.repeat)
            {
                p.search_key(k, down);
            }
            return;
        }
        // The bestiary (`bestiaryplay`): the arrows left and right turn its
        // pages, Escape or Backspace (triangle) closes it. Until 2026-12-10 it
        // had no keyboard of its own: the arrows went to the walk, so a page
        // turned only by the d-pad or a click on the page line's ends (Live
        // petition 6008: "Bestiary doesn't seem to have a way to advance
        // pages? ... it only has a Triangle exit").
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.bestiary_owns()
        {
            let down = event.state == ElementState::Pressed;
            if let Some(k) = bestiary_key_of(&event.logical_key)
                && !(down && event.repeat)
            {
                p.bestiary_key(k, down);
            }
            return;
        }
        // The group finder (`groupfinderplay`): the arrows, Enter or E (X),
        // Escape or Backspace (triangle), Q (square: every level), C or Tab
        // (circle: the other page); its note's edit box takes the keyboard.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.group_finder_owns()
        {
            let down = event.state == ElementState::Pressed;
            let typing = p.group_finder_typing();
            if let Some(k) = group_finder_key_of(&event.logical_key, typing) {
                // held, the arrows repeat by the window's own clock
                if typing || !(down && event.repeat) {
                    p.group_finder_key(k, down);
                }
            } else if typing && down && let Some(t) = &event.text {
                for k in crate::editbox::typed_keys(t) {
                    p.group_finder_key(k, true);
                }
            }
            return;
        }
        // The chess window (`chessplay`): the group finder's keys, but that Enter, `/`, T
        // and R open its chat line as in play, and Space is ✕ too; the line takes the
        // keyboard. Held, an arrow goes on.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.chess_owns()
        {
            let down = event.state == ElementState::Pressed;
            if p.chess_typing() {
                if let Some(k) = group_finder_key_of(&event.logical_key, true) {
                    p.chess_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.chess_key(k, true);
                    }
                }
                return;
            }
            if let Some(begun) = window_chat_key(&event.logical_key, !p.reply_name.is_empty()) {
                if down && !event.repeat {
                    p.chess_chat(begun);
                }
                return;
            }
            if matches!(event.logical_key, Key::Named(NamedKey::Space)) {
                if !event.repeat {
                    p.chess_key(crate::pointer::key::CROSS, down);
                }
                return;
            }
            if let Some(k) = group_finder_key_of(&event.logical_key, false)
                && (!event.repeat || (crate::startmenu::keys::LEFT..=crate::startmenu::keys::DOWN).contains(&k))
            {
                p.chess_key(k, down);
            }
            return;
        }
        // The live client's group search (mode 42, `groupsearch`): the
        // arrows, Enter or E (X), Escape or Backspace (triangle), Q (square:
        // the help), Tab and ` (R1 and L1: the column sorted by); its edit
        // takes the keyboard.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.lfg_owns()
        {
            let down = event.state == ElementState::Pressed;
            if p.lfg_typing() {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(13),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    _ => None,
                };
                if let Some(k) = named {
                    p.lfg_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.lfg_key(k, true);
                    }
                }
                return;
            }
            use crate::startmenu::keys as K;
            let k = match &event.logical_key {
                Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
                Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
                Key::Named(NamedKey::Enter) => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(133),
                Key::Character(c) if c.as_str() == "`" || c.as_str() == "~" => Some(140),
                Key::Named(NamedKey::Tab) => Some(142),
                Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                _ => None,
            };
            if let Some(k) = k
                && !(down && event.repeat)
            {
                p.lfg_key(k, down);
            }
            return;
        }
        // The bank (mode 11): the arrows, Enter or E (X), Escape
        // (triangle), Page Up and Page Down (L1, R1: the bank's page,
        // petition 3297); the auction form's editor takes the keyboard.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.bank_owns()
        {
            let down = event.state == ElementState::Pressed;
            if p.bank_typing() {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(13),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    _ => None,
                };
                if let Some(k) = named {
                    p.bank_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.bank_key(k, true);
                    }
                }
                return;
            }
            use crate::startmenu::keys as K;
            let k = match &event.logical_key {
                Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
                Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
                Key::Named(NamedKey::Enter) => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                Key::Named(NamedKey::PageUp) => Some(crate::pointer::key::L1),
                Key::Named(NamedKey::PageDown) => Some(crate::pointer::key::R1),
                _ => None,
            };
            if let Some(k) = k
                && !(down && event.repeat)
            {
                p.bank_key(k, down);
            }
            return;
        }
        // The corpse, merchant and trade windows (modes 1, 10, 15,
        // 16), and the duel's invitation and wager (43, 44, the trade's
        // copy): `npcw_key_of`'s keys; the trade's and the wager's chat
        // line, once the attack's key (G, or Space) has opened it, takes the
        // keyboard as the edit box does.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && (p.npcw_owns() || p.duel_owns())
        {
            let down = event.state == ElementState::Pressed;
            let duel = p.duel_owns();
            let send = |p: &mut crate::play::Play, k: i32, down: bool| if duel { p.duel_key(k, down) } else { p.npcw_key(k, down) };
            if (duel && p.duel_typing()) || (!duel && p.npcw_typing()) {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(13),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    _ => None,
                };
                if let Some(k) = named {
                    send(p, k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        send(p, k, true);
                    }
                }
                return;
            }
            // the trade's and the wager's own window: the keys that open the
            // chat line in play open its chat line (Enter, `/` begun with it,
            // T to `/tell `, R to `/reply `); ✕ stays on E and the click
            if down
                && !event.repeat
                && let Some(begun) = window_chat_key(&event.logical_key, !p.reply_name.is_empty())
                && p.window_chat(begun)
            {
                self.held.clear();
                return;
            }
            if let Some(k) = npcw_key_of(&event.logical_key, p.mode)
                && !(down && event.repeat)
            {
                send(p, k, down);
            }
            return;
        }
        // The blacksmith and the customer-service windows (modes 19,
        // 31, 32): the arrows, Enter or E (X), Escape (triangle), Q
        // (square: the inbox again); while the text's editor is up
        // it takes the keyboard (Enter a newline, Tab done).
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.support_owns()
        {
            let down = event.state == ElementState::Pressed;
            if p.support_typing() {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(enter_key(self.shift_held)),
                    Key::Named(NamedKey::Tab) => Some(143),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    Key::Named(NamedKey::ArrowUp) => Some(19),
                    Key::Named(NamedKey::ArrowDown) => Some(20),
                    _ => None,
                };
                if let Some(k) = named {
                    p.support_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.support_key(k, true);
                    }
                }
                return;
            }
            use crate::startmenu::keys as K;
            let k = match &event.logical_key {
                Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
                Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
                Key::Named(NamedKey::Enter) => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(133),
                Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                _ => None,
            };
            if let Some(k) = k
                && !(down && event.repeat)
            {
                p.support_key(k, down);
            }
            return;
        }
        // The mail and tell windows (modes 23, 24, 28, 29, and the buddy
        // list's and the who list's compose): the arrows, Enter or E (X), Escape
        // (triangle), Q (square: the inbox again); while a field's
        // editor is up it takes the keyboard (Enter a newline in the
        // body, Tab done).
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.mail_owns()
        {
            let down = event.state == ElementState::Pressed;
            if p.mail_typing() {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(enter_key(self.shift_held)),
                    Key::Named(NamedKey::Tab) => Some(143),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    Key::Named(NamedKey::ArrowUp) => Some(19),
                    Key::Named(NamedKey::ArrowDown) => Some(20),
                    _ => None,
                };
                if let Some(k) = named {
                    p.mail_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.mail_key(k, true);
                    }
                }
                return;
            }
            use crate::startmenu::keys as K;
            let k = match &event.logical_key {
                Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
                Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
                Key::Named(NamedKey::Enter) => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(133),
                // the Board of Memories' sort (circle), as the who list's
                Key::Character(c) if c.eq_ignore_ascii_case("c") && p.memory_list_up() => Some(135),
                Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                _ => None,
            };
            if let Some(k) = k
                && !(down && event.repeat)
            {
                p.mail_key(k, down);
            }
            return;
        }
        // The fishing window (mode 36): the attack's key casts and throws (X;
        // G, or Space as it: Space's 32 in the game's keyboard table),
        // Escape leaves (triangle), Enter its chat line, C held the chat
        // box's history with the arrows' up and down, the codes the game's
        // keyboard gives `VIWndFishing::OnKeyDown` (32, 27, 13, 67, 19, 20);
        // E the catch list's pick (X), as in the other windows; while the
        // chat line is up it takes the keyboard.
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.fishing_owns()
        {
            let down = event.state == ElementState::Pressed;
            if p.fishing_typing() {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(13),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    _ => None,
                };
                if let Some(k) = named {
                    p.fishing_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.fishing_key(k, true);
                    }
                }
                return;
            }
            let k = match &event.logical_key {
                Key::Character(c) if c.eq_ignore_ascii_case("g") => Some(32),
                Key::Named(NamedKey::Escape) => Some(27),
                Key::Named(NamedKey::Enter) => Some(13),
                Key::Named(NamedKey::ArrowUp) => Some(19),
                Key::Named(NamedKey::ArrowDown) => Some(20),
                Key::Character(c) if c.eq_ignore_ascii_case("c") => Some(99),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(134),
                _ => None,
            };
            if let Some(k) = k
                && !(down && event.repeat)
            {
                p.fishing_key(k, down);
            }
            return;
        }
        // A mercenary's windows (`mercplay`: its inventory, mode 61, and its
        // spell book over the player's, 62): the keys the player's own item
        // menu and spell book take on the keyboard (petition 2342: the
        // arrows did nothing in the merc's spell menu; only the pad's d-pad
        // and the pointer reached it).
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.merc_win_owns()
        {
            let down = event.state == ElementState::Pressed;
            // the spell window's Sets panel naming a set: an edit box's keys
            if p.merc_win_typing() {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(13),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    _ => None,
                };
                if let Some(k) = named {
                    p.merc_win_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.merc_win_key(k, true);
                    }
                }
                return;
            }
            if let Some(k) = merc_key_of(&event.logical_key, p.mode)
                && !(down && event.repeat)
            {
                p.merc_win_key(k, down);
            }
            return;
        }
        // The start menu (mode 13) takes the arrows, Enter or E (X) and
        // Escape (back), down and up (its auto-repeat); Escape in play
        // opens it (`OnKeyDown` 27).
        if let Some(p) = self.play.as_mut()
            && p.typing.is_none()
            && p.start.is_some()
        {
            use crate::startmenu::keys as K;
            let down = event.state == ElementState::Pressed;
            // the item menu's weapon set name editor (the live client's
            // `VIWndEdit`) takes the keyboard as an edit box does
            if p.items_typing() {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(13),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    _ => None,
                };
                if let Some(k) = named {
                    p.start_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.start_key(k, true);
                    }
                }
                return;
            }
            if p.mode == 13 {
                let k = match &event.logical_key {
                    Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                    Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                    Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
                    Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
                    Key::Named(NamedKey::Enter) => Some(K::CROSS),
                    Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                    Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                    _ => None,
                };
                if let Some(k) = k
                    && !(down && event.repeat)
                {
                    p.start_key(k, down);
                }
                return;
            }
            // the spell book (mode 5): its arrows include the tabs
            if p.mode == 5 {
                let k = match &event.logical_key {
                    Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                    Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                    Key::Named(NamedKey::ArrowLeft) => Some(136),
                    Key::Named(NamedKey::ArrowRight) => Some(137),
                    // the description up and down a line: the pad's R1 and R2
                    Key::Named(NamedKey::PageUp) => Some(142),
                    Key::Named(NamedKey::PageDown) => Some(143),
                    Key::Named(NamedKey::Enter) => Some(K::CROSS),
                    Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                    Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                    _ => None,
                };
                if let Some(k) = k
                    && !(down && event.repeat)
                {
                    p.book_key(k, down);
                }
                return;
            }
            // the who list (mode 35): Q asks again, C (the windows'
            // ○) sorts by the next column
            if p.mode == 35 {
                let k = match &event.logical_key {
                    Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                    Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                    Key::Named(NamedKey::Enter) => Some(K::CROSS),
                    Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                    Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(113),
                    Key::Character(c) if c.eq_ignore_ascii_case("c") => Some(135),
                    Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                    _ => None,
                };
                if let Some(k) = k
                    && !(down && event.repeat)
                {
                    p.who_key(k, down);
                }
                return;
            }
            // the character windows (the quest journal, the trainer,
            // class mastery, factions): the arrows, Enter or E, Escape
            if p.char_window() {
                let k = match &event.logical_key {
                    Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                    Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                    Key::Named(NamedKey::ArrowLeft) => Some(136),
                    Key::Named(NamedKey::ArrowRight) => Some(137),
                    Key::Named(NamedKey::Enter) => Some(K::CROSS),
                    Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                    Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                    // square (Class Mastery's points) and R1 (its other list)
                    Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(133),
                    // circle (the factions' next page)
                    Key::Character(c) if c.eq_ignore_ascii_case("c") => Some(135),
                    Key::Named(NamedKey::Tab) => Some(142),
                    _ => None,
                };
                if let Some(k) = k
                    && !(down && event.repeat)
                {
                    p.char_key(k, down);
                }
                return;
            }
            // the options, buddy and ignore lists and the guild's
            // roster (modes 34, 17/18, 26, 20/21): arrows, Enter or
            // E, Escape; C (the windows' ○) the roster's sort; left and
            // right the buddy list's; Q (□), ` (L1) and Tab (R1) the
            // Macros page's (a trigger off, a slider by ten)
            // the options' Search edit box (`options::Search`) takes the
            // keyboard as an edit box does: typed characters, Backspace,
            // Enter, Escape and the arrows across its line
            if p.options_typing() {
                let named = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(8),
                    Key::Named(NamedKey::Escape) => Some(27),
                    Key::Named(NamedKey::Enter) => Some(13),
                    Key::Named(NamedKey::ArrowLeft) => Some(17),
                    Key::Named(NamedKey::ArrowRight) => Some(18),
                    _ => None,
                };
                if let Some(k) = named {
                    p.panel_key(k, down);
                } else if down && let Some(t) = &event.text {
                    for k in crate::editbox::typed_keys(t) {
                        p.panel_key(k, true);
                    }
                }
                return;
            }
            if p.panel_up() {
                let k = match &event.logical_key {
                    Key::Named(NamedKey::ArrowUp) => Some(K::UP),
                    Key::Named(NamedKey::ArrowDown) => Some(K::DOWN),
                    Key::Named(NamedKey::ArrowLeft) => Some(K::LEFT),
                    Key::Named(NamedKey::ArrowRight) => Some(K::RIGHT),
                    Key::Named(NamedKey::Enter) => Some(K::CROSS),
                    Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(K::CROSS),
                    Key::Character(c) if c.eq_ignore_ascii_case("c") => Some(135),
                    Key::Character(c) if c.eq_ignore_ascii_case("q") => Some(133),
                    Key::Character(c) if c == "`" => Some(140),
                    Key::Named(NamedKey::Tab) => Some(142),
                    Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Backspace) => Some(K::ESCAPE),
                    _ => None,
                };
                if let Some(k) = k
                    && !(down && event.repeat)
                {
                    p.panel_key(k, down);
                }
                return;
            }
            // the buff window holding the keys (`buffwnd`, petition 1761; C
            // held and Z give it them, as R2 and L2): Enter selects the lit
            // buff (✕), Backspace takes it off (□), Escape lets go
            // (the arrows come as the d-pad's)
            if p.typing.is_none() && (p.mode == 0 || p.mode == 38) && !event.repeat && p.buffs.focused() {
                match &event.logical_key {
                    Key::Named(NamedKey::Enter) => {
                        p.buff_key(134, down);
                        return;
                    }
                    Key::Named(NamedKey::Backspace) => {
                        p.buff_key(133, down);
                        return;
                    }
                    Key::Named(NamedKey::Escape) => {
                        p.buff_key(132, down);
                        return;
                    }
                    // Z, as L2: let go
                    Key::Character(c) if c.eq_ignore_ascii_case("z") => {
                        p.buff_key(141, down);
                        return;
                    }
                    _ => {}
                }
            }
            // (a one-handed layout's back key held a little long closes one
            // thing: its repeat opens nothing)
            if p.mode == 0 && down && !(event.repeat && crate::onehand::on()) && event.logical_key == Key::Named(NamedKey::Escape) {
                p.open_start_menu(true);
                return;
            }
        }
        // The game's keys (`VIWndGame::OnKeyDown`): Enter opens the
        // edit box R3 opens, `/` one begun with it, R one to `/reply`,
        // T one to `/tell` (`Play::chat_key`). Before the HUD is up
        // (no SUPPORT yet) a plain line stands in: keys type into it,
        // Enter sends it (`ChatLine`) and Escape drops it.
        if let Some(p) = self.play.as_mut()
            && event.state == ElementState::Pressed
        {
            let open = |p: &mut crate::play::Play, held: &mut HashSet<String>, s: &str| {
                held.clear();
                if p.hud_ready() {
                    p.keyboard_chat_key(s);
                } else {
                    p.typing = Some(s.to_string());
                }
            };
            // The manual camera: the chat line's keys end it first
            // (`ResetView`, `OnKeyDown` 13, 47, 82, 84), then open it
            if p.mode == 38 && p.typing.is_none() {
                let chat = match &event.logical_key {
                    Key::Named(NamedKey::Enter) => true,
                    Key::Character(c) => c.as_str() == "/" || c.eq_ignore_ascii_case("t") || (c.eq_ignore_ascii_case("r") && !p.reply_name.is_empty()),
                    _ => false,
                };
                if chat && let Some(w) = self.walker.as_mut() {
                    p.reset_view(w);
                }
            }
            // A dialog up takes the arrows, Enter and Escape.
            if p.typing.is_none() && p.mode != 0 {
                use crate::dialog::Key as D;
                let k = match &event.logical_key {
                    Key::Named(NamedKey::ArrowUp) => Some(D::Up),
                    Key::Named(NamedKey::ArrowDown) => Some(D::Down),
                    Key::Named(NamedKey::Enter) => Some(D::Enter),
                    Key::Named(NamedKey::Escape) => Some(D::Escape),
                    Key::Named(NamedKey::ArrowLeft) => Some(D::Left),
                    Key::Named(NamedKey::ArrowRight) => Some(D::Right),
                    _ => None,
                };
                if let Some(k) = k
                    && p.dialog_key(k)
                {
                    return;
                }
            }
            match (&mut p.typing, &event.logical_key) {
                (None, Key::Named(NamedKey::Enter)) if p.mode == 0 => {
                    if !event.repeat {
                        open(p, &mut self.held, "");
                    }
                    return;
                }
                // Q: InteractWithTarget.
                (None, Key::Character(c)) if p.mode == 0 && c.eq_ignore_ascii_case("q") => {
                    p.interact_with_target();
                    return;
                }
                // ` and ~ (96, 126): L1's cycle, the player, the
                // group, the pet (`CycleTarget(1)`), and held, the
                // manual camera (`Play::target_key`); a key's repeat
                // is nothing (the PS2's keyboard has none, so a key
                // held is one press)
                (None, Key::Character(c)) if p.mode == 0 && (c.as_str() == "`" || c.as_str() == "~") => {
                    if !event.repeat
                        && let (Some(w), Some(g)) = (self.walker.as_mut(), self.gfx.as_ref())
                    {
                        p.target_key(true, w, g.config.width as f32 / g.config.height as f32);
                    }
                    return;
                }
                // Z (90, 122): the quick-chat menus, as L2.
                (None, Key::Character(c)) if p.mode == 0 && c.eq_ignore_ascii_case("z") => {
                    p.open_quick_chat();
                    return;
                }
                (None, Key::Named(NamedKey::F10)) if p.mode == 0 && !event.repeat => {
                    p.open_options();
                    return;
                }
                // F1: the Options window's Controls page (the client's
                // own; F1 makes no code in the game's keyboard table).
                (None, Key::Named(NamedKey::F1)) if p.mode == 0 && !event.repeat => {
                    p.open_controls();
                    return;
                }
                // M: the map (the client's own; free in the game's
                // keyboard table, `map.rs`; dead, it closes again), with
                // Extended's Map on (off, M is nothing, as in the game)
                (None, Key::Character(c)) if p.mode == 0 && c.eq_ignore_ascii_case("m") && !event.repeat && crate::settings::map() => {
                    p.map.show();
                    return;
                }
                // H: Hide UI (the client's own, `hideui`; free in the
                // game's keyboard table), in play and the manual camera
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.eq_ignore_ascii_case("h") && !event.repeat => {
                    crate::hideui::toggle();
                    return;
                }
                // . : where the player looks made ahead in the headset
                // (`vr::headset::Headset::recentre`), in play and the manual
                // camera; nothing without one
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.as_str() == "." && !event.repeat && self.headset.is_some() => {
                    if let Some(h) = self.headset.as_mut() {
                        h.recentre();
                        crate::say("VR: recentred");
                    }
                    return;
                }
                // , : View Lock (`vr::lock`), for two eyes alone
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.as_str() == "," && !event.repeat && crate::vr::on() => {
                    self.vr_lock_press();
                    return;
                }
                // ; : the voice key (`vr::voice`), held; let go in `keyboard`'s
                // opening
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.as_str() == ";" && !event.repeat && crate::vr::on() => {
                    self.extras.key = true;
                    return;
                }
                // N: Extended's Minimap turned, kept (the client's own,
                // `map::mini`; free in the game's keyboard table), in play and
                // the manual camera, with the Map on (off, N is nothing)
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.eq_ignore_ascii_case("n") && !event.repeat && crate::settings::map() => {
                    crate::map::mini::toggle();
                    return;
                }
                // U: Extended's Quest Helper turned, kept (the client's own,
                // `settings::toggle_quest_helper`; free in the game's keyboard
                // table), in play and the manual camera: the quests' marks and
                // the quest tracker shown or hidden at once, said in the chat
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.eq_ignore_ascii_case("u") && !event.repeat => {
                    p.toggle_quest_helper();
                    return;
                }
                // F4: the Stat Window shown or hidden, kept (the client's
                // own, `statwnd`, petition 2925; F4 makes no code in the
                // game's keyboard table), in play and the manual camera
                (None, Key::Named(NamedKey::F4)) if (p.mode == 0 || p.mode == 38) && !event.repeat => {
                    p.toggle_stat_window();
                    return;
                }
                // F: the game's Assist Target asked, whom the target targets
                // (the client's key for it, `Play::assist_target`; free in
                // the game's keyboard table)
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.eq_ignore_ascii_case("f") && !event.repeat => {
                    p.assist_target();
                    return;
                }
                // [ and ]: Set Focus and Target Focus (the client's own,
                // `focus`, Heirloom petition 3038; free in the game's
                // keyboard table), in play and the manual camera
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.as_str() == "[" && !event.repeat => {
                    p.focus_key();
                    return;
                }
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && c.as_str() == "]" && !event.repeat => {
                    p.target_focus();
                    return;
                }
                // X (88, 120): autorun (`ToggleP74`), as L3.
                (None, Key::Character(c)) if p.mode == 0 && c.eq_ignore_ascii_case("x") => {
                    p.toggle_autorun();
                    return;
                }
                // Space (and V, its key before): a jump (the client's own,
                // `jump`), in play, on a server that offers it. Where Space
                // makes no jump it comes here as the attack's G
                // (`binds::KeyEdge::space_attacks`); a key moved onto the
                // jump's row, or a button on it, comes as Space everywhere,
                // and is nothing where there is no jump.
                (None, Key::Named(NamedKey::Space)) if p.mode == 0 => {
                    if !event.repeat
                        && let Some(w) = self.walker.as_mut()
                    {
                        // (down till let go: in a liquid it swims up, `jump_held`)
                        self.held.insert("space".to_string());
                        p.jump_key(w);
                    }
                    return;
                }
                (None, Key::Character(c)) if p.mode == 0 && c.eq_ignore_ascii_case("v") && !event.repeat => {
                    if let Some(w) = self.walker.as_mut() {
                        self.held.insert("v".to_string());
                        p.jump_key(w);
                    }
                    return;
                }
                // 1 to 6: `SelectTarget`, the player, the group's
                // others, the pet.
                // (`OnKeyDown` takes them in the manual camera too)
                (None, Key::Character(c)) if (p.mode == 0 || p.mode == 38) && matches!(c.as_str(), "1" | "2" | "3" | "4" | "5" | "6") => {
                    p.select_target(c.as_bytes()[0] as i32 - 48);
                    return;
                }
                // P: InitCameraStyle (first person and back), in
                // play only (`OnKeyDown` 80 asks for mode 0).
                (None, Key::Character(c)) if p.mode == 0 && c.eq_ignore_ascii_case("p") => {
                    if let Some(w) = self.walker.as_mut() {
                        p.camera_style_key(w);
                    }
                    return;
                }
                (None, Key::Character(c)) if c.as_str() == "/" => {
                    open(p, &mut self.held, "/");
                    return;
                }
                (None, Key::Character(c)) if c.eq_ignore_ascii_case("r") && !p.reply_name.is_empty() => {
                    open(p, &mut self.held, "/reply ");
                    return;
                }
                (None, Key::Character(c)) if c.eq_ignore_ascii_case("t") => {
                    open(p, &mut self.held, "/tell ");
                    return;
                }
                (Some(t), Key::Named(NamedKey::Enter)) => {
                    let line = std::mem::take(t);
                    p.typing = None;
                    if !line.is_empty() {
                        p.chat_line(&line);
                    }
                    return;
                }
                (Some(_), Key::Named(NamedKey::Escape)) => {
                    p.typing = None;
                    return;
                }
                (Some(t), Key::Named(NamedKey::Backspace)) => {
                    t.pop();
                    return;
                }
                // The stand-in has no EditBox. Keep the same chat characters and length.
                (Some(t), _) => {
                    if let Some(s) = &event.text {
                        let room = 127usize.saturating_sub(t.chars().count());
                        t.extend(s.chars().filter(|&c| crate::editbox::chat_typable(c) || crate::editbox::letter(c)).take(room));
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.play.as_ref().is_some_and(|p| p.typing.is_some()) {
            return;
        }
        // C (67, 99) held: the chat box's history, as R2 holds it
        // (mode 33), its up and down the arrows (19, 20); let go,
        // play again (`OnKeyDown`/`OnKeyUp` 67, `VIWndChat`). A loot
        // roll's strips take the arrows and Enter as the d-pad's.
        if let Some(p) = self.play.as_mut()
            && (p.mode == 0 || p.mode == 33)
        {
            let down = event.state == ElementState::Pressed;
            let k = match &event.logical_key {
                Key::Character(c) if c.eq_ignore_ascii_case("c") => Some(99),
                // the buff window (`buffwnd`): Z with C held gives it the
                // arrows, as L2 with R2 held
                Key::Character(c) if c.eq_ignore_ascii_case("z") && p.mode == 33 && (p.buff_window_on() || p.buffs.focused()) => Some(141),
                // and while it has them, the arrows, Enter and Escape are its
                Key::Named(NamedKey::ArrowUp) if p.mode == 33 && p.buffs.focused() => Some(138),
                Key::Named(NamedKey::ArrowDown) if p.mode == 33 && p.buffs.focused() => Some(139),
                Key::Named(NamedKey::ArrowLeft) if p.mode == 33 && p.buffs.focused() => Some(136),
                Key::Named(NamedKey::ArrowRight) if p.mode == 33 && p.buffs.focused() => Some(137),
                Key::Named(NamedKey::Enter) if p.mode == 33 && p.buffs.focused() => Some(134),
                Key::Named(NamedKey::Backspace) if p.mode == 33 && p.buffs.focused() => Some(133),
                Key::Named(NamedKey::Escape) if p.mode == 33 && p.buffs.focused() => Some(132),
                Key::Named(NamedKey::ArrowUp) if p.mode == 33 => Some(19),
                Key::Named(NamedKey::ArrowDown) if p.mode == 33 => Some(20),
                // a loot roll's strips up (`raidplay`): right gives them the
                // arrows, as the d-pad's right with R2 held; left, right and
                // Enter then the choice and its making
                Key::Named(NamedKey::ArrowRight) if p.mode == 33 && p.rolls_up() => Some(18),
                Key::Named(NamedKey::ArrowLeft) if p.mode == 33 && p.rolls_focused() => Some(17),
                Key::Named(NamedKey::Enter) if p.mode == 33 && p.rolls_focused() => Some(13),
                // R2 Channel Switch on (Extended > UI > Chat): left and right
                // step the chat channel, as the d-pad's with R2 held
                Key::Named(NamedKey::Escape) if p.mode == 33 && crate::play::Play::history_taps() => Some(132),
                Key::Named(NamedKey::ArrowLeft) if p.mode == 33 && crate::settings::r2_channels() => Some(17),
                Key::Named(NamedKey::ArrowRight) if p.mode == 33 && crate::settings::r2_channels() => Some(18),
                // the item links (`itemlink`): left walks up through them, right
                // back down and Enter opens the one lit while one is
                Key::Named(NamedKey::ArrowLeft) if p.links_walkable() => Some(17),
                Key::Named(NamedKey::ArrowRight) if p.link_walking() => Some(18),
                Key::Named(NamedKey::Enter) if p.link_walking() => Some(13),
                _ => None,
            };
            if let Some(k) = k
                && !(down && event.repeat)
            {
                p.chat_history_key(k, down);
                return;
            }
        }
        // Q released: the target's info window closes (`OnKeyUp` 81).
        if let (Some(p), Key::Character(c)) = (self.play.as_mut(), &event.logical_key)
            && c.eq_ignore_ascii_case("q")
            && event.state == ElementState::Released
        {
            p.info_let_go();
            return;
        }
        // G: attack, held (`ToggleAutoAttack` / `MaybeStopAutoAttack`), the
        // game's Space (32): Space too, as G, wherever it makes no jump
        // (`binds::KeyEdge::space_attacks`).
        if let (Some(p), Key::Character(c)) = (self.play.as_mut(), &event.logical_key)
            && c.eq_ignore_ascii_case("g")
        {
            if event.state == ElementState::Pressed && !event.repeat && p.mode == 0 {
                p.attack_press();
            } else if event.state == ElementState::Released {
                p.attack_release();
            }
            return;
        }
        // Space let go (its press a jump, or nothing): no more
        if self.play.is_some() && event.logical_key == Key::Named(NamedKey::Space) && event.state == ElementState::Released {
            return;
        }
        // The HUD's quick menus in play on the arrows, the d-pad
        // (`VIWndHUDMenu`: up and down the selection, left and right
        // the menu), and E uses it (as circle). The game's keyboard
        // has them on W/S and A/D and walks on the arrows; here WASD
        // walks (`controls`), the user's choice.
        if let Some(p) = self.play.as_mut()
            && (p.mode == 0 || p.mode == 38)
        {
            use crate::hudmenu::Key as H;
            let k = match &event.logical_key {
                Key::Named(NamedKey::ArrowUp) => Some(H::Up),
                Key::Named(NamedKey::ArrowDown) => Some(H::Down),
                Key::Named(NamedKey::ArrowLeft) => Some(H::Left),
                Key::Named(NamedKey::ArrowRight) => Some(H::Right),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => Some(H::Use),
                _ => None,
            };
            if let Some(k) = k {
                // the pad key it stands for in S2's record, pressed and let go
                if !event.repeat {
                    p.note_hud_key(k, event.state == ElementState::Pressed);
                }
                if event.state == ElementState::Pressed {
                    p.hud_key(k);
                }
                return;
            }
        }
        // F5-F8: the start menu's group page (not ported yet): invite
        // the target, remove it, disband, leave.
        if event.state == ElementState::Pressed
            && let Some(p) = self.play.as_mut()
            && p.mode == 0
        {
            let action = match &event.logical_key {
                Key::Named(NamedKey::F5) => Some(0x0701_0000),
                Key::Named(NamedKey::F6) => Some(0x0704_0000),
                Key::Named(NamedKey::F7) => Some(0x0705_0000),
                Key::Named(NamedKey::F8) => Some(0x0706_0000),
                _ => None,
            };
            if let Some(a) = action {
                p.group_action(a);
                return;
            }
        }
        // Tab: the next target (`CycleTarget`), and held, the manual
        // camera (`Play::target_key`; its repeat is nothing, as `).
        if event.state == ElementState::Pressed
            && event.logical_key == Key::Named(NamedKey::Tab)
            && let (Some(p), Some(w), Some(g)) = (self.play.as_mut(), self.walker.as_mut(), self.gfx.as_ref())
            && p.mode == 0
        {
            if !event.repeat {
                p.target_key(false, w, g.config.width as f32 / g.config.height as f32);
            }
            return;
        }
        // Tab, ` or ~ let go (`OnKeyUp` 9, 96, 126): the manual camera
        // ended, or the hold given up
        if event.state == ElementState::Released
            && (event.logical_key == Key::Named(NamedKey::Tab) || matches!(&event.logical_key, Key::Character(c) if c.as_str() == "`" || c.as_str() == "~"))
            && let (Some(p), Some(w)) = (self.play.as_mut(), self.walker.as_mut())
        {
            p.target_key_up(w);
            return;
        }
        let name = held_name(&event.logical_key);
        if event.state == ElementState::Pressed {
            match event.logical_key {
                // the model viewer's and a walk's way out; in the game a key
                // nothing above took is nothing (Escape while the aim or the
                // chat box's history is up closed the game)
                Key::Named(NamedKey::Escape) if self.play.is_none() => el.exit(),
                Key::Named(NamedKey::ArrowRight) if self.walker.is_none() => self.step(1),
                Key::Named(NamedKey::ArrowLeft) if self.walker.is_none() => self.step(-1),
                _ => {}
            }
            if let Some(n) = name {
                if self.held.is_empty() {
                    self.last = Instant::now();
                }
                self.held.insert(n);
            }
        } else if let Some(n) = name {
            self.held.remove(&n);
        }
        if let Some(g) = &self.gfx {
            g.window.request_redraw();
        }
    }
}

/// An instance of `backends` (None: wgpu's own choice), its surface on
/// `window` and the adapter it gives for it; or why there is none, said.
fn adapter_on(display: &winit::event_loop::OwnedDisplayHandle, window: &Arc<Window>, backends: Option<wgpu::Backends>, power_preference: wgpu::PowerPreference) -> Result<(wgpu::Instance, wgpu::Surface<'static>, wgpu::Adapter), String> {
    let mut desc = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display.clone()));
    if let Some(b) = backends {
        desc.backends = b;
    }
    #[cfg(not(target_arch = "wasm32"))]
    crate::gpustart::step(&format!("making the instance ({:?})", desc.backends));
    let instance = wgpu::Instance::new(desc);
    #[cfg(not(target_arch = "wasm32"))]
    crate::gpustart::step("making the window's surface");
    let surface = instance.create_surface(window.clone()).map_err(|e| {
        crate::say(&format!("graphics: no surface on the window ({e})"));
        format!("surface: {e}")
    })?;
    #[cfg(not(target_arch = "wasm32"))]
    crate::gpustart::step("asking for an adapter");
    let options = wgpu::RequestAdapterOptions { power_preference, compatible_surface: Some(&surface), ..Default::default() };
    let adapter = pollster::block_on(instance.request_adapter(&options)).map_err(|e| {
        crate::say(&format!("graphics: no adapter for the window ({e})"));
        format!("adapter: {e}")
    })?;
    Ok((instance, surface, adapter))
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        // macOS: Settings… (⌘,) in the app menu winit made (`macos`), once
        #[cfg(target_os = "macos")]
        crate::macos::add_settings_item();
        // macOS: the Dock's picture (`icon`), winit setting none
        #[cfg(target_os = "macos")]
        crate::icon::dock_now();
        // Android: back from the background, the window's surface made again
        #[cfg(target_os = "android")]
        if self.gfx.is_some() {
            self.android_surface();
            return;
        }
        if self.gfx.is_some() {
            return;
        }
        // Android, with no disc image at hand: the activity's picker, over
        // the window, whose frames wait for it (`android_disc`)
        #[cfg(target_os = "android")]
        if self.host.is_some() && crate::discs::unsettled() && !self.android.disc_asked {
            self.android.disc_asked = true;
            crate::android::pick_disc(crate::discs::note().map(|n| crate::discs::shown(&n)).as_deref());
        }
        if let Some(p) = self.pending.take() {
            let window = Arc::new(el.create_window(p.attrs).expect("window"));
            self.attach(window, Some(p.surface), p.config, p.device, p.queue, p.ps2_sums);
            return;
        }
        // where the player last had it (`winplace`)
        let attrs = Window::default_attributes().with_title("EQOA");
        // the program's icon: the drawn disc, or the game's save icon kept
        // for this disc (`icon`)
        #[cfg(not(target_arch = "wasm32"))]
        let attrs = crate::icon::attributes(attrs);
        let window = Arc::new(el.create_window(self.winplace.attributes(el, attrs)).expect("window"));
        // `EQOA_OFFSCREEN=WxH`: drawn on the adapter the environment names
        // into a texture of that size, never presented. A GPU with no display
        // to present on (an X server without DRI3) measures as it plays.
        let offscreen = std::env::var("EQOA_OFFSCREEN").ok().and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
        });
        // VR Headset, or `EQOA_VR=1`: the device made on the headset's card, outside the
        // choice of API below and its markers (`gpustart`); where it fails,
        // the start goes on as without it
        let mut device_made = None;
        let mut vr_start = None;
        if let Some(o) = crate::vr::headset::open(&self.display, if offscreen.is_none() { Some(&window) } else { None }) {
            self.headset = Some(o.headset);
            device_made = Some((o.device, o.queue));
            vr_start = Some((o.instance, o.surface, o.adapter));
        }
        if let Some((w, h)) = offscreen {
            let (instance, adapter) = match vr_start {
                Some((instance, _, adapter)) => (instance, adapter),
                None => {
                    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
                    // `WGPU_POWER_PREF` (`high`: a laptop's gaming card) names one too
                    let power_preference = wgpu::PowerPreference::from_env().unwrap_or_default();
                    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference, ..Default::default() })).expect("adapter");
                    (instance, adapter)
                }
            };
            let info = adapter.get_info();
            eprintln!("offscreen {w}x{h} on {:?}", info.name);
            crate::bugnote::set_graphics(&info);
            // a test's Graphics Preset only (`EQOA_PRESET`: `settings::first_preset`)
            crate::settings::note_device(&crate::presets::Device { name: &info.name, chip: crate::presets::Chip::of(info.device_type), page: false, mobile: cfg!(target_os = "android"), gl: info.backend == wgpu::Backend::Gl });
            // a device that traces rays while Ray Tracing is on (`render::rt`)
            render::rt::note_adapter(&adapter);
            render::rt::set_wanted(crate::settings::client().ray_tracing);
            render::rt::set_gi(traced_gi());
            render::rt::set_reflect(traced_reflect());
            let (device, queue) = device_made.unwrap_or_else(|| pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).expect("device"));
            let ps2_sums = render::fog16::supported(&adapter);
            self.instance = Some(instance);
            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: render::TARGET_FORMAT,
                width: w,
                height: h,
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                view_formats: Vec::new(),
                color_space: wgpu::SurfaceColorSpace::Auto,
            };
            self.attach(window, None, config, device, queue, ps2_sums);
            return;
        }
        // each step in the log, and a start that dies in the driver tries
        // the platform's other API next time (`gpustart`)
        #[cfg(not(target_arch = "wasm32"))]
        let mut start = vr_start.is_none().then(crate::gpustart::Start::begin);
        #[cfg(not(target_arch = "wasm32"))]
        let tries = start.as_ref().map_or_else(Vec::new, |s| crate::gpustart::candidates(s.backends, cfg!(windows), crate::gpustart::under_wine()));
        #[cfg(target_arch = "wasm32")]
        let tries: [Option<wgpu::Backends>; 1] = [None];
        // with two cards (a laptop's built-in graphics and its gaming card)
        // the faster one: asked for neither, wgpu took the built-in one on
        // such a laptop, on Vulkan and on DirectX 12 alike. `WGPU_POWER_PREF`
        // (`low`, `high` or `none`) chooses instead, as `WGPU_BACKEND` does the
        // API. A page's card is the browser's to choose
        let power_preference = if cfg!(target_arch = "wasm32") {
            wgpu::PowerPreference::None
        } else {
            wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance)
        };
        let mut got = vr_start.and_then(|(instance, surface, adapter)| Some((instance, surface?, adapter)));
        let mut why = String::new();
        // the try `got` came from
        let mut at = 0;
        for (k, &backends) in tries.iter().enumerate() {
            match adapter_on(&self.display, &window, backends, power_preference) {
                Ok(g) => {
                    // not the one chosen: that one gave none here
                    #[cfg(not(target_arch = "wasm32"))]
                    if k > 0
                        && let Some(s) = start.as_mut()
                    {
                        s.no_adapter(backends);
                    }
                    at = k;
                    got = Some(g);
                    break;
                }
                Err(e) => why = e,
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = at;
        // an adapter that draws without the graphics card: OpenGL is asked
        // for the card, up to its device, and what it cannot give, or dies
        // of, leaves the start as it was (`gpustart::Start::wants_card`)
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(s), Some(info)) = (start.as_mut(), got.as_ref().map(|g| g.2.get_info())) {
            let soft = |i: &wgpu::AdapterInfo| crate::gpustart::software(&i.name, i.device_type == wgpu::DeviceType::Cpu);
            if s.wants_card(soft(&info), at, &tries) {
                crate::gpustart::step(&format!("{} draws without the graphics card: asking OpenGL for the card", info.name));
                s.for_card();
                let card = crate::logfile::caught(|| {
                    let g = adapter_on(&self.display, &window, Some(wgpu::Backends::GL), power_preference)?;
                    let info = g.2.get_info();
                    if soft(&info) {
                        return Err(format!("{} draws without it too", info.name));
                    }
                    let made = pollster::block_on(g.2.request_device(&render::packed::device_descriptor(&g.2))).map_err(|e| format!("{}: {e}", info.name))?;
                    Ok((g, made))
                });
                match card.unwrap_or_else(Err) {
                    Ok((g, made)) => {
                        s.card();
                        got = Some(g);
                        device_made = Some(made);
                    }
                    Err(e) => {
                        crate::gpustart::step(&format!("no card through OpenGL ({e})"));
                        s.no_card();
                    }
                }
            }
        }
        let (instance, surface, adapter) = got.unwrap_or_else(|| panic!("{why}"));
        self.instance = Some(instance.clone());
        #[cfg(target_os = "android")]
        {
            self.android.instance = Some(instance.clone());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let info = adapter.get_info();
            crate::bugnote::set_graphics(&info);
            // the device's Graphics Preset: recommended, and a new install's
            // kept (`settings::note_device`), before anything reads the rows
            // it sets (Ray Tracing's below)
            crate::settings::note_device(&crate::presets::Device { name: &info.name, chip: crate::presets::Chip::of(info.device_type), page: false, mobile: cfg!(target_os = "android"), gl: info.backend == wgpu::Backend::Gl });
            crate::gpustart::step(&format!("{} ({:?}, driver {} {}): asking for its device", info.name, info.backend, info.driver, info.driver_info));
            if crate::gpustart::software(&info.name, info.device_type == wgpu::DeviceType::Cpu) {
                crate::gpustart::step(&format!("{} draws without the graphics card (software): the game will be slow; the graphics card's driver may need installing or updating", info.name));
            }
        }
        // a device that traces rays while Ray Tracing is on (`render::rt`)
        render::rt::note_adapter(&adapter);
        render::rt::set_wanted(crate::settings::client().ray_tracing);
        render::rt::set_gi(traced_gi());
        render::rt::set_reflect(traced_reflect());
        let (device, queue) = device_made.unwrap_or_else(|| pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).expect("device"));
        let size = window.inner_size();
        // a surface not ready yet offers no configuration (an Android
        // emulator's): the GS's format, made again and configured by the
        // frames (`resumed`'s configure below)
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).unwrap_or_else(|| {
            crate::say("graphics: the window's surface offered no configuration yet: the game's own is used");
            wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: render::TARGET_FORMAT,
                width: size.width.max(1),
                height: size.height.max(1),
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                view_formats: Vec::new(),
                color_space: wgpu::SurfaceColorSpace::Auto,
            }
        });
        // The bytes go out as the GS's do: no sRGB encode (render::TARGET_FORMAT).
        config.format = config.format.remove_srgb_suffix();
        // the headset's eyes are drawn by the same pipelines: their format
        // (`vr::headset::open` saw that the window takes it)
        if self.headset.is_some() {
            config.format = render::TARGET_FORMAT;
        }
        // VSync (the Extended page): on, Fifo, a frame shown only at the
        // display's refresh; `AutoVsync` took FifoRelaxed where the surface
        // has it, which shows a late frame at once and tore (F3
        // 20261024-065802). The default is the driver's first mode,
        // Immediate on RADV, which drew 2,300-2,600 frames a second in
        // STATION: off, the loop keeps to the display's refresh itself
        // (`settings::frame_gap`). The Frame Rate's caps apply beneath it.
        let offered = surface.get_capabilities(&adapter).present_modes;
        config.present_mode = present_mode(&offered, crate::settings::vsync());
        crate::settings::set_display_refresh(window.current_monitor().and_then(|m| m.refresh_rate_millihertz()));
        eprintln!("present mode {:?} (vsync {}; offered {offered:?})", config.present_mode, if crate::settings::vsync() { "on" } else { "off" });
        // in an error scope natively: a window whose surface is not ready yet
        // (an Android emulator's, F3 crashes 2026-12-19: "In Surface::configure
        // Invalid surface") refused this, and wgpu's default handler panicked;
        // now the surface is made again by the frames (`remake_surface`,
        // tried each second), never a panic
        #[cfg(not(target_arch = "wasm32"))]
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        surface.configure(&device, &config);
        #[cfg(not(target_arch = "wasm32"))]
        let refused = pollster::block_on(scope.pop());
        #[cfg(target_arch = "wasm32")]
        let refused: Option<wgpu::Error> = None;
        // done once `attach` has made the pipelines
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.gpu_start = start;
        }
        let ps2_sums = render::fog16::supported(&adapter);
        self.attach(window, Some(surface), config, device, queue, ps2_sums);
        if let Some(g) = self.gfx.as_mut() {
            g.present_modes = offered;
            if let Some(e) = refused {
                let line = e.to_string().split_whitespace().collect::<Vec<_>>().join(" ");
                crate::say(&format!("graphics: the window's surface refused its first configure ({line}): it is made again"));
                g.surface_state = crate::surface::State::Remake;
                g.surface_retry = Some(Instant::now() + crate::surface::RETRY);
                g.window.request_redraw();
            }
        }
    }

    /// A hidden page's frame (`web::hidden_tick`): the frame an animation
    /// frame would run, the window covered (`covered`): the game, its sound
    /// and its network go on, nothing is drawn.
    #[cfg(target_arch = "wasm32")]
    fn user_event(&mut self, el: &ActiveEventLoop, _: ()) {
        if !crate::web::page_hidden() {
            return;
        }
        if let Some(id) = self.gfx.as_ref().map(|g| g.window.id()) {
            self.window_event(el, id, WindowEvent::RedrawRequested);
        }
    }

    /// Android: the activity handed something over (`android`).
    #[cfg(target_os = "android")]
    fn user_event(&mut self, el: &ActiveEventLoop, _: ()) {
        self.android_input(el);
    }

    /// Android: the app went into the back, its window's surface with it:
    /// let go, and the game's frames run on drawing nothing (`turn`) until
    /// `resumed` makes it again.
    #[cfg(target_os = "android")]
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.touch.cancel_edit();
        if let Some(g) = self.gfx.as_mut()
            && g.surface.take().is_some()
        {
            crate::say("android: in the back, the window's surface let go");
        }
        crate::android::set_surface(false);
    }

    /// The loop ends (the window closed, a Quit, the update's restart): the
    /// window's place written if it changed (`winplace`), then its place
    /// among the client's windows let go (`multibox::leave`), before the
    /// teardown of the graphics, the sound and the controllers, so a
    /// program stuck in that holds no other window's controller.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        #[cfg(not(target_arch = "wasm32"))]
        crate::lastwords::closing();
        self.winplace.flush(true);
        // a try of Vulkan looked at but not made: no death to keep
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((_, retry)) = self.vulkan_try.take() {
            retry.abandon();
        }
        #[cfg(not(target_arch = "wasm32"))]
        crate::multibox::leave();
        if let Some(h) = self.headset.take() {
            h.quit();
        }
    }

    /// The mouse's own motion: the look while it holds the pointer.
    fn device_event(&mut self, _: &ActiveEventLoop, _: winit::event::DeviceId, event: winit::event::DeviceEvent) {
        self.stall.enter(Instant::now());
        crate::freeze::enter("a device's event");
        let what = if let winit::event::DeviceEvent::MouseMotion { delta } = event {
            // none in an [OG] account's world (`pointer_shut`)
            if !(self.play.is_some() && crate::settings::qol::off(crate::settings::qol::NO_MOUSE)) {
                self.mouse.motion(delta.0, delta.1);
            }
            "the mouse's motion"
        } else {
            "a device's event"
        };
        crate::freeze::leave();
        self.stall.leave(what, Instant::now());
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.stall.enter(Instant::now());
        crate::freeze::enter("the loop's turn");
        self.turn(el);
        crate::freeze::leave();
        self.stall.leave("the loop's turn", Instant::now());
    }

    /// Each window event, its time the client's own when it draws no frame
    /// (`stall`).
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let what = crate::stall::event_name(&event);
        self.stall.enter(Instant::now());
        crate::freeze::enter(if matches!(event, WindowEvent::RedrawRequested) { "a frame" } else { what });
        self.handle_window_event(el, id, event);
        // the headset's frame ended wherever this one stopped
        if let Some(h) = self.headset.as_mut() {
            h.end();
        }
        crate::freeze::leave();
        self.stall.leave(what, Instant::now());
    }
}

impl App {
    /// The headset's turn of the loop: its events, and while it draws the
    /// next frame at once, whatever the window's focus, cover or Frame Rate
    /// (the frame's own begin waits for the headset). Whether it drew.
    fn headset_turn(&mut self, el: &ActiveEventLoop) -> bool {
        let Some(h) = self.headset.as_mut() else { return false };
        if el.exiting() {
            return false;
        }
        let on = h.poll();
        if on.is_none() {
            self.headset = None;
        }
        let id = self.gfx.as_ref().map(|g| g.window.id());
        if let (Some(true), Some(id)) = (on, id) {
            el.set_control_flow(winit::event_loop::ControlFlow::Poll);
            self.window_event(el, id, WindowEvent::RedrawRequested);
            return true;
        }
        el.set_control_flow(winit::event_loop::ControlFlow::Wait);
        false
    }

    /// `about_to_wait`: the loop's turn, between its events and its wait.
    fn turn(&mut self, _el: &ActiveEventLoop) {
        self.winplace.flush(false);
        if self.headset_turn(_el) {
            return;
        }
        // Android: what the activity handed over; and while the activity is
        // paused or has no surface winit asks for no frame, so the game's
        // come from here, at the covered window's pace (`HIDDEN_GAP`)
        #[cfg(target_os = "android")]
        {
            self.android_input(_el);
            if crate::android::hidden()
                && let Some(id) = self.gfx.as_ref().map(|g| g.window.id())
            {
                let now = Instant::now();
                if self.android.next_tick.is_none_or(|t| now >= t) {
                    self.android.next_tick = Some(now + HIDDEN_GAP);
                    self.window_event(_el, id, WindowEvent::RedrawRequested);
                }
                if let Some(t) = self.android.next_tick {
                    _el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(t));
                }
                return;
            }
            self.android.next_tick = None;
        }
        // a model viewer draws on input alone, but not while the 2002 disc's
        // files are coming (`poll_era` takes them on a frame) or a test's F9
        // is due
        let art = self.era_loading.is_some() || !self.art_script.is_empty();
        if (!self.held.is_empty() || self.walker.is_some() || self.host.is_some() || art)
            && let Some(g) = &self.gfx
        {
            // the options' Frame Rate natively: under a cap the loop sleeps
            // until the next frame is due instead of asking for frames it
            // would skip (a page skips animation frames: `web::frame_due`)
            #[cfg(not(target_arch = "wasm32"))]
            {
                use winit::event_loop::ControlFlow;
                // a window come to the front (or gone to the back) since its
                // last frame takes its pace now (Slow in Background)
                crate::settings::set_in_back(!self.pads.in_front());
                if let Some(d) = crate::settings::frame_wait() {
                    _el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + d));
                    return;
                }
                // a window giving nothing to draw on: its next frame at
                // `HIDDEN_GAP`, not at once
                if let Some(at) = self.hidden_until.filter(|&at| at > Instant::now()) {
                    _el.set_control_flow(ControlFlow::WaitUntil(at));
                    return;
                }
                _el.set_control_flow(ControlFlow::Wait);
            }
            g.window.request_redraw();
        }
    }

    /// Android: the window's surface made again on the window the activity
    /// has now (`resumed`, back from the background), at its size.
    #[cfg(target_os = "android")]
    fn android_surface(&mut self) {
        let (Some(g), Some(instance)) = (self.gfx.as_mut(), self.android.instance.as_ref()) else { return };
        if g.surface.is_some() {
            return;
        }
        match instance.create_surface(g.window.clone()) {
            Ok(surface) => {
                let size = g.window.inner_size();
                g.config.width = size.width.max(1);
                g.config.height = size.height.max(1);
                g.whole = None;
                g.renderer.scale.set_into_top(false);
                g.surface = Some(surface);
                g.configure_surface();
                // the depth buffer at the size too (`apply_size`)
                g.resized = true;
                crate::android::set_surface(true);
                crate::say(&format!("android: back in front, the window's surface made again ({}x{})", g.config.width, g.config.height));
                g.window.request_redraw();
            }
            Err(e) => crate::say(&format!("android: no surface on the window again: {e}")),
        }
    }

    /// Android: what the activity handed over (`android::take`): a finger
    /// as winit's touch would be (`finger`), a key as winit's would be
    /// (`key_input`), the disc picked.
    #[cfg(target_os = "android")]
    fn android_input(&mut self, el: &ActiveEventLoop) {
        use crate::android::Event;
        for e in crate::android::take() {
            match e {
                Event::Touch { id, phase, at } => {
                    let size = self.gfx.as_ref().map_or((1, 1), |g| (g.config.width, g.config.height));
                    self.finger(id, phase, at, size);
                }
                Event::Key { key, text, down, repeat, soft } => {
                    crate::android::key_taken(soft);
                    let k = KeyIn { logical_key: key, state: if down { ElementState::Pressed } else { ElementState::Released }, repeat, text: text.map(Into::into), code: None };
                    self.key_input(el, k, false);
                }
                Event::Disc(Some(path)) => self.android_disc(path),
                // the player would rather not choose one: the game ends
                Event::Disc(None) => {
                    crate::say("disc: none was chosen");
                    el.exit();
                }
                Event::DiscAnswer(yes) => match self.android.disc_asking.take() {
                    Some(path) if yes => self.android_take_disc(path),
                    Some(_) => crate::android::pick_disc(None),
                    None => {}
                },
            }
        }
    }

    /// Android: the disc picked, judged as a desktop's pick is
    /// (`discs::judge_file`): Frontiers taken; another PlayStation 2 disc
    /// asked about; anything else refused, and the picker again.
    #[cfg(target_os = "android")]
    fn android_disc(&mut self, path: String) {
        match crate::discs::judge_file(&path) {
            crate::discs::Verdict::Take(line) => {
                crate::say(&format!("disc: {line}"));
                self.android_take_disc(path);
            }
            crate::discs::Verdict::Ask(line) => {
                crate::say(&line);
                self.android.disc_asking = Some(path);
                crate::android::confirm_disc(&crate::discs::shown(&format!("{line}\n\nPlay with it anyway?")));
            }
            crate::discs::Verdict::Refuse(line) => {
                crate::say(&line);
                crate::android::pick_disc(Some(&crate::discs::shown(&line)));
            }
        }
    }

    /// Android: the disc taken (kept by the activity for the next start),
    /// its CLIENT and SUPPORT coming off it, and the pregame begun again on
    /// it, as `resumed` does after a desktop's pick.
    #[cfg(target_os = "android")]
    fn android_take_disc(&mut self, path: String) {
        crate::discs::take(&path);
        crate::android::keep_disc();
        crate::modules::load(std::path::Path::new(&path));
        if let Some(h) = self.host.take() {
            self.host = Some(crate::pregame::host::Host::new(crate::pregame::Pregame::new(h.pre.shared.server), 0));
        }
        if let Some(g) = &self.gfx {
            g.window.request_redraw();
        }
    }

    /// Whether play is over: Quit, answered yes in the start menu
    /// (`m_p2EC28`), or the server ended the connection (`leave_play`).
    fn leaving(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.quit || p.disconnected.is_some())
    }

    /// The window's surface let go as the program ends, its teardown's panic
    /// caught (`let_go_surface`): a swap chain a frame still holds inside wgpu
    /// (a device in trouble) panicked there after the game had quit, reported
    /// as a crash (reports of 2026-12-16 to 22, seconds after a quit). Held,
    /// the rest of the graphics is left as it is: the process ends.
    #[cfg(not(target_arch = "wasm32"))]
    fn let_go_at_exit(&mut self) {
        if let Some(g) = self.gfx.as_mut()
            && let Some(s) = g.surface.take()
            && let_go_surface(s)
        {
            crate::say("graphics: the window's swap chain was still held by a frame at the end; left without its teardown");
            g.window.set_visible(false);
            std::mem::forget(self.gfx.take());
        }
    }

    /// Play over (`leaving`): back to the game's own screens when it was
    /// booted (`Msg0777Done`), else the window closes.
    fn leave_play(&mut self, el: &ActiveEventLoop) {
        match self.booted.take() {
            // the update's restart (`update`): the window closes for the
            // program in place
            Some(_) if crate::update::restarting() => el.exit(),
            Some(shared) => self.back_to_pregame(shared),
            None => el.exit(),
        }
    }

    /// A key, the keyboard's (`WindowEvent::KeyboardInput`) or one the client
    /// hands over itself (an Android activity's, `android`), through the
    /// window's keys in order: play over, a key already down as the window
    /// came to the front, full screen, the update's question, the pregame,
    /// play.
    /// A key's name as the bindings take it (`binds::name_of`): pressed with
    /// Ctrl, Alt or Shift held, its own name with theirs before it
    /// ("shift+1", `binds::combo_name`) where a row or a macro is on that, or
    /// a capture waits (`capture`); else the name it types, as ever. Never
    /// while an edit box types. A key let go is named as it was pressed.
    fn key_name(&mut self, ev: &KeyIn, capture: bool, typing: bool) -> Option<String> {
        let mods = self.mods;
        // the number pad's keys by their place, while its layout is on
        // (`onehand`): elsewhere they are the digits they type
        let layout = if capture { crate::onehand::current().layout } else { crate::onehand::hand() };
        let number = (!typing && layout == crate::onehand::Layout::NumberPad).then(|| ev.code.and_then(crate::onehand::number_pad_name)).flatten();
        ev.binding_name(&mut self.key_names, || {
            if let Some(n) = number {
                return Some(n.to_string());
            }
            crate::settings::with_hand_binds(|b| binding_input_name(&ev.logical_key, ev.code.and_then(crate::binds::base_name), mods, capture, typing, b, crate::binds::pc_shortcuts()))
        })
    }

    fn key_input(&mut self, el: &ActiveEventLoop, event: KeyIn, is_synthetic: bool) {
        let pressed = event.state == ElementState::Pressed;
        // a key pressed: the first since the window came to the front, or
        // one already down as it came (`arrival`)
        if pressed && !event.repeat {
            let name = crate::arrival::key_label(&event.logical_key);
            if is_synthetic {
                self.arrival.held_key(Instant::now(), &name);
            } else if let Some(line) = self.arrival.press(Instant::now(), &name) {
                crate::say(&line);
            }
        }
        // a keyboard at hand from now on (`editbox::compact_face`: the
        // options' Keyboard Compact holds for a controller's R3 too)
        if pressed && !is_synthetic {
            crate::editbox::keyboard_pressed();
            crate::tutorial::used(crate::tutorial::Device::Keys);
        }
        if self.leaving() {
            self.leave_play(el);
            return;
        }
        // A key already down as the window comes to the front (winit's
        // synthetic press, on X11 and Windows; Alt+Tab's Tab among them):
        // nothing until it is pressed here. Its release comes as any.
        if is_synthetic && pressed {
            return;
        }
        // macOS: ⌘, (the settings' key) when no menu item took it, asking as
        // Settings… does (`macos`)
        #[cfg(target_os = "macos")]
        if self.super_held && pressed && matches!(&event.logical_key, Key::Character(c) if c == ",") {
            crate::macos::ask();
            return;
        }
        // F11: full screen (borderless, on the window's monitor) and back,
        // as the Extended page's Display does (`display`); natively
        // Alt+Enter too, Windows' own key for it, which the game never sees
        // (its Enter neither pressed nor let go). A page leaves F11 to the
        // browser (web/main.js), and its Alt+Enter is the game's Enter.
        if event.logical_key == Key::Named(NamedKey::F11) && pressed && !event.repeat {
            self.toggle_full_screen();
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if event.logical_key == Key::Named(NamedKey::Enter) && ((pressed && self.alt_held) || (!pressed && self.alt_enter_down)) {
            self.alt_enter_down = pressed;
            if crate::display::toggles(false, self.alt_enter_down && !event.repeat, self.alt_held) {
                self.toggle_full_screen();
            }
            return;
        }
        // Before the world: the pregame's keys, the game's codes
        // (`VIKeyboard::Read`'s).
        if self.host.is_some() {
            if !device_keyboard() {
                self.touch.hide();
            }
            // Title-screen shortcuts follow the same rows in Controls as play.
            if pressed && !event.repeat && self.host.as_ref().is_some_and(|h| h.pre.setup.capturing().is_none()) {
                match title_shortcut(&event, self.mods).as_deref() {
                    Some("f9") => { self.toggle_era(); return; }
                    Some("f10") if self.host.as_mut().unwrap().pre.ask_options() => return,
                    _ => {}
                }
            }
            // the title's Options' Controls page waiting for a key: it is
            // the page's, as play's is
            let capturing = self.host.as_ref().unwrap().pre.setup.capturing();
            let cname = if capturing.is_some() && !event.repeat { self.key_name(&event, true, false) } else { None };
            let host = self.host.as_mut().unwrap();
            if let Some(c) = capturing
                && let Some(name) = cname
            {
                if event.state == ElementState::Pressed {
                    host.pre.setup.capture_key(&name);
                    self.keys_edge.hold_back(&name);
                    return;
                }
                if c == crate::bindpage::Column::Trigger {
                    host.pre.setup.capture_key_up(&name);
                }
            }
            // a one-handed layout works the title's windows and character
            // select too, but where a line is typed
            let hand = if self.host.as_ref().is_some_and(|h| h.pre.typing()) { None } else {
                let number = (crate::onehand::hand() == crate::onehand::Layout::NumberPad).then(|| event.code.and_then(crate::onehand::number_pad_name)).flatten().map(str::to_string);
                number.or_else(|| crate::binds::name_of(&event.logical_key))
                    .and_then(|n| crate::settings::with_hand_binds(|b| crate::onehand::window_key(crate::onehand::hand(), b, &n)))
            };
            let host = self.host.as_mut().unwrap();
            let logical = hand.map_or_else(|| event.logical_key.clone(), |to| if to == "e" { Key::Named(NamedKey::Enter) } else { crate::binds::key_of(to) });
            let typed = (host.pre.typing() && crate::onehand::hand() == crate::onehand::Layout::NumberPad)
                .then(|| event.code.and_then(crate::onehand::number_pad_name).and_then(crate::onehand::number_pad_types)).flatten();
            if let Some(k) = typed.or_else(|| pregame_key(&logical)) {
                // Shift+Up and Shift+Down: character select's moves (`charorder`)
                let k = crate::pregame::client::select::shifted(k, self.shift_held);
                let down = event.state == ElementState::Pressed;
                // Repeat only in an edit box. Holding Q after assigning it in
                // Controls must not immediately clear the new binding.
                if !event.repeat || (matches!(k, 8 | 32..=126) && host.pre.typing()) {
                    host.key(k, down);
                }
                // (an arrow let go with Shift held or not is the one pressed)
                let plain = crate::pregame::client::select::plain;
                self.host_keys.retain(|&h| plain(h) != plain(k));
                if down {
                    self.host_keys.push(k);
                }
            }
            return;
        }
        // Escape with chat lines selected: they are let go, and nothing more
        if event.state == ElementState::Pressed
            && event.logical_key == Key::Named(NamedKey::Escape)
            && self.play.as_mut().is_some_and(|p| !p.inline_editing() && p.chat_escape())
        {
            return;
        }
        // Escape while the mouse look holds the pointer: it is let go
        // (as a browser ends its lock on Escape), and nothing more
        if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Escape) && !self.play.as_ref().is_some_and(|p| p.inline_editing()) && self.mouse.escape() {
            self.grab_pointer(false);
            return;
        }
        // Escape with the EQOA button's panel up (`eqoamenu`): it closes, and
        // nothing more
        if event.state == ElementState::Pressed
            && event.logical_key == Key::Named(NamedKey::Escape)
            && self.play.as_mut().is_some_and(|p| p.typing.is_none() && p.eqoa_escape())
        {
            return;
        }
        // Escape with an item link's window up (`itemlink`), in play, the
        // chat box's history or beside a creature's words: the newest closes,
        // and nothing more
        if event.state == ElementState::Pressed
            && event.logical_key == Key::Named(NamedKey::Escape)
            && self.play.as_mut().is_some_and(|p| matches!(p.mode, 0 | 7 | 9 | 33 | 38) && p.typing.is_none() && p.close_link_window())
        {
            return;
        }
        // a keyboard in use (`gKeyboardAttached`): the edit boxes'
        // compact face, with the options' Soft Keyboard on; the
        // touch screen's pad goes
        if event.state == ElementState::Pressed {
            if !device_keyboard() {
                self.touch.hide();
            }
            if let Some(p) = self.play.as_mut() {
                p.keyboard = true;
            }
        }
        // The Controls or Macros page waiting for a key (`bindpage`,
        // `macropage`): the key pressed is its, as it is, and nothing else
        // sees it or its release; a trigger awaited takes the release too
        // (it is kept at the first)
        // the key's name, with the modifiers held where that is bound (or
        // a capture waits): Shift+1 as "shift+1", not "!" (ticket 1950)
        let capturing = self.play.as_mut().and_then(|p| p.capturing());
        let typing = self.play.as_mut().is_some_and(|p| p.keyboard_typing());
        let event = if typing || capturing.is_some() {
            event
        } else {
            let pc = crate::binds::pc_shortcuts();
            event.by_place(|n| crate::settings::with_hand_binds(|b| b.profile_alias(n, pc) != crate::binds::Alias::Same))
        };
        // the dye picker's colour typed: its digits are no layout's keys, but
        // the number pad's own
        let typing = typing
            || matches!(&event.logical_key, Key::Character(c) if self.play.as_ref().is_some_and(|p| p.dyepick_types(c)))
                && event.code.and_then(crate::onehand::number_pad_name).is_none();
        let kname = self.key_name(&event, capturing.is_some(), typing);
        if let Some(p) = self.play.as_mut()
            && let Some(c) = capturing
            && !event.repeat
            && let Some(name) = kname.clone()
        {
            if event.state == ElementState::Pressed {
                p.capture_key(&name);
                self.keys_edge.hold_back(&name);
                return;
            }
            if c == crate::bindpage::Column::Trigger {
                p.capture_key_up(&name);
            }
        }
        // These physical keyboard shortcuts take precedence over gameplay
        // bindings only while chat has focus. Keep their repeats and releases
        // out of those bindings too, even if chat expand is released first.
        let unmodified = self.mods == (false, false, false);
        #[cfg(target_os = "macos")]
        let unmodified = unmodified && !self.super_held;
        if pressed && !event.repeat && !typing && capturing.is_none() && unmodified
            && let Some(name) = kname.as_deref()
            && let Some(p) = self.play.as_mut()
        {
            use crate::chat::HistoryKey;
            let shortcut = match event.logical_key {
                Key::Named(NamedKey::Tab) => Some(HistoryKey::NextTab),
                Key::Named(NamedKey::ArrowLeft) => Some(HistoryKey::PageUp),
                Key::Named(NamedKey::ArrowRight) => Some(HistoryKey::PageDown),
                _ => None,
            };
            let size = self.gfx.as_ref().map_or((640, 480), |g| g.hud_size());
            if shortcut.is_some_and(|key| p.chat_history_shortcut(key, size)) {
                self.keys_edge.hold_back(name);
                return;
            }
        }
        // The player's own keys (`binds`, the client's, at the edge):
        // a key a row was moved onto is that row's default key to all
        // below, the row's old key nothing; a key given to △'s row
        // (which the game has no key for) presses △ as the pad's
        // does; text typed into an edit box is never remapped; a key
        // lets go as what it was pressed as.
        let event = match kname {
            Some(name) => {
                use crate::binds::Sent;
                let down = event.state == ElementState::Pressed;
                // Space, the jump's, is the attack's wherever it makes no
                // jump: in the world but not in play on a server that offered
                // jumps (a window up, any other server); with the map up it is
                // the map's (its Center), whatever the server
                self.keys_edge.space_attacks = self.play.as_ref().is_some_and(|p| !(p.mode == 0 && p.session.jumps) && !p.map.open);
                self.keys_edge.pc_mode = crate::binds::pc_shortcuts()
                    && self.play.as_ref().is_some_and(|p| matches!(p.mode, 0 | 38) && !p.map.open);
                self.keys_edge.pc_menus = crate::binds::pc_shortcuts() && self.play.as_ref().is_some_and(|p| !p.map.open);
                self.keys_edge.window = self.play.as_ref().is_none_or(|p| p.window_up() && !p.map.open);
                // with a window up a one-handed layout's keys work it
                let to = (down && !event.repeat && !typing && self.play.as_ref().is_some_and(|p| p.hand_window()))
                    .then(|| crate::settings::with_hand_binds(|b| crate::onehand::window_key(crate::onehand::hand(), b, &name))).flatten()
                    .map(|to| self.play.as_ref().map_or(to, |p| p.hand_key(to)));
                if let Some(to) = to {
                    self.keys_edge.press_as(&name, to);
                }
                if to.is_some() {
                    event.bound(&name, to.unwrap_or_default(), typing)
                } else {
                match crate::settings::with_hand_binds(|b| self.keys_edge.key(&name, down, event.repeat, typing, b)) {
                    Some(Sent::Key(to)) => event.bound(&name, &to, typing),
                    Some(Sent::Button(b)) => {
                        let aspect = self.gfx.as_ref().map_or(4.0 / 3.0, |g| g.config.width as f32 / g.config.height as f32);
                        if !event.repeat
                            && let (Some(p), Some(w), Some(k)) = (self.play.as_mut(), self.walker.as_mut(), crate::binds::pad_key(b))
                        {
                            p.set_key(k, down, w, aspect);
                            p.keyboard = true;
                        }
                        return;
                    }
                    // a macro's key: its buttons pressed as the pad's
                    // (`macros`), from the game's next frame
                    Some(Sent::Macro(name)) => {
                        if !event.repeat {
                            let now = self.clock.elapsed().as_secs_f64() * 1000.0;
                            crate::settings::with_hand_binds(|b| self.macro_run.key(&name, down, now, b));
                            if let Some(p) = self.play.as_mut() {
                                p.keyboard = true;
                            }
                        }
                        return;
                    }
                    // an ability bar's slot (`binds::bar_slot`, ticket 1913):
                    // its ability used on the press
                    Some(Sent::Slot(bar, slot)) => {
                        if let Some(p) = self.play.as_mut() {
                            p.keyboard_slot_edge(bar, slot, down, event.repeat);
                        }
                        return;
                    }
                    // a start menu window's key (`binds::menu_of`)
                    Some(Sent::Open(msg)) => {
                        if down && !event.repeat && let Some(p) = self.play.as_mut() {
                            p.menu_key(msg);
                            p.keyboard = true;
                        }
                        return;
                    }
                    None => return,
                }
                }
            }
            None => event,
        };
        self.keyboard(el, event);
    }

    fn handle_window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(g) = &self.gfx {
            self.winplace.event(&g.window, &event);
        }
        // the graphics device lost: nothing drawn or uploaded on it again
        // and a new one made in its place, the game going on (`recover`;
        // the test loses it here, between two events)
        if let Some(g) = &self.gfx {
            crate::gpulost::test(&g.device, self.clock.elapsed().as_millis() as i64);
        }
        if !self.recover(el) {
            return;
        }
        // a key: the keyboard's dispatch (`key_input`), which takes the
        // client's own keys too (an Android activity's, `android`)
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let WindowEvent::Ime(e) = &event {
            self.ime_event(el, e);
            return;
        }
        if let WindowEvent::KeyboardInput { event: e, is_synthetic, .. } = &event {
            // text being put together: a key pressed is the input method's
            // (Enter takes it, Escape drops it, Backspace and the arrows edit
            // it), and one it let through as well is nothing here
            if e.state == ElementState::Pressed && crate::ime::composing() {
                return;
            }
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            if !*is_synthetic && self.clipboard_key(e) {
                return;
            }
            let k = KeyIn::of(e);
            self.key_input(el, k, *is_synthetic);
            // a key that opened or closed an edit box: the input method with it
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            self.sync_ime();
            return;
        }
        // an [OG] account's world: no mouse, no touch (`pointer_shut`)
        if self.pointer_shut(&event) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => el.exit(),
            _ if self.leaving() => self.leave_play(el),
            // the window on another monitor: its refresh, for VSync off
            WindowEvent::Moved(_) => {
                if let Some(g) = &self.gfx {
                    crate::settings::set_display_refresh(g.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()));
                }
            }
            // minimised (Windows sends a size of nothing): no frame comes, and
            // the time until one does is no stall
            WindowEvent::Resized(s) if s.width == 0 || s.height == 0 => {
                // minimised: the pointer is no longer this window's
                self.let_go_pointer();
                self.stall.away()
            }
            // covered or minimised (Windows, macOS): as minimised
            WindowEvent::Occluded(true) => self.let_go_pointer(),
            // the surface takes the new size as the next frame drawn begins
            // (`Gfx::resize`: in a page, configured here it was painted blank)
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                let Some(g) = &mut self.gfx else { return };
                if g.surface.is_none() {
                    return;
                }
                g.resize(s.width, s.height);
            }
            // F11: full screen (borderless, on the window's monitor) and back,
            // as the Extended page's Display does (`display`); natively
            // Alt+Enter too, Windows' own key for it, which the game never sees
            // (its Enter neither pressed nor let go). A page leaves F11 to the
            // browser (web/main.js), and its Alt+Enter is the game's Enter.
            // macOS: ⌘ held or not, and ⌘, (the settings' key) when no menu
            // item took it, asking as Settings… does (`macos`)
            WindowEvent::ModifiersChanged(m) => {
                self.alt_held = m.state().alt_key();
                self.shift_held = m.state().shift_key();
                self.mods = (m.state().control_key(), m.state().alt_key(), m.state().shift_key());
                #[cfg(any(target_os = "linux", windows))]
                {
                    self.ctrl_held = m.state().control_key();
                }
                // Shift and a click on the map: the group's waypoint; a GM's
                // Ctrl (or ⌘, a Mac's and a page's on one) and a click: travel
                // there (`map`)
                if let Some(p) = self.play.as_mut() {
                    p.map.shift = m.state().shift_key();
                    p.map.ctrl = m.state().control_key() || m.state().super_key();
                    // and a Shift+click on an item links it (`itemlink`)
                    p.shift = m.state().shift_key();
                }
                #[cfg(target_os = "macos")]
                {
                    self.super_held = m.state().super_key();
                }
            }
            WindowEvent::Touch(t) => {
                use winit::event::TouchPhase as T;
                let phase = match t.phase {
                    T::Started => crate::touch::Phase::Started,
                    T::Moved => crate::touch::Phase::Moved,
                    T::Ended => crate::touch::Phase::Ended,
                    T::Cancelled => crate::touch::Phase::Cancelled,
                };
                let size = self.gfx.as_ref().map_or((1, 1), |g| g.hud_size());
                let (x, y) = self.gfx.as_ref().map_or((t.location.x, t.location.y), |g| g.on_hud((t.location.x, t.location.y)));
                self.finger(t.id, phase, [x as f32, y as f32], size);
            }
            // The update's notice (`update`): a press on it (it takes no
            // key), and the wheel over it; the rest, off it, go on to the
            // game.
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } if crate::update::offer_shown() && self.offer_click() => {}
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } if crate::update::offer_release() => {}
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::MouseWheel { delta, .. } if crate::update::offer_shown() && self.on_offer() => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                let Some(g) = &self.gfx else { return };
                let p = render::ui::frame_from_window(g.hud_size(), [self.cursor.0 as f32, self.cursor.1 as f32]);
                crate::update::offer_wheel(p, lines, self.clock.elapsed().as_millis() as i64);
            }
            // Before the world: its clicks (its keys are `key_input`'s).
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } if self.host.is_some() => {
                let Some(g) = &self.gfx else { return };
                let size = (g.config.width, g.config.height);
                let p = render::ui::frame_from_window(size, [self.cursor.0 as f32, self.cursor.1 as f32]);
                self.host.as_mut().unwrap().click(p);
            }
            // Walking, the mouse is `mouse.rs`'s: a drag looks round, the
            // wheel zooms, a click targets and a double or right click talks.
            // a release that may never come: let go of what is held (a key
            // let go while another window has the keys would walk or turn
            // the player on for good)
            // which window is in front: Controller Focus's Window reads the
            // controllers only there
            WindowEvent::Focused(true) => {
                self.pads.focused = true;
                self.arrival.focused(Instant::now());
            }
            WindowEvent::Focused(false) => self.focus_lost(el),
            WindowEvent::CursorLeft { .. } => {
                self.mouse.release_all();
                if let Some(h) = self.host.as_mut() {
                    h.release();
                }
                self.grab_pointer(false);
                if let Some(p) = self.play.as_mut() {
                    p.chat_let_go();
                    p.eqoa_let_go();
                    p.hud_release();
                    p.map.let_go();
                    p.map.mini_hover(None);
                    p.spell_gem_leave();
                    p.spell_hover(None, (1, 1));
                    p.pointer = None;
                }
            }
            WindowEvent::MouseInput { state, button, .. } if matches!(button, MouseButton::Left | MouseButton::Right) => {
                let down = state == ElementState::Pressed;
                let at = [self.cursor.0 as f32, self.cursor.1 as f32];
                if !down && button == MouseButton::Left
                    && let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref())
                    && p.spell_gem_release(at, g.hud_size(), p.session.now(), self.last_view)
                {
                    return;
                }
                // the map up: a drag pans it, a click is its (`map.rs`)
                if let Some(c) = self.play.as_mut().filter(|p| p.map.open).map(|p| p.map.mouse_button(button == MouseButton::Right, down, at)) {
                    if let Some(c) = c {
                        self.click(c, false);
                    }
                    return;
                }
                if self.walker.is_some() {
                    // the EQOA button, its slots and its panel (`eqoamenu`); a
                    // press while the mouse looks or runs is none of theirs
                    if (!down || self.mouse.idle())
                        && let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref())
                        && p.eqoa_mouse(button == MouseButton::Right, down, at, g.hud_size())
                    {
                        return;
                    }
                    // Move HUD (`hudlayout`): the left button on a piece drags
                    // it, on the bar's buttons presses them; none of it the
                    // mouse's gesture
                    if button == MouseButton::Left
                        && let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref())
                        && (if down { p.hud_press(at, g.hud_size()) } else { p.hud_release() })
                    {
                        return;
                    }
                    // a press on the chat box's lines selects them, and the
                    // mouse's gesture (the look, a click's target) is none of it
                    if self.chat_button(button == MouseButton::Left, down) {
                        return;
                    }
                    if down && button == MouseButton::Left && self.mouse.idle()
                        && let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref())
                        && p.spell_gem_press(at, g.hud_size(), p.session.now())
                    {
                        return;
                    }
                    // both buttons are the run: a left press a gem took is
                    // the mouse's again, and casts nothing when let go
                    if down && button == MouseButton::Right
                        && let Some(p) = self.play.as_mut()
                        && p.spell_gem_handoff()
                    {
                        let _ = self.mouse.button(false, true, Instant::now());
                    }
                    // the left button on a quick-chat choice holds its
                    // direction while it is down (`Play::point_press`), and
                    // what it would click is not a click
                    let mut held = false;
                    if button == MouseButton::Left
                        && let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref())
                    {
                        held = if down { p.point_press(self.cursor, g.hud_size()) } else { p.point_release() };
                    }
                    if let Some(c) = self.mouse.button(button == MouseButton::Right, down, Instant::now())
                        && !held
                    {
                        self.click(c, false);
                    }
                    self.grab_pointer(false);
                } else if button == MouseButton::Left {
                    self.drag = down.then_some(self.cursor);
                    // before the world: what the press took let go (character
                    // select's scroll bar thumb)
                    if !down && let Some(h) = self.host.as_mut() {
                        h.release();
                    }
                }
            }
            // the middle and side buttons: the bindings' when a row is on
            // one (`mouse_bind`), else nothing, as before
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(name) = crate::binds::mouse_name(button) {
                    self.mouse_bind(el, &name, state == ElementState::Pressed);
                }
            }
            WindowEvent::CursorMoved { mut position, .. } => {
                if let Some(g) = &self.gfx {
                    (position.x, position.y) = g.on_hud((position.x, position.y));
                }
                self.cursor = (position.x, position.y);
                // the update's question's list dragged (`update`)
                #[cfg(not(target_arch = "wasm32"))]
                if self.offer_drag() {
                    return;
                }
                // before the world, the left button down: what its press took
                // dragged (character select's scroll bar thumb)
                if self.walker.is_none()
                    && let (Some(h), Some(g)) = (self.host.as_mut(), self.gfx.as_ref())
                    && h.drag_to(render::ui::frame_from_window(g.hud_size(), [position.x as f32, position.y as f32]))
                {
                    g.window.request_redraw();
                    return;
                }
                // a HUD piece dragged (`hudlayout`): nothing else's move
                if let (Some(p), Some(g)) = (self.play.as_mut(), self.gfx.as_ref())
                    && p.hud_drag([position.x as f32, position.y as f32], g.hud_size())
                {
                    return;
                }
                if let Some(p) = self.play.as_mut().filter(|p| p.map.open) {
                    p.map.mouse_moved([position.x as f32, position.y as f32]);
                }
                // the minimap's tooltips (`map::mini`)
                if let Some(p) = self.play.as_mut() {
                    p.map.mini_hover(Some([position.x as f32, position.y as f32]));
                }
                self.mouse.moved(position.x, position.y);
                if let Some(g) = &self.gfx
                    && let Some(p) = self.play.as_mut()
                {
                    p.chat_moved(self.cursor, g.hud_size());
                    p.spell_hover(Some([position.x as f32, position.y as f32]), g.hud_size());
                    // Mouseover Casting (petition 2960)
                    p.pointer = Some(self.cursor);
                }
                // a drag begun: the pointer taken, within the press's
                // gesture; a confined cursor put back to the middle
                if self.walker.is_some() {
                    self.grab_pointer(false);
                    if let Some(g) = &self.gfx
                        && let Some(at) = self.mouse.recentre(g.hud_size())
                    {
                        crate::mouse::put_pointer(&g.window, g.from_hud(at));
                    }
                }
                if self.walker.is_none()
                    && let Some((x, y)) = self.drag
                {
                    self.camera.drag((position.x - x) as f32, (position.y - y) as f32);
                    self.drag = Some(self.cursor);
                    if let Some(g) = &self.gfx {
                        g.window.request_redraw();
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // a window takes a notch (a line; a page's hundred pixels)
                // as one step
                let (d, steps) = match delta {
                    MouseScrollDelta::LineDelta(_, y) => (y, y.clamp(-1.0, 1.0)),
                    MouseScrollDelta::PixelDelta(p) => (p.y as f32 / 40.0, p.y as f32 / 100.0),
                };
                let at = [self.cursor.0 as f32, self.cursor.1 as f32];
                // a Controls or Macros page waiting for a key: a notch is
                // Wheel Up or Wheel Down (the page's list does not scroll
                // while it waits)
                if self.wheel_capture(el, steps) {
                    return;
                }
                if let Some(p) = self.play.as_mut().filter(|p| p.map.open) {
                    p.map.wheel(steps, Some(at));
                } else if let Some(p) = self.play.as_mut().filter(|p| p.map.mini_contains(at)) {
                    // over the minimap: its zoom, not the camera's
                    p.map.mini_wheel(steps);
                } else if let Some(h) = self.host.as_mut().filter(|_| self.walker.is_none()) {
                    // Before entering the world, scroll the active list.
                    h.scroll(d, 0.0);
                } else if self.walker.is_some() {
                    // over the chat box's history in view, its lines
                    let took = match (self.play.as_mut(), self.gfx.as_ref()) {
                        (Some(p), Some(g)) => {
                            let size = g.hud_size();
                            p.chat_wheel(self.cursor, size, d) || p.roll_wheel(self.cursor, size, d) || p.raid_wheel(self.cursor, size, d) || p.meter_wheel(self.cursor, size, d) || p.book_wheel(self.cursor, size, d)
                        }
                        _ => false,
                    };
                    // on the world: a notch is the row's on its way when one
                    // is (petition 3359), and no zoom; else the camera's
                    if !took && !self.wheel_bind(el, steps) {
                        self.mouse.wheel(d, steps);
                    }
                } else if let Camera::Orbit { zoom, .. } = &mut self.camera {
                    *zoom = (*zoom * 0.9f32.powf(d)).clamp(0.05, 20.0);
                }
                if let Some(g) = &self.gfx {
                    g.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                // what was let go before the last frame (`render::dropped`)
                render::dropped::sweep();
                crate::clipboard::poll();
                crate::bugnote::frame_drawn(self.clock.elapsed().as_secs_f64() * 1000.0);
                if !self.unfocus_script.is_empty() {
                    self.unfocus_script(el);
                }
                if !self.touch_script.is_empty() {
                    self.play_touches();
                }
                self.note_typing();
                // VSync (the Extended page) on the surface, as it moves
                if self.vsync_script.first().is_some_and(|&t| t <= self.clock.elapsed().as_millis() as i64) {
                    self.vsync_script.remove(0);
                    let c = crate::settings::client();
                    crate::settings::set_client(crate::settings::ClientOptions { vsync: !c.vsync, ..c });
                }
                if let Some(g) = self.gfx.as_mut() {
                    g.apply_vsync();
                    let ui_lib = self.host.as_ref().map_or(&self.lib, |h| &h.pre.res.lib);
                    let vui = self.host.as_ref().and_then(|h| h.pre.res.vui())
                        .or_else(|| self.play.as_ref()?.ui_parts().map(|(vui, _)| vui));
                    crate::pc_cursor::sync(&mut g.pc_cursor, &g.window, el, ui_lib, vui);
                }
                // `EQOA_CS_TEXT` (a playshot's script steps it too): the CS
                // request's text typed into its editor, while it is up (F3's
                // form opens here, in the window)
                if let Some(p) = self.play.as_mut()
                    && p.support_owns()
                {
                    p.support_script_step();
                }
                while self.key_script.first().is_some_and(|k| k.0 <= self.clock.elapsed().as_millis() as i64) {
                    let (_, key) = self.key_script.remove(0);
                    crate::say(&format!("script: {key} pressed"));
                    // `text <chars>`: each character typed, as a keyboard
                    // types it (its key and its text)
                    if let Some(text) = key.strip_prefix("text ") {
                        for c in text.chars() {
                            let logical_key = if c == ' ' { Key::Named(NamedKey::Space) } else { Key::Character(c.to_string().into()) };
                            for state in [ElementState::Pressed, ElementState::Released] {
                                let text = (state == ElementState::Pressed).then(|| c.to_string().into());
                                self.keyboard(el, KeyIn { logical_key: logical_key.clone(), state, repeat: false, text, code: None });
                            }
                        }
                        continue;
                    }
                    // `key <name>`: through the player's own keys, as a keyboard's
                    // (alt+b: held with it); `mouse X Y`, `press l|r`, `release l|r`:
                    // the window's own mouse events, at its pixels
                    let words: Vec<&str> = key.split_whitespace().collect();
                    let device = winit::event::DeviceId::dummy();
                    let id = self.gfx.as_ref().map(|g| g.window.id());
                    match (words.as_slice(), id) {
                        (["key", name], _) => {
                            let (held, base) = crate::binds::split_combo(name);
                            let was = std::mem::replace(&mut self.mods, held);
                            for down in [true, false] {
                                self.key_input(el, KeyIn::named(base, down), false);
                            }
                            self.mods = was;
                            continue;
                        }
                        (["mouse", x, y], Some(id)) => {
                            let at = [x, y].map(|v| v.parse().unwrap_or(0.0));
                            self.window_event(el, id, WindowEvent::CursorMoved { device_id: device, position: winit::dpi::PhysicalPosition::new(at[0], at[1]) });
                            continue;
                        }
                        ([how @ ("press" | "release"), side], Some(id)) => {
                            let state = if *how == "press" { ElementState::Pressed } else { ElementState::Released };
                            let button = if *side == "r" { MouseButton::Right } else { MouseButton::Left };
                            self.window_event(el, id, WindowEvent::MouseInput { device_id: device, state, button });
                            continue;
                        }
                        _ => {}
                    }
                    self.keyboard(el, KeyIn::named(&key, true));
                    self.keyboard(el, KeyIn::named(&key, false));
                }
                while self.click_script.first().is_some_and(|c| c.0 <= self.clock.elapsed().as_millis() as i64) {
                    let (_, x, y) = self.click_script.remove(0);
                    crate::say(&format!("script: click at {x} {y}"));
                    self.click(crate::mouse::Click::Target(x, y), false);
                }
                // the game's save icon on the window once SUPPORT has come (`icon`)
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(g) = &self.gfx {
                    crate::icon::poll(&g.window);
                }
                // the memory the log carries, taken when it is due (`mem`)
                crate::mem::tick(self.gfx.as_ref().map(|g| &g.device));
                // Sound in Background (the Extended page): off, this window
                // is heard only while it is the one in front (has the focus:
                // a minimised window has not; one merely covered by another
                // while it has it is still the player's)
                let in_front = self.pads.in_front();
                crate::audio::set_heard(crate::settings::background_sound() || in_front);
                // Slow in Background: natively a window not in front draws at
                // the game's 30 (`settings::frame_gap`, checked just below)
                #[cfg(not(target_arch = "wasm32"))]
                crate::settings::set_in_back(!in_front);
                // Master Volume (Extended > Other > Sound)
                crate::audio::set_master(crate::settings::master_gain());
                // macOS: Settings… (⌘,): the Options where the player is, in
                // the world the Options window, at the title its Options
                #[cfg(target_os = "macos")]
                if crate::macos::take() {
                    match self.play.as_mut() {
                        Some(p) => p.open_options(),
                        None => {
                            if let Some(h) = self.host.as_mut() {
                                h.pre.ask_options();
                            }
                        }
                    }
                }
                // A page on WebGL2 draws at most 30 frames a second
                // (`web::frame_due`): an animation frame before the next is
                // due is skipped whole, the game included, so its clocks see
                // longer frames rather than fewer ticks.
                #[cfg(target_arch = "wasm32")]
                if !crate::web::frame_due() {
                    // the sound is still fed (`Sound::feed`)
                    if let Some(s) = self.sound.as_mut() {
                        s.feed();
                    }
                    if let Some(g) = &self.gfx {
                        g.window.request_redraw();
                    }
                    return;
                }
                // natively the same cap, the options' Frame Rate: a frame
                // asked for early (a resize, the wheel) waits for its time
                // (`about_to_wait` sleeps until it is due)
                // (a headset paces its own)
                let paced = crate::vr::headset::showing();
                #[cfg(not(target_arch = "wasm32"))]
                if !paced && !crate::settings::frame_due() {
                    return;
                }
                // and while the window gives nothing to draw on, at
                // `HIDDEN_GAP` (`about_to_wait` sleeps until then)
                if !paced && self.hidden_until.is_some_and(|at| Instant::now() < at) {
                    return;
                }
                // Android: nothing before the disc is picked (the activity's
                // picker is over the window)
                #[cfg(target_os = "android")]
                if self.host.is_some() && crate::discs::unsettled() {
                    return;
                }
                FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                // a new size since the last frame: the surface takes it now,
                // in the frame that draws on it (`Gfx::resize`); on Android
                // the frame above the device's keyboard while it is up
                if let Some(g) = self.gfx.as_mut() {
                    #[cfg(target_os = "android")]
                    g.fit_keyboard(crate::android::keyboard_height());
                    g.apply_size();
                }
                // the headset's frame begun once it wants one, before the
                // game moves: where the eyes will be is known from here
                // (View Lock's for the whole of it: where the eyes are and
                // what they are drawn from go together)
                let locked = crate::vr::locked();
                if let Some(h) = self.headset.as_mut() {
                    h.lock(locked);
                    h.begin();
                }
                self.vr_hands(el);
                self.vr_frame(el);
                let vr = self.headset.as_ref().is_some_and(|h| h.begun());
                let seen = self.headset.as_ref().and_then(|h| h.eyes());
                // a headset's frame goes by when it is shown, not by when
                // its begin woke (`vr::pace`): its time, and the last one's
                let paced = self.headset.as_ref().and_then(|h| h.shown_at()).map(|shown| {
                    let last = self.pace.at();
                    let now = self.pace.frame(self.clock.elapsed().as_secs_f64() * 1000.0, Some(shown));
                    (now, last.unwrap_or(now))
                });
                // the 2002 disc's files, read since (`era`)
                self.poll_era();
                // Include texture polling in the frame's timing. The game
                // clock still samples the frame once preparations are done.
                let redraw_start = Instant::now();
                // (what came before is not this frame's: `stall`)
                crate::freeze::longest();
                self.poll_textures();
                let texture_time = redraw_start.elapsed().as_secs_f64();
                // Display (the Extended page): what the row asked carried
                // out, and the window as it is for the row to show
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(g) = &self.gfx {
                    if let Some(full) = crate::display::take() {
                        g.window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
                        crate::say(&format!("display: {} (the options)", if full { "full screen" } else { "a window" }));
                    }
                    crate::display::seen(g.window.fullscreen().is_some());
                }
                let frame_start = Instant::now();
                // Show FPS's count, the game's screens' frames and the world's (`fpsmeter`)
                #[cfg(not(target_arch = "wasm32"))]
                crate::fpsmeter::tick(frame_start);
                if let Some(line) = self.arrival.frame(frame_start) {
                    crate::say(&line);
                }
                // one of the game's frames, 30 a second whatever the
                // display's rate: what the game counts in frames (the HUD and
                // its windows, the rings, the death camera, the shake) steps
                // only on these (`frames.rs`)
                let game_frame = self.frames.due(paced.map_or_else(|| self.clock.elapsed().as_secs_f64() * 1000.0, |p| p.0));
                self.macro_frame = game_frame;
                if let Some(at) = self.drawn_at.replace(frame_start) {
                    self.frame_s = paced.map_or(frame_start.duration_since(at).as_secs_f32(), |(now, last)| ((now - last) / 1000.0) as f32).min(0.1);
                }
                // before the world: the pregame's frame
                if self.host.is_some() {
                    if self.quit_at.is_some_and(|q| self.clock.elapsed().as_secs_f64() >= q) {
                        el.exit();
                        return;
                    }
                    if let Some(p) = &mut self.perf {
                        p.away();
                    }
                    self.stall.away();
                    self.host_frame(el, game_frame);
                    return;
                }
                if let Some(p) = &mut self.perf {
                    p.begin();
                    p.total[18] += texture_time;
                    p.frame[18] = texture_time;
                }
                // a stall: this frame a second or more after the last (`stall`)
                self.stall.begin(redraw_start, crate::audio::game_waits(), self.play.as_ref().map(|p| p.heard()));
                if self.quit_at.is_some_and(|q| self.clock.elapsed().as_secs_f64() >= q) {
                    el.exit();
                    return;
                }
                // A teleport into another world: its reads begun (a page's take
                // frames, the old world played meanwhile under the black
                // screen), and the walk begun again there once they are in.
                if let Some((file, at)) = self.play.as_mut().and_then(|p| p.take_world_change()) {
                    let reads = stream::open_world(&file, at.pos[0], at.pos[2]);
                    let now = self.clock.elapsed().as_millis() as i64;
                    self.entering = Some((file, at, reads, crate::loading::Reads::begun(now)));
                    // the world being left is not swapped any more
                    self.swapping = None;
                }
                // F9's world (`swap_world_art`), once its reads are in
                if let Some(r) = self.swapping.as_ref().and_then(|s| s.1.borrow_mut().take()) {
                    let (file, _) = self.swapping.take().unwrap();
                    if let Err(e) = r.map_err(Error::from).and_then(|o| self.take_world_art(&file, o)) {
                        crate::say(&format!("art: {file} could not be swapped: {e}"));
                        #[cfg(target_arch = "wasm32")]
                        crate::web::problem("world", &format!("The world could not be swapped for the other art's: {e}"));
                    }
                }
                // Reads that never answer (a page's): begun once more, then
                // given up as a failed world change (logged out where the
                // server has the player), never waited on under the loading
                // screen for good
                let mut gave_up = None;
                if let Some(e) = self.entering.as_mut().filter(|e| e.2.borrow().is_none()) {
                    let now = self.clock.elapsed().as_millis() as i64;
                    match e.3.due(now) {
                        crate::loading::ReadsDue::Wait => {}
                        crate::loading::ReadsDue::Again => {
                            crate::say(&format!("world change to {}: no reads after {} ms: begun again", e.0, crate::loading::READS_TRY_MS));
                            e.2 = stream::open_world(&e.0, e.1.pos[0], e.1.pos[2]);
                        }
                        crate::loading::ReadsDue::GiveUp => {
                            gave_up = Some(Err(format!("its files were not read in {} seconds", e.3.waited(now) / 1000)));
                        }
                    }
                }
                if let Some(r) = gave_up.or_else(|| self.entering.as_ref().and_then(|e| e.2.borrow_mut().take())) {
                    let (file, at, _, _) = self.entering.take().unwrap();
                    crate::freeze::doing("another world entered");
                    match r.map_err(Error::from).and_then(|o| self.enter_world(&file, o, at)) {
                        Ok(()) => {
                            crate::say(&format!("entered {file} at {:?}", at.pos));
                            // the art swapped while its reads were under way:
                            // the world off the disc of the art now
                            self.swap_world_art(crate::era::current());
                        }
                        Err(e) => {
                            crate::say(&format!("world change to {file}: {e}"));
                            #[cfg(target_arch = "wasm32")]
                            crate::web::problem("world", &format!("The world change to {file} failed: {e}"));
                            // never left on the loading screen (entry 1323): logged
                            // out cleanly, back to the game's screens
                            if let Some(p) = self.play.as_mut() {
                                p.world_change_failed(&file, &e.to_string());
                            }
                        }
                    }
                    if let (Some(p), Some(w)) = (self.play.as_mut(), self.walker.as_mut()) {
                        p.world_entered(w);
                    }
                }
                self.fly();
                // The zones whose art a server's decoration wears (`decorlights`),
                // asked for wherever the player is.
                if let (Some(s), Some(w), Some(p)) = (self.streamer.as_mut(), self.walker.as_ref(), self.play.as_ref()) {
                    for z in p.decor_zones() {
                        s.want(z, &w.scene, &self.lib);
                    }
                }
                // Zones whose bytes have come: into the library and the collision world.
                crate::freeze::doing("the zones read");
                if let (Some(s), Some(w)) = (self.streamer.as_mut(), self.walker.as_mut())
                    && let Some(first) = s.install(&mut self.lib, &mut w.scene)
                    && let Some(p) = self.particles.as_mut()
                {
                    p.add_from(&w.scene, first);
                }
                mark(&mut self.perf, 0);
                // the controllers (XInput, HID, gilrs) and the windows they
                // are shared with (`multibox`), and the touch pad's clicks
                self.poll_pad(el);
                self.one_hand(el);
                // an [OG] account's world: no touch pad (`touch_shut`)
                if self.touch.shown {
                    self.touch_shut();
                }
                for c in self.touch.take_clicks() {
                    self.click(c, true);
                }
                // a finger held still on the map: the group's waypoint (`map`)
                for at in self.touch.take_holds(Instant::now()) {
                    if let Some(p) = self.play.as_mut().filter(|p| p.map.open) {
                        p.map.long_press(at);
                    } else if let Some((p, g)) = self.play.as_mut().zip(self.gfx.as_ref()) {
                        // in play a bar's ability: its auto turned
                        // (`autocast`); else the tap it would have been
                        if !p.hud_hold(at, g.hud_size()) {
                            self.click(crate::mouse::Click::Target(at[0] as f64, at[1] as f64), true);
                        }
                    }
                }
                self.touch.holds = self.play.as_ref().is_some_and(|p| p.map.open || p.wants_holds());
                self.touch.window = self.play.as_ref().is_some_and(|p| p.window_up() || p.map.open);
                self.touch.opts = crate::settings::touch_options(self.touch_window());
                self.touch.set_edit(self.touch_edit());
                mark(&mut self.perf, 17);
                self.grab_pointer(true);
                let sticks = self.sticks();
                // the mouse steering the body (`controls::Client::steer`)
                let look_free = !self.play.as_ref().is_some_and(|p| p.is_dead()) && self.play.as_ref().is_none_or(|p| p.look_free());
                let steer = look_free && self.walker.as_ref().is_some_and(|w| self.mouse.steer(w.cam.camera_mode));
                // the view the walk keeps while the left button looks round
                // on the move (`Mouse::walk_view`)
                let walk_view = self.mouse.walk_view().filter(|_| look_free);
                let lean = self.mouse.lean();
                let jump_held = self.jump_held();
                let mut game_keys = self.game_keys();
                if self.snapping {
                    game_keys[6..].fill(0.0);
                }
                let now = match paced {
                    Some((now, _)) => now as i64,
                    None => self.pace.frame(self.clock.elapsed().as_secs_f64() * 1000.0, None) as i64,
                };
                // where the player stands, for Dark Places' zones
                // (`darkzones`): the server's world, else the walk's file's
                let dark_world = self.play.as_ref().map(|p| p.world_id()).or_else(|| self.lib.files.first().and_then(|f| crate::darkzones::world_of_file(&f.0)));
                let Some(g) = &mut self.gfx else { return };
                let dark_ease = &mut self.dark_ease;
                let body_at = self.body_at;
                let body_model = &mut self.body_model;
                let clock = self.clock;
                let streamer = &mut self.streamer;
                let sound = &mut self.sound;
                // a frame drawn between two of the game's: a playing sound's
                // volume, pan and pitch wait for the game's frame, which sends
                // its packet (`SoundDevice::set_between`)
                if let Some(s) = sound.as_mut() {
                    s.dev.set_between(!game_frame);
                }
                let walker_sounds = &mut self.walker_sounds;
                let particles = &mut self.particles;
                let held_fx = &mut self.held_fx;
                let batches = &mut self.batches;
                let fx = &mut self.fx;
                let flora = &mut self.flora;
                let shadows = &mut self.shadows;
                let footprints = &mut self.footprints;
                let weather = &mut self.weather;
                let sky_batches = &mut self.sky_batches;
                let mut bb_view = None;
                let mut rig: Option<crate::vr::Rig> = None;
                let play = &mut self.play;
                let lib = &self.lib;
                let perf = &mut self.perf;
                let console = &mut self.console;
                let pads = &mut self.pads;
                let hands = &mut self.hands;
                let headset = self.headset.as_ref();
                let say_script = &mut self.say_script;
                let target_script = &mut self.target_script;
                let action_script = &mut self.action_script;
                // a window drawn on nothing this frame (a hidden page, a
                // covered window): what only shows is left out, the game, its
                // sound and its network going on (`unseen` below), so a page
                // in the back costs less and keeps its frames
                let unseen = {
                    let ms = clock.elapsed().as_millis() as i64;
                    (!vr && self.covered_script.iter().any(|&(a, b)| (a..b).contains(&ms))) || page_hidden() || crate::gpulost::lost()
                };
                let walk_view = self.walker.as_mut().map(|w| {
                    // UpdateControls, on the sticks and the keyboard's axes,
                    // as the client stands
                    let mut client = play.as_ref().filter(|p| !p.is_dead()).map(|p| p.control_client()).unwrap_or_default();
                    client.keys = game_keys;
                    client.jump_held = jump_held;
                    client.steer = steer;
                    client.walk_view = walk_view;
                    client.lean = lean;
                    // a frame come late while following (`follow_catch_up`)
                    let mut play_times = None;
                    if let Some(p) = play.as_mut() {
                        client = follow_catch_up(w, p, sticks, now, client);
                    }
                    if let Some((at, _)) = paced {
                        w.frame_past(at - now as f64);
                    }
                    let changed = w.frame_with(sticks, now, &client, game_frame);
                    if let Some(p) = play.as_mut() {
                        p.controls_changed(changed);
                    }
                    mark(perf, 1);
                    if let Some(p) = play {
                        while say_script.first().is_some_and(|s| s.0 <= now) {
                            p.chat_line(&say_script.remove(0).1);
                        }
                        while target_script.first().is_some_and(|s| s.0 <= now) {
                            let name = target_script.remove(0).1;
                            let found = p.target_by_name(&name);
                            crate::say(&format!("script: target {name}: {found}"));
                            if !found {
                                crate::say(&format!("script:   in view: {}", p.entity_names().join(", ")));
                            }
                        }
                        while action_script.first().is_some_and(|s| s.0 <= now) {
                            let (_, a, arg) = action_script.remove(0);
                            crate::say(&format!("script: action {a:08X},{arg}"));
                            p.do_action(a, arg);
                        }
                        // the models' places, poses and lights from here (the
                        // creatures' and what they wear and hold, two or three
                        // writes a creature; the zones' animated props) held,
                        // and sent in one upload as the frame's first commands
                        // (`Renderer::hold_writes`): until then nothing is
                        // submitted that draws them
                        g.renderer.hold_writes();
                        let gpu = crate::play::Gpu { renderer: &mut g.renderer, device: &g.device, queue: &g.queue };
                        // The server named the player's model: dress the walker in it.
                        // Built in its model's art (`era`): the 2002 disc's
                        // whole while it is drawn and has that model.
                        let (model, times) = p.frame(w, lib, gpu, now, game_frame, sound.as_mut());
                        play_times = Some(times);
                        if let Some(model) = model {
                            crate::freeze::doing_one("the player's body made, model", crate::freeze::Of::Number(model));
                            // the body before stops what it had playing (a
                            // form's wing beat loops: `CSprite::stop_sounds`)
                            if let (Some(s), Some(cs)) = (sound.as_mut(), w.sprite.as_mut()) {
                                cs.stop_sounds(&mut s.sink());
                            }
                            lib.with_view(lib.view_for(model as i32), || {
                                if let Some(r) = lib.lookup(model as i32)
                                    && let Some(m) = lib.build_model(r)
                                {
                                    w.set_character(lib, r);
                                    let textures = render::library_textures(lib);
                                    let (mat, _) = w.pose();
                                    if body_at < g.models.len() {
                                        g.models[body_at] = g.renderer.upload(&g.device, &g.queue, &m, &[mat], &textures);
                                        *body_model = Some(m);
                                    }
                                }
                            });
                        }
                        // the atmosphere's orders in the messages' order (a
                        // port's sky at once, as Respawn sets it)
                        crate::freeze::doing("the weather's orders");
                        if let Some(wx) = weather.as_mut() {
                            let pending = p.world_pending();
                            wx.take(&mut p.weather, &w.scene, &w.eye, pending);
                        }
                        // the HUD, once SUPPORT's atlas has come
                        crate::freeze::doing("the HUD's pictures made");
                        p.attach_ui(&mut g.renderer, &g.device, &g.queue, g.config.format, lib);
                        // the spell effects' vibrate events (`Rumble`), timed
                        // from this frame (`Console::now`)
                        let vibration = p.options.vibration != 0;
                        if !p.rumbles.is_empty() {
                            console.now(now);
                        }
                        for (motor, level, ms) in p.rumbles.drain(..) {
                            console.rumble(motor, level, ms, vibration);
                        }
                    }
                    // VIConsole::Process: the motors as they are now
                    if let Some((act, ms)) = console.process(now) {
                        crate::freeze::doing("the controller's motors");
                        pads.rumble(act, ms);
                        if let Some(h) = headset {
                            h.rumble(act, ms);
                        }
                    }
                    mark(perf, 2);
                    if let (Some(perf), Some(times)) = (perf.as_mut(), play_times) {
                        perf.split_play(times);
                    }
                    if let Some(s) = sound.as_mut() {
                        let ids = w.sprite.as_ref().map(|cs| cs.sounds()).unwrap_or_default();
                        if ids != *walker_sounds {
                            s.share_sounds(lib, &ids);
                            s.release_sounds(walker_sounds);
                            *walker_sounds = ids;
                        }
                    }
                    // a Wisp's own moving makes no sound (`wisp::Hushed`)
                    let wisp = play.as_ref().is_some_and(|p| p.self_wisp());
                    let (m, palette) = match sound.as_mut() {
                        Some(s) if wisp => {
                            let quiet = w.sprite.as_ref().map(crate::wisp::step_sounds).unwrap_or_default();
                            let mut sink = s.sink();
                            w.pose_sounding(Some(&mut crate::wisp::Hushed { inner: &mut sink, quiet }))
                        }
                        Some(s) => w.pose_sounding(Some(&mut s.sink())),
                        None => w.pose(),
                    };
                    // in the water, on the storm's waves (`render::Sea`)
                    let mut m = m;
                    m[3][1] += g.renderer.water_lift(u32::MAX, Vec3::from(w.cam.walk.phys.position.to_array()));
                    if let Some(body) = g.models.get_mut(body_at) {
                        g.renderer.set_instances(&g.queue, body, &[m]);
                        g.renderer.set_palette(&g.queue, body, &palette);
                        crate::play::place_body(body, w, m);
                    }
                    // Dressed as the server says: the plain body gives way.
                    // In play it never shows (`play::plain_body_shown`): the
                    // player is drawn once the server's entity for it comes
                    if let Some(p) = play.as_mut() {
                        if p.has_self() {
                            p.place_self(w, m, &palette, &g.renderer, &g.queue);
                        }
                        if let Some(body) = g.models.get_mut(body_at)
                            && !crate::play::plain_body_shown(Some(&*p))
                        {
                            body.visible = false;
                        }
                    }
                    mark(perf, 3);
                    let loading = play.as_ref().is_some_and(|p| p.loading());
                    // During a tour the body stays at the entrance. Local visual effects follow the camera.
                    let touring = play.as_ref().is_some_and(|p| p.cutscene.active());
                    let world_at = if touring { w.eye.position } else { w.cam.walk.phys.position };
                    let dark_at = dark_world.map(|world| {
                        let p = if touring { w.eye.position } else { w.cam.walk.committed.position };
                        (world, p.x.0, p.z.0)
                    });
                    // Dynamic Lighting as the options have it: its pipelines,
                    // and the zones in recorded for it (`render::lit`)
                    let dynamic = crate::settings::client().dynamic_lighting;
                    // and Sun Shadows (`render::sunshadow`) and Light Shadows
                    // (`render::lightshadow`), with it
                    // never on Apple's WebGPU (an iPhone's or iPad's page, every
                    // browser there WebKit's): its first frame in the world
                    // stopped there with "setPipeline: validation failed"
                    // (Heirloom 3707-3711, Zann, Darkdracoo; 11-19 Dagnir)
                    let apple = { let i = render::device_info(&g.device); shadows_refused(i.backend, &i.name) };
                    let sun_shadows = crate::settings::client().sun_shadows && !apple;
                    let light_shadows = crate::settings::client().light_shadows && !apple;
                    if apple && (crate::settings::client().sun_shadows || crate::settings::client().light_shadows) && !APPLE_SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        crate::say("lighting: Sun Shadows and Light Shadows left off on Apple's WebGPU (they stopped the page there)");
                        #[cfg(target_arch = "wasm32")]
                        crate::web::problem("lighting", "Sun Shadows and Light Shadows are left off on iPhones and iPads for now: they stopped the game there. The rest draws as before.");
                    }
                    // and how far they reach (the options' Shadow Distance)
                    g.renderer.set_shadow_distance(crate::settings::shadow_scale());
                    // and Ray Tracing (`render::rt`): on a device that traces;
                    // turned on where the card can but this device was made
                    // without it, a device that does made in its place, once
                    // a run (`gpulost::planned`, the way after a loss)
                    // (in a headset on for the shadows, `vr::traces`)
                    let ray_tracing = crate::vr::traces(crate::settings::client().ray_tracing, sun_shadows || light_shadows, g.renderer.ray_traceable()) && !apple;
                    // where this device's API cannot trace (a DirectX 12 kept
                    // from a start that stopped, `gpustart`) but the start
                    // chose it: Vulkan looked at, and the device made again
                    // on it where its adapter traces (`recover`), once a run
                    // or when the player turns Ray Tracing on again
                    #[cfg(not(target_arch = "wasm32"))]
                    if ray_tracing && !g.renderer.ray_traceable() && !render::rt::adapter_has() && self.vulkan_try.is_none() && crate::gpustart::try_now(render::rt::adapter_api()) {
                        if let Some(t) = look_at_vulkan(&self.display, render::device_info(&g.device).backend) {
                            self.vulkan_try = Some(t);
                            render::rt::set_wanted(true);
                            crate::gpulost::planned("Ray Tracing turned on: this API's device cannot trace, Vulkan's can: the device is made again on Vulkan");
                        }
                    }
                    if ray_tracing && !g.renderer.ray_traceable() && render::rt::adapter_has() && !RT_REMADE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        render::rt::set_wanted(true);
                        crate::gpulost::planned("Ray Tracing turned on: a device that traces rays is made in this one's place");
                    }
                    // and Traced Light (`render::rtgi`), with it: turned on
                    // where the card gives a hit's vertices back but this
                    // device was made without, a device that does in its
                    // place, once a run
                    // (off for two eyes, `vr`, as Traced Reflections: what
                    // they keep from frame to frame is one view's)
                    let traced = traced_gi().filter(|_| ray_tracing && !crate::vr::on());
                    // Torches Only as the named zone the player stands in
                    // has it (`darkzones`: Klick'Anon's, Guk's), eased over
                    // about a second as the player walks in or out
                    let traced = traced.map(|t| dark_ease.apply(t, dark_at, now));
                    // and Traced Reflections (Improved Water's ray through
                    // the world), with it and the water: the same device
                    let reflect = traced_reflect() && ray_tracing && !crate::vr::on();
                    // (nor under a headset's session, which would end with it)
                    if (traced.is_some() || reflect) && headset.is_none() && !g.renderer.traced_light_capable() && render::rt::adapter_has_gi() && !GI_REMADE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        render::rt::set_wanted(true);
                        render::rt::set_gi(traced);
                        render::rt::set_reflect(reflect);
                        crate::gpulost::planned(if traced.is_some() {
                            "Traced Light turned on: a device that gives a ray's hit back is made in this one's place"
                        } else {
                            "Traced Reflections turned on: a device that gives a ray's hit back is made in this one's place"
                        });
                    }
                    // Dark Places alone (Traced Light's knobs, its way the
                    // same), a place's knobs easing too: from the next
                    // frame, nothing made again (`Renderer::set_traced_light`);
                    // said when the choice changes (the ease says its own)
                    if let (Some(now), Some(was)) = (traced, g.renderer.traced_light_set()) {
                        if now != was && now.same_but_knobs(&was) {
                            g.renderer.set_traced_light(&g.device, traced);
                            if now.dark != was.dark {
                                crate::say(&format!("lighting: Traced Light's Dark Places {}", dark_name(now.dark)));
                            }
                        }
                    }
                    // (off for two eyes, `vr`: Improved Water's copy is one
                    // picture's)
                    let water = crate::settings::client().improved_water && !crate::vr::on();
                    // the programs those take compiled first, on a thread
                    // (`render::ahead`): until they are there the world is
                    // drawn as it was
                    let ready = g.renderer.programs_ready(
                        &g.device,
                        &g.queue,
                        render::ahead::Want { lit: dynamic, sun: sun_shadows, points: light_shadows, traced: ray_tracing && g.renderer.ray_traceable(), gi: traced, reflect, water, storm: crate::tempest::asked() && !crate::vr::on() },
                    );
                    // Advanced Weather's too: the game's own weather until then,
                    // but for a storm that has all it is drawn with (an option
                    // changed under it: it would forget what lies)
                    g.renderer.tempest.programs = ready || g.renderer.tempest_made();
                    if ready
                        && (g.renderer.dynamic_lighting() != dynamic
                            || g.renderer.sun_shadows() != sun_shadows
                            || g.renderer.light_shadows() != light_shadows
                            || g.renderer.ray_tracing() != (ray_tracing && g.renderer.ray_traceable())
                            || g.renderer.traced_light_set() != traced
                            || g.renderer.traced_reflections_set() != reflect)
                    {
                        let (set_up, compiled) = (Instant::now(), render::ahead::compiled());
                        crate::freeze::doing("the lighting's drawing programs made");
                        // (in a page the water's over this lighting are built
                        // beside the game, below, not in this frame)
                        #[cfg(target_arch = "wasm32")]
                        g.renderer.forget_water();
                        g.renderer.set_traced_light(&g.device, traced);
                        g.renderer.set_traced_reflections(&g.device, reflect);
                        g.renderer.set_sun_shadows(&g.device, sun_shadows);
                        g.renderer.set_light_shadows(&g.device, light_shadows);
                        g.renderer.set_ray_tracing(&g.device, ray_tracing);
                        g.renderer.set_dynamic_lighting(&g.device, dynamic);
                        let zones = Instant::now();
                        if let Some(s) = streamer.as_mut() {
                            crate::freeze::doing("the zones recorded for the lighting");
                            s.relight(&g.renderer, &g.device);
                        }
                        let zones = zones.elapsed();
                        say_refusals(&mut g.renderer);
                        if let Some(f) = g.renderer.light_shadow_filter().filter(|_| light_shadows && dynamic) {
                            crate::say(&format!("light shadows' filter: {f:?}"));
                        }
                        // what the options asked and what was made, on
                        // which graphics API: a player's log says why a
                        // shadow does not show (the options read from the
                        // account's files, Dynamic Lighting off, a map refused)
                        let made = |on: bool, made: bool| match (on, made, dynamic) {
                            (false, _, _) => "off",
                            (true, _, false) => "on, not drawn: Dynamic Lighting is off",
                            (true, true, true) => "on, drawn",
                            (true, false, true) => "on, NOT made",
                        };
                        crate::say(&format!(
                            "lighting: Dynamic Lighting {}, Sun Shadows {}, Light Shadows {}, Ray Tracing {}, Traced Light {}, Traced Reflections {} ({:?}, {}; {:.0?} to set up, {zones:.0?} of it the zones; {} programs compiled on it)",
                            if dynamic { "on" } else { "off" },
                            made(sun_shadows, g.renderer.sun_shadow_drawn().is_some()),
                            // traced (Ray Tracing with Sun Shadows traced): no map
                            if light_shadows && dynamic && g.renderer.lamps_traced() { "on, traced" } else { made(light_shadows, g.renderer.light_shadow_drawn().is_some()) },
                            match (ray_tracing, g.renderer.ray_traceable(), g.renderer.ray_tracing()) {
                                (false, _, _) => "off",
                                (true, false, _) => "on, NOT traced: this device cannot",
                                (true, true, true) => "on, traced",
                                (true, true, false) => "on, not traced",
                            },
                            match (traced.map(|t| t.mode), g.renderer.traced_light()) {
                                (None, _) => "off".to_string(),
                                (Some(render::rt::GiMode::Sky), true) => "Sky, traced".to_string(),
                                (Some(render::rt::GiMode::Bounce), true) => format!("Bounce, traced, Dark Places {}", dark_name(traced.and_then(|t| t.dark))),
                                (Some(_), false) => "on, NOT traced: Ray Tracing off or this device cannot".to_string(),
                            },
                            // (Improved Water is set after this, below)
                            match (crate::settings::client().traced_reflections, reflect, g.renderer.ray_tracing() && g.renderer.traced_light_capable()) {
                                (false, _, _) => "off",
                                (true, false, _) => "on, NOT traced: needs Ray Tracing and Improved Water",
                                (true, true, true) => "on, traced",
                                (true, true, false) => "on, NOT traced: Ray Tracing off or this device cannot",
                            },
                            render::device_info(&g.device).backend,
                            render::device_info(&g.device).name,
                            set_up.elapsed(),
                            render::ahead::compiled() - compiled,
                        ));
                    }
                    // the particles' blend as the options have it (Particles:
                    // PS2, the 16-bit frame's; Exact, eight bits a channel)
                    g.renderer.set_ps2_particles(crate::settings::client().ps2_particles);
                    // Improved Water as the options have it (`render::water`):
                    // its pipelines; the zones in built again with their
                    // water as zones stream in (`stream`)
                    let due = ready && g.renderer.water() != water && !(water && g.renderer.water_refused());
                    // (a page has the browser build them beside the game first,
                    // the water the game's own meanwhile: web/warm.js)
                    #[cfg(target_arch = "wasm32")]
                    let due = due && (!water || {
                        let key = format!("water {dynamic} {sun_shadows} {light_shadows}");
                        match crate::web::warm(&key) {
                            crate::web::Warm::Make => true,
                            crate::web::Warm::Wait => false,
                            crate::web::Warm::Rehearse => {
                                let at = Instant::now();
                                crate::web::rehearsal(&key, || g.renderer.rehearse_water(&g.device, &g.queue));
                                crate::say(&format!("water: its programs given to the browser to build ({:.0?})", at.elapsed()));
                                false
                            }
                        }
                    });
                    if due {
                        let made = Instant::now();
                        crate::freeze::doing("the water's drawing programs made");
                        g.renderer.set_water(&g.device, &g.queue, water);
                        for r in g.renderer.refusals() {
                            crate::say(&format!("water refused by the browser's WebGL2: {r}"));
                            // (not where only its view from below is refused)
                            #[cfg(target_arch = "wasm32")]
                            if !g.renderer.water() {
                                crate::web::problem("water", "Improved Water left off: this browser's graphics (WebGL2) would not take it. The rest of the game draws as before.");
                            }
                        }
                        crate::say(&format!("water: Improved Water {} ({:.0?} to set up)", if g.renderer.water() { "on" } else { "off" }, made.elapsed()));
                    }
                    if let Some(s) = streamer.as_mut() {
                        // One zone a frame, as the game's loader takes them;
                        // under the loading screen all at once.
                        let at = Vec3::from(world_at.to_array());
                        let gpu = stream::Gpu { renderer: &mut g.renderer, device: &g.device, queue: &g.queue };
                        crate::freeze::doing("the zones near");
                        s.update(at, &mut w.scene, lib, gpu, if loading { None } else { Some(1) });
                        crate::freeze::doing("the zones' moving props posed");
                        s.animate(&mut w.scene, &g.renderer, &g.queue);
                        crate::freeze::doing("the zones near");
                    }
                    // Character Reflections as the options have it (with
                    // Improved Water: its mirror target made at the next
                    // `prepare_water`), and the plane of the water at the
                    // player, which the characters near it are drawn
                    // mirrored under
                    g.renderer.set_character_reflections(crate::settings::client().character_reflections && !crate::vr::on());
                    if g.renderer.character_reflections() {
                        let at = Vec3::from(world_at.to_array());
                        g.renderer.set_mirror_plane(if loading { None } else { crate::water_surfaces::surface_near(&w.scene, at) });
                    }
                    // the loading screen down once the zones round the arrival are in and drawn
                    if loading && let Some(p) = play.as_mut() {
                        let settled = p.loading_at().is_some_and(|a| streamer.as_ref().is_none_or(|s| s.settled(a, &w.scene, lib)));
                        p.loading_step(w, settled);
                    }
                    if let Some(p) = play.as_mut().filter(|p| p.cutscene.loading() && !p.loading()) {
                        let at = Vec3::from(w.cam.walk.phys.position.to_array());
                        p.cutscene_ready(streamer.as_ref().is_none_or(|s| s.settled(at,&w.scene,lib)), now, sound.is_some());
                    }
                    mark(perf, 4);
                    let cues: Vec<crate::sound::Cue> = play.as_mut().map(|p| std::mem::take(&mut p.cues)).unwrap_or_default();
                    if let Some(s) = sound {
                        for c in &cues {
                            s.cue(c);
                        }
                        if let Some(p) = play.as_ref() {
                            s.battle_music(p.self_fighting());
                        }
                        // the game's sound on the game's frames, the output
                        // fed between (`pregame::host`'s `sound_frame`)
                        if game_frame {
                            s.frame(&mut w.scene, &crate::lod::ear(&w.cam, &w.eye), game_hour(play.as_ref(), clock), now);
                        } else {
                            s.feed();
                        }
                    }
                    g.set_title(title(play.as_ref().map(|p| p.player.name.as_str())));
                    mark(perf, 5);
                    if let Some(wx) = weather.as_mut() {
                        // Sample the server's regional weather at the body during play and at the eye during a tour.
                        let e = world_at;
                        wx.set_regional(play.as_ref().map(|p| p.weather_sample(e.x.0, e.z.0)), now);
                        if crate::tempest::on() {
                            wx.set_squares(play.as_ref().map(|p| p.rain_squares(e.x.0, e.z.0)), e.x.0, e.z.0, now);
                        }
                        if let Some(p) = play.as_mut() {
                            p.weather_fog = crate::weather_zones::fog(&wx.regional, game_hour(Some(&*p), clock)).map(|f| (f.near, f.far, f.look));
                        }
                        // Advanced Weather's shelter is asked of the zones: none yet
                        wx.tempest.loading = play.as_ref().is_some_and(|p| p.loading());
                        wx.frame(&mut w.scene, sound.as_mut(), &w.eye, &e, now, game_hour(play.as_ref(), clock));
                    }
                    g.renderer.wetness = weather.as_ref().map_or(0.0, |wx| wx.wetness());
                    g.renderer.sea = weather.as_ref().and_then(|wx| wx.waves.sea());
                    crate::undersea::set_drawn(g.renderer.draws_undersea());
                    g.renderer.under = weather.as_mut().filter(|_| !loading).and_then(|wx| wx.under(&mut w.scene, Vec3::from(w.eye.position.to_array()), dark_world, now));
                    // what moves in the water, and its rings (`ripples`)
                    let mut swimmers = Vec::new();
                    if let Some(wx) = weather.as_mut() {
                        crate::freeze::doing("the water's ripples");
                        let c = crate::settings::client();
                        let (bodies, cast) = match play.as_mut() {
                            _ if !c.improved_water && c.underwater_life == crate::sealife::OFF => (Vec::new(), None),
                            Some(p) => p.water_bodies(),
                            None => (vec![(u32::MAX, Vec3::from(world_at.to_array()), Vec::new())], None),
                        };
                        swimmers.extend(bodies.iter().map(|b| (b.0, b.1)));
                        // (the player's own limbs are the walker's)
                        let mut bodies = bodies;
                        if let Some(me) = bodies.iter_mut().find(|b| b.0 == u32::MAX) {
                            me.2 = crate::ripples::walker_limbs(w);
                        }
                        wx.ripples.frame(&mut w.scene, Vec3::from(world_at.to_array()), &bodies, cast, loading, now, &mut g.renderer.ripples);
                    }
                    mark(perf, 6);
                    let aspect = g.config.width as f32 / g.config.height as f32;
                    let (mut proj, mut v) = w.view(aspect);
                    // what lives in the water (`sealife`): not for two eyes yet
                    let life = crate::settings::client().underwater_life;
                    // (made under the loading screen, where no one waits for it)
                    if life != crate::sealife::OFF && !crate::vr::on() && !g.renderer.has_sealife() && !g.renderer.sealife_refused() {
                        g.renderer.set_sealife(&g.device, &g.queue, Some(&crate::sealife::art()));
                        #[cfg(target_arch = "wasm32")]
                        if g.renderer.sealife_refused() {
                            crate::web::problem("sealife", "Underwater Life left off: this browser's graphics (WebGL2) would not take it. The rest of the game draws as before.");
                        }
                    }
                    if let Some(wx) = weather.as_mut() {
                        if life == crate::sealife::OFF || loading || crate::vr::on() || g.renderer.sealife_refused() {
                            wx.life.forget();
                            g.renderer.life.clear();
                            if life == crate::sealife::OFF && g.renderer.has_sealife() {
                                g.renderer.set_sealife(&g.device, &g.queue, None);
                            }
                        } else {
                            crate::freeze::doing("the life in the water");
                            let (sea, eye) = (crate::undersea::sea_level(dark_world, wx.waves.level()), w.eye_position());
                            wx.life.trough = wx.waves.sea().map_or(0.0, |s| s.strength * 1.3);
                            wx.life.frame(&mut w.scene, eye, &swimmers, sea, dark_world, &crate::particles::frustum(proj * v), life, now, &mut g.renderer.life);
                        }
                    }
                    // two eyes (`vr`): all below culled through one camera
                    // that sees what both do; in the headset the loading
                    // screen and a cutscene are flat
                    let seen = seen.filter(|_| !loading && !touring);
                    if let Some(r) = crate::vr::rig(vr, seen, |a| w.view(a), aspect, w.eye_position(), locked) {
                        (proj, v) = r.cull();
                        rig = Some(r);
                    }
                    hands.base = rig.as_ref().map(|r| r.base);
                    hands.head = rig.as_ref().map(|r| {
                        let [a, b] = &r.eyes;
                        ((a.offset + b.offset) * 0.5, a.turn.normalize().slerp(b.turn.normalize(), 0.5) * glam::Vec3::NEG_Z)
                    });
                    // where the camera looks from, for Traced Light's eye
                    // (Freecam's camera is its own)
                    g.renderer.set_camera_focus(if w.freecam_drawn() { None } else { Some(w.head()) });
                    if let Some(ps) = particles.as_mut() {
                        *batches = ps.frame(&w.scene, lib, w.eye_position(), proj * v, now);
                        bb_view = Some((v, proj));
                    }
                    let world_end = batches.len();
                    // the spell effects' particles after the world's, their lightning before
                    let mut bolts = Vec::new();
                    if let Some(sp) = play.as_mut().and_then(|p| p.spells.as_mut()) {
                        batches.append(&mut sp.batches);
                        bolts = std::mem::take(&mut sp.strips);
                    }
                    // the particles of the items in hands (an epic weapon's)
                    let mut bulbs_at = usize::MAX;
                    if let Some(p) = play.as_ref() {
                        let held = held_fx.get_or_insert_with(|| crate::particles::Held::new(now));
                        batches.extend(held.frame(lib, &p.in_hand(lib, w, m), &w.eye.position, now));
                        // the bulbs from here (`lights::from_bulbs`):
                        // a server's decorations' lights (`decorlights`)
                        bulbs_at = batches.len();
                        batches.extend(p.decor_batches(w.eye_position().to_array(), now));
                        // the Strings of Lights worn (`toys`)
                        batches.extend(p.worn_light_batches(w, m, w.eye_position().to_array(), now));
                    }
                    let bulbs_at = bulbs_at.min(batches.len());
                    mark(perf, 7);
                    let hour_now = game_hour(play.as_ref(), clock);
                    let mut lights = lit(proj, v, hour_now, Some((w.eye_position(), &w.scene)), weather.as_mut());
                    if let Some(p) = play.as_mut() {
                        lights.0.point = p.point_light(w, now, hour_now, weather.as_ref());
                    }
                    // Dynamic Lighting's (`lights`): the zones' fires and placed
                    // lights, and this frame's spells', held items' and
                    // creatures' emitters (the batches after the world's), the
                    // bulbs, and the spells' bolts, held from frame to frame
                    // (`lights::Lighting`): none comes, goes or changes in a frame
                    if dynamic && !loading && !unseen {
                        let eye = w.eye_position();
                        let moment = &batches[world_end.min(bulbs_at)..bulbs_at];
                        let bulbs = &batches[bulbs_at..];
                        // the lamps as far as the frame draws them (Traced
                        // Light's Torches Only stretches their reach)
                        let reach = crate::lights::lamp_reach(render::rt::gi());
                        lights.0.lights = Some(match particles.as_mut() {
                            Some(ps) => {
                                let mut fixed = Vec::new();
                                ps.fixed.keyed(&w.scene, lib, eye, now, reach, &mut fixed);
                                ps.lighting.frame(fixed, moment, bulbs, &bolts, eye, proj * v, reach, now)
                            }
                            // (no world's particles: none walks there)
                            None => {
                                let mut found = Vec::new();
                                crate::lights::from_batches(moment, &mut found);
                                crate::lights::from_bulbs(bulbs, render::hdr(), &mut found);
                                crate::lights::from_strips(&bolts, &mut found);
                                crate::lights::choose(&found, eye, proj * v, reach)
                            }
                        });
                    }
                    // the bolts lit by the scene's lights (`spells::light_bolts`),
                    // the weapon trails (VITrailFxRender) after them unlit
                    crate::spells::light_bolts(&mut bolts, &lights.0, fx.as_ref().map_or(Vec3::ZERO, |f| f.raster_normal()));
                    g.renderer.strips = bolts;
                    // the drops thrown up out of the water (`ripples`), in the
                    // day's light; they light nothing
                    if let Some(wx) = weather.as_ref() {
                        let lift = g.renderer.water_lift(u32::MAX, Vec3::from(w.cam.walk.phys.position.to_array()));
                        let day = (lights.0.ambient + render::moonlit(lights.0.sun) * 0.5).min(Vec3::ONE);
                        g.renderer.strips.extend(wx.ripples.drops(lift, w.eye_position(), day));
                    }
                    if let Some(p) = play.as_mut() {
                        g.renderer.strips.append(&mut p.trail_strips);
                        if !loading && p.rime.active() {
                            p.rime.draw(&mut w.scene, p.player.world, &mut g.renderer.strips);
                        }
                        if !loading && p.cinder_pool.is_some() {
                            crate::cinderpool::Pool::draw(&mut p.cinder_pool, &mut w.scene, p.player.world, &mut g.renderer.strips);
                            bb_view = Some((v, proj));
                        }
                    }
                    // the sandstorm's dust (`sanddust`), in the storm's colour
                    if let Some(wx) = weather.as_ref()
                        && let Some(f) = crate::weather_zones::fog(&wx.regional, hour_now)
                    {
                        g.renderer.strips.extend(wx.dust_strips(w.eye_position(), f.color));
                    }
                    // a server's decorations' cords (`decorlights`), lit as matte wire
                    if let Some(p) = play.as_ref() {
                        let mut cords = p.decor_cords(w.eye_position().to_array());
                        cords.extend(p.worn_light_cords(w, m, w.eye_position().to_array()));
                        cords.extend(p.decor_presents(w.eye_position().to_array()));
                        crate::decorlights::light_cords(&mut cords, &lights.0);
                        // the model bulbs, unlit: a bulb is its own light
                        g.renderer.set_decor(render::billboard::Decorations {
                            cords_and_presents: cords,
                            globes: p.decor_globes(w.eye_position().to_array(), now),
                            worn_glass: p.worn_light_glass(w, m, now),
                        });
                    }
                    // the characters' blob shadows (`VIScene::RenderShadows`,
                    // `shadows`): drawn after the particle system's batches,
                    // which these are, before the weather's; none with the
                    // options' Shadows off or under the loading screen
                    mark(perf, 8);
                    g.renderer.particles_end = batches.len();
                    crate::freeze::doing("the creatures' sounds kept for those in view");
                    // the creatures' sound triggers kept as the console trips
                    // them, for the ones it rasters (`keep_rastered_trips`)
                    if let Some(p) = play.as_mut()
                        && !loading
                    {
                        p.keep_rastered_trips(w, proj * v, lights.0.eye);
                    }
                    if unseen {
                        // nothing drawn: the shadows as they were
                    } else if crate::settings::client().shadows && !loading {
                        crate::freeze::doing("the characters' shadows laid on the ground");
                        let casters = match play.as_ref() {
                            Some(p) => p.shadow_casters(w, lib),
                            None => crate::shadows::walker_caster(w, lib, None).into_iter().collect(),
                        };
                        shadows.frame(&mut w.scene, lib, &casters, &crate::lod::eye(&w.cam, &w.eye.position), proj * v, lights.0.eye);
                        crate::freeze::doing("the characters' shadows given to the graphics card");
                        shadows.upload(&mut g.renderer, &g.device, &g.queue, lib, &proj);
                    } else {
                        shadows.clear(&mut g.renderer, &g.device, &g.queue, lib);
                    }
                    // Extended's Footprints: each foot that has come down on
                    // sand or snow, in the poses drawn (`footprints`)
                    let at = Vec3::from(w.cam.walk.phys.position.to_array());
                    crate::freeze::doing("the footprints");
                    if unseen {
                        // nothing drawn: the prints as they were
                    } else if loading || !streamer.as_ref().is_some_and(|s| footprints.begin(lib, &w.scene, s.file(), at, now)) {
                        footprints.clear(&mut g.renderer);
                    } else {
                        match play.as_ref() {
                            Some(p) => p.footprint_bodies(w, lib, footprints),
                            None => footprints.walker(w, true, lib),
                        }
                        footprints.finish(lights.0.eye);
                        let game_eye = crate::lod::eye(&w.cam, &w.eye.position);
                        footprints.upload(&mut g.renderer, &g.device, &g.queue, &proj, lights.0.eye, Vec3::from(game_eye.to_array()));
                    }
                    mark(perf, 16);
                    if let Some(wx) = weather.as_mut() {
                        let (sky, world) = wx.render(&w.eye);
                        *sky_batches = sky;
                        batches.extend(world);
                        bb_view = Some((v, proj));
                    }
                    mark(perf, 8);
                    // the effect volumes (`VIScene::Render`'s deferred actors);
                    // none with the options' Environment off
                    if let Some(fx) = fx.as_mut().filter(|_| !unseen) {
                        if crate::settings::client().environment > 0 {
                            fx.stream(Vec3::from(world_at.to_array()), &w.scene, lib);
                            let cam = crate::fx::camera(w.eye.position, w.eye.direction);
                            fx.lod_eye = Some(if touring { w.eye.position } else { crate::lod::eye(&w.cam, &w.eye.position) });
                            fx.frame(&w.scene, lib, &cam, proj * v, lights.0.eye, now, hour_now);
                            fx.upload(&mut g.renderer, &g.device, &g.queue, lib);
                        } else {
                            fx.hide(&mut g.renderer, &g.device, &g.queue, lib);
                        }
                    }
                    mark(perf, 14);
                    // the radial flora (`VIScene::Render`: Update at the
                    // camera, Render after the rooms' deferred list); none
                    // with the options' Flora off
                    if let Some(fl) = flora.as_mut().filter(|_| !unseen) {
                        if crate::settings::client().flora > 0 {
                            // Foliage Reacts' bodies: the player and what is drawn
                            let movers = if crate::settings::client().foliage_reacts {
                                match play.as_ref() {
                                    Some(p) => p.flora_movers(w),
                                    None => {
                                        let at = w.cam.walk.phys.position;
                                        vec![crate::flora::Mover { at: [at.x.0, at.y.0, at.z.0], reach: 1.2 }]
                                    }
                                }
                            } else {
                                Vec::new()
                            };
                            fl.frame(&mut w.scene, &w.eye.position, proj * v, &movers, false);
                            fl.upload(&mut g.renderer, &g.device, &g.queue, lib, &w.scene);
                        } else {
                            fl.clear();
                        }
                    }
                    mark(perf, 15);
                    lights
                });
                // the stall this frame found, said now that it has read what
                // the game server sent meanwhile (`stall`)
                if let Some(line) = self.stall.after_pump(self.play.as_ref().map(|p| p.heard()), Instant::now()) {
                    crate::say(&line);
                }
                let ms = self.clock.elapsed().as_millis() as i64;
                let covered = self.covered_script.iter().any(|&(a, b)| (a..b).contains(&ms)) || page_hidden() || crate::gpulost::lost();
                let frame = match g.acquire(covered) {
                    Ok(f) => f,
                    // covered: the headset's frame is drawn all the same
                    Err(_) if vr && !crate::gpulost::lost() => None,
                    Err(covered) => {
                        // the writes held, sent on their own: no frame is drawn
                        g.renderer.send_writes(&g.device, &g.queue);
                        self.hidden_until = hidden_gap();
                        // covered: nothing to draw on, no stall; the surface
                        // failing (timed out after wgpu's second, outdated,
                        // lost): the frame ends here, its wait the acquire's
                        mark(&mut self.perf, 9);
                        if covered {
                            self.stall.away();
                        } else if let Some(p) = &self.perf {
                            self.stall.end(redraw_start, Instant::now(), p.frame_phases(), self.play.as_ref().is_some_and(|p| p.loading()), g.renderer.stand_in_uploads(), crate::freeze::longest());
                        }
                        if let Some(p) = &mut self.perf {
                            p.away();
                        }
                        return;
                    }
                };
                self.hidden_until = None;
                mark(&mut self.perf, 9);
                let view = match walk_view {
                    Some((v, sky)) => {
                        if let (Some(f), Some(at)) = (sky, self.sky_at) {
                            let textures = render::library_textures(&self.lib);
                            crate::sky::update(&mut g.renderer, &g.device, &g.queue, &mut g.models, at, &f, &textures);
                        }
                        v
                    }
                    None => self.camera.view(self.bounds, g.config.width as f32 / g.config.height as f32),
                };
                self.last_view = Some(view.view_proj);
                // for two eyes the 2D layer goes on the panel before them, at
                // its own size (not under the loading screen, which is flat,
                // nor in a cutscene)
                let mut standing = crate::vr::standing::Standing::default();
                g.on_panel = rig.is_some() && self.play.as_ref().is_some_and(|p| !p.loading_up() && !p.cutscene.active());
                let hud = g.hud_size();
                if let Some(p) = self.play.as_mut() {
                    p.pointer_view = Some((view.view_proj, hud));
                }
                // the minimap inside (`map::indoor`): the ceiling over the
                // player, in the collision world
                if let (Some(p), Some(w)) = (self.play.as_mut(), self.walker.as_mut()) {
                    p.indoor_probe(w, self.frame_s);
                    p.reticle_probe(w, g.on_panel);
                    self.hands.solid = None;
                    if let Some((r, (from, dir))) = rig.as_ref().zip(self.hands.aim).filter(|_| self.hands.on_panel.is_none()) {
                        let ray = crate::vr::pointer::Ray::of(r.base, from, dir);
                        self.hands.solid = crate::walker::solid_along(&mut w.scene, ray.from.as_vec3(), ray.dir.as_vec3(), VR_BEAM_FAR, w.cam.walk.parm64);
                    }
                }
                // the panel's pixels the spell ring is seen through
                let before_ring = self.hands.ring.zip(self.hands.head).zip(self.hands.board).filter(|_| g.on_panel).and_then(|((ring, head), board)| {
                    crate::vr::ring::covers(&board, ring.2, head.0, crate::vr::standing::Head::tangent(crate::vr::ring::OUT * crate::vr::ring::SCALE))
                });
                if let (Some(p), Some(w)) = (&mut self.play, &self.walker) {
                    // Hide UI (`hideui`): a window up shows it all again (the
                    // update's notice is drawn over it hidden or not); the
                    // loading screen is never hidden
                    let hide = crate::hideui::frame(p.wants_ui()) && !p.loading_up();
                    if let Some(u) = g.renderer.ui.as_mut() {
                        // (a headset's frame may be a little ahead of the clock)
                        let now = now.max(self.clock.elapsed().as_millis() as i64);
                        p.cutscene.finale.upload(u, &g.device, &g.queue, now);
                        p.hud(u, w, now, view.view_proj, hud, game_frame);
                        // what was placed over the world through one camera
                        // (the damage numbers, the marks over heads) is not
                        // the panel's: the HUD's own quads alone
                        if g.on_panel {
                            u.again();
                            p.draw_damage_rows(u);
                            p.draw_rime_warning(u);
                        }
                        // the HUD's quads (the damage numbers under them) made,
                        // and dropped; the touch pad and the boxes below stay
                        if hide {
                            u.quads.clear();
                        }
                        // the headset lays the panel over the world, the
                        // spell ring in it: the pieces before the ring go
                        // until it closes
                        if let Some((at, out)) = before_ring {
                            let edge = render::ui::frame_from_window(hud, [at[0] + out, at[1]]);
                            let at = render::ui::frame_from_window(hud, at);
                            clear_before(&mut u.quads, &crate::hudlayout::drawn_all().iter().map(|d| d.1).collect::<Vec<_>>(), (at, edge[0] - at[0]));
                        }
                        p.draw_touch(u, &g.device, &g.queue, &mut self.touch, hud);
                        p.draw_dungeon_announcement(u, self.clock.elapsed().as_millis() as i64);
                        // the update's notice (its Restart now logs out: the
                        // window closes) over the HUD and the touch pad (`update`)
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            let now = self.clock.elapsed().as_millis() as i64;
                            let plain = p.plain();
                            let still = self.console.sticks().iter().all(|v| v.abs() < 0.05);
                            let quiet = plain && p.quiet() && self.held.is_empty() && still;
                            crate::update::offer_frame(crate::update::Moment { quiet, plain, world: true, now });
                            // (and for Android's install, back to the game's
                            // own screens while its installer asks)
                            if crate::update::restarting() || crate::update::leaving() {
                                p.log_out();
                            }
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        let map_up = p.map.open;
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some((vui, assets)) = p.ui_parts() {
                            let mut r = assets.raster(u);
                            r.ui.anchor = render::ui::Anchor::Middle;
                            crate::update::offer_draw(vui, &mut r, self.clock.elapsed().as_millis() as i64);
                            // and Show FPS's count in the corner, Hide UI or
                            // not (`fpsmeter`)
                            crate::fpsmeter::draw(&mut r);
                            if let Some((at, _)) = self.hands.on_panel {
                                let from = r.ui.quads.len();
                                crate::vr::pointer::draw(&mut r, render::ui::frame_from_window(hud, at), self.hands.pull.is_some());
                                // over the map too, as the touch pad is
                                if map_up {
                                    let from = r.ui.lifted.as_ref().map_or(from, |l| l.start.min(from));
                                    r.ui.lifted = Some(from..r.ui.quads.len());
                                }
                            }
                        }
                    }
                    if g.on_panel {
                        standing.set_rings(p.ring_tris(w, view.view_proj, &self.lib, game_frame), view.eye);
                        // the pointing hand's beam: to the panel, or to what
                        // is solid along it; gold on a creature
                        if let Some((r, (from, dir))) = rig.as_ref().zip(self.hands.aim).filter(|_| self.hands.ring.is_none() && (!self.hands.shut || self.hands.on_panel.is_some())) {
                            let ray = crate::vr::pointer::Ray::of(r.base, from, dir);
                            let (reach, dot) = match self.hands.on_panel {
                                Some((_, far)) => (far, false),
                                None => {
                                    let there = self.hands.over.and_then(|id| p.actor_pos(id)).map(|c| (glam::Vec3::from(c).as_dvec3() - ray.from).dot(ray.dir) as f32).filter(|d| *d > 0.3);
                                    let reach = [self.hands.solid, there].into_iter().flatten().fold(VR_BEAM_FAR, f32::min);
                                    (reach, reach < VR_BEAM_FAR)
                                }
                            };
                            let color = if self.hands.lit.is_some() { [1.0, 0.75, 0.2] } else { [1.0, 1.0, 1.0] };
                            let head = r.base.inverse().transform_point3(((r.eyes[0].offset + r.eyes[1].offset) * 0.5).as_dvec3());
                            standing.rings.extend(ray.beam(view.eye, head, reach, dot, color));
                        }
                    } else {
                        p.draw_rings(&mut g.renderer, &g.device, &g.queue, w, view.view_proj, &self.lib, game_frame);
                    }
                    // the map (`map.rs`): its build behind the game, and its view while up
                    p.map_frame(w, &self.lib, &g.device, &g.queue, g.config.format, hud, self.frame_s, self.console.sticks());
                    // (the minimap is drawn apart from the HUD's quads)
                    if let Some(c) = before_ring {
                        p.map.mini_covered(c);
                    }
                    // and the minimap's picture inside, when it is due: the
                    // zones in the game's renderer, before the frame's draw
                    if p.map.indoor.inside() {
                        let zones: Vec<render::Draw> = self.streamer.iter().flat_map(|s| s.draws()).collect();
                        p.indoor_draw(w, &g.renderer, &g.device, &g.queue, g.config.format, &zones);
                    }
                    let mut plates = p.plates();
                    if let Some(t) = g.renderer.text.as_mut() {
                        // for two eyes what floats over the world is made once
                        // and seen by each (`vr::standing`)
                        let two = rig.as_ref().filter(|_| g.on_panel);
                        let eye_high = self.headset.as_ref().and_then(|h| h.targets()).map_or(g.config.height, |t| t[0].size.1);
                        let lines = two.map_or(g.config.height, |r| crate::vr::standing::Head::lines(&r.eyes[0], eye_high));
                        let mut pv = crate::play::PlateView::of(&w.cam, &w.eye.position, (g.config.width, lines));
                        pv.fog = p.weather_fog;
                        crate::letters::pump_plates(t, &g.device, &g.queue);
                        crate::play::in_language(&mut plates, t);
                        t.standing.clear();
                        if let Some(r) = two {
                            t.plates.clear();
                            if let Some(u) = g.renderer.ui.as_mut().filter(|_| !hide) {
                                (t.standing, standing.quads) = p.standing(u, t, &plates, &pv, &crate::vr::standing::Head::of(r));
                            }
                            // the spell ring over all of it, Hide UI or not:
                            // it is up only while it is held up
                            if let (Some((page, pick, at)), Some(u)) = (self.hands.ring, g.renderer.ui.as_mut()) {
                                let at = r.base.inverse().transform_point3(at.as_dvec3());
                                standing.quads.push((crate::vr::standing::Head::of(r).stand_near(at), p.ring_quads(u, &page, pick)));
                            }
                        } else {
                            t.plates = crate::play::labels(&plates, &pv, view.world_to_clip(), t);
                        }
                        t.plate_scale = pv.scale;
                        t.labels = crate::play::chat_labels(p, t, hud);
                        // Hide UI: no names over heads, no line typed
                        if hide {
                            t.plates.clear();
                            t.labels.clear();
                        } else if let Some(u) = g.renderer.ui.as_mut().filter(|_| !g.on_panel) {
                            // Debuff Icons under the plates kept (petition 2997)
                            let marks = crate::play::debuff_marks(&plates, &pv, view.world_to_clip(), t);
                            p.draw_debuffs(u, &marks, (g.config.width, g.config.height));
                            // icons over creatures' heads (a boss's rat)
                            let heads = crate::play::head_icons(&plates, &pv, view.world_to_clip(), t);
                            p.draw_head_icons(u, &heads, (g.config.width, g.config.height));
                        }
                    }
                    // the frame's sends leave at its end (`Play::flush`)
                    p.flush();
                }
                mark(&mut self.perf, 10);
                let window = window_view(&frame, &g.offscreen);
                let target = match (self.headset.as_mut().filter(|_| vr), &window) {
                    (Some(h), _) => h.picture(&g.device, (g.config.width, g.config.height)),
                    (None, Some(w)) => w.clone(),
                    (None, None) => {
                        g.renderer.send_writes(&g.device, &g.queue);
                        return;
                    }
                };
                // the frame's commands are finished in pieces, on threads
                render::pieces::begin(&g.device);
                let mut enc = g.device.create_command_encoder(&Default::default());
                // the models' writes held since the play frame, the frame's
                // first commands (`Renderer::send_writes_in`)
                g.renderer.send_writes_in(&g.device, &g.queue, &mut enc);
                // the loading screen in place of the scene: its gears through its own view
                let loading = self.play.as_ref().and_then(|p| p.loading_scene((g.config.width, g.config.height)));
                // the options' Brightness: the scene through its curve (none
                // at the default), the labels and the HUD after it as drawn;
                // its Text and HUD, every texture of the 2D layer drawn this
                // frame; and its Mipmaps, the world's
                // Brightness, Max Brightness and Saturation (`settings::levels`)
                let picture = crate::settings::client();
                g.renderer.curve.set(crate::settings::levels(picture.brightness, picture.max_brightness));
                g.renderer.curve.set_saturation(picture.saturation);
                render::ui::set_text_filter(crate::settings::client().text);
                render::ui::set_hud_filter(crate::settings::client().hud);
                render::set_mipmaps(crate::settings::client().mipmaps);
                // its Texture Filtering and HDR Lighting, the world's
                image_finish(&mut g.renderer, loading.is_none());
                // two eyes (`vr`): not Edge Smoothing or Glow, whose passes
                // are one picture's (nor, below, Ambient Occlusion)
                let rig = rig.filter(|_| loading.is_none());
                if rig.is_some() {
                    g.renderer.curve.finish.set(false, render::finish::GlowLook::Off);
                    // nor the champagne: a headset's view never sways
                    g.renderer.curve.finish.woozy = None;
                }
                // its Texture Pack Memory: a pack's budget from the next
                // texture made (`render::packmem`)
                render::set_pack_memory(u64::from(crate::settings::client().pack_memory));
                let size = (g.config.width, g.config.height);
                let f = match &rig {
                    // two eyes: into textures of their own, laid over the target
                    Some(_) => render::scale::Targets { color: target.clone(), depth: g.depth.clone(), size, k: 1 },
                    None => g.renderer.scale.targets(&g.device, &target, &g.depth, size),
                };
                // the ground fog a PS2 frame keeps reads the frame: a target
                // that cannot be copied (a page's canvas) draws the scene in
                // the curve's texture (`render::fog16`)
                // (and Advanced Weather's ground: the storm set first; its
                // passes made under the loading screen)
                if crate::tempest::on() && g.renderer.tempest.programs {
                    g.renderer.warm_tempest(&g.device, &g.queue);
                    say_refusals(&mut g.renderer);
                }
                // refused, not compiled yet, or drawn for two eyes, which its
                // passes are not made for: the game's own weather
                crate::tempest::set_refused(g.renderer.tempest_refused() || !g.renderer.tempest.programs || rig.is_some());
                storm_to(&mut g.renderer, self.weather.as_mut().filter(|_| loading.is_none()), &view);
                if loading.is_none() && rig.is_none() {
                    g.renderer.read_frame_through(&f.color);
                } else {
                    g.renderer.curve.set_through(false);
                }
                let scene = if rig.is_none() { g.renderer.curve.scene_target(&g.device, f.size) } else { None };
                let st = scene.as_ref().unwrap_or(&f.color);
                // the pipelines made of late written to the disk once they
                // stop being made (`render::pipecache`)
                render::pipecache::settle();
                // the options' Ambient Occlusion: its passes over the world's
                // opaque half (`render::ao`), not the loading screen's gears
                g.renderer.ao.set(if rig.is_none() { ambient_occlusion() } else { render::ao::Settings::OFF });
                if loading.is_none() {
                    g.renderer.ao.prepare(&g.device, &f);
                    g.renderer.note_frame(&f);
                }
                // Improved Water's opaque copy readied for this frame's scene
                // (`render::water`), and the zones' runs with water in them
                // recorded again where that, or the option, changed them
                if loading.is_none() {
                    g.renderer.prepare_water(&g.device, st, &f.depth);
                }
                // Advanced Weather's passes readied for it (`tempest`)
                if loading.is_none() && rig.is_none() {
                    g.renderer.prepare_tempest(&g.device, &g.queue, &f, st);
                }
                if let Some(s) = self.streamer.as_mut() {
                    s.rewater(&g.renderer, &g.device);
                }
                let refs: Vec<render::Draw> = match &loading {
                    Some((_, gears)) => gears.iter().map(|&m| render::Draw::Model(m)).collect(),
                    None => g
                        .models
                        .iter()
                        .map(render::Draw::Model)
                        .chain(self.streamer.iter().flat_map(|s| s.draws()))
                        .chain(self.flora.iter().flat_map(|f| f.draws()))
                        .chain(self.play.iter().flat_map(|p| p.models()).map(render::Draw::Model))
                        .chain(self.fx.iter().filter(|_| crate::settings::client().environment > 0).flat_map(|f| f.models()).map(render::Draw::Model))
                        .collect(),
                };
                let textures = render::library_textures(&self.lib);
                let world = WorldFrame { items: &refs, textures: &textures, sky: &self.sky_batches, batches: &self.batches, world: loading.is_none() };
                // under the loading screen no sky, volumes or particles
                let bb_view = bb_view.filter(|_| loading.is_none());
                // the panel's 2D layer, over the eyes: none with nothing on it
                let panel = g.on_panel && rig.is_some() && {
                    let up = self.play.as_ref().is_some_and(|p| p.map.open || p.map.mini.up);
                    up || g.renderer.ui.as_ref().is_some_and(|u| !u.quads.is_empty()) || g.renderer.text.as_ref().is_some_and(|t| !t.labels.is_empty())
                };
                if panel && g.panel.is_none() {
                    g.panel = Some(crate::vr::panel::Panel::new(&g.device, g.config.format));
                }
                let panel = g.panel.as_ref().filter(|_| panel);
                let flat_on_panel = |r: &Renderer, mut enc: wgpu::CommandEncoder| match panel {
                    Some(p) => {
                        p.clear(&mut enc);
                        let size = crate::vr::panel::SIZE;
                        render::ui::covering(|| draw_flat(r, self.play.as_ref(), &g.device, &g.queue, enc, &p.color, &p.depth, size, size))
                    }
                    None => enc,
                };
                if let Some((rig, targets)) = rig.as_ref().zip(self.headset.as_ref().and_then(|h| h.targets())) {
                    enc = draw_eyes(&mut g.renderer, &g.device, &g.queue, enc, &targets, rig, &view, bb_view.is_some(), &world, &standing);
                    enc = flat_on_panel(&g.renderer, enc);
                } else if let Some(rig) = &rig {
                    // each eye drawn on its own, then both into the frame
                    let half = ((g.config.width / 2).max(1), g.config.height.max(1));
                    let pair = match g.pair.take().filter(|p| p.size == half) {
                        Some(p) => p,
                        None => crate::vr::pair::Pair::new(&g.device, half, g.config.format),
                    };
                    let targets = [0, 1].map(|k| WorldTarget { color: &pair.color[k], depth: &pair.depth[k], size: half, format: g.config.format });
                    enc = draw_eyes(&mut g.renderer, &g.device, &g.queue, enc, &targets, rig, &view, bb_view.is_some(), &world, &standing);
                    enc = flat_on_panel(&g.renderer, enc);
                    if let Some(p) = panel {
                        for (k, eye) in rig.eyes.iter().enumerate() {
                            p.draw_over(&g.device, &mut enc, &pair.color[k], [0.0, 0.0, half.0 as f32, half.1 as f32], eye);
                        }
                    }
                    pair.lay(&mut enc, &f.color, f.size);
                    g.pair = Some(pair);
                } else {
                    let t = WorldTarget { color: st, depth: &f.depth, size: f.size, format: g.config.format };
                    let billboards = bb_view.map(|(view, proj)| crate::vr::eyes::Camera { view, proj, lens: proj });
                    draw_world(&mut g.renderer, &g.device, &g.queue, &mut enc, &t, loading.as_ref().map_or(&view, |l| &l.0), billboards, &world, true);
                    g.renderer.curve.apply(&g.queue, &mut enc, &f.color);
                }
                if rig.is_none() {
                    enc = draw_flat(&g.renderer, self.play.as_ref(), &g.device, &g.queue, enc, &f.color, &f.depth, size, f.size);
                }
                g.renderer.scale.resolve(&mut enc, &target);
                if let Some(h) = self.headset.as_mut().filter(|_| vr) {
                    let window = window.as_ref().map(|w| (w, size));
                    if rig.is_some() {
                        h.show_world(&g.device, &mut enc, window, panel, crate::settings::client().vr_fill);
                    } else {
                        h.show_picture(&g.device, &mut enc, window);
                    }
                }
                mark(&mut self.perf, 11);
                crate::freeze::doing("the frame's work given to the graphics card");
                let sent = render::pieces::submit(&g.queue, enc);
                // to the headset before the window, which may keep it waiting
                if let Some(h) = self.headset.as_mut() {
                    h.end();
                }
                if !self.shots.is_empty() {
                    let what = self.play.as_ref().map_or_else(|| "viewer".to_string(), |p| format!("play as {}", p.player.name));
                    shoot(&mut self.shots, g, self.clock.elapsed().as_millis() as i64, &what);
                }
                mark(&mut self.perf, 12);
                crate::freeze::doing("the frame shown");
                match frame {
                    Some(f) => g.queue.present(f),
                    None => {
                        if let Some(prev) = g.in_flight.replace(sent) {
                            crate::gpulost::poll(&g.device, wgpu::PollType::Wait { submission_index: Some(prev), timeout: None });
                        }
                    }
                }
                mark(&mut self.perf, 13);
                if let Some(p) = &mut self.perf {
                    p.drawn = g.renderer.drawn.get();
                    let (bytes, elapsed) = g.renderer.stand_in_uploads();
                    p.upload_peak.0 = p.upload_peak.0.max(bytes);
                    p.upload_peak.1 = p.upload_peak.1.max(elapsed.as_secs_f64());
                    let phases = p.frame_phases();
                    p.end(redraw_start);
                    self.stall.end(redraw_start, Instant::now(), phases, self.play.as_ref().is_some_and(|p| p.loading()), (bytes, elapsed), crate::freeze::longest());
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A/D Keys (petition 2909): Strafe, A and D are the left stick's
    /// sideways push; Turn, they are the right stick's (the turn in first
    /// person and the Follow camera, the swing round in the orbits) by the push
    /// that turns the view to the right (Live petition 7854), J and L's or its
    /// opposite, W and S left as they are; A with L held cancels as J with L
    /// does. The control: nothing held is still at rest either way.
    #[test]
    fn a_and_d_turn_when_chosen() {
        let held = |keys: &'static [&'static str]| move |k: &str| keys.contains(&k);
        let strafe = key_controls(held(&["w", "d"]), None);
        assert_eq!(strafe.axes(), [0.0, 0.0, 1.0, -1.0], "D strafes right, W forward");
        let on = Some(1.0);
        let turn = key_controls(held(&["w", "d"]), on);
        assert_eq!(turn.axes(), [1.0, 0.0, 0.0, -1.0], "D is L: the right stick right");
        assert_eq!(turn.axes(), key_controls(held(&["w", "l"]), None).axes());
        assert_eq!(key_controls(held(&["a"]), on).axes(), key_controls(held(&["j"]), on).axes(), "A is J");
        assert_eq!(key_controls(held(&["a", "l"]), on).axes(), [0.0; 4], "A against L");
        assert_eq!(key_controls(held(&["d", "l"]), on).axes()[0], 1.0, "both right: full, not past it");
        assert_eq!(key_controls(held(&[]), on).axes(), key_controls(held(&[]), None).axes());
        let orbits = Some(-1.0);
        assert_eq!(key_controls(held(&["w", "d"]), orbits).axes(), [-1.0, 0.0, 0.0, -1.0], "the orbits': D the other way");
        assert_eq!(key_controls(held(&["a"]), orbits).axes()[0], 1.0, "and A");
        assert_eq!(key_controls(held(&["l"]), orbits).axes(), key_controls(held(&["l"]), None).axes(), "L the stick's still");
        assert_eq!(key_controls(held(&["d", "j"]), orbits).axes()[0], -1.0, "D with J: full, not past it");
    }

    #[test]
    fn turn_key_release_with_a_changed_logical_key_stops_turning() {
        use crate::binds::{Binds, KeyEdge, Sent};
        use winit::keyboard::NativeKey;

        let binds = Binds::default();
        for logical_key in [Key::Character("d".into()), Key::Character("x".into()), Key::Unidentified(NativeKey::Unidentified)] {
            let mut names = std::collections::HashMap::new();
            let mut edge = KeyEdge::default();
            let mut dispatch = |event: KeyIn| {
                let down = event.state == ElementState::Pressed;
                let name = event.binding_name(&mut names, || {
                    let base = event.code.and_then(crate::binds::base_name);
                    binding_input_name(&event.logical_key, base, (false, false, false), false, false, &binds, false)
                });
                let Some(name) = name else {
                    return event;
                };
                let Some(Sent::Key(to)) = edge.key(&name, down, event.repeat, false, &binds) else {
                    panic!("D must be passed to keyboard dispatch");
                };
                event.bound(&name, &to, false)
            };
            let down = dispatch(KeyIn { code: Some(KeyCode::KeyD), ..KeyIn::named("d", true) });
            let mut held = held_name(&down.logical_key).into_iter().collect::<std::collections::HashSet<_>>();
            assert_eq!(key_controls(|key| held.contains(key), Some(1.0)).orbit, 1.0);

            let repeat = dispatch(KeyIn { logical_key: Key::Character("x".into()), repeat: true, code: Some(KeyCode::KeyD), ..KeyIn::named("d", true) });
            assert_eq!(held_name(&repeat.logical_key).as_deref(), Some("d"));

            let up = dispatch(KeyIn { logical_key, code: Some(KeyCode::KeyD), ..KeyIn::named("d", false) });
            if let Some(name) = held_name(&up.logical_key) {
                held.remove(&name);
            }
            assert_eq!(key_controls(|key| held.contains(key), Some(1.0)).orbit, 0.0);
            assert!(names.is_empty());
        }
    }

    /// The keys a system's input method and its events bring to an open box,
    /// as the window's events give them (`handle_window_event`): Japanese,
    /// with the Enter that takes the text a `Process` key, then Korean, whose
    /// syllable is finished by the next key, then Enter for the line. Each
    /// text goes in once and only the last Enter reaches the box; with no box
    /// up (the control) nothing is typed or shown.
    #[test]
    fn an_input_methods_text_goes_in_once_and_its_keys_do_not() {
        use winit::event::Ime;
        // (a key the dispatch matches is told by its name here, `binds`' test)
        use winit::keyboard::NamedKey as Named;
        enum In {
            Ime(Ime),
            Key(Key),
        }
        let preedit = |s: &str| In::Ime(Ime::Preedit(s.into(), Some((s.len(), s.len()))));
        let key = |n| In::Key(Key::Named(n));
        let script = || {
            vec![
                key(Named::Process),
                preedit("\u{306b}"),
                key(NamedKey::Backspace),
                preedit("\u{306b}\u{307b}\u{3093}"),
                key(NamedKey::ArrowLeft),
                key(NamedKey::Escape),
                preedit("\u{65e5}\u{672c}"),
                key(NamedKey::Enter),
                preedit(""),
                In::Ime(Ime::Commit("\u{65e5}\u{672c}".into())),
                In::Ime(Ime::Disabled),
                preedit("\u{d558}"),
                preedit("\u{d55c}"),
                In::Ime(Ime::Preedit(String::new(), None)),
                In::Ime(Ime::Commit("\u{d55c}".into())),
                key(NamedKey::Enter),
            ]
        };
        let run = |up: bool| {
            let mut got = Vec::new();
            for e in script() {
                match e {
                    In::Ime(e) => {
                        let k = ime_text(&e, up);
                        assert!(up || !crate::ime::composing());
                        got.extend(k.map(|k| k.text.unwrap().to_string()));
                    }
                    // `handle_window_event`'s own test
                    In::Key(_) if crate::ime::composing() => {}
                    In::Key(k) => got.push(format!("{k:?}")),
                }
            }
            got
        };
        assert_eq!(run(true), ["Named(Process)", "\u{65e5}\u{672c}", "\u{d55c}", "Named(Enter)"]);
        assert_eq!(run(false).iter().filter(|s| !s.starts_with("Named")).count(), 0);
        // a method turned off half way leaves nothing shown
        assert!(ime_text(&Ime::Preedit("\u{d558}".into(), None), true).is_none() && crate::ime::composing());
        assert!(ime_text(&Ime::Disabled, true).is_none() && !crate::ime::composing());
    }

    /// A Russian layout walks by where its keys are; a key the player bound,
    /// a Latin or marked one, and one with no place are as they were (the
    /// controls), and so is every key of an English layout.
    #[test]
    fn a_layout_without_latin_letters_plays_by_place() {
        let at = |c: &str, code: Option<KeyCode>| KeyIn { logical_key: Key::Character(c.into()), code, text: Some(c.into()), ..KeyIn::named("w", true) };
        let name = |k: KeyIn, bound: &str| crate::binds::name_of(&k.by_place(|n| n == bound).logical_key).unwrap();
        assert_eq!(name(at("\u{446}", Some(KeyCode::KeyW)), ""), "w");
        assert_eq!(name(at("\u{426}", Some(KeyCode::KeyW)), ""), "w");
        assert_eq!(name(at("\u{131}", Some(KeyCode::KeyI)), ""), "i");
        assert_eq!(name(at("\u{446}", Some(KeyCode::KeyW)), "\u{446}"), "\u{446}");
        assert_eq!(name(at("\u{446}", None), ""), "\u{446}");
        for (c, code) in [("z", KeyCode::KeyW), ("\u{e9}", KeyCode::Digit2), ("w", KeyCode::KeyW), ("1", KeyCode::Digit1)] {
            let k = at(c, Some(code));
            assert_eq!(k.clone().by_place(|_| false), k);
        }
    }

    #[test]
    fn a_held_key_keeps_its_binding_while_an_edit_box_receives_its_text() {
        let mut names = std::collections::HashMap::new();
        let arrow = KeyIn { code: Some(KeyCode::ArrowRight), ..KeyIn::named("right", true) };
        assert_eq!(arrow.binding_name(&mut names, || Some("right".into())).as_deref(), Some("right"));
        let up = KeyIn {
            code: arrow.code,
            logical_key: Key::Unidentified(winit::keyboard::NativeKey::Unidentified),
            ..KeyIn::named("right", false)
        };
        assert_eq!(up.binding_name(&mut names, || unreachable!()).as_deref(), Some("right"));
        assert!(names.is_empty());

        let typed = KeyIn {
            logical_key: Key::Character("!".into()),
            code: Some(KeyCode::Digit1),
            repeat: true,
            text: Some("!".into()),
            ..KeyIn::named("1", true)
        };
        assert_eq!(typed.clone().bound("1", "1", true), typed);
    }

    /// Enter in an edit box is 13 (a new line in a box of lines), with Shift
    /// 4, done (petition 1626).
    #[test]
    fn shift_enter_is_the_games_done() {
        assert_eq!(enter_key(false), 13);
        assert_eq!(enter_key(true), 4);
    }

    /// The five seconds count only frames drawn in the world one after
    /// another: a pause (the pregame, a hidden window) starts them again.
    /// The control: without the pause marked, every frame counts.
    #[test]
    fn a_pause_starts_the_frames_again() {
        let t0 = Instant::now();
        let ms = |k: u64| t0 + std::time::Duration::from_millis(k);
        let frames = |away: bool| {
            let mut p = Perf::new(false);
            for k in 0..3 {
                p.begin();
                p.end(ms(k * 33));
            }
            if away {
                p.away();
            }
            p.begin();
            p.end(ms(2000));
            p.begin();
            p.end(ms(2033));
            p.frames
        };
        assert_eq!(frames(true), 2);
        assert_eq!(frames(false), 5, "the control: every frame counted");
    }

    /// A mercenary's windows on the keyboard (petition 2342): the arrows are
    /// the d-pad's codes in both (the spell book scrolled with the pad
    /// alone before), Enter and E ✕, Escape and Backspace △; Page Up and
    /// Down the spell book's description lines, nothing in the inventory.
    /// The bestiary's pages turn on the keyboard's arrows (Live petition 6008: they
    /// went to the walk, so only the d-pad or a click turned one), and Escape closes it:
    /// each key the window turns or closes by, and nothing else.
    #[test]
    fn the_bestiary_turns_its_pages_on_the_keyboard() {
        use crate::bestiary::{BestiaryUp, BestiaryWnd, read};
        let page = read(&{
            let mut b = vec![1u8];
            for v in [0u16, 3, 1] {
                b.extend(v.to_le_bytes());
            }
            b.push(0);
            b
        })
        .unwrap();
        let mut w = BestiaryWnd::default();
        let mut cues = Vec::new();
        let mut press = |key: Key| bestiary_key_of(&key).and_then(|k| w.key(k, true, Some(&page), &mut cues));
        assert!(matches!(press(Key::Named(NamedKey::ArrowRight)), Some(BestiaryUp::Page(1))), "the right arrow turns on");
        assert!(press(Key::Named(NamedKey::ArrowLeft)).is_none(), "the left arrow on page 1: none back");
        assert!(matches!(press(Key::Named(NamedKey::Escape)), Some(BestiaryUp::Close)), "Escape closes it");
        assert!(matches!(press(Key::Named(NamedKey::Backspace)), Some(BestiaryUp::Close)), "Backspace closes it");
        assert_eq!(bestiary_key_of(&Key::Character("w".into())), None, "no other key");
        assert_eq!(bestiary_key_of(&Key::Named(NamedKey::ArrowUp)), None, "nor up");
    }

    #[test]
    fn a_mercs_windows_take_the_arrows() {
        for mode in [61, 62] {
            let k = |key: Key| merc_key_of(&key, mode);
            assert_eq!(
                [k(Key::Named(NamedKey::ArrowUp)), k(Key::Named(NamedKey::ArrowDown)), k(Key::Named(NamedKey::ArrowLeft)), k(Key::Named(NamedKey::ArrowRight))],
                [Some(138), Some(139), Some(136), Some(137)],
                "mode {mode}"
            );
            assert_eq!((k(Key::Named(NamedKey::Enter)), k(Key::Character("E".into()))), (Some(134), Some(134)));
            assert_eq!((k(Key::Named(NamedKey::Escape)), k(Key::Named(NamedKey::Backspace))), (Some(27), Some(27)));
        }
        assert_eq!(merc_key_of(&Key::Named(NamedKey::PageDown), 62), Some(143));
        assert_eq!(merc_key_of(&Key::Named(NamedKey::PageDown), 61), None);
        // Z is L2 in the spell window: its Sets
        assert_eq!(merc_key_of(&Key::Character("z".into()), 62), Some(141));
        assert_eq!(merc_key_of(&Key::Character("Z".into()), 61), None);
    }

    /// The corpse, merchant and trade windows' keys: the attack's key (G,
    /// and Space as G, `binds::KeyEdge::space_attacks`) is ✕ in the corpse's
    /// window (mode 1), the key that opened it (the attack: ✕ on the pad,
    /// whose ✕ takes the row there), and the game's 32 in the merchant's and
    /// the trade's (a trade's chat line, as R3); the rest the same in all
    /// four: Enter and E ✕, Escape and Backspace △ (27), Q □ (113), the
    /// arrows the d-pad. The controls: the attack's key was 32 in all four
    /// before 2026-10-29; Space itself (the jump's, a moved key's or a
    /// button's on its row) is nothing in a window.
    #[test]
    fn the_attacks_key_is_cross_in_the_corpses_window_alone() {
        for g in [Key::Character("g".into()), Key::Character("G".into())] {
            assert_eq!(npcw_key_of(&g, 1), Some(134));
            for mode in [10, 15, 16] {
                assert_eq!(npcw_key_of(&g, mode), Some(32), "mode {mode}: the game's 32");
            }
        }
        // Space as the edge hands it over where it makes no jump: G
        let mut edge = crate::binds::KeyEdge::default();
        edge.space_attacks = true;
        let sent = edge.key("space", true, false, false, &crate::binds::Binds::default());
        assert_eq!(sent, Some(crate::binds::Sent::Key("g".into())));
        for mode in [1, 10, 15, 16] {
            assert_eq!(npcw_key_of(&Key::Named(NamedKey::Space), mode), None, "mode {mode}: Space itself");
        }
        for mode in [1, 10, 15, 16] {
            let k = |key: Key| npcw_key_of(&key, mode);
            assert_eq!((k(Key::Named(NamedKey::Enter)), k(Key::Character("e".into())), k(Key::Character("E".into()))), (Some(134), Some(134), Some(134)));
            assert_eq!((k(Key::Named(NamedKey::Escape)), k(Key::Named(NamedKey::Backspace))), (Some(27), Some(27)));
            assert_eq!(k(Key::Character("q".into())), Some(113));
            let arrows = [NamedKey::ArrowUp, NamedKey::ArrowDown, NamedKey::ArrowLeft, NamedKey::ArrowRight].map(|a| k(Key::Named(a)));
            assert_eq!(arrows, [Some(138), Some(139), Some(136), Some(137)]);
            assert_eq!(k(Key::Character("w".into())), None);
        }
    }

    /// The trade's and the wager's own window: the keys that open the chat
    /// line in play open its chat line, begun as there (Enter empty, `/`, T
    /// `/tell `, R `/reply ` with a tell to answer). The controls: R with no
    /// tell to answer, E (✕), Q (the accept), G and the arrows stay the
    /// window's.
    #[test]
    fn the_chat_keys_open_a_trades_chat_line() {
        let k = |key: Key, replies: bool| window_chat_key(&key, replies);
        assert_eq!(k(Key::Named(NamedKey::Enter), false), Some(""));
        assert_eq!(k(Key::Character("/".into()), false), Some("/"));
        assert_eq!((k(Key::Character("t".into()), false), k(Key::Character("T".into()), false)), (Some("/tell "), Some("/tell ")));
        assert_eq!(k(Key::Character("r".into()), true), Some("/reply "));
        assert_eq!(k(Key::Character("r".into()), false), None, "no tell to answer");
        for c in ["e", "q", "g", "w"] {
            assert_eq!(k(Key::Character(c.into()), true), None, "{c}: the window's");
        }
        assert_eq!(k(Key::Named(NamedKey::ArrowUp), true), None);
        assert_eq!(k(Key::Named(NamedKey::Escape), true), None);
    }

    /// VSync's present mode: on, Fifo whatever is offered; off, Immediate,
    /// else Mailbox, else Fifo (every surface has it). The control: the
    /// `AutoVsync` the client asked for before, which wgpu takes as
    /// FifoRelaxed where offered (RADV, NVIDIA) and that tears a late frame.
    #[test]
    fn vsync_picks_the_present_mode() {
        use wgpu::PresentMode::{Fifo, FifoRelaxed, Immediate, Mailbox};
        let all = [Fifo, FifoRelaxed, Immediate, Mailbox];
        assert_eq!(present_mode(&all, true), Fifo);
        assert_eq!(present_mode(&[FifoRelaxed, Fifo], true), Fifo);
        assert_eq!(present_mode(&all, false), Immediate);
        assert_eq!(present_mode(&[Fifo, Mailbox], false), Mailbox, "no Immediate (a Mac's Metal can lack it)");
        assert_eq!(present_mode(&[Fifo, FifoRelaxed], false), Fifo);
        assert_eq!(present_mode(&[], false), Fifo);
        assert_ne!(present_mode(&all, true), FifoRelaxed, "the control: AutoVsync's pick where FifoRelaxed is offered");
    }

    /// The model viewer after F9: a listed model is the 2002 disc's record of
    /// its DictID (the human: 2,882 vertices there, 3,644 on Frontiers'); the
    /// control, Frontiers' view, Frontiers' record.
    #[test]
    fn a_listed_model_follows_the_art() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let frontiers = root.join("run/eqoa.iso");
        let y2002 = std::env::var_os("EQOA_2002_ISO").map(std::path::PathBuf::from).or_else(|| {
            std::fs::read_dir(root.join("../decomp-builds/discs/eqoa-usa")).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x.to_ascii_lowercase() == "iso"))
        });
        let (true, Some(y2002)) = (frontiers.exists(), y2002) else {
            eprintln!("SKIP: no Frontiers disc or no 2002 disc (set EQOA_2002_ISO)");
            return;
        };
        let mut lib = Library::new();
        let f = lib.add("CHAR.ESF", esf::Container::open(iso::Iso::open(&frontiers).unwrap().read("CHAR.ESF").unwrap()).unwrap());
        let list = crate::scene::list_models(&lib, f);
        lib.stand_in(f, esf::Container::open(iso::Iso::open(&y2002).unwrap().read("CHAR.ESF").unwrap()).unwrap());
        let index = list.iter().position(|(id, _)| *id == HUMAN).unwrap();
        let src = Source::Models { list, index, tint: None };
        let verts = |lib: &Library| src.scene(lib).parts.iter().map(|(m, _)| m.pos.len()).sum::<usize>();
        assert_eq!(verts(&lib), 3644, "Frontiers' human");
        lib.set_view(esf::Era::Y2002);
        assert_eq!(verts(&lib), 2882, "the 2002 disc's human");
    }
}

/// Whether Sun Shadows and Light Shadows are left off on this device: Apple's
/// WebGPU (a page on an iPhone or iPad, whose browsers are all WebKit's, its
/// adapter named "apple"), where the first frame in the world stopped with
/// "setPipeline: validation failed" (Heirloom 3707-3711) until the pipeline
/// WebKit refuses is found. Anything else: as the options say.
pub(crate) fn shadows_refused(backend: render::wgpu::Backend, name: &str) -> bool {
    backend == render::wgpu::Backend::BrowserWebGpu && name.trim().to_ascii_lowercase() == "apple"
}

/// The programs the world's lighting and water take as the options are now,
/// as the world's frame works it out (`redraw`), for the screens before it to
/// have them compiled.
fn programs_wanted(r: &Renderer, device: &render::wgpu::Device) -> render::ahead::Want {
    let c = crate::settings::client();
    let i = render::device_info(device);
    let apple = shadows_refused(i.backend, &i.name);
    let (sun, points, vr) = (c.sun_shadows && !apple, c.light_shadows && !apple, crate::vr::on());
    let traced = crate::vr::traces(c.ray_tracing, sun || points, r.ray_traceable()) && !apple && r.ray_traceable();
    render::ahead::Want { lit: c.dynamic_lighting, sun, points, traced, gi: traced_gi().filter(|_| traced && !vr), reflect: traced_reflect() && traced && !vr, water: c.improved_water && !vr, storm: crate::tempest::asked() && !vr }
}

/// Whether the player was told `shadows_refused` (once a run).
static APPLE_SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Whether this run has made a device that traces rays in place of one
/// made without (Ray Tracing turned on, `gpulost::planned`): once a run.
static RT_REMADE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The same for Traced Light (a device that gives a ray's hit's vertices
/// back, `render::rt::gi_supported`): once a run.
static GI_REMADE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Traced Reflections as the options have it, for a device made now: on
/// with Ray Tracing and Improved Water, which it needs.
pub(crate) fn traced_reflect() -> bool {
    let c = crate::settings::client();
    c.traced_reflections && c.ray_tracing && c.improved_water
}

/// Ray Tracing's look at this machine's Vulkan, the game's device on `api`
/// (`gpustart::try_now`): the window's marker names the try before Vulkan's
/// instance is made (`gpustart::Retry`), so a driver that dies here is the
/// next start's fallback; the faster of Vulkan's adapters (as the window's
/// first device asks) found tracing or not (`gpustart::found`). Vulkan's
/// instance and the try where it traces, for the device to be made on
/// (`recover`); else nothing, the marker taken away.
#[cfg(not(target_arch = "wasm32"))]
fn look_at_vulkan(display: &winit::event_loop::OwnedDisplayHandle, api: wgpu::Backend) -> Option<(wgpu::Instance, crate::gpustart::Retry)> {
    let looked = Instant::now();
    crate::say(&format!("graphics: Ray Tracing on, this device ({api:?}) cannot trace: looking at Vulkan"));
    let retry = crate::gpustart::Retry::begin();
    let mut desc = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display.clone()));
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc);
    let power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference, ..Default::default() })).ok();
    let traces = adapter.as_ref().is_some_and(render::rt::supported);
    crate::gpustart::found(traces, adapter.as_ref().is_some_and(render::rt::gi_adapter));
    let name = adapter.as_ref().map(|a| a.get_info().name).unwrap_or_else(|| "no adapter".to_string());
    if traces {
        crate::say(&format!("graphics: Vulkan's {name} traces rays: the device is made again on Vulkan ({:.0?} to look)", looked.elapsed()));
        Some((instance, retry))
    } else {
        crate::say(&format!("graphics: Vulkan here ({name}) cannot trace rays: Ray Tracing stays off ({:.0?} to look)", looked.elapsed()));
        retry.abandon();
        None
    }
}

/// Traced Light as the options have it (`settings::ClientOptions::
/// traced_light`, its Bounce Light's dark places `dark_places`), for a
/// device made now; `None` off (or without Ray Tracing, which it needs).
pub(crate) fn traced_gi() -> Option<render::rt::Gi> {
    let c = crate::settings::client();
    let mode = match c.traced_light {
        1 => render::rt::GiMode::Sky,
        2 => render::rt::GiMode::Bounce,
        _ => return None,
    };
    let dark = if c.dark_places == 1 { render::rt::Dark::Torches } else { render::rt::Dark::Fill };
    c.ray_tracing.then(|| render::rt::Gi::with(mode).dark(dark))
}

/// Dark Places' name in the log (`render::rt::Dark`).
fn dark_name(d: Option<render::rt::Dark>) -> &'static str {
    match d {
        Some(render::rt::Dark::Fill) => "Painted Fill",
        Some(render::rt::Dark::Torches) => "Torches Only",
        None => "neither",
    }
}

#[cfg(test)]
mod apple_shadow_tests {
    use super::shadows_refused;

    /// Heirloom 3707-3711: a page on Apple's WebGPU draws no Sun or Light
    /// Shadows; the controls: Apple's GPU natively (Metal) and another page's
    /// WebGPU (Windows, Android) keep them as the options say.
    #[test]
    fn shadows_are_left_off_on_apples_webgpu_alone() {
        assert!(shadows_refused(render::wgpu::Backend::BrowserWebGpu, "apple"));
        assert!(!shadows_refused(render::wgpu::Backend::Metal, "Apple M2"), "a Mac's native client");
        assert!(!shadows_refused(render::wgpu::Backend::BrowserWebGpu, "nvidia"), "Chrome on Windows");
        assert!(!shadows_refused(render::wgpu::Backend::Gl, "apple"), "a page's WebGL2");
    }
}

#[cfg(test)]
mod vr_hands_tests {
    use super::*;
    use crate::vr::hands::{Hand, Hands, Main, Place, Pull};

    /// The pointer's own mouse events leave the headset's frame begun: none
    /// goes through `window_event`, which ends it (`headset`'s
    /// `the_pointed_at_panel_is_shown_every_frame`, for what comes of that).
    /// The control: the three are there, and it does end it.
    #[test]
    fn the_pointers_events_leave_the_headsets_frame() {
        let src = include_str!("viewer.rs");
        let part = |from: &str, to: &str| {
            let at = src.find(from).unwrap();
            &src[at..at + src[at..].find(to).unwrap()]
        };
        let hands = part("    fn vr_hands(&mut self", "    fn sticks(&mut self");
        assert_eq!(hands.matches("self.handle_window_event(").count(), 3);
        assert_eq!(hands.matches("self.window_event(").count(), 0);
        assert!(part("    fn window_event(&mut self", "impl App {").contains("h.end();"), "the control");
    }

    /// Where the pointer is the game's: in a world with no mouse on the
    /// update's notice alone, a press begun there held off it too. The
    /// control: with a mouse, on all of the game's and with any press held.
    #[test]
    fn with_no_mouse_the_pointer_has_the_notice_alone() {
        for pull in [None, Some(Hold::Done), Some(Hold::Hud)] {
            assert!(vr_takes(true, pull, true, false) && !vr_takes(true, pull, false, true), "{pull:?}");
            assert!(vr_takes(false, pull, true, false) && vr_takes(false, pull, false, true), "the control, {pull:?}");
        }
        assert!(vr_takes(true, Some(Hold::Host), false, false));
        assert_eq!([None, Some(Hold::Done), Some(Hold::Hud)].map(|p| vr_takes(false, p, false, false)), [false, false, true], "the control");
    }

    /// Before the ring a piece of the HUD goes whole, and the rest stays.
    #[test]
    fn the_hud_makes_room_for_the_ring() {
        let quad = |x: f32, y: f32| render::ui::Quad { tex: 0, blend: 3, pos: [[x, y], [x + 4.0, y], [x + 4.0, y + 4.0], [x, y + 4.0]], uv: [[0.0; 2]; 4], color: [1.0; 4], clip: None };
        let mut q = [quad(100.0, 100.0), quad(180.0, 100.0), quad(300.0, 100.0), quad(100.0, 300.0)];
        clear_before(&mut q, &[[90.0, 90.0, 200.0, 120.0], [290.0, 90.0, 320.0, 120.0]], ([100.0, 100.0], 30.0));
        let there = q.map(|q| q.pos[0] != q.pos[2]);
        assert_eq!(there, [false, false, true, true], "in the circle; its piece's far end; another piece; no piece");
    }

    /// A creature behind a wall is not lit up. The controls: one before it,
    /// its own body (a big one's front is far before its middle), and nothing
    /// solid at all.
    #[test]
    fn a_wall_hides_a_creature() {
        assert!(vr_hidden(20.0, 2.5, Some(8.0)));
        assert!(!vr_hidden(20.0, 2.5, Some(19.2)) && !vr_hidden(20.0, 14.0, Some(8.0)), "the controls: itself");
        assert!(!vr_hidden(20.0, 2.5, Some(40.0)) && !vr_hidden(20.0, 2.5, None), "the controls");
    }

    /// Walking with the trigger held as the headset goes, or as Motion
    /// Controllers is turned off: the next frame the pad's port has nothing,
    /// nothing is pointed at, and the press is taken, once; then there is
    /// nothing to do. The control: with both still there, all of it holds.
    #[test]
    fn nothing_stays_held_when_the_controllers_go() {
        let walking = Hand { stick: [0.0, 1.0], ..Default::default() };
        let pointing = Hand { aim: Some((glam::Vec3::ZERO, glam::Quat::IDENTITY)), trigger: 1.0, ..Default::default() };
        let there = Hands { live: true, hand: [walking, pointing] };
        // what comes of a frame after some with everything held
        let after = |seen: Option<Hands>, main: Main| {
            let mut h = VrHands::default();
            for now in 0..3 {
                let (hands, _) = h.given(Some((there, None))).unwrap();
                let out = h.take(now, &hands, Main::Right, Place::Play);
                assert_eq!(out.pull, (now == 0).then_some(Pull::Pulled));
                h.pull = Some(Hold::Hud);
            }
            let (hands, board) = h.given(seen.map(|s| (s, None))).expect("something is held");
            assert_eq!(board, None);
            let out = h.take(3, &hands, main, Place::Play);
            if out.pull == Some(Pull::Taken) {
                h.pull = None;
            }
            (h.report, (h.live, h.there), h.aim.is_some(), out.pull)
        };
        let nothing = |there| (crate::input::Report::default(), (false, there), false, Some(Pull::Taken));
        assert_eq!(after(None, Main::Right), nothing(false), "the headset gone");
        assert_eq!(after(Some(there), Main::Off), nothing(false), "the row turned off");
        assert_eq!(after(Some(Hands::default()), Main::Right), nothing(true), "the headset's own menu: still plugged in");
        let (report, live, aim, pull) = after(Some(there), Main::Right);
        assert_eq!((report.sticks, live, aim, pull), ([0.0, 0.0, 0.0, -1.0], (true, true), true, None), "the control");
        // the headset gone while its menu was up, and then nothing to do
        let mut h = VrHands::default();
        h.take(0, &there, Main::Right, Place::Play);
        h.take(1, &Hands::default(), Main::Right, Place::Play);
        assert!(h.there);
        let (hands, _) = h.given(None).expect("still plugged in");
        h.take(2, &hands, Main::Right, Place::Play);
        assert!(!h.there && h.given(None).is_none());
    }
}
