//! Voice Commands (Extended > System > VR (Early Alpha)), off by default: a
//! key or a controller's button held, one of a fixed list of phrases said, and
//! the game does what that one key does. Here the list and the push to talk,
//! pure; `listen` is the ears (Windows' own recogniser, on this PC alone).
//!
//! It is a key pressed by voice and no more: a hold gives one command at most,
//! a command is one press of one thing, nothing repeats, and nothing is said
//! or done by itself.

use crate::input::bit;
use crate::vr::hands::Place;

/// What a command presses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    /// a pad button, tapped
    Pad(u16),
    /// a row of `binds::ROWS`, pressed and let go
    Row(&'static str),
    /// an ability bar's slot, both from 0 (`Play::bar_slot_key`)
    Slot(usize, usize),
    /// the attack's button, where that starts it, or stops it
    Attack(bool),
    /// autorun's, the same way
    Run(bool),
    /// Hide UI's: hidden, or shown
    Ui(bool),
    /// View Lock's: on, or off
    Lock(bool),
    /// the list, in the chat
    Help,
}

pub struct Command {
    /// The phrases, the first the one shown.
    pub say: &'static [&'static str],
    pub does: Does,
}

const fn c(say: &'static [&'static str], does: Does) -> Command {
    Command { say, does }
}

/// The list. Phrases of two words and more where there is a choice: the short
/// ones are what other talk is mistaken for.
pub const COMMANDS: &[Command] = &[
    c(&["attack", "start attack"], Does::Attack(true)),
    c(&["stop attack", "stop attacking"], Does::Attack(false)),
    c(&["next target"], Does::Pad(bit::R1)),
    c(&["clear target"], Does::Pad(bit::TRIANGLE)),
    c(&["target myself", "target me"], Does::Row("target_self")),
    c(&["target group two"], Does::Row("target_2")),
    c(&["target group three"], Does::Row("target_3")),
    c(&["target group four"], Does::Row("target_4")),
    c(&["target my pet", "target pet"], Does::Row("target_pet")),
    c(&["assist target"], Does::Row("target_target")),
    c(&["talk to target", "open corpse"], Does::Pad(bit::SQUARE)),
    c(&["use slot one"], Does::Slot(0, 0)),
    c(&["use slot two"], Does::Slot(0, 1)),
    c(&["use slot three"], Does::Slot(0, 2)),
    c(&["use slot four"], Does::Slot(0, 3)),
    c(&["use slot five"], Does::Slot(0, 4)),
    c(&["use slot six"], Does::Slot(1, 0)),
    c(&["use slot seven"], Does::Slot(1, 1)),
    c(&["use slot eight"], Does::Slot(1, 2)),
    c(&["use slot nine"], Does::Slot(1, 3)),
    c(&["use slot ten"], Does::Slot(1, 4)),
    c(&["jump now"], Does::Row("jump")),
    c(&["auto run", "start running"], Does::Run(true)),
    c(&["stop running"], Does::Run(false)),
    c(&["open map", "show map"], Does::Row("map")),
    c(&["open start menu", "start menu"], Does::Pad(bit::START)),
    c(&["close window", "go back", "close map"], Does::Pad(bit::TRIANGLE)),
    c(&["change camera"], Does::Pad(bit::SELECT)),
    c(&["hide interface", "hide the screen"], Does::Ui(true)),
    c(&["show interface", "show the screen"], Does::Ui(false)),
    c(&["center my view", "center view"], Does::Row("vr_recentre")),
    c(&["lock view", "lock my view"], Does::Lock(true)),
    c(&["unlock view", "unlock my view"], Does::Lock(false)),
    c(&["voice help"], Does::Help),
];

/// Every phrase and its command's place in the list.
pub fn phrases() -> impl Iterator<Item = (usize, &'static str)> {
    COMMANDS.iter().enumerate().flat_map(|(i, c)| c.say.iter().map(move |s| (i, *s)))
}

/// The list as chat lines, each as long as a line of the chat takes well.
pub fn help() -> Vec<String> {
    let mut lines = vec!["Voice Commands: hold the voice button, then say one of these.".to_string()];
    let mut line = String::new();
    for c in COMMANDS {
        if !line.is_empty() && line.len() + c.say[0].len() > 60 {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line += ", ";
        }
        line += c.say[0];
    }
    lines.push(line);
    lines
}

/// Whether a command does anything in `place`: closing is for what is up, all
/// else for play, where its key is what it says (a window's ✕ is Select).
pub fn fits(c: &Command, place: Place) -> bool {
    let closes = c.say.contains(&"close window");
    match place {
        Place::Play => !closes,
        Place::Map | Place::Window | Place::Quick => closes || matches!(c.does, Does::Lock(false) | Does::Help),
    }
}

/// What the ears say of the hold `ask`.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// the microphone is open
    Ready(u32),
    Command(u32, usize),
    /// something said, and none of the list
    Unclear(u32),
    /// voice is over, and why
    Failed(String),
}

pub trait Ears {
    fn start(&mut self, ask: u32);
    fn stop(&mut self);
    fn heard(&mut self) -> Option<Heard>;
}

/// No ears: a system the client has none for.
#[cfg(not(windows))]
#[derive(Default)]
pub struct Deaf(bool);

#[cfg(not(windows))]
impl Ears for Deaf {
    fn start(&mut self, _: u32) {}
    fn stop(&mut self) {}
    fn heard(&mut self) -> Option<Heard> {
        (!std::mem::replace(&mut self.0, true)).then(|| Heard::Failed("they need Windows.".into()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Listening,
    Do(usize),
    Unclear,
    Failed(String),
}

/// A press this short was no talk: autorun's tap on a motion controller.
const SHORT: i64 = 250;

/// Push to talk. The ears are made at the first press with voice on, and gone
/// with it off: no microphone before.
#[derive(Default)]
pub struct Talk {
    ears: Option<Box<dyn Ears>>,
    ask: u32,
    held: Option<i64>,
    /// This hold's command came, or it was too short to be one.
    done: bool,
    /// The ears failed: not tried again until voice is off and on.
    failed: bool,
}

impl Talk {
    pub fn frame(&mut self, now: i64, on: bool, held: bool, make: impl FnOnce() -> Box<dyn Ears>) -> Vec<Said> {
        if !on {
            *self = Talk { ask: self.ask, ..Default::default() };
            return Vec::new();
        }
        if self.failed {
            return Vec::new();
        }
        match (held, self.held) {
            (true, None) => {
                (self.held, self.done) = (Some(now), false);
                self.ask += 1;
                self.ears.get_or_insert_with(make).start(self.ask);
            }
            (false, Some(since)) => {
                self.held = None;
                self.done |= now - since < SHORT;
                if let Some(e) = &mut self.ears {
                    e.stop();
                }
            }
            _ => {}
        }
        let mut out = Vec::new();
        while let Some(h) = self.ears.as_mut().and_then(|e| e.heard()) {
            match h {
                Heard::Failed(why) => {
                    (self.ears, self.failed) = (None, true);
                    out.push(Said::Failed(why));
                }
                Heard::Ready(a) if a == self.ask && self.held.is_some() => out.push(Said::Listening),
                Heard::Command(a, i) if a == self.ask && !self.done && i < COMMANDS.len() => {
                    self.done = true;
                    out.push(Said::Do(i));
                }
                Heard::Unclear(a) if a == self.ask && !self.done => {
                    self.done = true;
                    out.push(Said::Unclear);
                }
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::{HashSet, VecDeque};
    use std::rc::Rc;

    #[derive(Default)]
    struct Log {
        asked: Vec<Option<u32>>,
        heard: VecDeque<Heard>,
        gone: bool,
    }
    struct Fake(Rc<RefCell<Log>>);
    impl Ears for Fake {
        fn start(&mut self, ask: u32) {
            self.0.borrow_mut().asked.push(Some(ask));
        }
        fn stop(&mut self) {
            self.0.borrow_mut().asked.push(None);
        }
        fn heard(&mut self) -> Option<Heard> {
            self.0.borrow_mut().heard.pop_front()
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            self.0.borrow_mut().gone = true;
        }
    }

    /// Each phrase is one command's, and what a command presses is there.
    #[test]
    fn the_list_is_sound() {
        let mut seen = HashSet::new();
        for (_, s) in phrases() {
            assert!(seen.insert(s), "{s} twice");
            assert!(s.chars().all(|c| c.is_ascii_lowercase() || c == ' '), "{s}: as it is said");
        }
        for c in COMMANDS {
            if let Does::Row(id) = c.does {
                assert!(crate::binds::row_named(id).is_some_and(|k| !crate::binds::ROWS[k].keys.is_empty()), "{id}");
            }
            assert!(fits(c, Place::Play) || fits(c, Place::Window), "{:?}", c.say);
        }
        assert!(help().iter().all(|l| l.len() < 100) && COMMANDS.iter().all(|c| help().iter().any(|l| l.contains(c.say[0]))));
    }

    /// In a window an attack would be its Select: only what closes it goes.
    #[test]
    fn in_a_window_only_closing_does_anything() {
        let named = |s: &str| COMMANDS.iter().find(|c| c.say.contains(&s)).unwrap();
        for p in [Place::Window, Place::Map, Place::Quick] {
            assert!(!fits(named("attack"), p) && !fits(named("use slot one"), p) && fits(named("close window"), p) && fits(named("unlock view"), p));
        }
        assert!(fits(named("attack"), Place::Play) && !fits(named("close window"), Place::Play));
    }

    /// Off, no ears are made however long it is held; on, not before a hold.
    #[test]
    fn no_microphone_until_asked() {
        let mut t = Talk::default();
        assert!(t.frame(0, false, true, || panic!("made with voice off")).is_empty());
        assert!(t.frame(1, true, false, || panic!("made before a hold")).is_empty());
        let log = Rc::new(RefCell::new(Log::default()));
        t.frame(2, true, true, || Box::new(Fake(log.clone())));
        t.frame(900, true, true, || panic!("once"));
        assert_eq!(log.borrow().asked, [Some(1)], "held: asked once");
        t.frame(1000, true, false, || panic!("once"));
        assert_eq!(log.borrow().asked, [Some(1), None]);
        assert!(!log.borrow().gone);
        t.frame(1001, false, false, || panic!("off"));
        assert!(log.borrow().gone, "off: gone at once");
    }

    /// One hold, one command: a second in it does nothing, nor one that comes
    /// for the hold before. The control: the next hold's does.
    #[test]
    fn a_hold_is_one_command_at_most() {
        let log = Rc::new(RefCell::new(Log::default()));
        let mut t = Talk::default();
        let mut go = |now, held, heard: &[Heard]| {
            log.borrow_mut().heard.extend(heard.iter().cloned());
            t.frame(now, true, held, || Box::new(Fake(log.clone())))
        };
        assert_eq!(go(0, true, &[Heard::Ready(1)]), [Said::Listening]);
        assert_eq!(go(500, true, &[Heard::Command(1, 2), Heard::Command(1, 3), Heard::Unclear(1)]), [Said::Do(2)]);
        assert_eq!(go(600, true, &[Heard::Command(1, 2)]), []);
        assert_eq!(go(700, false, &[]), []);
        assert_eq!(go(800, true, &[Heard::Command(1, 4)]), [], "late, the hold before's");
        assert_eq!(go(1200, false, &[]), []);
        assert_eq!(go(1300, false, &[Heard::Command(2, 4)]), [Said::Do(4)], "said as it was let go");
        assert_eq!(go(1400, false, &[Heard::Command(2, 4)]), []);
        // a tap says nothing, whatever the room did
        go(2000, true, &[]);
        assert_eq!(go(2100, false, &[Heard::Unclear(3)]), []);
    }

    #[test]
    fn a_failure_is_said_once_and_tried_again_only_turned_on_again() {
        let log = Rc::new(RefCell::new(Log::default()));
        let mut t = Talk::default();
        t.frame(0, true, true, || Box::new(Fake(log.clone())));
        log.borrow_mut().heard.push_back(Heard::Failed("no".into()));
        assert_eq!(t.frame(1, true, true, || panic!("made")), [Said::Failed("no".into())]);
        assert_eq!(t.frame(2, true, false, || panic!("made")), []);
        assert_eq!(t.frame(3, true, true, || panic!("made")), []);
        t.frame(4, false, false, || panic!("made"));
        let mut made = false;
        t.frame(5, true, true, || {
            made = true;
            Box::new(Fake(log.clone()))
        });
        assert!(made);
    }
}
