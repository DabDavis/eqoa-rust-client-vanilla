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
//! With the Spell Ring on, the main grip held in play is the ring instead of
//! the quick menu (`vr::ring`): the stick picks a slot, the trigger uses it,
//! A and B turn its pages, the other grip pressed is the second page as long
//! as it is held. Let go, it closes and nothing is used.
//!
//! The main stick pressed and held is View Lock's (`vr::lock`); pressed with
//! the grip held it is Hide UI's.
//!
//! The other hand: the stick walks (pressed: autorun; with Voice Commands on,
//! held: the talk button, `vr::voice`), the trigger targets
//! the player, the group and the pet in turn, the grip is the quick chat, X
//! talks, Y is the map (held: the start menu). Its menu button is the start
//! menu (held: recentre).

use super::ring::{self, Open};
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

/// Motion Controllers (Extended > System > VR Controls): the hand that points.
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
    /// The stick that jumps is still up (it swims up in a liquid).
    pub jump: bool,
    /// The spell ring, while it is up.
    pub ring: Option<Open>,
    /// A slot of it used: the page and the slot.
    pub cast: Option<(usize, usize)>,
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
/// With the ring, the other grip is the quick chat only after this, in ms:
/// both grips pressed at once are the ring's second page, whichever came down
/// first.
const BOTH: i64 = 150;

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
    /// held `BOTH`, a pad button from then; let go before it, its tap
    Soon(u16),
    /// the ring's: its grip, a slot used, a page turned, the second page
    Ring,
    Cast,
    Page(i32),
    Second,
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
    Ring,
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
    /// The spell ring's pages; none, and the grip is the quick menu's.
    pub pages: usize,
    ring: Option<Open>,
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
            *self = Controls { wait: true, stale: [true; INPUTS], voice: self.voice, pages: self.pages, ..Default::default() };
            return out;
        }
        self.main = Some(at);
        let pair = [hands.hand[at], hands.hand[1 - at]];
        let grip = self.down(&pair, index(0, GRIP)) && !self.stale[index(0, GRIP)] && place == Place::Play;
        self.ring_frame(now, grip, pair[0].stick);
        let ring = self.ring.is_some();
        let over = ring && pair[0].stick[0].hypot(pair[0].stick[1]) > RESTED;
        for i in 0..INPUTS {
            let down = self.down(&pair, i);
            self.stale[i] &= down;
            if self.stale[i] {
                continue;
            }
            match (down, self.held[i]) {
                (true, None) => {
                    let does = if ring { rings(i) } else { None }.unwrap_or_else(|| self.chats(does(i, place, grip, self.voice, over), i, place));
                    match does {
                        Does::Once(b) => self.taps.push((b, now + TAP)),
                        Does::Point => out.pull = Some(Pull::Pulled),
                        Does::Row(r) => out.rows.push(r),
                        Does::Cast => out.cast = self.ring.and_then(|r| Some((r.page, r.pick?))),
                        Does::Page(d) => self.turn(|p, n| (p + n).saturating_add_signed(d as isize) % n),
                        Does::Second => self.turn(|_, n| 1.min(n - 1)),
                        _ => {}
                    }
                    self.held[i] = Some((does, now));
                }
                (true, Some((Does::Tap(_, long), since))) if now - since >= LONG && long != Act::None => {
                    self.act(long, now, &mut out);
                    self.held[i] = Some((Does::Nothing, since));
                }
                // (not into a window that came up meanwhile)
                (true, Some((Does::Soon(_), since))) if place != Place::Play => self.held[i] = Some((Does::Nothing, since)),
                (true, Some((Does::Soon(b), since))) if now - since >= BOTH => self.held[i] = Some((Does::Hold(b), since)),
                (false, Some((does, since))) => {
                    match does {
                        Does::Soon(b) if place == Place::Play => self.act(Act::Pad(b), now, &mut out),
                        Does::Second => self.turn(|_, _| 0),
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
        out.ring = self.ring;
        out.talk = self.held.iter().flatten().any(|h| matches!(h.0, Does::Talk(_)));
        let [hand, other] = pair;
        out.report.sticks[2..].copy_from_slice(&[other.stick[0], -other.stick[1]]);
        self.main_stick(now, hand.stick, place, grip, &mut out);
        self.taps.retain(|t| now < t.1);
        let holds = self.held.iter().flatten().map(|h| if let Does::Hold(b) = h.0 { b } else { 0 });
        out.report.buttons = holds.chain(self.taps.iter().map(|t| t.0)).fold(out.report.buttons, |a, b| a | b);
        out
    }

    /// The ring opened by the main grip pressed in play, picked from by the
    /// stick, closed as the grip or the play goes. (A grip held since a
    /// window is the window's.)
    fn ring_frame(&mut self, now: i64, grip: bool, stick: [f32; 2]) {
        let g = self.held[index(0, GRIP)];
        if self.pages == 0 || !grip || g.is_some_and(|h| h.0 != Does::Ring) {
            self.ring = None;
            return;
        }
        let mut open = self.ring.unwrap_or_else(|| {
            let other = &mut self.held[index(1, GRIP)];
            let both = matches!(other, Some((Does::Soon(_) | Does::Second, _)));
            if both {
                *other = Some((Does::Second, now));
            }
            Open { page: both as usize, pick: None }
        });
        open.page = open.page.min(self.pages - 1);
        open.pick = ring::pick(stick, open.pick);
        self.ring = Some(open);
    }

    /// The ring's page made `to` of its own and how many there are; the pick
    /// was the old page's.
    fn turn(&mut self, to: impl FnOnce(usize, usize) -> usize) {
        if let Some(r) = self.ring.as_mut() {
            let page = to(r.page, self.pages);
            if page != r.page {
                *r = Open { page, pick: None };
            }
        }
    }

    /// The other grip's quick chat waits for the main one, with the ring.
    fn chats(&self, does: Does, i: usize, place: Place) -> Does {
        match does {
            Does::Hold(b) if self.pages > 0 && i == index(1, GRIP) && place == Place::Play => Does::Soon(b),
            d => d,
        }
    }

    /// Whether input `i` is down, a pull by where it was.
    fn down(&self, pair: &[Hand; 2], i: usize) -> bool {
        let (hand, input) = (&pair[i / 6], i % 6);
        // (one held since before the controllers came back too: a tremor is no
        // let-go and no new pull)
        let past = |v: f32| v > if self.held[i].is_some() || self.stale[i] { LET_GO } else { PULLED };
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
            _ if self.ring.is_some() => Stick::Ring,
            Place::Map => Stick::Map,
            Place::Play if !grip => Stick::Turn,
            _ => Stick::Dpad,
        };
        let far = x.abs().max(y.abs());
        if is != self.stick {
            (self.stick, self.way) = (is, None);
            self.wait = far > RESTED;
        }
        // (`ring_frame` has read it)
        if is == Stick::Ring {
            return;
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
        out.jump = self.way == Some(bit::UP);
        if self.way != was {
            match self.way {
                Some(bit::UP) => out.rows.push("jump"),
                Some(bit::DOWN) => self.taps.push((bit::TRIANGLE, now + TAP)),
                _ => {}
            }
        }
    }
}

/// What input `i` does pressed with the ring up, where that is the ring's.
fn rings(i: usize) -> Option<Does> {
    Some(match (i / 6, i % 6) {
        (0, TRIGGER) => Does::Cast,
        (0, GRIP) => Does::Ring,
        (0, k) if k < 4 && 1 << k == button::LOWER => Does::Page(1),
        (0, k) if k < 4 && 1 << k == button::UPPER => Does::Page(-1),
        (1, GRIP) => Does::Second,
        _ => return None,
    })
}

/// What input `i` does pressed in `place`, `grip` the main hand's held,
/// `voice` with Voice Commands on, `over` with the main stick pushed.
fn does(i: usize, place: Place, grip: bool, voice: bool, over: bool) -> Does {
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
            // (not with the stick over: a thumb that picks from the ring
            // presses it in by the way)
            (button::STICK, Play) if grip => if over { Does::Nothing } else { Does::Row("hide_ui") },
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
        let up = push(0, 0.9);
        assert_eq!((up.rows, up.jump), (vec!["jump"], true));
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

    fn ringed() -> Controls {
        Controls { pages: 4, ..Default::default() }
    }
    fn open(page: usize, pick: Option<usize>) -> Option<Open> {
        Some(Open { page, pick })
    }

    /// The grip held is the ring: a push picks, and presses nothing; the
    /// trigger uses what is picked, once a pull; let go, nothing is used, and
    /// the stick turns nothing until it has been back.
    #[test]
    fn the_ring_picks_with_the_stick_and_casts_with_the_trigger() {
        let mut c = ringed();
        let o = run(&mut c, 0, Place::Play, |_, r| r.squeeze = 1.0);
        assert_eq!(o, Out { ring: open(0, None), ..Default::default() });
        let o = run(&mut c, 10, Place::Play, |_, r| (r.squeeze, r.trigger) = (1.0, 1.0));
        assert_eq!(o, Out { ring: open(0, None), ..Default::default() }, "nothing picked, nothing used or pointed at");
        run(&mut c, 20, Place::Play, |_, r| r.squeeze = 1.0);
        let o = run(&mut c, 30, Place::Play, |_, r| (r.squeeze, r.stick) = (1.0, [0.0, 1.0]));
        assert_eq!(o, Out { ring: open(0, Some(0)), ..Default::default() }, "up jumps nothing");
        let o = run(&mut c, 40, Place::Play, |_, r| (r.squeeze, r.stick, r.trigger) = (1.0, [1.0, 0.0], 1.0));
        assert_eq!((o.cast, o.pull), (Some((0, 1)), None), "the push and the pull of one frame");
        for now in [50, 1000, 5000] {
            assert_eq!(run(&mut c, now, Place::Play, |_, r| (r.squeeze, r.trigger) = (1.0, 1.0)).cast, None, "held: once");
        }
        run(&mut c, 5010, Place::Play, |_, r| r.squeeze = 1.0);
        assert_eq!(run(&mut c, 5020, Place::Play, |_, r| (r.squeeze, r.trigger) = (1.0, 1.0)).cast, Some((0, 1)), "pulled again");
        run(&mut c, 5030, Place::Play, |_, r| r.squeeze = 1.0);
        let o = run(&mut c, 5040, Place::Play, |_, r| r.stick = [1.0, 0.0]);
        assert_eq!(o, Out::default(), "let go: closed, nothing used, and no turn");
        run(&mut c, 5050, Place::Play, |_, _| {});
        assert_eq!(run(&mut c, 5060, Place::Play, |_, r| r.stick = [0.9, 0.0]).report.sticks[0], 0.9);
        assert_eq!(run(&mut c, 5070, Place::Play, |_, r| r.squeeze = 1.0).ring, open(0, None), "opened anew");
    }

    /// One walks with the ring up, and the other trigger still targets.
    #[test]
    fn the_other_hand_walks_and_targets_with_the_ring_up() {
        let mut c = ringed();
        run(&mut c, 0, Place::Play, |_, r| r.squeeze = 1.0);
        let o = run(&mut c, 10, Place::Play, |l, r| (l.stick, l.trigger, r.squeeze) = ([0.0, 1.0], 1.0, 1.0));
        assert_eq!((o.report.sticks, o.report.buttons, o.ring.is_some()), ([0.0, 0.0, 0.0, -1.0], bit::L1, true));
    }

    #[test]
    fn a_and_b_turn_the_rings_pages_and_press_nothing_else() {
        let mut c = ringed();
        run(&mut c, 0, Place::Play, |_, r| (r.squeeze, r.stick) = (1.0, [0.0, 1.0]));
        let mut now = 0;
        let mut press = |b: u8| {
            now += 1000;
            run(&mut c, now, Place::Play, |_, r| r.squeeze = 1.0);
            run(&mut c, now + 10, Place::Play, |_, r| (r.squeeze, r.buttons) = (1.0, b))
        };
        for want in [1, 2, 3, 0] {
            assert_eq!(press(button::LOWER), Out { ring: open(want, None), ..Default::default() });
        }
        for want in [3, 2] {
            assert_eq!(press(button::UPPER), Out { ring: open(want, None), ..Default::default() });
        }
        // fewer pages than the one up: the last there is
        c.pages = 2;
        assert_eq!(run(&mut c, 9000, Place::Play, |_, r| r.squeeze = 1.0).ring, open(1, None));
    }

    /// Both grips are the second page, whichever came down first, and never
    /// the quick chat; the other alone is the quick chat, a moment late.
    #[test]
    fn both_grips_are_the_second_page() {
        let mut c = ringed();
        run(&mut c, 0, Place::Play, |_, r| r.squeeze = 1.0);
        let o = run(&mut c, 10, Place::Play, |l, r| (l.squeeze, r.squeeze) = (1.0, 1.0));
        assert_eq!((o.ring, o.report.buttons), (open(1, None), 0));
        assert_eq!(run(&mut c, 900, Place::Play, |l, r| (l.squeeze, r.squeeze) = (1.0, 1.0)).report.buttons, 0);
        assert_eq!(run(&mut c, 910, Place::Play, |_, r| r.squeeze = 1.0), Out { ring: open(0, None), ..Default::default() }, "let go: the first again");
        // the other one first
        let mut c = ringed();
        assert_eq!(run(&mut c, 0, Place::Play, |l, _| l.squeeze = 1.0), Out::default());
        let o = run(&mut c, 100, Place::Play, |l, r| (l.squeeze, r.squeeze) = (1.0, 1.0));
        assert_eq!((o.ring, o.report.buttons), (open(1, None), 0));
        // the control: alone
        let mut c = ringed();
        run(&mut c, 0, Place::Play, |l, _| l.squeeze = 1.0);
        run(&mut c, BOTH, Place::Play, |l, _| l.squeeze = 1.0);
        assert_eq!(run(&mut c, BOTH + 10, Place::Play, |l, _| l.squeeze = 1.0).report.buttons, bit::L2);
        assert_eq!(run(&mut c, BOTH + 20, Place::Play, |_, _| {}), Out::default());
        // and with no ring at once, as it was
        let mut c = Controls::default();
        assert_eq!(run(&mut c, 0, Place::Play, |l, _| l.squeeze = 1.0).report.buttons, bit::L2);
    }

    /// The ring closed and opened again with the other grip still held is on
    /// the second page still; that grip opens no quick chat of a window's.
    #[test]
    fn the_other_grip_held_on_stays_the_rings() {
        let mut c = ringed();
        run(&mut c, 0, Place::Play, |_, r| r.squeeze = 1.0);
        run(&mut c, 10, Place::Play, |l, r| (l.squeeze, r.squeeze) = (1.0, 1.0));
        assert_eq!(run(&mut c, 1000, Place::Play, |l, _| l.squeeze = 1.0), Out::default(), "closed, and no quick chat");
        assert_eq!(run(&mut c, 1100, Place::Play, |l, r| (l.squeeze, r.squeeze) = (1.0, 1.0)).ring, open(1, None));
        // a window up before the grip was the quick chat's: nothing in it
        for held in [true, false] {
            let mut c = ringed();
            run(&mut c, 0, Place::Play, |l, _| l.squeeze = 1.0);
            let grip = |l: &mut Hand, _: &mut Hand| l.squeeze = if held { 1.0 } else { 0.0 };
            assert_eq!(run(&mut c, 50, Place::Window, grip), Out::default());
            assert_eq!(run(&mut c, 500, Place::Window, grip), Out::default());
        }
    }

    /// The stick pressed in as it picks hides nothing. The control: at rest
    /// it is Hide UI's.
    #[test]
    fn a_pick_with_the_stick_pressed_in_does_not_hide_the_ui() {
        let mut c = ringed();
        run(&mut c, 0, Place::Play, |_, r| r.squeeze = 1.0);
        let o = run(&mut c, 10, Place::Play, |_, r| (r.squeeze, r.stick, r.buttons) = (1.0, [1.0, 0.0], button::STICK));
        assert_eq!(o, Out { ring: open(0, Some(1)), ..Default::default() });
        assert!(run(&mut c, 20, Place::Play, |_, r| (r.squeeze, r.buttons) = (1.0, button::STICK)).rows.is_empty(), "nor as it comes back");
        run(&mut c, 30, Place::Play, |_, r| r.squeeze = 1.0);
        assert_eq!(run(&mut c, 40, Place::Play, |_, r| (r.squeeze, r.buttons) = (1.0, button::STICK)).rows, ["hide_ui"], "the control");
    }

    /// Hands at random, a hundred thousand frames: a slot is used only from an
    /// open ring by a fresh pull with something picked, the ring has a page
    /// there is, it presses no key of the main hand's, and once all is let go
    /// nothing is left held.
    #[test]
    fn hands_at_random_never_cast_by_themselves() {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut roll = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mut c = ringed();
        let (mut h, mut main, mut place) = (Hands { live: true, ..Default::default() }, Main::Right, Place::Play);
        let (mut now, mut casts, mut was_pulled, mut was_main) = (0, 0, false, main);
        for _ in 0..100_000 {
            now += roll(60) as i64;
            let hand = &mut h.hand[roll(2) as usize];
            match roll(9) {
                0 | 1 => hand.squeeze = roll(5) as f32 / 4.0,
                2 | 3 => hand.trigger = roll(5) as f32 / 4.0,
                4 | 5 => hand.stick = [roll(5) as f32 / 2.0 - 1.0, roll(5) as f32 / 2.0 - 1.0],
                6 => hand.buttons ^= 1 << roll(4),
                7 if roll(6) == 0 => place = [Place::Play, Place::Window, Place::Quick, Place::Map][roll(4) as usize],
                8 if roll(20) == 0 => h.live = !h.live,
                8 if roll(20) == 0 => main = if main == Main::Right { Main::Left } else { Main::Right },
                8 if roll(20) == 0 => c.pages = roll(6) as usize,
                _ => place = if roll(3) == 0 { Place::Play } else { place },
            }
            let o = c.frame(now, &h, main, place);
            let pulled = h.hand[(main == Main::Right) as usize].trigger;
            if let Some(r) = o.ring {
                assert!(r.page < c.pages && place == Place::Play && h.live);
                assert!(o.pull != Some(Pull::Pulled), "nothing pointed at with the ring up");
                assert_eq!(o.report.buttons & (bit::UP | bit::DOWN | bit::LEFT | bit::RIGHT), 0);
            }
            if let Some((page, slot)) = o.cast {
                casts += 1;
                assert!(o.ring.is_some() && page < c.pages && slot < ring::SLOTS);
                assert!(pulled > PULLED && !was_pulled, "a fresh pull");
            }
            // (taken away or the other hand's, it must be let go of first)
            let anew = !h.live || was_main != main;
            was_pulled = pulled > PULLED || ((was_pulled || anew) && pulled > LET_GO);
            was_main = main;
        }
        assert!(casts > 100, "the control: {casts}");
        h = Hands { live: true, ..Default::default() };
        c.frame(now + 1000, &h, main, Place::Play);
        c.frame(now + 2000, &h, main, Place::Play);
        assert_eq!(c.frame(now + 3000, &h, main, Place::Play), Out::default());
    }

    /// The ring goes with the play, the controllers, and its option; a grip
    /// held since a window opens none.
    #[test]
    fn the_ring_closes_with_what_it_is_for() {
        let held = |_: &mut Hand, r: &mut Hand| (r.squeeze, r.stick) = (1.0, [0.0, 1.0]);
        let mut c = ringed();
        assert!(run(&mut c, 0, Place::Play, held).ring.is_some());
        assert_eq!(run(&mut c, 10, Place::Window, held).ring, None);
        let mut c = ringed();
        run(&mut c, 0, Place::Play, held);
        assert_eq!(c.frame(10, &Hands::default(), Main::Right, Place::Play), Out::default());
        assert_eq!((c.pages, run(&mut c, 20, Place::Play, held)), (4, Out::default()), "still held: no press");
        let mut c = ringed();
        run(&mut c, 0, Place::Window, |_, r| r.squeeze = 1.0);
        assert_eq!(run(&mut c, 10, Place::Play, |_, r| r.squeeze = 1.0).ring, None);
        let mut c = ringed();
        run(&mut c, 0, Place::Play, held);
        c.pages = 0;
        assert_eq!(run(&mut c, 10, Place::Play, held).ring, None);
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

    /// A trigger held through the headset's menu and trembling about where a
    /// pull counts is no pull. The control: let go of, the next is.
    #[test]
    fn a_tremor_after_the_headsets_menu_is_no_pull() {
        let mut c = Controls::default();
        c.frame(0, &Hands::default(), Main::Right, Place::Play);
        let mut at = |now, v| run(&mut c, now, Place::Play, |_, r| r.trigger = v).pull;
        assert_eq!([(10, 0.7), (20, 0.55), (30, 0.7), (40, 0.5), (50, 0.9)].map(|(n, v)| at(n, v)), [None; 5]);
        assert_eq!((at(60, 0.1), at(70, 0.7)), (None, Some(Pull::Pulled)), "the control");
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
