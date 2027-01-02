//! What moves in the water, for Improved Water (Options > Extended > Graphics
//! > World; drawn by `render::Ripples`, `water.wgsl`): the wake of whoever
//! wades or swims, the ring of one who falls in, of a cast, of a swimmer
//! treading water, over a surface 64 units wide round the player that carries
//! them on, turns them back at a shore and lets them die away; and the rain
//! and the sun on the water. A look only, worked out here alone: nothing is
//! sent, and nothing runs with the option off or away from water.

use crate::tempest::{Falling, highest_in};
use glam::{Vec2, Vec3, Vec3Swizzles};
use render::{RIPPLE_CELL as CELL, RIPPLE_CELLS as N, Ripples};
use std::collections::HashMap;
use vi::coll::CollRay;
use vi::fpu::Ee;
use vi::scene::{Filter, FilterKind};
use vi::vect::Vect3;
use vi::world::World;

/// The surface's steps a second, whatever the display's, and the most in a
/// frame (a slow one's ripples go slower).
const STEP_S: f32 = 1.0 / 60.0;
const MOST_STEPS: usize = 4;
/// How fast a ripple goes, units a second.
const PACE: f32 = 3.0;
/// What is left of a ripple, and of foam, after a second.
const KEPT: f32 = 0.42;
const FOAM_KEPT: f32 = 0.5;
/// The share of a cell's foam that goes to each cell beside it a step.
const SPREADS: f32 = 0.035;
/// The bodies nearest the player that stir the water.
const BODIES: usize = 24;
/// The cells of the surface one look at the world answers for, each way, and
/// the looks in a frame while some are owed, and a second after.
const LOOK: usize = 8;
const LOOKS: usize = N / LOOK;
const BEHIND: usize = 10;
const AGAIN: f32 = 40.0;
/// The most ends of limbs looked at of a body.
const LIMBS: usize = 16;
/// Less than this is nothing: what goes on shrinking comes to an end.
const NONE: f32 = 1e-7;
/// Calmer than this, a surface is at rest.
const REST: f32 = 0.0006;
const LIQUID: f32 = render::tempest::LIQUID;

/// A body that may be in the water: its id, its feet, and the ends of its limbs
/// (`limbs`; none known: it moves the water as one lump).
pub type Stirs = (u32, Vec3, Vec<Vec3>);

/// A drop thrown up: where it is over the water's plane (y) and in the world
/// (x, z), how it moves, its half-size and its age (s).
struct Drop {
    at: Vec3,
    way: Vec3,
    half: f32,
    age: f32,
}
/// The most drops in the air.
const DROPS: usize = 360;

#[derive(Clone)]
struct Body {
    at: Vec3,
    /// its feet in the water, and since when it has gone without a ring (s)
    wet: bool,
    still: f32,
    seen: i64,
    /// it stands on the bed, asked again in this long (s), and how far it has
    /// come to ride the waves
    stands: bool,
    asks: f32,
    rides: f32,
    /// its limbs' ends as last posed, and which of them are looked at: one of
    /// those that lie together (a hand's fingers)
    limbs: Vec<Vec3>,
    pick: Vec<usize>,
}

/// The surface: each cell at its world place modulo `N`.
struct Surface {
    high: Vec<f32>,
    speed: Vec<f32>,
    foam: Vec<f32>,
    /// where a body is in the water: it lies under what is over it
    /// (`water.wgsl`'s `water_body`), not as a shore does
    over: Vec<f32>,
    /// 1 where there is water, 0 where the ground is
    wet: Vec<f32>,
    /// how much a row or a column keeps: less at the edge of the map, so what
    /// reaches it does not come in at the other side
    keep: Vec<[f32; 2]>,
    /// the rows with anything on them (a wake is on a few: the rest is not
    /// worked out), and those whose texels are not all 0
    busy: Vec<bool>,
    shown: Vec<bool>,
    /// the world cell in the middle
    mid: [i32; 2],
    moving: bool,
}

impl Default for Surface {
    fn default() -> Self {
        Surface { high: vec![0.0; N * N], speed: vec![0.0; N * N], foam: vec![0.0; N * N], over: vec![0.0; N * N], wet: vec![0.0; N * N], keep: vec![[0.0; 2]; N], busy: vec![false; N], shown: vec![false; N], mid: [i32::MAX; 2], moving: false }
    }
}

fn wrap(c: i32) -> usize {
    c.rem_euclid(N as i32) as usize
}

/// A row of cells: of a fixed length, so that the loops over them are worked
/// out several cells at a time.
type Row = [f32; N];

fn row_at(v: &[f32], at: usize) -> &Row {
    v[at..at + N].try_into().expect("a row")
}

impl Surface {
    fn still(&mut self) {
        for v in [&mut self.high, &mut self.speed, &mut self.foam, &mut self.over] {
            v.fill(0.0);
        }
        self.busy.fill(false);
        self.moving = false;
    }

    /// Whether the row `z` or one beside it has anything on it.
    fn stirred(&self, z: usize) -> bool {
        self.busy[(z + N - 1) % N] || self.busy[z] || self.busy[(z + 1) % N]
    }

    /// The map moved to have the world cell `mid` in the middle.
    fn follow(&mut self, mid: [i32; 2]) {
        if self.mid == mid {
            return;
        }
        let half = N as i32 / 2;
        let moved = [0, 1].map(|i| mid[i].saturating_sub(self.mid[i]));
        if self.mid[0] == i32::MAX || moved.iter().any(|m| m.abs() >= half) {
            self.still();
        } else {
            // the columns and rows come in at the edge: nothing on them yet
            for (axis, m) in moved.into_iter().enumerate() {
                for k in 0..m.abs() {
                    let c = wrap(if m > 0 { self.mid[axis] + half + k } else { self.mid[axis] - half - 1 - k });
                    for o in 0..N {
                        let i = if axis == 0 { o * N + c } else { c * N + o };
                        (self.high[i], self.speed[i], self.foam[i], self.over[i]) = (0.0, 0.0, 0.0, 0.0);
                    }
                }
            }
        }
        self.mid = mid;
        for axis in 0..2 {
            for o in -half..half {
                let edge = (half - 1 - if o < 0 { -o - 1 } else { o }) as f32;
                self.keep[wrap(mid[axis] + o)][axis] = if edge < 1.0 { 0.0 } else { 1.0 - 0.25 * (1.0 - edge / 14.0).max(0.0).powi(2) };
            }
        }
    }

    /// Pushes the surface at (x, z) by `push` (units a second, down where
    /// negative) over `reach` units, and stirs `foam` up.
    fn push(&mut self, at: Vec2, push: f32, reach: f32, foam: f32) {
        let r = (reach * 2.2 / CELL).ceil() as i32;
        let c = (at / CELL).floor().as_ivec2();
        let half = N as i32 / 2 - 2;
        for z in c.y - r..=c.y + r {
            self.busy[wrap(z)] = true;
            for x in c.x - r..=c.x + r {
                if (x - self.mid[0]).abs() >= half || (z - self.mid[1]).abs() >= half {
                    continue;
                }
                let d = (Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * CELL - at).length() / reach;
                let k = (-d * d * 1.6).exp();
                let i = wrap(z) * N + wrap(x);
                self.speed[i] += push * k * self.wet[i];
                // (the whiter it is the less more of it shows: one treading in
                // one place does not fill it)
                self.foam[i] += foam * k * self.wet[i] * (1.0 - self.foam[i]).max(0.0).powi(2);
            }
        }
        self.moving = true;
    }

    /// A body's part at `at`, `much` of it (0 to 1) under the water.
    fn lies(&mut self, at: Vec2, reach: f32, much: f32) {
        let r = (reach * 1.6 / CELL).ceil() as i32;
        let c = (at / CELL).floor().as_ivec2();
        let half = N as i32 / 2 - 2;
        for z in c.y - r..=c.y + r {
            self.busy[wrap(z)] = true;
            for x in c.x - r..=c.x + r {
                if (x - self.mid[0]).abs() >= half || (z - self.mid[1]).abs() >= half {
                    continue;
                }
                let d = (Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * CELL - at).length() / reach;
                let i = wrap(z) * N + wrap(x);
                self.over[i] = self.over[i].max(much * (1.6 - d).clamp(0.0, 1.0));
            }
        }
        self.moving = true;
    }

    fn step(&mut self) {
        let carry = (PACE * STEP_S / CELL).powi(2) / STEP_S;
        let kept = KEPT.powf(STEP_S);
        let foamed = FOAM_KEPT.powf(STEP_S);
        let stirred: [bool; N] = std::array::from_fn(|z| self.stirred(z));
        for z in (0..N).filter(|&z| stirred[z]) {
            let (up, down) = (((z + N - 1) % N) * N, ((z + 1) % N) * N);
            let row = z * N;
            let speed: &mut Row = (&mut self.speed[row..row + N]).try_into().expect("a row");
            let (high, wet) = (row_at(&self.high, row), row_at(&self.wet, row));
            let (over, under) = (row_at(&self.high, up), row_at(&self.high, down));
            // a shore turns a ripple back: the ground's cell is as high as
            // the water's beside it (its own height is kept 0: `wet`)
            let (wet_over, wet_under) = (row_at(&self.wet, up), row_at(&self.wet, down));
            let mut one = |x: usize, l: usize, r: usize| {
                let h = high[x];
                let pull = wet[l] * (high[l] - h) + wet[r] * (high[r] - h) + wet_over[x] * (over[x] - h) + wet_under[x] * (under[x] - h);
                speed[x] = (speed[x] + pull * carry) * kept;
            };
            one(0, N - 1, 1);
            for x in 1..N - 1 {
                one(x, x - 1, x + 1);
            }
            one(N - 1, N - 2, 0);
        }
        // the foam spreads as it thins: into the cells beside it
        let row_of = |z: usize| (z % N) * N;
        let mut above: [f32; N] = self.foam[row_of(N - 1)..][..N].try_into().expect("a row");
        let first: [f32; N] = self.foam[..N].try_into().expect("a row");
        for z in 0..N {
            let here: [f32; N] = self.foam[row_of(z)..][..N].try_into().expect("a row");
            if stirred[z] {
                let under: [f32; N] = if z + 1 == N { first } else { self.foam[row_of(z + 1)..][..N].try_into().expect("a row") };
                let row: &mut Row = (&mut self.foam[row_of(z)..][..N]).try_into().expect("a row");
                let mut one = |x: usize, l: usize, r: usize| {
                    let f = here[x] * (1.0 - 4.0 * SPREADS) + (here[l] + here[r] + above[x] + under[x]) * SPREADS;
                    row[x] = if f > NONE { f } else { 0.0 };
                };
                one(0, N - 1, 1);
                for x in 1..N - 1 {
                    one(x, x - 1, x + 1);
                }
                one(N - 1, N - 2, 0);
            }
            above = here;
        }
        let keeps: [f32; N] = std::array::from_fn(|x| self.keep[x][0]);
        let mut most = 0.0f32;
        for z in (0..N).filter(|&z| stirred[z]) {
            let edge = self.keep[z][1];
            let row = z * N..(z + 1) * N;
            let high: &mut Row = (&mut self.high[row.clone()]).try_into().expect("a row");
            let speed: &mut Row = (&mut self.speed[row.clone()]).try_into().expect("a row");
            let foam: &mut Row = (&mut self.foam[row.clone()]).try_into().expect("a row");
            let over: &mut Row = (&mut self.over[row.clone()]).try_into().expect("a row");
            let wet = row_at(&self.wet, row.start);
            for x in 0..N {
                let k = keeps[x] * edge * wet[x];
                let s = speed[x] * k;
                let h = ((high[x] + s * STEP_S) * k * 0.993).clamp(-0.6, 0.6);
                speed[x] = if s.abs() > NONE { s } else { 0.0 };
                high[x] = if h.abs() > NONE { h } else { 0.0 };
                foam[x] *= foamed * wet[x];
                let o = over[x] * 0.86;
                over[x] = if o > NONE { o } else { 0.0 };
            }
            // (the most, by eight at a time as well)
            let mut lanes = [0.0f32; 8];
            for (((h, s), f), o) in high.chunks_exact(8).zip(speed.chunks_exact(8)).zip(foam.chunks_exact(8)).zip(over.chunks_exact(8)) {
                for l in 0..8 {
                    let most = h[l].abs() + (f[l] + s[l].abs() + o[l]) * 0.05;
                    lanes[l] = if most > lanes[l] { most } else { lanes[l] };
                }
            }
            let row_most = lanes.into_iter().fold(0.0, f32::max);
            // (far under what shows: nothing)
            self.busy[z] = row_most > REST * 0.1;
            if !self.busy[z] {
                for v in [&mut self.high, &mut self.speed, &mut self.foam, &mut self.over] {
                    v[z * N..(z + 1) * N].fill(0.0);
                }
            }
            most = most.max(row_most);
        }
        if most < REST {
            self.still();
        }
    }

    fn texels(&mut self, out: &mut Vec<[i8; 4]>) {
        if out.len() != N * N {
            *out = vec![[0; 4]; N * N];
        }
        let slope = 1.0 / (2.0 * CELL * 0.8) * 127.0;
        for z in 0..N {
            let stirred = self.stirred(z);
            if !stirred && !self.shown[z] {
                continue;
            }
            self.shown[z] = stirred;
            let of = |v: &'_ [f32], z: usize| -> [f32; N] { v[z % N * N..][..N].try_into().expect("a row") };
            let (high, over, under, foam, body) = (of(&self.high, z), of(&self.high, z + N - 1), of(&self.high, z + 1), of(&self.foam, z), of(&self.over, z));
            let row: &mut [[i8; 4]; N] = (&mut out[z * N..(z + 1) * N]).try_into().expect("a row");
            let mut one = |x: usize, l: usize, r: usize| {
                // (to the nearest whole, in the number's lowest bits)
                let whole = |v: f32| (v.clamp(-127.0, 127.0) + 12_582_912.0).to_bits();
                let (a, b, c, d) = (whole((high[r] - high[l]) * slope), whole((under[x] - over[x]) * slope), whole(body[x] * 127.0), whole(foam[x] * 127.0));
                row[x] = (a & 255 | (b & 255) << 8 | (c & 255) << 16 | d << 24).to_le_bytes().map(|v| v as i8);
            };
            one(0, N - 1, 1);
            for x in 1..N - 1 {
                one(x, x - 1, x + 1);
            }
            one(N - 1, N - 2, 0);
        }
    }
}

/// The ends of a posed body's limbs (hands, feet, head, a tail: the nodes with
/// none under them) under its model matrix `m`, `LIMBS` at the most.
pub fn limbs(cs: &vi::csprite::CSprite<Ee>, m: &vi::geom::Matrix44<Ee>) -> Vec<Vec3> {
    let n = &cs.h.nodes;
    n.iter().filter(|n| n.child == -1).take(LIMBS).map(|n| m.mul_point(&n.world.m[3].xyz())).map(|p| Vec3::new(p.x.0, p.y.0, p.z.0)).collect()
}

/// Which of `limbs` are looked at: none within a hand's width of one before it.
fn apart(limbs: &[Vec3]) -> Vec<usize> {
    let mut pick: Vec<usize> = Vec::new();
    for (k, p) in limbs.iter().enumerate() {
        if pick.iter().all(|&o| limbs[o].distance(*p) > 0.3) {
            pick.push(k);
        }
    }
    pick
}

/// The walker's own, as it was last posed.
pub fn walker_limbs(w: &mut crate::walker::Walker) -> Vec<Vec3> {
    let actor = w.actor();
    let Some(cs) = w.sprite.as_mut() else { return Vec::new() };
    let m = cs.h.calc_trans_about_center(&actor, &w.anims);
    limbs(cs, &m)
}

/// The water's height at (x, z) near `y`, under no roof: `None` on land and
/// where the liquid is not water.
fn water_at(world: &mut World<Ee>, x: f32, y: f32, z: f32) -> Option<f32> {
    let mut h = highest_in(world, x, y + 8.0, y - 24.0, z);
    // a low ceiling is what was met: again from under it
    if h < LIQUID * 0.5 && h > y + 2.0 {
        h = highest_in(world, x, y + 1.9, y - 24.0, z);
    }
    let h = (h > LIQUID * 0.5).then(|| h - LIQUID)?;
    (world.env_flags(&Vect3::of(x, h - 0.1, z)) == 1).then_some(h)
}

#[derive(Default)]
pub struct Water {
    surface: Surface,
    bodies: HashMap<u32, Body>,
    /// each look's place in the world (in looks) and the water there
    looked: Vec<Option<([i32; 2], Option<f32>)>>,
    order: Vec<[i32; 2]>,
    round: usize,
    again: f32,
    plane: Option<f32>,
    owed: f32,
    then: Option<i64>,
    rain: f32,
    sun: f32,
    /// the seconds that go round in the swimmers' own time
    pub rings: u64,
    drops: Vec<Drop>,
    seed: u32,
}

impl Water {
    /// Another place: nothing of the last one's water.
    pub fn forget(&mut self) {
        self.surface.still();
        self.surface.wet.fill(0.0);
        self.surface.mid = [i32::MAX; 2];
        self.bodies.clear();
        self.drops.clear();
        self.looked.clear();
        (self.plane, self.then, self.owed, self.again) = (None, None, 0.0, 0.0);
    }

    pub fn describe(&self) -> String {
        let water = self.looked.iter().flatten().filter(|l| l.1.is_some()).count();
        let most = self.surface.high.iter().fold(0.0f32, |m, h| m.max(h.abs()));
        format!("ripples: water at {:?}, {water} of {} looks wet, {} bodies ({} in it), highest {most:.3}, {} rings, rain {:.2} sun {:.2}", self.plane, LOOKS * LOOKS, self.bodies.len(), self.bodies.values().filter(|b| b.wet).count(), self.rings, self.rain, self.sun)
    }

    /// The rain on the water and the sun through it, of this frame's weather.
    pub fn weather(&mut self, f: &Falling) {
        let out = ((f.outdoors - 0.01) / 0.09).clamp(0.0, 1.0);
        self.rain = f.rain * out * (1.0 - f.roof.clamp(0.0, 1.0));
        self.sun = (1.0 - 1.6 * f.rain.max(f.snow).max(f.sand).max(f.whiteout)).clamp(0.0, 1.0) * out;
    }

    /// One frame at `now` (ms): the player at `at`, the `bodies` (their feet)
    /// that may be in the water, and where a `cast` has come down.
    pub fn frame(&mut self, world: &mut World<Ee>, at: Vec3, bodies: &[Stirs], cast: Option<Vec3>, loading: bool, now: i64, out: &mut Ripples) {
        if !crate::settings::client().improved_water || loading {
            if self.then.is_some() {
                self.forget();
            }
            (out.any, out.plane, out.rain, out.sun) = (false, None, 0.0, 0.0);
            out.afloat.clear();
            return;
        }
        let dt = self.then.map_or(0.0, |t| (now - t).max(0) as f32 / 1000.0).min(0.25);
        self.then = Some(now);
        self.look(at, dt, |x, z| water_at(world, x, at.y, z));
        self.stir(at, bodies, cast, dt, now, |p| {
            let mut r = CollRay::default();
            r.init(Vect3::of(p.x, p.y + 0.5, p.z), Vect3::of(p.x, p.y - 0.35, p.z));
            world.collide_ray(&mut r, &mut Filter::new(FilterKind::Scene, -1))
        });
        self.run(dt, out);
        self.fall(dt);
        out.mid = [at.x, at.z];
        out.afloat.clear();
        out.afloat.extend(self.bodies.iter().filter(|(_, b)| b.rides > 0.0).map(|(&id, b)| (id, b.rides)));
        (out.rain, out.sun) = (self.rain, self.sun);
    }

    /// Where the water is round `at`, `water` answering for a place.
    fn look(&mut self, at: Vec3, dt: f32, mut water: impl FnMut(f32, f32) -> Option<f32>) {
        let side = CELL * LOOK as f32;
        let mid = [at.x, at.z].map(|v| (v / side).floor() as i32);
        let half = LOOKS as i32 / 2;
        if self.looked.is_empty() {
            self.looked = vec![None; LOOKS * LOOKS];
            self.order = (-half..half).flat_map(|z| (-half..half).map(move |x| [x, z])).collect();
            self.order.sort_by_key(|[x, z]| x * x + z * z);
        }
        // the map's middle by whole looks, so each look's cells are one block
        self.surface.follow(mid.map(|m| m * LOOK as i32));
        let place = |c: [i32; 2]| c[1].rem_euclid(LOOKS as i32) as usize * LOOKS + c[0].rem_euclid(LOOKS as i32) as usize;
        let mut asks: Vec<[i32; 2]> = Vec::new();
        for o in &self.order {
            let c = [mid[0] + o[0], mid[1] + o[1]];
            if self.looked[place(c)].is_none_or(|(of, _)| of != c) {
                asks.push(c);
                if asks.len() == BEHIND {
                    break;
                }
            }
        }
        if asks.is_empty() {
            // (slower where there is no water to have changed)
            self.again = (self.again + if self.plane.is_some() { AGAIN } else { AGAIN * 0.25 } * dt).min(BEHIND as f32);
            while self.again >= 1.0 {
                self.again -= 1.0;
                let o = self.order[self.round % self.order.len()];
                self.round = (self.round + 1) % self.order.len();
                asks.push([mid[0] + o[0], mid[1] + o[1]]);
            }
        }
        if asks.is_empty() {
            return;
        }
        for &c in &asks {
            let h = water((c[0] as f32 + 0.5) * side, (c[1] as f32 + 0.5) * side);
            self.looked[place(c)] = Some((c, h));
        }
        let known = |c: [i32; 2]| self.looked[place(c)].filter(|k| k.0 == c).and_then(|k| k.1);
        // the plane: the nearest water's
        let plane = self.order.iter().find_map(|o| known([mid[0] + o[0], mid[1] + o[1]]));
        // other water than before (a pool's, then the sea's under it): each
        // look judged again by it, and the ripples of the last let go
        let other = match (plane, self.plane) {
            (Some(a), Some(b)) => (a - b).abs() > 0.05,
            (a, b) => a.is_some() != b.is_some(),
        };
        if other && !matches!((plane, self.plane), (Some(a), Some(b)) if (a - b).abs() < 0.3) {
            self.surface.still();
        }
        self.plane = plane;
        if other {
            asks = self.looked.iter().flatten().map(|k| k.0).collect();
        }
        for &c in &asks {
            let wet = matches!((known(c), self.plane), (Some(h), Some(p)) if (h - p).abs() < 0.3) as u32 as f32;
            for z in 0..LOOK as i32 {
                for x in 0..LOOK as i32 {
                    self.surface.wet[wrap(c[1] * LOOK as i32 + z) * N + wrap(c[0] * LOOK as i32 + x)] = wet;
                }
            }
        }
    }

    /// The bodies' wakes and rings.
    /// `bed` says whether the ground is right under a place.
    fn stir(&mut self, at: Vec3, bodies: &[Stirs], cast: Option<Vec3>, dt: f32, now: i64, mut bed: impl FnMut(Vec3) -> bool) {
        let Some(plane) = self.plane else {
            self.bodies.clear();
            return;
        };
        let reach = N as f32 * CELL * 0.45;
        let mut near: Vec<_> = bodies.iter().filter(|(_, b, _)| (b.xz() - at.xz()).abs().max_element() < reach && (b.y - plane).abs() < 12.0).collect();
        near.sort_by(|a, b| a.1.distance_squared(at).total_cmp(&b.1.distance_squared(at)));
        for &(id, p, ref limbs) in near.into_iter().take(BODIES) {
            // the feet under the water, and its head not far under it
            let under = plane - p.y;
            let wet = under > 0.08 && under < 3.2;
            let last = self.bodies.remove(&id);
            let pick = match &last {
                Some(l) if l.limbs.len() == limbs.len() => l.pick.clone(),
                _ => apart(limbs),
            };
            let mut b = Body { at: p, wet, still: 0.0, seen: now, stands: last.as_ref().is_none_or(|l| l.stands), asks: last.as_ref().map_or(0.0, |l| l.asks - dt), rides: last.as_ref().map_or(0.0, |l| l.rides), limbs: limbs.clone(), pick };
            // one that stands or walks on the bed is not carried
            if wet && b.asks <= 0.0 {
                (b.stands, b.asks) = (bed(p), 0.25);
            }
            b.rides = (b.rides + if wet && !b.stands { dt } else { -dt } * 2.0).clamp(0.0, 1.0);
            if wet {
                let much = 0.25 + 0.75 * ((under - 0.25) / 0.5).clamp(0.0, 1.0);
                self.surface.lies(p.xz(), 2.2, 0.25);
                self.surface.lies(p.xz(), 0.7, much);
                for &k in &b.pick {
                    self.surface.lies(b.limbs[k].xz(), 0.45, much);
                }
            }
            let pick = b.pick.clone();
            self.bodies.insert(id, b);
            let Some(last) = last.filter(|_| dt > 0.0) else { continue };
            let moved = p - last.at;
            // a port, or a body put right by the server, is no swimmer
            if moved.length() > 3.0 {
                continue;
            }
            let falls = -moved.y / dt;
            if wet && !last.wet && falls > 1.5 {
                // in with a splash: the harder the higher
                let hard = (falls / 14.0).clamp(0.15, 1.0);
                self.surface.push(p.xz(), -7.0 * hard, 0.7 + 0.5 * hard, hard);
                self.throw(p.xz(), Vec2::ZERO, 10 + (60.0 * hard) as usize, 0.5, 1.5 + 4.5 * hard);
                self.rings += 1;
                continue;
            }
            if !wet {
                continue;
            }
            let pace = moved.xz().length() / dt;
            let shallow = (under / 0.5).min(1.0) * (1.0 - ((under - 2.2) / 1.0).clamp(0.0, 1.0));
            let as_one = limbs.is_empty() || last.limbs.len() != limbs.len();
            if !as_one {
                self.limbs(&last.limbs, limbs, &pick, moved / dt, plane, dt);
            }
            if pace > 0.4 {
                // the water piles up before a body and falls in behind it: over
                // the way it came this frame, the same at any frame rate
                let way = moved.xz() / moved.xz().length();
                // (by strokes and steps, so the wake goes out in ripples)
                let beat = if as_one { 0.85 } else { 0.0 };
                let stroke = 1.0 + beat * (now as f32 / 1000.0 % 1000.0 * 11.0 + id as f32 % 7.0).sin();
                // (its limbs do the rest, where they are known)
                let (share, wide, white) = if as_one { (1.0, 1.0, 7.0) } else { (0.26, 1.3, 2.2) };
                let force = share * stroke * (pace.min(9.0) * 4.2 + 3.0) * dt * shallow;
                self.surface.push(p.xz() + way * 0.4 * wide, force, 0.34 * wide, 0.0);
                self.surface.push(p.xz() - way * 0.35 * wide, -force, 0.4 * wide, (pace / 5.0).min(1.0) * white * dt * shallow);
            } else if let Some(b) = self.bodies.get_mut(&id) {
                // a stand in the water, or one treading it, rocks: a ring
                b.still = last.still + dt;
                if b.still > 1.5 {
                    b.still = 0.0;
                    self.surface.push(p.xz(), -0.75 * shallow, 0.5, 0.0);
                }
            }
        }
        self.bodies.retain(|_, b| b.seen == now);
        if let Some(c) = cast {
            self.surface.push(c.xz(), -3.0, 0.4, 0.25);
            self.throw(c.xz(), Vec2::ZERO, 8, 0.15, 2.2);
            self.rings += 1;
        }
    }

    /// The surface brought on by `dt` seconds, into what is drawn.
    /// Each of a body's limbs (`was` a frame ago) where it goes through the
    /// water's surface: it pushes the water before it and draws it in behind, a
    /// quick one (against the body's own way, `body`) churns it white and
    /// throws drops, and one coming down on it slaps it.
    fn limbs(&mut self, was: &[Vec3], is: &[Vec3], pick: &[usize], body: Vec3, plane: f32, dt: f32) {
        for &k in pick {
            let (a, b) = (was[k], is[k]);
            let v = (b - a) / dt;
            let (over, before) = (b.y - plane, a.y - plane);
            if over > 0.3 || over < -1.1 || v.length() > 30.0 {
                continue;
            }
            // the most just under the surface
            let near = 1.0 - ((over + 0.15).abs() - 0.25).clamp(0.0, 0.7) / 0.7;
            let (pace, own) = (v.xz().length(), (v - body).length());
            let churn = ((own - 0.6) / 3.0).clamp(0.0, 1.0) * near;
            if pace > 0.3 {
                let way = v.xz() / pace;
                let force = (pace.min(9.0) * 2.6 + own.min(6.0) * 3.4) * dt * near;
                self.surface.push(b.xz() + way * 0.18, force, 0.2, 0.0);
                self.surface.push(b.xz() - way * 0.18, -force, 0.22, churn * 14.0 * dt * (0.35 + 0.65 * (Vec2::new(body.x, body.z).length() / 2.5).min(1.0)));
            }
            let slaps = -(v.y - body.y);
            if before > 0.02 && over <= 0.02 && slaps > 0.6 {
                let hard = (slaps / 4.0).clamp(0.15, 1.0);
                self.surface.push(b.xz(), -3.2 * hard, 0.26, 0.8 * hard);
                self.throw(b.xz(), v.xz() * 0.3, 2 + (9.0 * hard) as usize, 0.12, 1.2 + 1.8 * hard);
            }
            // (so many a second, whatever the frame rate)
            let many = ((own - 1.3) / 3.0).clamp(0.0, 1.0) * near * 34.0 * dt;
            if over > -0.4 && self.chance() < many {
                self.throw(b.xz(), v.xz() * 0.35, 1 + many as usize, 0.1, 1.0 + 0.35 * own.min(5.0));
            }
        }
    }

    fn chance(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    /// `many` drops thrown up from round `at`, as quick as `up`, along `way` too.
    fn throw(&mut self, at: Vec2, way: Vec2, many: usize, round: f32, up: f32) {
        for _ in 0..many.min(DROPS.saturating_sub(self.drops.len())) {
            let (turn, far) = (self.chance() * std::f32::consts::TAU, self.chance().sqrt());
            let out = Vec2::from_angle(turn) * far;
            let (rise, size) = (0.45 + 0.55 * self.chance(), self.chance());
            let side = way + out * up * 0.45;
            self.drops.push(Drop { at: Vec3::new(at.x + out.x * round, 0.0, at.y + out.y * round), way: Vec3::new(side.x, up * rise, side.y), half: 0.01 + 0.022 * size * size, age: 0.0 });
        }
    }

    /// The drops a frame on: those back at the water are gone in it.
    fn fall(&mut self, dt: f32) {
        for d in &mut self.drops {
            d.way.y -= 11.0 * dt;
            d.at += d.way * dt;
            d.age += dt;
        }
        self.drops.retain(|d| d.at.y > -0.02 && d.age < 3.0);
    }

    /// The drops in the air, on water `lift` over its plane, as small discs
    /// turned to the eye `eye`, in the light `day`.
    pub fn drops(&self, lift: f32, eye: Vec3, day: Vec3) -> Option<render::billboard::Strips> {
        let plane = self.plane? + lift;
        let light = (Vec3::new(0.9, 0.97, 1.0) * day).extend(0.78).to_array();
        let mut strips = Vec::new();
        for d in &self.drops {
            let at = Vec3::new(d.at.x, plane + d.at.y, d.at.z);
            let ahead = (at - eye).normalize_or(Vec3::Z);
            let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
            // (longer the quicker it goes up or down)
            let up = right.cross(ahead) * (1.0 + (d.way.y.abs() * 0.25).min(0.9));
            // (a disc of eight corners as one strip)
            strips.push([0, 1, 7, 2, 6, 3, 5, 4].map(|k| {
                let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                ([0.0, 0.0], (at + (right * s + up * c) * d.half).to_array())
            }).to_vec());
        }
        let colors = strips.iter().map(|s| vec![light; s.len()]).collect();
        (!strips.is_empty()).then_some(render::billboard::Strips { texture: 0, blend: 3, ztest: true, zwrite: false, color: [1.0; 4], strips, colors })
    }

    fn run(&mut self, dt: f32, out: &mut Ripples) {
        out.plane = self.plane;
        if !self.surface.moving {
            (out.any, self.owed) = (false, 0.0);
            return;
        }
        self.owed += dt;
        let steps = ((self.owed / STEP_S) as usize).min(MOST_STEPS);
        self.owed = (self.owed - steps as f32 * STEP_S).min(STEP_S);
        for _ in 0..steps {
            self.surface.step();
        }
        // (not again while the last are not drawn: no water in view)
        if (steps > 0 || !out.any) && !(out.any && out.new.get()) {
            self.surface.texels(&mut out.texels);
            out.new.set(true);
        }
        out.any = self.surface.moving;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Vec3 = Vec3::new(25_300.0, 48.6, 15_730.0);

    /// Open water at 50, the ground from x `shore` on.
    fn sea(shore: f32) -> Water {
        let mut w = Water::default();
        (0..200).for_each(|_| w.look(AT, 0.016, |x, _| (x < shore).then_some(50.0)));
        assert_eq!(w.plane, Some(50.0));
        w
    }

    fn high(w: &Water, x: f32, z: f32) -> f32 {
        w.surface.high[wrap((z / CELL).floor() as i32) * N + wrap((x / CELL).floor() as i32)]
    }

    fn run(w: &mut Water, s: f32, fps: f32, mut at: impl FnMut(f32) -> Vec3) -> Ripples {
        let mut out = Ripples::default();
        for k in 0..(s * fps).round() as i32 {
            let t = k as f32 / fps;
            w.stir(AT, &[(1, at(t), Vec::new())], None, 1.0 / fps, (t * 1000.0) as i64 + 1, |p| p.y < 48.0);
            // (drawn)
            out.new.set(false);
            w.run(1.0 / fps, &mut out);
        }
        out
    }

    /// A swimmer leaves a wake behind it, about the same at 30 frames a second
    /// and at 144, none far before it; it dies away once the swimmer is gone.
    #[test]
    fn a_swimmer_leaves_a_wake() {
        let most = |fps: f32| {
            let mut w = sea(1e9);
            let out = run(&mut w, 2.0, fps, |t| AT + Vec3::X * (t * 5.0 - 5.0));
            assert!(out.any && out.texels.iter().any(|t| t[0].abs() > 6) && out.texels.iter().any(|t| t[3] > 5), "seen, with foam");
            let ahead = high(&w, AT.x + 5.0 + 9.0, AT.z).abs();
            let most = w.surface.high.iter().fold(0.0f32, |m, h| m.max(h.abs()));
            assert!(ahead < most * 0.02, "ahead {ahead} of {most}");
            for _ in 0..60 * 12 {
                w.surface.step();
            }
            assert!(!w.surface.moving, "it dies away");
            most
        };
        let (slow, fast) = (most(30.0), most(144.0));
        assert!((0.03..0.6).contains(&slow) && (slow / fast - 1.0).abs() < 0.35, "{slow} at 30, {fast} at 144");
    }

    /// One who falls in makes a ring; one who is ported in, stands on land or
    /// swims deep makes none.
    #[test]
    fn a_fall_makes_a_ring() {
        let mut w = sea(1e9);
        run(&mut w, 0.5, 60.0, |t| AT + Vec3::Y * (4.0 - 12.0 * t));
        assert_eq!(w.rings, 1);
        assert!(w.surface.moving);
        for from in [Vec3::Y * 40.0, Vec3::Y * 3.0, -Vec3::Y * 8.0] {
            let mut w = sea(1e9);
            run(&mut w, 1.0, 60.0, |_| AT + from);
            assert!(!w.surface.moving && w.rings == 0, "{from}");
        }
        let mut w = sea(1e9);
        run(&mut w, 0.2, 60.0, |t| AT + Vec3::X * if t < 0.1 { -9.0 } else { 0.0 });
        assert_eq!(w.rings, 0, "a port");
    }

    /// One afloat comes to ride the waves, one that stands on the bed does not.
    #[test]
    fn who_rides_the_waves() {
        for (under, rides) in [(1.4, 1.0), (2.5, 0.0), (-1.0, 0.0)] {
            let mut w = sea(1e9);
            run(&mut w, 1.5, 60.0, |_| Vec3::new(AT.x, 50.0 - under, AT.z));
            assert_eq!(w.bodies[&1].rides, rides, "{under} under the surface");
        }
    }

    /// From a pool down to other water: its wet cells are known at once.
    #[test]
    fn another_waters_surface_is_known_at_once() {
        let mut w = sea(1e9);
        w.surface.push(AT.xz(), -5.0, 1.0, 0.0);
        let side = CELL * LOOK as f32;
        // the pool is 9 units round, 4 over a sea
        let water = |x: f32, z: f32| Some(if (x - AT.x).hypot(z - AT.z) < 9.0 { 54.0 } else { 50.0 });
        w.forget();
        (0..200).for_each(|_| w.look(AT, 0.016, water));
        assert_eq!(w.plane, Some(54.0));
        let wet = |w: &Water| w.surface.wet.iter().filter(|&&v| v > 0.5).count();
        assert!(wet(&w) < N * N / 8, "the pool alone");
        (0..2).for_each(|_| w.look(AT + Vec3::X * side * 8.0, 0.016, water));
        assert_eq!(w.plane, Some(50.0));
        assert!(wet(&w) > N * N / 2, "the sea: {}", wet(&w));
    }

    /// Only the rows with something on them are worked out: what is drawn is
    /// what all of them would give, while it spreads, moves along and dies.
    #[test]
    fn quiet_rows_are_left_alone() {
        let (mut some, mut all) = (sea(1e9), sea(1e9));
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let mut least = N;
        for k in 0..900 {
            for w in [&mut some, &mut all] {
                if k % 40 == 0 && k < 300 {
                    w.surface.push(AT.xz() + Vec2::new(0.0, k as f32 * 0.02), -3.0, 0.5, 0.6);
                }
                if k == 200 {
                    w.surface.follow([w.surface.mid[0] + 8, w.surface.mid[1] - 8]);
                }
            }
            all.surface.busy.fill(true);
            all.surface.shown.fill(true);
            some.surface.step();
            all.surface.step();
            some.surface.texels(&mut a);
            all.surface.texels(&mut b);
            let apart = a.as_flattened().iter().zip(b.as_flattened()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(apart <= 1, "{apart} of 127 apart after {k} steps");
            least = least.min(some.surface.busy.iter().filter(|b| **b).count());
        }
        assert!(!some.surface.moving && a.iter().all(|t| *t == [0; 4]), "it dies away");
        assert!(least < N / 2, "{least} rows at the least");
    }

    /// What a frame costs with one swimming, and with the water still.
    #[test]
    #[ignore = "a measurement"]
    fn cost() {
        let mut w = sea(1e9);
        let mut out = Ripples::default();
        for (what, pace) in [("swimming", 5.0), ("dying away", 0.0), ("every row", 5.0), ("every row, dying away", 0.0)] {
            let at = std::time::Instant::now();
            for k in 0..600 {
                let t = k as f32 / 60.0;
                let p = AT + Vec3::X * (if pace > 0.0 { (t * pace) % 20.0 - 10.0 } else { 400.0 });
                w.look(AT, 1.0 / 60.0, |_, _| Some(50.0));
                w.stir(AT, &[(1, p, Vec::new())], None, 1.0 / 60.0, (t * 1000.0) as i64 + 1, |_| false);
                out.new.set(false);
                if what.starts_with("every") {
                    w.surface.busy.fill(true);
                }
                w.run(1.0 / 60.0, &mut out);
            }
            eprintln!("{what}: {:.1} us a frame", at.elapsed().as_secs_f64() * 1e6 / 600.0);
        }
    }

    /// Arms and legs at the surface churn it where they are and throw drops,
    /// about the same at any frame rate; held still or deep down they do not.
    #[test]
    fn limbs_stir_the_water_where_they_are() {
        let swim = |fps: f32, deep: f32, beat: f32| {
            let mut w = sea(1e9);
            let (mut thrown, mut out) = (0, Ripples::default());
            for k in 0..(2.0 * fps) as i32 {
                let t = k as f32 / fps;
                let at = Vec3::new(AT.x, 48.8, AT.z);
                let hands = [-1.0f32, 1.0].map(|side| at + Vec3::new(side * 1.5 + (t * beat).sin() * 0.5, 1.1 - deep + (t * beat).cos() * 0.15, 0.0));
                let had = w.drops.len();
                w.stir(AT, &[(1, at, hands.to_vec())], None, 1.0 / fps, (t * 1000.0) as i64 + 1, |_| false);
                thrown += w.drops.len() - had;
                w.run(1.0 / fps, &mut out);
                w.fall(1.0 / fps);
            }
            let foam = |x: f32| w.surface.foam[wrap((AT.z / CELL).floor() as i32) * N + wrap(((AT.x + x) / CELL).floor() as i32)];
            (thrown, foam(1.5), foam(6.0))
        };
        let (slow, quick) = (swim(30.0, 0.0, 8.0), swim(120.0, 0.0, 8.0));
        for (drops, hand, far) in [slow, quick] {
            assert!(drops > 10 && hand > 0.1 && far < 0.01, "{drops} drops, foam {hand} at the hand, {far} far off");
        }
        assert!((slow.0 as f32 / quick.0 as f32 - 1.0).abs() < 0.6 && (slow.1 - quick.1).abs() < 0.25, "{slow:?} at 30, {quick:?} at 120");
        assert_eq!(swim(60.0, 0.0, 0.0).0, 0, "still");
        assert_eq!(swim(60.0, 2.0, 8.0).0, 0, "deep");
    }

    /// Every drop comes down, and no more are in the air than there may be.
    #[test]
    fn drops_fall_back() {
        let mut w = sea(1e9);
        (0..20).for_each(|_| w.throw(AT.xz(), Vec2::ZERO, 70, 0.5, 6.0));
        assert_eq!(w.drops.len(), DROPS);
        assert!(w.drops(0.0, AT + Vec3::Y * 9.0, Vec3::ONE).is_some_and(|d| d.strips.len() == DROPS && d.colors.len() == DROPS));
        (0..180).for_each(|_| w.fall(1.0 / 60.0));
        assert!(w.drops.is_empty() && w.drops(0.0, AT, Vec3::ONE).is_none());
    }

    /// A shore turns a ring back, and nothing gets onto the land; nor round
    /// the map's edge to its other side; and it stays bounded.
    #[test]
    fn a_shore_turns_a_ring_back() {
        let (mut open, mut shore) = (sea(1e9), sea(AT.x + 6.0));
        for w in [&mut open, &mut shore] {
            w.surface.push(AT.xz(), -7.0, 1.2, 1.0);
            (0..210).for_each(|_| w.surface.step());
        }
        let near = |w: &Water| (0..16).map(|k| high(w, AT.x + k as f32 * 0.25, AT.z).abs()).sum::<f32>();
        assert!(near(&shore) > near(&open) * 1.5, "back from the shore: {} and {}", near(&shore), near(&open));
        assert_eq!(high(&shore, AT.x + 9.0, AT.z), 0.0, "on land");
        let most = |w: &Water| w.surface.high.iter().fold(0.0f32, |m, h| m.max(h.abs()));
        let was = most(&open);
        (0..600).for_each(|_| open.surface.step());
        assert!(most(&open) < was * 0.1, "past the edge it is gone");
    }

    /// The map goes with the player: a ripple keeps its place in the world,
    /// and what comes in at the edge is still.
    #[test]
    fn the_map_follows() {
        let mut w = sea(1e9);
        w.surface.push(AT.xz(), -5.0, 1.0, 0.0);
        w.surface.step();
        let was = high(&w, AT.x, AT.z);
        assert!(was != 0.0);
        w.look(AT + Vec3::X * 10.0, 0.016, |_, _| Some(50.0));
        assert_eq!(high(&w, AT.x, AT.z), was);
        w.look(AT + Vec3::X * 500.0, 0.016, |_, _| Some(50.0));
        assert!(!w.surface.moving && w.surface.high.iter().all(|&h| h == 0.0), "another place");
    }
}
