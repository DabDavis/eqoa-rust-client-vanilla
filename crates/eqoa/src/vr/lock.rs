//! View Lock (Extended > System > VR (Early Alpha)), off by default: the
//! picture is fixed to the player's head, and moving the headset moves
//! nothing, so one can play lying down or without moving. The world is then
//! seen as the flat game's camera sees it (`vr::rig`), its pitch too, so the
//! stick or the mouse does all of the turning. The headset is given both
//! layers in its own view's space, so its runtime does not turn them back
//! (`xr::Session::end_frame`).
//!
//! A picture that does not follow the head makes some people sick: it is
//! turned on on its page at a second press, and left at once by its key, by
//! the camera's button held (`Held`) and by voice. Those put it on again only
//! once it has been on since the game started: a stray press never does.

use crate::input::bit;
use std::sync::atomic::{AtomicBool, Ordering};

/// What a press of the lock's key, its held button or its command does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Leave,
    Enter,
    /// never on since the start: said where it is turned on
    NotYet,
}

pub fn press(on: bool, been_on: bool) -> Press {
    match (on, been_on) {
        (true, _) => Press::Leave,
        (false, true) => Press::Enter,
        (false, false) => Press::NotYet,
    }
}

static BEEN_ON: AtomicBool = AtomicBool::new(false);

/// The lock's row, once a frame in the headset: whether it has been on since
/// the game started.
pub fn seen(on: bool) -> bool {
    BEEN_ON.fetch_or(on, Ordering::Relaxed) || on
}

/// How long the camera's button is held for the lock, and how long its own
/// press then lasts when it was let go before that, in ms.
const LONG: i64 = 450;
const TAP: i64 = 70;

/// Select, the camera's button, once the lock is or has been on: let go early
/// it is the camera's as ever, held it is the lock's. Before that, on a screen
/// and in a window it passes as it is.
#[derive(Default)]
pub struct Held {
    since: Option<i64>,
    /// Taken for the lock, or begun elsewhere: nothing until it is let go.
    spent: bool,
    tap: Option<i64>,
}

impl Held {
    /// A frame's pad `buttons`: what the game gets of them, and whether the
    /// lock's press came.
    pub fn frame(&mut self, now: i64, buttons: u16, on: bool) -> (u16, bool) {
        let down = buttons & bit::SELECT != 0;
        let rest = buttons & !bit::SELECT;
        if !on {
            // one taken by the lock stays taken until it is let go
            self.spent &= down;
            let held = self.spent || self.since.is_some();
            self.spent = held && down;
            (self.since, self.tap) = (None, None);
            return (if self.spent { rest } else { buttons }, false);
        }
        self.tap = self.tap.filter(|&t| now < t);
        let mut long = false;
        match (down, self.since) {
            (true, _) if self.spent => {}
            (true, None) => self.since = Some(now),
            (true, Some(t)) if now - t >= LONG => {
                (self.since, self.spent, long) = (None, true, true);
            }
            (false, Some(_)) => (self.since, self.tap) = (None, Some(now + TAP)),
            (false, None) => self.spent = false,
            _ => {}
        }
        (rest | if self.tap.is_some() { bit::SELECT } else { 0 }, long)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_leaves_and_only_one_who_was_there_goes_back() {
        assert_eq!([press(true, true), press(true, false), press(false, true), press(false, false)], [Press::Leave, Press::Leave, Press::Enter, Press::NotYet]);
    }

    /// Let go early it is one press of the camera's, after; held it is the
    /// lock's, once, and never the camera's. Other buttons pass all along.
    #[test]
    fn the_cameras_button_held_is_the_locks() {
        let mut h = Held::default();
        let s = bit::SELECT;
        assert_eq!(h.frame(0, s | bit::CROSS, true), (bit::CROSS, false));
        assert_eq!(h.frame(200, 0, true), (s, false), "a tap");
        assert_eq!(h.frame(200 + TAP - 1, 0, true), (s, false));
        assert_eq!(h.frame(200 + TAP, 0, true), (0, false));
        assert_eq!(h.frame(1000, s, true), (0, false));
        assert_eq!(h.frame(1000 + LONG, s, true), (0, true), "held");
        assert_eq!(h.frame(2000, s, true), (0, false), "once");
        assert_eq!(h.frame(2100, 0, true), (0, false), "and no tap after it");
        assert_eq!(h.frame(2200, s, true), (0, false));
        assert_eq!(h.frame(2200 + LONG, s, true), (0, true), "again");
    }

    /// With the lock never on nothing is changed; the button held as the lock
    /// goes is not the camera's until it is pressed again.
    #[test]
    fn without_the_lock_the_button_is_the_games() {
        let mut h = Held::default();
        for now in [0, 100, 900] {
            assert_eq!(h.frame(now, bit::SELECT, false), (bit::SELECT, false));
        }
        h.frame(1000, 0, true);
        h.frame(1100, bit::SELECT, true);
        assert!(h.frame(1100 + LONG, bit::SELECT, true).1);
        assert_eq!(h.frame(1600, bit::SELECT, false), (0, false));
        assert_eq!(h.frame(1700, 0, false), (0, false));
        assert_eq!(h.frame(1800, bit::SELECT, false), (bit::SELECT, false), "the control");
    }
}
