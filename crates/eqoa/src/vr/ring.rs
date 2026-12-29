//! The spell ring: five of the game's slots round the main hand while its
//! grip is held (`vr::hands`), one bar a page. This is its shape, which slot
//! a stick picks and where it stands from the seat, all pure; what is on it
//! is `Play::ring_pages`, its picture `HudMenus::draw_ring`, and a cast is the
//! slot's own key (`Play::bar_slot_key`): one pull, one press.

use super::pointer::Board;
use glam::Vec3;

/// The slots of a page, from straight up clockwise.
pub const SLOTS: usize = 5;
const STEP: f32 = std::f32::consts::TAU / SLOTS as f32;

/// A bar's five slots from `first`, as `Play::bar_slot_key` counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub bar: usize,
    pub first: usize,
    pub title: &'static str,
}

/// The ring up: its page and the slot picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Open {
    pub page: usize,
    pub pick: Option<usize>,
}

/// How far over the stick picks.
const PUSHED: f32 = 0.6;
/// How far past a slot's edge the stick goes before the next is picked, in
/// degrees, so a thumb on the edge does not flicker between two.
const KEPT: f32 = 8.0;

/// The slot the stick (right and up) picks; `was` with the stick near its
/// middle, so a pick outlasts the push.
pub fn pick([x, y]: [f32; 2], was: Option<usize>) -> Option<usize> {
    if x.hypot(y) < PUSHED {
        return was;
    }
    let way = x.atan2(y);
    let off = |n: usize| (way - n as f32 * STEP + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    if was.is_some_and(|n| off(n).abs() < STEP / 2.0 + KEPT.to_radians()) {
        return was;
    }
    (0..SLOTS).min_by(|a, b| off(*a).abs().total_cmp(&off(*b).abs()))
}

/// The slots' middles from the ring's, and how far out all of it reaches, in
/// the HUD's frame pixels.
const RADIUS: f32 = 56.0;
pub const OUT: f32 = 90.0;

pub fn slot_at(n: usize) -> [i32; 2] {
    let (s, c) = (n as f32 * STEP).sin_cos();
    [(RADIUS * s).round() as i32, (-RADIUS * c).round() as i32]
}

/// How large it is seen against the names over heads.
pub const SCALE: f32 = 1.3;

/// How far from the head it stands, in metres, and how far off the middle of
/// the view as it opens, in degrees: a hand in the lap still has it in sight.
const NEAR: f32 = 0.45;
const FAR: f32 = 0.8;
const ASIDE: f32 = 22.0;

/// Where it opens, from the seat: at `hand`, or as near it as is well in
/// sight of `head` looking along `ahead`; with none seen, low on its side
/// (`left`, or the right). It then stays there.
pub fn place(hand: Option<Vec3>, left: bool, head: Vec3, ahead: Vec3) -> Vec3 {
    let ahead = ahead.normalize_or(Vec3::NEG_Z);
    let to = hand.unwrap_or(head + Vec3::new(if left { -0.15 } else { 0.15 }, -0.25, -0.5)) - head;
    let way = to.normalize_or(ahead);
    let off = ahead.angle_between(way);
    let most = ASIDE.to_radians();
    // (a hand right behind the head has no side: down)
    let side = (way - ahead * way.dot(ahead)).normalize_or(ahead.cross(Vec3::X).normalize_or(Vec3::Y) * -1.0);
    let way = if off > most { ahead * most.cos() + side * most.sin() } else { way };
    head + way * to.length().clamp(NEAR, FAR)
}

/// The circle of the panel's pixels the ring at `at` is seen before from
/// `head`: its middle and how far out. The headset lays the panel over the
/// world, so what of the HUD is in there would hide the ring.
pub fn covers(board: &Board, at: Vec3, head: Vec3, tangent: f32) -> Option<([f32; 2], f32)> {
    let dir = at - head;
    let far = board.centre.z - head.z;
    if dir.z > -1e-3 || far > -1e-3 {
        return None;
    }
    let p = head + dir * (far / dir.z) - board.centre;
    let across = board.pixels.0 as f32 / board.size.0;
    let middle = [(p.x / board.size.0 + 0.5) * board.pixels.0 as f32, (0.5 - p.y / board.size.1) * board.pixels.1 as f32];
    Some((middle, (dir * (far / dir.z)).length() * tangent * across))
}

/// Whether rectangle `r` (x0, y0, x1, y1) comes into the circle.
pub fn meets(r: [f32; 4], (at, out): ([f32; 2], f32)) -> bool {
    let near = [at[0].clamp(r[0], r[2].max(r[0])), at[1].clamp(r[1], r[3].max(r[1]))];
    (near[0] - at[0]).hypot(near[1] - at[1]) < out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stick toward slot `n`, `off` degrees clockwise of it.
    fn toward(n: usize, off: f32) -> [f32; 2] {
        let a = n as f32 * STEP + off.to_radians();
        [a.sin(), a.cos()]
    }

    #[test]
    fn a_push_picks_the_slot_that_way() {
        for n in 0..SLOTS {
            for off in [-30.0, 0.0, 30.0] {
                assert_eq!(pick(toward(n, off), None), Some(n), "{n} {off}");
            }
            // where it is drawn is where it is picked (y down on the ring)
            let [x, y] = slot_at(n);
            assert_eq!(pick([x as f32 / RADIUS, -y as f32 / RADIUS], None), Some(n));
        }
        assert_eq!(pick([0.0, 1.0], None), Some(0), "up is the first");
        assert_eq!(pick([1.0, 0.0], None), Some(1), "clockwise");
    }

    #[test]
    fn a_pick_outlasts_the_push_and_does_not_flicker() {
        assert_eq!(pick([0.0, 0.0], Some(3)), Some(3));
        assert_eq!(pick([0.3, 0.3], None), None);
        assert_eq!(pick(toward(0, 40.0), Some(0)), Some(0), "just past the edge");
        assert_eq!(pick(toward(0, 40.0), None), Some(1), "the control");
        assert_eq!(pick(toward(0, 50.0), Some(0)), Some(1));
    }

    #[test]
    fn it_opens_at_the_hand_or_near_it_in_sight() {
        let head = Vec3::new(0.0, 0.1, 0.0);
        let held_up = head + Vec3::new(0.1, -0.1, -0.5);
        assert!(place(Some(held_up), false, head, Vec3::NEG_Z).distance(held_up) < 1e-4);
        for hand in [Some(Vec3::new(0.2, -0.5, -0.2)), Some(Vec3::new(0.3, -0.4, 0.4)), Some(head), None] {
            let at = place(hand, false, head, Vec3::NEG_Z) - head;
            assert!(at.angle_between(Vec3::NEG_Z).to_degrees() < ASIDE + 0.1, "{hand:?} {at}");
            assert!((NEAR - 1e-3..=FAR + 1e-3).contains(&at.length()), "{hand:?} {at}");
        }
        let lap = place(Some(Vec3::new(0.2, -0.5, -0.2)), false, head, Vec3::NEG_Z) - head;
        assert!(lap.x > 0.0 && lap.y < 0.0, "toward the hand: {lap}");
        assert!(place(None, true, head, Vec3::NEG_Z).x < 0.0 && place(None, false, head, Vec3::NEG_Z).x > 0.0, "on its side");
        // turned round, it is before the face
        assert!(place(Some(Vec3::new(0.2, -0.5, -0.2)), false, head, Vec3::Z).z > 0.3);
    }

    #[test]
    fn it_covers_the_panel_where_it_is_seen() {
        let b = Board { centre: Vec3::new(0.0, 0.0, -2.0), size: (2.0, 1.5), pixels: (1000, 750) };
        let (at, out) = covers(&b, Vec3::new(0.0, 0.0, -0.5), Vec3::ZERO, 0.1).unwrap();
        assert!((at[0] - 500.0).abs() < 0.01 && (at[1] - 375.0).abs() < 0.01 && (out - 100.0).abs() < 0.01, "{at:?} {out}");
        let (at, _) = covers(&b, Vec3::new(0.125, -0.125, -0.5), Vec3::ZERO, 0.1).unwrap();
        assert!((at[0] - 750.0).abs() < 0.01 && (at[1] - 625.0).abs() < 0.01, "right and down: {at:?}");
        assert_eq!(covers(&b, Vec3::Z, Vec3::ZERO, 0.1), None, "behind");
        let c = ([100.0, 100.0], 20.0);
        assert!(meets([0.0, 90.0, 85.0, 95.0], c) && meets([0.0, 0.0, 500.0, 500.0], c) && !meets([0.0, 0.0, 79.0, 500.0], c));
    }
}
