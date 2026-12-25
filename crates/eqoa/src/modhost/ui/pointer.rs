//! Window pointer observations and frame-lived addon rectangle claims.
use crate::modhost::vm::host::Host;
use crate::modhost::api::{bind, error};
use crate::modhost::api::core::{CORE};
use mlua::{Result, Table, Value};
use serde_json::json;
use std::{cell::RefCell, collections::BTreeMap};
/// One claimed rectangle. `win` is the ImGui window the mod was building when it claimed (its layer), which
/// gives the claim its place in the one display order every mod window shares (`pointer_order`); `seq` orders
/// claims made outside a window.
#[derive(Clone, Copy)]
struct Claim {
    r: [f32; 4],
    win: Option<u32>,
    seq: u64,
}
#[derive(Default)]
struct Pointer {
    at: [f32; 2],
    inside: bool,
    claims: BTreeMap<u64, (u64, Vec<Claim>)>,
    wheels: BTreeMap<u64, f32>,
    next_seq: u64,
}
fn hit(r: &[f32; 4], x: f64, y: f64) -> bool {
    x >= r[0] as f64 && x <= (r[0] + r[2]) as f64 && y >= r[1] as f64 && y <= (r[1] + r[3]) as f64
}
/// The front-most live claim holding a point: whose it is and where it sits in the display order.
struct Front {
    vm: u64,
    win: Option<u32>,
    z: Option<usize>,
}
/// The render frame now (not for use while `CORE` is borrowed: an event being emitted carries its own frame).
fn now() -> u64 {
    CORE.with(|c| c.borrow().frame)
}
fn front_claim(frame: u64, x: f64, y: f64) -> Option<Front> {
    let found = POINTER.with(|p| {
        let p = p.borrow();
        if !p.inside {
            return None;
        }
        Some(
            p.claims
                .iter()
                .filter(|(_, (f, _))| frame.saturating_sub(*f) <= 1)
                .flat_map(|(vm, (_, cs))| cs.iter().map(move |c| (*vm, *c)))
                .filter(|(_, c)| hit(&c.r, x, y))
                .map(|(vm, c)| (vm, c.win, c.seq))
                .collect::<Vec<_>>(),
        )
    });
    let found = found?;
    // the order of ImGui's windows is read once the claims are out of the cell (it holds no pointer state)
    found
        .into_iter()
        .map(|(vm, win, seq)| (win.and_then(crate::modhost::ui::pointer_order::z_of), seq, vm, win))
        .max_by_key(|(z, seq, _, _)| (*z, *seq))
        .map(|(z, _, vm, win)| Front { vm, win, z })
}
/// The place in display order of the front-most claim under the pointer, when ImGui knows its window.
pub(in crate::modhost) fn front_claim_z(x: f32, y: f32) -> Option<usize> {
    front_claim(now(), x as f64, y as f64).and_then(|f| f.z)
}
/// The pointer's place when it is inside the window.
pub(in crate::modhost) fn pointer_at() -> Option<[f32; 2]> {
    POINTER.with(|p| {
        let p = p.borrow();
        p.inside.then_some(p.at)
    })
}
/// `true` when a real ImGui window is drawn in front of the claimed window `front` at the point (ImGui owns it).
fn real_window_in_front(front: &Front, x: f64, y: f64) -> bool {
    crate::modhost::ui::pointer_order::front_real_window_z(x as f32, y as f32)
        .is_some_and(|real| front.z.is_none_or(|z| real > z))
}
/// Whether `vm` is behind another window at a point: a window in front (another mod's claimed window, or a real
/// ImGui window) is the one the pointer is on, so this mod gets no click, wheel or hover there. A point no mod
/// claimed is nobody's.
pub(crate) fn covered(frame: u64, vm: u64, x: f64, y: f64) -> bool {
    !legacy() && front_claim(frame, x, y).is_some_and(|f| f.vm != vm || real_window_in_front(&f, x, y))
}
/// Whether a pointer event is delivered to `vm`: all other events always are. `frame` is the event's own (it is
/// asked while the event is being emitted, so the core's cell is not read here).
pub(crate) fn delivers(name: &str, data: &serde_json::Value, frame: u64, vm: u64) -> bool {
    if !matches!(name, "pointer.pressed" | "pointer.wheel") || data["inside_window"] != true {
        return true;
    }
    match (data["x"].as_f64(), data["y"].as_f64()) {
        (Some(x), Some(y)) => !covered(frame, vm, x, y),
        _ => true,
    }
}
thread_local! {static POINTER:RefCell<Pointer>=RefCell::new(Pointer::default());}
#[cfg(test)]
thread_local! {static LEGACY:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
/// Tests: the behaviour before windows had an order (every mod got every click, nothing was raised or covered).
#[cfg(test)]
pub(crate) fn set_legacy_for_test(on: bool) {
    LEGACY.with(|l| l.set(on));
}
#[cfg(test)]
pub(crate) fn legacy() -> bool {
    LEGACY.with(|l| l.get())
}
#[cfg(not(test))]
pub(crate) const fn legacy() -> bool {
    false
}
#[cfg(test)]
pub(crate) fn claim_rects_for_test(vm: u64) -> Vec<[f32; 4]> {
    POINTER.with(|p| p.borrow().claims.get(&vm).map(|(_, rs)| rs.iter().map(|c| c.r).collect()).unwrap_or_default())
}
#[cfg(test)]
pub(crate) fn claim_count() -> usize {
    POINTER.with(|p| p.borrow().claims.len())
}
pub(crate) fn position(at: [f32; 2], inside: bool, _size: (u32, u32)) {
    POINTER.with(|p| {
        let mut p = p.borrow_mut();
        p.at = at;
        p.inside = inside;
    });
}
pub(crate) fn release_vm(vm: u64) {
    POINTER.with(|p| {
        let mut p = p.borrow_mut();
        p.claims.remove(&vm);
        p.wheels.remove(&vm);
    });
}
pub(crate) fn take_wheel() -> f32 {
    POINTER.with(|p| {
        let mut p = p.borrow_mut();
        let sum = p.wheels.values().sum::<f32>().clamp(-20.0, 20.0);
        p.wheels.clear();
        sum
    })
}
fn claimed() -> bool {
    let frame = CORE.with(|c| c.borrow().frame);
    POINTER.with(|p| {
        let p = p.borrow();
        p.inside
            && p.claims.values().any(|(f, rs)| {
                frame.saturating_sub(*f) <= 1 && rs.iter().any(|c| hit(&c.r, p.at[0] as f64, p.at[1] as f64))
            })
    })
}
pub(crate) fn point_in_vm_claim(vm: u64, x: f64, y: f64) -> bool {
    let frame = CORE.with(|c| c.borrow().frame);
    POINTER.with(|p| {
        let p = p.borrow();
        p.inside
            && p.claims
                .get(&vm)
                .is_some_and(|(f, rs)| frame.saturating_sub(*f) <= 1 && rs.iter().any(|c| hit(&c.r, x, y)))
    })
}
fn emit(name: &str, button: Option<&str>, steps: Option<f32>) {
    if !crate::modhost::api::core::capture_requested() {
        return;
    }
    // the modifiers held at this press (a click that selects with Ctrl or Shift), as the window last said
    let (ctrl, alt, shift) = crate::modhost::ui::input::modifiers();
    let data = POINTER.with(|p| {
        let p = p.borrow();
        json!({"x":p.at[0],"y":p.at[1],"inside_window":p.inside,"button":button,"steps":steps,"ctrl":ctrl,"shift":shift,"alt":alt})
    });
    crate::modhost::api::core::emit(name, data);
}
/// A press on a claimed window brings that window to the front (the one that holds the pointer there, not one
/// a real ImGui window covers): ImGui raises its own windows on a click, a custom-drawn layer needs this.
fn raise_pressed_window() {
    if legacy() || crate::hudlayout::unlocked() {
        return;
    }
    let Some(at) = pointer_at() else {
        return;
    };
    let (x, y) = (at[0] as f64, at[1] as f64);
    if let Some(front) = front_claim(now(), x, y)
        && !real_window_in_front(&front, x, y)
    {
        // the window clicked is the one in front: Escape is its (when it claimed Escape), as ImGui's order says
        crate::modhost::ui::input::escape_raise(front.vm);
        if let Some(win) = front.win {
            crate::modhost::ui::pointer_order::raise_next_frame(win);
        }
    } else if let Some(vm) = crate::modhost::ui::pointer_order::real_window_vm_at(at[0], at[1]) {
        // a real ImGui window in front (ImGui raises it itself): Escape is its mod's, whether or not it claims the pointer
        crate::modhost::ui::input::escape_raise(vm);
    }
}
pub(crate) fn observe(event: &winit::event::WindowEvent, size: (u32, u32)) -> bool {
    use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent as E};
    match event {
        E::CursorMoved { position: p, .. } => position([p.x as f32, p.y as f32], true, size),
        E::CursorLeft { .. } | E::Focused(false) => {
            POINTER.with(|p| {
                let mut p = p.borrow_mut();
                p.inside = false;
                p.claims.clear();
                p.wheels.clear();
            });
        }
        E::MouseInput {
            state: ElementState::Pressed,
            button,
            ..
        } => {
            raise_pressed_window();
            emit(
                "pointer.pressed",
                Some(match button {
                    MouseButton::Left => "left",
                    MouseButton::Right => "right",
                    MouseButton::Middle => "middle",
                    _ => "other",
                }),
                None,
            )
        }
        E::MouseWheel { delta, .. } => {
            let n = match delta {
                MouseScrollDelta::LineDelta(_, y) => *y,
                MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
            };
            emit("pointer.wheel", None, Some(n));
        }
        _ => {}
    }
    !crate::hudlayout::unlocked() && claimed()
}
pub(crate) fn install(host: &Host) -> Result<()> {
    let lua = &host.lua;
    bind(
        lua,
        "input",
        "pointer",
        lua.create_function(|lua, ()| {
            // a mod behind another window sees the pointer outside its own: no hover, no tooltip there
            let vm = crate::modhost::api::events::bus(lua).borrow().vm;
            let data = POINTER.with(|p| {
                let p = p.borrow();
                (p.at, p.inside)
            });
            let inside = data.1 && !covered(now(), vm, data.0[0] as f64, data.0[1] as f64);
            let data = json!({"x":data.0[0],"y":data.0[1],"inside_window":inside});
            lua.pack_multi((
                crate::modhost::api::record_cached(
                    lua,
                    "eqoa.input.pointer",
                    "eqoa.input.Pointer",
                    &data,
                )?,
                Value::Nil,
            ))
        })?,
    )?;
    bind(
        lua,
        "input",
        "claim_pointer",
        lua.create_function(|lua, t: Table| {
            if !CORE.with(|c| c.borrow().view.in_world) {
                return error(
                    lua,
                    "eqoa.input.claim_pointer",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let r = [
                t.get::<f32>("x")?,
                t.get("y")?,
                t.get::<Option<f32>>("width")?
                    .or(t.get("w")?)
                    .unwrap_or(0.0),
                t.get::<Option<f32>>("height")?
                    .or(t.get("h")?)
                    .unwrap_or(0.0),
            ];
            if !r.iter().all(|v| v.is_finite() && v.abs() <= 32768.0) || r[2] <= 0.0 || r[3] <= 0.0
            {
                return error(
                    lua,
                    "eqoa.input.claim_pointer",
                    "invalid_argument",
                    "finite positive rectangle required",
                );
            }
            let vm = crate::modhost::api::events::bus(lua).borrow().vm;
            let frame = CORE.with(|c| c.borrow().frame);
            let win = crate::modhost::ui::pointer_order::current_window_id();
            let ok = POINTER.with(|p| {
                let mut p = p.borrow_mut();
                p.next_seq += 1;
                let seq = p.next_seq;
                let (f, rs) = p.claims.entry(vm).or_insert_with(|| (frame, Vec::new()));
                if *f != frame {
                    *f = frame;
                    rs.clear();
                }
                if rs.len() >= 32 {
                    return false;
                }
                rs.push(Claim { r, win, seq });
                true
            });
            if !ok {
                return error(
                    lua,
                    "eqoa.input.claim_pointer",
                    "quota",
                    "at most 32 rectangles per render frame",
                );
            }
            lua.pack_multi((true, Value::Nil))
        })?,
    )?;
    bind(
        lua,
        "map",
        "zoom_minimap",
        lua.create_function(|lua, n: f32| {
            if !n.is_finite() || n.abs() > 20.0 {
                return error(
                    lua,
                    "eqoa.map.zoom_minimap",
                    "invalid_argument",
                    "wheel steps must be finite and at most 20",
                );
            }
            if !CORE.with(|c| c.borrow().view.in_world) {
                return error(
                    lua,
                    "eqoa.map.zoom_minimap",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let vm = crate::modhost::api::events::bus(lua).borrow().vm;
            POINTER.with(|p| {
                let mut p = p.borrow_mut();
                let v = p.wheels.entry(vm).or_default();
                *v = (*v + n).clamp(-20.0, 20.0);
            });
            lua.pack_multi((true, Value::Nil))
        })?,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_text_capture_owns_keys_and_releases_but_unclaimed_keys_pass() {
        let mut p = crate::play::Play::ui_fixture();
        p.map.open = true;
        let h = Host::new().unwrap();
        h.snapshot.set(p.host_snapshot(None));
        h.execute("assert(eqoa.input.capture_text(true))").unwrap();
        let mut capture = crate::modhost::ui::press::Capture::default();
        use crate::modhost::ui::press::{Button, Owner};
        for (code, key) in [
            (b'P', winit::keyboard::KeyCode::KeyP),
            (b'M', winit::keyboard::KeyCode::KeyM),
            (b'O', winit::keyboard::KeyCode::KeyO),
            (b'G', winit::keyboard::KeyCode::KeyG),
            (13, winit::keyboard::KeyCode::Enter),
        ] {
            let button = Button::Key(winit::keyboard::PhysicalKey::Code(key));
            assert_eq!(
                capture.press(
                    button,
                    crate::modhost::ui::input::wants_key_capture(
                        false,
                        Some(code),
                        false,
                        crate::modhost::is_plain_play(Some(&mut p))
                    )
                ),
                Owner::Addon
            );
            h.execute("assert(eqoa.input.capture_text(false))").unwrap();
            assert_eq!(
                capture.release(button),
                Owner::Addon,
                "release follows text capture owner"
            );
            assert_eq!(
                capture.press(
                    button,
                    crate::modhost::ui::input::wants_key_capture(
                        false,
                        Some(code),
                        false,
                        true
                    )
                ),
                Owner::Game
            );
            capture.release(button);
            h.execute("assert(eqoa.input.capture_text(true))").unwrap();
        }
    }
    #[test]
    fn wide_pointer_layout_and_observed_press_share_coordinates() {
        use winit::event::{
            DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
        };
        let mut p = crate::play::Play::ui_fixture();
        let h = Host::new().unwrap();
        crate::modhost::ui::hud_layout::set_window_size(1920, 1080);
        h.snapshot.set(p.host_snapshot(None));
        h.execute("r=eqoa.hud.layout().minimap;assert(eqoa.input.claim_pointer(r))")
            .unwrap();
        let rect = crate::modhost::ui::hud_layout::hud_layout_json((1920, 1080));
        let r = &rect["minimap"];
        let at = [
            r["x"].as_f64().unwrap() + 10.,
            r["y"].as_f64().unwrap() + 10.,
        ];
        let device_id = DeviceId::dummy();
        observe(
            &WindowEvent::CursorMoved {
                device_id,
                position: winit::dpi::PhysicalPosition::new(at[0], at[1]),
            },
            (1920, 1080),
        );
        h.execute("local p=eqoa.input.pointer();assert(math.abs(p.x-r.x-10)<0.001 and math.abs(p.y-r.y-10)<0.001)").unwrap();
        let mut capture = crate::modhost::ui::press::Capture::default();
        let press = WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        };
        assert!(observe(&press, (1920, 1080)));
        assert_eq!(
            capture.press(
                crate::modhost::ui::press::Button::Mouse(MouseButton::Left),
                observe(&press, (1920, 1080))
            ),
            crate::modhost::ui::press::Owner::Addon
        );
        assert!(observe(
            &WindowEvent::MouseWheel {
                device_id,
                delta: MouseScrollDelta::LineDelta(0., 1.),
                phase: TouchPhase::Moved
            },
            (1920, 1080)
        ));
        crate::hudlayout::set_unlocked(true);
        assert!(!observe(&press, (1920, 1080)), "Move HUD owns its drag");
        crate::hudlayout::set_unlocked(false);
        observe(
            &WindowEvent::CursorMoved {
                device_id,
                position: winit::dpi::PhysicalPosition::new(0., 0.),
            },
            (1920, 1080),
        );
        assert!(
            !observe(&press, (1920, 1080)),
            "unclaimed position passes to game"
        );
        assert_eq!(
            capture.release(crate::modhost::ui::press::Button::Mouse(MouseButton::Left)),
            crate::modhost::ui::press::Owner::Addon
        );
        observe(&WindowEvent::Focused(false), (1920, 1080));
        assert!(!observe(&press, (1920, 1080)));
        capture.focus_lost();
        assert_eq!(
            capture.release(crate::modhost::ui::press::Button::Mouse(MouseButton::Left)),
            crate::modhost::ui::press::Owner::Game
        );
        crate::modhost::ui::hud_layout::set_window_size(640, 448);
    }
    #[test]
    fn pointer_claim_routes_window_coordinates_and_expires() {
        CORE.with(|c| {
            *c.borrow_mut() = crate::modhost::api::core::Core::default();
            c.borrow_mut().view.in_world = true;
        });
        let h = Host::new().unwrap();
        position([50.0, 60.0], true, (640, 448));
        h.execute("local p=eqoa.input.pointer();assert(math.abs(p.x-50)<0.001 and math.abs(p.y-60)<0.001 and p.inside_window);assert(eqoa.input.claim_pointer{x=40,y=50,width=30,height=30})").unwrap();
        assert!(claimed());
        position([10.0, 10.0], true, (640, 448));
        assert!(!claimed());
        position([50.0, 60.0], true, (640, 448));
        CORE.with(|c| c.borrow_mut().frame += 2);
        assert!(!claimed());
        h.execute("assert(eqoa.map.zoom_minimap(1))").unwrap();
        assert_eq!(take_wheel(), 1.0);
        assert_eq!(take_wheel(), 0.0);
        release_vm(crate::modhost::api::events::bus(&h.lua).borrow().vm);
    }
}
