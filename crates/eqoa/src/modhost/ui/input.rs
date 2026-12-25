use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;
use winit::event::KeyEvent;
use winit::keyboard::{Key, NamedKey};

const KEY_RING_SIZE: usize = 128;
const TEXT_CAPTURE_LAPSE_SECS: f32 = 1.0;
#[path = "text_capture.rs"]
pub(crate) mod native;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawKeyEvent {
    pub key: u8,
    pub is_down: bool,
    pub seq: u32,
}



pub struct InputState {
    // Keyboard hook state
    pub key_hook_installed: bool,
    pub key_hook_desired: bool,
    pub hook_claims: HashSet<String>,
    pub key_claims: HashMap<u8, String>,
    pub suppress_shadow: HashMap<u8, bool>,
    /// The `eqoa.input.claim("Escape")` claims of mod windows, oldest first, each with its `suppress`: the last one holds
    /// Escape (it is `key_claims`' Escape owner), the others wait in line and take it in turn (`mirror_escape`).
    pub escape_line: Vec<(String, bool)>,
    pub text_capture_owners: HashMap<String, Instant>,
    pub text_capture: bool,
    pub key_events: Vec<RawKeyEvent>,
    pub key_cursors: HashMap<String, u32>,
    pub unowned_cursor: u32,
    pub event_seq: u32,
    pub dropped_keys: u32,

    // D-pad hook state
    pub dpad_installed: bool,
    pub dpad_desired: bool,
    pub dpad_rotated: bool,
    pub dpad_claims: HashSet<String>,
    pub dpad_requests: HashMap<String, bool>,
    pub dpad_error: Option<String>,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            key_hook_installed: false,
            key_hook_desired: false,
            hook_claims: HashSet::new(),
            key_claims: HashMap::new(),
            suppress_shadow: HashMap::new(),
            escape_line: Vec::new(),
            text_capture_owners: HashMap::new(),
            text_capture: false,
            key_events: Vec::with_capacity(KEY_RING_SIZE),
            key_cursors: HashMap::new(),
            unowned_cursor: 0,
            event_seq: 0,
            dropped_keys: 0,

            dpad_installed: false,
            dpad_desired: false,
            dpad_rotated: false,
            dpad_claims: HashSet::new(),
            dpad_requests: HashMap::new(),
            dpad_error: None,
        }
    }
}

thread_local! {
    static INPUT_STATE: RefCell<InputState> = RefCell::new(InputState::default());
    static LIVE_REPORT: std::cell::Cell<Option<crate::input::Report>> = const {std::cell::Cell::new(None)};
    static FOCUSED: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};
}

pub(crate) fn observe_report(report: &mut crate::input::Report, connected: bool, gameplay: bool) {
    let before = LIVE_REPORT.with(|r| r.replace(connected.then_some(*report)));
    let after = connected.then_some(*report);
    if before != after && crate::modhost::api::core::capture_requested() {
        crate::modhost::api::core::defer(512, move |c| {
            c.emit("input.pad",serde_json::json!({"before":before.map(native::pad_value),"after":after.map(native::pad_value)}))
        });
    }
    if gameplay && is_dpad_rotated() {
        let b = report.buttons;
        let d = b & 0x00f0;
        report.buttons = (b & !0x00f0) | ((d << 1) & 0x00e0) | ((d >> 3) & 0x0010);
    }
}
pub(crate) fn focus(focused: bool) {
    FOCUSED.with(|f| f.set(focused));
    if !focused {
        // A mod window's hold on the controller ends when the system takes the focus
        crate::modhost::api::window_sessions::focus_lost();
        PRESSES.with(|c| c.borrow_mut().clear());
        INPUT_STATE.with(|s| {
            let mut state = s.borrow_mut();
            // Claims describe live VM intent, not a held physical key. The
            // unchanged legacy VM caches AcquireKey success across focus changes.
            // Keep those leases; only revoke pending input and editor capture.
            // Capture::focus_lost separately releases physical press ownership.
            state.key_events.clear();
            let seq = state.event_seq;
            state
                .key_cursors
                .values_mut()
                .for_each(|cursor| *cursor = seq);
            state.unowned_cursor = seq;
            state.text_capture_owners.clear();
            state.text_capture = false;
        });
    }
}
pub(crate) fn native_get(lua: &mlua::Lua) -> mlua::Result<mlua::Value> {
    let pad=LIVE_REPORT.with(|r|r.get().map(|r|{let d=r.data();let names=["select","l3","r3","start","up","right","down","left","l2","r2","l1","r1","triangle","circle","cross","square"];
        serde_json::json!({"buttons":names.iter().enumerate().filter_map(|(i,n)|(r.buttons&(1<<i)!=0).then_some(n)).collect::<Vec<_>>(),"left":{"x":r.sticks[2],"y":r.sticks[3]},"right":{"x":r.sticks[0],"y":r.sticks[1]},"raw_left":{"x":d[6],"y":d[7]},"raw_right":{"x":d[4],"y":d[5]}})
    }));
    crate::modhost::api::record(
        lua,
        "eqoa.input.InputState",
        &serde_json::json!({"focused":FOCUSED.with(|f|f.get()),"pad":pad,"text_capture":is_text_capture_active()}),
    )
}

pub fn reset_input_state() {
    INPUT_STATE.with(|s| {
        *s.borrow_mut() = InputState::default();
    });
    set_modifiers((false, false, false));
    set_super(false);
    PRESSES.with(|c| c.borrow_mut().clear());
}

/// The input state when a world is left (`Core::reset`: a zone, a teleport, a respawn, a disconnect): everything of
/// `reset_input_state`, except the claims of a package with no `mod.json` (its owner names carry `:legacy:`). The legacy API
/// has no "claims end with the world" rule: a package claims its key hook and its rotated d-pad once and its own code
/// never claims them again (`Input.Update` only suspends them while the game is not in a world), so a package that
/// claimed before a zone lost them for good. Claims
/// of the eqoa/1 API (`eqoa.input.claim`, `capture_text`) do end with the world, as the spec says, and the mods claim
/// them again on `world.entered`.
pub fn reset_input_state_for_world() {
    INPUT_STATE.with(|s| {
        let mut old = s.borrow_mut();
        let legacy = |owner: &String| owner.contains(":legacy:");
        let mut kept = InputState::default();
        kept.hook_claims = old.hook_claims.iter().filter(|o| legacy(o)).cloned().collect();
        kept.key_claims = old.key_claims.iter().filter(|(_, o)| legacy(o)).map(|(k, o)| (*k, o.clone())).collect();
        kept.suppress_shadow = old.suppress_shadow.iter().filter(|(k, _)| kept.key_claims.contains_key(k)).map(|(k, v)| (*k, *v)).collect();
        kept.dpad_claims = old.dpad_claims.iter().filter(|o| legacy(o)).cloned().collect();
        kept.dpad_requests = old.dpad_requests.iter().filter(|(o, _)| legacy(o)).map(|(o, v)| (o.clone(), *v)).collect();
        if !kept.hook_claims.is_empty() {
            kept.key_hook_installed = old.key_hook_installed;
            kept.key_hook_desired = old.key_hook_desired;
        }
        if !kept.dpad_claims.is_empty() {
            kept.dpad_installed = old.dpad_installed;
            kept.dpad_desired = old.dpad_desired;
            kept.dpad_rotated = kept.dpad_requests.values().any(|v| *v);
        }
        *old = kept;
    });
    set_modifiers((false, false, false));
    set_super(false);
    PRESSES.with(|c| c.borrow_mut().clear());
}

thread_local! {
    /// Ctrl, Alt and Shift as the window last said them (`ModifiersChanged`).
    static MODIFIERS: std::cell::Cell<(bool, bool, bool)> = const { std::cell::Cell::new((false, false, false)) };
}

pub(crate) fn set_modifiers(held: (bool, bool, bool)) {
    MODIFIERS.with(|m| m.set(held));
}

thread_local! {
    /// Super (Cmd) as the window last said it. The game names no combo with it
    /// (`App::key_name`), so it is kept apart.
    static SUPER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The names each key (by its own name) went down with, kept until it is let go,
    /// as `App::key_name` keeps `key_names`: a release is named as its press was.
    static PRESSES: RefCell<HashMap<String, Press>> = RefCell::new(HashMap::new());
}

pub(crate) fn set_super(held: bool) {
    SUPER.with(|m| m.set(held));
}

pub(crate) fn modifiers() -> (bool, bool, bool) {
    MODIFIERS.with(|m| m.get())
}

/// Routes a live logical key after native chat/menu and ImGui focus gating.
/// Kept independent of WindowEvent so tests exercise exactly the live policy.
pub(crate) fn route_mod_key(
    key: &Key,
    down: bool,
    repeat: bool,
    synthetic: bool,
    plain_play: bool,
    keyboard: bool,
) {
    route_mod_key_based(key, None, down, repeat, synthetic, plain_play, keyboard);
}

/// What a key press was named, at the press: the key as it typed (`key`) and how mods name
/// it (`combo`: the modifiers held written before the key, Super first).
#[derive(Clone)]
struct Press {
    key: String,
    combo: String,
    /// The mods that heard the press (`None`: every mod): its release goes to them, so a mod that saw a key go down
    /// always sees it come up, and no other mod hears a release of a press it never had.
    audience: Option<Rc<[u64]>>,
}

impl Press {
    /// A key with nothing known of its press: just the key, for every mod.
    fn plain(plain: &str) -> Press {
        Press { key: plain.to_string(), combo: plain.to_string(), audience: None }
    }
}

/// The names of the press of a key that typed `plain` and is `own` by its place on the
/// keyboard, from the modifiers held now. A mod's key is that name: Shift+Space is a key of
/// its own, whatever the layout types (`bindpage`, the rule).
fn press_names(plain: &str, own: &str, editor: bool) -> Press {
    let (ctrl, alt, shift) = modifiers();
    let sup = SUPER.with(|m| m.get());
    let combo = if (ctrl || alt || shift || sup) && !editor {
        let named = crate::binds::combo_name(ctrl, alt, shift, own);
        if sup { format!("super+{named}") } else { named }
    } else {
        plain.to_string()
    };
    Press { key: plain.to_string(), combo, audience: None }
}

/// Whether this key going down is the manager row's key and the client should open or close the
/// Mods & Addons window for it. The same conditions as a mod key (plain play, no menu or editor
/// has the keyboard, not a repeat), and the one rule for who has the key (`manager_wins`). With
/// no key set, or any other key, it costs a lock and a compare and allocates nothing.
pub(crate) fn manager_key_pressed(
    key: &Key,
    base: Option<&'static str>,
    down: bool,
    repeat: bool,
    synthetic: bool,
    plain_play: bool,
    keyboard: bool,
) -> bool {
    if !down || repeat || synthetic || !plain_play || keyboard {
        return false;
    }
    if crate::modhost::controls::manager_blocked() {
        return false;
    }
    let (ctrl, alt, shift) = modifiers();
    let sup = SUPER.with(|m| m.get());
    if !crate::modhost::controls::manager_key_matches(key, base, (sup, ctrl, alt, shift)) || is_text_capture_active() {
        return false;
    }
    let Some(plain) = crate::binds::name_of(key) else {
        return false;
    };
    let own: &str = match base {
        Some(base) => base,
        None => &plain,
    };
    crate::modhost::controls::manager_wins(&press_names(&plain, own, false).combo)
}

/// Whether this key going down is a mod's alone: it has a modifier on it, a mod holds that
/// combination and would fire (`bindpage::owns_press`), and nothing keeps it from firing (a
/// menu or an editor has the keyboard, it is a repeat or synthetic). The mod runtime then
/// consumes the event, so the game does not also act on the plain key (Shift+Space is not a
/// jump while a mod has it). Its release and repeats follow the ownership the press took.
pub(crate) fn mod_owns_press(
    key: &Key,
    base: Option<&'static str>,
    down: bool,
    repeat: bool,
    synthetic: bool,
    plain_play: bool,
    keyboard: bool,
) -> bool {
    if !down || repeat || synthetic || !plain_play || keyboard {
        return false;
    }
    // no binding is on a modifier combination: nothing here can own a press
    if !crate::modhost::controls::any_combo_bound() {
        return false;
    }
    let (ctrl, alt, shift) = modifiers();
    if !(ctrl || alt || shift || SUPER.with(|m| m.get())) || is_text_capture_active() {
        return false;
    }
    if !crate::modhost::controls::has_rows() {
        return false;
    }
    let Some(plain) = crate::binds::name_of(key) else {
        return false;
    };
    let own: &str = match base {
        Some(base) => base,
        None => &plain,
    };
    crate::modhost::controls::owns_press(&press_names(&plain, own, false).combo)
}

/// A key let go is forgotten, whoever had the keyboard when it went (a menu, an ImGui window):
/// its press's names, if any were kept.
fn take_press(key: &Key, base: Option<&'static str>) -> Option<Press> {
    PRESSES.with(|m| {
        let mut m = m.borrow_mut();
        if m.is_empty() {
            return None;
        }
        let own = match base {
            Some(base) => base.to_string(),
            None => crate::binds::name_of(key)?,
        };
        m.remove(&own)
    })
}

/// `route_mod_key` with the key's own name by its place on the keyboard (`base`,
/// `binds::base_name`), which the game's own naming of a modified press uses.
pub(crate) fn route_mod_key_based(
    key: &Key,
    base: Option<&'static str>,
    down: bool,
    repeat: bool,
    synthetic: bool,
    plain_play: bool,
    keyboard: bool,
) {
    let remembered = if down { None } else { take_press(key, base) };
    // Nothing is listening: no name made, no event built.
    let editor = is_text_capture_active();
    if !(editor || crate::modhost::api::events::interested("input.key")) {
        return;
    }
    if synthetic || !plain_play || !(editor || (!repeat && !keyboard)) {
        return;
    }
    let Some(plain) = crate::binds::name_of(key) else {
        return;
    };
    let text = if editor && down {
        match key {
            Key::Character(s) => Some(s.to_string()),
            Key::Named(NamedKey::Space) => Some(" ".into()),
            _ => None,
        }
    } else {
        None
    };
    // The paste key while a mod's text entry has the keyboard is not the letter V: the clipboard's text comes instead
    // (`request_paste`, `poll_paste`), so a mod never asks for the clipboard.
    let text = if editor && down && paste_key_held(&plain) {
        if !repeat && let Some(vm) = text_capture_holder() {
            request_paste(vm);
        }
        None
    } else {
        text
    };
    // The names a press has, and a release or a repeat has its press's, as `App::key_name`
    // keeps `key_names`.
    let own: &str = match base {
        Some(base) => base,
        None => &plain,
    };
    // Who hears it (`key_audience`): a release whoever heard its press, a press or a repeat as the keyboard is held now.
    let press = if !down {
        remembered.unwrap_or_else(|| Press::plain(&plain))
    } else if repeat {
        let mut press = PRESSES
            .with(|m| m.borrow().get(own).cloned())
            .unwrap_or_else(|| press_names(&plain, own, editor));
        // a repeat goes as a press would now; the release then goes to every mod that heard the press or a repeat
        let now = key_audience(key, editor);
        let heard = match (&press.audience, &now) {
            (Some(had), Some(now)) => {
                let mut all: Vec<u64> = had.iter().chain(now.iter()).copied().collect();
                all.sort_unstable();
                all.dedup();
                Some(Rc::from(all))
            }
            _ => None,
        };
        PRESSES.with(|m| {
            if let Some(kept) = m.borrow_mut().get_mut(own) {
                kept.audience = heard;
            }
        });
        press.audience = now;
        press
    } else {
        let mut press = press_names(&plain, own, editor);
        press.audience = key_audience(key, editor);
        PRESSES.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() >= 64 {
                m.clear();
            }
            m.insert(own.to_string(), press.clone());
        });
        press
    };
    let audience: Option<std::sync::Arc<[u64]>> = press.audience.as_deref().map(std::sync::Arc::from);
    crate::modhost::api::core::defer(256 + text.as_ref().map_or(0, String::len), move |c| {
        c.emit_for(audience, "input.key", serde_json::json!({"key":press.key,"combo":press.combo,"down":down,"repeat":repeat,"synthetic":false,"text":text}));
    });
}

// ---- one press does one thing: who hears a key ----------------------------------------------------------------------
//
// The rule: in a mod's window one press of a key does one thing. A key typed into a mod's text box is
// that text box's and no other mod's: while a mod's text editor holds the keyboard (`eqoa.input.capture_text`), `input.key`
// goes to the mods holding it and to no other. Escape goes to one window: the mod window that holds it (the newest
// `eqoa.input.claim("Escape")`, or the window the player last clicked), and when that window lets go the next in line
// holds it without asking again (`escape_line`). Only with no mod window holding Escape is it every mod's, and the game's.

/// Who hears a key going down now (`None`: every mod). While a mod's text editor holds the keyboard: the mods holding it
/// (a hold the client cannot put a VM to leaves the key with every mod, as before). Else Escape: the mod that holds it.
fn key_audience(key: &Key, editor: bool) -> Option<Rc<[u64]>> {
    if editor {
        let owners: Vec<String> = INPUT_STATE.with(|s| s.borrow().text_capture_owners.keys().cloned().collect());
        let mut vms = Vec::with_capacity(owners.len());
        for owner in &owners {
            vms.push(owner_vm(owner)?);
        }
        vms.sort_unstable();
        vms.dedup();
        return (!vms.is_empty()).then(|| Rc::from(vms));
    }
    if matches!(key, Key::Named(NamedKey::Escape)) {
        return escape_holder_vm().map(|vm| Rc::from([vm]));
    }
    None
}

const ESCAPE: u8 = 0x1B;

/// Whether a claim's owner is an `eqoa.input.claim` of a mod (`"\u{1f}<vm>:native:<id>"`), not a package with no `mod.json`'s.
fn native_claim(owner: &str) -> bool {
    owner_vm(owner).is_some() && owner.contains(":native:")
}

/// Whether a claim's mod can act on Escape now: it listens to `input.key` (a mod whose key handler failed, or that never
/// listened, cannot).
fn escape_live(owner: &str) -> bool {
    owner_vm(owner).is_some_and(|vm| crate::modhost::api::events::vm_listens(vm, "input.key"))
}

/// The mod whose window holds Escape now: the newest claim whose mod can act on it. `None` with no such claim (Escape is
/// then every mod's, and the game's), or while a package with no `mod.json` holds Escape.
pub(crate) fn escape_holder_vm() -> Option<u64> {
    let line: Vec<String> = INPUT_STATE.with(|s| s.borrow().escape_line.iter().map(|(o, _)| o.clone()).collect());
    line.iter().rev().find(|o| escape_live(o)).and_then(|o| owner_vm(o))
}

impl InputState {
    /// `key_claims`' Escape follows the line: the newest claim is the one on record (what `GetKeyOwner` and a legacy
    /// package's `AcquireKey` see). Who hears an Escape press and whether the game gets it are worked out at the press
    /// from the claims whose mods can act on it (`escape_holder_vm`, `escape_suppressed`). A package with no `mod.json`'s hold on Escape
    /// is never touched (a mod's claim is refused while one is held: `escape_claimable`).
    fn mirror_escape(&mut self) {
        match self.escape_line.last() {
            Some((owner, _)) => {
                let suppress = self.escape_line.iter().any(|(_, s)| *s);
                self.key_claims.insert(ESCAPE, owner.clone());
                self.suppress_shadow.insert(ESCAPE, suppress);
            }
            None => {
                if self.key_claims.get(&ESCAPE).is_some_and(|o| native_claim(o)) {
                    self.key_claims.remove(&ESCAPE);
                    self.suppress_shadow.remove(&ESCAPE);
                }
            }
        }
    }

    /// Whether an Escape press is kept from the game while mod windows claim it: while any claim whose mod can act on
    /// Escape asked for that (one window's `suppress = false` does not let Escape through past another's), never while
    /// none of them can act on it (the player is not left with an Escape nothing acts on). `None` with no mod claim.
    fn escape_suppressed(&self) -> Option<bool> {
        (!self.escape_line.is_empty()).then(|| self.escape_line.iter().any(|(o, s)| *s && escape_live(o)))
    }

    /// Whether a mod may claim Escape: it is free, or a mod window holds it (the new claim goes in front of it).
    pub(crate) fn escape_claimable(&self) -> bool {
        self.key_claims.get(&ESCAPE).is_none_or(|o| native_claim(o))
    }

    /// The owner of mod `vm`'s claim of Escape, if it has one (one per mod: `eqoa.input.claim("Escape")` again while it
    /// holds one gives back the same claim).
    pub(crate) fn escape_claim_of(&self, vm: u64) -> Option<String> {
        self.escape_line.iter().find(|(o, _)| owner_vm(o) == Some(vm)).map(|(o, _)| o.clone())
    }

    /// A mod window claims Escape: it holds it now, in front of the windows that held it before.
    pub(crate) fn escape_push(&mut self, owner: String, suppress: bool) {
        self.escape_line.push((owner, suppress));
        self.mirror_escape();
    }

    /// A claim of Escape ends (released): the next window in line holds it. `true` if it was in line.
    pub(crate) fn escape_remove(&mut self, owner: &str) -> bool {
        let before = self.escape_line.len();
        self.escape_line.retain(|(o, _)| o != owner);
        let removed = self.escape_line.len() != before;
        self.mirror_escape();
        removed
    }

    /// Every claim of Escape whose owner starts with `prefix` ends (its mod stopped).
    pub(crate) fn escape_drop_prefix(&mut self, prefix: &str) {
        self.escape_line.retain(|(o, _)| !o.starts_with(prefix));
        self.mirror_escape();
    }
}

/// Mod `vm`'s claim of Escape ends because its window can no longer act on Escape (its key handler or its drawing failed,
/// `native_events::deliver_data`): the window before it holds Escape, or the game has it.
pub(crate) fn escape_drop_vm(vm: u64) {
    let prefix = format!("\u{1f}{vm}:");
    INPUT_STATE.with(|s| s.borrow_mut().escape_drop_prefix(&prefix));
}

/// The player clicked mod `vm`'s window: it is in front, so its claim of Escape (if it has one) holds Escape.
pub(crate) fn escape_raise(vm: u64) {
    INPUT_STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(at) = s.escape_line.iter().rposition(|(o, _)| owner_vm(o) == Some(vm)) else {
            return;
        };
        if at + 1 != s.escape_line.len() {
            let claim = s.escape_line.remove(at);
            s.escape_line.push(claim);
            s.mirror_escape();
        }
    });
}

// ---- paste into a mod's text entry ----------------------------------------------------------------------------------
//
// The player's paste key, pressed while a mod's text entry holds the keyboard, brings the clipboard's text to that one mod
// as typed text, so a mod never asks for the clipboard. The recipient is fixed at the press (the VM whose text capture was
// held it), the text is handed to that VM alone (`Core::emit_to`), and it is dropped if that mod no longer holds the
// capture when the text comes, or the world's generation changed, or a newer press took over. One read at a time.

/// The most characters a paste brings.
const PASTE_MOST: usize = 4096;
/// A clipboard read that has not answered by then is let go: a later press may ask again, and the late answer is dropped.
const PASTE_STALE: std::time::Duration = std::time::Duration::from_secs(5);

/// Ctrl+V (Cmd+V on a Mac), as the game's own edit boxes take it (`viewer::clipboard_key`). Not with Alt held: Windows
/// reports AltGr as Ctrl+Alt, and AltGr+V is a letter on some layouts.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn paste_key_held(plain: &str) -> bool {
    let (ctrl, alt, _) = modifiers();
    let held = if cfg!(target_os = "macos") { SUPER.with(|m| m.get()) } else { ctrl };
    held && !alt && plain == "v"
}
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn paste_key_held(_: &str) -> bool {
    false
}

/// The VM a text capture's owner name belongs to (`"\u{1f}<vm>:..."`).
fn owner_vm(owner: &str) -> Option<u64> {
    owner.strip_prefix('\u{1f}')?.split(':').next()?.parse().ok()
}

/// The VMs whose text capture is live (renewed within the lapse), each with when it was last renewed.
fn live_text_captures() -> Vec<(u64, Instant)> {
    INPUT_STATE.with(|s| {
        let now = Instant::now();
        let s = s.borrow();
        s.text_capture_owners
            .iter()
            .filter(|(_, at)| now.duration_since(**at).as_secs_f32() <= TEXT_CAPTURE_LAPSE_SECS)
            .filter_map(|(owner, at)| Some((owner_vm(owner)?, *at)))
            .collect()
    })
}

/// Mod `vm` holds a live text capture (the player may be typing into it).
pub(crate) fn vm_has_text_capture(vm: u64) -> bool {
    live_text_captures().iter().any(|(v, _)| *v == vm)
}

/// The one mod a paste is for: the mod that holds a text capture. With two mods holding one at the press nobody can say
/// which the player meant, and a mod that renews its hold after the others each frame must not be able to take the paste:
/// then there is no recipient and nothing is read.
fn text_capture_holder() -> Option<u64> {
    let mut holders = live_text_captures().into_iter().map(|(vm, _)| vm).collect::<Vec<_>>();
    holders.sort_unstable();
    holders.dedup();
    if let [only] = holders[..] { Some(only) } else { None }
}

/// A paste asked for and not yet answered.
struct PendingPaste {
    vm: u64,
    generation: u64,
    epoch: u64,
    asked: Instant,
}

thread_local! {
    static PENDING_PASTE: RefCell<Option<PendingPaste>> = const { RefCell::new(None) };
}
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
static PASTED: std::sync::Mutex<Vec<(u64, Option<String>)>> = std::sync::Mutex::new(Vec::new());
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
static PASTE_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
static PASTE_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(test)]
thread_local! {
    /// What the clipboard holds in a test: read at once, with no other program and no thread.
    pub(crate) static TEST_CLIPBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// A test's way to give mod `vm` the text capture (or take it away), as `eqoa.input.capture_text` does.
#[cfg(test)]
pub(crate) fn set_text_capture_for_test(vm: u64, on: bool) {
    let owner = format!("\u{1f}{vm}:native:text");
    INPUT_STATE.with(|s| {
        let mut s = s.borrow_mut();
        if on {
            s.text_capture_owners.insert(owner, Instant::now());
        } else {
            s.text_capture_owners.remove(&owner);
        }
        s.text_capture = !s.text_capture_owners.is_empty();
    });
}

#[cfg(test)]
pub(crate) fn paste_text_for_test(raw: &str) -> String {
    paste_text(raw)
}

/// The paste key was pressed for mod `vm`: reads the clipboard off the frame thread (another program answers when it
/// answers); `poll_paste` takes the text on a later frame. Only one read is in flight (a press while one is waiting does
/// nothing, until it is stale). The player's own key asks; nothing a mod does can.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn request_paste(vm: u64) {
    use std::sync::atomic::Ordering::{Relaxed, Release};
    let generation = crate::modhost::api::core::CORE.with(|c| c.borrow().generation);
    let epoch = PENDING_PASTE.with_borrow_mut(|pending| {
        if pending.as_ref().is_some_and(|p| p.asked.elapsed() < PASTE_STALE) {
            return None;
        }
        let epoch = PASTE_EPOCH.fetch_add(1, Relaxed) + 1;
        *pending = Some(PendingPaste { vm, generation, epoch, asked: Instant::now() });
        Some(epoch)
    });
    let Some(epoch) = epoch else { return };
    // a test never reads the real clipboard
    #[cfg(test)]
    {
        let text = TEST_CLIPBOARD.with_borrow_mut(Option::take);
        PASTED.lock().unwrap().push((epoch, text));
        PASTE_READY.store(true, Release);
    }
    #[cfg(not(test))]
    if std::thread::Builder::new()
        .name("mod-paste".into())
        .spawn(move || {
            let text = arboard::Clipboard::new().and_then(|mut board| board.get_text()).ok();
            PASTED.lock().unwrap().push((epoch, text));
            PASTE_READY.store(true, Release);
        })
        .is_err()
    {
        PENDING_PASTE.with_borrow_mut(|pending| *pending = None);
    }
}
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn request_paste(_: u64) {}

/// A clipboard's text as a mod's text entry takes it: a line break (`\r\n` is one) or a tab a space, the other control
/// characters left out, everything else kept as it is, at most `PASTE_MOST` characters.
fn paste_text(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    let mut count = 0;
    while let Some(c) = chars.next() {
        if count >= PASTE_MOST {
            break;
        }
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '\n' | '\t' | '\u{85}' | '\u{2028}' | '\u{2029}' => out.push(' '),
            c if c.is_control() => continue,
            c => out.push(c),
        }
        count += 1;
    }
    out
}

/// Each frame: text a paste has read goes to the one mod it was pressed for, as the `text` of one `input.key` event for the
/// key V (see `paste_text`; the mod holds its own length limit as it does for typing). Dropped when the answer is not the
/// press still waiting for one, when it came too late, when the world changed, or when that mod no longer holds a text
/// capture. No other mod is told of it.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(crate) fn poll_paste() {
    use std::sync::atomic::Ordering::{Acquire, Release};
    if !PASTE_READY.load(Acquire) {
        return;
    }
    PASTE_READY.store(false, Release);
    for (epoch, text) in std::mem::take(&mut *PASTED.lock().unwrap()) {
        let pending = PENDING_PASTE.with_borrow_mut(|p| if p.as_ref().is_some_and(|p| p.epoch == epoch) { p.take() } else { None });
        let Some(p) = pending else { continue };
        let generation = crate::modhost::api::core::CORE.with(|c| c.borrow().generation);
        if p.generation != generation || p.asked.elapsed() > PASTE_STALE || !live_text_captures().iter().any(|(vm, _)| *vm == p.vm) {
            continue;
        }
        let text = paste_text(&text.unwrap_or_default());
        if text.is_empty() {
            continue;
        }
        let vm = p.vm;
        crate::modhost::api::core::defer(256 + text.len(), move |c| {
            c.emit_to(vm, "input.key", serde_json::json!({"key":"v","combo":"v","down":true,"repeat":false,"synthetic":false,"text":text}));
        });
    }
}
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub(crate) fn poll_paste() {}

/// Keeps the modifiers the window last said (`ModifiersChanged`).
pub(crate) fn observe_modifiers(event: &winit::event::WindowEvent) {
    if let winit::event::WindowEvent::ModifiersChanged(m) = event {
        let s = m.state();
        set_modifiers((s.control_key(), s.alt_key(), s.shift_key()));
        set_super(s.super_key());
    }
}

pub fn emit_named_key_event(key_name: &str, is_down: bool) {
    let key_str = key_name.to_ascii_lowercase();
    // A named key carries no modifiers: the press and what the game acts on are the key itself.
    crate::modhost::api::core::defer(256, move |c| {
        c.emit(
            "input.key",
            serde_json::json!({"key": key_str, "combo": key_str, "down": is_down, "repeat": false, "synthetic": false}),
        )
    });
}

pub fn record_key_event_only(key: u8, is_down: bool) {
    INPUT_STATE.with(|s| {
        let mut state = s.borrow_mut();
        let seq = state.event_seq;
        state.event_seq = state.event_seq.wrapping_add(1);

        let event = RawKeyEvent { key, is_down, seq };
        if state.key_events.len() >= KEY_RING_SIZE {
            state.key_events.remove(0);
        }
        state.key_events.push(event);
    });
}

pub fn record_key_event(key: u8, is_down: bool) {
    emit_named_key_event(&get_key_name(key), is_down);
    record_key_event_only(key, is_down);
}

#[allow(dead_code)]
pub fn is_dpad_rotated() -> bool {
    INPUT_STATE.with(|s| s.borrow().dpad_rotated)
}

pub fn is_key_claimed(key: u8) -> bool {
    INPUT_STATE.with(|s| s.borrow().key_claims.contains_key(&key))
}

pub fn is_text_capture_active() -> bool {
    INPUT_STATE.with(|s| {
        let mut state = s.borrow_mut();
        let now = Instant::now();
        state
            .text_capture_owners
            .retain(|_, t| now.duration_since(*t).as_secs_f32() <= TEXT_CAPTURE_LAPSE_SECS);
        state.text_capture = !state.text_capture_owners.is_empty();
        state.text_capture
    })
}

/// Native editors retain their own controls, but typed keys must not activate
/// another mod's binds or the ordinary hotkeys of the chat's claim.
pub(crate) fn mod_binding_allowed(vm: u64) -> bool {
    if !is_text_capture_active() {
        return true;
    }
    let owner = format!("\u{1f}{vm}:native:text");
    INPUT_STATE.with(|state| {
        let state = state.borrow();
        state.text_capture_owners.len() == 1 && state.text_capture_owners.contains_key(&owner)
    })
}

pub fn is_key_suppressed(key: u8) -> bool {
    INPUT_STATE.with(|s| {
        let mut state = s.borrow_mut();
        let now = Instant::now();
        state
            .text_capture_owners
            .retain(|_, t| now.duration_since(*t).as_secs_f32() <= TEXT_CAPTURE_LAPSE_SECS);
        state.text_capture = !state.text_capture_owners.is_empty();
        if state.text_capture && key < 0x80 {
            return true;
        }
        if key == ESCAPE
            && let Some(kept) = state.escape_suppressed()
        {
            return kept;
        }
        state.suppress_shadow.get(&key).copied().unwrap_or(false)
    })
}

pub fn logical_key_to_code(logical_key: &Key) -> Option<u8> {
    match logical_key {
        Key::Named(NamedKey::Enter) => Some(0x0D),
        Key::Named(NamedKey::Backspace) => Some(0x08),
        Key::Named(NamedKey::Tab) => Some(0x09),
        Key::Named(NamedKey::Escape) => Some(0x1B),
        Key::Named(NamedKey::Space) => Some(0x20),
        Key::Character(s) => {
            let c = s.chars().next()?;
            if c.is_ascii() && !c.is_ascii_control() {
                Some(c as u8)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn winit_key_to_code(event: &KeyEvent) -> Option<u8> {
    logical_key_to_code(&event.logical_key)
}

/// Evaluates whether a keyboard event should be captured by the addon runtime.
/// Key suppression only replaces what that key does in plain gameplay (opening
/// the client's Say window), never input to game pop-ups, dialogs, menus, or
/// native windows (`plain_play` is false). Text capture and focused widgets
/// take the keyboard regardless.
pub fn wants_key_capture(
    keyboard: bool,
    code: Option<u8>,
    is_synthetic: bool,
    plain_play: bool,
) -> bool {
    (keyboard || is_text_capture_active() || (plain_play && code.is_some_and(is_key_suppressed)))
        && !is_synthetic
}

/// Whether a physical key event may be handed to ImGui's own input queue.
///
/// Dear ImGui starts Tab navigation even without `NavEnableKeyboard`, and its
/// tab stops include inputable items (`imgui.cpp`, `NavUpdate` and
/// `NavProcessItemForTabbingRequest`). Forwarding an unclaimed Tab therefore
/// moves focus into a mod's text field while the same press also reaches plain
/// gameplay. Tab is the only gated key: a Tab press is forwarded when a focused
/// addon widget, active text capture, or a mod's key claim owns it. Tab
/// releases always pass so ImGui never keeps a key down it saw pressed, and
/// every other key keeps its existing routing.
pub fn forwards_key_to_imgui(
    keyboard: bool,
    code: Option<u8>,
    pressed: bool,
    plain_play: bool,
) -> bool {
    if code == Some(0x09) && pressed {
        return keyboard || is_text_capture_active() || (plain_play && is_key_suppressed(0x09));
    }
    true
}

fn get_key_name(code: u8) -> String {
    match code {
        0x0D => "Enter".to_string(),
        0x08 => "Backspace".to_string(),
        0x09 => "Tab".to_string(),
        0x1B => "Escape".to_string(),
        0x20 => "Space".to_string(),
        0x21..=0x7E => (code as char).to_string(),
        _ => format!("0x{:02X}", code),
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::modhost::vm::discovery::DiscoveredAddon;
    use crate::modhost::vm::host::Host;
    use mlua::ObjectLike;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn temp_test_dir(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("eqoa_input_test_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn test_addon(root: &Path) -> DiscoveredAddon {
        let entry = root.join("main.lua");
        fs::write(&entry, "-- test input mod").unwrap();
        DiscoveredAddon {
            id: "test_input".to_string(),
            name: "Test Input".to_string(),
            entry,
            script_root: root.to_path_buf(),
            package_root: root.to_path_buf(),
            module_dirs: vec![root.to_path_buf()],
            resource_dirs: vec![],
            api: Some("eqoa/1".to_string()),
            capabilities_declared: true,
            requested_capabilities: vec![],
            extensions: Default::default(),
            initially_enabled: true,
            mods_root: Some(root.to_path_buf()),
        }
    }

    fn test_host(name: &str) -> Host {
        let dir = temp_test_dir(name);
        let addon = test_addon(&dir);
        let host = Host::for_addon(&addon).unwrap();
        host.snapshot.set(crate::modhost::vm::host::Snapshot {
            in_game: true,
            ..Default::default()
        });
        host
    }



    /// A package with no `mod.json` claims its key hook and its rotated d-pad once, and nothing in the legacy API tells it a world
    /// ended: `Core::reset` (a zone, a teleport, a respawn) kept none of them (two bar mods and
    /// the bars' d-pad rotation was gone after the first zone). A package with no `mod.json`'s claims stay; an eqoa/1 mod's end with
    /// the world, as the spec says, and its text capture too.
    #[test]
    fn a_zone_keeps_the_host_claims_and_ends_the_eqoa_ones() {
        let legacy = "\u{1f}5:legacy:bars".to_string();
        let native = "\u{1f}6:native:1".to_string();
        let set = |legacy: &str, native: &str| {
            INPUT_STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.key_hook_installed = true;
                s.key_hook_desired = true;
                s.hook_claims.insert(legacy.to_string());
                s.key_claims.insert(0x0D, legacy.to_string());
                s.suppress_shadow.insert(0x0D, true);
                s.key_claims.insert(0x1B, native.to_string());
                s.suppress_shadow.insert(0x1B, true);
                s.dpad_installed = true;
                s.dpad_desired = true;
                s.dpad_claims.insert(legacy.to_string());
                s.dpad_requests.insert(legacy.to_string(), true);
                s.dpad_rotated = true;
                s.text_capture_owners.insert(native.to_string(), Instant::now());
                s.text_capture = true;
            });
        };
        // the control: the whole reset (what a test or a new session wants) takes everything
        reset_input_state();
        set(&legacy, &native);
        reset_input_state();
        assert!(!is_dpad_rotated() && !is_key_claimed(0x0D), "the full reset takes the legacy claims too");
        // a world left through the client's own path
        reset_input_state();
        set(&legacy, &native);
        crate::modhost::api::core::CORE.with(|c| c.borrow_mut().reset("zone"));
        assert!(is_key_claimed(0x0D) && is_dpad_rotated(), "the legacy package's key claim and rotated d-pad stay");
        assert!(INPUT_STATE.with(|s| {
            let s = s.borrow();
            s.key_hook_installed && s.dpad_installed && s.dpad_claims.contains(&legacy) && s.hook_claims.contains(&legacy) && s.suppress_shadow.get(&0x0D) == Some(&true)
        }));
        assert!(!is_key_claimed(0x1B), "an eqoa/1 mod's key claim ends with the world");
        assert!(INPUT_STATE.with(|s| !s.borrow().suppress_shadow.contains_key(&0x1B)), "and its suppression with it");
        assert!(!is_text_capture_active(), "a text capture ends with the world");
        reset_input_state();
    }




}

#[cfg(test)]
pub(crate) fn testing_text_capture(active: bool) {
    INPUT_STATE.with(|s| {
        let mut s = s.borrow_mut();
        if active {
            s.text_capture_owners.insert("test".into(), Instant::now());
        } else {
            s.text_capture_owners.remove("test");
        }
    });
}

#[cfg(test)]
pub(crate) fn testing_key_ring_len() -> usize {
    INPUT_STATE.with(|s| s.borrow().key_events.len())
}
