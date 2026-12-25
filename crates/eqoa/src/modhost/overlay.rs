//! Lazy native app adapter for addon management and physical-pixel rendering.
//!
//! Planned adapter: Dormant -> managed Active. Active drops Manager before shared renderer/platform/Context. It lazily
//! attaches to the existing Gfx window/device; missing/empty root without an open
//! request creates no Context, platform, backend, pass or VM. Discovery is cached,
//! not performed every frame; explicit Rescan remains a manager command.
//!
//! Actual event routing forwards platform events first, then delegates physical
//! press ownership to capture.rs. Lifecycle events are never consumed. Mode/error
//! transitions preserve ownership until release; only focus loss clears it.
//!
//! The shared managed render helper below is intended for production AND headless
//! adapter tests: physical target metrics, one Context frame, control commands,
//! intentional settings body, backend pass and unconditional after_render boundary.

use crate::modhost::ui::press::{Button, Capture, Owner};
use crate::modhost::vm::discovery::Discovery;
use crate::modhost::vm::host::Snapshot;
use crate::modhost::manager::{Command, Manager};
use crate::modhost::vm::storage::Storage;
use dear_imgui_rs::{Context, Ui};
use dear_imgui_wgpu::{FramebufferExtent, WgpuInitInfo, WgpuRenderer};
use dear_imgui_winit::{HiDpiMode, WinitPlatform};
use render::wgpu;
use std::{cell::RefCell, path::PathBuf, rc::Rc};
use winit::{
    event::{ElementState, WindowEvent},
    keyboard::{Key, NamedKey},
    window::Window,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::modhost) struct Paths {
    mods: PathBuf,
    config: Option<PathBuf>,
}
impl Paths {
    pub fn select(
        default_mods: PathBuf,
        fixture_mods: Option<PathBuf>,
        config: Option<PathBuf>,
    ) -> Self {
        Self {
            mods: fixture_mods.unwrap_or(default_mods),
            config,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::modhost) enum Launch {
    Dormant,
    Managed,
}

pub(crate) struct Runtime {
    default_server: String,
    profile_probe: Option<(String, crate::modhost::profiles::CharacterSnapshot)>,
    paths: Paths,
    discovery: Discovery,
    initial_enabled: bool,
    graphics: Option<Graphics>,
    capture: Capture,
    open: bool,
    settings: Option<String>,
    error: Option<String>,
    want_mouse: bool,
    stopped: bool,
}
enum Graphics {
    Managed(Box<Active>),
}
struct Active {
    // Manager and Lua-held resource references must drop before Context.
    manager: Manager,
    renderer: Rc<RefCell<WgpuRenderer>>,
    platform: WinitPlatform,
    context: Context,
}

/// Whether this key event should reach ImGui's input queue before the next
/// frame. Seed the decision from the last completed frame's capture state; the
/// winit backend queues events without changing that state synchronously.
fn forward_key_to_imgui(
    context: &Context,
    code: Option<u8>,
    pressed: bool,
    plain_play: bool,
) -> bool {
    crate::modhost::ui::input::forwards_key_to_imgui(
        context.io().want_capture_keyboard(),
        code,
        pressed,
        plain_play,
    )
}

// Winit does not expose a KeyEvent constructor. Queue the script's logical key
// and text in the same ImGui IO used by the native platform adapter.
pub(in crate::modhost) fn queue_scripted_key(context: &mut Context, key: &Key, text: Option<&str>, down: bool) {
    use NamedKey as N;
    use dear_imgui_rs::Key as I;
    let imgui_key = match key {
        Key::Named(name) => Some(match name {
            N::Tab => I::Tab,
            N::Enter => I::Enter,
            N::Escape => I::Escape,
            N::Backspace => I::Backspace,
            N::Space => I::Space,
            N::ArrowLeft => I::LeftArrow,
            N::ArrowRight => I::RightArrow,
            N::ArrowUp => I::UpArrow,
            N::ArrowDown => I::DownArrow,
            N::PageUp => I::PageUp,
            N::PageDown => I::PageDown,
            N::Home => I::Home,
            N::End => I::End,
            N::Insert => I::Insert,
            N::Delete => I::Delete,
            N::F1 => I::F1,
            N::F2 => I::F2,
            N::F3 => I::F3,
            N::F4 => I::F4,
            N::F5 => I::F5,
            N::F6 => I::F6,
            N::F7 => I::F7,
            N::F8 => I::F8,
            N::F9 => I::F9,
            N::F10 => I::F10,
            N::F11 => I::F11,
            N::F12 => I::F12,
            _ => I::None,
        }),
        Key::Character(s) => {
            const ASCII: &str = "abcdefghijklmnopqrstuvwxyz0123456789'-,./;=[\\]`";
            const KEYS: [I; 47] = [
                I::A,
                I::B,
                I::C,
                I::D,
                I::E,
                I::F,
                I::G,
                I::H,
                I::I,
                I::J,
                I::K,
                I::L,
                I::M,
                I::N,
                I::O,
                I::P,
                I::Q,
                I::R,
                I::S,
                I::T,
                I::U,
                I::V,
                I::W,
                I::X,
                I::Y,
                I::Z,
                I::Key0,
                I::Key1,
                I::Key2,
                I::Key3,
                I::Key4,
                I::Key5,
                I::Key6,
                I::Key7,
                I::Key8,
                I::Key9,
                I::Apostrophe,
                I::Minus,
                I::Comma,
                I::Period,
                I::Slash,
                I::Semicolon,
                I::Equal,
                I::LeftBracket,
                I::Backslash,
                I::RightBracket,
                I::GraveAccent,
            ];
            s.chars()
                .next()
                .and_then(|ch| ASCII.find(ch.to_ascii_lowercase()))
                .map(|i| KEYS[i])
        }
        _ => None,
    };
    let io = context.io_mut();
    if down && let Some(text) = text {
        for ch in text.chars().filter(|&ch| ch != '\u{7f}') {
            io.add_input_character(ch);
        }
    }
    if let Some(key) = imgui_key.filter(|&key| key != I::None) {
        io.add_key_event(key, down);
    }
}

struct KeyRoute<'a> {
    button: Button,
    logical: &'a Key,
    down: bool,
    repeat: bool,
    synthetic: bool,
    /// the key's own name by its place on the keyboard, where known
    base: Option<&'static str>,
}

impl Runtime {
    pub fn from_env() -> Self {
        let _ = crate::modhost::api::core::time();
        crate::modhost::vm::folder::create();
        crate::modhost::controls::register_manager_row();
        let mut runtime = Self::new(Paths::select(
            crate::modhost::vm::folder::mods_dir(),
            None,
            std::env::var_os("EQOA_CONFIG")
                .map(PathBuf::from)
                .or_else(crate::settings::config_dir),
        ));
        let mut args = std::env::args().skip(1);
        let play_server = if args.next().as_deref() == Some("play") {
            args.next()
        } else {
            None
        };
        runtime.default_server = play_server
            .or_else(crate::settings::server)
            .unwrap_or_else(|| "local".into());
        runtime
    }
    pub(in crate::modhost) fn new(paths: Paths) -> Self {
        if let Some(config) = &paths.config {
            if let Err(error) = crate::modhost::build_slots::migrate_config(config) {
                eprintln!("journal migration: {error}");
            }
        }
        crate::modhost::ui::hud_claims::publish(false);
        let discovery = crate::modhost::vm::discovery::discover(&paths.mods);
        let storage = Storage::new(paths.config.clone());
        let saved_profile = crate::modhost::profiles::Store::new(paths.config.clone())
            .read(crate::modhost::profiles::DEFAULT)
            .ok();
        let initial_enabled = discovery.addons.iter().any(|addon| {
            if let Some(profile) = &saved_profile {
                return Storage::key(addon)
                    .ok()
                    .is_some_and(|key| profile.enabled_for(addon, &key));
            }
            Storage::key(addon)
                .and_then(|key| storage.enabled(&key))
                .ok()
                .flatten()
                .unwrap_or(addon.initially_enabled)
        });
        Self {
            default_server: "local".into(),
            profile_probe: None,
            paths,
            discovery,
            initial_enabled,
            graphics: None,
            capture: Capture::default(),
            open: false,
            settings: None,
            error: None,
            want_mouse: false,
            stopped: false,
        }
    }
    pub(in crate::modhost) fn launch(&self, open_request: bool) -> Launch {
        if open_request || self.initial_enabled {
            Launch::Managed
        } else {
            Launch::Dormant
        }
    }
    pub fn discovery(&self) -> &Discovery {
        &self.discovery
    }
    pub fn request_open(&mut self) {
        self.open = true;
        self.error = None;
    }
    /// The manager key: open the window, or close it when it is open.
    pub(in crate::modhost) fn toggle_manager(&mut self) {
        if self.open {
            self.open = false;
        } else {
            self.request_open();
        }
    }
    pub(in crate::modhost) fn manager_open(&self) -> bool {
        self.open
    }
    /// What the frame does with the requests made since the last: the Options row's open, the
    /// manager key's toggle.
    pub(in crate::modhost) fn apply_requests(&mut self) {
        if crate::modhost::take_open_request() {
            self.request_open();
        }
        if crate::modhost::take_toggle_request() {
            self.toggle_manager();
        }
    }
    pub fn event(&mut self, window: &Window, event: &WindowEvent, plain_play: bool) -> bool {
        crate::modhost::ui::input::observe_modifiers(event);
        let pointer_capture = crate::modhost::ui::pointer::observe(
            event,
            (window.inner_size().width, window.inner_size().height),
        );
        let (mut keyboard, mut mouse) = (false, false);
        match self.graphics.as_mut() {
            Some(Graphics::Managed(active)) => {
                // Decide before forwarding: a key no addon owns must not move
                // ImGui's own focus. The platform only queues the event, so the
                // previous frame's capture state remains authoritative here.
                let forward = match event {
                    WindowEvent::KeyboardInput { event, .. } => forward_key_to_imgui(
                        &active.context,
                        crate::modhost::ui::input::winit_key_to_code(event),
                        event.state == ElementState::Pressed,
                        plain_play,
                    ),
                    _ => true,
                };
                if forward
                    && let Err(e) =
                        active
                            .platform
                            .handle_window_event(&mut active.context, window, event)
                {
                    self.error = Some(e.to_string());
                    crate::modhost::api::window_sessions::mods_stopped("ended");
                    crate::say(&format!("Mods: {e}"));
                }
                if self.error.is_none() {
                    keyboard = active.context.io().want_capture_keyboard();
                    mouse = active.context.io().want_capture_mouse();
                }
            }
            None => {}
        }
        self.want_mouse = mouse;
        if self.error.is_some() {
            self.pause_health();
        }
        if let WindowEvent::Focused(focused) = event {
            crate::modhost::ui::input::focus(*focused);
        }
        mouse |= pointer_capture;
        let consumed = match event {
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => self.route_key(
                KeyRoute {
                    button: Button::Key(event.physical_key),
                    logical: &event.logical_key,
                    down: event.state.is_pressed(),
                    repeat: event.repeat,
                    synthetic: *is_synthetic,
                    base: match event.physical_key {
                        winit::keyboard::PhysicalKey::Code(code) => crate::binds::base_name(code),
                        _ => None,
                    },
                },
                plain_play,
                keyboard,
            ),
            WindowEvent::MouseInput { state, button, .. } => match state {
                ElementState::Pressed => {
                    self.capture.press(Button::Mouse(*button), mouse) == Owner::Addon
                }
                ElementState::Released => {
                    self.capture.release(Button::Mouse(*button)) == Owner::Addon
                }
            },
            WindowEvent::CursorMoved { .. } => self.capture.motion(mouse),
            WindowEvent::MouseWheel { .. } => self.capture.wheel(mouse),
            WindowEvent::Ime(_) => self.capture.text(keyboard),
            WindowEvent::Focused(false) => {
                self.capture.focus_lost();
                self.want_mouse = false;
                false
            }
            WindowEvent::CursorLeft { .. } => {
                self.capture.cursor_left();
                false
            }
            _ => false,
        };
        if consumed {
            window.request_redraw();
        }
        consumed
    }

    pub(crate) fn scripted_key(
        &mut self,
        id: usize,
        logical: &Key,
        text: Option<&str>,
        state: ElementState,
        plain_play: bool,
    ) -> bool {
        self.scripted_key_based(id, logical, None, text, state, plain_play)
    }

    /// `scripted_key` with the key's own name by its place on the keyboard (`base`), as a
    /// window key carries it.
    pub(crate) fn scripted_key_based(
        &mut self,
        id: usize,
        logical: &Key,
        base: Option<&'static str>,
        text: Option<&str>,
        state: ElementState,
        plain_play: bool,
    ) -> bool {
        let down = state.is_pressed();
        let keyboard = match self.graphics.as_mut() {
            Some(Graphics::Managed(active)) => {
                let code = crate::modhost::ui::input::logical_key_to_code(logical);
                if forward_key_to_imgui(&active.context, code, down, plain_play) {
                    queue_scripted_key(&mut active.context, logical, text, down);
                }
                self.error.is_none() && active.context.io().want_capture_keyboard()
            }
            None => false,
        };
        self.route_key(
            KeyRoute {
                button: Button::ScriptedKey(id),
                logical,
                down,
                repeat: false,
                synthetic: false,
                base,
            },
            plain_play,
            keyboard,
        )
    }

    fn route_key(&mut self, event: KeyRoute<'_>, plain_play: bool, keyboard: bool) -> bool {
        // The player's own key press answers the question a mod's destroy or drop-quest put to them
        // (`confirm.rs`); a synthetic or repeated event never does
        if event.down && !event.repeat && !event.synthetic && crate::modhost::api::confirm::is_open() && crate::modhost::api::confirm::key(event.logical) {
            return true;
        }
        // the box that says two mods want one window: Escape closes it and nothing else happens
        if event.down && !event.repeat && !event.synthetic && self.error.is_none() && crate::modhost::api::window_conflict::key(event.logical) {
            return true;
        }
        // The manager key opens and closes the Mods & Addons window, with or without a mod.
        if crate::modhost::ui::input::manager_key_pressed(
            event.logical,
            event.base,
            event.down,
            event.repeat,
            event.synthetic,
            plain_play,
            keyboard,
        ) {
            crate::modhost::request_toggle();
        }
        // No mod runs, nothing is held by one, no editor has the keyboard and no binding (the
        // Mods & Addons row among them) is on a modifier combination that could own a press:
        // the key is the game's alone, and nothing here has any work for it.
        if self.capture.is_empty()
            && !crate::modhost::api::events::has_consumers()
            && !crate::modhost::ui::input::is_text_capture_active()
            && !crate::modhost::controls::any_combo_bound()
        {
            return false;
        }
        let code = crate::modhost::ui::input::logical_key_to_code(event.logical);
        if !event.synthetic
            && !event.repeat
            && let Some(code) = code
        {
            crate::modhost::ui::input::record_key_event_only(code, event.down);
        }
        crate::modhost::ui::input::route_mod_key_based(
            event.logical,
            event.base,
            event.down,
            event.repeat,
            event.synthetic,
            plain_play,
            keyboard,
        );
        // A press a mod owns (a modifier combination it holds) is the mod's alone: consumed, so
        // the game does not also act on the plain key (`bindpage`, the rule).
        let wants_capture = crate::modhost::ui::input::wants_key_capture(keyboard, code, event.synthetic, plain_play)
            || crate::modhost::ui::input::mod_owns_press(
                event.logical,
                event.base,
                event.down,
                event.repeat,
                event.synthetic,
                plain_play,
                keyboard,
            );
        if event.down {
            self.capture.press(event.button, wants_capture) == Owner::Addon
        } else {
            self.capture.release(event.button) == Owner::Addon
        }
    }
    pub fn captures_motion(&self) -> bool {
        self.capture.motion(self.want_mouse)
    }
    fn pause_health(&self) {
        if let Some(Graphics::Managed(active)) = &self.graphics {
            active.manager.suspend_health();
            active.manager.suspend_sound();
        }
        crate::modhost::ui::hud_claims::publish(false);
    }
    pub fn draw(
        &mut self,
        window: &std::sync::Arc<Window>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        encoder: &mut wgpu::CommandEncoder,
        final_target: &wgpu::TextureView,
        snapshot: Snapshot,
        server: Option<&str>,
    ) {
        if self.stopped {
            crate::modhost::ui::hud_claims::publish(false);
            return;
        }
        let server_owned = server.unwrap_or(&self.default_server).to_owned();
        let server = server_owned.as_str();
        // A character can select an enabled profile even when Default has no
        // enabled addons, so inspect it before the lazy graphics launch decision.
        if self.graphics.is_none()
            && let Some(character) = snapshot.character
        {
            if self
                .profile_probe
                .as_ref()
                .is_none_or(|(s, c)| s != server || *c != character)
            {
                self.profile_probe = Some((server.to_owned(), character));
                let store = crate::modhost::profiles::Store::new(self.paths.config.clone());
                if let Ok(identity) = crate::modhost::profiles::Character::new(server, character) {
                    match store
                        .seed_roles()
                        .and_then(|()| store.world_choice(&identity))
                        .and_then(|(name, setup)| store.read(&name).map(|doc| (doc, setup)))
                    {
                        Ok((doc, setup)) => {
                            self.initial_enabled = setup || doc.enabled.values().any(|v| *v)
                        }
                        Err(_) => self.open = true, // The manager displays the load diagnostic.
                    }
                }
            }
        }
        self.apply_requests();
        if self.graphics.is_none() && self.error.is_none() {
            match self.launch(self.open) {
                Launch::Dormant => {
                    crate::modhost::ui::hud_claims::publish(false);
                    return;
                }
                Launch::Managed => match Active::new(&self.paths, window, device, queue, format) {
                    Ok(active) => self.graphics = Some(Graphics::Managed(Box::new(active))),
                    Err(e) => {
                        crate::say(&format!("Mods: {e}"));
                        self.error = Some(e);
                    }
                },
            }
        }
        match self.graphics.as_mut() {
            Some(Graphics::Managed(active)) if self.error.is_none() => {
                let result = active
                    .platform
                    .prepare_frame(&mut active.context, window)
                    .map_err(|e| e.to_string())
                    .and_then(|_| {
                        let mut plan = FramePlan::collect(Vec::new(), self.settings.clone());
                        plan.controls = Some(self.open);
                        plan.root = Some(self.paths.mods.clone());
                        plan.server = server.to_owned();
                        render_managed(
                            &mut active.context,
                            &active.renderer,
                            &mut active.manager,
                            encoder,
                            final_target,
                            snapshot,
                            plan,
                            Some((&mut active.platform, window)),
                        )
                    });
                match result {
                    Ok(state) => {
                        self.open = state.open;
                        self.settings = state.settings;
                        self.want_mouse =
                            !snapshot.start_menu && active.context.io().want_capture_mouse();
                    }
                    Err(e) => {
                        active.manager.after_render();
                        active.manager.suspend_health();
                        active.manager.suspend_sound();
                        crate::modhost::ui::hud_claims::publish(false);
                        self.want_mouse = false;
                        crate::say(&format!("Mods paused: {e}"));
                        // No mod window is drawn now, so none holds a session, a question or the controller
                        crate::modhost::api::window_sessions::mods_stopped("ended");
                        self.error = Some(e);
                    }
                }
            }
            _ => {}
        }
        if let Some(Graphics::Managed(active)) = self.graphics.as_mut() {
            active.manager.flush_profile(&mut active.context, false);
        }
        if self.error.is_none() && !self.stopped {
            if let Some(Graphics::Managed(a)) = &self.graphics {
                let claims = a.manager.hud_claims();
                crate::modhost::ui::hud_claims::publish_claims(&claims.borrow());
            } else {
                crate::modhost::ui::hud_claims::publish(false);
            }
        } else {
            crate::modhost::ui::hud_claims::publish(false);
        }
    }
    /// Device recovery drops every GPU object. Flush addon state before the
    /// replacement runtime lazily attaches to the new device and reloads it.
    pub fn for_new_device(mut self) -> Self {
        self.renew();
        self
    }

    /// `for_new_device` in place.
    pub fn renew(&mut self) {
        self.shutdown();
        let mut next = Self::new(self.paths.clone());
        next.default_server = self.default_server.clone();
        next.open = self.open;
        *self = next;
    }

    pub fn shutdown(&mut self) {
        self.pause_health();
        if self.stopped {
            return;
        }
        self.stopped = true;
        if let Some(Graphics::Managed(active)) = self.graphics.as_mut() {
            if std::env::var("EQOA_SCENE_LOG").is_ok_and(|value| value == "1") {
                crate::modhost::build_slots::scene_report(&|id| active.manager.shipped_lua(id));
            }
            active.manager.shutdown();
            active.manager.flush_profile(&mut active.context, true);
            if let Err(e) = active.platform.detach_window(&mut active.context) {
                crate::say(&format!("Mods: {e}"));
            }
        }
        self.graphics = None;
        self.capture.focus_lost();
        self.want_mouse = false;
    }

    #[cfg(test)]
    pub(in crate::modhost) fn launch_headless(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<(), String> {
        let active = Active::new_headless(&self.paths, device, queue, format)?;
        self.graphics = Some(Graphics::Managed(Box::new(active)));
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::modhost) fn step_frame_headless<F: FnOnce(&mut dear_imgui_rs::Ui)>(&mut self, build: F) {
        if let Some(Graphics::Managed(active)) = self.graphics.as_mut() {
            active
                .manager
                .profile_boundary(&mut active.context, None, "local");
            active.context.io_mut().set_display_size([800.0, 600.0]);
            active.context.io_mut().set_delta_time(1.0 / 60.0);
            let ui = active.context.frame();
            build(ui);
            let r = active.renderer.borrow_mut();
            let _frame = active.context.render(r.renderer_consumer().unwrap());
        }
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Active {
    fn new(
        paths: &Paths,
        window: &std::sync::Arc<Window>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        crate::modhost::ui::fonts::bump_context_epoch();
        let mut context = Context::create();
        context
            .set_ini_filename::<PathBuf>(None)
            .map_err(|e| e.to_string())?;
        let mut platform = WinitPlatform::new(&mut context).map_err(|e| e.to_string())?;
        platform
            .attach_window(window.clone(), HiDpiMode::Locked(1.0), &mut context)
            .map_err(|e| e.to_string())?;
        let renderer = Rc::new(RefCell::new(
            WgpuRenderer::new(
                WgpuInitInfo::new(device.clone(), queue.clone(), format),
                &mut context,
            )
            .map_err(|e| e.to_string())?,
        ));
        let mut manager = Manager::new(
            paths.mods.clone(),
            paths.config.clone(),
            device,
            queue,
            renderer.clone(),
        );
        manager.enable_profiles(paths.config.clone());
        Ok(Self {
            manager,
            renderer,
            platform,
            context,
        })
    }

    #[cfg(test)]
    pub(in crate::modhost) fn new_headless(
        paths: &Paths,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        crate::modhost::ui::fonts::bump_context_epoch();
        let mut context = Context::create();
        context
            .set_ini_filename::<PathBuf>(None)
            .map_err(|e| e.to_string())?;
        let platform = WinitPlatform::new(&mut context).map_err(|e| e.to_string())?;
        let renderer = Rc::new(RefCell::new(
            WgpuRenderer::new(
                WgpuInitInfo::new(device.clone(), queue.clone(), format),
                &mut context,
            )
            .map_err(|e| e.to_string())?,
        ));
        let mut manager = Manager::new(
            paths.mods.clone(),
            paths.config.clone(),
            device,
            queue,
            renderer.clone(),
        );
        manager.enable_profiles(paths.config.clone());
        Ok(Self {
            manager,
            renderer,
            platform,
            context,
        })
    }
}

pub(in crate::modhost) enum Action {
    Enable(String, bool),
    Reload(String),
    Rescan,
    Save(String),
    Load(String),
    Settings(String),
    CloseSettings,
}
pub(in crate::modhost) struct FramePlan {
    server: String,
    commands: Vec<Command>,
    settings: Option<String>,
    controls: Option<bool>,
    root: Option<PathBuf>,
    #[cfg(test)]
    fault: Option<RenderFault>,
}
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RenderFault {
    PrepareRender,
    RendererConsumer,
    AfterRender,
}
impl FramePlan {
    pub fn collect(actions: Vec<Action>, previous_settings: Option<String>) -> Self {
        let mut plan = Self {
            server: "local".into(),
            commands: Vec::new(),
            settings: previous_settings,
            controls: None,
            root: None,
            #[cfg(test)]
            fault: None,
        };
        for action in actions {
            match action {
                Action::Enable(id, on) => plan.commands.push(Command::Enable(id, on)),
                Action::Reload(id) => plan.commands.push(Command::Reload(id)),
                Action::Rescan => plan.commands.push(Command::Rescan),
                Action::Save(id) => plan.commands.push(Command::Save(id)),
                Action::Load(id) => plan.commands.push(Command::Load(id)),
                Action::Settings(id) => plan.settings = Some(id),
                Action::CloseSettings => plan.settings = None,
            }
        }
        plan
    }
}

pub(in crate::modhost) fn dispatch_frame(
    ui: &Ui,
    manager: &mut Manager,
    snapshot: Snapshot,
    plan: FramePlan,
) -> Option<String> {
    for command in plan.commands {
        manager.queue(command);
    }
    let mut called = false;
    let mut selected = plan.settings.filter(|id| {
        manager
            .entries()
            .iter()
            .any(|e| e.metadata.id == *id && e.enabled_intent)
    });
    if !snapshot.start_menu {
        if let Some(id) = selected.as_ref() {
            let name = manager
                .entries()
                .into_iter()
                .find(|e| e.metadata.id == *id)
                .unwrap()
                .metadata
                .name;
            let mut open = true;
            ui.window(format!("Addon settings: {name}"))
                .opened(&mut open)
                .build(|| {
                    manager.queue(Command::Settings(id.clone()));
                    manager.frame(snapshot);
                    called = true;
                });
            if !open {
                selected = None;
            }
        }
    }
    if !called {
        manager.frame(snapshot);
    }
    selected
}

/// The question a mod's destroy or drop-quest put to the player is the client's. It is drawn LAST, after
/// every mod window (`mods` draws them), and brought to the front each frame, so nothing a mod draws can cover it,
/// take the click meant for its buttons or ride on it.
pub(in crate::modhost) fn with_question_on_top<R>(ui: &Ui, mods: impl FnOnce() -> R) -> R {
    // the frame has just begun: the window the last press landed on comes to the front, and a real window under
    // a claimed window in front of it does not see the pointer (`pointer_order`)
    crate::modhost::ui::pointer_order::begin_frame();
    let out = mods();
    crate::modhost::api::confirm::draw(ui);
    out
}

struct FrameState {
    open: bool,
    settings: Option<String>,
}
pub(crate) fn autonomous_action_label(caps: &[String]) -> Option<String> {
    let mut kinds: Vec<&str> = Vec::new();
    for cap in caps {
        if cap == "eqoa.map.waypoint" {
            if !kinds.contains(&"map waypoint") {
                kinds.push("map waypoint");
            }
        } else if cap == "eqoa.who.request" {
            if !kinds.contains(&"who search") {
                kinds.push("who search");
            }
        } else if cap == "eqoa.lfg.search" {
            if !kinds.contains(&"group search") {
                kinds.push("group search");
            }
        } else if cap == "eqoa.lfg.register" {
            if !kinds.contains(&"register for group search") {
                kinds.push("register for group search");
            }
        } else if cap == "eqoa.lfg.unregister" {
            if !kinds.contains(&"unregister from group search") {
                kinds.push("unregister from group search");
            }
        } else if cap == "eqoa.actions.*" {
            if !kinds.contains(&"all actions") {
                kinds.push("all actions");
            }
        } else if let Some(kind) = cap.strip_prefix("eqoa.actions.") {
            let label = match kind {
                "chat" => "chat (ordinary lines)",
                "command" => "command (slash lines)",
                // its own line (`TEXT_BOXES_LABEL`)
                "input_text" => continue,
                // These never act on their own: the player's Yes is asked first (`asks_first_label`)
                "destroy" | "destroy_many" | "drop_quest" | "guild_kick" | "friend_accept" | "guild_accept" | "loot_assign" | "loot_abandon" => continue,
                // Their own line (`native_a8::crafting_label`)
                k if k.starts_with("craft_") => continue,
                // Their own lines (`native_a9::trading_label`, `asks_first_label`)
                "blacksmith_repair" => "repair items (spends your coin)",
                k if crate::modhost::api::trade::NAMES.contains(&k) => continue,
                // Their own line (`native_a11::label_again`)
                k if crate::modhost::api::merc_dye_fishing::NAMES.contains(&k) => continue,
                // Their own line (`native_a10::mail_label`) or asked first (`asks_first_label`)
                k if crate::modhost::api::mail_auction::is_a10_action(k) => continue,
                // The same for spending training points and the two Class Mastery steps
                "train_stats" | "mastery_buy" | "mastery_refund" => continue,
                "open_chat_line" => "open your chat line with a text in it (you still press Enter to send it)",
                "request_factions" => "ask for faction standings",
                "request_combat_record" => "ask for the combat record",
                _ => kind,
            };
            if !label.is_empty() && !kinds.contains(&label) {
                kinds.push(label);
            }
        }
    }
    if kinds.is_empty() {
        None
    } else {
        Some(format!("Actions: can act on its own ({})", kinds.join(", ")))
    }
}

/// The windows a manifest's `replaces` names, by the game's own window titles: first those this build can
/// replace, then (a mod written for a later build) those it cannot replace yet.
fn replacement_labels(replaces: &[String], can_takeover: bool) -> [Option<String>; 3] {
    let (mut now, mut later, mut hud) = (Vec::new(), Vec::new(), Vec::new());
    for kind in replaces {
        if crate::modhost::ui::hud_claims::is_hud_disclosure(kind) {
            let label = match kind.as_str() {
                "hud.target" => "Target frame",
                "hud.player" => "Character frame",
                "hud.raid_list" => "Raid list",
                "hud.quest_tracker" => "Quest Tracker",
                "hud.dps_meter" => "DPS Meter",
                "hud.breath" => "Breath gauge",
                "hud.name_plates" => "Name plates",
                "hud.damage_numbers" => "Damage numbers",
                "hud.target_rings" => "Target rings",
                "hud.stat_window" => "Stat Window",
                "hud.spell_bars" => "Spell Bars",
                "hud.utility_bars" => "Utility Bars",
                "hud.all_pieces" => "All HUD pieces",
                _ => kind.as_str(),
            };
            let list = if can_takeover { &mut now } else { &mut hud };
            if !list.contains(&label) {
                list.push(label);
            }
            continue;
        }
        let Some(title) = crate::modhost::api::window_kinds::title(kind) else {
            continue;
        };
        let list = if crate::modhost::api::window_takeover::TakeoverKind::parse(kind).is_ok() {
            if !can_takeover {
                continue;
            }
            &mut now
        } else {
            &mut later
        };
        if !list.contains(&title) {
            list.push(title);
        }
    }
    [
        (!now.is_empty()).then(|| format!("Replaces game windows: {}", now.join(", "))),
        (!later.is_empty()).then(|| format!("Not replaceable in this version: {}", later.join(", "))),
        (!hud.is_empty()).then(|| format!("Replaces HUD: {}", hud.join(", "))),
    ]
}

/// What Mods & Addons tells the player about a mod before it is enabled: what it can do on its own and
/// which game windows it replaces. Derived from the manifest only, never from what the mod says.
pub(crate) fn disclosure_lines(addon: &crate::modhost::vm::discovery::DiscoveredAddon) -> Vec<String> {
    let host_import: Vec<String>;
    let caps = if addon.api.is_none() {
        host_import = crate::modhost::api::LEGACY_IMPORT_ACTIONS.map(str::to_owned).to_vec();
        &host_import[..]
    } else {
        addon.declared_capabilities().unwrap_or(&[])
    };
    let mut lines = Vec::new();
    lines.extend(autonomous_action_label(caps));
    let can_takeover = crate::modhost::api::capability_grants(caps, "eqoa.windows.takeover");
    // What the mod adds (its windows and their keys) before what it hides
    if !addon.extensions.provides.is_empty() {
        lines.push(format!("Provides: {}", addon.extensions.provides.join(", ")));
    }
    lines.extend(replacement_labels(&addon.extensions.replaces, can_takeover).into_iter().flatten());
    if declares_dialog_actions(caps) {
        lines.push("Can answer NPC dialogs".into());
    }
    if crate::modhost::api::capability_grants(caps, "eqoa.actions.input_text") {
        lines.push(TEXT_BOXES_LABEL.into());
    }
    lines.extend(asks_first_label(caps));
    lines.extend(crate::modhost::api::craft::crafting_label(caps));
    lines.extend(crate::modhost::api::trade::trading_label(caps));
    lines.extend(crate::modhost::api::merc_dye_fishing::label_again(caps));
    lines.extend(crate::modhost::api::mail_auction::mail_label(caps));
    lines
}

/// "Asks you first: ..." for the steps a mod can only start, never finish: the game's "are you sure?" goes to the
/// player (starting on No) and only their own Yes acts (`confirm.rs`). `eqoa.actions.*` grants them too.
pub(crate) fn asks_first_label(caps: &[String]) -> Option<String> {
    let mut steps = Vec::new();
    for (name, words) in [
        ("destroy", "destroy an item"),
        ("destroy_many", "destroy several items"),
        ("drop_quest", "drop a quest"),
        ("loot_assign", "give a corpse item to a raid member (master looter)"),
        ("loot_abandon", "abandon a corpse's loot (master looter)"),
        ("guild_kick", "kick a guild member"),
        ("friend_accept", "accept a friend request"),
        ("guild_accept", "accept a guild invitation"),
        ("trade_accept", "accept a trade or a duel wager"),
        ("train_stats", "spend training points"),
        ("mastery_buy", "buy a Class Mastery skill"),
        ("mastery_refund", "refund a Class Mastery skill"),
        ("mail_delete", "delete a mail"),
        ("mail_send", "send mail that carries tunar or an item"),
        ("auction_bid", "bid at the auction"),
        ("auction_buyout", "buy out an auction lot"),
        ("auction_sell", "put an item up at the auction"),
    ] {
        if crate::modhost::api::capability_grants(caps, &format!("eqoa.actions.{name}")) {
            steps.push(words);
        }
    }
    (!steps.is_empty()).then(|| format!("Asks you first: {}", steps.join(", ")))
}

/// What `eqoa.actions.input_text` grants, said plainly in Mods & Addons.
pub(crate) const TEXT_BOXES_LABEL: &str = "Text boxes: can type into and submit the game's open text boxes";

fn declares_dialog_actions(caps: &[String]) -> bool {
    crate::modhost::api::window_actions::ANSWERS_DIALOGS
        .iter()
        .any(|action| crate::modhost::api::capability_grants(caps, action))
}

/// A mod's display name by its id (the id itself when the mod is not known).
fn name_of(names: &[(String, String)], id: &str) -> String {
    names.iter().find(|(i, _)| i == id).map_or_else(|| id.to_string(), |(_, n)| n.clone())
}

fn controls(
    ui: &Ui,
    manager: &mut Manager,
    open: &mut bool,
    root: Option<&PathBuf>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    ui.window("Addons").opened(open).build(|| {
        manager.profile_controls(ui);
        if let Some(readiness)=manager.health_readiness() {ui.text_wrapped(readiness);}
        if let Some(root)=root {ui.text_wrapped(root.to_string_lossy());}
        if ui.button("Rescan folder") {actions.push(Action::Rescan);}
        let mut use_game_windows = crate::modhost::api::window_takeover::use_game_windows();
        if ui.checkbox("Use the game's windows", &mut use_game_windows) {
            crate::modhost::api::window_takeover::set_use_game_windows(use_game_windows);
        }
        let entries=manager.entries();
        let entries_all: Vec<(String, String)> = entries.iter().map(|e| (e.metadata.id.clone(), e.metadata.name.clone())).collect();
        if entries.is_empty() {ui.text_wrapped("No mods found. Open Mods Folder in Options to add Lua files or mod folders, then rescan.");}
        for entry in entries {
            ui.separator();ui.text(format!("{} ({})",entry.metadata.name,entry.metadata.id));
            ui.text(match entry.status {crate::modhost::manager::Status::Disabled=>"Disabled",crate::modhost::manager::Status::Enabled=>"Enabled",crate::modhost::manager::Status::Failed=>"Failed — reload to retry"});
            if !entry.metadata.extensions.permissions.is_empty() {ui.text(format!("Permissions: {}",entry.metadata.extensions.permissions.join(", ")));}
            let caps = entry.metadata.declared_capabilities().unwrap_or(&[]);
            if !caps.is_empty() {
                ui.text_wrapped(format!("Capabilities: {}", caps.join(", ")));
            }
            for line in disclosure_lines(&entry.metadata) {
                ui.text_wrapped(line);
            }
            // a window this mod asked for and another mod has (`window_conflict`)
            for line in crate::modhost::api::window_conflict::unmet_lines(&entry.metadata.id, &|id| name_of(&entries_all, id)) {
                ui.text_colored([1.0, 0.85, 0.2, 1.0], line);
            }
            let id=&entry.metadata.id;
            let warnings=manager.diagnostics().iter().filter(|d|d.id.as_ref()==Some(id)).count();
            if warnings>0 {ui.same_line();ui.text(format!("[Warnings: {warnings}]"));}

            if ui.button(format!("{}##enable-{id}",if entry.enabled_intent {"Disable"} else {"Enable"})) {actions.push(Action::Enable(id.clone(),!entry.enabled_intent));}
            ui.same_line();if ui.button(format!("Reload##{id}")) {actions.push(Action::Reload(id.clone()));}
            ui.same_line();if ui.button(format!("Settings##{id}")) {actions.push(Action::Settings(id.clone()));}
            if manager.profile_name().is_none() {
                if ui.button(format!("Save profile##{id}")) {actions.push(Action::Save(id.clone()));}
                ui.same_line();if ui.button(format!("Load profile##{id}")) {actions.push(Action::Load(id.clone()));}
            }
            if !entry.initialized {ui.text("Enable this mod to initialize its settings.");}
        }
        for diagnostic in manager.diagnostics() {
            ui.separator();ui.text_wrapped(format!("{}{}",diagnostic.id.as_ref().map(|id|format!("{id}: ")).unwrap_or_default(),diagnostic.message));
            if let Some(details)=&diagnostic.details {ui.text_wrapped(format!("Phase: {} | VM: {} | First: {}s | Last: {}s",details["phase"],details["vm"],details["first_time"],details["last_time"]));}
        }
    });
    actions
}

#[cfg_attr(not(test), allow(unused_mut))]
fn render_managed(
    context: &mut Context,
    renderer: &Rc<RefCell<WgpuRenderer>>,
    manager: &mut Manager,
    encoder: &mut wgpu::CommandEncoder,
    final_target: &wgpu::TextureView,
    snapshot: Snapshot,
    mut plan: FramePlan,
    platform: Option<(&mut WinitPlatform, &Window)>,
) -> Result<FrameState, String> {
    #[cfg(test)]
    let fault = plan.fault;
    let result = (|| {
        let extent = FramebufferExtent::from_texture(final_target.texture());
        crate::modhost::ui::hud_layout::set_window_size(extent.width(), extent.height());
        crate::modhost::ui::hud_layer::clear_all();
        context
            .io_mut()
            .set_display_size([extent.width() as f32, extent.height() as f32]);
        context.io_mut().set_display_framebuffer_scale([1.0, 1.0]);
        manager.profile_boundary(context, snapshot.character, &plan.server);
        manager.flush_pending_fonts(context);
        let ui = context.try_frame().map_err(|e| e.to_string())?;
        let (snapshot_start_menu, snapshot_in_game) = (snapshot.start_menu, snapshot.in_game);
        let mut open = plan.controls.unwrap_or(false);
        let mut show_manager = false;
        // h: the pointer is settled for the frame before ANY window is built, the client's own (Mods & Addons,
        // the profile set-up) included: a click on a mod window in front of Mods & Addons is not also a click on it
        // (`pointer_order::windows_in_order`)
        let mut state = (&mut *manager, Some(plan), &mut open, &mut show_manager);
        let settings = crate::modhost::ui::pointer_order::windows_in_order(
            ui,
            &mut state,
            |ui, (manager, plan, open, _)| {
                let plan = plan.as_mut().expect("the frame's plan");
                if !snapshot_start_menu {
                    manager.profile_setup_controls(ui);
                }
                crate::modhost::api::window_conflict::begin_frame();
                crate::modhost::api::window_sessions::set_manager_open(**open && !snapshot_start_menu);
                if **open && !snapshot_start_menu {
                    let actions = controls(ui, manager, open, plan.root.as_ref());
                    let extra = FramePlan::collect(actions, plan.settings.take());
                    plan.commands.extend(extra.commands);
                    plan.settings = extra.settings;
                }
            },
            |ui, (manager, plan, _, show_manager)| {
                let _probe = crate::modhost::probe::scope("mods frame (all mods)");
                let settings = dispatch_frame(ui, manager, snapshot, plan.take().expect("the frame's plan"));
                // two mods wanted one window (`window_conflict`): its box, over the mods' windows
                // only in the world with nothing of the game's up: the button must open Mods & Addons, which cannot open
                // over Options, the Start menu, the map or a game window, and nothing is said over login or the pregame
                if crate::modhost::api::window_conflict::is_open() && snapshot_in_game && !snapshot_start_menu {
                    let names: Vec<(String, String)> = manager.entries().iter().map(|e| (e.metadata.id.clone(), e.metadata.name.clone())).collect();
                    **show_manager = crate::modhost::api::window_conflict::draw(ui, &|id| name_of(&names, id));
                }
                settings
            },
        );
        open |= show_manager;
        #[cfg(test)]
        if fault == Some(RenderFault::PrepareRender) {
            return Err("injected prepare_render failure".into());
        }
        if let Some((platform, window)) = platform {
            platform
                .prepare_render(ui, window)
                .map_err(|e| e.to_string())?;
        }
        let imgui_started = crate::modhost::perf::enabled().then(std::time::Instant::now);
        let mut renderer = renderer.borrow_mut();
        #[cfg(test)]
        if fault == Some(RenderFault::RendererConsumer) {
            return Err("injected renderer_consumer failure".into());
        }
        let _probe = crate::modhost::probe::scope("mods ImGui render");
        let frame = context
            .try_render(renderer.renderer_consumer().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Addon overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: final_target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        renderer
            .render(frame, &mut pass, extent)
            .map_err(|e| e.to_string())?;
        if let Some(started) = imgui_started {
            crate::modhost::perf::add_imgui(started.elapsed());
        }
        #[cfg(test)]
        if fault == Some(RenderFault::AfterRender) {
            return Err("injected post-render failure".into());
        }
        Ok(FrameState { open, settings })
    })();
    // A platform/consumer error can leave NewFrame open without reaching
    // Render. Close it only after UI/pass/PendingFrame borrows have dropped.
    // This is a no-op for an already rendered (or not begun) native frame.
    context.end_frame();
    manager.after_render();
    if result.is_err() {
        manager.suspend_health();
        manager.suspend_sound();
        crate::modhost::ui::hud_claims::publish(false);
    } else {
        crate::modhost::ui::hud_claims::publish_claims(&manager.hud_claims().borrow());
    }
    result
}

#[cfg(test)]
mod tests {
    use crate::modhost::vm::discovery::discover;
    use crate::modhost::vm::storage::Storage;
    use super::*;
    use dear_imgui_rs::sys;
    use dear_imgui_wgpu::WgpuInitInfo;
    use mlua::Lua;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "eqoa-host-runtime-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn native(&self, source: &str) {
            fs::create_dir(self.0.join("a")).unwrap();
            fs::write(self.0.join("a/main.lua"), crate::modhost::fixture::per_frame_main(source)).unwrap();
            fs::write(self.0.join("a/mod.json"),r#"{"schema_version":1,"api":"eqoa/1","id":"a","name":"a","entry":"main.lua","enabled":true,"capabilities":["eqoa.events.on"]}"#).unwrap();
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
            assert!(
                self.0
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("eqoa-host-runtime-")
            );
            let _ = fs::remove_dir_all(&self.0);
        }
    }


    #[test]
    fn device_recovery_keeps_paths_server_and_open_intent_but_releases_graphics() {
        let root = Scratch::new();
        let config = Scratch::new();
        let paths = Paths::select(root.0.clone(), None, Some(config.0.clone()));
        let mut old = Runtime::new(paths.clone());
        old.default_server = "recovery-test".into();
        old.request_open();
        let next = old.for_new_device();
        assert_eq!(next.paths.mods, paths.mods);
        assert_eq!(next.paths.config, paths.config);
        assert_eq!(next.default_server, "recovery-test");
        assert!(next.open && !next.stopped && next.graphics.is_none());
        assert_eq!(next.launch(next.open), Launch::Managed);
        let idle = Runtime::new(Paths::select(root.0.clone(), None, None)).for_new_device();
        assert!(!idle.open && idle.graphics.is_none());
        assert_eq!(
            idle.launch(false),
            Launch::Dormant,
            "negative control: an idle runtime stays lazy"
        );
    }

    /// Device recovery with a live, mod-running runtime: the old runtime must
    /// flush the mod's changed option to the profile before the GPU objects go,
    /// and the replacement runtime must read that option back on its new device.
    #[test]
    fn device_recovery_flushes_json_and_releases_views_claims_guides_and_options() {
        let instance = wgpu::Instance::default();
        let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
            Ok(a) => a,
            Err(e) => {
                eprintln!(
                    "SKIP device_recovery_flushes_a_changed_mod_option GPU prerequisite: {e}"
                );
                return;
            }
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let root = Scratch::new();
        let config = Scratch::new();
        let mut p = crate::play::Play::ui_fixture();
        p.map.mini.up = true;
        p.host_snapshot(None);
        // The mod's option is 'default' until its 3rd frame, then 'changed'.
        // Load restores a saved option; Save reports the option and how many
        // times this Lua state was asked to save (a second shutdown would
        // show up as a second save in the old state's final document).
        root.native(
            r#"
            frames=0
            option='default'
            saves=0
            eqoa.events.on('disabling',function()
                assert(eqoa.files.save_json('journal.json',{stage=42,payload=string.rep('x',14*1024*1024-128)}))
            end)
            SERVICES.register_callback(SERVICES.callback_type.Load,function(t)
                if t and t.option then option=t.option end
            end)
            SERVICES.register_callback(SERVICES.callback_type.Save,function()
                saves=saves+1
                return {option=option,saves=saves}
            end)
            eqoa.events.on('render', function()
                frames=frames+1
                if frames==1 then
                    held=assert(eqoa.map.view{})
                    assert(eqoa.input.claim_pointer{x=1,y=1,width=10,height=10})
                    assert(eqoa.map.set_guide{world_id=0,entity_id=2002})
                end
                if frames==3 then option='changed' end
            end)
        "#,
        );
        let manifest = root.0.join("a/mod.json");
        let mut meta: serde_json::Value =
            serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        meta["capabilities"] = serde_json::json!(["large_data", "eqoa.events.on"]);
        fs::write(&manifest, serde_json::to_vec(&meta).unwrap()).unwrap();
        let paths = Paths::select(root.0.clone(), None, Some(config.0.clone()));
        let discovered = discover(&root.0).addons.remove(0);
        assert_eq!(
            crate::modhost::vm::host::Host::for_addon(&discovered)
                .unwrap()
                .lua
                .set_memory_limit(256 * 1024 * 1024)
                .unwrap(),
            256 * 1024 * 1024
        );
        let journal = Storage::new(Some(config.0.clone()))
            .data_dir(&discovered)
            .unwrap()
            .unwrap()
            .join("files/data/journal.json");
        let addon_key = Storage::key(&discover(&root.0).addons.remove(0)).unwrap();
        let saved_addon = || {
            crate::modhost::profiles::Store::new(Some(config.0.clone()))
                .read("Default")
                .ok()
                .and_then(|d| d.addons.get(&addon_key).cloned())
        };
        // Profiles store a Lua table as {"table":[[key,value],...]}.
        let field = |doc: &serde_json::Value, key: &str| {
            doc["table"]
                .as_array()
                .and_then(|pairs| pairs.iter().find(|p| p[0] == key))
                .map(|p| p[1].clone())
                .unwrap_or(serde_json::Value::Null)
        };
        let frames = |runtime: &mut Runtime, count: usize| {
            let Some(Graphics::Managed(active)) = runtime.graphics.as_mut() else {
                panic!("runtime must be launched");
            };
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 64,
                    height: 64,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = target.create_view(&Default::default());
            for _ in 0..count {
                active.context.io_mut().set_delta_time(1.0 / 60.0);
                let mut encoder = device.create_command_encoder(&Default::default());
                let snapshot = Snapshot {
                    in_game: true,
                    health: crate::modhost::ui::claims::HealthSnapshot::new(true, 1, 100),
                    ..Default::default()
                };
                render_managed(
                    &mut active.context,
                    &active.renderer,
                    &mut active.manager,
                    &mut encoder,
                    &view,
                    snapshot,
                    FramePlan::collect(Vec::new(), None),
                    None,
                )
                .unwrap();
                queue.submit([encoder.finish()]);
            }
        };

        let mut old = Runtime::new(paths.clone());
        old.launch_headless(&device, &queue, format).unwrap();
        frames(&mut old, 3);
        assert!(crate::modhost::api::map_views::held_count() > 0);
        assert!(crate::modhost::ui::pointer::claim_count() > 0);
        assert!(crate::modhost::api::guides::guide_count() > 0);
        assert!(
            saved_addon().is_none(),
            "nothing is flushed while the old runtime is still running"
        );
        let mut next = old.for_new_device();
        let doc: serde_json::Value = serde_json::from_slice(
            &fs::read(&journal).expect("runtime shutdown flushes JSON before returning"),
        )
        .unwrap();
        assert_eq!(doc["stage"], 42);
        assert_eq!(
            doc["payload"].as_str().unwrap().len(),
            14 * 1024 * 1024 - 128
        );
        assert_eq!(crate::modhost::api::map_views::held_count(), 0);
        assert_eq!(crate::modhost::ui::pointer::claim_count(), 0);
        assert_eq!(crate::modhost::api::guides::guide_count(), 0);
        let flushed =
            saved_addon().expect("device recovery must flush the old runtime's mod state");
        assert_eq!(field(&flushed, "option"), "changed", "flushed: {flushed}");
        assert_eq!(
            field(&flushed, "saves"),
            1,
            "the old runtime shuts down exactly once (a second shutdown would save twice)"
        );
        assert!(next.graphics.is_none(), "the replacement attaches lazily");

        next.launch_headless(&device, &queue, format).unwrap();
        // Two frames never reach the mod's 3rd-frame change, so 'changed'
        // can only come back through the profile.
        frames(&mut next, 2);
        next.shutdown();
        let after = saved_addon().unwrap();
        assert_eq!(
            field(&after, "option"),
            "changed",
            "the new runtime must read the option back, not rebuild the default"
        );
        assert_eq!(field(&after, "saves"), 1);
    }

    #[test]
    fn host_runtime_lazy_missing_empty_disabled_and_diagnostic_roots_need_an_open_request() {
        let root = Scratch::new();
        for path in [root.0.join("missing"), root.0.clone()] {
            let previous_context = unsafe { sys::igGetCurrentContext() };
            let runtime = Runtime::new(Paths::select(path, None, None));
            assert_eq!(
                unsafe { sys::igGetCurrentContext() },
                previous_context,
                "lazy inspection must not create a Context"
            );
            assert!(runtime.graphics.is_none());
            assert_eq!(runtime.launch(false), Launch::Dormant);
            assert_eq!(
                runtime.launch(true),
                Launch::Managed,
                "empty/diagnostic manager must still open"
            );
        }
        fs::create_dir_all(root.0.join("legacy")).unwrap();
        fs::write(
            root.0.join("legacy").join("legacy.lua"),
            "error('must not execute during discovery')",
        )
        .unwrap();
        crate::modhost::fixture::eqoa1(&root.0);
        let runtime = Runtime::new(Paths::select(root.0.clone(), None, None));
        assert_eq!(runtime.discovery().addons.len(), 1);
        assert_eq!(runtime.launch(false), Launch::Dormant);
        fs::create_dir_all(root.0.join("added")).unwrap();
        fs::write(
            root.0.join("added").join("added.lua"),
            "error('no automatic rediscovery')",
        )
        .unwrap();
        crate::modhost::fixture::eqoa1(&root.0);
        assert_eq!(
            runtime.discovery().addons.len(),
            1,
            "frame planning must use cached discovery"
        );
    }

    #[test]
    fn host_runtime_fixture_selection_config_isolation_and_persisted_intent() {
        let defaults = Scratch::new();
        let fixture = Scratch::new();
        let config = Scratch::new();
        fixture.native("error('selection must never execute source')");
        let paths = Paths::select(
            defaults.0.clone(),
            Some(fixture.0.clone()),
            Some(config.0.clone()),
        );
        assert_eq!(paths.mods, fixture.0);
        assert_eq!(paths.config, Some(config.0.clone()));
        let runtime = Runtime::new(paths.clone());
        assert_eq!(runtime.launch(false), Launch::Managed);
        let addon = discover(&fixture.0).addons.remove(0);
        let key = Storage::key(&addon).unwrap();
        Storage::new(Some(config.0.clone()))
            .set_enabled(&key, false)
            .unwrap();
        let disabled = Runtime::new(paths);
        assert_eq!(disabled.launch(false), Launch::Dormant);
        let fresh_config = Scratch::new();
        let fresh = Runtime::new(Paths::select(
            defaults.0.clone(),
            Some(fixture.0.clone()),
            Some(fresh_config.0.clone()),
        ));
        assert_eq!(
            fresh.launch(false),
            Launch::Managed,
            "separate scratch config must not inherit disabled state"
        );
    }

    #[test]
    fn host_runtime_ui_actions_queue_controls_and_settings_selection_without_execution() {
        let plan = FramePlan::collect(
            vec![
                Action::Enable("a".into(), true),
                Action::Save("a".into()),
                Action::Load("a".into()),
                Action::Reload("b".into()),
                Action::Rescan,
                Action::Settings("b".into()),
            ],
            Some("a".into()),
        );
        assert_eq!(plan.settings.as_deref(), Some("b"));
        assert_eq!(plan.commands.len(), 5);
        assert!(matches!(&plan.commands[0],Command::Enable(id,true) if id=="a"));
        assert!(matches!(&plan.commands[1],Command::Save(id) if id=="a"));
        assert!(matches!(&plan.commands[2],Command::Load(id) if id=="a"));
        assert!(matches!(&plan.commands[3],Command::Reload(id) if id=="b"));
        assert!(matches!(&plan.commands[4], Command::Rescan));
        assert!(
            FramePlan::collect(vec![Action::CloseSettings], plan.settings)
                .settings
                .is_none()
        );
    }

    #[test]
    fn host_runtime_health_publication_resets_on_construction_pause_stop_and_drop() {
        use crate::modhost::ui::hud_claims::{publish, published_health_hidden};
        let root = Scratch::new();
        let config = Scratch::new();
        publish(true);
        let mut runtime = Runtime::new(Paths::select(
            root.0.clone(),
            None,
            Some(config.0.clone()),
        ));
        assert!(
            !published_health_hidden(),
            "new graphics lifetime cannot inherit claims"
        );
        publish(true);
        runtime.pause_health();
        assert!(!published_health_hidden());
        publish(true);
        runtime.shutdown();
        assert!(!published_health_hidden());
        publish(true);
        drop(runtime);
        assert!(
            !published_health_hidden(),
            "idempotent shutdown also revokes stale publication"
        );
    }

    #[derive(Default)]
    struct ChatProbe {
        text: String,
        focus_requested: bool,
        input_active: bool,
        submitted: bool,
    }

    fn headless_imgui_context() -> Context {
        let mut context = Context::create();
        context.set_ini_filename::<PathBuf>(None).unwrap();
        context
            .font_atlas()
            .add_font(&[dear_imgui_rs::FontSource::default_font()]);
        context
            .font_atlas()
            .try_claim_legacy_renderer()
            .expect("Legacy font atlas")
            .build();
        context.io_mut().set_display_size([800.0, 600.0]);
        context.io_mut().set_delta_time(1.0 / 60.0);
        context
    }

    /// One frame of the bundled chat window's relevant behaviour: the mod asks
    /// for the text focus on the frame after an Enter press, and the input
    /// submits and releases focus on an empty Enter.
    fn chat_frame(context: &mut Context, chat: &mut ChatProbe) {
        context.io_mut().set_display_size([800.0, 600.0]);
        context.io_mut().set_delta_time(1.0 / 60.0);
        let ui = context.frame();
        ui.window("test chat").build(|| {
            if chat.focus_requested {
                ui.set_keyboard_focus_here();
                chat.focus_requested = false;
            }
            chat.submitted = ui
                .input_text("##chat_input", &mut chat.text)
                .enter_returns_true(true)
                .build();
            chat.input_active = ui.is_item_active();
        });
        let _ = context.end_frame();
    }

    #[test]
    fn scripted_input_reaches_imgui_text_and_navigation() {
        let mut context = headless_imgui_context();
        let mut chat = ChatProbe::default();
        chat_frame(&mut context, &mut chat);
        chat.focus_requested = true;
        for _ in 0..3 {
            chat_frame(&mut context, &mut chat);
        }
        assert!(chat.input_active);
        assert!(chat.text.is_empty(), "a frame without replay did not type");
        let z = Key::Character("z".into());
        queue_scripted_key(&mut context, &z, Some("z"), true);
        chat_frame(&mut context, &mut chat);
        queue_scripted_key(&mut context, &z, Some("z"), false);
        chat_frame(&mut context, &mut chat);
        assert_eq!(chat.text, "z", "the text is queued once, on press");
        queue_scripted_key(&mut context, &Key::Named(NamedKey::Enter), None, true);
        chat_frame(&mut context, &mut chat);
        assert!(chat.submitted, "the key also reaches ImGui's key queue");
    }

    #[test]
    fn mgr2_a_manager_combo_is_consumed_on_press_repeat_and_release_with_no_mod() {
        crate::settings::testing::reset(false);
        crate::modhost::controls::reset_in_memory();
        crate::modhost::controls::register_manager_row();
        assert!(crate::modhost::controls::set_key(
            crate::modhost::controls::MANAGER_ADDON,
            crate::modhost::controls::MANAGER_ID,
            "shift+space"
        ));
        let mut runtime = Runtime::new(Paths::select(PathBuf::new(), None, None));
        let space = Key::Named(NamedKey::Space);
        crate::modhost::ui::input::set_modifiers((false, false, true));
        let mut route = |down: bool, repeat: bool| {
            runtime.route_key(
                KeyRoute {
                    button: Button::ScriptedKey(77),
                    logical: &space,
                    down,
                    repeat,
                    synthetic: false,
                    base: None,
                },
                true,
                false,
            )
        };
        assert!(route(true, false), "the press");
        assert!(route(true, true), "its repeats");
        // Shift is let go first: the release is still the row's, as its press was
        crate::modhost::ui::input::set_modifiers((false, false, false));
        assert!(route(false, false), "the release, so the game never sees one without a press");
        // a plain Space is the game's, press and release
        assert!(!route(true, false));
        assert!(!route(false, false));
        crate::modhost::controls::reset_in_memory();
        let _ = crate::modhost::take_toggle_request();
    }

    #[test]
    fn scripted_input_preserves_addon_key_ownership_until_release() {
        let mut runtime = Runtime::new(Paths::select(PathBuf::new(), None, None));
        let key = Key::Character("z".into());
        let edge =
            |runtime: &mut Runtime, id, state| runtime.scripted_key(id, &key, None, state, true);
        assert!(!edge(&mut runtime, 0, ElementState::Pressed));
        assert!(!edge(&mut runtime, 0, ElementState::Released));
        crate::modhost::ui::input::testing_text_capture(true);
        let took_press = edge(&mut runtime, 1, ElementState::Pressed);
        crate::modhost::ui::input::testing_text_capture(false);
        assert!(took_press, "a mod editor took the scripted press");
        assert!(
            edge(&mut runtime, 1, ElementState::Released),
            "release follows its press owner"
        );
        assert!(
            !edge(&mut runtime, 2, ElementState::Pressed),
            "the next unclaimed press goes to the game"
        );
    }

    /// Enter, Enter (empty), Tab with the real routing decision. Returns
    /// `(tab_forwarded_to_imgui, game_keeps_tab, chat_focused_after_tab)`.
    /// `old_forwarding` simulates the pre-fix unconditional hand-off.
    fn replay_enter_enter_tab(old_forwarding: bool) -> (bool, bool, bool) {
        use winit::event::ElementState;

        let mut context = headless_imgui_context();
        let mut chat = ChatProbe::default();
        chat_frame(&mut context, &mut chat);
        assert!(!chat.input_active, "chat starts unfocused");

        for state in [ElementState::Pressed, ElementState::Released] {
            assert!(
                forward_key_to_imgui(&context, Some(0x0D), state == ElementState::Pressed, true),
                "a claimed Enter reaches ImGui"
            );
            context
                .io_mut()
                .add_key_event(dear_imgui_rs::Key::Enter, state == ElementState::Pressed);
            if state == ElementState::Pressed {
                chat.focus_requested = true; // PumpEnterKey on the Enter-down event
            }
        }
        chat_frame(&mut context, &mut chat); // focus request is queued
        chat_frame(&mut context, &mut chat); // nav activation applies to the item
        assert!(chat.input_active, "the first Enter focuses the chat input");
        chat_frame(&mut context, &mut chat); // settle one frame, as the game loop does
        assert!(chat.input_active);

        // The second Enter submits nothing and releases the field. The player
        // sees the chat closed at this point, so this replay does not ask for
        // focus again; the opening Enter above is the focus request the
        // regression needs.
        for state in [ElementState::Pressed, ElementState::Released] {
            assert!(forward_key_to_imgui(
                &context,
                Some(0x0D),
                state == ElementState::Pressed,
                true,
            ));
            context
                .io_mut()
                .add_key_event(dear_imgui_rs::Key::Enter, state == ElementState::Pressed);
        }
        chat_frame(&mut context, &mut chat);
        assert!(chat.text.is_empty(), "the second Enter is empty");
        assert!(chat.submitted, "the empty Enter still submits");
        assert!(
            !chat.input_active,
            "an empty Enter submits and releases the chat input"
        );
        chat_frame(&mut context, &mut chat); // settle before the user's Tab

        let forwarded = if old_forwarding {
            true
        } else {
            forward_key_to_imgui(&context, Some(0x09), true, true)
        };
        let wants_tab = crate::modhost::ui::input::wants_key_capture(
            context.io().want_capture_keyboard(),
            Some(0x09),
            false,
            true,
        );
        let mut capture = Capture::default();
        let tab_button = Button::Key(winit::keyboard::PhysicalKey::Code(
            winit::keyboard::KeyCode::Tab,
        ));
        assert_eq!(
            capture.press(tab_button, wants_tab),
            Owner::Game,
            "gameplay must own the Tab press"
        );
        let game_keeps_tab = !wants_tab;
        if forwarded {
            context
                .io_mut()
                .add_key_event(dear_imgui_rs::Key::Tab, true);
        }
        chat_frame(&mut context, &mut chat); // tabbing request
        chat_frame(&mut context, &mut chat); // activation applies to the item
        (forwarded, game_keeps_tab, chat.input_active)
    }

    #[test]
    fn host_runtime_empty_chat_enter_then_tab_targets_without_refocusing() {
        let (forwarded, game_keeps_tab, focused_after) = replay_enter_enter_tab(false);
        assert!(!forwarded, "an unclaimed Tab must not reach ImGui");
        assert!(game_keeps_tab, "gameplay must own the Tab press");
        assert!(
            !focused_after,
            "Tab must not re-focus the chat input after an empty Enter"
        );

        // Negative control: the old unconditional hand-off reproduces the bug.
        let (old_forwarded, _, old_focused) = replay_enter_enter_tab(true);
        assert!(old_forwarded);
        assert!(
            old_focused,
            "old routing must let Tab move ImGui's text focus into the chat"
        );
    }

    #[test]
    fn host_runtime_focused_chat_input_still_receives_tab_and_typing() {
        let mut context = headless_imgui_context();
        let mut chat = ChatProbe::default();
        chat_frame(&mut context, &mut chat);
        chat.focus_requested = true;
        chat_frame(&mut context, &mut chat);
        chat_frame(&mut context, &mut chat);
        chat_frame(&mut context, &mut chat); // capture state catches up
        assert!(chat.input_active);
        assert!(
            context.io().want_capture_keyboard(),
            "an owned text field captures the keyboard"
        );

        context.io_mut().add_input_character('x');
        chat_frame(&mut context, &mut chat);
        assert!(
            chat.text.ends_with('x'),
            "typing still reaches the focused field: {:?}",
            chat.text
        );

        assert!(
            forward_key_to_imgui(&context, Some(0x09), true, true),
            "a Tab owned by the focused field still reaches ImGui"
        );
        context
            .io_mut()
            .add_key_event(dear_imgui_rs::Key::Tab, true);
        chat_frame(&mut context, &mut chat);
        assert!(chat.input_active, "the field keeps the keyboard");
    }

    #[test]
    fn host_runtime_reopens_same_context_after_prepare_render_failure() {
        assert_failure_reopen(RenderFault::PrepareRender);
    }

    #[test]
    fn host_runtime_reopens_same_context_after_renderer_consumer_failure() {
        assert_failure_reopen(RenderFault::RendererConsumer);
    }

    #[test]
    fn host_runtime_post_render_failure_cleanup_is_idempotent() {
        assert_failure_reopen(RenderFault::AfterRender);
    }

    fn assert_failure_reopen(fault: RenderFault) {
        let root = Scratch::new();
        let config = Scratch::new();
        root.native(r#"
            frames=(frames or 0)+1
            SERVICES.test_hold_health('runtime recovery')
            if frames>=2 then
                eqoa.imgui.GetBackgroundDrawList():AddLine(eqoa.imgui.vec2(128,0),eqoa.imgui.vec2(128,192),eqoa.imgui.GetColorU32(0,1,0,1),4)
            end
            SERVICES.register_callback(SERVICES.callback_type.Save,function() return {[1]=frames} end)
        "#);
        let instance = wgpu::Instance::default();
        let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("SKIP host_runtime recovery GPU prerequisite: {e}");
                return;
            }
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut context = Context::create();
        context.set_ini_filename::<PathBuf>(None).unwrap();
        let original_context = unsafe { sys::igGetCurrentContext() };
        let renderer = Rc::new(RefCell::new(
            WgpuRenderer::new(
                WgpuInitInfo::new(
                    device.clone(),
                    queue.clone(),
                    wgpu::TextureFormat::Rgba8Unorm,
                ),
                &mut context,
            )
            .unwrap(),
        ));
        let mut manager = Manager::new(
            root.0.clone(),
            Some(config.0.clone()),
            &device,
            &queue,
            renderer.clone(),
        );
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("recovery readback"),
            size: wgpu::Extent3d {
                width: 256,
                height: 192,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        context.io_mut().set_delta_time(1.0 / 60.0);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut plan = FramePlan::collect(Vec::new(), None);
        plan.fault = Some(fault);
        let snapshot = Snapshot {
            in_game: true,
            health: crate::modhost::ui::claims::HealthSnapshot::new(true, 1, 100),
            ..Default::default()
        };
        let error = render_managed(
            &mut context,
            &renderer,
            &mut manager,
            &mut encoder,
            &view,
            snapshot,
            plan,
            None,
        )
        .err()
        .expect("injection must fail actual common helper");
        assert!(error.starts_with("injected"), "unexpected failure: {error}");
        assert!(!manager.health_hidden());
        assert!(
            !crate::modhost::ui::hud_claims::published_health_hidden(),
            "failed overlay cannot leave health hidden"
        );
        queue.submit([encoder.finish()]);
        // This also closes a leaked frame before panicking in the RED run,
        // avoiding an unsafe native NewFrame assertion in the test process.
        assert!(
            !context.end_frame(),
            "{fault:?} left a native ImGui frame open"
        );
        assert!(!context.end_frame(), "cleanup must remain idempotent");
        assert_eq!(unsafe { sys::igGetCurrentContext() }, original_context);

        // Reopen on the SAME Context/manager/backend. The injected failure ran
        // entry once; this frame must run it again, not trip awaiting_render.
        let mut encoder = device.create_command_encoder(&Default::default());
        render_managed(
            &mut context,
            &renderer,
            &mut manager,
            &mut encoder,
            &view,
            snapshot,
            FramePlan::collect(vec![Action::Save("a".into())], None),
            None,
        )
        .unwrap();
        assert!(manager.health_hidden());
        assert!(crate::modhost::ui::hud_claims::published_health_hidden());
        assert!(!context.end_frame());
        assert_eq!(unsafe { sys::igGetCurrentContext() }, original_context);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256 * 192 * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256 * 4),
                    rows_per_image: Some(192),
                },
            },
            target.size(),
        );
        queue.submit([encoder.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| send.send(r).unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let pixels = buffer.slice(..).get_mapped_range().unwrap();
        let pixel = &pixels[(8 * 256 + 128) * 4..][..4];
        assert!(
            pixel[0] < 30 && pixel[1] > 220 && pixel[2] < 30,
            "same-context reopened frame must really render green: {pixel:?}"
        );
        let addon = discover(&root.0).addons.remove(0);
        let lua = Lua::new();
        let saved = Storage::new(Some(config.0.clone()))
            .load_profile(&Storage::key(&addon).unwrap(), &lua)
            .unwrap()
            .unwrap();
        assert_eq!(
            saved.as_table().unwrap().get::<i32>(1).unwrap(),
            1,
            "queued Save must execute on recovered boundary after first entry"
        );
        assert!(
            !manager
                .diagnostics()
                .iter()
                .any(|d| d.message.contains("after_render is required")),
            "failure path must retire the previous manager frame before reopening"
        );
        manager.shutdown();
        assert!(!crate::modhost::ui::hud_claims::published_health_hidden());
    }

    #[test]
    fn host_runtime_real_settings_panel_and_physical_final_target_at_scene_x2_x4() {
        let root = Scratch::new();
        let config = Scratch::new();
        root.native(r#"
            SERVICES.register_callback(SERVICES.callback_type.Settings,function() settings=(settings or 0)+1;eqoa.imgui.Text('settings body') end)
            SERVICES.register_callback(SERVICES.callback_type.Save,function() return {[1]=settings or 0} end)
            eqoa.events.on('render', function()
                local w,h=eqoa.imgui.GetDisplaySize()
                assert(w==256 and h==192,'overlay dimensions must be final physical client area')
                eqoa.imgui.GetBackgroundDrawList():AddLine(eqoa.imgui.vec2(w/2,0),eqoa.imgui.vec2(w/2,h),eqoa.imgui.GetColorU32(0,1,0,1),4)
            end)
        "#);
        let instance = wgpu::Instance::default();
        let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("SKIP host_runtime GPU prerequisite: {e}");
                return;
            }
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut context = Context::create();
        context.set_ini_filename::<PathBuf>(None).unwrap();
        let renderer = Rc::new(RefCell::new(
            WgpuRenderer::new(
                WgpuInitInfo::new(
                    device.clone(),
                    queue.clone(),
                    wgpu::TextureFormat::Rgba8Unorm,
                ),
                &mut context,
            )
            .unwrap(),
        ));
        let mut manager = Manager::new(
            root.0.clone(),
            Some(config.0.clone()),
            &device,
            &queue,
            renderer.clone(),
        );
        let descriptor = |width, height| wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        };
        let target = device.create_texture(&descriptor(256, 192));
        let view = target.create_view(&Default::default());
        for (index, scale) in [2, 4, 4].into_iter().enumerate() {
            // Simulate the scene's supersampled attachment; the common overlay
            // helper must consume only the final resolved attachment below.
            let _scene = device.create_texture(&descriptor(256 * scale, 192 * scale));
            context.io_mut().set_delta_time(1.0 / 60.0);
            let actions = match index {
                1 => vec![Action::Settings("a".into())],
                2 => vec![Action::Save("a".into()), Action::CloseSettings],
                _ => Vec::new(),
            };
            let mut encoder = device.create_command_encoder(&Default::default());
            render_managed(
                &mut context,
                &renderer,
                &mut manager,
                &mut encoder,
                &view,
                Snapshot::default(),
                FramePlan::collect(actions, None),
                None,
            )
            .unwrap();
            queue.submit([encoder.finish()]);
        }
        let window = unsafe { sys::igFindWindowByName(c"Addon settings: a".as_ptr()) };
        assert!(
            !window.is_null(),
            "selected callback must have a deliberate host settings window"
        );
        let addon = discover(&root.0).addons.remove(0);
        let lua = Lua::new();
        let saved = Storage::new(Some(config.0.clone()))
            .load_profile(&Storage::key(&addon).unwrap(), &lua)
            .unwrap()
            .unwrap();
        assert_eq!(
            saved.as_table().unwrap().get::<i32>(1).unwrap(),
            1,
            "settings callback must execute exactly once in selected body"
        );
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256 * 192 * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256 * 4),
                    rows_per_image: Some(192),
                },
            },
            target.size(),
        );
        queue.submit([encoder.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| send.send(r).unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let pixels = buffer.slice(..).get_mapped_range().unwrap();
        let green = |x: usize| {
            let i = (8 * 256 + x) * 4;
            pixels[i] < 30 && pixels[i + 1] > 220 && pixels[i + 2] < 30
        };
        assert!(
            green(128),
            "overlay center stays at physical x128 after scene x2/x4"
        );
        manager.shutdown();
    }

    #[test]
    fn host_runtime_windows_hidden_during_menus_and_preserved() {
        let root = Scratch::new();
        let config = Scratch::new();
        root.native(
            r#"
            if not registered then
                registered = true
                SERVICES.register_callback(SERVICES.callback_type.Settings, function()
                    eqoa.imgui.Text("settings body")
                end)
            end
        "#,
        );
        let instance = wgpu::Instance::default();
        let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("SKIP host_runtime_windows_hidden_during_menus_and_preserved: {e}");
                return;
            }
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut context = Context::create();
        context.set_ini_filename::<PathBuf>(None).unwrap();
        let renderer = Rc::new(RefCell::new(
            WgpuRenderer::new(
                WgpuInitInfo::new(
                    device.clone(),
                    queue.clone(),
                    wgpu::TextureFormat::Rgba8Unorm,
                ),
                &mut context,
            )
            .unwrap(),
        ));
        let mut manager = Manager::new(
            root.0.clone(),
            Some(config.0.clone()),
            &device,
            &queue,
            renderer.clone(),
        );
        let descriptor = |width, height| wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        };
        let target = device.create_texture(&descriptor(256, 192));
        let view = target.create_view(&Default::default());

        // Frame 0: discover/enable addon "a"
        context.io_mut().set_delta_time(1.0 / 60.0);
        let mut encoder = device.create_command_encoder(&Default::default());
        render_managed(
            &mut context,
            &renderer,
            &mut manager,
            &mut encoder,
            &view,
            Snapshot::default(),
            FramePlan::collect(Vec::new(), None),
            None,
        )
        .unwrap();
        queue.submit([encoder.finish()]);

        // Frame 1: Normal gameplay, open controls and select settings for "a"
        context.io_mut().set_delta_time(1.0 / 60.0);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut plan1 = FramePlan::collect(vec![Action::Settings("a".into())], None);
        plan1.controls = Some(true);
        let snap_normal = Snapshot::default();
        let state1 = render_managed(
            &mut context,
            &renderer,
            &mut manager,
            &mut encoder,
            &view,
            snap_normal,
            plan1,
            None,
        )
        .unwrap();
        queue.submit([encoder.finish()]);
        assert!(state1.open, "controls must be open");
        assert_eq!(
            state1.settings,
            Some("a".into()),
            "settings 'a' must be selected"
        );
        let w_settings = unsafe { sys::igFindWindowByName(c"Addon settings: a".as_ptr()) };
        assert!(!w_settings.is_null());
        assert!(
            unsafe { (*w_settings).BeginCount > 0 },
            "settings window must be drawn in gameplay"
        );
        let w_controls = unsafe { sys::igFindWindowByName(c"Addons".as_ptr()) };
        assert!(!w_controls.is_null());
        assert!(
            unsafe { (*w_controls).BeginCount > 0 },
            "controls window must be drawn in gameplay"
        );

        // Frame 2: Menu mode active (snapshot.start_menu = true)
        // Windows should NOT be drawn, but state (open, settings) must be preserved!
        context.io_mut().set_delta_time(1.0 / 60.0);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut plan2 = FramePlan::collect(Vec::new(), state1.settings.clone());
        plan2.controls = Some(state1.open);
        let mut snap_menu = Snapshot::default();
        snap_menu.start_menu = true;
        let state2 = render_managed(
            &mut context,
            &renderer,
            &mut manager,
            &mut encoder,
            &view,
            snap_menu,
            plan2,
            None,
        )
        .unwrap();
        queue.submit([encoder.finish()]);
        assert!(state2.open, "open state preserved across menu mode");
        assert_eq!(
            state2.settings,
            Some("a".into()),
            "selected settings preserved across menu mode"
        );
        assert_eq!(
            unsafe { (*w_settings).BeginCount },
            0,
            "settings window must NOT be drawn while start_menu is true"
        );
        assert_eq!(
            unsafe { (*w_controls).BeginCount },
            0,
            "controls window must NOT be drawn while start_menu is true"
        );

        // Frame 3: Menu closed, normal gameplay resumes
        // Windows resume rendering!
        context.io_mut().set_delta_time(1.0 / 60.0);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut plan3 = FramePlan::collect(Vec::new(), state2.settings.clone());
        plan3.controls = Some(state2.open);
        let state3 = render_managed(
            &mut context,
            &renderer,
            &mut manager,
            &mut encoder,
            &view,
            snap_normal,
            plan3,
            None,
        )
        .unwrap();
        queue.submit([encoder.finish()]);
        assert!(state3.open);
        assert_eq!(state3.settings, Some("a".into()));
        assert!(
            unsafe { (*w_settings).BeginCount > 0 },
            "settings window must resume being drawn"
        );
        assert!(
            unsafe { (*w_controls).BeginCount > 0 },
            "controls window must resume being drawn"
        );

        manager.shutdown();
    }


    #[test]
    fn host_runtime_imgui_ini_window_settings_persistence() {
        let instance = wgpu::Instance::default();
        let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("SKIP host_runtime GPU prerequisite: {e}");
                return;
            }
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let format = wgpu::TextureFormat::Rgba8Unorm;

        let root = Scratch::new();
        let config = Scratch::new();
        // the Default profile holds a saved layout (nothing older is imported)
        let legacy_ini = "[Window][ChatWindow]\nPos=33,44\nSize=80,80\nCollapsed=0\n\n";
        {
            let store = crate::modhost::profiles::Store::new(Some(config.0.clone()));
            let mut doc = store.ensure_default(&[]).unwrap();
            doc.layout = legacy_ini.into();
            store.write("Default", &doc).unwrap();
        }

        let paths = Paths::select(root.0.clone(), None, Some(config.0.clone()));

        // Closing before NewFrame must not replace a migrated layout with an
        // empty, never-used Context (e.g. a platform preparation failure).
        let mut cold = Runtime::new(paths.clone());
        cold.launch_headless(&device, &queue, format).unwrap();
        cold.shutdown();
        assert_eq!(
            crate::modhost::profiles::Store::new(Some(config.0.clone()))
                .read("Default")
                .unwrap()
                .layout,
            legacy_ini
        );

        let mut runtime = Runtime::new(paths.clone());
        runtime.launch_headless(&device, &queue, format).unwrap();
        // Default is a normal editable profile.
        if let Some(Graphics::Managed(active)) = runtime.graphics.as_mut() {
            active
                .manager
                .queue_profile(crate::modhost::manager::ProfileAction::Load("Default".into()));
        }
        runtime.step_frame_headless(|ui| {
            ui.window("ChatWindow")
                .position([250.0, 180.0], dear_imgui_rs::Condition::Always)
                .size([320.0, 240.0], dear_imgui_rs::Condition::Always)
                .build(|| {});
        });
        runtime.shutdown();
        let ini_text = crate::modhost::profiles::Store::new(Some(config.0.clone()))
            .read("Default")
            .unwrap()
            .layout;
        assert!(ini_text.contains("[Window][ChatWindow]"));
        assert!(ini_text.contains("Pos=250,180"));
        assert!(ini_text.contains("Size=320,240"));

        // Recreate runtime with same config dir: window position/size should be restored
        let mut runtime2 = Runtime::new(paths);
        runtime2.launch_headless(&device, &queue, format).unwrap();
        let mut observed_pos = [0.0, 0.0];
        let mut observed_size = [0.0, 0.0];
        runtime2.step_frame_headless(|ui2| {
            ui2.window("ChatWindow")
                .position([10.0, 10.0], dear_imgui_rs::Condition::FirstUseEver)
                .size([100.0, 100.0], dear_imgui_rs::Condition::FirstUseEver)
                .build(|| {
                    observed_pos = ui2.window_pos();
                    observed_size = ui2.window_size();
                });
        });
        runtime2.shutdown();
        assert_eq!(
            observed_pos,
            [250.0, 180.0],
            "window position must be restored from the active bundle"
        );
        assert_eq!(
            observed_size,
            [320.0, 240.0],
            "window size must be restored from the active bundle"
        );

        // Tolerating missing ini file
        let missing_config = Scratch::new();
        let mut runtime_missing = Runtime::new(Paths::select(
            root.0.clone(),
            None,
            Some(missing_config.0.clone()),
        ));
        runtime_missing
            .launch_headless(&device, &queue, format)
            .unwrap();
        let mut observed_pos = [0.0, 0.0];
        runtime_missing.step_frame_headless(|ui| {
            ui.window("MissingTest")
                .position([15.0, 25.0], dear_imgui_rs::Condition::FirstUseEver)
                .build(|| {
                    observed_pos = ui.window_pos();
                });
        });
        runtime_missing.shutdown();
        assert_eq!(observed_pos, [15.0, 25.0]);

        // An older client's layout file is not read, so a corrupt one is of no concern
        let corrupt_config = Scratch::new();
        let corrupt_ini = corrupt_config.0.join("addons").join("imgui.ini");
        fs::create_dir_all(corrupt_ini.parent().unwrap()).unwrap();
        fs::write(&corrupt_ini, b"INVALID GARBAGE ::: [[[ == \x00\xFF\xFE\xFD").unwrap();
        let mut runtime_corrupt = Runtime::new(Paths::select(
            root.0.clone(),
            None,
            Some(corrupt_config.0.clone()),
        ));
        runtime_corrupt
            .launch_headless(&device, &queue, format)
            .unwrap();
        let mut observed_pos = [0.0, 0.0];
        runtime_corrupt.step_frame_headless(|ui| {
            ui.window("CorruptTest")
                .position([35.0, 45.0], dear_imgui_rs::Condition::FirstUseEver)
                .build(|| {
                    observed_pos = ui.window_pos();
                });
        });
        runtime_corrupt.shutdown();
        assert_eq!(observed_pos, [35.0, 45.0]);
        assert_eq!(
            fs::read(&corrupt_ini).unwrap(),
            b"INVALID GARBAGE ::: [[[ == \x00\xFF\xFE\xFD"
        );
        assert!(
            corrupt_config.0.join("addons/profiles/Default.json").exists(),
            "an older layout file is not read, whatever it holds: the Default is made as usual"
        );
        let layout = crate::modhost::profiles::Store::new(Some(corrupt_config.0.clone())).read("Default").unwrap().layout;
        assert!(layout.contains("[Window][CorruptTest]") && !layout.contains("GARBAGE"), "it carries the session's windows, nothing of the older file: {layout}");

        // EQOA_CONFIG redirection
        let custom_config = Scratch::new();
        let custom_ini = custom_config.0.join("addons").join("imgui.ini");
        let prev_config = std::env::var_os("EQOA_CONFIG");
        unsafe {
            std::env::set_var("EQOA_CONFIG", custom_config.0.as_os_str());
        }
        let mut runtime_env = Runtime::from_env();
        runtime_env
            .launch_headless(&device, &queue, format)
            .unwrap();
        if let Some(Graphics::Managed(active)) = runtime_env.graphics.as_mut() {
            active
                .manager
                .queue_profile(crate::modhost::manager::ProfileAction::Load("Default".into()));
        }
        runtime_env.step_frame_headless(|ui| {
            ui.window("RedirectionWindow")
                .position([99.0, 88.0], dear_imgui_rs::Condition::Always)
                .size([111.0, 222.0], dear_imgui_rs::Condition::Always)
                .build(|| {});
        });
        runtime_env.shutdown();
        unsafe {
            match prev_config {
                Some(val) => std::env::set_var("EQOA_CONFIG", val),
                None => std::env::remove_var("EQOA_CONFIG"),
            }
        }
        assert!(
            !custom_ini.exists(),
            "named profiles must not create a global imgui.ini"
        );
        let text = crate::modhost::profiles::Store::new(Some(custom_config.0.clone()))
            .read("Default")
            .unwrap()
            .layout;
        assert!(text.contains("[Window][RedirectionWindow]"));
        assert!(
            !std::path::Path::new("imgui.ini").exists(),
            "Must never write into game working dir"
        );
        assert!(
            !root.0.join("imgui.ini").exists(),
            "Must never write into mods dir"
        );
    }

    #[test]
    fn manager_labels_come_from_manifest_declarations() {
        assert_eq!(replacement_labels(&[], true), [None, None, None]);
        assert_eq!(
            replacement_labels(&["bank".into(), "spellbook".into(), "loot".into(), "bank".into()], true),
            [
                Some("Replaces game windows: Bank, Loot".into()),
                Some("Not replaceable in this version: Abilities".into()),
                None,
            ]
        );
        assert_eq!(
            replacement_labels(&["hud.target".into()], true),
            [Some("Replaces game windows: Target frame".into()), None, None]
        );
        assert!(declares_dialog_actions(&[
            "eqoa.actions.dialog_answer".into()
        ]));
        assert!(declares_dialog_actions(&["eqoa.actions.*".into()]));
        assert!(!declares_dialog_actions(&["eqoa.actions.talk".into()]));
        assert!(declares_dialog_actions(&["eqoa.actions.activate_row".into()]));
    }

    /// Only the player's own, first (not repeated, not synthetic) Enter or arrow answers the question
    /// a mod's destroy or drop-quest put to them. The negative control is the same press made synthetic or a
    /// repeat: it answers nothing, and goes on to the game as any key does.
    #[test]
    fn the_question_takes_only_the_players_own_key_press() {
        use crate::modhost::api::confirm;
        confirm_reset();
        let mut runtime = Runtime::new(Paths::select(PathBuf::new(), None, None));
        let open = || {
            confirm::open(1, "mod", None, confirm::Act::DropQuest { index: 1, title: "Bat Eyes".into(), stamp: 1, revision: 1 }, "Drop?".into(), 0)
                .unwrap();
        };
        let enter = Key::Named(NamedKey::Enter);
        let right = Key::Named(NamedKey::ArrowRight);
        let mut route = |runtime: &mut Runtime, key: &Key, down: bool, repeat: bool, synthetic: bool| {
            runtime.route_key(
                KeyRoute { button: Button::ScriptedKey(78), logical: key, down, repeat, synthetic, base: None },
                true,
                false,
            )
        };
        open();
        // a synthetic Right and a repeated Right choose nothing; neither does a key release
        assert!(!route(&mut runtime, &right, true, false, true), "synthetic");
        assert!(!route(&mut runtime, &right, true, true, false), "repeat");
        assert!(!route(&mut runtime, &right, false, false, false), "release");
        assert!(!confirm::current_for_test().unwrap().yes);
        // and a synthetic Enter on the starting No (or after the player chose Yes) answers nothing
        assert!(route(&mut runtime, &right, true, false, false), "the player's own Right is taken");
        assert!(confirm::current_for_test().unwrap().yes);
        assert!(!route(&mut runtime, &enter, true, false, true), "a synthetic Enter is not an answer");
        assert!(!route(&mut runtime, &enter, true, true, false), "a repeated Enter is not an answer");
        assert!(confirm::is_open() && confirm::take_answered().is_empty());
        // the player's own Enter answers it
        assert!(route(&mut runtime, &enter, true, false, false));
        assert_eq!(confirm::take_answered().len(), 1);
        assert!(!confirm::is_open());
        // control: with no question up the same key is the game's
        assert!(!route(&mut runtime, &enter, true, false, false));
        confirm_reset();
    }

    fn confirm_reset() {
        crate::modhost::api::confirm::reset_for_test();
    }

    #[test]
    fn addons_ui_labels_autonomous_action_capabilities() {
        assert_eq!(
            autonomous_action_label(&["eqoa.inventory.get".into(), "eqoa.actions.*".into()]).as_deref(),
            Some("Actions: can act on its own (all actions)")
        );
        assert_eq!(
            autonomous_action_label(&[
                "eqoa.actions.loot".into(),
                "eqoa.actions.sell".into(),
                "eqoa.actions.bank_move".into(),
            ])
            .as_deref(),
            Some("Actions: can act on its own (loot, sell, bank_move)")
        );
        assert_eq!(
            autonomous_action_label(&["eqoa.actions.open_chat_line".into()]).as_deref(),
            Some("Actions: can act on its own (open your chat line with a text in it (you still press Enter to send it))")
        );
        assert_eq!(
            autonomous_action_label(&["eqoa.player.stats".into(), "eqoa.hud.text".into()]),
            None
        );
    }
}
