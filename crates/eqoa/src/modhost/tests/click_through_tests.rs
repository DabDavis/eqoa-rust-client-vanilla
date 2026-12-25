//! Click-through: one click goes to the front-most window under the pointer and to nothing behind it. Two real
//! bundled mods (Spellbook, Quest Journal) overlap in the middle of the screen; a scratch mod draws a real ImGui
//! window. Each test has a control that runs the same steps with the window order switched off
//! (`pointer_api::set_legacy_for_test`: the behaviour before windows had an order) and sees the click-through.
use crate::modhost::ui::imgui::Bridge;
use crate::modhost::vm::discovery::DiscoveredAddon;
use crate::modhost::vm::host::Host;
use crate::modhost::api::events as native_events;
use crate::modhost::ui::pointer as pointer_api;
use crate::modhost::ui::pointer_order;
use crate::modhost::api::window_sessions as ws;
use dear_imgui_rs::Context;
use std::path::PathBuf;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};

/// The window the tests run in (the HUD frame, where the bundled windows draw at scale 1).
const SIZE: (u32, u32) = (640, 448);

struct Mod {
    host: Host,
    bridge: Bridge,
    vm: u64,
    dir: Option<PathBuf>,
}

impl Mod {
    fn scratch(name: &str, source: &str) -> Mod {
        let dir = std::env::temp_dir().join(format!("eqoa-click-through-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.lua"), source).unwrap();
        let dir = dir.canonicalize().unwrap();
        let addon = DiscoveredAddon {
            id: name.into(),
            name: name.into(),
            entry: dir.join("main.lua"),
            script_root: dir.clone(),
            package_root: dir.clone(),
            module_dirs: vec![dir.clone()],
            resource_dirs: vec![dir.clone()],
            api: Some("eqoa/1".into()),
            capabilities_declared: true,
            requested_capabilities: ["eqoa.events.on", "eqoa.imgui", "eqoa.input.pointer", "eqoa.input.claim_pointer"]
                .iter()
                .map(|c| c.to_string())
                .collect(),
            extensions: Default::default(),
            initially_enabled: false,
            mods_root: None,
        };
        Self::start(addon, Some(dir))
    }
    fn start(addon: DiscoveredAddon, dir: Option<PathBuf>) -> Mod {
        let host = Host::for_addon(&addon).unwrap();
        let bridge = Bridge::install(&host).unwrap();
        host.run_addon(&addon).unwrap();
        let vm = native_events::bus(&host.lua).borrow().vm;
        Mod { host, bridge, vm, dir }
    }
    fn clicks(&self) -> usize {
        native_events::pending_pointer_events(&self.host)
    }
    fn lua_bool(&self, code: &str) -> bool {
        self.host.lua.load(code).eval().unwrap()
    }
}

impl Drop for Mod {
    fn drop(&mut self) {
        native_events::clear(&self.host);
        if let Some(dir) = &self.dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// One frame the way the runtime draws it, every mod in turn; the name of the window ImGui says the pointer is
/// on, as the mods saw it while they drew.
fn frame(mods: &[&Mod], context: &mut Context) -> String {
    let ui = context.frame();
    let mut hovered = String::new();
    crate::modhost::overlay::with_question_on_top(ui, || {
        for m in mods {
            // a mod whose drawing faults is reported as failed to the manager; here the frame goes on
            let _ = m.bridge.invoke(|| {
                native_events::dispatch(&m.host)?;
                native_events::render(&m.host)
            });
        }
        hovered = hovered_window();
    });
    drop(context.render_legacy());
    hovered
}

fn frames(mods: &[&Mod], context: &mut Context, n: usize) {
    for _ in 0..n {
        frame(mods, context);
    }
}

fn hovered_window() -> String {
    unsafe {
        let g = dear_imgui_rs::sys::igGetCurrentContext();
        let w = (*g).HoveredWindow;
        if w.is_null() { String::new() } else { std::ffi::CStr::from_ptr((*w).Name).to_string_lossy().into_owned() }
    }
}

/// Where a window is in ImGui's display order (higher is in front).
fn z(name: &str) -> usize {
    let cname = std::ffi::CString::new(name).unwrap();
    let id = unsafe {
        let w = dear_imgui_rs::sys::igFindWindowByName(cname.as_ptr());
        assert!(!w.is_null(), "{name} was drawn");
        (*w).ID
    };
    pointer_order::z_of(id).unwrap_or_else(|| panic!("{name} is in ImGui's window list"))
}

fn rect(vm: u64) -> [f32; 4] {
    let claims = pointer_api::claim_rects_for_test(vm);
    assert!(!claims.is_empty(), "the mod claimed its window");
    claims[0]
}

fn inside(r: &[f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]
}

/// A point on the screen that `keep` accepts and `reject` refuses, found on a coarse grid.
fn find_point(keep: impl Fn(f32, f32) -> bool) -> (f32, f32) {
    for y in (0..SIZE.1).step_by(4) {
        for x in (0..SIZE.0).step_by(4) {
            if keep(x as f32 + 0.5, y as f32 + 0.5) {
                return (x as f32 + 0.5, y as f32 + 0.5);
            }
        }
    }
    panic!("no such point on the screen");
}

fn move_to(x: f32, y: f32, context: &mut Context) {
    pointer_api::observe(
        &WindowEvent::CursorMoved {
            device_id: DeviceId::dummy(),
            position: winit::dpi::PhysicalPosition::new(x as f64, y as f64),
        },
        SIZE,
    );
    context.io_mut().add_mouse_pos_event([x, y]);
}

/// A left press at the pointer; `true` when the claim kept it from the game.
fn press(x: f32, y: f32, context: &mut Context) -> bool {
    press_button(x, y, MouseButton::Left, context)
}

fn press_button(x: f32, y: f32, button: MouseButton, context: &mut Context) -> bool {
    move_to(x, y, context);
    pointer_api::observe(
        &WindowEvent::MouseInput { device_id: DeviceId::dummy(), state: ElementState::Pressed, button },
        SIZE,
    )
}

fn wheel(x: f32, y: f32, context: &mut Context) {
    move_to(x, y, context);
    pointer_api::observe(
        &WindowEvent::MouseWheel {
            device_id: DeviceId::dummy(),
            delta: winit::event::MouseScrollDelta::LineDelta(0.0, 1.0),
            phase: winit::event::TouchPhase::Moved,
        },
        SIZE,
    );
}

/// Drain what the mods were told, as the runtime's dispatch does.
fn deliver(mods: &[&Mod]) {
    for m in mods {
        native_events::dispatch(&m.host).unwrap();
    }
}






/// A mod window ImGui itself draws and hit-tests (no layer, real title bar and input). Its place is read from the
/// globals `wx, wy, ww, wh` every frame, so a test can put it where the claimed window it uses is.
const IMGUI_WINDOW: &str = r#"
    local ui = eqoa.imgui
    wx, wy, ww, wh = 20, 20, 200, 200
    eqoa.events.on("render", function()
        ui.SetNextWindowPos(wx, wy, eqoa.imgui.Cond.Always)
        ui.SetNextWindowSize(ww, wh, eqoa.imgui.Cond.Always)
        ui.Begin("click_through_imgui_window", true, eqoa.imgui.WindowFlags.NoSavedSettings + eqoa.imgui.WindowFlags.NoMove + eqoa.imgui.WindowFlags.NoResize)
        hovered = ui.IsWindowHovered()
        ui.Button("hold")
        ui.End()
    end)
"#;

/// Puts the scratch ImGui window where it overlaps the right edge of the claimed rectangle `book` by 60 pixels
/// and sticks out beyond it (`beyond`: whether it starts past the edge instead), and returns its rectangle.
fn place(window: &Mod, book: &[f32; 4], beyond: bool) -> [f32; 4] {
    let r = if beyond {
        [book[0] + book[2] + 10.0, book[1] + 60.0, 150.0, 100.0]
    } else {
        [book[0] + book[2] - 60.0, book[1] + 100.0, 200.0, 200.0]
    };
    window
        .host
        .lua
        .load(format!("wx, wy, ww, wh = {}, {}, {}, {}", r[0], r[1], r[2], r[3]))
        .exec()
        .unwrap();
    r
}





// one press does one thing (keys and Escape in mod windows), on the same two real windows

// h: a click on a mod window in front of the client's own window is the mod window's alone
include!("window_order_tests.rs");
