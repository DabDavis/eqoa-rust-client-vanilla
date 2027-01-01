//! The radial flora denser or farther than the game's (the client's Foliage
//! Density and Foliage Distance): what `flora::System::render` picks, fades
//! and grows in, for the thousands of plants those draw where the game draws
//! 700 at most.
//!
//! `render` works each plant out in the console's arithmetic, sorts them all
//! by distance, and gives them out one by one: at 3x and 300% that was 5 ms a
//! frame, and as much again to hand the GPU a draw a plant, the models
//! alternating down the sorted list (Slagbreath 8042, 7858). The plants the
//! game itself never draws need neither. Here:
//!
//! - each swatch's roots and spheres are kept as plain floats, a column each
//!   (`Patch`), tested against the radius and the view several at a time;
//! - the plants `SORTED` or farther are not sorted but put in rings by
//!   distance (`ring`), each a twentieth deeper than the one inside it, the
//!   farthest ring first, and in a ring model by model: a model's plants in a
//!   ring are one draw;
//! - the nearer ones are sorted and drawn over those, farthest first, as the
//!   game draws them;
//! - a plant's lean (Foliage Reacts) is worked out only in the swatches a
//!   body stands near, or where one still eases back.
//!
//! Which plants are drawn, how faded and how grown in are `render`'s
//! (tests/flora_field.rs). At the game's density and distance nothing here
//! runs: `render` draws those, in the game's order.

use crate::flora::System;
use crate::fpu::Model;
use std::ops::Range;

/// A body the plants lean from (Foliage Reacts): where its feet are and how
/// far round it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    pub at: [f32; 3],
    pub reach: f32,
}

/// A plant's lean at its most: its top this many of its heights to the side
/// (about 35 degrees).
pub const LEAN_MOST: f32 = 0.7;
/// How far past a body's reach the plants still feel it (their own spread).
const SPREAD: f32 = 1.0;
/// A body this far above or below a plant's root leaves it (on a bridge, a
/// roof, a ledge).
const OVER: f32 = 5.0;
/// The ease's time constants, in seconds: quick to lean, slower back.
const EASE_IN: f32 = 0.08;
const EASE_OUT: f32 = 0.6;

/// The lean a plant rooted at `root` takes from `movers` (x and z, in its
/// heights): away from each body within its reach and `SPREAD`, by
/// smoothstep of how near (all of `LEAN_MOST` at its feet), summed and held
/// to `LEAN_MOST`.
pub fn lean(root: [f32; 3], movers: &[Mover]) -> [f32; 2] {
    let mut l = [0.0f32; 2];
    for m in movers {
        if (root[1] - m.at[1]).abs() > OVER {
            continue;
        }
        let (dx, dz) = (root[0] - m.at[0], root[2] - m.at[2]);
        let r = m.reach + SPREAD;
        let d = (dx * dx + dz * dz).sqrt();
        if d >= r {
            continue;
        }
        let t = 1.0 - d / r;
        let k = LEAN_MOST * t * t * (3.0 - 2.0 * t);
        // right under it: away along x
        let (ux, uz) = if d > 1e-4 { (dx / d, dz / d) } else { (1.0, 0.0) };
        l[0] += ux * k;
        l[1] += uz * k;
    }
    let n = (l[0] * l[0] + l[1] * l[1]).sqrt();
    if n > LEAN_MOST {
        l = [l[0] * LEAN_MOST / n, l[1] * LEAN_MOST / n];
    }
    l
}

/// `now` eased toward `to` over `dt` seconds: at `EASE_IN` while leaning
/// further, at `EASE_OUT` on the way back; upright once it all but is.
pub fn ease(now: [f32; 2], to: [f32; 2], dt: f32) -> [f32; 2] {
    let n2 = |v: [f32; 2]| v[0] * v[0] + v[1] * v[1];
    let tau = if n2(to) > n2(now) { EASE_IN } else { EASE_OUT };
    let a = 1.0 - (-dt.max(0.0) / tau).exp();
    let l = [now[0] + (to[0] - now[0]) * a, now[1] + (to[1] - now[1]) * a];
    if to == [0.0, 0.0] && l[0].abs() < 1e-3 && l[1].abs() < 1e-3 { [0.0, 0.0] } else { l }
}

/// A plant's instance matrix (column-major: the columns its local x, y, z
/// in the world and its root) leaning by `l`: its up column sheared toward
/// (l.x, 0, l.z) by its own length and shortened back to that length, so a
/// vertex moves by its height times the lean, the root stays and the plant
/// keeps its height along its stem. No lean: the matrix as it was, to the bit.
pub fn bent(mut cols: [[f32; 4]; 4], l: [f32; 2]) -> [[f32; 4]; 4] {
    if l == [0.0, 0.0] {
        return cols;
    }
    let up = cols[1];
    let len = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
    let s = 1.0 / (1.0 + l[0] * l[0] + l[1] * l[1]).sqrt();
    cols[1] = [(up[0] + l[0] * len) * s, up[1] * s, (up[2] + l[1] * len) * s, up[3]];
    cols
}

/// A plant's key: where it stands, to the bit.
pub fn key(root: [f32; 3]) -> u64 {
    let [x, y, z] = root.map(|v| v.to_bits() as u64);
    x ^ z.rotate_left(32) ^ y.rotate_left(16)
}

/// A swatch's plants as plain floats, a column each.
#[derive(Default)]
struct Patch {
    /// The swatch's (`flora::Swatch::made`), and its slot in the grid now.
    made: u32,
    slot: usize,
    /// Round every plant's sphere and root.
    lo: [f32; 3],
    hi: [f32; 3],
    root: [Vec<f32>; 3],
    ball: [Vec<f32>; 4],
    /// Each plant's model, in `Field::prims`.
    model: Vec<u16>,
    /// Each plant's lean, once one of them has any (`leaning`).
    lean: Vec<[f32; 2]>,
    leaning: bool,
    /// Not drawn yet: its plants begin at their lean, not upright.
    fresh: bool,
}

impl Patch {
    fn len(&self) -> usize {
        self.model.len()
    }

    /// The squared distance from `at` to the box.
    fn away2(&self, at: [f32; 3]) -> f32 {
        (0..3).map(|k| at[k] - at[k].clamp(self.lo[k], self.hi[k])).map(|d| d * d).sum()
    }

    /// The box against a plane (its normal inward): how far in its nearest
    /// and its farthest corners are.
    fn span(&self, p: &[f32; 4]) -> (f32, f32) {
        let (mut least, mut most) = (p[3], p[3]);
        for k in 0..3 {
            let (a, b) = (p[k] * self.lo[k], p[k] * self.hi[k]);
            least += a.min(b);
            most += a.max(b);
        }
        (least, most)
    }
}

/// One plant to draw.
struct Pick {
    patch: u16,
    model: u16,
    plant: u32,
    ring: u32,
    dist: f32,
    /// Where it goes among its model's.
    slot: u32,
}

/// What is drawn of one model this frame: each plant's instance matrix, and
/// its fade as an instance's static light (its alpha).
#[derive(Default)]
pub struct Stand {
    pub places: Vec<[[f32; 4]; 4]>,
    pub fades: Vec<[f32; 4]>,
}

/// The plants of a grid (`flora::System`) and this frame's of them.
#[derive(Default)]
pub struct Field {
    patches: Vec<Patch>,
    /// The models' prim buffers, by the index a patch has them by, and this
    /// frame's of each.
    prims: Vec<i32>,
    stands: Vec<Stand>,
    runs: Vec<(usize, Range<u32>)>,
    /// The ring at each `STEP` out, to the radius it was made for.
    rings: (f32, Vec<u32>),
    // (kept for their room)
    near: Vec<(f32, u16)>,
    outside: Vec<f32>,
    away: Vec<f32>,
    /// This frame's: the plants in rings, and those nearer than `SORTED`.
    picks: Vec<Pick>,
    close: Vec<Pick>,
    count: Vec<u32>,
}

/// Nearer than this the plants are drawn farthest first, one by one. They are
/// blended with no depth written, so a plant drawn out of its place covers a
/// nearer one; in rings, which ring a plant is in changes as the camera goes
/// round the player, and plants flickered (Slagbreath petition 8214). Farther,
/// they are small enough that it does not show.
pub const SORTED: f32 = 25.0;

/// To here a ring is `NEAR_RING` deep, then each a twentieth deeper than the
/// one inside it.
const NEAR: f32 = 10.0;
const NEAR_RING: f32 = 0.5;
const DEEPER: f32 = 1.05;
/// The rings are read off a table this fine.
const STEP: f32 = 0.25;

/// The ring `dist` is in, from the eye out.
pub fn ring(dist: f32) -> u32 {
    if dist < NEAR { (dist / NEAR_RING) as u32 } else { (NEAR / NEAR_RING) as u32 + ((dist / NEAR).ln() / DEEPER.ln()) as u32 }
}

impl Field {
    /// Every plant let go.
    pub fn clear(&mut self) {
        self.patches.clear();
        self.prims.clear();
        self.stands.clear();
        self.runs.clear();
    }

    /// Follows the grid: a patch for each swatch grown since, none for one gone.
    fn follow<M: Model>(&mut self, sys: &System<M>) {
        for p in &mut self.patches {
            p.slot = usize::MAX;
        }
        for (slot, s) in sys.swatches.iter().enumerate() {
            let Some(s) = s else { continue };
            if let Some(p) = self.patches.iter_mut().find(|p| p.made == s.made) {
                p.slot = slot;
                continue;
            }
            let mut p = Patch { made: s.made, slot, lo: [f32::MAX; 3], hi: [f32::MIN; 3], fresh: true, ..Default::default() };
            for i in &s.insts {
                let at = i.world.m[3];
                let (root, c, r) = ([at.x.0, at.y.0, at.z.0], [i.sphere.c.x.0, i.sphere.c.y.0, i.sphere.c.z.0], i.sphere.r.0);
                for k in 0..3 {
                    p.root[k].push(root[k]);
                    p.ball[k].push(c[k]);
                    p.lo[k] = p.lo[k].min(root[k]).min(c[k] - r);
                    p.hi[k] = p.hi[k].max(root[k]).max(c[k] + r);
                }
                p.ball[3].push(r);
                let m = self.prims.iter().position(|&x| x == i.prim).unwrap_or_else(|| {
                    self.prims.push(i.prim);
                    self.prims.len() - 1
                });
                p.model.push(m as u16);
            }
            self.patches.push(p);
        }
        self.patches.retain(|p| p.slot != usize::MAX);
        self.stands.resize_with(self.prims.len(), Stand::default);
    }

    /// The plants' leans `dt` seconds on: from `movers`, or with none
    /// (Foliage Reacts off) every plant upright.
    fn sway(&mut self, movers: Option<&[Mover]>, dt: f32) {
        for p in &mut self.patches {
            let Some(movers) = movers else {
                p.lean.clear();
                (p.leaning, p.fresh) = (false, false);
                continue;
            };
            let fresh = std::mem::take(&mut p.fresh);
            let feels = |m: &&Mover| {
                let r = m.reach + SPREAD;
                (0..3).all(|k| {
                    let r = if k == 1 { OVER } else { r };
                    m.at[k] > p.lo[k] - r && m.at[k] < p.hi[k] + r
                })
            };
            let near: Vec<Mover> = movers.iter().filter(feels).copied().collect();
            if near.is_empty() && !p.leaning {
                continue;
            }
            p.lean.resize(p.model.len(), [0.0; 2]);
            p.leaning = false;
            for (i, l) in p.lean.iter_mut().enumerate() {
                let to = lean([p.root[0][i], p.root[1][i], p.root[2][i]], &near);
                *l = if fresh { to } else { ease(*l, to, dt) };
                p.leaning |= *l != [0.0, 0.0];
            }
        }
    }

    /// The plants of `sys` drawn from `eye` through `planes` (the view's six,
    /// normals inward): those within its radius that the view keeps and `keep`
    /// takes (by their `key`), `drawn_most` at most, the nearest swatches'
    /// first. Each faded, grown in and leaning.
    pub fn frame<M: Model>(&mut self, sys: &System<M>, planes: &[[f32; 4]; 6], eye: [f32; 3], keep: Option<&dyn Fn(u64) -> bool>, movers: Option<&[Mover]>, dt: f32) {
        self.follow(sys);
        self.sway(movers, dt);
        let r = sys.radius().0;
        if self.rings.0 != r {
            self.rings = (r, (0..=(r / STEP) as usize + 1).map(|k| ring(k as f32 * STEP)).collect());
        }
        let models = self.prims.len();
        self.count.clear();
        self.count.resize((self.rings.1.last().copied().unwrap_or(0) as usize + 1) * models, 0);
        self.near.clear();
        for (k, p) in self.patches.iter().enumerate() {
            if p.len() == 0 {
                continue; // bare ground: it has no box
            }
            let away2 = p.away2(eye);
            if away2 < r * r && planes.iter().all(|pl| p.span(pl).1 >= 0.0) {
                self.near.push((away2, k as u16));
            }
        }
        self.near.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.picks.clear();
        self.close.clear();
        let most = sys.drawn_most();
        'full: for &(_, k) in &self.near {
            let p = &self.patches[k as usize];
            let n = p.len();
            // each plant's sphere past a plane of the view, by the most of
            // them; and how far off its root is
            self.outside.clear();
            self.outside.resize(n, 0.0);
            let out = &mut self.outside[..n];
            for pl in planes {
                if p.span(pl).0 >= 0.0 {
                    continue; // all of it inside
                }
                let (x, y, z, r) = (&p.ball[0][..n], &p.ball[1][..n], &p.ball[2][..n], &p.ball[3][..n]);
                for i in 0..n {
                    let past = -(pl[0] * x[i] + pl[1] * y[i] + pl[2] * z[i] + pl[3]) - r[i];
                    out[i] = if past > out[i] { past } else { out[i] };
                }
            }
            self.away.clear();
            self.away.resize(n, 0.0);
            let away = &mut self.away[..n];
            let (x, y, z) = (&p.root[0][..n], &p.root[1][..n], &p.root[2][..n]);
            for i in 0..n {
                let (dx, dy, dz) = (eye[0] - x[i], eye[1] - y[i], eye[2] - z[i]);
                away[i] = dx * dx + dy * dy + dz * dz;
            }
            for i in 0..n {
                if out[i] > 0.0 || away[i] >= r * r || keep.is_some_and(|keep| !keep(key([x[i], y[i], z[i]]))) {
                    continue;
                }
                if self.picks.len() + self.close.len() >= most {
                    break 'full;
                }
                let dist = away[i].sqrt();
                let model = p.model[i];
                if dist < SORTED {
                    self.close.push(Pick { patch: k, model, plant: i as u32, ring: 0, dist, slot: 0 });
                    continue;
                }
                let ring = self.rings.1[(dist / STEP) as usize];
                self.count[ring as usize * models + model as usize] += 1;
                self.picks.push(Pick { patch: k, model, plant: i as u32, ring, dist, slot: 0 });
            }
        }
        // the farthest ring first, in a ring model by model: where each
        // begins among its model's, and the runs they are drawn in
        self.runs.clear();
        let mut at = vec![0u32; models];
        for row in self.count.chunks_exact_mut(models.max(1)).rev() {
            for (m, c) in row.iter_mut().enumerate().filter(|(_, c)| **c > 0) {
                let from = at[m];
                at[m] += *c;
                match self.runs.last_mut() {
                    Some((was, r)) if *was == m => r.end = at[m],
                    _ => self.runs.push((m, from..at[m])),
                }
                *c = from;
            }
        }
        for k in &mut self.picks {
            let next = &mut self.count[k.ring as usize * models + k.model as usize];
            k.slot = *next;
            *next += 1;
        }
        // the near ones over them, farthest first: each after its model's
        // before it, one run while the model stays the same
        self.close.sort_by(|a, b| b.dist.total_cmp(&a.dist));
        for k in &mut self.close {
            let m = k.model as usize;
            k.slot = at[m];
            at[m] += 1;
            match self.runs.last_mut() {
                Some((was, r)) if *was == m => r.end = at[m],
                _ => self.runs.push((m, k.slot..at[m])),
            }
        }
        for (s, &n) in self.stands.iter_mut().zip(&at) {
            s.places.resize(n as usize, [[0.0; 4]; 4]);
            s.fades.resize(n as usize, [0.0; 4]);
        }
        let farther = sys.distance() != crate::flora::DISTANCE_RETAIL;
        let q = r * 0.25;
        for k in self.picks.iter().chain(&self.close) {
            let p = &self.patches[k.patch as usize];
            let Some(i) = sys.swatches[p.slot].as_ref().and_then(|s| s.insts.get(k.plant as usize)) else { continue };
            let mut cols = i.world.to_cols();
            // whole to a quarter of the radius, gone at it (`render`'s); and
            // farther than the game's, the outer quarter grown in
            let fade = if k.dist > q { (1.0 - (k.dist - q) / (r - q)).max(0.0) } else { 1.0 };
            if farther && k.dist > r - q {
                let t = ((r - k.dist) / q).max(0.0);
                let g = t * t * (3.0 - 2.0 * t);
                for c in &mut cols[..3] {
                    for v in &mut c[..3] {
                        *v *= g;
                    }
                }
            }
            if p.leaning {
                cols = bent(cols, p.lean[k.plant as usize]);
            }
            let s = &mut self.stands[k.model as usize];
            s.places[k.slot as usize] = cols;
            s.fades[k.slot as usize] = [0.0, 0.0, 0.0, fade];
        }
    }

    /// The runs to draw, farthest first: an index into `stands`, and which of
    /// its plants.
    pub fn runs(&self) -> &[(usize, Range<u32>)] {
        &self.runs
    }

    /// This frame's plants, by their models' prim buffers; a model may have none.
    pub fn stands(&self) -> impl Iterator<Item = (i32, &Stand)> {
        self.prims.iter().copied().zip(&self.stands)
    }

    /// How many plants are drawn, and how many of all lean.
    pub fn drawn(&self) -> (usize, usize) {
        (self.picks.len() + self.close.len(), self.patches.iter().filter(|p| p.leaning).flat_map(|p| &p.lean).filter(|l| **l != [0.0, 0.0]).count())
    }
}
