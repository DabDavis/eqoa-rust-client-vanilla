//! The motion controllers as the headset gives them, and what they press in
//! the game. Pure: a frame's `Hands` in, what the game is given out
//! (`Controls::frame`), so the whole layout is tested without a headset.
//!
//! The pad's buttons go on the pad's port as the touch screen's do
//! (`input::Report::merge`, after the player's own bindings, which are a
//! gamepad's), so a controller does nothing a pad could not. The client's
//! own keys go by their rows (`binds::ROWS`).
//!
//! The main hand (the right, unless Motion Controllers says the left):
//!   - trigger: the pointer (`vr::pointer`); with the grip held, the quick
//!     menu's use;
//!   - stick: to the side turns (`vr::snap`), up jumps, down lets the target
//!     go; with the grip held, in the quick chat and in a window the d-pad;
//!     pressed, the camera's style;
//!   - A attack, and Select in a window; B the next target (held: the
//!     target's target), and Back in a window.
//!
//! The main stick pressed and held is View Lock's (`vr::lock`); pressed with
//! the grip held it is Hide UI's.
//!
//! The other hand: the stick walks (pressed: autorun; with Voice Commands on,
//! held: the talk button, `vr::voice`), the trigger targets
//! the player, the group and the pet in turn, the grip is the quick chat, X
//! talks, Y is the map (held: the start menu). Its menu button is the start
//! menu (held: recentre).

use crate::input::{Report, bit};
use glam::{Quat, Vec3};

/// The buttons of a hand (`Hand::buttons`).
pub mod button {
    pub const STICK: u8 = 1;
    /// A or X
    pub const LOWER: u8 = 2;
    /// B or Y
    pub const UPPER: u8 = 4;
    pub const MENU: u8 = 8;
}

/// A place and a turn from the seat, in metres (`vr::eyes`' space).
pub type Pose = (Vec3, Quat);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// Where it points, along -Z; none while it is not tracked.
    pub aim: Option<Pose>,
    /// Right and up, -1 to 1.
    pub stick: [f32; 2],
    pub trigger: f32,
    pub squeeze: f32,
    pub buttons: u8,
}

/// Left, right. Not `live`: no controllers, or the headset's own menu has
/// them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    pub live: bool,
    pub hand: [Hand; 2],
}

/// Motion Controllers (Extended > System > VR (Early Alpha)): the hand that points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Main {
    #[default]
    Right,
    Left,
    Off,
}

/// What the game has up, for the buttons that differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Play,
    /// the quick chat's menus
    Quick,
    /// any window that takes the pad, and the screens before the world
    Window,
    Map,
}

/// A frame's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Out {
    pub report: Report,
    /// Rows of `binds::ROWS` to press and let go.
    pub rows: Vec<&'static str>,
    pub pull: Option<Pull>,
    pub recentre: bool,
    /// The voice button is held.
    pub talk: bool,
}

/// What came of the pointer's trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pull {
    Pulled,
    LetGo,
    /// held as the controllers went (the headset's own menu, VR over, Motion
    /// Controllers off): what it held is let go of, and nothing is clicked
    Taken,
}

/// How far in a trigger or a grip counts as held, and as let go again.
const PULLED: f32 = 0.6;
const LET_GO: f32 = 0.35;
/// The same of a stick used as buttons.
const PUSHED: f32 = 0.7;
const RESTED: f32 = 0.4;
/// A press this long is the button's second use, in ms.
const LONG: i64 = 450;
/// How long a tapped pad button is held, in ms: a few frames, and well under
/// the 300 at which a held L1 or R1 is the manual camera.
const TAP: i64 = 70;

/// The physical inputs, by hand: main, other.
const INPUTS: usize = 12;
fn index(hand: usize, input: usize) -> usize {
    hand * 6 + input
}
const TRIGGER: usize = 4;
const GRIP: usize = 5;

/// What a press does, decided as it goes down and kept until it is let go,
/// whatever comes up meanwhile.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Nothing,
    /// a pad button, held as long
    Hold(u16),
    /// let go early the first, held `LONG` the second (then done)
    Tap(Act, Act),
    /// a pad button tapped at once
    Once(u16),
    /// a row pressed at once
    Row(&'static str),
    /// the voice button; let go early, this pad button's tap (0 none)
    Talk(u16),
    Point,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    None,
    Pad(u16),
    Row(&'static str),
    Recentre,
}

/// What the main stick is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stick {
    #[default]
    Turn,
    Dpad,
    Map,
}

#[derive(Default)]
pub struct Controls {
    /// Each input held: what it does, since when.
    held: [Option<(Does, i64)>; INPUTS],
    /// Down as the controllers came back: nothing until let go, as the press
    /// was for the headset's own menu.
    stale: [bool; INPUTS],
    /// Pad buttons tapped, and until when.
    taps: Vec<(u16, i64)>,
    stick: Stick,
    /// The main stick must come back to its middle before it does anything:
    /// what it is changed under it.
    wait: bool,
    /// The way it is pushed as buttons.
    way: Option<u16>,
    /// The main hand the last frame had.
    main: Option<usize>,
    /// Voice Commands is on: the other stick's press is the voice button.
    pub voice: bool,
}

impl Controls {
    pub fn frame(&mut self, now: i64, hands: &Hands, main: Main, place: Place) -> Out {
        let mut out = Out::default();
        let at = match main {
            Main::Right => 1,
            Main::Left => 0,
            Main::Off => 2,
        };
        let changed = self.main.is_some_and(|m| m != at);
        if at == 2 || !hands.live || changed {
            // taken away, not let go: no tap's use, and the pointer's press
            // ends (the main hand changed too: every input is another's)
            if self.held.iter().flatten().any(|h| h.0 == Does::Point) {
                out.pull = Some(Pull::Taken);
            }
            *self = Controls { wait: true, stale: [true; INPUTS], voice: self.voice, ..Default::default() };
            return out;
        }
        self.main = Some(at);
        let pair = [hands.hand[at], hands.hand[1 - at]];
        let grip = self.down(&pair, index(0, GRIP)) && !self.stale[index(0, GRIP)] && place == Place::Play;
        for i in 0..INPUTS {
            let down = self.down(&pair, i);
            self.stale[i] &= down;
            if self.stale[i] {
                continue;
            }
            match (down, self.held[i]) {
                (true, None) => {
                    let does = does(i, place, grip, self.voice);
                    match does {
                        Does::Once(b) => self.taps.push((b, now + TAP)),
                        Does::Point => out.pull = Some(Pull::Pulled),
                        Does::Row(r) => out.rows.push(r),
                        _ => {}
                    }
                    self.held[i] = Some((does, now));
                }
                (true, Some((Does::Tap(_, long), since))) if now - since >= LONG && long != Act::None => {
                    self.act(long, now, &mut out);
                    self.held[i] = Some((Does::Nothing, since));
                }
                (false, Some((does, since))) => {
                    match does {
                        Does::Talk(b) if now - since < LONG => self.act(Act::Pad(b), now, &mut out),
                        Does::Tap(short, _) => self.act(short, now, &mut out),
                        Does::Point => out.pull = Some(Pull::LetGo),
                        _ => {}
                    }
                    self.held[i] = None;
                }
                _ => {}
            }
        }
        out.talk = self.held.iter().flatten().any(|h| matches!(h.0, Does::Talk(_)));
        let [hand, other] = pair;
        out.report.sticks[2..].copy_from_slice(&[other.stick[0], -other.stick[1]]);
        self.main_stick(now, hand.stick, place, grip, &mut out);
        self.taps.retain(|t| now < t.1);
        let holds = self.held.iter().flatten().map(|h| if let Does::Hold(b) = h.0 { b } else { 0 });
        out.report.buttons = holds.chain(self.taps.iter().map(|t| t.0)).fold(out.report.buttons, |a, b| a | b);
        out
    }

    /// Whether input `i` is down, a pull by where it was.
    fn down(&self, pair: &[Hand; 2], i: usize) -> bool {
        let (hand, input) = (&pair[i / 6], i % 6);
        let past = |v: f32| v > if self.held[i].is_some() { LET_GO } else { PULLED };
        match input {
            TRIGGER => past(hand.trigger),
            GRIP => past(hand.squeeze),
            k => hand.buttons & (1 << k) != 0,
        }
    }

    fn act(&mut self, a: Act, now: i64, out: &mut Out) {
        match a {
            Act::None => {}
            Act::Pad(b) => self.taps.push((b, now + TAP)),
            Act::Row(r) => out.rows.push(r),
            Act::Recentre => out.recentre = true,
        }
    }

    fn main_stick(&mut self, now: i64, [x, y]: [f32; 2], place: Place, grip: bool, out: &mut Out) {
        let is = match place {
            Place::Map => Stick::Map,
            Place::Play if !grip => Stick::Turn,
            _ => Stick::Dpad,
        };
        let far = x.abs().max(y.abs());
        if is != self.stick {
            (self.stick, self.way) = (is, None);
            self.wait = far > RESTED;
        }
        if self.wait {
            self.wait = far > RESTED;
            return;
        }
        if is == Stick::Map {
            out.report.sticks[..2].copy_from_slice(&[x, -y]);
            return;
        }
        // across or along, never both: a push up turns nothing
        let across = x.abs() > y.abs();
        let was = self.way;
        self.way = match self.way {
            w @ Some(_) if far > RESTED => w,
            _ if far < PUSHED => None,
            _ if across => Some(if x > 0.0 { bit::RIGHT } else { bit::LEFT }),
            _ => Some(if y > 0.0 { bit::UP } else { bit::DOWN }),
        };
        if is == Stick::Dpad {
            out.report.buttons |= self.way.unwrap_or(0);
            return;
        }
        let upright = matches!(self.way, Some(bit::UP | bit::DOWN));
        if across && !upright {
            out.report.sticks[0] = x;
        }
        if self.way != was {
            match self.way {
                Some(bit::UP) => out.rows.push("jump"),
                Some(bit::DOWN) => self.taps.push((bit::TRIANGLE, now + TAP)),
                _ => {}
            }
        }
    }
}

/// What input `i` does pressed in `place`, `grip` the main hand's held,
/// `voice` with Voice Commands on.
fn does(i: usize, place: Place, grip: bool, voice: bool) -> Does {
    use Place::*;
    let input = i % 6;
    let button = if input < 4 { 1u8 << input } else { 0 };
    if button == button::MENU {
        return Does::Tap(Act::Pad(bit::START), Act::Recentre);
    }
    match (i / 6, input) {
        (0, TRIGGER) if grip => Does::Hold(bit::CIRCLE),
        (0, TRIGGER) => Does::Point,
        // in play it makes the stick the d-pad
        (0, GRIP) => if matches!(place, Window) { Does::Hold(bit::R1) } else { Does::Nothing },
        (_, TRIGGER) => match place {
            Play => Does::Once(bit::L1),
            _ => Does::Hold(bit::L1),
        },
        (_, GRIP) => Does::Hold(bit::L2),
        (0, _) => match (button, place) {
            (button::LOWER, _) => Does::Hold(bit::CROSS),
            (button::UPPER, Play) => Does::Tap(Act::Pad(bit::R1), Act::Row("target_target")),
            (button::UPPER, _) => Does::Hold(bit::TRIANGLE),
            (button::STICK, Play) if grip => Does::Row("hide_ui"),
            // (as long as it is held: `vr::lock::Held` tells a tap by it)
            (button::STICK, Play) => Does::Hold(bit::SELECT),
            _ => Does::Nothing,
        },
        _ => match (button, place) {
            (button::LOWER, _) => Does::Hold(bit::SQUARE),
            (button::UPPER, Play) => Does::Tap(Act::Row("map"), Act::Pad(bit::START)),
            // the map's own Close, and its places
            (button::UPPER, Map) => Does::Tap(Act::Pad(bit::TRIANGLE), Act::Pad(bit::START)),
            (button::UPPER, _) => Does::Once(bit::START),
            (button::STICK, _) if voice => Does::Talk(if place == Play { bit::L3 } else { 0 }),
            (button::STICK, Play) => Does::Once(bit::L3),
            _ => Does::Nothing,
        },
    }
}

/// `EQOA_VR_HANDS`: the controllers played by script, for runs of the
/// client's own, with a headset or with `EQOA_STEREO` alone. `;`-separated
/// `<left|right> <what>@<ms>+<hold>`, in ms: `aim <x> <y> <z> <right> <up>`
/// the hand's place from the seat in metres and where it points in degrees,
/// `gone` (either hand's word: both controllers, as under the headset's own
/// menu), `stick <x> <y>` (+y up), `trigger`, `grip`, `lower`, `upper`, `menu`,
/// `press` (the stick's).
#[derive(Clone, Debug, Default)]
pub struct Script(Vec<(i64, i64, usize, Step)>);

#[derive(Clone, Copy, Debug)]
enum Step {
    Gone,
    Aim(Pose),
    Stick([f32; 2]),
    Trigger,
    Grip,
    Button(u8),
}

impl Script {
    pub fn from_env() -> Option<Script> {
        std::env::var("EQOA_VR_HANDS").ok().map(|s| Script::parse(&s))
    }

    pub fn parse(s: &str) -> Script {
        Script(s.split(';').filter_map(Script::step).collect())
    }

    fn step(part: &str) -> Option<(i64, i64, usize, Step)> {
        let (what, when) = part.trim().rsplit_once('@')?;
        let (at, hold) = when.split_once('+')?;
        let (at, hold) = (at.trim().parse::<i64>().ok()?, hold.trim().parse::<i64>().ok()?);
        let mut words = what.split_whitespace();
        let hand = match words.next()? {
            "left" => 0,
            "right" => 1,
            _ => return None,
        };
        let name = words.next()?;
        let n: Vec<f32> = words.map(|w| w.parse().ok()).collect::<Option<_>>()?;
        let step = match (name, &n[..]) {
            ("aim", &[x, y, z, right, up]) => Step::Aim((Vec3::new(x, y, z), Quat::from_rotation_y(-right.to_radians()) * Quat::from_rotation_x(up.to_radians()))),
            ("stick", &[x, y]) => Step::Stick([x, y]),
            ("gone", []) => Step::Gone,
            ("trigger", []) => Step::Trigger,
            ("grip", []) => Step::Grip,
            ("press", []) => Step::Button(button::STICK),
            ("lower", []) => Step::Button(button::LOWER),
            ("upper", []) => Step::Button(button::UPPER),
            ("menu", []) => Step::Button(button::MENU),
            _ => return None,
        };
        Some((at, at + hold, hand, step))
    }

    /// The controllers at `t` ms.
    pub fn at(&self, t: i64) -> Hands {
        let mut out = Hands { live: true, ..Default::default() };
        for &(_, _, hand, step) in self.0.iter().filter(|s| (s.0..s.1).contains(&t)) {
            let h = &mut out.hand[hand];
            match step {
                Step::Gone => return Hands::default(),
                Step::Aim(p) => h.aim = Some(p),
                Step::Stick(s) => h.stick = s,
                Step::Trigger => h.trigger = 1.0,
                Step::Grip => h.squeeze = 1.0,
                Step::Button(b) => h.buttons |= b,
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_plays_the_controllers() {
        let s = Script::parse("right aim 0.2 -0.4 -0.3 90 0@0+100; right trigger@50+10;left stick 0 1@0+20;left lower@5+5;right what@0+9;up@0+9;right aim 1@0+9");
        let h = s.at(5);
        assert_eq!((h.live, h.hand[0].stick, h.hand[0].buttons, h.hand[1].trigger), (true, [0.0, 1.0], button::LOWER, 0.0));
        let (at, turn) = h.hand[1].aim.unwrap();
        assert_eq!(at, Vec3::new(0.2, -0.4, -0.3));
        assert!((turn * Vec3::NEG_Z).distance(Vec3::X) < 1e-5, "to the right");
        assert_eq!((s.at(55).hand[1].trigger, s.at(60).hand[1].trigger, s.at(100)), (1.0, 0.0, Hands { live: true, ..Default::default() }));
    }

    fn hands(f: impl FnOnce(&mut Hand, &mut Hand)) -> Hands {
        let mut h = Hands { live: true, ..Default::default() };
        let [l, r] = &mut h.hand;
        f(l, r);
        h
    }

    fn run(c: &mut Controls, now: i64, place: Place, f: impl FnOnce(&mut Hand, &mut Hand)) -> Out {
        c.frame(now, &hands(f), Main::Right, place)
    }

    #[test]
    fn the_left_stick_walks_and_the_right_turns() {
        let mut c = Controls::default();
        let o = run(&mut c, 0, Place::Play, |l, r| (l.stick, r.stick) = ([0.2, 1.0], [-0.9, 0.1]));
        assert_eq!((o.report.sticks, o.report.buttons), ([-0.9, 0.0, 0.2, -1.0], 0));
        // the control: the other main hand
        let mut c = Controls::default();
        let h = hands(|l, r| (l.stick, r.stick) = ([0.2, 0.0], [0.0, 1.0]));
        assert_eq!(c.frame(0, &h, Main::Left, Place::Play).report.sticks, [0.2, 0.0, 0.0, -1.0]);
    }

    #[test]
    fn up_jumps_once_and_down_lets_the_target_go() {
        let mut c = Controls::default();
        let mut push = |now, y| run(&mut c, now, Place::Play, |_, r| r.stick = [0.3, y]);
        assert_eq!(push(0, 0.9).rows, ["jump"]);
        let o = push(10, 0.9);
        assert!(o.rows.is_empty() && o.report.sticks[0] == 0.0, "held: no second, and no turn");
        assert!(push(20, 0.5).rows.is_empty(), "not yet let go");
        push(30, 0.0);
        assert_eq!(push(40, -0.9).report.buttons, bit::TRIANGLE);
        assert_eq!(push(40 + TAP, -0.9).report.buttons, 0, "a tap");
    }

    /// The grip makes the stick the quick menu's d-pad and the trigger its
    /// use, and lets neither turn nor point; let go with the stick over, it
    /// turns nothing until it has been back.
    #[test]
    fn the_grip_is_the_quick_menu() {
        let mut c = Controls::default();
        let o = run(&mut c, 0, Place::Play, |_, r| (r.squeeze, r.stick) = (1.0, [0.0, 0.0]));
        assert_eq!(o, Out::default());
        let o = run(&mut c, 10, Place::Play, |_, r| (r.squeeze, r.stick) = (1.0, [0.9, 0.0]));
        assert_eq!((o.report.buttons, o.report.sticks), (bit::RIGHT, [0.0; 4]));
        let o = run(&mut c, 20, Place::Play, |_, r| (r.squeeze, r.trigger) = (1.0, 1.0));
        assert_eq!((o.report.buttons, o.pull), (bit::CIRCLE, None));
        // the grip let go first: still the use it began as
        let o = run(&mut c, 30, Place::Play, |_, r| (r.trigger, r.stick) = (1.0, [0.9, 0.0]));
        assert_eq!((o.report.buttons, o.pull, o.report.sticks[0]), (bit::CIRCLE, None, 0.0));
        run(&mut c, 40, Place::Play, |_, _| {});
        assert_eq!(run(&mut c, 50, Place::Play, |_, r| r.stick = [0.9, 0.0]).report.sticks[0], 0.9);
    }

    #[test]
    fn the_trigger_points_with_a_dead_band() {
        let mut c = Controls::default();
        let mut pull = |v| run(&mut c, 0, Place::Play, |_, r| r.trigger = v).pull;
        assert_eq!([0.5, 0.7, 0.5, 0.7, 0.2, 0.5].map(&mut pull), [None, Some(Pull::Pulled), None, None, Some(Pull::LetGo), None]);
    }

    #[test]
    fn a_tap_and_a_long_press_are_two_things() {
        let mut c = Controls::default();
        let mut b = |now, down| run(&mut c, now, Place::Play, |_, r| r.buttons = if down { button::UPPER } else { 0 });
        assert_eq!(b(0, true), Out::default(), "nothing until it is known which");
        assert_eq!(b(100, false).report.buttons, bit::R1);
        assert_eq!(b(100 + TAP, false).report.buttons, 0);
        b(1000, true);
        assert_eq!(b(1000 + LONG, true).rows, ["target_target"]);
        assert_eq!(b(2000, true), Out::default(), "once");
        assert_eq!(b(2100, false), Out::default(), "and no tap after it");
        // a tap is never held long enough to be the manual camera
        assert!(TAP < 300);
    }

    #[test]
    fn a_window_has_select_back_and_the_dpad() {
        let mut c = Controls::default();
        // the stick over as the window came up does nothing until it is back
        assert_eq!(run(&mut c, 0, Place::Window, |_, r| r.stick = [0.0, -1.0]).report.buttons, 0);
        run(&mut c, 1, Place::Window, |_, _| {});
        let o = run(&mut c, 2, Place::Window, |_, r| (r.buttons, r.stick) = (button::LOWER, [0.0, -1.0]));
        assert_eq!(o.report.buttons, bit::CROSS | bit::DOWN);
        assert_eq!(run(&mut c, 9, Place::Window, |_, r| r.buttons = button::UPPER).report.buttons, bit::TRIANGLE);
        // back closed it, still held: no next target
        assert_eq!(run(&mut c, 20, Place::Play, |_, r| r.buttons = button::UPPER).report.buttons, bit::TRIANGLE);
        assert_eq!(run(&mut c, 30, Place::Play, |_, _| {}), Out::default());
    }

    /// The headset's own menu up, or the controllers gone: all let go, and
    /// nothing a let-go would do is done.
    #[test]
    fn taken_away_nothing_stays_held_and_nothing_is_done() {
        let mut c = Controls::default();
        run(&mut c, 0, Place::Play, |l, r| {
            (l.buttons, l.stick) = (button::MENU | button::UPPER, [0.0, 1.0]);
            (r.buttons, r.trigger) = (button::LOWER | button::UPPER, 1.0);
        });
        let o = c.frame(100, &Hands::default(), Main::Right, Place::Play);
        assert_eq!(o, Out { pull: Some(Pull::Taken), ..Default::default() });
        assert_eq!(run(&mut c, 200, Place::Play, |_, _| {}), Out::default());
    }

    /// Still held as the headset's menu closes, a button and the trigger do
    /// nothing until they are pressed again. The control: that press does.
    #[test]
    fn what_was_held_through_the_headsets_menu_is_no_press() {
        let mut c = Controls::default();
        let held = |_: &mut Hand, r: &mut Hand| (r.buttons, r.trigger, r.squeeze) = (button::LOWER, 1.0, 1.0);
        c.frame(0, &Hands::default(), Main::Right, Place::Play);
        assert_eq!(run(&mut c, 10, Place::Play, held), Out::default());
        run(&mut c, 20, Place::Play, |_, _| {});
        let o = run(&mut c, 30, Place::Play, |_, r| (r.buttons, r.trigger) = (button::LOWER, 1.0));
        assert_eq!((o.report.buttons, o.pull), (bit::CROSS, Some(Pull::Pulled)));
    }

    /// Main Hand changed with both hands held: all of it is taken away, and
    /// none of it is the other hand's press until it is let go. The control:
    /// not changed, it stays held.
    #[test]
    fn a_change_of_the_main_hand_is_no_press() {
        let all = hands(|l, r| {
            (l.buttons, l.trigger, l.stick) = (button::LOWER, 1.0, [0.0, 1.0]);
            (r.buttons, r.trigger) = (button::LOWER, 1.0);
        });
        let mut c = Controls::default();
        assert_eq!(c.frame(0, &all, Main::Right, Place::Play).pull, Some(Pull::Pulled));
        let o = c.frame(10, &all, Main::Right, Place::Play);
        assert!(o.pull.is_none() && o.report.buttons & bit::CROSS != 0, "the control");
        assert_eq!(c.frame(20, &all, Main::Left, Place::Play), Out { pull: Some(Pull::Taken), ..Default::default() });
        let o = c.frame(30, &all, Main::Left, Place::Play);
        assert_eq!((o.report.buttons, o.pull, o.rows.len()), (0, None, 0), "still held: no press, and no jump");
        c.frame(40, &hands(|_, _| {}), Main::Left, Place::Play);
        assert_eq!(c.frame(50, &all, Main::Left, Place::Play).pull, Some(Pull::Pulled), "pressed again");
    }

    #[test]
    fn y_opens_the_map_and_closes_it() {
        let mut c = Controls::default();
        let mut y = |now, place, down| run(&mut c, now, place, |l, _| l.buttons = if down { button::UPPER } else { 0 });
        y(0, Place::Play, true);
        assert_eq!(y(100, Place::Play, false).rows, ["map"]);
        y(1000, Place::Map, true);
        let o = y(1100, Place::Map, false);
        assert_eq!((o.report.buttons, o.rows.len()), (bit::TRIANGLE, 0));
        y(2000, Place::Play, true);
        assert_eq!(y(2000 + LONG, Place::Play, true).report.buttons, bit::START);
    }

    #[test]
    fn the_menu_button_starts_and_held_recentres() {
        let mut c = Controls::default();
        run(&mut c, 0, Place::Play, |l, _| l.buttons = button::MENU);
        assert_eq!(run(&mut c, 50, Place::Play, |_, _| {}).report.buttons, bit::START);
        run(&mut c, 1000, Place::Play, |l, _| l.buttons = button::MENU);
        assert!(run(&mut c, 1000 + LONG, Place::Play, |l, _| l.buttons = button::MENU).recentre);
    }

    /// The main stick pressed is the camera's as long as it is down
    /// (`vr::lock::Held` parts a tap from a hold), and with the grip held
    /// Hide UI, once.
    #[test]
    fn the_main_stick_pressed_is_the_cameras_and_with_the_grip_hide_ui() {
        let mut c = Controls::default();
        for now in [0, 300, 900] {
            assert_eq!(run(&mut c, now, Place::Play, |_, r| r.buttons = button::STICK), Out { report: Report { buttons: bit::SELECT, ..Default::default() }, ..Default::default() });
        }
        assert_eq!(run(&mut c, 1000, Place::Play, |_, _| {}), Out::default());
        run(&mut c, 1100, Place::Play, |_, r| r.squeeze = 1.0);
        let o = run(&mut c, 1200, Place::Play, |_, r| (r.squeeze, r.buttons) = (1.0, button::STICK));
        assert_eq!((o.rows, o.report.buttons), (vec!["hide_ui"], 0));
        assert_eq!(run(&mut c, 1300, Place::Play, |_, r| (r.squeeze, r.buttons) = (1.0, button::STICK)), Out::default(), "once");
    }

    /// With Voice Commands on the other stick held is the voice button, and
    /// tapped still autorun; taken away, it is let go. The control: off, it is
    /// autorun's at once.
    #[test]
    fn the_other_stick_held_talks_with_voice_on() {
        let mut c = Controls { voice: true, ..Default::default() };
        let press = |c: &mut Controls, now, down| run(c, now, Place::Play, |l, _| l.buttons = if down { button::STICK } else { 0 });
        let o = press(&mut c, 0, true);
        assert_eq!((o.talk, o.report.buttons), (true, 0));
        let o = press(&mut c, 100, false);
        assert_eq!((o.talk, o.report.buttons), (false, bit::L3), "a tap");
        press(&mut c, 1000, true);
        assert!(press(&mut c, 3000, true).talk);
        assert_eq!(press(&mut c, 3100, false), Out::default(), "held: no autorun");
        press(&mut c, 4000, true);
        assert_eq!(c.frame(4100, &Hands::default(), Main::Right, Place::Play), Out::default(), "taken away");
        assert!(c.voice);
        let mut c = Controls::default();
        let o = press(&mut c, 0, true);
        assert_eq!((o.talk, o.report.buttons), (false, bit::L3), "the control");
    }

    #[test]
    fn every_row_is_one_of_the_clients() {
        for id in ["jump", "map", "target_target", "hide_ui"] {
            assert!(crate::binds::row_named(id).is_some_and(|k| !crate::binds::ROWS[k].keys.is_empty()), "{id}");
        }
    }
}
