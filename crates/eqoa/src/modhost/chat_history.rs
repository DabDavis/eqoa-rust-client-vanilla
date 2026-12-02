//! Chat-history scrolling, published to mods as the `chat.history_scroll` event.
//!
//! Stock `VIWndGame` mode 33 (R2 held, or the keyboard's C) gives the chat
//! window the up and down keys; `VIWndChat` steps a line at once and repeats
//! after 0.45 s, then every 0.05 s while held. The stock window still consumes
//! those events when a mod draws its own chat (the chat window's step keeps its
//! state advancing under a null raster), so this module taps the same key and
//! repeat events and keeps a running count of scroll lines. Each step is told to the mods as the `chat.history_scroll` event (`{active, steps}`), which a mod that
//! draws its own chat window scrolls by.

use std::cell::Cell;

thread_local! {
    /// The scroll key the stock window is repeating (19, 20, 138 or 139).
    static HELD: Cell<i32> = const { Cell::new(0) };
    /// Seconds until the next repeat, as `WndChat::draw` keeps it.
    static REPEAT: Cell<f32> = const { Cell::new(0.0) };
    /// Signed lines scrolled since the mod runtime started.
    static TOTAL: Cell<i32> = const { Cell::new(0) };
}

fn step(back: bool) {
    TOTAL.with(|t| t.set(t.get().saturating_add(if back { 1 } else { -1 })));
    #[cfg(desktop)]
    {
        let active = crate::modhost::api::core::CORE.with(|c| c.borrow().view.in_world)
            && !crate::hideui::shows(crate::hideui::Part::Chat);
        crate::modhost::api::core::defer(256, move |c| {
            c.emit(
                "chat.history_scroll",
                serde_json::json!({"active":active,"steps":if active{if back{1}else{-1}}else{0}}),
            );
        });
    }
}

/// Taps the stock chat's scroll key press or release (`WndChat::key_down` and
/// `key_up`). Called by `Play::chat_scroll_key`, which only runs in mode 33.
pub(crate) fn key(key: i32, down: bool) {
    if !down {
        // WndChat clears its held key on any release.
        HELD.with(|h| h.set(0));
        return;
    }
    // WndChat clears the held key before looking at the new one.
    HELD.with(|h| h.set(0));
    let back = match key {
        19 | 138 => true,
        20 | 139 => false,
        _ => return,
    };
    HELD.with(|h| h.set(key));
    REPEAT.with(|r| r.set(0.45));
    step(back);
}

/// Taps the stock chat's repeat clock (`WndChat::draw`): the first repeat
/// after 0.45 s, then every 0.05 s while the key is held. Called once a frame
/// by the chat window's step each frame with the frame's `dt` and the game's mode.
pub(crate) fn tick(dt: f32, mode: i32) {
    if !scrolling_for_mods(mode) {
        release_held();
        return;
    }
    let held = HELD.with(|h| h.get());
    if !matches!(held, 19 | 20 | 138 | 139) {
        return;
    }
    let left = REPEAT.with(|r| r.get()) - dt;
    if left > 0.0 {
        REPEAT.with(|r| r.set(left));
        return;
    }
    REPEAT.with(|r| r.set(0.05));
    step(matches!(held, 19 | 138));
}

/// The running count, for a host to seed its baseline when it loads.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn total() -> i32 {
    TOTAL.with(|t| t.get())
}

/// Whether a mod's own chat window has the history this frame: the game is in chat-history mode (33) and a mod has
/// taken the game's chat window.
pub(crate) fn scrolling_for_mods(mode: i32) -> bool {
    mode == 33 && !crate::hideui::shows(crate::hideui::Part::Chat)
}

/// Stops a held repeat: the mode left 33 (a dialog, zoning, death) or the chat came back to the game, and no key-up
/// is sure to follow. `Play` asks it once a frame through `tick`.
fn release_held() {
    HELD.with(|h| h.set(0));
    REPEAT.with(|r| r.set(0.0));
}

/// For tests: forget the held key and the count.
#[cfg(test)]
pub(crate) fn reset() {
    HELD.with(|h| h.set(0));
    REPEAT.with(|r| r.set(0.0));
    TOTAL.with(|t| t.set(0));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mod has hidden the game's chat window (what `eqoa.hud.hide` publishes).
    fn claim_chat() {
        crate::hideui::hold(crate::hideui::Parts::NONE.with(crate::hideui::Part::Chat));
    }

    fn unclaim_chat() {
        crate::hideui::hold(crate::hideui::Parts::NONE);
    }

    /// A key steps at once, repeats while held, and stops on release; down is
    /// the opposite sign. The negative control is a non-scroll key.
    #[test]
    fn chat_history_steps_once_then_repeats_while_held() {
        reset();
        claim_chat();
        key(19, true);
        assert_eq!(total(), 1, "up steps back at once");
        tick(0.40, 33);
        assert_eq!(total(), 1, "no repeat before 0.45 s");
        tick(0.05, 33);
        assert_eq!(total(), 2, "first repeat after 0.45 s");
        tick(0.05, 33);
        assert_eq!(total(), 3, "then every 0.05 s");
        key(19, false);
        tick(1.0, 33);
        assert_eq!(total(), 3, "release stops the repeat");

        key(20, true);
        assert_eq!(total(), 2, "down steps forward");
        key(20, false);

        key(146, true);
        tick(1.0, 33);
        assert_eq!(total(), 2, "a non-scroll key neither steps nor repeats");
        reset();
        unclaim_chat();
    }

    /// Leaving mode 33 without a key-up (a dialog, zoning, death) clears the
    /// held repeat. The control holds the same key while active and repeats.
    #[test]
    fn chat_history_stops_repeating_when_the_mode_leaves() {
        reset();
        claim_chat();
        key(19, true);
        assert_eq!(total(), 1, "up steps at once");
        tick(1.0, 0);
        assert_eq!(total(), 1, "no repeat after the mode leaves 33");

        key(19, true);
        assert_eq!(total(), 2, "control: a held key steps at once while active");
        tick(1.0, 33);
        assert_eq!(total(), 3, "control: and keeps repeating while active");
        key(19, false);
        reset();
        unclaim_chat();
    }

    /// With the game's own chat (no mod has hidden it) a held key does not repeat: the count is for a mod that draws
    /// its own. The control: the same hold with the chat claimed repeats.
    #[test]
    fn chat_history_does_not_repeat_for_the_games_own_chat() {
        reset();
        key(19, true);
        tick(1.0, 33);
        assert_eq!(total(), 1, "the game's own chat: no repeat");
        key(19, false);
        claim_chat();
        key(19, true);
        tick(1.0, 33);
        assert_eq!(total(), 3, "control: a claimed chat repeats");
        key(19, false);
        reset();
        unclaim_chat();
    }

    /// The history key is a clock: a key held down advances only while `tick` is stepped, and its control, the same key
    /// with no step, does not.
    #[test]
    fn the_history_repeat_advances_only_when_the_clock_is_stepped() {
        reset();
        claim_chat();
        key(19, true);
        let held = total();
        assert_eq!(held, total(), "control: with no step the count stays");
        tick(0.5, 33);
        assert!(total() >= 2 && total() > held, "stepped, it repeats");
        key(19, false);
        reset();
        unclaim_chat();
    }

    /// With no build's slots set, a claimed chat in mode 33 with the history key and Up emits `chat.history_scroll` to the
    /// mods (`{active:true, steps:1}`). The control: with the game's own chat the same press is told as `active:false`,
    /// `steps:0`, so no mod scrolls.
    #[test]
    fn a_claimed_chat_in_mode_33_tells_the_mods_without_any_build_slot() {
        let _empty = crate::modhost::build_slots::Scoped::new(crate::modhost::build_slots::NEUTRAL);
        use crate::modhost::api::core as native_core;
        let told = |claimed: bool| {
            reset();
            native_core::CORE.with(|c| *c.borrow_mut() = native_core::Core::default());
            native_core::discard_deferred();
            let _host = crate::modhost::vm::host::Host::new().unwrap();
            native_core::CORE.with(|c| c.borrow_mut().view.in_world = true);
            if claimed {
                claim_chat();
            } else {
                unclaim_chat();
            }
            key(19, true);
            native_core::flush_deferred();
            key(19, false);
            unclaim_chat();
            native_core::CORE.with(|c| {
                c.borrow().events.iter().filter(|e| e.name == "chat.history_scroll").map(|e| (*e.data).clone()).collect::<Vec<_>>()
            })
        };
        assert_eq!(told(true), [serde_json::json!({"active":true,"steps":1})], "claimed: the mods are told to scroll back one line");
        assert_eq!(told(false), [serde_json::json!({"active":false,"steps":0})], "control: the game's own chat: told, and nothing to scroll");
    }
}
