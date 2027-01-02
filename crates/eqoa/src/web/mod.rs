//! The browser build. The page (`web/index.html`) hands over the player's
//! own disc image (a `File`: nothing is uploaded, and no game data is
//! served), and this runs the same client on its canvas from the game's boot
//! (`boot`, the `pregame`: the loading screens, the licence and the title,
//! Station's login screen, the server list, character select and creation,
//! the world), with wgpu on WebGPU or, without it, WebGL2. A page can open
//! neither a UDP socket nor a TCP connection, so both go through a WebSocket
//! relay (`relay`), behind the pregame's `link`; and its disc reads are
//! asynchronous, so the pregame's files, the world entry's and a world's zones
//! are read as they are asked for and finish on later frames (`disc`).
//!
//! The start menu reads CLIENT's data and the HUD SUPPORT's, which the disc
//! holds only encrypted: the page's workers (`web/unpack.js`) run this same
//! module's `unpack_module` on them, the disc's own DNAS library in crate
//! `dnas`, while the boot's pictures show (`unpack_modules`).
//!
//! The sound is the native client's (`sound`, SNDDRV in `snd`), its driver
//! mixed on this thread a little ahead of the page's audio clock and played
//! by an AudioWorklet (`window.eqoaAudio`, main.js; web/sound.js), the music
//! read off the disc whole before it starts (`bgm`).
//!
//! What goes wrong is the page's to show (web/notices.js): a panic or a lost
//! graphics device stops the client and says so (`crash`); what only takes
//! a part away (a module that would not unpack, a disc other than Frontiers,
//! no sound) is a notice (`problem`).

mod bgm;
mod disc;
// a server's own worlds, built off the disc into the origin's storage
// (`crate::serverworlds`, web/worlds.js)
mod worlds;
pub(crate) use worlds::heap_bytes;
// the GM panel's spell-visual preview (`crate::fxview`, web/fxview.html)
mod fxview;
pub mod pad;
pub mod relay;

use crate::{sky, viewer};
use disc::WebDisc;
use esf::Library;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

pub fn log(s: &str) {
    web_sys::console::log_1(&JsValue::from_str(s));
}

fn page_function(name: &str) -> Option<js_sys::Function> {
    let w = web_sys::window()?;
    js_sys::Reflect::get(&w, &name.into()).ok()?.dyn_into().ok()
}

/// Calls `window.<name>(arg)` if the page defines it.
fn call_page(name: &str, arg: &JsValue) {
    if let Some(f) = page_function(name) {
        let _ = f.call1(&JsValue::NULL, arg);
    }
}

/// What to do about drawing programs the browser may take seconds to build
/// (`warm`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Warm {
    /// Make them now as a rehearsal (`rehearsal`), and drop them.
    Rehearse,
    /// The browser is at them: ask again next frame.
    Wait,
    /// Make them: built already, or the browser cannot do it beside the game.
    Make,
}

/// What to do about the programs called `key`
/// (`window.eqoaWarm`, web/warm.js).
pub fn warm(key: &str) -> Warm {
    let said = page_function("eqoaWarm").and_then(|f| f.call2(&JsValue::NULL, &"step".into(), &key.into()).ok()).and_then(|v| v.as_string());
    match said.as_deref() {
        Some("rehearse") => Warm::Rehearse,
        Some("wait") => Warm::Wait,
        _ => Warm::Make,
    }
}

/// `make` with the page answering for the browser, which builds the programs
/// `key` meanwhile. What `make` made is fit for nothing but to be dropped, in
/// `make` itself.
pub fn rehearsal(key: &str, make: impl FnOnce()) {
    let Some(f) = page_function("eqoaWarm") else { return };
    let _ = f.call2(&JsValue::NULL, &"begin".into(), &key.into());
    make();
    let _ = f.call2(&JsValue::NULL, &"end".into(), &key.into());
}

/// Whether a row or a macro is on the mouse's side buttons (`binds::sides_bound`):
/// the page then keeps their presses on the canvas from the browser, whose
/// back and forward they are (`window.eqoaMouseSidesBound`, web/main.js).
pub fn mouse_sides(bound: bool) {
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &"eqoaMouseSidesBound".into(), &JsValue::from_bool(bound));
    }
}

pub fn keyboard_profile(pc: bool) {
    call_page("eqoaKeyboardProfile", &JsValue::from_bool(pc));
}

/// The page's sound output (`window.eqoaAudio.clock`, main.js): 48 kHz
/// frames it has played, or `None` while it is not running.
pub fn audio_clock() -> Option<f64> {
    let w = web_sys::window()?;
    let a = js_sys::Reflect::get(&w, &"eqoaAudio".into()).ok()?;
    let f = js_sys::Reflect::get(&a, &"clock".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
    f.call0(&a).ok()?.as_f64().filter(|&c| c >= 0.0)
}

/// Hands the output interleaved 48 kHz stereo frames
/// (`window.eqoaAudio.push`).
pub fn audio_push(pcm: &[i16]) {
    let Some(w) = web_sys::window() else { return };
    let Ok(a) = js_sys::Reflect::get(&w, &"eqoaAudio".into()) else { return };
    if let Ok(f) = js_sys::Reflect::get(&a, &"push".into())
        && let Some(f) = f.dyn_ref::<js_sys::Function>()
    {
        let _ = f.call1(&a, &js_sys::Int16Array::from(pcm));
    }
}

/// A line for the page's status (`window.eqoaStatus`) and the console.
pub fn status(s: &str) {
    log(s);
    call_page("eqoaStatus", &JsValue::from_str(s));
}

/// The motors of the gamepads at `pads` (the Gamepad API's indices: those
/// this window reads), `window.eqoaRumble(strong, weak, ms, pads)`, main.js:
/// the Gamepad API's dual-rumble.
pub fn rumble(strong: f64, weak: f64, ms: u32, pads: &[u32]) {
    let Some(w) = web_sys::window() else { return };
    if let Ok(f) = js_sys::Reflect::get(&w, &"eqoaRumble".into())
        && let Some(f) = f.dyn_ref::<js_sys::Function>()
    {
        let list: js_sys::Array = pads.iter().map(|&i| JsValue::from(i)).collect();
        let _ = f.call4(&JsValue::NULL, &strong.into(), &weak.into(), &(ms as f64).into(), &JsValue::from(list));
    }
}

/// main.js's `window.eqoaWindows`: this page's place among the site's pages
/// open in this browser (a Web Lock) and the places held (`multibox`).
fn windows_js() -> Option<JsValue> {
    let w = web_sys::window()?;
    js_sys::Reflect::get(&w, &"eqoaWindows".into()).ok().filter(|v| v.is_object())
}

/// This page's place, from 0: unknown while main.js takes it, then the
/// place, or none for good (a browser without Web Locks, every place taken).
pub fn window_place() -> Option<Option<usize>> {
    let w = windows_js()?;
    if !js_sys::Reflect::get(&w, &"ready".into()).ok()?.is_truthy() {
        return None;
    }
    let place = js_sys::Reflect::get(&w, &"place".into()).ok().and_then(|v| v.as_f64()).unwrap_or(-1.0);
    Some((place >= 0.0).then_some(place as usize))
}

/// The places the site's pages hold now, as main.js last looked (twice a
/// second).
pub fn window_places() -> Vec<usize> {
    let Some(live) = windows_js().and_then(|w| js_sys::Reflect::get(&w, &"live".into()).ok()) else { return Vec::new() };
    js_sys::Array::from(&live).iter().filter_map(|v| v.as_f64()).filter(|v| *v >= 0.0).map(|v| v as usize).collect()
}

/// Whether the page's document has the focus: its window is the one in
/// front (Controller Focus's Window).
pub fn has_focus() -> bool {
    web_sys::window().and_then(|w| w.document()).and_then(|d| d.has_focus().ok()).unwrap_or(true)
}

/// Whether the page is hidden (`document.hidden`: another tab in front, the
/// browser minimised). A hidden page gets no animation frames, so its game
/// goes on by `hidden_tick` instead, drawing nothing (`viewer`'s `covered`).
pub fn page_hidden() -> bool {
    web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.hidden())
}

thread_local! {
    /// The event loop's waker (`set_waker`, from `viewer::run_app`).
    static WAKER: RefCell<Option<winit::event_loop::EventLoopProxy<()>>> = const { RefCell::new(None) };
}

/// The event loop `hidden_tick` wakes.
pub fn set_waker(proxy: winit::event_loop::EventLoopProxy<()>) {
    WAKER.with(|w| *w.borrow_mut() = Some(proxy));
}

/// One of the game's frames while the page is hidden (F3 20261025-175001: a
/// tab left behind another for eleven minutes lost its session). A hidden page
/// gets no animation frames and its own timers are held back (to once a
/// second, then once a minute after five minutes), so the game stopped: no
/// datagram went out, and the server let the session go after its 50 pings.
/// The page's ticker (web/tick.js, a worker's timer, which the browser does
/// not hold back) calls this at the game's 30 frames a second while it is
/// hidden; the frame runs as a covered window's does natively (the game, its
/// sound and its network; nothing drawn), the user event `viewer`'s
/// `user_event` takes. Nothing while the page is shown: its animation frames
/// draw the game.
#[wasm_bindgen]
pub fn hidden_tick() {
    if !page_hidden() {
        return;
    }
    WAKER.with(|w| {
        if let Some(p) = w.borrow().as_ref() {
            let _ = p.send_event(());
        }
    });
}

thread_local! {
    /// How many of the event loop's calls into the client are under way
    /// (`Guarded`): 0 between them, so one left over once they have all
    /// returned is a call that never did.
    static IN_EVENT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// The outermost call under way (`Guarded`): what it is and when it
    /// began (`performance.now()`, ms), for the page's word on a loop left
    /// dead (`event_loop_stuck_in`).
    static IN_EVENT_WHAT: std::cell::Cell<(&'static str, f64)> = const { std::cell::Cell::new(("", 0.0)) };
}

/// The client as the event loop calls it (`viewer`'s and `fxview`'s `App`),
/// each call counted in `IN_EVENT` while it runs. A JavaScript exception
/// thrown inside one (the engine's own stack overflowing is a `RangeError`,
/// not a trap; or any call of the browser's that throws) unwinds through the
/// wasm frames with no Rust code run on the way, winit's runner's among them:
/// its `RefCell` stays borrowed, every event after is queued and never
/// handled (the game stands still, no panic), and the page's `pagehide`
/// panics in winit (`runner.rs:683:69: RefCell already borrowed`, petitions
/// 1618 and 1664: all their notes said, the cause gone). Counted, the page
/// asks after such an error (`event_loop_stuck`) and stops the client with
/// the exception's own words.
///
/// A call can end with no exception at all, nothing for the page to catch:
/// the browser stops the page's script where it is (Firefox cancels a
/// running script when the player navigates away, by the address bar, a
/// bookmark or Back, so that the navigation is not held up; its "this page
/// is slowing down Firefox" Stop; an out-of-memory it does not throw). That
/// was petitions 1618, 1664, 5003 and 5004 too (three of the four on
/// Firefox, 5004 on a build with the count): the page left mid-frame, and its
/// `pagehide` reached winit's runner still borrowed. The page now looks for
/// a call left over every second as well (web/notices.js's watch), and its
/// own `pagehide` (main.js, before winit's) keeps winit's from running on a
/// loop left dead: the panic it would raise is no crash of the client's, and
/// was kept and sent as one (`crashfile::is_unload_panic`).
pub struct Guarded<A>(pub A);

/// One call's count (`Guarded`): taken back as the call returns, never when
/// an exception unwinds past it.
struct InEvent;

impl InEvent {
    fn enter(what: &'static str) -> InEvent {
        IN_EVENT.with(|n| {
            if n.get() == 0 {
                IN_EVENT_WHAT.with(|w| w.set((what, now_ms())));
            }
            n.set(n.get() + 1)
        });
        InEvent
    }
}

impl Drop for InEvent {
    fn drop(&mut self) {
        IN_EVENT.with(|n| n.set(n.get().saturating_sub(1)));
    }
}

/// `performance.now()`, 0 without one.
fn now_ms() -> f64 {
    web_sys::window().and_then(|w| w.performance()).map_or(0.0, |p| p.now())
}

/// A window event's name for `IN_EVENT_WHAT` (no data of it: a key typed is
/// not said).
fn window_event_name(e: &winit::event::WindowEvent) -> &'static str {
    use winit::event::WindowEvent as W;
    match e {
        W::RedrawRequested => "a frame (RedrawRequested)",
        W::Resized(_) => "a resize",
        W::ScaleFactorChanged { .. } => "a scale change",
        W::Focused(_) => "a focus change",
        W::KeyboardInput { .. } => "a key",
        W::ModifiersChanged(_) => "a modifier key",
        W::Ime(_) => "typed text",
        W::CursorMoved { .. } | W::CursorEntered { .. } | W::CursorLeft { .. } => "the mouse moving",
        W::MouseWheel { .. } => "the mouse wheel",
        W::MouseInput { .. } => "a mouse button",
        W::Touch(_) => "a touch",
        W::Occluded(_) => "the page hidden or shown",
        W::CloseRequested | W::Destroyed => "the window closing",
        _ => "a window event",
    }
}

impl<A: winit::application::ApplicationHandler> winit::application::ApplicationHandler for Guarded<A> {
    fn new_events(&mut self, el: &winit::event_loop::ActiveEventLoop, cause: winit::event::StartCause) {
        let _g = InEvent::enter("the loop's wake (NewEvents)");
        self.0.new_events(el, cause);
    }
    fn resumed(&mut self, el: &winit::event_loop::ActiveEventLoop) {
        let _g = InEvent::enter("the start (Resumed)");
        self.0.resumed(el);
    }
    fn user_event(&mut self, el: &winit::event_loop::ActiveEventLoop, event: ()) {
        let _g = InEvent::enter("a hidden page's frame (a user event)");
        self.0.user_event(el, event);
    }
    fn window_event(&mut self, el: &winit::event_loop::ActiveEventLoop, id: winit::window::WindowId, event: winit::event::WindowEvent) {
        let _g = InEvent::enter(window_event_name(&event));
        self.0.window_event(el, id, event);
    }
    fn device_event(&mut self, el: &winit::event_loop::ActiveEventLoop, id: winit::event::DeviceId, event: winit::event::DeviceEvent) {
        let _g = InEvent::enter("a device event");
        self.0.device_event(el, id, event);
    }
    fn about_to_wait(&mut self, el: &winit::event_loop::ActiveEventLoop) {
        let _g = InEvent::enter("the game's step (AboutToWait)");
        self.0.about_to_wait(el);
    }
    fn suspended(&mut self, el: &winit::event_loop::ActiveEventLoop) {
        let _g = InEvent::enter("a suspend");
        self.0.suspended(el);
    }
    fn exiting(&mut self, el: &winit::event_loop::ActiveEventLoop) {
        let _g = InEvent::enter("the loop's end (LoopExiting)");
        self.0.exiting(el);
    }
    fn memory_warning(&mut self, el: &winit::event_loop::ActiveEventLoop) {
        let _g = InEvent::enter("a memory warning");
        self.0.memory_warning(el);
    }
}

/// The last allocation the page's allocator refused, in bytes (0: none;
/// `mem::Watched`), for the crash report (web/notices.js): read after the
/// client stopped, it allocates nothing.
#[wasm_bindgen]
pub fn alloc_refused() -> f64 {
    crate::mem::refused().map_or(0.0, |(bytes, _)| bytes as f64)
}

/// The wasm heap when that allocation was refused, in bytes (`alloc_refused`).
#[wasm_bindgen]
pub fn alloc_refused_heap() -> f64 {
    crate::mem::refused().map_or(0.0, |(_, heap)| heap as f64)
}

/// Whether a call of the event loop's into the client never returned
/// (`Guarded`): asked by the page in a task of its own (web/notices.js: after
/// an uncaught error, and every second), when no call is under way, so a
/// count left is a call that ended with no return. The loop is dead then:
/// the page stops the client. Its `pagehide` asks too (main.js), and keeps
/// winit's from running on a dead loop.
#[wasm_bindgen]
pub fn event_loop_stuck() -> bool {
    IN_EVENT.with(|n| n.get() > 0)
}

/// The call that never returned (`event_loop_stuck`) and how long ago it
/// began, for the page's notice: "a frame (RedrawRequested), 3.2 s ago";
/// none while the loop lives.
#[wasm_bindgen]
pub fn event_loop_stuck_in() -> Option<String> {
    event_loop_stuck().then(|| {
        let (what, at) = IN_EVENT_WHAT.with(|w| w.get());
        format!("{what}, {:.1} s ago", (now_ms() - at).max(0.0) / 1000.0)
    })
}

/// The tab's title (the window's, `viewer::title`: winit names only the
/// canvas).
pub fn set_title(t: &str) {
    if let Some(d) = web_sys::window().and_then(|w| w.document()) {
        d.set_title(t);
    }
}

/// An edit box of the game's has the keys now, or none has: the page puts
/// a phone's or a tablet's own keyboard up for it at the next touch, and its
/// characters come to the canvas as key events (`window.eqoaWantText`,
/// main.js).
pub fn want_text(on: bool, controller_chat: bool) {
    if let Some(f) = page_function("eqoaWantText") {
        let _ = f.call2(&JsValue::NULL, &JsValue::from_bool(on), &JsValue::from_bool(controller_chat));
    }
}

/// Settings Transfer's Copy Settings Code (`acctsettings`): the text on the
/// clipboard through the page (`window.eqoaCopyText`, main.js); whether the
/// page took it (it has a way to the clipboard).
pub fn copy_text(text: &str) -> bool {
    page_function("eqoaCopyText").and_then(|f| f.call1(&JsValue::NULL, &JsValue::from_str(text)).ok()).is_some_and(|v| v.is_truthy())
}

/// A touch landed inside the controller-opened chat editor.
pub fn focus_touch_text() {
    if let Some(f) = page_function("eqoaFocusTouchText") {
        let _ = f.call0(&JsValue::NULL);
    }
}

/// An edit box is on the screen: the page's clipboard keys are its (main.js).
#[wasm_bindgen]
pub fn field_up() -> bool {
    crate::editbox::field_up()
}

/// What the edit box on the screen holds, for Copy and Cut; none for a password.
#[wasm_bindgen]
pub fn field_text() -> Option<String> {
    crate::editbox::field_text()
}

/// Cut's second half: the edit box on the screen emptied.
#[wasm_bindgen]
pub fn field_cut() {
    crate::editbox::ask_cut();
}

/// Paste: the browser's `paste` event's text into the edit box on the screen, as
/// `EditBox::paste` lets it.
#[wasm_bindgen]
pub fn field_paste(text: String) {
    if crate::editbox::field_up() {
        crate::editbox::ask_paste(text);
    }
}

/// The edit box on the screen takes letters past ASCII: the page's input has
/// the keys for it on a computer too, where an accent or a word can be put
/// together (main.js).
#[wasm_bindgen]
pub fn field_letters() -> bool {
    crate::editbox::field_takes_letters()
}

/// Where the edit box's caret is on the canvas, in its pixels: left, top,
/// width, height (`ime::caret_window` as last drawn); empty with none.
#[wasm_bindgen]
pub fn field_caret() -> Vec<i32> {
    crate::ime::last_window().map_or_else(Vec::new, |v| v.to_vec())
}

/// What the page's input is putting together, for the edit box to show
/// (`ime`); nothing, none is.
#[wasm_bindgen]
pub fn field_compose(text: String) {
    crate::ime::compose(if crate::editbox::field_takes_letters() { &text } else { "" }, None);
}

/// What the Copy key takes with no edit box up: the chat lines selected, or the
/// newest (`chat::copy_text`).
#[wasm_bindgen]
pub fn chat_copy_text() -> Option<String> {
    crate::chat::copy_text()
}

/// That text has gone to the clipboard (`chat::copied`).
#[wasm_bindgen]
pub fn chat_copied() {
    crate::chat::copied();
}

/// The keys coming now are the device's own keyboard's, not a keyboard's:
/// the page's input for the game's edit boxes has the focus (`want_text`).
pub fn device_keyboard() -> bool {
    web_sys::window().and_then(|w| w.document()).and_then(|d| d.active_element()).is_some_and(|e| e.id() == "eqoatyped")
}

/// Whether the page is on a touch-first device (`window.eqoaTouchFirst`:
/// its main pointer is coarse), so the touch screen's pad shows at once.
pub fn touch_first() -> bool {
    page_function("eqoaTouchFirst")
        .and_then(|f| f.call0(&JsValue::NULL).ok())
        .is_some_and(|v| v.is_truthy())
}

/// Android can still use a touch keyboard when its main pointer is a mouse.
pub fn has_touch_keyboard() -> bool {
    touch_first() || web_sys::window().and_then(|w| w.navigator().user_agent().ok()).is_some_and(|ua| ua.contains("Android"))
}

/// Whether the page holds the pointer (`document.pointerLockElement`): the
/// mouse look's lock (`mouse::Grab`), which the browser ends itself on
/// Escape.
pub fn pointer_locked() -> bool {
    web_sys::window().and_then(|w| w.document()).and_then(|d| d.pointer_lock_element()).is_some()
}

/// Keep the art on the canvas rule, below the inline cursor: none that
/// hides it during camera drags. Removing that override restores this image.
pub fn set_pc_cursor(window: &winit::window::Window, frame: Option<(&[u8], [u16; 2])>) {
    use winit::platform::web::WindowExtWebSys;
    let Some(canvas) = window.canvas() else { return };
    let style = canvas.style();
    let url = frame.and_then(|(png, [x, y])| {
        let binary: String = png.iter().copied().map(char::from).collect();
        let data = web_sys::window()?.btoa(&binary).ok()?;
        Some(format!("url(data:image/png;base64,{data}) {x} {y}, auto"))
    });
    if let Some(value) = url {
        let _ = style.set_property("--eqoa-cursor", &value);
    } else {
        let _ = style.remove_property("--eqoa-cursor");
    }
}

/// The cursor hidden over the window's canvas (`cursor: none`, as winit
/// hides it) or shown again (`mouse::set_cursor_visible`): winit's own
/// `set_cursor_visible` panics inside its callbacks that hold the canvas
/// (window.rs:244). `WindowExtWebSys::canvas` only reads the canvas's
/// RefCell, which those callbacks allow.
pub fn set_cursor_visible(window: &winit::window::Window, visible: bool) {
    use winit::platform::web::WindowExtWebSys;
    let Some(canvas) = window.canvas() else { return };
    let style = canvas.style();
    let _ = if visible { style.remove_property("cursor").map(|_| ()) } else { style.set_property("cursor", "none") };
}

/// Whether a connected gamepad can rumble (`window.eqoaCanRumble`).
pub fn can_rumble() -> bool {
    let Some(w) = web_sys::window() else { return false };
    js_sys::Reflect::get(&w, &"eqoaCanRumble".into())
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| f.call0(&JsValue::NULL).ok())
        .is_some_and(|v| v.is_truthy())
}

/// `main`, in a browser: the page calls the exports below. A panic goes to
/// the console and to the page's notice: the client stops there, and a
/// player without the console open would see only a frame that no longer
/// moves.
pub fn start() {
    // the net library's own lines (`debug_line`: a connection gone, a message
    // not read) to the console: a page has no stderr
    net::session::set_debug_sink(log);
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        // the page stopped the client already (an exception that left the
        // event loop dead, `Guarded`): that cause is the report it keeps,
        // not this panic after it (winit's at the page's unload)
        if page_dead() {
            return;
        }
        // winit's at the page's unload on a loop the browser stopped (a
        // navigation away in Firefox): the page was going, no crash
        // (petitions 1618, 1664, 5003, 5004)
        if crate::crashfile::is_unload_panic(&format!("{info}")) {
            log("the page left in the middle of the game's frame: winit's unload panic let go");
            return;
        }
        keep_crash(info);
        // a WebGPU call the browser threw from on its lost device that
        // gpuguard.js did not stand in for: the graphics stopped, not the
        // client's own fault, and a reload brings them back
        let text = info.to_string();
        if crate::gpulost::browser_threw(&text) {
            crash("The graphics stopped", &crate::gpulost::threw_detail(&text));
            return;
        }
        crash("The client stopped", &text);
    }));
}

/// Whether the page has said the client stopped (`eqoaNotices.dead`,
/// web/notices.js).
fn page_dead() -> bool {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"eqoaNotices".into()).ok())
        .filter(|n| n.is_object())
        .and_then(|n| js_sys::Reflect::get(&n, &"dead".into()).ok())
        .is_some_and(|d| d.is_truthy())
}

/// A panic kept as a crash report for the server, sent at the next login
/// (`crashfile`): the page's facts, the panic's place and message, and the
/// JavaScript stack it was raised on (the wasm functions' names in it).
fn keep_crash(info: &std::panic::PanicHookInfo) {
    let stack = js_sys::Reflect::get(&js_sys::Error::new(""), &JsValue::from_str("stack")).ok().and_then(|v| v.as_string()).unwrap_or_default();
    let when = js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default();
    let place = info.location().map_or(String::new(), |l| format!("{}:{}:{}: ", l.file(), l.line(), l.column()));
    let text = crate::crashfile::compose(&crate::crashfile::facts(when), &format!("{place}{}", crate::crashfile::payload_text(info.payload())), &stack);
    crate::crashfile::write_page(&text);
}

/// Update Notices (the Extended page, one setting for every window): off,
/// the page's Reload notice is not put up (`web/main.js`'s `checkUpdate`),
/// and the newest build is the page the next time it loads.
#[wasm_bindgen]
pub fn update_notices() -> bool {
    crate::settings::update_notices()
}

/// An account name and a password the client sends Station (either may be
/// empty): the page takes them out of every crash report it sends
/// (`window.eqoaSecret`, web/notices.js).
pub fn secret(account: &str, password: &str) {
    call_page("eqoaSecret", &js_sys::Array::of2(&account.into(), &password.into()));
}

/// The client has stopped (`title`; `detail` says why): the page's notice
/// (`window.eqoaCrash`, web/notices.js).
pub(crate) fn crash(title: &str, detail: &str) {
    call_page("eqoaCrash", &js_sys::Array::of2(&title.into(), &detail.into()));
}

/// Something the player should know went wrong, short of a crash: a notice
/// on the page (`window.eqoaProblem`). `key` names it, so the same problem
/// again replaces its notice.
pub fn problem(key: &str, text: &str) {
    log(text);
    call_page("eqoaProblem", &js_sys::Array::of2(&key.into(), &text.into()));
}

/// A web page opened from the game (`openurl::open`) in a new tab
/// (`window.eqoaOpenLink`, web/notices.js): a press's key or touch is the
/// browser's gesture for it; a tab the browser holds back (a pad's press is
/// none) becomes a notice with the link to open.
pub fn open_link(url: &str) {
    log(&format!("opening {url}"));
    call_page("eqoaOpenLink", &JsValue::from_str(url));
}

/// The server ended the connection in the world (`Play::disconnected`): the
/// page goes back to its login screen with CLIENT's text for the reason
/// (`window.eqoaDisconnected`), as the console's VIWndDisconnect shows it.
pub fn disconnected(text: &str) {
    log(text);
    call_page("eqoaDisconnected", &JsValue::from_str(text));
}

/// What the disc image `file` is (`discs::describe`): `[ok, line]`, ok when
/// it is the Frontiers disc the client is made for, all of it
/// (`discs::cut_short`). The page's login card shows the line when the image
/// is picked.
#[wasm_bindgen]
pub async fn disc_id(file: web_sys::File) -> Result<JsValue, JsValue> {
    let disc = WebDisc::open(file).await.map_err(|e| JsValue::from_str(&e))?;
    let (mut ok, mut line) = crate::discs::describe(disc.boot().await.as_deref());
    // a copy cut short names itself right, so its bytes are judged apart
    if let Some(warning) = disc.cut_short().await {
        ok = false;
        line = format!("{line} {warning}");
    }
    Ok(js_sys::Array::of2(&ok.into(), &line.into()).into())
}

thread_local! {
    /// The 2002 disc the page was handed for its art (`disc_2002`, `era`).
    static DISC_2002: RefCell<Option<WebDisc>> = const { RefCell::new(None) };
}

/// The 2002 disc in hand, a reader of its own.
pub(crate) fn disc_2002_copy() -> Option<WebDisc> {
    DISC_2002.with(|c| c.borrow().as_ref().map(WebDisc::copy))
}

/// The 2002 disc for its art (`era`, F9), the page's second image: `file`
/// judged by era's rules (`era::judge_listing`, as an image natively) and,
/// when it is the USA disc of 2002, held: `[ok, line]`. A disc refused lets
/// go of the one held before, so what the page names is what is read; no
/// file (the input emptied) lets go too.
#[wasm_bindgen]
pub async fn disc_2002(file: Option<web_sys::File>) -> JsValue {
    let verdict = match file {
        None => Err(String::new()),
        Some(f) => match WebDisc::open(f).await {
            Ok(d) => {
                let boot = d.boot().await;
                crate::era::judge_listing(boot.as_deref(), |p| d.find(p).is_some()).map(|_| d)
            }
            Err(e) => Err(format!("{e}: the 2002 art is on EverQuest Online Adventures (USA), SLUS-20470.")),
        },
    };
    let (ok, line) = match verdict {
        Ok(d) => {
            DISC_2002.with(|c| *c.borrow_mut() = Some(d));
            (true, crate::era::TAKEN_LINE.to_string())
        }
        Err(e) => {
            DISC_2002.with(|c| *c.borrow_mut() = None);
            (false, e)
        }
    };
    crate::era::set_page_disc(ok);
    if !line.is_empty() {
        log(&format!("art: {line}"));
    }
    js_sys::Array::of2(&ok.into(), &line.into()).into()
}

/// Whether a world file opened deferred has a zone at (x, z): the 2002
/// disc's Tunaria is taken only where it does (the world's base read as
/// Frontiers' is), else Frontiers' world, so a page always enters a world.
pub(crate) fn places(c: &esf::Container, x: f32, z: f32) -> bool {
    vi::world::World::<vi::fpu::Ee>::zone_at(c, x, z).is_some()
}

/// The files `names` names off the 2002 disc, each found by its last part,
/// wherever that disc keeps it, and read whole; one it lacks is left out
/// (`era::Files`).
async fn read_2002(d: &WebDisc, names: &[String]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::new();
    for n in names {
        let bare = crate::pregame::res::name_of(n);
        if d.find(bare).is_none() {
            continue;
        }
        out.push((n.clone(), d.read(bare).await?));
    }
    Ok(out)
}

/// What the 2002 art needs of a page (`era`): its reader, one for the files
/// the world's art reads (`era::load`) and the pregame's (`era::read`),
/// finishing on later frames; and F9's ask for the disc with none in hand,
/// the page's (`window.eqoaAsk2002`, main.js), the press going on once one
/// is handed over (`era::take_asked`).
fn hooks_2002() {
    crate::era::set_reader(Box::new(|names| {
        let slot: crate::era::Slot = Default::default();
        let out = slot.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let t = web_time::Instant::now();
            let r = match disc_2002_copy() {
                Some(d) => read_2002(&d, &names).await,
                None => Err("no 2002 disc image (F9 asks for it)".to_string()),
            };
            if let Ok(files) = &r {
                let mb = files.iter().map(|f| f.1.len()).sum::<usize>() as f64 / 1048576.0;
                log(&format!("art: {} of the 2002 disc's files read ({mb:.1} MB) in {} ms", files.len(), t.elapsed().as_millis()));
            }
            *out.borrow_mut() = Some(r);
        });
        slot
    }));
    crate::era::set_asker(Box::new(|| {
        crate::era::note_asked();
        call_page("eqoaAsk2002", &JsValue::NULL);
    }));
}

/// How many of a cut's reads are under way at once (`cut_page`): the
/// browser reads them together, and at most this many records wait in its
/// memory to be taken.
const CUT_READS: usize = 6;

/// `pregame::files::cut` in a page: the bodies `ask` names cut out of its
/// disc's resource file by the file's own directory, a slice of the image a
/// body (a few of them read at once, each record parsed as it is taken: a
/// fraction of a millisecond between frames, never the 148 MB file in the
/// page's memory); a file with no directory is read whole and cut as it
/// always was. The 2002 disc's file is found by its last part, and a 2002
/// disc without it has none of the bodies.
async fn cut_page(mut d: WebDisc, ask: &crate::pregame::files::CutAsk) -> crate::pregame::files::CutResult {
    use crate::pregame::files::{Cut, Cutter, Found};
    let name = match ask.era {
        esf::Era::Y2002 => crate::pregame::res::name_of(&ask.path),
        esf::Era::Frontiers => ask.path.as_str(),
    };
    let Some(e) = d.find(name).cloned() else {
        return match ask.era {
            esf::Era::Y2002 => Ok(Cut { groups: ask.groups.iter().map(|_| None).collect(), found: Found::Directory, reads: 0, bytes: 0 }),
            esf::Era::Frontiers => Err(format!("{name}: not on the disc")),
        };
    };
    let base = e.lba as u64 * iso::SECTOR;
    if let Some(dir) = d.resource_dir(&e).await? {
        let mut c = Cutter::new(&dir, &ask.groups);
        let reads: Vec<(usize, u64, usize)> = c.plan().collect();
        let mut under_way = std::collections::VecDeque::new();
        let (mut next, mut sound) = (0, true);
        while sound && (next < reads.len() || !under_way.is_empty()) {
            while next < reads.len() && under_way.len() < CUT_READS {
                let (k, off, len) = reads[next];
                under_way.push_back((k, d.start_read(base + off, len)?));
                next += 1;
            }
            if let Some((k, read)) = under_way.pop_front() {
                let buf = read.await.map_err(err)?;
                sound = c.put(k, js_sys::Uint8Array::new(&buf).to_vec()).is_ok();
            }
        }
        if sound {
            return Ok(c.finish());
        }
    }
    let whole = d.read_at(base, e.size as usize).await?;
    crate::pregame::files::cut_whole(whole, &ask.groups)
}

/// A test server's port from the page's address, as natively its
/// environment variable (`pregame::port`): `?auth_port=29735` for
/// `EQOA_AUTH_PORT`, `?game_port=`, `?patch_port=`, `?news_port=`.
pub fn page_port(var: &str) -> Option<u16> {
    page_value(&var.trim_start_matches("EQOA_").to_ascii_lowercase())?.parse().ok()
}

/// Once a second, the wasm heap and, if enabled, the frame rate on the
/// status line after `what`.
fn rate(what: &'static str) {
    wasm_bindgen_futures::spawn_local(async move {
        let mut last = viewer::FRAMES.load(std::sync::atomic::Ordering::Relaxed);
        let mut since = web_time::Instant::now();
        loop {
            sleep(1000).await;
            let n = viewer::FRAMES.load(std::sync::atomic::Ordering::Relaxed);
            // over the time that really passed: a hidden tab's timers are slowed (once a
            // minute after a while) while its frames go on (`hidden_tick`), so the first
            // reading after it comes back covers all of that (petition 7125: "1000+ fps")
            let secs = since.elapsed().as_secs_f64();
            since = web_time::Instant::now();
            let mem = wasm_bindgen::memory().dyn_into::<js_sys::WebAssembly::Memory>().map_or(0.0, |m| m.buffer().dyn_into::<js_sys::ArrayBuffer>().map_or(0.0, |b| b.byte_length() as f64));
            let [lead, dry] = &crate::audio::PAGE_SOUND;
            let lead = lead.load(std::sync::atomic::Ordering::Relaxed);
            let sound = if lead > 0 { format!(" · sound +{lead} ms, dry {}", dry.load(std::sync::atomic::Ordering::Relaxed)) } else { String::new() };
            let fps = if crate::settings::client().show_fps {
                format!(" · {} fps", (f64::from(n.wrapping_sub(last)) / secs.max(0.001)).round())
            } else {
                String::new()
            };
            // the status line only: once a second in the console would bury
            // everything else
            let line = format!("{what}{fps} · {:.0} MB{sound}", mem / 1048576.0);
            call_page("eqoaStatus", &JsValue::from_str(&line));
            last = n;
        }
    });
}

/// Whether this animation frame is drawn under the options' Frame Rate
/// (`settings::frame_due`). Mobile browsers and WebGL2 default to 30 FPS.
/// `?uncapped` lifts that default. A saved Frame Rate takes precedence.
pub fn frame_due() -> bool {
    crate::settings::frame_due()
}

/// Whether the page's address has `?name` (or `&name`) in its query.
pub fn page_flag(name: &str) -> bool {
    web_sys::window().and_then(|w| w.location().search().ok()).is_some_and(|q| q.split(['?', '&']).any(|p| p == name))
}

/// The page's `?name=value`, if it has one.
pub fn page_value(name: &str) -> Option<String> {
    let q = web_sys::window()?.location().search().ok()?;
    q.split(['?', '&']).find_map(|p| p.strip_prefix(name)?.strip_prefix('=').map(str::to_string))
}

pub async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}

fn canvas() -> Result<web_sys::HtmlCanvasElement, String> {
    let doc = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
    doc.get_element_by_id("eqoa").ok_or("no canvas #eqoa")?.dyn_into().map_err(|_| "#eqoa is not a canvas".into())
}

/// Whether the page draws on WebGL2 even where WebGPU works: `?webgl` in its
/// address (a test, and a way round a WebGPU that misbehaves), or WebGL2
/// kept for this browser after WebGPU's device was lost and could not be made
/// again (`give_up`; main.js's `eqoaWebglKept`, which `?webgpu` overrides).
fn webgl_chosen() -> bool {
    if page_flag("webgl") {
        return true;
    }
    let Some(w) = web_sys::window() else { return false };
    js_sys::Reflect::get(&w, &"eqoaWebglKept".into())
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| f.call0(&JsValue::NULL).ok())
        .is_some_and(|v| v.is_truthy())
}

thread_local! {
    /// The backend the page draws on (`gfx`): what a lost device is made
    /// again on (`remake`), and what giving up falls back from (`give_up`).
    static BACKEND: std::cell::Cell<Option<wgpu::Backend>> = const { std::cell::Cell::new(None) };
    /// A new device in place of a lost one (`remake`): asked for, then its
    /// answer.
    static REMAKE: RefCell<Remake> = const { RefCell::new(Remake::Idle) };
}

enum Remake {
    Idle,
    Asking,
    Done(Result<viewer::PendingGfx, String>),
}

/// The device on the canvas, made before the event loop: WebGPU where the
/// browser has a working adapter, else WebGL2 (whose adapter is the canvas's
/// own context, so the surface comes first).
async fn gfx(canvas: web_sys::HtmlCanvasElement) -> Result<viewer::PendingGfx, String> {
    gfx_on(canvas, None, false).await
}

/// `gfx`, or with `again` a new device on that backend in place of a lost
/// one (`remake`); `fresh`, on a canvas put in the lost one's place
/// (`fresh_canvas`), which the window is made again on.
async fn gfx_on(canvas: web_sys::HtmlCanvasElement, again: Option<wgpu::Backend>, fresh: bool) -> Result<viewer::PendingGfx, String> {
    use winit::platform::web::WindowAttributesExtWebSys;
    let dpr = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio());
    let (w, h) = (((canvas.client_width() as f64) * dpr).max(1.0) as u32, ((canvas.client_height() as f64) * dpr).max(1.0) as u32);
    canvas.set_width(w);
    canvas.set_height(h);
    let webgl = match again {
        Some(b) => b == wgpu::Backend::Gl,
        None => webgl_chosen(),
    };
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    let instance = if webgl {
        desc.backends = wgpu::Backends::GL;
        wgpu::Instance::new(desc)
    } else if again.is_some() {
        // WebGPU again, and only WebGPU: with the detection, a browser that
        // has no WebGPU adapter for the moment (Chrome's, for a while after
        // its graphics card hung) left wgpu only WebGL2, asked for on a
        // canvas that has had a "webgpu" context, which gives none (every
        // try of 2026-11-21's crash report "canvas.getContext() returned
        // null"): WebGL2 is `remake`'s, on a fresh canvas
        desc.backends = wgpu::Backends::BROWSER_WEBGPU;
        wgpu::Instance::new(desc)
    } else {
        wgpu::util::new_instance_with_webgpu_detection(desc).await
    };
    let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone())).map_err(|e| format!("surface: {e}"))?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })
        .await
        .map_err(|e| format!("no graphics adapter: {e}"))?;
    let info = adapter.get_info();
    // WebGPU frees nothing on a drop: what models and zones let go is
    // destroyed (`render::dropped`, swept every frame)
    render::dropped::enable(info.backend == wgpu::Backend::BrowserWebGpu);
    status(&format!("graphics: {} ({:?}){}", info.name, info.backend, if again.is_some() { ", a new device in place of the lost one" } else { "" }));
    BACKEND.with(|b| b.set(Some(info.backend)));
    // what the renderer asks the device (`render::device_info`): Edge and
    // Chrome 131's GPUDevice has no adapterInfo (Heirloom crash report 3125)
    render::set_adapter_info(info.clone());
    crate::bugnote::set_graphics(&info);
    if let Some(ua) = web_sys::window().and_then(|w| w.navigator().user_agent().ok()) {
        crate::bugnote::set_browser(&ua);
    }
    let mobile = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"eqoaMobile".into()).ok())
        .is_some_and(|v| v.is_truthy());
    // the device's Graphics Preset: recommended, and a new install's kept
    // (`settings::note_device`); a page's WebGPU names no card
    crate::settings::note_device(&crate::presets::Device { name: &info.name, chip: crate::presets::Chip::of(info.device_type), page: true, mobile, gl: info.backend == wgpu::Backend::Gl });
    let rate = crate::settings::FrameRate::browser_default(mobile, info.backend == wgpu::Backend::Gl, page_flag("uncapped"));
    crate::settings::set_platform_rate(rate);
    // the rate the page keeps (the options' Frame Rate, else the platform's)
    match crate::settings::frame_rate() {
        crate::settings::FrameRate::Thirty => status(&format!("drawn at 30 frames a second (Options > {} > Frame Rate Limit)", crate::options::path_of(14).unwrap_or_default())),
        crate::settings::FrameRate::Sixty => status(&format!("drawn at 60 frames a second (Options > {} > Frame Rate Limit)", crate::options::path_of(14).unwrap_or_default())),
        crate::settings::FrameRate::Display => {}
    }
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() })
        .await
        .map_err(|e| format!("device: {e}"))?;
    // A device lost (a driver reset, the GPU process gone) draws nothing more:
    // a new one is made (`gpulost`, `viewer`'s `recover`). `Destroyed` is the
    // page closing, or a device let go.
    crate::gpulost::watch(&device, again.is_some());
    if info.backend == wgpu::Backend::Gl && (again.is_none() || fresh) {
        watch_webgl(&canvas);
    }
    let mut config = surface.get_default_config(&adapter, w, h).ok_or("the surface cannot be configured")?;
    // The bytes go out as the GS's do: no sRGB encode (render::TARGET_FORMAT).
    config.format = config.format.remove_srgb_suffix();
    surface.configure(&device, &config);
    let attrs = winit::window::Window::default_attributes().with_canvas(Some(canvas)).with_title("EQOA");
    let ps2_sums = render::fog16::supported(&adapter);
    Ok(viewer::PendingGfx { attrs, surface, config, device, queue, ps2_sums, new_window: fresh })
}

thread_local! {
    /// The browser took the page's WebGL2 context away (`watch_webgl`), and
    /// whether it gave it back since.
    static WEBGL_LOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static WEBGL_BACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the page draws with WebGL2 (`gpulost::again_soon`).
pub fn on_webgl() -> bool {
    BACKEND.with(std::cell::Cell::get) == Some(wgpu::Backend::Gl)
}

/// Whether the graphics device is lost (the spell-visual preview's, which
/// is not made again: it stops, `fxview`).
pub fn graphics_lost() -> bool {
    WEBGL_LOST.with(std::cell::Cell::get) || crate::gpulost::lost()
}

/// A WebGL2 context the browser takes away (its graphics process restarted,
/// a driver reset or hang, the graphics memory run out: Firefox does it
/// where Chromium's WebGPU loses its device) draws nothing more, and wgpu's
/// GL backend is never told: its fences never signal, so every frame's
/// uploads were held for good, about 60 MB of the heap a second, until its
/// 4 GB ran out a minute later and the client stopped on an `unreachable`
/// with nothing to say why (in Firefox, `WEBGL_lose_context`: a black canvas
/// at 30 fps, 259 MB to 4,095 MB in 70 s). The page's `webglcontextlost`
/// takes the device as lost at once (`gpulost`), its default prevented so
/// that the browser gives the context back (`webglcontextrestored`), and a
/// new device is made on it then (`remake`), the frames between drawing
/// nothing.
fn watch_webgl(canvas: &web_sys::HtmlCanvasElement) {
    let lost = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        e.prevent_default();
        WEBGL_BACK.with(|b| b.set(false));
        if WEBGL_LOST.with(|l| l.replace(true)) {
            return;
        }
        crate::gpulost::mark("the browser took the game's WebGL2 context away: its graphics process restarted, the graphics driver reset, or the graphics memory ran out");
    });
    if canvas.add_event_listener_with_callback("webglcontextlost", lost.as_ref().unchecked_ref()).is_ok() {
        lost.forget();
    }
    let back = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
        log("graphics: the browser gave the WebGL2 context back");
        WEBGL_BACK.with(|b| b.set(true));
    });
    if canvas.add_event_listener_with_callback("webglcontextrestored", back.as_ref().unchecked_ref()).is_ok() {
        back.forget();
    }
}

/// How long a WebGL2 page waits for its context back.
const WEBGL_BACK_MS: i32 = 10_000;

/// Before WebGL2 is asked for again on `canvas`, the page's own: a context the
/// browser took away is waited for (`webglcontextrestored`), up to
/// `WEBGL_BACK_MS`; one it never took (a refused call on a WebGL2 page, or
/// memory run out) is there already, and its "restored" never comes. Whether
/// it can be asked for.
async fn webgl_ready(canvas: &web_sys::HtmlCanvasElement) -> bool {
    // the event of a loss that first raised an error comes as a task of its own
    sleep(500).await;
    let taken = || {
        let gl = canvas.get_context("webgl2").ok().flatten().and_then(|c| c.dyn_into::<web_sys::WebGl2RenderingContext>().ok());
        gl.is_some_and(|c| c.is_context_lost()) || (WEBGL_LOST.with(std::cell::Cell::get) && !WEBGL_BACK.with(std::cell::Cell::get))
    };
    let mut waited = 500;
    while taken() {
        if waited >= WEBGL_BACK_MS {
            return false;
        }
        sleep(100).await;
        waited += 100;
    }
    true
}

thread_local! {
    /// The page fell back from WebGPU to WebGL2 (`remake`), for
    /// `recovered`'s notice and `give_up`'s.
    static FELL_BACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// `remake` went on to WebGL2 after WebGPU's tries.
    static TRIED_FALLBACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// `remake`'s last WebGL2 try was refused a context on a fresh canvas:
    /// the browser blocks the page from WebGL2 too, so keeping WebGL2 for
    /// its next load is no help (`give_up`).
    static WEBGL_REFUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A fresh canvas in the page's in place of its own, for WebGL2 after
/// WebGPU (a canvas that has had a "webgpu" context never gives a "webgl2"
/// one): its attributes copied (the id, so the page's stylesheet sizes it as
/// it did the old, and the tabindex), the focus moved to it if the old had
/// it, and the page told (main.js's `eqoaCanvasNew`, which puts its own
/// listeners on it). winit's are put on it as the window is made again on it
/// (`viewer`'s `recover`); the old one's go with the old window.
fn fresh_canvas() -> Result<web_sys::HtmlCanvasElement, String> {
    let old = canvas()?;
    let doc = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
    let new: web_sys::HtmlCanvasElement = doc.create_element("canvas").map_err(|_| "no canvas made")?.dyn_into().map_err(|_| "not a canvas")?;
    for name in old.get_attribute_names().iter() {
        if let Some(name) = name.as_string()
            && let Some(v) = old.get_attribute(&name)
        {
            let _ = new.set_attribute(&name, &v);
        }
    }
    let focused = doc.active_element().is_some_and(|e| JsValue::from(e) == JsValue::from(old.clone()));
    old.replace_with_with_node_1(&new).map_err(|e| format!("the canvas not replaced: {e:?}"))?;
    if focused {
        let _ = new.focus();
    }
    call_page("eqoaCanvasNew", &new);
    log("graphics: a fresh canvas in place of the old one, for WebGL2");
    Ok(new)
}

/// A new device in place of the lost one (`viewer`'s `recover`, each frame
/// while it is lost): asked for the first time, then `None` until the
/// browser's answer, then the device, or why none could be had. The way to
/// it is `gpulost::page::plan`'s: on WebGPU, WebGPU again for about 50 s
/// (each try a new instance and a fresh adapter: `navigator.gpu.
/// requestAdapter()` again, never the lost device's), then WebGL2 on a fresh
/// canvas (`fresh_canvas`), kept for the rest of the page's life; on WebGL2,
/// WebGL2 again (once the browser gives its context back, if it took it),
/// then on a fresh canvas.
///
/// `old`, the lost device, destroyed at the first ask: the game goes on
/// writing to it while it waits for the new one, and what is written to a
/// destroyed device is refused and dropped.
///
/// - On WebGL2 wgpu kept every write made to a lost context, for a
///   submission that never finishes (its fence never signals): a page's
///   memory grew by several MB a second until the new device came, to the
///   end of it after a long wait (crash reports of 2026-12: hundreds of MB
///   between "asking the browser for a new one" and the stop).
/// - On WebGPU a page keeps a device dropped, and all made on it, until its
///   garbage collector comes by (wgpu's WebGPU backend destroys nothing on a
///   drop), and a new one made beside it ran out of graphics memory at once
///   (Firefox's and Chrome's crash reports of 2026-12: "out of graphics
///   memory", "E_OUTOFMEMORY" within seconds of a recovery).
pub fn remake(old: Option<&wgpu::Device>) -> Option<Result<viewer::PendingGfx, String>> {
    let asked = REMAKE.with(|r| {
        let mut r = r.borrow_mut();
        match std::mem::replace(&mut *r, Remake::Asking) {
            Remake::Idle => Ok(false),
            Remake::Asking => Ok(true),
            Remake::Done(d) => {
                *r = Remake::Idle;
                Err(d)
            }
        }
    });
    match asked {
        Ok(true) => return None,
        Err(d) => return Some(d),
        Ok(false) => {}
    }
    let backend = BACKEND.with(std::cell::Cell::get).unwrap_or(wgpu::Backend::BrowserWebGpu);
    // a page on WebGPU that goes on to WebGL2 says so
    let webgpu = backend != wgpu::Backend::Gl;
    if let Some(d) = old {
        d.destroy();
    }
    status(&format!("graphics: the device was lost ({}): asking the browser for a new one", crate::gpulost::why()));
    wasm_bindgen_futures::spawn_local(async move {
        let r = async {
            let mut last = String::new();
            // the fresh canvas, once a leg has made it
            let mut fresh: Option<web_sys::HtmlCanvasElement> = None;
            WEBGL_REFUSED.with(|r| r.set(false));
            for leg in crate::gpulost::page::plan(backend) {
                let canvas = if leg.fresh_canvas {
                    match &fresh {
                        Some(c) => {
                            status(&format!(
                                "graphics: the browser refuses {} for now ({last}): trying WebGL2 for {} s more",
                                if webgpu { "both WebGPU and WebGL2" } else { "WebGL2" },
                                crate::gpulost::page::total_ms(leg.pauses_ms) / 1000
                            ));
                            c.clone()
                        }
                        None => {
                            if webgpu {
                                TRIED_FALLBACK.with(|t| t.set(true));
                                status(&format!(
                                    "graphics: no new WebGPU device within {} s ({last}): trying WebGL2",
                                    crate::gpulost::page::total_ms(&crate::gpulost::page::WEBGPU_PAUSES_MS) / 1000
                                ));
                            } else {
                                status(&format!("graphics: no new WebGL2 device on the page's canvas ({last}): trying a fresh one"));
                            }
                            // WebGL2's own losses on the old canvas are not this one's
                            WEBGL_LOST.with(|l| l.set(false));
                            let c = fresh_canvas()?;
                            fresh = Some(c.clone());
                            c
                        }
                    }
                } else {
                    let canvas = canvas()?;
                    if leg.backends == [wgpu::Backend::Gl] {
                        if !webgl_ready(&canvas).await {
                            // on to a fresh canvas's legs
                            last = format!("the browser did not give the WebGL2 context back within {} s", WEBGL_BACK_MS / 1000);
                            log(&format!("graphics: {last}"));
                            continue;
                        }
                        WEBGL_LOST.with(|l| l.set(false));
                    }
                    canvas
                };
                for (k, pause) in leg.pauses_ms.iter().enumerate() {
                    sleep(*pause).await;
                    // each try a new instance and adapter (a failed try's
                    // surface let go); the fresh canvas's window is made by
                    // `recover` on the device that comes
                    for &b in leg.backends {
                        match gfx_on(canvas.clone(), Some(b), leg.fresh_canvas).await {
                            Ok(p) => {
                                if webgpu && leg.fresh_canvas && b == wgpu::Backend::Gl {
                                    FELL_BACK.with(|f| f.set(true));
                                }
                                WEBGL_REFUSED.with(|r| r.set(false));
                                return Ok(p);
                            }
                            Err(e) => {
                                log(&format!("graphics: try {} for a new {b:?} device: {e}", k + 1));
                                if b == wgpu::Backend::Gl && leg.fresh_canvas && e.contains("getContext") {
                                    WEBGL_REFUSED.with(|r| r.set(true));
                                }
                                last = e;
                            }
                        }
                    }
                }
            }
            Err(format!("the browser gave no new graphics device ({last})"))
        }
        .await;
        REMAKE.with(|s| *s.borrow_mut() = Remake::Done(r));
    });
    None
}

/// A new device is in place of the lost one (`viewer`'s `reattach`): said on
/// the page, the game having gone on.
pub fn recovered() {
    let webgl = if FELL_BACK.with(|f| f.replace(false)) {
        TRIED_FALLBACK.with(|t| t.set(false));
        " WebGPU could not be had again, so the game now draws with WebGL2 until the page is reloaded."
    } else {
        ""
    };
    call_page("eqoaGraphicsBack", &JsValue::from_str(&format!("The graphics card stopped for a moment ({}). The game made its graphics again and went on: you are still where you were.{webgl}", short_why())));
}

/// The loss's reason, its first line, for a notice.
fn short_why() -> String {
    let w = crate::gpulost::why();
    let w = w.lines().next().unwrap_or("").trim().to_string();
    if w.is_empty() { "the browser did not say why".into() } else { w }
}

/// No new device could be had (`why`): the client stops with its notice. On
/// WebGPU the page keeps WebGL2 for its next load in this browser (main.js's
/// `eqoaWebglKeep`: its card says so, with a way back), which a graphics
/// process that keeps losing WebGPU's devices may still draw on.
pub fn give_up(why: &str) {
    let backend = BACKEND.with(std::cell::Cell::get);
    if WEBGL_REFUSED.with(std::cell::Cell::get) {
        // the browser refused the page WebGL2 (as well as WebGPU, where it
        // had it): nothing is kept for the next load, which may well have
        // them again
        let refused = if backend != Some(wgpu::Backend::Gl) || TRIED_FALLBACK.with(std::cell::Cell::get) {
            "both WebGPU and WebGL2 for over 3 minutes"
        } else {
            "WebGL2 for over 2 minutes"
        };
        crash(
            "The graphics stopped",
            &format!("{why}. The browser refused this page {refused} after the graphics card stopped (browsers block a page from the graphics card for a while after it hangs). Reload the page to play again; if it happens again, restart the browser."),
        );
        return;
    }
    if backend == Some(wgpu::Backend::BrowserWebGpu) || TRIED_FALLBACK.with(std::cell::Cell::get) {
        call_page("eqoaWebglKeep", &JsValue::from_str(why));
        crash("The graphics stopped", &format!("{why}. This page will use WebGL2 from now on in this browser (the start card says so, and can go back to WebGPU)."));
        return;
    }
    let lighting = crate::settings::client();
    let heavy = if lighting.dynamic_lighting && (lighting.light_shadows || lighting.sun_shadows) {
        format!(" If it happens again, turn off Light Shadows and Sun Shadows (Options > {}): they ask the most of the graphics card.", crate::options::path_of(53).unwrap_or_default())
    } else {
        String::new()
    };
    crash("The graphics stopped", &format!("{why}.{heavy}"));
}

/// The graphics device lost at the next frame, as a test's
/// (`window.eqoaLoseDevice()`, `gpulost::test`): the recovery proved in a
/// browser.
#[wasm_bindgen]
pub fn lose_device() {
    crate::gpulost::ask_loss();
}

/// The browser threw from a WebGPU call on the client's device (web/gpuguard.js,
/// Safari's InvalidStateError once its graphics process has gone): the
/// device taken as lost, and a new one made in its place (`gpulost`,
/// `remake`), the game going on.
#[wasm_bindgen]
pub fn gpu_threw(what: String) {
    crate::gpulost::browser_threw_call(&what);
}

/// Files every scene loads after its own (main.rs's `SHARED`).
const SHARED: &[&str] = &["CHARCUST.CSF", "CHARFACE.CSF", sky::FILE];

async fn add(lib: &mut Library, disc: &mut WebDisc, name: &str) -> Result<usize, String> {
    status(&format!("reading {name}"));
    let c = disc.container(name).await?;
    Ok(lib.add(name, c))
}

fn js(e: String) -> JsValue {
    status(&format!("error: {e}"));
    JsValue::from_str(&e)
}

/// `eqoa view` in the page: `args` is `<file> [model]`, `<world> zone <n>` or
/// `<world> walk <n>`.
#[wasm_bindgen]
pub async fn view(file: web_sys::File, args: String) -> Result<(), JsValue> {
    let a: Vec<String> = args.split_whitespace().map(String::from).collect();
    let r: Result<(), String> = async {
        let mut disc = WebDisc::open(file).await?;
        crate::stream::set_source_factory(disc.zone_sources());
        hooks_2002();
        let name = a.first().ok_or("which file?")?;
        let mut lib = Library::new();
        let main = add(&mut lib, &mut disc, name).await?;
        for s in SHARED {
            if !s.eq_ignore_ascii_case(name) {
                add(&mut lib, &mut disc, s).await?;
            }
        }
        // A zone of a deferred world, read now (its neighbours come as the walk does).
        async fn zone(disc: &WebDisc, lib: &mut Library, main: usize, index: usize) -> Result<(), String> {
            if lib.zone(main, index).is_some() {
                return Ok(());
            }
            let (off, len) = lib.zone_range(main, index).ok_or("no such zone")?;
            let e = disc.find(&lib.files[main].0).ok_or("the world left the disc")?.clone();
            let b = disc.read_at(e.lba as u64 * iso::SECTOR + off, len).await?;
            crate::stream::install(lib, main, index, b)
        }
        let src = match &a[1..] {
            [z, n] if z == "walk" => {
                add(&mut lib, &mut disc, "CHAR.ESF").await?;
                let index: usize = n.parse().map_err(|_| "walk <zone number>")?;
                zone(&disc, &mut lib, main, index).await?;
                let character = lib.lookup(viewer::HUMAN).ok_or("no human model")?;
                viewer::Source::Walk { file: main, index, character, spawn: None }
            }
            [z, n] if z == "zone" => {
                let index: usize = n.parse().map_err(|_| "zone <zone number>")?;
                zone(&disc, &mut lib, main, index).await?;
                let (file, zone) = lib.zone(main, index).ok_or("no such zone")?;
                viewer::Source::Zone { file, zone, index }
            }
            [] | [_] => {
                let list = crate::scene::list_models(&lib, main);
                let index = match a.get(1) {
                    None => 0,
                    Some(m) => match m.strip_prefix("0x") {
                        Some(hex) => {
                            let id = u32::from_str_radix(hex, 16).map_err(|_| "bad DictID")? as i32;
                            list.iter().position(|(d, _)| *d == id).ok_or("no model with that DictID")?
                        }
                        None => m.parse::<usize>().ok().filter(|&i| i < list.len()).ok_or("no such model")?,
                    },
                };
                if list.is_empty() {
                    return Err(format!("{name} has no models"));
                }
                viewer::Source::Models { list, index, tint: None }
            }
            _ => return Err("expected [model], zone <n> or walk <n>".into()),
        };
        let pending = gfx(canvas()?).await?;
        status("running");
        rate("viewing");
        viewer::run_with_gfx(lib, src, None, Some(pending)).map_err(|e| e.to_string())
    }
    .await;
    r.map_err(js)
}

/// One of the disc's DNAS modules unpacked by the disc's own library
/// (`dnas::unpack`): `UTIL.REL` and the `.AUT` in, the un-relocated SNR1
/// module out. For the page's worker (`web/unpack.js`); ~300M interpreted
/// instructions, so never on the page's own thread.
#[wasm_bindgen]
pub fn unpack_module(util: &[u8], aut: &[u8]) -> Result<Vec<u8>, JsValue> {
    dnas::unpack(util, aut).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// CLIENT and SUPPORT (the start menu, the HUD): `UTIL.REL` and the two
/// `.AUT`s read off the disc here, each unpacked by the page
/// (`window.eqoaUnpack`: a worker of its own, or the page's copy from a
/// visit before) while the session goes on, and kept (`modules::put`) for
/// play to take up when it comes. An image that fails `modules::check` is
/// unpacked once more past the page's copy, in case that copy is what is
/// wrong. On the Frontiers disc a module that still does not come is a
/// problem for the page to show; on another disc it is expected, and the
/// disc's own notice says so.
async fn unpack_modules(disc: &WebDisc, frontiers: bool) {
    use crate::modules::{self, Module};
    let missing = move |m: Module, why: &str| {
        let gives = m.gives();
        let text = format!("{}{} is missing ({}: {why}).", gives[..1].to_uppercase(), &gives[1..], m.name());
        if frontiers { problem(&format!("module-{}", m.name()), &text) } else { log(&text) }
    };
    let util = match disc.read("UTIL.REL").await {
        Ok(u) => u,
        Err(e) => {
            for m in Module::ALL {
                missing(m, &format!("UTIL.REL: {e}"));
            }
            return;
        }
    };
    for m in Module::ALL {
        if modules::get(m).is_some() {
            continue;
        }
        let aut = match disc.read(&format!("{}.AUT", m.name())).await {
            Ok(a) => a,
            Err(e) => {
                missing(m, &e);
                continue;
            }
        };
        let util = util.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let t = web_time::Instant::now();
            let unpack = |fresh: bool| {
                let (util, aut) = (util.clone(), aut.clone());
                async move {
                    let w = web_sys::window().ok_or("no window")?;
                    let f = js_sys::Reflect::get(&w, &"eqoaUnpack".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok()).ok_or("the page has no eqoaUnpack")?;
                    let args = js_sys::Array::of4(&m.name().into(), &js_sys::Uint8Array::from(&util[..]), &js_sys::Uint8Array::from(&aut[..]), &fresh.into());
                    let p = f.apply(&JsValue::NULL, &args).map_err(err)?;
                    let v = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(&p)).await.map_err(err)?;
                    let image = js_sys::Uint8Array::new(&v).to_vec();
                    modules::check(m, &image).map_err(String::from)?;
                    Ok::<_, String>(image)
                }
            };
            let r = match unpack(false).await {
                Err(e) if frontiers => {
                    log(&format!("{}: {e}; unpacking it again, past the page's copy", m.name()));
                    unpack(true).await
                }
                r => r,
            };
            match r {
                Ok(image) => {
                    log(&format!("{} in {:.1} s (unpacked off the disc, or the page's copy from before): {} is in", m.name(), t.elapsed().as_secs_f64(), m.gives()));
                    modules::put(m, image);
                }
                Err(e) => missing(m, &e),
            }
        });
    }
}

/// A thrown value as text.
fn err(e: JsValue) -> String {
    e.dyn_ref::<js_sys::Error>().map(|e| String::from(e.message())).or_else(|| e.as_string()).unwrap_or_else(|| format!("{e:?}"))
}

/// What `opts` names (`relay`, `server`, `authPort`, `gamePort`, `character`).
fn opt(opts: &JsValue, k: &str) -> Option<String> {
    js_sys::Reflect::get(opts, &k.into()).ok().and_then(|v| v.as_string()).filter(|v| !v.is_empty())
}

/// `eqoa` in the page: the game from its boot on the canvas (`pregame`):
/// the loading screens, the licence and the title, Station's login, the
/// server list, character select and creation, then the world. The page has
/// only handed over the disc image and the relay; `opts.server` is the
/// server to play on when the title's Network Setup keeps none (the page's
/// own host, as the relay resolves it).
#[wasm_bindgen]
pub async fn boot(file: web_sys::File, opts: JsValue) -> Result<(), JsValue> {
    keyboard_profile(crate::settings::pc_mode());
    let r: Result<(), String> = async {
        let relay = opt(&opts, "relay").ok_or("no relay address")?;
        status("reading the disc");
        let disc = WebDisc::open(file).await?;
        crate::stream::set_source_factory(disc.zone_sources());
        crate::stream::set_world_opener(disc.world_opener());
        // a decoration's art off any world's file (`decorlights`)
        crate::decorlights::set_asset_reader(disc.asset_reader());
        // the 2002 disc's art (`era`, F9): its reader and its ask
        hooks_2002();
        // a server's own worlds, built off this disc into the origin's
        // storage (`worlds`) where this browser can keep them; elsewhere the
        // server's offer is not taken, and a character of such a world starts
        // in its home city
        if worlds::usable().await {
            worlds::install(disc.file());
        } else {
            log("server worlds: this browser cannot keep them (no private storage for the page): a server's own world is not built here");
        }
        let (frontiers, which) = crate::discs::describe(disc.boot().await.as_deref());
        if !frontiers {
            problem("disc", &which);
        }
        // CLIENT and SUPPORT in their workers while the boot's pictures show
        {
            let d = disc.copy();
            wasm_bindgen_futures::spawn_local(async move { unpack_modules(&d, frontiers).await });
        }
        // the pregame's files, a request at a time off the image
        let d = disc.copy();
        crate::pregame::files::set_reader(Box::new(move |paths| {
            let slot: crate::pregame::files::Slot = Default::default();
            let (out, d, paths) = (slot.clone(), d.copy(), paths.to_vec());
            wasm_bindgen_futures::spawn_local(async move {
                let mut files = Vec::new();
                let mut r = Ok(());
                for p in &paths {
                    match d.read(p).await {
                        Ok(b) => files.push((p.clone(), b)),
                        Err(e) => {
                            r = Err(e);
                            break;
                        }
                    }
                }
                *out.borrow_mut() = Some(r.map(|_| files));
            });
            slot
        }));
        // the bodies of a server's races, out of CHAR.ESF by its directory
        // (`cut_page`); the 2002 disc's off the one in hand
        let d = disc.copy();
        crate::pregame::files::set_cutter(Box::new(move |ask| {
            let slot: crate::pregame::files::CutSlot = Default::default();
            let (out, d) = (slot.clone(), d.copy());
            wasm_bindgen_futures::spawn_local(async move {
                let r = match ask.era {
                    esf::Era::Frontiers => cut_page(d, &ask).await,
                    esf::Era::Y2002 => match disc_2002_copy() {
                        Some(d2) => cut_page(d2, &ask).await,
                        None => Err("no 2002 disc image (F9 asks for it)".to_string()),
                    },
                };
                *out.borrow_mut() = Some(r);
            });
            slot
        }));
        // Station's connection, the news and the game session, through the relay
        let (rt, ru) = (relay.clone(), relay.clone());
        crate::pregame::link::set_platform(crate::pregame::link::Platform {
            stream: Box::new(move |host, port| Box::new(relay::RelayTcp::open(&rt, host, port))),
            session: Box::new(move |host, port, user, token| relay::session(&ru, host, port, user, token)),
        });
        // the world entry's files, as `world_library` reads them natively
        crate::pregame::host::set_world_loader(world_loader(&disc));
        // the sound's own files, then the device (`Sound::with`)
        let mut sound_files = std::collections::HashMap::new();
        for path in ["DATA/AMBTRACK.ESF", "DATA2/UI.CSF", "DATA2/FX.CSF", "DATA2/SKY.CSF", "DATA/UISOUND.TXT"] {
            if let Ok(b) = disc.read(path).await {
                sound_files.insert(path.to_string(), b);
            }
        }
        let bgm = crate::bgm::Bgm::new(&disc.entries);
        crate::jukebox::set_disc(&disc.entries);
        let fetch = {
            let (bgm, file) = (bgm.clone(), disc.file());
            Box::new(move || bgm::fetch(&bgm, &file))
        };
        match crate::sound::Sound::with(&mut |p| sound_files.remove(p), crate::audio::Audio::web(Box::new(bgm), fetch)) {
            Some(s) => crate::sound::give(s),
            None => problem("sound", "No sound: the sound device did not start (VISoundDevice::Init failed)."),
        }
        let pending = gfx(canvas()?).await?;
        status("");
        call_page("eqoaBooted", &JsValue::NULL);
        rate("booted");
        let server = crate::settings::server().or_else(|| opt(&opts, "server"));
        viewer::run_boot_gfx(server, Some(pending)).map_err(|e| e.to_string())
    }
    .await;
    r.map_err(js)
}

/// The world entry's files in a page (`pregame::host::set_world_loader`):
/// the world file with the zones round the player read, the character art
/// every scene keeps, then CHAR.ESF and the rest, in `world_library`'s
/// order, on a reader of its own.
fn world_loader(disc: &WebDisc) -> crate::pregame::host::WorldLoader {
    let d0 = disc.copy();
    Box::new(move |player| {
        let slot: Rc<RefCell<Option<Result<crate::pregame::host::World, String>>>> = Default::default();
        let (out, mut d, player) = (slot.clone(), d0.copy(), player.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let r = async {
                let world = crate::play::login_world_file(&player);
                let mut lib = Library::new();
                let [x, _, z] = player.pos;
                // the world off the disc of the art drawn when that disc has
                // it (`era::world_era`: Tunaria off the 2002 disc), as natively
                let mut off_2002 = None;
                if crate::era::world_era(&world) == esf::Era::Y2002
                    && let Some(mut d2) = disc_2002_copy()
                {
                    status(&format!("reading {world} (the 2002 disc's)"));
                    let c = d2.container(&world).await?;
                    match places(&c, x, z) {
                        true => off_2002 = Some((d2, c)),
                        false => log(&format!("art: the 2002 disc's {world} places no zone at the spawn: Frontiers' world instead")),
                    }
                }
                let mut twin_zones = Vec::new();
                let (main, n) = match off_2002 {
                    Some((d2, c)) => {
                        let main = lib.add_from(&world, c, esf::Era::Y2002);
                        twin_zones = crate::stream::fill_set(&lib, main, x, z).iter().map(|w| w.0).collect();
                        (main, d2.fill(&mut lib, main, x, z).await?)
                    }
                    // a server's own world (`worlds`): its file in the
                    // origin's storage, read as a disc of that one file
                    None => match worlds::disc_of(&world) {
                        Some(mut w) => {
                            status(&format!("reading {world} (built from the disc, kept in this browser)"));
                            let main = add(&mut lib, &mut w, &world).await?;
                            (main, w.fill(&mut lib, main, x, z).await?)
                        }
                        None => {
                            let main = add(&mut lib, &mut d, &world).await?;
                            (main, d.fill(&mut lib, main, x, z).await?)
                        }
                    },
                };
                log(&format!("{n} zones read round the spawn"));
                for name in SHARED.iter().copied().chain(["CHAR.ESF", "ITEM.ESF", "ARIAL.CSF", "UI.CSF", "ARIALUI.CSF", "ITEMICON.ESF", "SPELLFX.CSF", "FX.CSF", "ADDART.CSF"]) {
                    add(&mut lib, &mut d, name).await?;
                    // a server's patch's own names for CHAR.ESF's art (`s2`:
                    // the reference server's set 9), as natively
                    if name == "CHAR.ESF" {
                        crate::s2::get().register_art(&mut lib);
                    }
                }
                // a server's patch's own art (`s2`: the reference server's ss-art.csf,
                // robes 4 and 5), out of the server's folder, as natively
                crate::s2::get().load_patch_art(&mut lib, |message| log(&message));
                // the disc's art that draws everywhere (`discart`), as natively
                let art = d.disc_art(&lib).await;
                crate::discart::add(&mut lib, &art);
                // the 2002 disc's art while it is the art drawn (`era`, F9):
                // its files in place of their namesakes, read with the world's
                if crate::era::reads_2002()
                    && let Some(d2) = disc_2002_copy()
                {
                    status("reading the 2002 disc's art");
                    let names = crate::era::names_of(&lib);
                    let art: Vec<(String, esf::Container)> = read_2002(&d2, &names)
                        .await?
                        .into_iter()
                        .map(|(n, b)| esf::Container::open(b).map(|c| (n.clone(), c)).map_err(|e| format!("{n}: {e}")))
                        .collect::<Result<_, _>>()?;
                    let k = crate::era::install(&mut lib, art);
                    lib.set_view(crate::era::current());
                    crate::era::dress(&mut lib, crate::era::items());
                    log(&format!("art: {k} of the 2002 disc's files stand in for Frontiers'"));
                }
                // the 2002 disc's Tunaria with Frontiers' as its twin, for its
                // effect volumes and streamed audio, after the other files as
                // natively (`main.rs`'s `add_twin`)
                if crate::stream::wants_twin(lib.era_of(main)) {
                    status(&format!("reading {world}'s effect volumes and streamed audio (Frontiers')"));
                    d.twin(&mut lib, main, &twin_zones).await?;
                }
                let index = vi::world::World::<vi::fpu::Ee>::zone_at(lib.file(main), x, z).ok_or("no zone at the player's position")?;
                let character = lib.lookup(viewer::HUMAN).ok_or("no human model")?;
                // Msg000D: SetLocation at the dump's place, its height the server's
                let spawn = crate::walker::Spawn { pos: player.pos, heading: player.hpr[0], placing: crate::walker::Placing::AsGiven };
                Ok::<_, String>((lib, viewer::Source::Walk { file: main, index, character, spawn: Some(spawn) }))
            }
            .await;
            *out.borrow_mut() = Some(r);
        });
        crate::pregame::link::Later::Slot(slot)
    })
}
