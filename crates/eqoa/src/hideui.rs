//! Hide UI, the client's own (the user, 2026-10-25: "lets add a hide UI
//! button"; the PS2 has no such thing): everything drawn over the world
//! hidden, the HUD and every 2D window, the chat box, the names over heads,
//! the floating damage numbers and the target's selection rings, while the
//! world, the characters and the spell effects stay. Its key is the Controls
//! page's row (H, `binds::ROWS`), and a controller's button can be put on it
//! as on the map's. Again, it shows them.
//!
//! Only what is drawn goes: the windows go on stepping and the chat box takes
//! its lines as before (`viewer` drops the frame's quads, plates and labels
//! after `Play::hud` made them, `Play::draw_rings` the rings), and a pointer
//! finds none of the HUD's buttons. Nobody is stuck with it: any window
//! coming up shows them again for good (`frame`, `Play::wants_ui`: a mode of
//! the game's, the map, the player search, the target's details, a line
//! typed, a death or the update's question), and the
//! loading screen is never hidden. Kept for the window's session only: a
//! new world entry (`Play::new`) and a fresh start show them.

use std::cell::Cell;

thread_local! {
    /// Whether the player hid them (one window's: a later window of a
    /// multibox is a program of its own).
    static HIDDEN: Cell<bool> = const { Cell::new(false) };
}

/// Whether what is over the world is hidden now.
pub fn hidden() -> bool {
    HIDDEN.with(|h| h.get())
}

/// The key: hidden, or shown again.
pub fn toggle() {
    HIDDEN.with(|h| h.set(!h.get()));
}

/// Shown again (a window came up, a new world entry).
pub fn show() {
    HIDDEN.with(|h| h.set(false));
}

/// A frame's: with a window up (`up`) shown again for good; whether what is
/// over the world is hidden this frame.
pub fn frame(up: bool) -> bool {
    if up {
        show();
    }
    hidden()
}

/// A part of the HUD that something outside the game's own windows can hold
/// back: it is not drawn, a click on its place is not taken, and its keys
/// are left to the one that holds it. Hide UI is all of them at once
/// (`hidden`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Compass,
    Health,
    Power,
    Exp,
    ExpSecond,
    Group,
    GroupMarks,
    Raid,
    Pet,
    Target,
    Minimap,
    Quests,
    Meter,
    Effects,
    Chat,
    Breath,
    AbilityBar,
    SpellBars,
    UtilityBars,
    StatWindow,
    Plates,
    Damage,
    Rings,
}

impl Part {
    fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// A set of parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts(u32);

impl Parts {
    pub const NONE: Parts = Parts(0);

    /// This set and `part`.
    pub fn with(self, part: Part) -> Parts {
        Parts(self.0 | part.bit())
    }

    /// Whether `part` is in it.
    pub fn has(self, part: Part) -> bool {
        self.0 & part.bit() != 0
    }
}

impl std::ops::BitOr for Parts {
    type Output = Parts;
    fn bitor(self, other: Parts) -> Parts {
        Parts(self.0 | other.0)
    }
}

thread_local! {
    /// The parts held back this frame (`hold`).
    static HELD: Cell<Parts> = const { Cell::new(Parts::NONE) };
}

/// The parts held back from now on: true when that is not the set it was,
/// for the frame that has to be made again. The ability bars hold the spell
/// bars and the utility bars with them, here, so that what is drawn and what
/// takes a click agree for whoever holds them.
pub fn hold(parts: Parts) -> bool {
    let parts = if parts.has(Part::AbilityBar) { parts.with(Part::SpellBars).with(Part::UtilityBars) } else { parts };
    HELD.with(|h| h.replace(parts) != parts)
}

/// Whether `part` is drawn and answers a click: not held back. Hide UI itself
/// is `hidden`.
pub fn shows(part: Part) -> bool {
    !HELD.with(|h| h.get()).has(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key hides and shows; a window up shows them for good (they stay
    /// up once it is gone), as does a new entry. The control: a frame with
    /// no window leaves them hidden.
    #[test]
    fn a_window_brings_the_ui_back() {
        show();
        assert!(!frame(false), "shown at the start");
        toggle();
        assert!(frame(false), "the control: hidden, no window, hidden it stays");
        assert!(frame(false));
        assert!(!frame(true), "a window up: shown");
        assert!(!frame(false), "and still shown once it is gone");
        toggle();
        toggle();
        assert!(!hidden(), "again: shown");
        toggle();
        show();
        assert!(!hidden(), "a new world entry: shown");
    }

    const ALL: [Part; 23] = [
        Part::Compass, Part::Health, Part::Power, Part::Exp, Part::ExpSecond, Part::Group, Part::GroupMarks, Part::Raid, Part::Pet,
        Part::Target, Part::Minimap, Part::Quests, Part::Meter, Part::Effects, Part::Chat, Part::Breath, Part::AbilityBar,
        Part::SpellBars, Part::UtilityBars, Part::StatWindow, Part::Plates, Part::Damage, Part::Rings,
    ];

    /// Each part held alone is not shown and no other is; the control: with
    /// none held every one is shown.
    #[test]
    fn a_part_held_hides_only_itself() {
        hold(Parts::NONE);
        assert!(ALL.iter().all(|&p| shows(p)), "the control: none held");
        for held in ALL {
            hold(Parts::NONE.with(held));
            for p in ALL {
                // the ability bars hold the spell and utility bars with them
                let with = held == Part::AbilityBar && matches!(p, Part::SpellBars | Part::UtilityBars);
                assert_eq!(shows(p), p != held && !with, "{held:?} held, asked {p:?}");
            }
        }
        hold(Parts::NONE);
    }

    /// `hold` says true only when the set is not what it was.
    #[test]
    fn hold_says_when_the_set_changed() {
        hold(Parts::NONE);
        assert!(!hold(Parts::NONE), "the control: nothing changed");
        assert!(hold(Parts::NONE.with(Part::Chat)));
        assert!(!hold(Parts::NONE.with(Part::Chat)), "the same set again");
        assert!(hold(Parts::NONE.with(Part::Chat).with(Part::Pet)));
        assert!(hold(Parts::NONE));
    }
}
