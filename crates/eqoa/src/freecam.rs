//! Freecam, the client's own (the server owner, 2026-12-08: "Let's add a
//! streamer mode players can use ... purely for cinematic videos,
//! screenshots", then "rename it to freecam"; the PS2 has no such thing):
//! the camera leaves the character and flies on its own, as a GM's `#fly`
//! moves a body, within `REACH` of the character's head in every direction
//! and never through a wall.
//!
//! Nothing of the character changes: it stands where it stood, the server
//! hears nothing of the mode (every message it gets is as before), and
//! whatever attacks the character while the camera is away hits it as ever
//! (the owner: "if they get attacked they die ... They have to use it
//! wisely").
//!
//! In and out (the owner: "a CLEAR means to enter and exit"): the Controls
//! page's row (F2 by default, `binds::ROWS`; a controller's button can be
//! put on it there) and `/freecam` (`on`, `off`, nothing to turn it over),
//! each said in the chat (`Play::freecam_seen`). While it is on, a notice
//! at the top of the screen says how to leave (`draw`), unless Hide UI (H)
//! has hidden what is over the world: it goes with the rest, for a clean
//! picture. It ends by itself at a death, at a world entry (`Play::new`) or
//! change (`Play::world_entered`) and when the character is moved out of the
//! camera's reach (a teleport, a summon: `Cam::step`).
//!
//! The camera starts where the view was (from first person a step back, out
//! of the head), and what would have moved the walk moves it instead
//! (`App::sticks`): W and S (the left stick up and down) along the look, up
//! and down with it; A and D (the stick's sides) aside; I/J/K/L, the right
//! stick, and a drag of either mouse button or a finger look round; the
//! wheel or a pinch pushes it along the look; Page Up and Page Down take it
//! straight up and down; Shift held, a third as fast. Its moves ease in and
//! out (`EASE`), for a steady picture. The walk takes no move meanwhile, and
//! the jump, autorun and follow do nothing: the body stands. The start
//! menu's framing (camera style 1) shows the character as ever, and the
//! free camera's view comes back as it closes.
//!
//! Walls: the camera is a sphere of the game camera's size (`RADIUS`,
//! `m_collisionRadius`), swept from where it is to where it goes through the
//! game camera's filter (the world and its props; creatures and players it
//! passes through), and slid along what it meets (`slide`): round a corner,
//! never through a wall, a floor or a roof. Its reach is a sphere round the
//! head (`REACH`): a move past it slides along it.

use crate::ui::{Layout, UiRaster, wide};
use glam::Vec3;
use std::cell::Cell;
use vi::camera::Eye;
use vi::coll::CollSphere;
use vi::fpu::{Ee, F};
use vi::scene::{Filter, FilterKind, Scene};
use vi::vect::Vect3;

/// How far the camera goes from the character's head, in every direction.
/// The owner's measure: "Approximately 25 human character models in all
/// directions", and where that is not clear, "it needs to clear the walls of
/// freeport by about 20 feet or so (4 to 5 human height models), so that
/// distance in all directions". A body is 1.8 (the walk's, `m_parm30`).
/// Freeport's walls stand 21 over its streets (their tops at 75, their
/// towers to 89; the street by the bank at 54.1: read off the world's
/// collision along the walls north and south of Banker Cordin). The walls'
/// measure was taken first, 28; then the owner, 2026-12-16: "double the
/// range but keep the limitations". So 56 from the head (1.68 over the feet)
/// takes the camera 36.8 over the walls' tops straight up from the street:
/// 20.4 bodies (`over_freeports_walls`), 31 bodies in all. The walls, the
/// character left open to attack and the ends (`Cam::step`) are as before.
pub const REACH: f32 = 56.0;

/// The camera's sphere: the game camera's `m_collisionRadius`.
pub const RADIUS: f32 = 0.5;

/// Units a second at a full push: about a run (the walk's 8.85), a third of
/// it with Shift held (`SLOW`).
pub const SPEED: f32 = 9.0;
pub const SLOW: f32 = 1.0 / 3.0;

/// How fast the move comes up to what is pushed and back down to rest (a
/// second's share): 95% of the way in half a second.
pub const EASE: f32 = 6.0;

/// The right stick's look at full tilt (radians a second): the game's
/// manual camera's (0.05 a frame of its 30).
pub const TURN: f32 = 1.5;

/// A wheel's notch (or a pinch's line): this much speed along the look,
/// which then eases away.
pub const NUDGE: f32 = 6.0;

/// The look's pitch: short of straight up or down, as the manual camera's.
pub const PITCH: f32 = 1.5607964;

/// A stop this far short of what the sphere met, so the next sweep begins
/// clear of it.
const SKIN: f32 = 0.02;

/// The head's move between two frames past which the camera is not pulled
/// after it but ends (a teleport): twice the reach.
const JUMPED: f32 = 2.0 * REACH;

/// How far out of reach a pull may leave the camera before it ends (held
/// behind a wall while the body was moved away).
const HELD: f32 = 2.0;

thread_local! {
    /// Whether the mode is on (one window's: a later window of a multibox
    /// is a program of its own).
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// Whether Freecam is on.
pub fn on() -> bool {
    ON.with(|o| o.get())
}

/// Turned on or off (the key, `/freecam`, a death, a world entry).
pub fn set(on: bool) {
    ON.with(|o| o.set(on));
}

/// `/freecam`'s word: on, off, or turned over (nothing); anything else is
/// how to type it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Toggle,
    On,
    Off,
    Help,
}

pub fn command(arg: &str) -> Command {
    match arg.trim().to_ascii_lowercase().as_str() {
        "" => Command::Toggle,
        "on" => Command::On,
        "off" => Command::Off,
        _ => Command::Help,
    }
}

/// What `/freecam` with no meant word says.
pub const HELP: &str = "/freecam: Freecam on or off; /freecam on, /freecam off";

/// The chat's line as the mode comes on (`key`, the key that leaves it,
/// `None` for no key), as it goes, and when it cannot come on.
pub fn on_line(key: Option<&str>) -> String {
    format!("Freecam: on. The camera flies free of your character, which stands where it is and can still be attacked. {}.", leave_words(key))
}
pub const OFF_LINE: &str = "Freecam: off. The camera is back on your character.";
pub const DEAD_LINE: &str = "Freecam: not while dead.";

/// How to leave: "Press F2 or type /freecam to bring the camera back", or
/// only the command with no key on the row.
fn leave_words(key: Option<&str>) -> String {
    match key {
        Some(k) => format!("Press {k} or type /freecam to bring the camera back"),
        None => "Type /freecam to bring the camera back".to_string(),
    }
}

/// What the camera is asked this frame (`App::sticks`): pushes from -1 to
/// 1 held, the drag in pixels, the wheel in notches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// forward along the look (up and down with it)
    pub fwd: f32,
    /// to the right
    pub side: f32,
    /// straight up
    pub rise: f32,
    /// the right stick's (rx, ry: +y down)
    pub look: [f32; 2],
    /// a drag (pixels, +y down)
    pub drag: [f32; 2],
    /// the wheel's or a pinch's notches (in positive)
    pub nudge: f32,
    /// Shift held: slower
    pub slow: bool,
    /// the options' Camera Pitch Axis turned round
    pub inverted: bool,
}

/// The camera while the mode is on (`Walker::freecam`).
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    /// Where the eye is: the sphere's centre.
    pub at: Vec3,
    /// The look's heading (0 along +z, toward +x as it grows) and pitch
    /// (up positive), radians.
    pub yaw: f32,
    pub pitch: f32,
    /// The move under way, units a second.
    vel: Vec3,
    /// This frame's asks, taken by `step`.
    pub input: Input,
    /// The game camera's eye as it last was, under this one: the view put
    /// back as the mode ends (`Walker::end_freecam`).
    pub under: Eye<Ee>,
}

fn v3(v: &Vect3<Ee>) -> Vec3 {
    Vec3::from(v.to_array())
}

fn vect(v: Vec3) -> Vect3<Ee> {
    Vect3::of(v.x, v.y, v.z)
}

/// The look along `yaw` and `pitch`.
pub fn direction(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos())
}

/// The sphere swept from `from` toward `to` and slid along what it meets,
/// three legs at most: where it ends.
pub fn slide<S: Scene<Ee>>(scene: &mut S, from: Vec3, to: Vec3, actor: i32) -> Vec3 {
    let (mut at, mut to) = (from, to);
    for _ in 0..3 {
        let d = to - at;
        let len = d.length();
        if len < 1e-4 {
            return at;
        }
        let mut s = CollSphere::<Ee>::default();
        s.init(vect(at), vect(to), F::new(RADIUS));
        let mut f = Filter::new(FilterKind::WalkCamera, actor);
        if !scene.collide_sphere(&mut s, &mut f) {
            return to;
        }
        // up to the contact, short of it, then what is left along the
        // surface it met
        at += d * ((s.ray.hit_time.0 * len - SKIN).max(0.0) / len);
        let n = v3(&s.ray.hit_normal).normalize_or_zero();
        let rest = to - at;
        to = at + rest - n * rest.dot(n).min(0.0);
    }
    at
}

/// `to` brought into the reach round `head`.
fn within(head: Vec3, to: Vec3) -> Vec3 {
    let off = to - head;
    if off.length() > REACH { head + off.normalize() * REACH } else { to }
}

impl Cam {
    /// The camera begun at the game's `eye`, the head at `head`: from
    /// within a body's width of the head (first person, the manual camera
    /// all the way in) a step back along the look, clear of the head.
    pub fn start<S: Scene<Ee>>(eye: &Eye<Ee>, head: Vec3, scene: &mut S, actor: i32) -> Cam {
        let mut at = v3(&eye.position);
        let dir = v3(&eye.direction).normalize_or(Vec3::Z);
        if at.distance(head) < 1.0 {
            at = slide(scene, at, at - dir * 3.0 + Vec3::Y * 0.5, actor);
        }
        let at = within(head, at);
        Cam { at, yaw: dir.x.atan2(dir.z), pitch: dir.y.clamp(-1.0, 1.0).asin().clamp(-PITCH, PITCH), vel: Vec3::ZERO, input: Input::default(), under: *eye }
    }

    /// The look.
    pub fn dir(&self) -> Vec3 {
        direction(self.yaw, self.pitch)
    }

    /// The view drawn.
    pub fn eye(&self) -> Eye<Ee> {
        Eye { position: vect(self.at), direction: vect(self.dir()) }
    }

    /// A frame `dt` seconds long on this frame's asks (`input`, taken), the
    /// head at `head`: the look turned, the move eased toward what is
    /// pushed, the camera moved along it, kept within the reach and slid
    /// along what it meets. False when the camera cannot stay: the head
    /// moved out of reach at once (a teleport), or a wall holds it out of
    /// reach of a head moved away.
    pub fn step<S: Scene<Ee>>(&mut self, scene: &mut S, head: Vec3, actor: i32, dt: f32) -> bool {
        let i = std::mem::take(&mut self.input);
        if self.at.distance(head) > JUMPED {
            return false;
        }
        let dt = dt.clamp(0.0, 0.1);
        let up = if i.inverted { -1.0 } else { 1.0 };
        self.yaw -= i.look[0] * TURN * dt + i.drag[0] * crate::mouse::LOOK_PER_PIXEL;
        self.pitch = (self.pitch - (i.look[1] * TURN * dt + i.drag[1] * crate::mouse::LOOK_PER_PIXEL) * up).clamp(-PITCH, PITCH);
        let fwd = self.dir();
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let mut push = fwd * i.fwd + right * i.side + Vec3::Y * i.rise;
        if push.length() > 1.0 {
            push = push.normalize();
        }
        let speed = if i.slow { SPEED * SLOW } else { SPEED };
        self.vel += (push * speed - self.vel) * (dt * EASE).min(1.0);
        self.vel += fwd * (i.nudge * NUDGE);
        let to = within(head, self.at + self.vel * dt);
        let at = slide(scene, self.at, to, actor);
        // what stopped it takes its speed, and only that: the move made is
        // never taken for more speed than there was. Far out in the world
        // an f32 steps 0.002 (Freeport, 25344 out), so a slow move rounds
        // to a whole step, which over a short frame reads as a faster one;
        // taken as the speed, it kept the camera creeping on after it was
        // let go, as if on ice.
        if dt > 0.0 {
            self.vel = ((at - self.at) / dt).clamp_length_max(self.vel.length());
        }
        self.at = at;
        self.at.distance(head) <= REACH + HELD
    }
}

/// The notice at the top of the screen, in the middle, while the mode is on
/// (the owner: "if they turn it on it needs to show them how they turn it
/// off on the screen UNLESS they press "H""): drawn with the HUD, so Hide
/// UI hides it with the rest (`hideui`). `key` the key that leaves it.
pub fn draw(ui: &mut UiRaster, key: Option<&str>) {
    use render::ui::{Anchor, Vertical};
    let Some(font) = ui.assets.font else { return };
    let (anchor, vertical) = (ui.ui.anchor, ui.ui.vertical);
    ui.ui.anchor = Anchor::Middle;
    ui.ui.vertical = Vertical::Top;
    let lines = notice_lines(key);
    let scale = TEXT_H / ui.ui.fonts[font].height.max(1) as f32;
    let wides: Vec<Vec<u16>> = lines.iter().map(|(s, _)| wide(s)).collect();
    let widths: Vec<f32> = wides.iter().map(|s| ui.ui.fonts[font].string_width(s) as f32 * scale).collect();
    let w = widths.iter().copied().fold(0.0f32, f32::max) + 16.0;
    let h = lines.len() as f32 * ROW_H + 6.0;
    let mid = render::ui::SCREEN_W * 0.5;
    let r = [mid - w * 0.5, TOP, mid + w * 0.5, TOP + h];
    ui.solid(3, BACK, [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]);
    for (k, (((_, color), s), sw)) in lines.iter().zip(&wides).zip(&widths).enumerate() {
        let (x, y) = (mid - sw * 0.5, TOP + 3.0 + k as f32 * ROW_H);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            ui.ui.text_scaled(font, x + dx, y + dy, scale, OUTLINE, s);
        }
        ui.ui.text_scaled(font, x, y, scale, *color, s);
    }
    (ui.ui.anchor, ui.ui.vertical) = (anchor, vertical);
}

/// The notice's lines and their colours.
pub fn notice_lines(key: Option<&str>) -> [(String, [f32; 4]); 3] {
    [
        ("FREECAM".to_string(), TITLE),
        (leave_words(key), WHITE),
        ("Your character can still be attacked.  H hides this.".to_string(), WARN),
    ]
}

const TOP: f32 = 6.0;
const ROW_H: f32 = 15.0;
const TEXT_H: f32 = 13.0;
const BACK: [f32; 4] = [0.0, 0.0, 0.0, 0.55];
const OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
const TITLE: [f32; 4] = [1.0, 0.86, 0.35, 1.0];
const WHITE: [f32; 4] = [0.95, 0.95, 0.92, 1.0];
const WARN: [f32; 4] = [1.0, 0.55, 0.45, 1.0];

#[cfg(test)]
mod tests {
    use super::*;
    use vi::coll::EnvRay;

    /// A floor at y 0 and a wall across z = `wall` (facing -z), each a
    /// plane a sphere's sweep stops at; `walls` false: nothing at all.
    struct Room {
        wall: f32,
        walls: bool,
    }

    impl Scene<Ee> for Room {
        fn time(&self) -> i64 {
            0
        }
        fn collide_sphere(&mut self, s: &mut CollSphere<Ee>, _: &mut Filter) -> bool {
            if !self.walls {
                return false;
            }
            let (a, b, r) = (v3(&s.ray.start), v3(&s.ray.end), s.radius.0);
            let mut best: Option<(f32, Vec3)> = None;
            // how far the sphere's near side is from each plane, at the
            // start and at the end
            for (n, d0, d1) in [(Vec3::Y, a.y - r, b.y - r), (Vec3::NEG_Z, self.wall - r - a.z, self.wall - r - b.z)] {
                if d0 >= 0.0 && d1 < 0.0 {
                    let t = d0 / (d0 - d1);
                    if best.is_none_or(|(bt, _)| t < bt) {
                        best = Some((t, n));
                    }
                }
            }
            let Some((t, n)) = best else { return false };
            s.ray.hit_time = F::new(t);
            s.ray.hit_normal = vect(n);
            true
        }
        fn collide_env(&mut self, _: &mut EnvRay<Ee>) -> bool {
            false
        }
        fn env_flags(&self, _: &Vect3<Ee>) -> u32 {
            0
        }
    }

    fn eye(at: Vec3, dir: Vec3) -> Eye<Ee> {
        Eye { position: vect(at), direction: vect(dir) }
    }

    /// Frames of 1/30 s on `input` each.
    fn run<S: Scene<Ee>>(c: &mut Cam, scene: &mut S, head: Vec3, input: Input, frames: usize) -> bool {
        for _ in 0..frames {
            c.input = input;
            if !c.step(scene, head, -1, 1.0 / 30.0) {
                return false;
            }
        }
        true
    }

    /// The camera flies where it is pushed, along the look and aside, and
    /// eases in and out. The control: nothing pushed, it stays.
    #[test]
    fn the_camera_flies_where_it_is_pushed() {
        let head = Vec3::new(0.0, 1.68, 0.0);
        let mut room = Room { wall: 1000.0, walls: true };
        let mut c = Cam::start(&eye(Vec3::new(0.0, 4.0, -8.0), Vec3::Z), head, &mut room, -1);
        assert!(c.yaw.abs() < 1e-6 && c.pitch.abs() < 1e-6, "looking along +z");
        let from = c.at;
        assert!(run(&mut c, &mut room, head, Input::default(), 30));
        assert_eq!(c.at, from, "the control: nothing pushed, it stays");
        assert!(run(&mut c, &mut room, head, Input { fwd: 1.0, ..Default::default() }, 30));
        let gone = c.at.z - from.z;
        assert!(gone > 5.0 && gone < SPEED, "a second's push, eased in: {gone}");
        assert!((c.at.x - from.x).abs() < 1e-4 && (c.at.y - from.y).abs() < 1e-4, "straight along the look");
        // let go: it eases to rest
        assert!(run(&mut c, &mut room, head, Input::default(), 30));
        let rest = c.at;
        assert!(run(&mut c, &mut room, head, Input::default(), 30));
        assert!(c.at.distance(rest) < 0.05, "at rest");
        // aside: D is to the right of the look, -x here (the view's own)
        let from = c.at;
        assert!(run(&mut c, &mut room, head, Input { side: 1.0, ..Default::default() }, 15));
        assert!(c.at.x < from.x - 1.0, "{:?}", c.at);
        // Shift: a third as fast
        let mut slow = Cam::start(&eye(Vec3::new(0.0, 4.0, -8.0), Vec3::Z), head, &mut room, -1);
        let mut fast = slow;
        assert!(run(&mut slow, &mut room, head, Input { fwd: 1.0, slow: true, ..Default::default() }, 60));
        assert!(run(&mut fast, &mut room, head, Input { fwd: 1.0, ..Default::default() }, 60));
        let (s, f) = (slow.at.z + 8.0, fast.at.z + 8.0);
        assert!((s / f - SLOW).abs() < 0.01, "{s} of {f}");
    }

    /// Let go far out in the world (Freeport's street, 25344 out, where an
    /// f32 steps 0.002) at a fast frame rate, the camera comes to a full
    /// stop and stays: it does not creep on as if on ice. The control: the
    /// same at the world's middle.
    #[test]
    fn let_go_far_out_it_stops_dead() {
        for (head, fps) in [(Vec3::new(25344.5, 55.8, 15473.9), 144.0), (Vec3::new(25344.5, 55.8, 15473.9), 60.0), (Vec3::new(25344.5, 55.8, 15473.9), 240.0), (Vec3::new(0.0, 1.68, 0.0), 144.0)] {
            let mut room = Room { wall: 1.0e6, walls: false };
            let mut c = Cam::start(&eye(head + Vec3::new(0.0, 2.0, -8.0), Vec3::new(0.6, 0.0, 1.0)), head, &mut room, -1);
            let frames = |s: f32| (s * fps) as usize;
            let mut go = |c: &mut Cam, input: Input, s: f32| {
                for _ in 0..frames(s) {
                    c.input = input;
                    assert!(c.step(&mut room, head, -1, 1.0 / fps));
                }
            };
            go(&mut c, Input { fwd: 1.0, side: 0.4, ..Default::default() }, 1.0);
            go(&mut c, Input::default(), 3.0);
            let rest = c.at;
            go(&mut c, Input::default(), 5.0);
            assert_eq!(c.at, rest, "still at {fps} fps by {head}: crept {:?}", c.at - rest);
        }
    }

    /// The look: a drag right turns the view right (the heading down), a
    /// drag down looks down, the Camera Pitch Axis turns that round, and
    /// the stick looks as the drag does; the pitch stops short of straight
    /// up. W then flies up the look.
    #[test]
    fn the_look_turns_and_the_move_follows_it() {
        let head = Vec3::new(0.0, 1.68, 0.0);
        let mut room = Room { wall: 1000.0, walls: false };
        let mut c = Cam::start(&eye(Vec3::new(0.0, 4.0, -8.0), Vec3::Z), head, &mut room, -1);
        assert!(run(&mut c, &mut room, head, Input { drag: [100.0, 0.0], ..Default::default() }, 1));
        assert!((c.yaw + 0.8).abs() < 1e-5, "{}", c.yaw);
        let right = Vec3::Z.cross(Vec3::Y);
        assert!(c.dir().dot(right) > 0.5, "turned to the right: {:?}", c.dir());
        assert!(run(&mut c, &mut room, head, Input { drag: [0.0, 50.0], ..Default::default() }, 1));
        assert!((c.pitch + 0.4).abs() < 1e-5, "looked down: {}", c.pitch);
        assert!(run(&mut c, &mut room, head, Input { drag: [0.0, 50.0], inverted: true, ..Default::default() }, 1));
        assert!(c.pitch.abs() < 1e-5, "inverted, back up: {}", c.pitch);
        assert!(run(&mut c, &mut room, head, Input { look: [0.0, -1.0], ..Default::default() }, 30));
        assert!((c.pitch - TURN).abs() < 1e-3, "the stick up a second: {}", c.pitch);
        assert!(run(&mut c, &mut room, head, Input { look: [0.0, -1.0], ..Default::default() }, 30));
        assert_eq!(c.pitch, PITCH, "held short of straight up");
        let from = c.at;
        assert!(run(&mut c, &mut room, head, Input { fwd: 1.0, ..Default::default() }, 30));
        assert!(c.at.y - from.y > 4.0, "W flies up the look: {:?}", c.at - from);
    }

    /// A wall stops the camera short of it and it slides along; the floor
    /// holds it up. The control: no walls, it goes through.
    #[test]
    fn the_camera_never_goes_through_a_wall() {
        let head = Vec3::new(0.0, 1.68, 0.0);
        let start = eye(Vec3::new(0.0, 4.0, 0.0), Vec3::new(0.3, 0.0, 1.0));
        for walls in [true, false] {
            let mut room = Room { wall: 10.0, walls };
            let mut c = Cam::start(&start, head, &mut room, -1);
            assert!(run(&mut c, &mut room, head, Input { fwd: 1.0, ..Default::default() }, 90));
            if walls {
                assert!(c.at.z <= 10.0 - RADIUS + 1e-3, "held this side: {:?}", c.at);
                assert!(c.at.x > 3.0, "slid along it: {:?}", c.at);
            } else {
                assert!(c.at.z > 10.0, "the control: through it: {:?}", c.at);
            }
            // down into the floor
            c.pitch = -1.2;
            assert!(run(&mut c, &mut room, head, Input { fwd: 1.0, ..Default::default() }, 60));
            if walls {
                assert!(c.at.y >= RADIUS - 1e-3, "held over the floor: {:?}", c.at);
            } else {
                assert!(c.at.y < 0.0, "the control: under it: {:?}", c.at);
            }
        }
    }

    /// The reach: however long it is pushed, the camera stays within
    /// `REACH` of the head, sliding round it; a head moved a little pulls it
    /// in; a head moved past twice the reach (a teleport) ends it.
    #[test]
    fn the_camera_stays_within_reach() {
        let head = Vec3::new(0.0, 1.68, 0.0);
        let mut room = Room { wall: 1000.0, walls: false };
        let mut c = Cam::start(&eye(Vec3::new(0.0, 4.0, -8.0), Vec3::new(0.2, 0.3, 1.0)), head, &mut room, -1);
        assert!(run(&mut c, &mut room, head, Input { fwd: 1.0, ..Default::default() }, 30 * 20));
        let d = c.at.distance(head);
        assert!((d - REACH).abs() < 0.01, "at the edge: {d}");
        // still pushed: along the edge, never past it
        assert!(run(&mut c, &mut room, head, Input { fwd: 1.0, side: 1.0, rise: 1.0, ..Default::default() }, 30 * 5));
        assert!(c.at.distance(head) <= REACH + 1e-3);
        // the body knocked back 3: the camera comes with it
        let moved = head + Vec3::new(3.0, 0.0, 0.0);
        assert!(run(&mut c, &mut room, moved, Input::default(), 1));
        assert!(c.at.distance(moved) <= REACH + 1e-3);
        // a teleport: it ends
        let far = head + Vec3::new(500.0, 0.0, 0.0);
        assert!(!run(&mut c, &mut room, far, Input::default(), 1), "out of reach at once: the camera goes back");
    }

    /// From first person (the eye in the head) the camera begins a step
    /// back out of it; from the follow orbit where the eye is. The control:
    /// a follow camera 50 out (Camera Distance's ceiling) begins within the
    /// reach.
    #[test]
    fn the_camera_begins_where_the_view_was() {
        let head = Vec3::new(0.0, 1.68, 0.0);
        let mut room = Room { wall: 1000.0, walls: true };
        let c = Cam::start(&eye(head, Vec3::Z), head, &mut room, -1);
        assert!(c.at.distance(head) > 2.5, "out of the head: {:?}", c.at);
        assert!(c.at.z < -2.5, "behind it: {:?}", c.at);
        let at = Vec3::new(0.0, 4.0, -8.0);
        let c = Cam::start(&eye(at, Vec3::Z), head, &mut room, -1);
        assert_eq!(c.at, at, "where the follow orbit was");
        let c = Cam::start(&eye(Vec3::new(0.0, 1.68, -100.0), Vec3::Z), head, &mut room, -1);
        assert!((c.at.distance(head) - REACH).abs() < 1e-3);
    }

    #[test]
    fn the_commands_words() {
        assert_eq!(command(""), Command::Toggle);
        assert_eq!(command(" ON "), Command::On);
        assert_eq!(command("off"), Command::Off);
        assert_eq!(command("maybe"), Command::Help);
        assert!(on_line(Some("F2")).ends_with("Press F2 or type /freecam to bring the camera back."));
        assert!(on_line(None).ends_with(" Type /freecam to bring the camera back."));
        assert_eq!(notice_lines(Some("F2"))[1].0, "Press F2 or type /freecam to bring the camera back");
        assert!(notice_lines(Some("F2"))[2].0.contains("H hides this"));
    }

    /// In Freeport (the disc's TUNARIA.ESF), from the street by Banker
    /// Cordin: the camera flown straight up ends 4 to 5 bodies (1.8) over
    /// the city's walls (their tops at 75), as the owner asked; flown north
    /// into the wall, well up it, it stops at the wall (sliding a little up
    /// its leaning face) and does not come out the far side. Skips without the disc.
    #[test]
    fn over_freeports_walls() {
        let (x, z) = (25344.5f32, 15473.9f32);
        let Some(mut world) = crate::walker::tests::tunaria_round(x, z) else { return };
        let feet = crate::walker::ground(&mut world, x, z).expect("the street");
        assert!((feet - 54.1).abs() < 0.5, "the street by the bank: {feet}");
        // the north wall's top, 196 to 210 north of the bank, along it (a
        // merlon or a tower here and there higher)
        let mut tops: Vec<f32> = (-8..=8)
            .map(|k| (196..=210).filter_map(|d| crate::walker::ground(&mut world, x - 40.0 + k as f32 * 2.5, z + d as f32)).fold(f32::MIN, f32::max))
            .collect();
        tops.sort_by(f32::total_cmp);
        assert!((tops[tops.len() / 2] - 75.0).abs() < 0.5 && (tops[0] - 75.0).abs() < 0.5, "the wall's top along it: {tops:?}");
        let head = Vec3::new(x, feet + 1.68, z);
        let mut c = Cam::start(&eye(Vec3::new(x, feet + 4.0, z), Vec3::Z), head, &mut world, -1);
        assert!(run(&mut c, &mut world, head, Input { rise: 1.0, ..Default::default() }, 30 * 10));
        let over = (c.at.y - 75.0) / 1.8;
        assert!((20.0..=21.0).contains(&over), "{over} bodies over the wall ({:?})", c.at);
        // north into the wall, 14 up it, under its top
        let (wx, wz) = (x - 40.0, z + 192.0);
        let g = crate::walker::ground(&mut world, wx, wz).expect("the street by the wall");
        let head = Vec3::new(wx, g + 1.68, wz);
        let from = Vec3::new(wx, 68.0, wz);
        let mut c = Cam::start(&eye(from, Vec3::Z), head, &mut world, -1);
        assert!(run(&mut c, &mut world, head, Input { fwd: 1.0, ..Default::default() }, 30 * 10));
        // the face leans back a little, so the push slides it up the face:
        // the face where it is, still under the top
        assert!(c.at.y < 75.0, "at the face, not over the top: {:?}", c.at);
        let level = Vec3::new(from.x, c.at.y, from.z);
        let mut s = CollSphere::<Ee>::default();
        s.init(vect(level), vect(level + Vec3::Z * 50.0), F::new(RADIUS));
        assert!(world.collide_sphere(&mut s, &mut Filter::new(FilterKind::WalkCamera, -1)), "the control: the wall is in the way");
        let wall = level.z + 50.0 * s.ray.hit_time.0;
        assert!(c.at.z <= wall + 1e-2, "held this side of the wall, at {wall}: {:?}", c.at);
        assert!(c.at.z > from.z + 5.0, "flown up to it: {:?}", c.at);
    }
}
