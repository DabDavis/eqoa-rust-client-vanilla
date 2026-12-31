//! A craps table as this client draws it (go-eqoa-server's own; jibrish,
//! 2026-12-31: "I need a craps table with animations"; `net::craps` has the
//! message, the server's `handlers/crapsshow.go` sends it).
//!
//! The table itself is the server's shapes (`decorlights::presents`), which a
//! client from before this draws too. What is drawn here, in the table's own
//! frame, so that it goes wherever a GM puts the table:
//!
//! - **the print** on the felt ([`felt`]): the boxes of the bets, made once;
//! - **the dice** ([`die_at`]): out of the shooter's hand, onto the felt, off
//!   the far wall and to rest with the faces the server rolled uppermost. The
//!   whole tumble is a function of the roll, its seed and the time since, so
//!   every player near sees the same one; it is run backwards from where the
//!   dice lie, so they need no nudge to come out right;
//! - **the chips** ([`chips`]): the stake to its box, then paid or taken;
//! - **the puck** ([`puck`]): ON at the point's number, OFF by the dealer.
//!
//! The server has settled a roll before it tells of it: nothing here decides
//! or sends anything.

use crate::decorlights::Holder;
use glam::{Mat3, Vec3};
use net::craps::{Craps, Roll, Table};
use render::billboard::Strips;
use std::cell::RefCell;
use web_time::Instant;

/// How far off the table's play is drawn.
const REACH: f32 = 60.0;
/// The print's texture: an id no file of the disc holds.
const FELT: i32 = 0x7EE7_0001;
/// Half a die's side.
const HALF: f32 = 0.075;
/// How long the dice lie after a roll, and a bet that waits on its point.
const LIE: f32 = 45.0;
const WAIT: f32 = 240.0;
/// The most shooters' dice on a table at once.
const MOST: usize = 5;
/// How long a chip takes from one place to another.
const SLIDE: f32 = 0.55;

/// The dice's colours and their pips', a shooter each: the first is the only one's.
const COLORS: [[[f32; 3]; 2]; MOST] = [
    [[0.80, 0.06, 0.08], [0.97, 0.95, 0.92]],
    [[0.10, 0.28, 0.75], [0.97, 0.95, 0.92]],
    [[0.93, 0.90, 0.82], [0.10, 0.09, 0.09]],
    [[0.08, 0.50, 0.24], [0.97, 0.95, 0.92]],
    [[0.45, 0.16, 0.60], [0.97, 0.95, 0.92]],
];

struct Throw {
    roll: Roll,
    at: Instant,
    color: usize,
}

#[derive(Default)]
struct Stage {
    tables: Vec<Table>,
    throws: Vec<Throw>,
}

thread_local! {
    static STAGE: RefCell<Stage> = RefCell::default();
}

/// What the server said.
pub fn take(c: Craps) {
    STAGE.with_borrow_mut(|s| s.take(c, Instant::now()));
}

/// Whether there is a table to draw anything on.
pub fn any() -> bool {
    STAGE.with_borrow(|s| !s.tables.is_empty())
}

/// This frame's print, dice, chips and pucks on the tables among `holders`,
/// lit as the ground is (`decorlights::light_cords`).
pub fn draw(holders: &[Holder], world: i64, eye: [f32; 3]) -> Vec<Strips> {
    STAGE.with_borrow_mut(|s| {
        let now = Instant::now();
        s.throws.retain(|t| (now - t.at).as_secs_f32() < if t.roll.over { LIE } else { WAIT });
        s.draw(holders, world, Vec3::from(eye), now)
    })
}

impl Stage {
    fn take(&mut self, c: Craps, now: Instant) {
        match c {
            Craps::Tables(t) => {
                if t.is_empty() {
                    self.throws.clear();
                } else {
                    print_felt();
                }
                self.tables = t;
            }
            Craps::Roll(roll) => {
                let same = |t: &Throw| t.roll.shooter == roll.shooter && t.roll.table == roll.table;
                let kept = self.throws.iter().find(|t| same(t)).map(|t| t.color);
                self.throws.retain(|t| !same(t));
                let here = |t: &&Throw| t.roll.table == roll.table;
                if self.throws.iter().filter(here).count() >= MOST {
                    if let Some(i) = self.throws.iter().position(|t| t.roll.table == roll.table) {
                        self.throws.remove(i);
                    }
                }
                let color = kept.unwrap_or_else(|| (0..MOST).find(|c| !self.throws.iter().filter(here).any(|t| t.color == *c)).unwrap_or(0));
                self.throws.push(Throw { roll, at: now, color });
            }
        }
    }

    fn draw(&self, holders: &[Holder], world: i64, eye: Vec3, now: Instant) -> Vec<Strips> {
        let mut out = Vec::new();
        for t in &self.tables {
            let key = net::npctint::key(&t.name);
            for h in holders.iter().filter(|h| net::npctint::key(h.name) == key) {
                if (Vec3::from(h.at) - eye).length() > REACH {
                    continue;
                }
                let f = Frame::of(h);
                let mut solid = Paint::new(f);
                let mut dark = Paint::new(f);
                out.push(print(t, f));
                // a roll at this one of the tables of the name: the nearest to its shooter
                let mine = |r: &Roll| {
                    r.world as i64 == world
                        && net::npctint::key(&r.table) == key
                        && holders.iter().filter(|o| net::npctint::key(o.name) == key).all(|o| flat(o.at, r.from) >= flat(h.at, r.from) - 1e-3)
                };
                let mut on = false;
                let mut live = false;
                for w in self.throws.iter().filter(|w| mine(&w.roll)) {
                    let age = (now - w.at).as_secs_f32();
                    let r = &w.roll;
                    if age < LIE {
                        live = true;
                        for i in 0..2 {
                            let (c, m) = die_at(t, r, f.back(Vec3::from(r.from)), i, age);
                            die(&mut solid, &mut dark, t.felt, c, m, COLORS[w.color % MOST]);
                        }
                    }
                    chips(&mut solid, t, r, f.back(Vec3::from(r.from)), w.color, age);
                    on |= puck(&mut solid, t, r, age);
                }
                if !on {
                    disc(&mut solid, Vec3::new(t.wide * 0.5 - 0.2, t.felt, number_z(t)), 0.0, "OFF");
                }
                if !live {
                    // the dice wait before the dealer
                    for (x, d, y) in [(-0.13, 5, 0.35), (0.12, 2, -0.5)] {
                        die(&mut solid, &mut dark, t.felt, Vec3::new(x, t.felt + HALF, -t.long * 0.5 + 0.48), Mat3::from_rotation_y(y) * up(d), COLORS[0]);
                    }
                }
                dark.strips.blend = 3;
                dark.strips.zwrite = false;
                out.extend([dark.strips, solid.strips].into_iter().filter(|s| !s.strips.is_empty()));
            }
        }
        out
    }
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// The table's own frame: +z its shooter's end, x to the right of one who
/// stands there and looks along it.
#[derive(Clone, Copy)]
struct Frame {
    at: Vec3,
    turn: Mat3,
    scale: f32,
}

impl Frame {
    fn of(h: &Holder) -> Frame {
        Frame { at: Vec3::from(h.at), turn: Mat3::from_rotation_y(h.heading), scale: h.scale.max(0.01) }
    }

    fn out(&self, p: Vec3) -> Vec3 {
        self.at + self.turn * p * self.scale
    }

    fn back(&self, p: Vec3) -> Vec3 {
        self.turn.transpose() * (p - self.at) / self.scale
    }
}

/// Coloured faces in a table's frame.
struct Paint {
    f: Frame,
    strips: Strips,
}

impl Paint {
    fn new(f: Frame) -> Paint {
        Paint { f, strips: Strips { texture: 0, blend: 0, ztest: true, zwrite: true, color: [1.0; 4], strips: Vec::new(), colors: Vec::new() } }
    }

    /// A face whose corners go round it (convex).
    fn face(&mut self, round: &[Vec3], c: [f32; 4]) {
        // a strip zigzags between the two ends: 0 1 n-1 2 n-2 ...
        let n = round.len();
        let mut order = vec![0];
        let (mut a, mut b) = (1, n - 1);
        while a <= b {
            order.push(a);
            if a != b {
                order.push(b);
            }
            a += 1;
            b -= 1;
        }
        self.strips.strips.push(order.iter().map(|&i| ([0.0, 0.0], self.f.out(round[i]).to_array())).collect());
        self.strips.colors.push(vec![c; n]);
    }

    /// A face lit by which way it looks: `n` in the table's frame.
    fn lit(&mut self, round: &[Vec3], n: Vec3, c: [f32; 3]) {
        let sun = Vec3::new(0.35, 0.85, 0.40).normalize();
        let k = 0.58 + 0.46 * n.normalize_or_zero().dot(sun).max(0.0);
        self.face(round, [(c[0] * k).min(1.0), (c[1] * k).min(1.0), (c[2] * k).min(1.0), 1.0]);
    }
}

// ---- the dice -----------------------------------------------------------------

/// The way each face of a die looks, 1 to 6: opposite faces make seven.
const FACES: [Vec3; 6] = [Vec3::Y, Vec3::Z, Vec3::X, Vec3::NEG_X, Vec3::NEG_Z, Vec3::NEG_Y];

/// A die turned so that `d` is uppermost.
fn up(d: u8) -> Mat3 {
    let n = FACES[(d.clamp(1, 6) - 1) as usize];
    if n == Vec3::Y {
        Mat3::IDENTITY
    } else if n == Vec3::NEG_Y {
        Mat3::from_rotation_x(std::f32::consts::PI)
    } else {
        Mat3::from_quat(glam::Quat::from_rotation_arc(n, Vec3::Y))
    }
}

/// An even number in 0..1 off a roll's seed.
fn chance(seed: u32, n: u32) -> f32 {
    let mut x = seed ^ n.wrapping_mul(0x9E37_79B9);
    x = (x ^ (x >> 16)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    ((x ^ (x >> 16)) >> 8) as f32 / (1u32 << 24) as f32
}

/// When the dice lie still, seconds after the press: a little before the roll
/// is told.
fn still(r: &Roll) -> f32 {
    (r.ms as f32 / 1000.0 - 0.25).clamp(0.8, 6.0)
}

/// Where a roll's two dice come to rest on the felt.
fn rests(t: &Table, r: &Roll) -> [Vec3; 2] {
    let (w, l) = (t.wide * 0.5 - 0.22, t.long * 0.5);
    let c = |n| chance(r.seed, n);
    // clear of the dealer's rack and of the rail before the shooter
    let a = Vec3::new((c(1) * 2.0 - 1.0) * w * 0.8, 0.0, -l + 0.75 + c(2) * (2.0 * l - 1.45));
    let far = 0.27 + c(4) * 0.22;
    // the first way from it that is on the bed: one toward the middle always is
    let free = |b: &Vec3| b.x.abs() <= w && b.z >= -l + 0.6 && b.z <= l - 0.35;
    let b = (0..8)
        .map(|k| c(3) * std::f32::consts::TAU + k as f32 * std::f32::consts::FRAC_PI_4)
        .map(|turn| a + Vec3::new(turn.sin(), 0.0, turn.cos()) * far)
        .find(free)
        .unwrap_or(a - Vec3::X * far * a.x.signum());
    [a, b]
}

/// Die `i` of roll `r` thrown by a shooter who stands at `from` (all in the
/// table's frame), `age` seconds after: its middle and how it is turned.
fn die_at(t: &Table, r: &Roll, from: Vec3, i: usize, age: f32) -> (Vec3, Mat3) {
    let c = |n: u32| chance(r.seed, 16 * (i as u32 + 1) + n);
    let rest = rests(t, r)[i];
    let end = still(r);
    let p = (age / end).clamp(0.0, 1.0);
    let (w, l) = (t.wide * 0.5 - 0.13, t.long * 0.5 - 0.13);

    // from the hand, over the rail, toward the far side
    let mut way = Vec3::new(-from.x, 0.0, -from.z).normalize_or_zero();
    if way == Vec3::ZERO {
        way = Vec3::NEG_Z;
    }
    let side = Vec3::new(-way.z, 0.0, way.x);
    let hand = Vec3::new(from.x, 0.0, from.z) + way * 0.45 + side * (i as f32 - 0.5) * 0.16;
    // where that way meets the wall across the table
    let aim = Vec3::new(from.x.clamp(-w, w), 0.0, from.z.clamp(-l, l));
    let out = |o: f32, d: f32, m: f32| if d > 1e-4 { (m - o) / d } else if d < -1e-4 { (-m - o) / d } else { f32::INFINITY };
    let far = out(aim.x, way.x, w).min(out(aim.z, way.z, l)).max(0.0);
    let slip = side * ((c(1) - 0.5) * 0.7 + (i as f32 - 0.5) * 0.3);
    let hold = |v: Vec3| Vec3::new(v.x.clamp(-w, w), 0.0, v.z.clamp(-l, l));
    let wall = hold(aim + way * far + slip);
    let land = hold(aim + way * far * (0.45 + 0.2 * c(2)) + slip * 0.4);

    // the hops: until when (of the whole), to where, how high between
    let near = wall.lerp(rest, 0.55 + 0.15 * c(3));
    let legs = [(0.20, land, 0.42), (0.38, wall, 0.30), (0.60, near, 0.20 + 0.06 * c(4)), (0.77, near.lerp(rest, 0.7), 0.07), (1.0, rest, 0.0)];
    let (mut a, mut start) = (hand, 0.0);
    let mut at = rest;
    let mut hop = 0.0;
    for (n, &(until, b, high)) in legs.iter().enumerate() {
        if p <= until {
            let q = (p - start) / (until - start);
            // the last leg is a roll that dies away
            let k = if n == legs.len() - 1 { 1.0 - (1.0 - q) * (1.0 - q) } else { q };
            at = a.lerp(b, k);
            hop = 4.0 * high * q * (1.0 - q);
            if n == 0 {
                hop += (1.0 - q) * (from.y + 1.05 - t.felt).clamp(0.1, 1.6);
            }
            if n == 1 {
                hop += 0.10 * q; // it meets the wall over the felt
            }
            if n == 2 {
                hop += 0.10 * (1.0 - q);
            }
            break;
        }
        (a, start) = (b, until);
    }

    // turned back from how it lies: end over end, the last quarter turn as it
    // stops; a spin and a tilt only while it flies
    let left = 1.0 - p;
    let flips = 3.0 + (c(5) * 2.0).floor();
    let quarter = std::f32::consts::FRAC_PI_2;
    let over = if p > 0.77 {
        let q = left / 0.23;
        quarter * q * q * (3.0 - 2.0 * q)
    } else {
        quarter + (0.77 - p) / 0.77 * (0.35 + 0.65 * (0.77 - p) / 0.77) * flips * std::f32::consts::TAU
    };
    let air = (1.0 - p / 0.72).max(0.0);
    let sign = if c(6) < 0.5 { 1.0 } else { -1.0 };
    let lie = Mat3::from_rotation_y(c(7) * std::f32::consts::TAU);
    let m = lie * Mat3::from_rotation_y(sign * 5.0 * air * air) * Mat3::from_rotation_z(-sign * 6.0 * air * air) * Mat3::from_rotation_x(over) * up(r.dice[i]);
    // on its lowest corner, never in the felt
    let foot = HALF * (m.x_axis.y.abs() + m.y_axis.y.abs() + m.z_axis.y.abs());
    (Vec3::new(at.x, t.felt + foot + hop, at.z), m)
}

/// Where a face's pips are, of half its side.
fn pips(d: usize) -> &'static [[f32; 2]] {
    const P: f32 = 0.5;
    match d {
        1 => &[[0.0, 0.0]],
        2 => &[[-P, -P], [P, P]],
        3 => &[[-P, -P], [0.0, 0.0], [P, P]],
        4 => &[[-P, -P], [P, P], [-P, P], [P, -P]],
        5 => &[[-P, -P], [P, P], [-P, P], [P, -P], [0.0, 0.0]],
        _ => &[[-P, -P], [P, P], [-P, P], [P, -P], [-P, 0.0], [P, 0.0]],
    }
}

/// A die: its faces, its edges and corners cut, its pips, and its shadow on
/// the felt.
fn die(p: &mut Paint, dark: &mut Paint, felt: f32, at: Vec3, m: Mat3, [body, pip]: [[f32; 3]; 2]) {
    let h = HALF;
    let c = HALF * 0.80; // where a face ends and its cut edge begins
    let edge = body.map(|v| (v * 1.12 + 0.03).min(1.0));
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    for (d, n) in FACES.iter().enumerate() {
        let u = if n.y.abs() > 0.5 { Vec3::X } else { Vec3::Y };
        let v = n.cross(u);
        let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b): (f32, f32)| at + m * (*n * h + (u * a + v * b) * c));
        p.lit(&q, m * *n, body);
        for o in pips(d + 1) {
            let mid = *n * (h + 0.0012) + (u * o[0] + v * o[1]) * h;
            let r = if d == 0 { 0.235 } else { 0.185 } * h;
            let ring: Vec<Vec3> = (0..10).map(|k| (k as f32 / 10.0 * std::f32::consts::TAU).sin_cos()).map(|(s, k)| at + m * (mid + (u * k + v * s) * r)).collect();
            p.lit(&ring, m * *n, pip);
        }
    }
    for (i, a) in axes.iter().enumerate() {
        let (b, along) = (axes[(i + 1) % 3], axes[(i + 2) % 3]);
        for (s, t) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let (x, y) = (*a * s, b * t);
            p.lit(&[x * h + y * c - along * c, x * c + y * h - along * c, x * c + y * h + along * c, x * h + y * c + along * c].map(|v| at + m * v), m * (x + y), edge);
        }
    }
    for k in 0..8 {
        let s = Vec3::new(if k & 1 == 0 { 1.0 } else { -1.0 }, if k & 2 == 0 { 1.0 } else { -1.0 }, if k & 4 == 0 { 1.0 } else { -1.0 });
        p.lit(&[Vec3::new(s.x * h, s.y * c, s.z * c), Vec3::new(s.x * c, s.y * h, s.z * c), Vec3::new(s.x * c, s.y * c, s.z * h)].map(|v| at + m * v), m * s, edge);
    }
    let high = (at.y - felt - HALF).max(0.0);
    let (wide, deep) = (HALF * (1.25 + high * 1.6), 0.42 / (1.0 + high * 5.0));
    let ring: Vec<Vec3> = (0..12).map(|k| (k as f32 / 12.0 * std::f32::consts::TAU).sin_cos()).map(|(s, k)| Vec3::new(at.x + 0.02 + k * wide, felt + 0.007, at.z + 0.02 + s * wide)).collect();
    dark.face(&ring, [0.0, 0.0, 0.0, deep]);
}

// ---- the chips and the puck -----------------------------------------------------

/// The chips' colours, by what one is worth.
const WORTH: [(u32, [f32; 3]); 5] = [(1000, [0.95, 0.75, 0.20]), (250, [0.12, 0.12, 0.14]), (100, [0.14, 0.34, 0.66]), (50, [0.72, 0.13, 0.17]), (10, [0.92, 0.90, 0.83])];
const CHIP: f32 = 0.052;
const THICK: f32 = 0.017;

/// A stake as chips, the greatest lowest, ten at most.
fn stack(mut n: u32) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    for (worth, c) in WORTH {
        while n >= worth && out.len() < 10 {
            out.push(c);
            n -= worth;
        }
    }
    if out.is_empty() {
        out.push(WORTH[4].1);
    }
    out
}

fn pile(p: &mut Paint, at: Vec3, chips: &[[f32; 3]]) {
    const N: usize = 14;
    for (i, c) in chips.iter().enumerate() {
        let lean = Vec3::new((i as f32 * 2.4).sin(), 0.0, (i as f32 * 1.7).cos()) * 0.004;
        let low = at + lean + Vec3::Y * (i as f32 * THICK);
        let ring = |y: f32, r: f32| -> Vec<Vec3> { (0..N).map(|k| ((k as f32 + i as f32 * 0.4) / N as f32 * std::f32::consts::TAU).sin_cos()).map(|(s, k)| low + Vec3::new(k * r, y, s * r)).collect() };
        let (a, b) = (ring(0.001, CHIP), ring(THICK, CHIP));
        for k in 0..N {
            let j = (k + 1) % N;
            // the edge's light spots
            let col = if k % 4 == 0 { [0.93, 0.92, 0.88] } else { *c };
            p.lit(&[a[k], a[j], b[j], b[k]], b[k] + b[j] - low * 2.0 - Vec3::Y * (2.0 * THICK), col);
        }
        if i + 1 == chips.len() {
            p.lit(&b, Vec3::Y, *c);
            p.lit(&ring(THICK + 0.0012, CHIP * 0.62), Vec3::Y, [0.93, 0.92, 0.88]);
            p.lit(&ring(THICK + 0.0024, CHIP * 0.50), Vec3::Y, *c);
        }
    }
}

fn ease(q: f32) -> f32 {
    let q = q.clamp(0.0, 1.0);
    q * q * (3.0 - 2.0 * q)
}

/// A roll's stake: from the shooter's rail to its box as he throws, and when
/// the dice lie, paid from the rack and back to him, or taken to it.
fn chips(p: &mut Paint, t: &Table, r: &Roll, from: Vec3, slot: usize, age: f32) {
    let shift = Vec3::new(slot as f32 * 0.12 - 0.02, 0.0, 0.0);
    let spot = bet_at(t, r.bet) + shift;
    let mine = Vec3::new(from.x.clamp(-t.wide * 0.5 + 0.12, t.wide * 0.5 - 0.12), t.felt, from.z.clamp(-t.long * 0.5 + 0.12, t.long * 0.5 - 0.12));
    let rack = Vec3::new(0.25, t.felt + 0.04, -t.long * 0.5 + 0.2);
    let bet = stack(r.stake);
    let told = age - still(r) - 0.35;
    let go = |a: Vec3, b: Vec3, q: f32| a.lerp(b, ease(q)) + Vec3::Y * (0.10 * (ease(q) * std::f32::consts::PI).sin());
    if told < 0.0 || !r.over {
        let at = if r.before == 0 { go(mine, spot, age / SLIDE) } else { spot };
        pile(p, at, &bet);
    } else if r.pays == 0 {
        if told < SLIDE {
            pile(p, go(spot, rack, told / SLIDE), &bet);
        }
    } else {
        let won = stack(r.pays.saturating_sub(r.stake));
        let beside = spot - Vec3::X * 0.12;
        let paid = if r.pays > r.stake { SLIDE } else { 0.0 };
        if told < paid + 0.5 {
            pile(p, spot, &bet);
            if r.pays > r.stake {
                pile(p, go(rack, beside, told / SLIDE), &won);
            }
        } else if told < paid + 0.5 + SLIDE + 1.5 {
            let q = (told - paid - 0.5) / SLIDE;
            pile(p, go(spot, mine, q), &bet);
            if r.pays > r.stake {
                pile(p, go(beside, mine - Vec3::X * 0.12, q), &won);
            }
        }
    }
}

/// The puck of a roll whose bet waits: ON at its number, from OFF's place as
/// the point is made. False when it has none.
fn puck(p: &mut Paint, t: &Table, r: &Roll, age: f32) -> bool {
    let told = age - still(r) - 0.2;
    let point = if told < 0.0 { r.before } else { r.after };
    let Some(x) = number_x(t, point) else { return false };
    let to = Vec3::new(x, t.felt, number_z(t) - 0.09);
    let off = Vec3::new(t.wide * 0.5 - 0.2, t.felt, number_z(t));
    let at = if r.before == 0 { off.lerp(to, ease(told / SLIDE)) } else { to };
    disc(p, at, (told.max(0.0) / SLIDE).min(1.0), "ON");
    true
}

fn disc(p: &mut Paint, at: Vec3, _turned: f32, word: &str) {
    let (body, ink) = if word == "ON" { ([0.95, 0.94, 0.90], [0.05, 0.05, 0.06]) } else { ([0.07, 0.07, 0.08], [0.92, 0.91, 0.87]) };
    let ring = |y: f32, r: f32| -> Vec<Vec3> { (0..18).map(|k| (k as f32 / 18.0 * std::f32::consts::TAU).sin_cos()).map(|(s, k)| at + Vec3::new(k * r, y, s * r)).collect() };
    let (a, b) = (ring(0.004, 0.088), ring(0.03, 0.088));
    for k in 0..18 {
        let j = (k + 1) % 18;
        p.lit(&[a[k], a[j], b[j], b[k]], b[k] - at - Vec3::Y * 0.03, body);
    }
    p.lit(&b, Vec3::Y, body);
    p.lit(&ring(0.0312, 0.078), Vec3::Y, ink);
    p.lit(&ring(0.0324, 0.070), Vec3::Y, body);
    // the word, its strokes laid on it
    let size = 0.052;
    let long = width(word) * size;
    for s in strokes(word) {
        for w in s.windows(2) {
            let [a, b] = [w[0], w[1]].map(|q| at + Vec3::new(q[0] * size - long * 0.5, 0.0336, (q[1] - 0.5) * size * 1.25));
            let side = (b - a).cross(Vec3::Y).normalize_or_zero() * 0.0065;
            let on = (b - a).normalize_or_zero() * 0.0045;
            p.lit(&[a - on - side, b + on - side, b + on + side, a - on + side], Vec3::Y, ink);
        }
    }
}

// ---- the felt -------------------------------------------------------------------

/// The numbers a point may be, from the left.
const NUMBERS: [(u8, &str); 6] = [(4, "4"), (5, "5"), (6, "SIX"), (8, "8"), (9, "NINE"), (10, "10")];
/// The print's lines along the table, of its half length from the middle,
/// the dealer's end first.
const PROPS: [f32; 2] = [-0.60, -0.17];
const POINTS: [f32; 2] = [-0.14, 0.14];
const FIELD: [f32; 2] = [0.17, 0.36];
const DONT: [f32; 2] = [0.39, 0.54];
const PASS: [f32; 2] = [0.57, 0.77];

fn number_x(t: &Table, n: u8) -> Option<f32> {
    let i = NUMBERS.iter().position(|(k, _)| *k == n)?;
    Some((-0.92 + (i as f32 + 0.5) * 1.84 / 6.0) * t.wide * 0.5)
}

fn number_z(t: &Table) -> f32 {
    (POINTS[0] + POINTS[1]) * 0.5 * t.long * 0.5
}

/// The boxes of the bets on one roll, of the table's halves: which bet, x from
/// and to, z from and to, what is printed.
const BOXES: [(u8, [f32; 4], &str, &str); 5] = [
    (6, [-0.92, 0.0, PROPS[0], -0.46], "2", "30 TO 1"),
    (7, [0.0, 0.92, PROPS[0], -0.46], "12", "30 TO 1"),
    (4, [-0.92, 0.0, -0.46, -0.32], "ANY CRAPS", "7 TO 1"),
    (5, [0.0, 0.92, -0.46, -0.32], "ELEVEN", "15 TO 1"),
    (3, [-0.92, 0.92, -0.32, PROPS[1]], "ANY SEVEN", "4 TO 1"),
];

/// Where a bet's chips lie.
fn bet_at(t: &Table, bet: u8) -> Vec3 {
    let (x, z) = match bet {
        0 => (0.45, (PASS[0] + PASS[1]) * 0.5),
        1 => (0.45, (DONT[0] + DONT[1]) * 0.5),
        2 => (0.45, FIELD[0] + 0.06),
        _ => BOXES.iter().find(|b| b.0 == bet).map_or((0.0, 0.0), |b| (b.1[1] - 0.24, (b.1[2] + b.1[3]) * 0.5)),
    };
    Vec3::new(x * t.wide * 0.5, t.felt, z * t.long * 0.5)
}

const FELT_W: usize = 512;
const FELT_H: usize = 1024;

/// The print laid on the felt.
fn print(t: &Table, f: Frame) -> Strips {
    let (w, l, y) = (t.wide * 0.5 - 0.014, t.long * 0.5 - 0.014, t.felt + 0.005);
    let v = |u: f32, k: f32, x: f32, z: f32| ([u, k], f.out(Vec3::new(x, y, z)).to_array());
    Strips { texture: FELT, blend: 0, ztest: true, zwrite: true, color: [1.0; 4], strips: vec![vec![v(0.0, 0.0, -w, -l), v(0.0, 1.0, -w, l), v(1.0, 0.0, w, -l), v(1.0, 1.0, w, l)]], colors: Vec::new() }
}

fn print_felt() {
    if render::decor_texture(FELT).is_none() {
        render::set_decor_texture(FELT, felt());
    }
}

/// The print's picture, whole and halved down.
fn felt() -> Vec<esf::Image> {
    let mut ink = Ink::new();
    const LINE: [f32; 3] = [0.90, 0.88, 0.78];
    const RED: [f32; 3] = [0.86, 0.16, 0.14];
    const GOLD: [f32; 3] = [0.95, 0.78, 0.30];
    let boxed = |ink: &mut Ink, [x0, x1, z0, z1]: [f32; 4]| {
        for (a, b) in [([x0, z0], [x1, z0]), ([x1, z0], [x1, z1]), ([x1, z1], [x0, z1]), ([x0, z1], [x0, z0])] {
            ink.line(Ink::at(a), Ink::at(b), 1.7, LINE);
        }
    };
    ink.frame(LINE);
    for (_, b, name, odds) in BOXES {
        boxed(&mut ink, b);
        let (x, z) = ((b[0] + b[1]) * 0.5, (b[2] + b[3]) * 0.5);
        if name.len() <= 2 {
            ink.words(name, [x - 0.20, z], 38.0, 3.6, RED);
            ink.words(odds, [x + 0.16, z], 15.0, 1.7, LINE);
        } else {
            ink.words(name, [x, z - 0.027], 21.0, 2.4, RED);
            ink.words(odds, [x, z + 0.034], 14.0, 1.6, LINE);
        }
    }
    for (i, (_, name)) in NUMBERS.iter().enumerate() {
        let x = -0.92 + i as f32 * 1.84 / 6.0;
        boxed(&mut ink, [x, x + 1.84 / 6.0, POINTS[0], POINTS[1]]);
        let size = if name.len() > 2 { 23.0 } else { 40.0 };
        ink.words(name, [x + 0.92 / 6.0, 0.045], size, size * 0.095 + 0.4, GOLD);
    }
    boxed(&mut ink, [-0.92, 0.92, FIELD[0], FIELD[1]]);
    ink.words("FIELD", [-0.12, FIELD[0] + 0.062], 30.0, 3.2, GOLD);
    ink.words("2  3  4  9  10  11  12", [0.0, FIELD[1] - 0.050], 21.0, 2.2, LINE);
    for x in [-0.60, 0.585] {
        ink.ring(Ink::at([x, FIELD[1] - 0.050]), 19.0, 1.8, RED);
    }
    boxed(&mut ink, [-0.92, 0.92, DONT[0], DONT[1]]);
    ink.words("DON'T PASS", [-0.16, (DONT[0] + DONT[1]) * 0.5 - 0.012], 28.0, 2.9, RED);
    ink.words("BAR 12", [-0.16, DONT[1] - 0.026], 11.0, 1.3, LINE);
    boxed(&mut ink, [-0.92, 0.92, PASS[0], PASS[1]]);
    ink.words("PASS LINE", [-0.16, (PASS[0] + PASS[1]) * 0.5], 44.0, 4.6, LINE);
    ink.words("MUNIEL'S TEA GARDEN", [0.0, 0.875], 18.0, 1.9, GOLD);
    ink.levels()
}

/// The print as it is drawn: a green cloth and what is inked on it.
struct Ink {
    rgb: Vec<[f32; 3]>,
}

impl Ink {
    fn new() -> Ink {
        // the cloth's nap, a little lighter and darker from thread to thread
        let rgb = (0..FELT_W * FELT_H).map(|i| {
            let k = 0.94 + 0.12 * chance(i as u32, 7);
            [0.065 * k, 0.40 * k, 0.22 * k]
        });
        Ink { rgb: rgb.collect() }
    }

    /// A place on the table, of its halves, on the picture.
    fn at([x, z]: [f32; 2]) -> [f32; 2] {
        [(x + 1.0) * 0.5 * FELT_W as f32, (z + 1.0) * 0.5 * FELT_H as f32]
    }

    fn put(&mut self, x: i32, y: i32, c: [f32; 3], a: f32) {
        if a <= 0.0 || x < 0 || y < 0 || x as usize >= FELT_W || y as usize >= FELT_H {
            return;
        }
        let p = &mut self.rgb[y as usize * FELT_W + x as usize];
        for i in 0..3 {
            p[i] += (c[i] - p[i]) * a.min(1.0) * 0.93;
        }
    }

    /// A stroke with round ends, `r` pixels to each side of it.
    fn line(&mut self, a: [f32; 2], b: [f32; 2], r: f32, c: [f32; 3]) {
        let (x0, x1) = (a[0].min(b[0]) - r - 1.0, a[0].max(b[0]) + r + 1.0);
        let (y0, y1) = (a[1].min(b[1]) - r - 1.0, a[1].max(b[1]) + r + 1.0);
        let d = [b[0] - a[0], b[1] - a[1]];
        let n = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
        for y in y0.floor() as i32..=y1.ceil() as i32 {
            for x in x0.floor() as i32..=x1.ceil() as i32 {
                let p = [x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]];
                let k = ((p[0] * d[0] + p[1] * d[1]) / n).clamp(0.0, 1.0);
                let far = (p[0] - d[0] * k).hypot(p[1] - d[1] * k);
                self.put(x, y, c, r + 0.5 - far);
            }
        }
    }

    fn ring(&mut self, m: [f32; 2], size: f32, r: f32, c: [f32; 3]) {
        let at = |k: i32| {
            let (s, k) = (k as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
            [m[0] + k * size, m[1] + s * size]
        };
        for k in 0..24 {
            self.line(at(k), at(k + 1), r, c);
        }
    }

    fn frame(&mut self, c: [f32; 3]) {
        for e in [0.965f32, 0.945] {
            let k = 1.0 - (1.0 - e) * 0.5;
            for (a, b) in [([-e, -k], [e, -k]), ([e, -k], [e, k]), ([e, k], [-e, k]), ([-e, k], [-e, -k])] {
                self.line(Ink::at(a), Ink::at(b), 1.1, c);
            }
        }
    }

    /// `text` about `at`, its letters `size` pixels high.
    fn words(&mut self, text: &str, at: [f32; 2], size: f32, r: f32, c: [f32; 3]) {
        // narrow enough for the picture, whatever is asked
        let at = Ink::at(at);
        let long = width(text) * size;
        for s in strokes(text) {
            for w in s.windows(2) {
                let [a, b] = [w[0], w[1]].map(|q| [at[0] + q[0] * size - long * 0.5, at[1] + (q[1] - 0.5) * size]);
                self.line(a, b, r * 0.5 + 0.35, c);
            }
        }
    }

    fn levels(self) -> Vec<esf::Image> {
        let (mut w, mut h, mut px) = (FELT_W, FELT_H, self.rgb);
        let mut out = Vec::new();
        loop {
            let rgba = px.iter().flat_map(|c| [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]).collect();
            out.push(esf::Image { width: w as u32, height: h as u32, rgba, alpha: false });
            if w <= 8 {
                return out;
            }
            let half = (0..w * h / 4).map(|i| {
                let (x, y) = (i % (w / 2) * 2, i / (w / 2) * 2);
                let q = [px[y * w + x], px[y * w + x + 1], px[(y + 1) * w + x], px[(y + 1) * w + x + 1]];
                std::array::from_fn(|k| q.iter().map(|p| p[k]).sum::<f32>() * 0.25)
            });
            px = half.collect();
            (w, h) = (w / 2, h / 2);
        }
    }
}

// ---- the letters ----------------------------------------------------------------

/// How wide a text is, of its letters' height.
fn width(text: &str) -> f32 {
    text.chars().map(advance).sum::<f32>() - 0.22
}

fn advance(c: char) -> f32 {
    match c {
        ' ' => 0.42,
        'I' | '1' => 0.42,
        '\'' => 0.34,
        'M' | 'W' => 0.98,
        _ => 0.82,
    }
}

/// A text's strokes: x along it and y down, of its letters' height.
fn strokes(text: &str) -> Vec<Vec<[f32; 2]>> {
    let mut x = 0.0;
    let mut out = Vec::new();
    for c in text.chars() {
        let wide = advance(c) - 0.22;
        for s in glyph(c) {
            out.push(s.iter().map(|p| [x + p[0] * wide, p[1]]).collect());
        }
        x += advance(c);
    }
    out
}

/// A letter's strokes in a square, y down.
fn glyph(c: char) -> &'static [&'static [[f32; 2]]] {
    match c {
        'A' => &[&[[0.0, 1.0], [0.5, 0.0], [1.0, 1.0]], &[[0.2, 0.64], [0.8, 0.64]]],
        'B' => &[&[[0.0, 0.0], [0.7, 0.0], [0.95, 0.12], [0.95, 0.36], [0.7, 0.48], [0.0, 0.48]], &[[0.7, 0.48], [1.0, 0.62], [1.0, 0.86], [0.7, 1.0], [0.0, 1.0], [0.0, 0.0]]],
        'C' => &[&[[1.0, 0.18], [0.75, 0.0], [0.28, 0.0], [0.0, 0.25], [0.0, 0.75], [0.28, 1.0], [0.75, 1.0], [1.0, 0.82]]],
        'D' => &[&[[0.0, 0.0], [0.62, 0.0], [1.0, 0.28], [1.0, 0.72], [0.62, 1.0], [0.0, 1.0], [0.0, 0.0]]],
        'E' => &[&[[1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]], &[[0.0, 0.48], [0.8, 0.48]]],
        'F' => &[&[[1.0, 0.0], [0.0, 0.0], [0.0, 1.0]], &[[0.0, 0.48], [0.8, 0.48]]],
        'G' => &[&[[1.0, 0.18], [0.75, 0.0], [0.28, 0.0], [0.0, 0.25], [0.0, 0.75], [0.28, 1.0], [0.75, 1.0], [1.0, 0.82], [1.0, 0.54], [0.58, 0.54]]],
        'I' => &[&[[0.5, 0.0], [0.5, 1.0]]],
        'L' => &[&[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0]]],
        'M' => &[&[[0.0, 1.0], [0.0, 0.0], [0.5, 0.62], [1.0, 0.0], [1.0, 1.0]]],
        'N' => &[&[[0.0, 1.0], [0.0, 0.0], [1.0, 1.0], [1.0, 0.0]]],
        'O' | '0' => &[&[[0.3, 0.0], [0.7, 0.0], [1.0, 0.25], [1.0, 0.75], [0.7, 1.0], [0.3, 1.0], [0.0, 0.75], [0.0, 0.25], [0.3, 0.0]]],
        'P' => &[&[[0.0, 1.0], [0.0, 0.0], [0.72, 0.0], [1.0, 0.14], [1.0, 0.42], [0.72, 0.56], [0.0, 0.56]]],
        'R' => &[&[[0.0, 1.0], [0.0, 0.0], [0.72, 0.0], [1.0, 0.14], [1.0, 0.38], [0.72, 0.52], [0.0, 0.52]], &[[0.5, 0.52], [1.0, 1.0]]],
        'S' => &[&[[1.0, 0.14], [0.75, 0.0], [0.25, 0.0], [0.0, 0.14], [0.0, 0.36], [0.25, 0.48], [0.75, 0.52], [1.0, 0.64], [1.0, 0.86], [0.75, 1.0], [0.25, 1.0], [0.0, 0.86]]],
        'T' => &[&[[0.0, 0.0], [1.0, 0.0]], &[[0.5, 0.0], [0.5, 1.0]]],
        'U' => &[&[[0.0, 0.0], [0.0, 0.76], [0.28, 1.0], [0.72, 1.0], [1.0, 0.76], [1.0, 0.0]]],
        'V' => &[&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]],
        'X' => &[&[[0.0, 0.0], [1.0, 1.0]], &[[1.0, 0.0], [0.0, 1.0]]],
        'Y' => &[&[[0.0, 0.0], [0.5, 0.5], [1.0, 0.0]], &[[0.5, 0.5], [0.5, 1.0]]],
        '1' => &[&[[0.0, 0.2], [0.6, 0.0], [0.6, 1.0]]],
        '2' => &[&[[0.0, 0.2], [0.25, 0.0], [0.75, 0.0], [1.0, 0.18], [1.0, 0.36], [0.0, 1.0], [1.0, 1.0]]],
        '3' => &[&[[0.0, 0.1], [0.3, 0.0], [0.75, 0.0], [1.0, 0.14], [1.0, 0.36], [0.72, 0.48], [0.4, 0.48]], &[[0.72, 0.48], [1.0, 0.62], [1.0, 0.86], [0.72, 1.0], [0.28, 1.0], [0.0, 0.88]]],
        '4' => &[&[[0.75, 1.0], [0.75, 0.0], [0.0, 0.68], [1.0, 0.68]]],
        '5' => &[&[[0.95, 0.0], [0.1, 0.0], [0.05, 0.44], [0.7, 0.42], [1.0, 0.58], [1.0, 0.84], [0.7, 1.0], [0.25, 1.0], [0.0, 0.88]]],
        '7' => &[&[[0.0, 0.0], [1.0, 0.0], [0.35, 1.0]]],
        '8' => &[&[[0.28, 0.0], [0.72, 0.0], [0.95, 0.13], [0.95, 0.34], [0.72, 0.47], [0.28, 0.47], [0.05, 0.34], [0.05, 0.13], [0.28, 0.0]], &[[0.28, 0.47], [0.0, 0.62], [0.0, 0.86], [0.28, 1.0], [0.72, 1.0], [1.0, 0.86], [1.0, 0.62], [0.72, 0.47]]],
        '9' => &[&[[1.0, 0.44], [0.72, 0.58], [0.28, 0.58], [0.0, 0.42], [0.0, 0.16], [0.28, 0.0], [0.72, 0.0], [1.0, 0.16], [1.0, 0.7], [0.7, 1.0], [0.2, 1.0]]],
        '\'' => &[&[[0.5, 0.0], [0.35, 0.24]]],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        Table { name: "Craps Table".into(), wide: 1.44, long: 2.94, felt: 0.92, rail: 0.26 }
    }

    fn roll(dice: [u8; 2], seed: u32) -> Roll {
        Roll { table: "Craps Table".into(), world: 0, from: [0.0, 0.0, 2.4], shooter: 7, name: "Ulf".into(), dice, seed, bet: 0, stake: 250, before: 0, after: 0, pays: 0, over: true, ms: 2600 }
    }

    /// Which face of a die turned so is uppermost, 0 for one on an edge.
    fn shows(m: Mat3) -> u8 {
        FACES.iter().position(|n| (m * *n).y > 0.999).map_or(0, |i| i as u8 + 1)
    }

    /// Every roll there is, from every side of the table, many seeds: the dice
    /// lie with the server's faces up, flat on the felt, apart, inside the
    /// rails, before the roll is told.
    #[test]
    fn the_dice_lie_as_the_server_rolled() {
        let t = table();
        for a in 1..=6u8 {
            for b in 1..=6u8 {
                for seed in 0..60u32 {
                    let r = roll([a, b], seed.wrapping_mul(0x9E3779B1) ^ (a as u32 * 97 + b as u32));
                    let k = seed as f32 / 60.0 * std::f32::consts::TAU;
                    let from = Vec3::new(k.sin() * 2.6, 0.0, k.cos() * 2.6);
                    let d = [0, 1].map(|i| die_at(&t, &r, from, i, 2.36));
                    assert_eq!([shows(d[0].1), shows(d[1].1)], [a, b], "seed {seed}");
                    for (c, _) in d {
                        assert!((c.y - t.felt - HALF).abs() < 1e-4, "in or over the felt: {c}");
                        assert!(c.x.abs() < 0.72 - HALF * 1.42 && c.z.abs() < 1.47 - HALF * 1.42, "in the rail: {c}");
                        assert!(c.z > -1.47 + 0.33 + HALF * 1.42, "on the rack: {c}");
                    }
                    assert!((d[0].0 - d[1].0).length() > HALF * 2.0 * 1.42, "one in the other: {} {}", d[0].0, d[1].0);
                    // and they stay so
                    assert_eq!(die_at(&t, &r, from, 0, 40.0).0, d[0].0);
                }
            }
        }
    }

    /// On its way a die is never in the felt, never through a wall once it is
    /// over the table, and never jumps.
    #[test]
    fn the_dice_tumble_without_a_jump() {
        let t = table();
        for seed in 0..200u32 {
            let r = roll([(seed % 6) as u8 + 1, (seed / 6 % 6) as u8 + 1], seed.wrapping_mul(0x9E3779B1));
            let k = seed as f32 * 0.7;
            let from = Vec3::new(k.sin() * 2.4, 0.0, k.cos() * 2.4);
            for i in 0..2 {
                let mut last: Option<(Vec3, Mat3)> = None;
                for ms in (0..2600).step_by(8) {
                    let age = ms as f32 / 1000.0;
                    let (c, m) = die_at(&t, &r, from, i, age);
                    let low = c.y - HALF * (m.x_axis.y.abs() + m.y_axis.y.abs() + m.z_axis.y.abs());
                    assert!(low > t.felt - 1e-4, "seed {seed}: {low} at {age}");
                    if age > 0.5 {
                        assert!(c.x.abs() < 0.72 - 0.05 && c.z.abs() < 1.47 - 0.05, "seed {seed}: {c} at {age}");
                    }
                    if let Some((p, q)) = last {
                        assert!((c - p).length() < 0.09, "seed {seed}: from {p} to {c} at {age}");
                        let turned = glam::Quat::from_mat3(&q).angle_between(glam::Quat::from_mat3(&m));
                        assert!(turned < 0.6, "seed {seed}: turned {turned} at {age}");
                    }
                    last = Some((c, m));
                }
            }
        }
    }

    /// Opposite faces make seven, and each number has its pips.
    #[test]
    fn a_die_is_a_die() {
        for d in 1..=6usize {
            assert_eq!(pips(d).len(), d);
            assert_eq!(FACES[d - 1], -FACES[6 - d]);
            assert_eq!(shows(up(d as u8)), d as u8);
        }
    }

    fn holder<'a>(name: &'a str, at: [f32; 3], heading: f32) -> Holder<'a> {
        Holder { name, at, heading, scale: 1.0, bones: None, art: true }
    }

    fn corners(s: &[Strips]) -> impl Iterator<Item = Vec3> + '_ {
        s.iter().flat_map(|s| s.strips.iter().flatten().map(|v| Vec3::from(v.1)))
    }

    /// Whatever is drawn goes with the table: moved and turned, it is all moved
    /// and turned as much. Nothing is drawn with no table, or far from it.
    #[test]
    fn it_all_goes_with_the_table() {
        let now = Instant::now();
        let mut s = Stage::default();
        assert!(s.draw(&[holder("Craps Table", [0.0; 3], 0.0)], 0, Vec3::ZERO, now).is_empty());
        s.tables = vec![table()];
        let mut r = roll([3, 4], 5);
        r.from = [0.0, 0.0, 2.4];
        (r.over, r.after) = (false, 6);
        s.take(Craps::Roll(r.clone()), now);
        let later = now + std::time::Duration::from_millis(5000);
        let a = s.draw(&[holder("Craps Table", [0.0; 3], 0.0)], 0, Vec3::ZERO, later);
        let turn = Mat3::from_rotation_y(1.1);
        let to = Vec3::new(500.0, 20.0, -300.0);
        r.from = (to + turn * Vec3::from(r.from)).to_array();
        s.throws.clear();
        s.take(Craps::Roll(r), now);
        let b = s.draw(&[holder("craps table", to.to_array(), 1.1)], 0, to, later);
        assert_eq!(corners(&a).count(), corners(&b).count());
        for (p, q) in corners(&a).zip(corners(&b)) {
            assert!((to + turn * p - q).length() < 2e-3, "{p} {q}");
        }
        assert!(s.draw(&[holder("craps table", to.to_array(), 1.1)], 0, to + Vec3::X * 70.0, later).is_empty());
        assert!(s.draw(&[holder("Dice Table", to.to_array(), 1.1)], 0, to, later).is_empty());
        // all of it over the felt and inside the rails
        for p in corners(&a) {
            assert!(p.x.abs() < 0.75 && p.z.abs() < 1.5 && p.y > 0.918 && p.y < 1.4, "{p}");
        }
    }

    /// A shooter's new roll takes his last one's place, and a crowd's dice are
    /// each of a colour, the most kept.
    #[test]
    fn a_crowd_of_shooters() {
        let now = Instant::now();
        let mut s = Stage { tables: vec![table()], throws: Vec::new() };
        for n in 0..3 {
            s.take(Craps::Roll(roll([1, 1], n)), now);
        }
        assert_eq!((s.throws.len(), s.throws[0].color), (1, 0));
        for shooter in 10..30 {
            s.take(Craps::Roll(Roll { shooter, ..roll([2, 5], shooter) }), now);
            let mut c: Vec<usize> = s.throws.iter().map(|t| t.color).collect();
            c.sort();
            c.dedup();
            assert_eq!(c.len(), s.throws.len());
        }
        assert_eq!(s.throws.len(), MOST);
        s.take(Craps::Tables(Vec::new()), now);
        assert!(s.throws.is_empty());
    }

    /// The print: every letter it uses has strokes, its words fit it, and it
    /// halves down whole.
    #[test]
    fn the_print() {
        let f = felt();
        assert_eq!((f[0].width, f[0].height), (512, 1024));
        for l in &f {
            assert_eq!(l.rgba.len(), (l.width * l.height * 4) as usize);
        }
        for c in "ANY SEVEN CRAPS ELEVEN FIELD DON'T PASS LINE BAR MUNIEL'S TEA GARDEN TO SIX NINE ON OFF 0123457894".chars().filter(|c| *c != ' ') {
            assert!(!glyph(c).is_empty(), "{c}");
        }
        for (n, _) in NUMBERS {
            assert!(number_x(&table(), n).unwrap().abs() < 0.68);
        }
        assert_eq!(number_x(&table(), 0), None);
        if let Ok(dir) = std::env::var("EQOA_OFFLINE_HUD_OUT") {
            let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(format!("{dir}/craps-felt.png")).unwrap()), 512, 1024);
            e.set_color(png::ColorType::Rgba);
            e.write_header().unwrap().write_image_data(&f[0].rgba).unwrap();
        }
    }
}
