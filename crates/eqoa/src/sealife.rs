//! Underwater Life (Options > Extended > Graphics > Effects; drawn by
//! `render::sealife`): schools of fish and lone ones, plants that sway, and
//! crabs, starfish and the like on the bottom, in the sea, the rivers and the
//! ponds round the eye. A look only, made up here alone: none of it is an
//! actor, so none can be targeted or bumped into, nothing is sent, and the
//! server knows of none of it. Off, nothing of it is made or run.
//!
//! - `Bed`: where there is water round the eye and how deep, asked of the
//!   world a few places a frame. Water too small for life (a fountain, a
//!   well) has none, nor has lava, slime or mud.
//! - The plants and what sits still: by the place alone, so they are the same
//!   every time and for everyone.
//! - The fish: a school keeps together, each fish a little from the next, and
//!   wanders from place to place. One who comes near sends them off; a while
//!   after, they gather again. They are moved 30 times a second whatever the
//!   display's rate, and drawn between two of those.

mod art;

use art::{Shape, Skin, noise};
use glam::{Vec2, Vec3, Vec3Swizzles, Vec4};
use render::sealife::{Body, Life, moves};
use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use vi::coll::{CollRay, EnvRay};
use vi::fpu::Ee;
use vi::scene::{Filter, FilterKind};
use vi::vect::Vect3;
use vi::world::World;

pub use art::art;

/// Underwater Life's steps (`ClientOptions::underwater_life`).
pub const OFF: u8 = 0;
pub const FULL: u8 = 2;

/// A cell of the bed's map, in units, and its cells each way.
const CELL: f32 = 4.0;
const N: i32 = 44;
/// Places asked of the world a frame while some are not known, plants'
/// included; and a second once all are.
const ASKS: usize = 26;
const AGAIN: f32 = 30.0;
/// How far under its surface the water's bottom is looked for.
const DEEPEST: f32 = 70.0;
/// The water joined together that is enough for life, in cells (a fountain
/// is a few), and how deep it must be for plants and for fish.
const ROOM: usize = 22;
const WET: f32 = 0.7;
const SWIMS: f32 = 1.7;
/// How far life is drawn, and the last of it, where it comes in from nothing.
const SEEN: f32 = 74.0;
const COMES: f32 = 16.0;
/// Past this the kelp is drawn with fewer, wider leaves.
const FAR: f32 = 30.0;
/// A step of the fishes' time, and the most in a frame.
const STEP: f32 = 1.0 / 30.0;
const MOST_STEPS: usize = 4;
/// How near a swimmer may come before the fish go, and how long it takes them
/// to settle (s).
const SHY: f32 = 4.4;
const SETTLES: f32 = 2.4;
/// The most a fish goes up or down in a step.
const RISES: f32 = 0.35;
const WATER: u32 = 1;
/// The swamps (Tunaria's 2000-unit zones, by column and row: the Fog Marsh,
/// the Brog Fens, and from Cazic-Thule to Grobb): what stands there is foul,
/// and has no life; the sea at their shores has.
const SWAMPS: [[i32; 2]; 11] = [[4, 7], [7, 11], [7, 15], [8, 15], [9, 14], [9, 15], [10, 14], [10, 15], [11, 14], [11, 15], [12, 15]];

/// Whether (x, z) is in a swamp of `world`.
fn swamp(world: Option<i32>, x: f32, z: f32) -> bool {
    world.is_none_or(|w| w == 0) && SWAMPS.contains(&[x, z].map(|v| (v / 2000.0).floor() as i32))
}

/// What is known of a cell: none of it wet, or its surface, its bottom, and
/// whether it is the sea's.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    level: f32,
    floor: f32,
    salt: bool,
    /// a swamp's
    foul: bool,
    /// enough water joined to it
    roomy: bool,
}

impl Spot {
    fn deep(&self) -> f32 {
        self.level - self.floor
    }
}

/// The water at (x, z) near the height `y`: its surface and its bottom.
/// `Some(None)` where there is none, `None` where the zone is not in yet.
fn sound(world: &mut World<Ee>, x: f32, y: f32, z: f32) -> Option<Option<(f32, f32)>> {
    let (top, low) = (Vect3::of(x, y + 90.0, z), Vect3::of(x, y - 130.0, z));
    let mut r = CollRay::default();
    r.init(top, low);
    let ground = world.collide_ray(&mut r, &mut Filter::new(FilterKind::Scene, -1)).then(|| r.hit_point().y.0);
    let mut e = EnvRay::default();
    e.init(top, low, 0xF);
    let level = world.collide_env(&mut e).then(|| e.hit_point().y.0);
    let Some(level) = level else { return ground.map(|_| None) };
    if ground.is_some_and(|g| g > level - 0.05) || world.env_flags(&Vect3::of(x, level - 0.1, z)) != WATER {
        return Some(None);
    }
    Some(Some((level, ground.map_or(level - DEEPEST, |g| g.max(level - DEEPEST)))))
}

fn place(c: [i32; 2]) -> usize {
    (c[1].rem_euclid(N) * N + c[0].rem_euclid(N)) as usize
}

fn cell_of(x: f32, z: f32) -> [i32; 2] {
    [x, z].map(|v| (v / CELL).floor() as i32)
}

/// The water round the eye.
struct Bed {
    /// each cell's own place, and what is there
    known: Vec<Option<([i32; 2], Option<Spot>)>>,
    order: Vec<[i32; 2]>,
    mid: Option<[i32; 2]>,
    settled: bool,
    round: usize,
    owed: f32,
    /// cells fish can swim in, and whether any of the sea is there
    swimmable: Vec<[i32; 2]>,
    changed: bool,
    /// cells that gave no answer (nothing is there, or not in yet), asked
    /// again in turn; and those found other than they were
    later: VecDeque<[i32; 2]>,
    other: Vec<[i32; 2]>,
}

impl Default for Bed {
    fn default() -> Self {
        let mut order: Vec<[i32; 2]> = (-N / 2..N / 2).flat_map(|z| (-N / 2..N / 2).map(move |x| [x, z])).collect();
        order.sort_by_key(|[x, z]| x * x + z * z);
        Bed { known: vec![None; (N * N) as usize], order, mid: None, settled: false, round: 0, owed: 0.0, swimmable: Vec::new(), changed: false, later: VecDeque::new(), other: Vec::new() }
    }
}

impl Bed {
    fn cell(&self, c: [i32; 2]) -> Option<Spot> {
        self.known[place(c)].filter(|k| k.0 == c).and_then(|k| k.1)
    }

    fn spot(&self, x: f32, z: f32) -> Option<Spot> {
        self.cell(cell_of(x, z))
    }

    /// The bottom at (x, z), between the cells' middles: the highest of a
    /// shore's, so nothing goes by less.
    fn floor(&self, x: f32, z: f32) -> Option<(f32, Spot)> {
        let here = self.spot(x, z)?;
        let g = Vec2::new(x, z) / CELL - 0.5;
        let (c, f) = (g.floor(), g - g.floor());
        let at = |i: i32, j: i32| self.cell([c.x as i32 + i, c.y as i32 + j]).map_or(here.level, |s| s.floor);
        let (a, b) = (at(0, 0) * (1.0 - f.x) + at(1, 0) * f.x, at(0, 1) * (1.0 - f.x) + at(1, 1) * f.x);
        Some((a * (1.0 - f.y) + b * f.y, here))
    }

    /// Looks at some of what is round `at`, `sound` answering for a place;
    /// what is left of `asks`.
    fn look(&mut self, at: Vec3, dt: f32, sea: Option<f32>, land: Option<i32>, mut asks: usize, mut sound: impl FnMut(f32, f32) -> Option<Option<(f32, f32)>>) -> usize {
        let mid = cell_of(at.x, at.z);
        let (mut later, other) = (std::mem::take(&mut self.later), &mut self.other);
        let mut ask = |known: &mut Vec<Option<([i32; 2], Option<Spot>)>>, later: &mut VecDeque<[i32; 2]>, c: [i32; 2]| {
            let found = sound((c[0] as f32 + 0.5) * CELL, (c[1] as f32 + 0.5) * CELL);
            let old = known[place(c)].filter(|k| k.0 == c);
            if found.is_none() {
                later.push_back(c);
            }
            let new = Some((c, found.flatten().map(|(level, floor)| Spot { level, floor, salt: sea.is_some_and(|l| (l - level).abs() < 1.0), foul: swamp(land, (c[0] as f32 + 0.5) * CELL, (c[1] as f32 + 0.5) * CELL), roomy: old.and_then(|o| o.1).is_some_and(|o| o.roomy) })));
            if let (Some((_, Some(a))), Some((_, b))) = (old, new)
                && b.is_none_or(|b| (a.level - b.level).abs() > 0.3 || (a.floor - b.floor).abs() > 0.3 || (a.salt, a.foul) != (b.salt, b.foul))
            {
                other.push(c);
            }
            known[place(c)] = new;
            new != old
        };
        if self.mid != Some(mid) {
            (self.mid, self.settled) = (Some(mid), false);
        }
        let first = asks;
        if !self.settled {
            self.settled = true;
            for o in &self.order {
                let c = [mid[0] + o[0], mid[1] + o[1]];
                if self.known[place(c)].is_some_and(|k| k.0 == c) {
                    continue;
                }
                if asks == 0 {
                    self.settled = false;
                    break;
                }
                asks -= 1;
                self.changed |= ask(&mut self.known, &mut later, c);
            }
        }
        if asks == first {
            for _ in 0..later.len().min(4) {
                let Some(c) = later.pop_front() else { break };
                if asks > 0 && self.known[place(c)].is_some_and(|k| k.0 == c && k.1.is_none()) {
                    asks -= 1;
                    self.changed |= ask(&mut self.known, &mut later, c);
                }
            }
            self.owed = (self.owed + AGAIN * dt).min(8.0);
            while self.owed >= 1.0 && asks > 0 {
                self.owed -= 1.0;
                asks -= 1;
                let o = self.order[self.round % self.order.len()];
                self.round = (self.round + 1) % self.order.len();
                self.changed |= ask(&mut self.known, &mut later, [mid[0] + o[0], mid[1] + o[1]]);
            }
        }
        later.truncate((N * N) as usize);
        self.later = later;
        asks
    }

    /// Which water is large enough for life: each pool's cells counted, one
    /// that runs off the map taken as large.
    fn measure(&mut self) {
        let Some(mid) = self.mid else { return };
        self.changed = false;
        self.swimmable.clear();
        let corner = [mid[0] - N / 2, mid[1] - N / 2];
        let mut pool = vec![0u16; (N * N) as usize];
        let mut pools = vec![(0usize, false)];
        let mut ask = Vec::new();
        for i in 0..(N * N) as usize {
            let of = |i: usize| [corner[0] + i as i32 % N, corner[1] + i as i32 / N];
            if pool[i] != 0 || self.cell(of(i)).is_none() {
                continue;
            }
            let id = pools.len() as u16;
            pools.push((0, false));
            pool[i] = id;
            ask.push(i);
            while let Some(j) = ask.pop() {
                let (x, z) = (j as i32 % N, j as i32 / N);
                let p = &mut pools[id as usize];
                p.0 += 1;
                p.1 |= x == 0 || z == 0 || x == N - 1 || z == N - 1;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (x, z) = (x + dx, z + dz);
                    if (0..N).contains(&x) && (0..N).contains(&z) {
                        let k = (z * N + x) as usize;
                        if pool[k] == 0 && self.cell(of(k)).is_some() {
                            pool[k] = id;
                            ask.push(k);
                        }
                    }
                }
            }
        }
        for i in 0..(N * N) as usize {
            let c = [corner[0] + i as i32 % N, corner[1] + i as i32 / N];
            let (cells, runs_off) = pools[pool[i] as usize];
            if let Some((_, Some(s))) = self.known[place(c)].as_mut().filter(|k| k.0 == c) {
                s.roomy = (cells >= ROOM || runs_off && cells >= ROOM / 2) && (s.salt || !s.foul);
                if s.roomy && s.deep() >= SWIMS {
                    self.swimmable.push(c);
                }
            }
        }
    }
}

/// Chances, the same every time.
#[derive(Clone)]
struct Rand(Cell<u32>);

impl Rand {
    fn of(c: [i32; 2], salt: u32) -> Rand {
        let h = (c[0] as u32).wrapping_mul(0x9E37_79B1) ^ (c[1] as u32).wrapping_mul(0x85EB_CA77) ^ salt.wrapping_mul(0x27D4_EB2F);
        let r = Rand(Cell::new((h ^ h >> 15).wrapping_mul(0x2C1B_3C6D) | 1));
        r.next();
        r
    }

    fn next(&self) -> f32 {
        let mut n = self.0.get();
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        self.0.set(n);
        (n >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }

    /// Any way, of length 1.
    fn way(&self) -> Vec2 {
        let (s, c) = (self.next() * std::f32::consts::TAU).sin_cos();
        Vec2::new(s, c)
    }
}

/// What stands still: a plant, a starfish.
#[derive(Clone, Copy)]
struct Set {
    shape: Shape,
    body: Body,
    /// how large it is round its middle, for the view
    round: f32,
    /// the lighter setting has it too
    always: bool,
}

/// The way the water runs past the plants (`sealife.wgsl`'s surge is along it).
const STREAM: Vec2 = Vec2::new(0.86, 0.51);

/// The plants of a cell, `s` what is there: what grows and how much, by the
/// place. (x, z, and the thing, its height not known yet.)
fn growth(c: [i32; 2], s: &Spot) -> Vec<Set> {
    let mut out = Vec::new();
    if !s.roomy || s.deep() < WET || s.deep() >= DEEPEST {
        return out;
    }
    let r = Rand::of(c, 1);
    let mid = Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5) * CELL;
    // groves and meadows, with bare sand between
    let grove = noise(mid / 31.0, 101) * 0.65 + noise(mid / 11.0, 102) * 0.35;
    let meadow = noise(mid / 23.0, 103) * 0.6 + noise(mid / 8.0, 104) * 0.4;
    let reef = noise(mid / 19.0, 105) * 0.6 + noise(mid / 7.0, 106) * 0.4;
    let deep = s.deep();
    let mut put = |r: &Rand, shape: Shape, skin: Skin, size: f32, tall: f32, tint: Vec3, sway: f32, always: bool| {
        let (x, z) = (mid.x + r.range(-0.5, 0.5) * CELL, mid.y + r.range(-0.5, 0.5) * CELL);
        // (kelp streams with the water, the one way; the rest stands any way)
        let way = if shape == Shape::Kelp { (STREAM + r.way() * 0.45).normalize() } else { r.way() };
        let shade = r.range(0.82, 1.14);
        let hue = Vec3::new(r.range(0.93, 1.07), 1.0, r.range(0.93, 1.07));
        let kind = if sway > 0.0 { moves::PLANT } else { moves::STILL };
        out.push(Set {
            shape,
            body: Body { at: [x, s.floor, z], size, ahead: [way.x, 0.0, way.y], tall, tint: (tint * shade * hue).extend(1.0).to_array(), motion: [r.next() * 6.28, sway, 0.0, kind], look: [skin as usize as f32, 0.0, r.next(), 0.0] },
            round: size * tall.max(1.0),
            always,
        });
    };
    if s.salt {
        if grove > 0.60 && deep > 4.5 {
            // as tall as the water lets it, a little short of the surface
            for k in 0..1 + (r.next() * (1.0 + (grove - 0.60) * 18.0)) as usize {
                let size = r.range(0.95, 1.35);
                let tall = (deep * r.range(0.55, 0.90)).min(15.0) / size;
                put(&r, Shape::Kelp, Skin::Leaf, size, tall, Vec3::new(1.05, 1.05, 0.9), 0.20, k == 0);
            }
        }
        if meadow > 0.50 && deep < 24.0 {
            for k in 0..2 + (r.next() * 5.0 * ((meadow - 0.50) * 6.0).min(1.0)) as usize {
                let size = r.range(0.75, 1.25);
                put(&r, Shape::Grass, Skin::Grass, size, r.range(0.8, 1.35), Vec3::new(0.9, 1.05, 0.95), 0.30, k < 2);
            }
        }
        if reef > 0.54 && deep > 2.5 {
            for k in 0..1 + (r.next() * 2.6) as usize {
                let pick = r.next();
                let hue = [Vec3::new(0.86, 0.30, 0.42), Vec3::new(0.62, 0.34, 0.78), Vec3::new(0.95, 0.60, 0.22), Vec3::new(0.90, 0.82, 0.62)][(r.next() * 3.99) as usize];
                if pick < 0.40 {
                    put(&r, Shape::Fan, Skin::Fan, r.range_size(0.8, 1.7), 1.0, hue, 0.10, k == 0);
                } else if pick < 0.72 {
                    put(&r, Shape::Anemone, Skin::Flesh, r.range_size(0.45, 0.85), 1.0, hue.lerp(Vec3::ONE, 0.25), 0.22, k == 0);
                } else {
                    put(&r, Shape::Weed, Skin::Leaf, r.range_size(0.6, 1.1), 1.0, Vec3::new(1.15, 0.55, 0.60), 0.26, k == 0);
                }
            }
        }
        // here and there on the sand
        if r.next() < 0.09 {
            let hue = [Vec3::new(0.95, 0.42, 0.18), Vec3::new(0.80, 0.26, 0.30), Vec3::new(0.52, 0.36, 0.72), Vec3::new(0.93, 0.76, 0.46)][(r.next() * 3.99) as usize];
            put(&r, Shape::Star, Skin::Star, r.range_size(0.34, 0.62), 1.0, hue, 0.0, true);
        }
        if reef > 0.50 && r.next() < 0.10 {
            put(&r, Shape::Urchin, Skin::Spines, r.range_size(0.34, 0.60), 1.0, Vec3::new(0.30, 0.18, 0.36), 0.0, true);
        }
        if r.next() < 0.06 {
            put(&r, Shape::Shell, Skin::Shell, r.range_size(0.35, 0.65), 1.0, Vec3::new(1.05, 0.88, 0.76), 0.0, true);
        }
    } else {
        // a river's and a pond's: weed and long grass, nothing of the sea
        if meadow > 0.50 {
            for k in 0..2 + (r.next() * 4.0) as usize {
                let size = r.range_size(0.8, 1.2);
                let tall = (r.range(0.9, 2.1)).min(deep * 0.8 / size);
                put(&r, Shape::Grass, Skin::Grass, size, tall, Vec3::new(0.95, 1.0, 0.72), 0.26, k < 2);
            }
        }
        if grove > 0.55 && deep > 1.4 {
            for k in 0..1 + (r.next() * 2.0) as usize {
                let size = r.range_size(0.7, 1.2);
                put(&r, Shape::Weed, Skin::Leaf, size, r.range(0.9, 1.5).min(deep * 0.75 / size), Vec3::new(0.62, 1.05, 0.70), 0.24, k == 0);
            }
        }
        if r.next() < 0.05 {
            put(&r, Shape::Shell, Skin::Shell, r.range_size(0.22, 0.38), 1.0, Vec3::new(0.72, 0.66, 0.50), 0.0, true);
        }
    }
    out
}

impl Rand {
    /// `range`, the larger the rarer.
    fn range_size(&self, a: f32, b: f32) -> f32 {
        let q = self.next();
        a + (b - a) * q * q
    }
}

/// A kind of fish.
struct Kind {
    shape: Shape,
    skin: Skin,
    /// how many together, and how large each, in units
    many: [f32; 2],
    size: [f32; 2],
    /// how fast they go at their ease, and how far apart they keep (of their size)
    pace: f32,
    apart: f32,
    /// where they keep in the water: 0 the bottom, 1 the surface
    keeps: [f32; 2],
    /// the sea's, or a river's and a pond's; the least water they want
    salt: bool,
    deep: f32,
    /// how often they are met, beside the rest
    often: f32,
    shine: f32,
}

const KINDS: &[Kind] = &[
    Kind { shape: Shape::Slim, skin: Skin::Sardine, many: [34.0, 60.0], size: [0.52, 0.66], pace: 1.9, apart: 1.35, keeps: [0.45, 0.85], salt: true, deep: 5.0, often: 1.3, shine: 0.7 },
    Kind { shape: Shape::Deep, skin: Skin::Tang, many: [12.0, 24.0], size: [0.66, 0.86], pace: 1.4, apart: 1.7, keeps: [0.15, 0.5], salt: true, deep: 3.5, often: 1.0, shine: 0.25 },
    Kind { shape: Shape::Deep, skin: Skin::Banded, many: [5.0, 11.0], size: [0.48, 0.62], pace: 0.7, apart: 1.9, keeps: [0.04, 0.22], salt: true, deep: 2.5, often: 0.9, shine: 0.15 },
    Kind { shape: Shape::Disc, skin: Skin::Butterfly, many: [3.0, 7.0], size: [0.66, 0.86], pace: 0.7, apart: 2.2, keeps: [0.08, 0.35], salt: true, deep: 3.0, often: 0.9, shine: 0.2 },
    Kind { shape: Shape::Heavy, skin: Skin::Grouper, many: [1.0, 1.0], size: [1.5, 2.1], pace: 0.6, apart: 2.0, keeps: [0.05, 0.2], salt: true, deep: 6.0, often: 0.5, shine: 0.1 },
    Kind { shape: Shape::Long, skin: Skin::Barracuda, many: [1.0, 3.0], size: [2.0, 2.8], pace: 1.3, apart: 1.3, keeps: [0.5, 0.8], salt: true, deep: 6.0, often: 0.5, shine: 0.6 },
    Kind { shape: Shape::Ray, skin: Skin::Ray, many: [1.0, 2.0], size: [2.6, 3.6], pace: 1.2, apart: 1.6, keeps: [0.12, 0.6], salt: true, deep: 8.0, often: 0.25, shine: 0.1 },
    Kind { shape: Shape::Jelly, skin: Skin::Jelly, many: [3.0, 7.0], size: [0.8, 1.4], pace: 0.16, apart: 3.4, keeps: [0.4, 0.85], salt: true, deep: 9.0, often: 0.18, shine: 0.5 },
    Kind { shape: Shape::Slim, skin: Skin::Minnow, many: [14.0, 28.0], size: [0.3, 0.4], pace: 0.9, apart: 1.5, keeps: [0.3, 0.8], salt: false, deep: 1.7, often: 1.2, shine: 0.4 },
    Kind { shape: Shape::Deep, skin: Skin::Perch, many: [4.0, 9.0], size: [0.6, 0.85], pace: 0.8, apart: 1.8, keeps: [0.15, 0.55], salt: false, deep: 2.2, often: 1.0, shine: 0.2 },
    Kind { shape: Shape::Slim, skin: Skin::Trout, many: [1.0, 4.0], size: [0.9, 1.25], pace: 1.0, apart: 1.8, keeps: [0.15, 0.5], salt: false, deep: 2.2, often: 0.9, shine: 0.3 },
];

#[derive(Clone, Copy)]
struct Swimmer {
    at: Vec3,
    was: Vec3,
    way: Vec3,
    /// its stroke, and how it bends into its turn
    stroke: f32,
    was_stroke: f32,
    bend: f32,
    was_way: Vec3,
    size: f32,
    /// how frightened, 1 to 0
    fright: f32,
    /// its own wandering
    own: f32,
}

struct School {
    kind: usize,
    fish: Vec<Swimmer>,
    /// where they are going, and how long still (s)
    goal: Vec3,
    left: f32,
    /// come in from nothing, and going to nothing (0 to 1)
    here: f32,
    leaves: bool,
    /// goes about near the eye, where it is seen
    bold: bool,
    /// one of them was in view in the last frame
    seen: bool,
    /// the next of them that looks ahead for what is in its way
    looks: usize,
}

/// One that walks on the bottom.
struct Crawler {
    lobster: bool,
    at: Vec3,
    was: Vec3,
    way: Vec2,
    faces: Vec2,
    pace: f32,
    left: f32,
    stroke: f32,
    size: f32,
    tint: Vec3,
    here: f32,
    leaves: bool,
    /// where the bottom under it was last asked for, and its height
    asked: Option<(Vec2, f32)>,
}

/// One who swims among them: where, and how fast (units a second).
#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub at: Vec3,
    pub fast: f32,
}

pub struct SeaLife {
    bed: Bed,
    sets: HashMap<[i32; 2], Vec<Set>>,
    /// every cell in reach has its plants, till the bed is not as it was
    grown: bool,
    schools: Vec<School>,
    crawlers: Vec<Crawler>,
    rand: Rand,
    last: Option<i64>,
    owed: f32,
    steps: usize,
    again: f32,
    measured: f32,
    swimmers: Vec<(u32, Vec3, f32)>,
    /// how far the sea's waves go under its level
    pub trough: f32,
    /// nothing has been there yet: the first come near at once
    fresh: bool,
}

impl Default for SeaLife {
    fn default() -> Self {
        SeaLife { bed: Bed::default(), sets: HashMap::new(), grown: false, schools: Vec::new(), crawlers: Vec::new(), rand: Rand(Cell::new(0x5EA1_1FE5)), last: None, owed: 0.0, steps: 0, again: 0.0, measured: 0.0, swimmers: Vec::new(), trough: 0.0, fresh: true }
    }
}

/// What a school is let know of the world in a step.
struct Water<'a> {
    bed: &'a Bed,
    trough: f32,
    near: &'a [Near],
    eye: Vec3,
    looks: Vec3,
}

impl SeaLife {
    /// Another place: nothing of the last one's.
    pub fn forget(&mut self) {
        if self.last.is_some() {
            let rand = self.rand.clone();
            *self = SeaLife { rand, ..Default::default() };
        }
    }

    /// One frame at scene time `now` (ms), for the eye at `eye`: what lives
    /// there put in `out`. `bodies` are those who may be in the water (the
    /// player's `u32::MAX`), `sea` the sea's height near, `land` which world
    /// it is, `planes` the view's.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, world: &mut World<Ee>, eye: Vec3, bodies: &[(u32, Vec3)], sea: Option<f32>, land: Option<i32>, planes: &[Vec4], setting: u8, now: i64, out: &mut Life) {
        let dt = self.last.map_or(0.0, |t| (now - t).clamp(0, 250) as f32 / 1000.0);
        self.last = Some(now);
        let y = eye.y;
        let was = self.bed.mid;
        let left = self.bed.look(eye, dt, sea, land, ASKS, |x, z| sound(world, x, y, z));
        for c in self.bed.other.drain(..) {
            self.sets.remove(&c);
            self.grown = false;
        }
        self.measured += dt;
        if self.bed.changed && (self.measured > 0.4 || self.bed.settled) {
            self.measured = 0.0;
            self.bed.measure();
            // (what grew where the water is not as it was)
            let bed = &self.bed;
            self.sets.retain(|c, _| bed.cell(*c).is_some_and(|s| s.roomy));
            self.grown = false;
        }
        self.grown &= self.bed.mid == was;
        if !self.grown {
            self.grow(world, left);
        }
        let near = self.near(bodies, dt);
        // (the way it looks: the sides of the view lean that way between them)
        let looks = planes.iter().take(4).map(|p| p.truncate()).sum::<Vec3>().normalize_or_zero();
        self.live(world, eye, looks, &near, setting, dt);
        self.show(eye, planes, setting, out);
        out.swimmer = near.first().map(|n| (n.at + Vec3::Y, 2.4));
    }

    /// Who is near, and how fast each goes.
    fn near(&mut self, bodies: &[(u32, Vec3)], dt: f32) -> Vec<Near> {
        let old = std::mem::take(&mut self.swimmers);
        let mut out = Vec::new();
        for &(id, at) in bodies.iter().take(64) {
            let fast = match old.iter().find(|o| o.0 == id) {
                Some(&(_, was, fast)) if dt > 0.0 => fast + ((at.distance(was) / dt).min(12.0) - fast) * (1.0 - (-dt / 0.15).exp()),
                Some(&(_, _, fast)) => fast,
                None => 0.0,
            };
            self.swimmers.push((id, at, fast));
            if self.bed.spot(at.x, at.z).is_some_and(|s| at.y < s.level) {
                let n = Near { at, fast };
                if id == u32::MAX { out.insert(0, n) } else { out.push(n) }
            }
        }
        out
    }

    /// The plants of the nearest cells that have none yet, each set on the
    /// bottom where it stands, `asks` looks at the world at the most.
    fn grow(&mut self, world: &mut World<Ee>, mut asks: usize) {
        let Some(mid) = self.bed.mid else { return };
        let reach = (SEEN / CELL) as i32 + 1;
        for o in self.bed.order.iter().take_while(|o| o[0] * o[0] + o[1] * o[1] <= reach * reach) {
            if asks == 0 {
                return;
            }
            let c = [mid[0] + o[0], mid[1] + o[1]];
            let Some(s) = self.bed.cell(c).filter(|s| s.roomy) else { continue };
            if self.sets.contains_key(&c) {
                continue;
            }
            let mut sets = growth(c, &s);
            if sets.len() > asks && asks < ASKS {
                return;
            }
            asks = asks.saturating_sub(sets.len().max(1));
            sets.retain_mut(|t| {
                let [x, _, z] = t.body.at;
                let mut r = CollRay::default();
                r.init(Vect3::of(x, s.level - 0.05, z), Vect3::of(x, s.level - DEEPEST, z));
                if !world.collide_ray(&mut r, &mut Filter::new(FilterKind::Scene, -1)) {
                    return false;
                }
                let floor = r.hit_point().y.0;
                // none that would stand out of the water, nor on a cliff
                let steep = self.bed.floor(x + 1.5, z).zip(self.bed.floor(x - 1.5, z)).is_some_and(|(a, b)| (a.0 - b.0).abs() > 4.0);
                t.body.at[1] = floor - 0.03;
                let tall = t.body.size * t.body.tall;
                if tall > (s.level - floor) * 0.94 {
                    t.body.tall *= ((s.level - floor) * 0.94 / tall).max(0.0);
                }
                !steep && s.level - floor > WET * 0.8 && t.body.tall > 0.25
            });
            self.sets.insert(c, sets);
        }
        self.grown = true;
        if self.sets.len() > 2600 {
            self.sets.retain(|c, _| (c[0] - mid[0]).abs() <= N / 2 && (c[1] - mid[1]).abs() <= N / 2);
        }
    }

    /// The creatures' time brought on by `dt`.
    fn live(&mut self, world: &mut World<Ee>, eye: Vec3, looks: Vec3, near: &[Near], setting: u8, dt: f32) {
        self.again -= dt;
        if self.again <= 0.0 {
            self.again = 0.4;
            self.come_and_go(eye, looks, setting);
        }
        self.owed = (self.owed + dt).min(STEP * MOST_STEPS as f32);
        while self.owed >= STEP {
            self.owed -= STEP;
            let water = Water { bed: &self.bed, trough: self.trough, near, eye, looks };
            self.steps += 1;
            for (k, s) in self.schools.iter_mut().enumerate() {
                // what stands in the way of one of them, in its turn: none
                // more than about four times a second, and where no one sees
                // them less
                let gap = (8 / s.fish.len().max(1)).max(1) * if s.seen { 1 } else { 4 };
                if (self.steps + k) % gap == 0 {
                    s.looks = (s.looks + 1) % s.fish.len().max(1);
                    let f = s.fish[s.looks];
                    let ahead = f.at + f.way.normalize_or_zero() * (1.2 + f.size * 1.5);
                    let mut r = CollRay::default();
                    r.init(Vect3::of(f.at.x, f.at.y, f.at.z), Vect3::of(ahead.x, ahead.y, ahead.z));
                    if world.collide_ray(&mut r, &mut Filter::new(FilterKind::Scene, -1)) {
                        let f = &mut s.fish[s.looks];
                        f.way = Vec3::new(-f.way.z, f.way.y.abs() * 0.5 + 0.15, f.way.x) * 0.9;
                    }
                }
                school_step(s, &water, &self.rand);
            }
            for c in &mut self.crawlers {
                crawl(c, &water, &self.rand);
            }
        }
        // those who walk stand on the bottom as it is under them, asked for
        // again each little way
        for c in self.crawlers.iter_mut().filter(|c| c.at.xz() != c.was.xz()) {
            if c.asked.is_none_or(|a| a.0.distance_squared(c.at.xz()) > 0.05 * 0.05) {
                let mut r = CollRay::default();
                r.init(Vect3::of(c.at.x, c.at.y + 1.2, c.at.z), Vect3::of(c.at.x, c.at.y - 2.0, c.at.z));
                let found = world.collide_ray(&mut r, &mut Filter::new(FilterKind::Scene, -1));
                c.asked = Some((c.at.xz(), if found { r.hit_point().y.0 } else { c.at.y }));
            }
            let y = c.asked.map_or(c.at.y, |a| a.1);
            c.at.y += (y - c.at.y) * (1.0 - (-dt * 14.0).exp());
        }
    }

    /// Schools and walkers that are far, or behind, let go, and others in
    /// their place, most of them ahead: where the eye goes there is life.
    fn come_and_go(&mut self, eye: Vec3, looks: Vec3, setting: u8) {
        let share = if setting >= FULL { 1.0 } else { 0.5 };
        let bed = &self.bed;
        for s in &mut self.schools {
            let mid = s.fish.iter().map(|f| f.at).sum::<Vec3>() / s.fish.len().max(1) as f32;
            s.leaves |= mid.xz().distance(eye.xz()) > SEEN - 6.0 || mid.distance(eye) > 38.0 && (mid - eye).normalize_or_zero().dot(looks) < -0.1 || bed.spot(mid.x, mid.z).is_none() || (mid.y - eye.y).abs() > 130.0;
        }
        self.schools.retain(|s| !(s.leaves && s.here <= 0.0));
        // a part of them always before the eye: for want of those, the one
        // farthest behind it goes first
        let part = |s: &School| {
            let off = s.fish[0].at - eye;
            (off.normalize_or_zero().dot(looks), off.length())
        };
        let before = self.schools.iter().filter(|s| !s.leaves && matches!(part(s), (d, far) if d > 0.6 && far < 44.0)).count();
        // (where there is water before it to come to)
        let room = || bed.swimmable.iter().filter(|c| {
            let off = (Vec2::new(c[0] as f32, c[1] as f32) + 0.5) * CELL - eye.xz();
            (14.0..44.0).contains(&off.length()) && off.normalize().dot(looks.xz().normalize_or_zero()) > 0.6
        }).count() > 24;
        if before * 5 < self.schools.len() * 2 && room() {
            let behind = self.schools.iter_mut().filter(|s| !s.leaves && matches!(part(s), (d, far) if d < 0.2 && far > 14.0));
            if let Some(s) = behind.max_by(|a, b| part(a).1.total_cmp(&part(b).1)) {
                s.leaves = true;
            }
        }
        for c in &mut self.crawlers {
            c.leaves |= c.at.distance(eye) > 52.0 || bed.spot(c.at.x, c.at.z).is_none();
        }
        self.crawlers.retain(|c| !(c.leaves && c.here <= 0.0));
        if bed.swimmable.is_empty() || self.fresh && !bed.settled {
            return;
        }
        // as many as there is water for
        let wanted = ((bed.swimmable.len() as f32 / 22.0).ceil().min(30.0) * share).ceil() as usize;
        let mut staying: Vec<_> = self.schools.iter_mut().filter(|s| !s.leaves).collect();
        if staying.len() > wanted {
            // (Full turned down to Light: the farthest go)
            staying.sort_by(|a, b| a.fish[0].at.distance(eye).total_cmp(&b.fish[0].at.distance(eye)));
            staying.drain(wanted..).for_each(|s| s.leaves = true);
        }
        for _ in 0..if self.fresh { wanted } else { 3 } {
            if self.schools.len() >= wanted {
                break;
            }
            let Some((c, s)) = pick(bed, &self.rand, eye, looks, if self.fresh { [6.0, 44.0] } else { [26.0, 46.0] }) else { break };
            // (who keeps to a bottom far under the eye is not seen from there)
            let low = |k: &Kind| if k.keeps[1] < 0.4 && eye.y - s.floor > 16.0 { 0.2 } else { 1.0 };
            let fit = |k: &Kind| if k.salt == s.salt && s.deep() >= k.deep { k.often * low(k) } else { 0.0 };
            // (not many of one kind at a time)
            let odds: Vec<f32> = KINDS.iter().enumerate().map(|(i, k)| fit(k) * 0.35f32.powi(self.schools.iter().filter(|s| s.kind == i).count() as i32)).collect();
            let mut at = self.rand.next() * odds.iter().sum::<f32>();
            let Some(kind) = odds.iter().position(|o| {
                at -= o;
                *o > 0.0 && at <= 0.0
            }) else {
                continue;
            };
            self.schools.push(gather(bed, kind, c, &s, eye.y, share, self.fresh, &self.rand));
        }
        let wanted = ((bed.swimmable.len() as f32 / 70.0).min(9.0) * share) as usize;
        let over = self.crawlers.iter().filter(|c| !c.leaves).count().saturating_sub(wanted);
        self.crawlers.iter_mut().rev().filter(|c| !c.leaves).take(over).for_each(|c| c.leaves = true);
        for _ in 0..if self.fresh { wanted } else { 1 } {
            if self.crawlers.len() >= wanted {
                break;
            }
            let Some((at, s)) = pick(bed, &self.rand, eye, looks, if self.fresh { [5.0, 40.0] } else { [26.0, 46.0] }) else { break };
            if s.deep() >= DEEPEST - 1.0 {
                continue;
            }
            let r = &self.rand;
            let lobster = s.salt && r.next() < 0.3;
            let way = r.way();
            let tint = if !s.salt {
                Vec3::new(0.52, 0.46, 0.34)
            } else if lobster {
                [Vec3::new(0.20, 0.34, 0.52), Vec3::new(0.62, 0.24, 0.14)][(r.next() * 1.99) as usize]
            } else {
                [Vec3::new(0.95, 0.40, 0.22), Vec3::new(0.78, 0.58, 0.36), Vec3::new(0.42, 0.50, 0.62)][(r.next() * 2.99) as usize]
            };
            let at = Vec3::new(at.x, s.floor, at.y);
            self.crawlers.push(Crawler { lobster, at, was: at - Vec3::X * 1e-3, way, faces: way, pace: 0.0, left: r.range(0.5, 4.0), stroke: 0.0, size: if lobster { r.range(0.75, 1.2) } else { r.range(0.36, 0.66) } * if s.salt { 1.0 } else { 0.6 }, tint, here: if self.fresh { 1.0 } else { 0.0 }, leaves: false, asked: None });
        }
        self.fresh = false;
    }

    /// What is in view put in `out`.
    fn show(&mut self, eye: Vec3, planes: &[Vec4], setting: u8, out: &mut Life) {
        out.bodies.resize_with(art::SHAPES, Vec::new);
        out.clear();
        let seen = |at: Vec3, round: f32| planes.iter().all(|p| p.truncate().dot(at) + p.w >= -round);
        let reach = if setting >= FULL { SEEN } else { SEEN * 0.66 };
        for set in self.sets.values().flatten() {
            let b = &set.body;
            let at = Vec3::from(b.at);
            let far = at.distance(eye);
            // (small things not so far)
            let reach = if set.round > 2.5 { reach } else { reach * 0.72 };
            if far > reach || setting < FULL && !set.always || !seen(at + Vec3::Y * b.size * b.tall * 0.5, set.round) {
                continue;
            }
            let here = ((reach - far) / COMES).min(1.0);
            // (no top of it out of the waves' troughs)
            let tall = if set.shape == Shape::Kelp { (b.tall - self.trough / b.size).max(b.tall * 0.3) } else { b.tall };
            let shape = if set.shape == Shape::Kelp && far > FAR { Shape::KelpFar } else { set.shape };
            out.bodies[shape as usize].push(Body { size: b.size * here, tall, ..*b });
        }
        let part = self.owed / STEP;
        for s in &mut self.schools {
            let k = &KINDS[s.kind];
            s.seen = false;
            let fish = &mut out.bodies[k.shape as usize];
            for f in &s.fish {
                let at = f.was.lerp(f.at, part);
                if !seen(at, f.size * 1.6) {
                    continue;
                }
                s.seen = true;
                let way = f.was_way.lerp(f.way, part);
                let fast = way.length();
                let (ahead, hard, moves) = match k.shape {
                    Shape::Jelly => (Vec3::new(way.x, 0.0, way.z).normalize_or(Vec3::Z), 1.0, moves::JELLY),
                    Shape::Ray => (level_way(way, 0.45), 0.7 + 0.3 * (fast / k.pace).min(2.0), moves::RAY),
                    _ => (level_way(way, 0.55), (0.16 + 0.10 * fast / k.pace.max(0.1)).min(0.38), moves::FISH),
                };
                let own = 0.90 + 0.2 * (f.own * 7.3).fract();
                let (tint, shine) = if k.shape == Shape::Jelly { ([Vec3::new(0.95, 0.72, 0.86), Vec3::new(0.66, 0.82, 0.98), Vec3::new(0.95, 0.86, 0.62)][s.fish.len() % 3], k.shine) } else { (Vec3::splat(own), k.shine) };
                fish.push(Body {
                    at: at.to_array(),
                    size: f.size * s.here,
                    ahead: ahead.to_array(),
                    tall: 1.0,
                    tint: tint.extend(1.0).to_array(),
                    motion: [f.was_stroke + (f.stroke - f.was_stroke) * part, hard, f.bend.clamp(-0.9, 0.9), moves],
                    look: [k.skin as usize as f32, shine, f.own * 6.28, 0.0],
                });
            }
        }
        for c in &self.crawlers {
            let at = c.was.lerp(c.at, part);
            let at = Vec3::new(at.x, c.at.y, at.z);
            if seen(at, c.size) {
                out.bodies[if c.lobster { Shape::Lobster } else { Shape::Crab } as usize].push(Body {
                    at: at.to_array(),
                    size: c.size * c.here,
                    ahead: [c.faces.x, 0.0, c.faces.y],
                    tall: 1.0,
                    tint: c.tint.extend(1.0).to_array(),
                    motion: [c.stroke, (c.pace * 3.0).min(1.0), 0.0, moves::LEGS],
                    look: [Skin::Shell as usize as f32, 0.15, 0.0, 0.0],
                });
            }
        }
    }

    pub fn describe(&self) -> String {
        let deepest = self.bed.swimmable.iter().filter_map(|&c| self.bed.cell(c).map(|s| (c.map(|v| (v as f32 + 0.5) * CELL), s))).max_by(|a, b| a.1.deep().total_cmp(&b.1.deep()));
        let deepest = deepest.map_or(String::new(), |(at, s)| format!(", the deepest at {at:?} from {:.1} to {:.1}{}", s.level, s.floor, if s.salt { " (the sea)" } else { "" }));
        format!("{} cells to swim in{deepest}, {} things grown, {} schools ({} fish), {} walkers", self.bed.swimmable.len(), self.sets.values().map(Vec::len).sum::<usize>(), self.schools.len(), self.schools.iter().map(|s| s.fish.len()).sum::<usize>(), self.crawlers.len())
    }
}

/// `way` of length 1, no steeper than `most`.
fn level_way(way: Vec3, most: f32) -> Vec3 {
    let w = way.normalize_or(Vec3::Z);
    let y = w.y.clamp(-most, most);
    let flat = Vec2::new(w.x, w.z).normalize_or(Vec2::Y) * (1.0 - y * y).sqrt();
    Vec3::new(flat.x, y, flat.y)
}

/// A place to swim in, so far from the eye, ahead of it if there is one.
fn pick(bed: &Bed, r: &Rand, eye: Vec3, looks: Vec3, far: [f32; 2]) -> Option<(Vec2, Spot)> {
    for tries in 0..130 {
        let c = bed.swimmable[(r.next() * bed.swimmable.len() as f32) as usize % bed.swimmable.len()];
        let at = (Vec2::new(c[0] as f32, c[1] as f32) + 0.5) * CELL;
        let d = at.distance(eye.xz());
        // (nearer where the shore is not far before it, and then anywhere)
        let from = if tries > 60 { far[0].min(14.0) } else { far[0] };
        if d >= from && d <= far[1] && (tries > 110 || (at - eye.xz()).dot(looks.xz()) >= d * looks.xz().length() * 0.6) {
            return bed.cell(c).map(|s| (at, s));
        }
    }
    None
}

/// The height a kind keeps in water `floor` to `level` deep, `q` of its way.
fn keeps(k: &Kind, floor: f32, level: f32, q: f32) -> f32 {
    floor + (level - floor) * (k.keeps[0] + (k.keeps[1] - k.keeps[0]) * q)
}

/// `y` brought to where the eye is, in water much deeper than what is seen of
/// it: what keeps to the bottom stays there.
fn near_eye(k: &Kind, y: f32, eye: f32, floor: f32, level: f32) -> f32 {
    if level - floor < 16.0 || k.keeps[1] < 0.4 {
        return y;
    }
    y.clamp((eye - 7.0).clamp(floor + 1.0, level - 6.0), (eye + 5.0).clamp(floor + 2.0, level - 1.5))
}

fn gather(bed: &Bed, kind: usize, at: Vec2, s: &Spot, eye: f32, share: f32, at_once: bool, r: &Rand) -> School {
    let k = &KINDS[kind];
    let n = (r.range(k.many[0], k.many[1] + 0.99) * if k.many[1] > 8.0 { share.max(0.6) } else { 1.0 }) as usize;
    let mid = Vec3::new(at.x, near_eye(k, keeps(k, s.floor, s.level, r.next()), eye, s.floor, s.level), at.y);
    let way = r.way();
    let way = Vec3::new(way.x, 0.0, way.y) * k.pace;
    let size = r.range(k.size[0], k.size[1]);
    let spread = k.apart * size * (n as f32).cbrt() * 0.7;
    let fish = (0..n.max(1))
        .map(|_| {
            let off = Vec3::new(r.range(-1.0, 1.0), r.range(-0.5, 0.5), r.range(-1.0, 1.0)) * spread;
            let at = mid + off;
            // (not on the bank, nor under a pier)
            let wet = bed.floor(at.x, at.z).is_some_and(|(f, b)| b.roomy && b.level - f > 0.5 + size && (b.level - s.level).abs() < 0.5);
            let at = if wet { at } else { Vec3::new(mid.x + off.x * 0.1, at.y, mid.z + off.z * 0.1) };
            let floor = bed.floor(at.x, at.z).map_or(s.floor, |f| f.0);
            let (low, high) = bounds(floor, s.level, size);
            let at = Vec3::new(at.x, at.y.clamp(low, high), at.z);
            let stroke = r.next() * 6.28;
            Swimmer { at, was: at, way, was_way: way, stroke, was_stroke: stroke, bend: 0.0, size: size * r.range(0.88, 1.12), fright: 0.0, own: r.next() }
        })
        .collect();
    School { kind, fish, goal: mid, left: 0.0, here: if at_once { 1.0 } else { 0.0 }, leaves: false, bold: r.next() < 0.75, seen: true, looks: 0 }
}

/// A school's step: to its next place, together, off from who comes near, and
/// never out of the water.
fn school_step(s: &mut School, w: &Water, r: &Rand) {
    let k = &KINDS[s.kind];
    s.here = (s.here + if s.leaves { -STEP } else { STEP } / 1.5).clamp(0.0, 1.0);
    let n = s.fish.len() as f32;
    let mid = s.fish.iter().map(|f| f.at).sum::<Vec3>() / n;
    let way = s.fish.iter().map(|f| f.way).sum::<Vec3>() / n;
    s.left -= STEP;
    if s.left <= 0.0 || mid.xz().distance(s.goal.xz()) < 2.0 + k.pace {
        s.left = r.range(7.0, 16.0);
        let bold = s.bold;
        // another place not far off, as often as not onward, in reach of the eye
        for tries in 0..14 {
            let to = (r.way() + way.xz().normalize_or_zero() * 0.7).normalize_or(Vec2::X) * r.range(7.0, 22.0) * (0.5 + k.pace * 0.5).min(1.3);
            let to = mid.xz() + to;
            if bold && tries < 6 && (to - w.eye.xz()).dot(w.looks.xz()) < 0.0 {
                continue;
            }
            if let Some((floor, spot)) = w.bed.floor(to.x, to.y).filter(|(f, s)| s.roomy && s.level - f >= k.deep.min(SWIMS * 1.3) && to.distance(w.eye.xz()) < SEEN - 8.0 && if bold && tries < 10 { (7.0..24.0).contains(&to.distance(w.eye.xz())) || to.distance(w.eye.xz()) < mid.xz().distance(w.eye.xz()) - 5.0 } else { to.distance(w.eye.xz()) < 30.0 || r.next() < 0.4 }) {
                s.goal = Vec3::new(to.x, near_eye(k, keeps(k, floor, spot.level, r.next()), w.eye.y, floor, spot.level), to.y);
                break;
            }
        }
    }
    let jelly = k.shape == Shape::Jelly;
    let agile = if jelly { 0.5 } else { 2.6 };
    let old: Vec<(Vec3, f32)> = s.fish.iter().map(|f| (f.at, f.size)).collect();
    let wide = 0.9 + k.apart * old[0].1 * n.cbrt() * 0.62;
    for (i, f) in s.fish.iter_mut().enumerate() {
        (f.was, f.was_way, f.was_stroke) = (f.at, f.way, f.stroke);
        f.own = (f.own + STEP * 0.021).fract();
        // toward the school's next place, the way the rest go, and back to
        // the rest where it has strayed
        let to_goal = (s.goal - f.at).normalize_or_zero();
        let mut want = to_goal * k.pace;
        let back = mid - f.at;
        let calm = 1.0 - f.fright;
        want += back * (back.length() / wide - 0.55).clamp(0.0, 2.0) * 0.55 * calm / wide.max(0.5) * k.pace;
        want += (way - f.way) * 0.35 * calm;
        // a little its own way
        let a = f.own * 6.28;
        want += Vec3::new((a * 5.0 + i as f32).sin(), 0.35 * (a * 4.0 + i as f32 * 1.7).sin(), (a * 6.0 + i as f32 * 2.3).cos()) * 0.28 * k.pace;
        let room = k.apart * f.size;
        let mut push = Vec3::ZERO;
        for (j, &(at, _)) in old.iter().enumerate() {
            let off = f.at - at;
            let d2 = off.length_squared();
            if j != i && d2 < room * room {
                let d = d2.sqrt().max(0.01);
                push += off / d * (1.0 - d / room);
            }
        }
        want += push * 1.6 * k.pace.max(0.3);
        // off from who comes near: the faster they come the sooner, and from
        // right before the eye (it is in no one's way)
        let mut flee = Vec3::ZERO;
        for (at, reach) in w.near.iter().map(|n| (n.at + Vec3::Y * 0.8, SHY + n.fast * 0.3 + f.size)).chain([(w.eye, 2.2 + f.size)]) {
            let off = f.at - at;
            let d = off.length();
            if d < reach {
                let hard = 1.0 - d / reach;
                flee += off / d.max(0.05) * (0.4 + hard);
                f.fright = f.fright.max((hard * 2.2).min(1.0));
            }
        }
        if flee != Vec3::ZERO && !jelly {
            let dash = (k.pace * 2.2 + 2.6) * (0.35 + 0.65 * f.fright);
            // mostly along the water, not up out of it
            let out = Vec3::new(flee.x, flee.y * 0.45, flee.z).normalize_or(f.way.normalize_or(Vec3::X));
            want = want * 0.25 + out * dash;
        } else {
            f.fright = (f.fright - STEP / SETTLES).max(0.0);
            want *= 1.0 + 1.1 * f.fright;
        }
        // the bottom, the surface and the shore turn it
        let look = f.at + f.way * 0.9 + f.way.normalize_or_zero() * f.size;
        match w.bed.floor(look.x, look.z).filter(|(_, s)| s.roomy) {
            Some((floor, spot)) if spot.level - floor > 0.9 + f.size * 0.5 => {
                let (low, high) = bounds(floor, spot.level, f.size);
                // (a bottom that rises or falls under it takes it along)
                let to = near_eye(k, s.goal.y.clamp(keeps(k, floor, spot.level, 0.0), keeps(k, floor, spot.level, 1.0)), w.eye.y, floor, spot.level);
                want.y += (to - f.at.y).clamp(-1.5, 1.5) * 0.10 * k.pace * calm;
                want.y += ((low + 0.5 - look.y).max(0.0) - (look.y - high + 0.5).max(0.0)) * 2.4;
            }
            _ => {
                // to where it is deepest, round about
                let best = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)]
                    .map(|(x, z)| (Vec3::new(x, 0.0, z), w.bed.floor(f.at.x + x * 5.0, f.at.z + z * 5.0).filter(|(_, s)| s.roomy).map_or(-1.0, |(b, s)| (s.level - b).min(12.0))))
                    .into_iter()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .expect("eight ways");
                want = best.0 * (k.pace * 1.6 + f.way.length() * 0.5);
                s.left = s.left.min(0.5);
            }
        }
        let quick = agile * (1.0 + 2.2 * f.fright);
        let old_way = f.way;
        f.way += (want - f.way) * (1.0 - (-quick * STEP).exp());
        let most = (k.pace * 1.7).max(0.3) + (k.pace * 2.2 + 3.0) * f.fright;
        f.way = f.way.clamp_length_max(if jelly { 0.5 } else { most });
        // it turns by bending: the faster the turn the more
        let turn = old_way.xz().perp_dot(f.way.xz()) / (old_way.length() * f.way.length()).max(0.02) / STEP;
        f.bend += (-turn * 0.16 - f.bend) * 0.22;
        f.stroke += STEP * if jelly { 2.0 } else if k.shape == Shape::Ray { 1.7 + 2.0 * f.fright } else { (4.0 + 5.5 * f.way.length() / (0.35 + f.size)).min(26.0) };
        let to = f.at + f.way * STEP + if jelly { Vec3::Y * 0.10 * f.stroke.cos() * STEP } else { Vec3::ZERO };
        f.at = keep_in(w.bed, f.at, to, f.size, w.trough, &mut f.way);
    }
}

/// How low and how high one of `size` may be.
fn bounds(floor: f32, level: f32, size: f32) -> (f32, f32) {
    let (low, high) = (floor + 0.14 + size * 0.38, level - 0.22 - size * 0.38);
    if low <= high { (low, high) } else { ((floor + level) * 0.5, (floor + level) * 0.5) }
}

/// `to` where it is in the water, over its bottom and under its surface; else
/// back from where it cannot go.
fn keep_in(bed: &Bed, at: Vec3, to: Vec3, size: f32, trough: f32, way: &mut Vec3) -> Vec3 {
    // (the water it is in, and not another's at the foot of a fall)
    let level = bed.spot(at.x, at.z).map(|s| s.level);
    let fits = |p: Vec3| {
        let room = |(f, s): &(f32, Spot)| s.level - f > 0.5 + size * 0.6 && level.is_none_or(|l| (l - s.level).abs() < 0.5);
        bed.floor(p.x, p.z).filter(room).map(|(f, s)| bounds(f, s.level - if s.salt { trough } else { 0.0 }, size))
    };
    let well = fits(at).is_some_and(|(low, high)| (low - 0.01..=high + 0.01).contains(&at.y));
    for p in [to, Vec3::new(to.x, to.y, at.z), Vec3::new(at.x, to.y, to.z)] {
        if let Some((low, high)) = fits(p) {
            // (a bottom that rises like a wall is one)
            let rise = p.y.clamp(low, high) - at.y;
            if well && rise.abs() > RISES {
                continue;
            }
            if p != to {
                *way = Vec3::new(if p.x == at.x { -way.x } else { way.x }, way.y, if p.z == at.z { -way.z } else { way.z }) * 0.7;
            }
            return Vec3::new(p.x, at.y + rise.clamp(-RISES, RISES), p.z);
        }
    }
    *way = -*way * 0.6;
    if fits(at).is_some() {
        return at;
    }
    // where it is there is none: to the nearest there is
    let near = (0..16).map(|k| {
        let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        at + Vec3::new(c, 0.0, s) * if k < 8 { 3.0 } else { 6.0 }
    });
    near.into_iter().find(|p| fits(*p).is_some()).map_or(at, |p| at + (p - at).normalize() * STEP * 1.5)
}

/// One that walks: a little way, a rest; sideways, a crab; from who comes near
/// fast.
fn crawl(c: &mut Crawler, w: &Water, r: &Rand) {
    c.was = c.at;
    c.here = (c.here + if c.leaves { -STEP } else { STEP } / 1.2).clamp(0.0, 1.0);
    c.left -= STEP;
    let feared = w.near.iter().map(|n| (c.at - n.at, SHY * 0.75 + n.fast * 0.4)).find(|(off, reach)| off.length() < *reach);
    if let Some((off, _)) = feared {
        c.way = off.xz().normalize_or(c.way);
        (c.pace, c.left) = (if c.lobster { 1.5 } else { 1.9 }, r.range(0.5, 1.2));
    } else if c.left <= 0.0 {
        if c.pace > 0.0 {
            (c.pace, c.left) = (0.0, r.range(1.5, 7.0));
        } else {
            (c.pace, c.left) = (r.range(0.16, 0.42), r.range(0.8, 3.2));
            c.way = (c.way * 0.5 + r.way()).normalize_or(Vec2::X);
        }
    }
    // (a crab goes to its side, a lobster ahead, and backward in a fright)
    let ahead = if c.lobster { if feared.is_some() { -c.way } else { c.way } } else { Vec2::new(c.way.y, -c.way.x) };
    let ahead = if !c.lobster && ahead.dot(c.faces) < 0.0 { -ahead } else { ahead };
    if c.pace > 0.0 {
        c.faces = (c.faces + (ahead - c.faces) * 0.16).normalize_or(ahead);
        let to = c.at.xz() + c.way * c.pace * STEP;
        let ahead = to + c.way * 0.8;
        let here = w.bed.floor(c.at.x, c.at.z).map_or(0.0, |f| f.0);
        match w.bed.floor(ahead.x, ahead.y) {
            Some((floor, s)) if s.level - floor > WET && (floor - here).abs() < 1.1 => (c.at.x, c.at.z) = (to.x, to.y),
            _ => (c.way, c.left) = (-c.way, c.left.max(0.6)),
        }
    }
    c.stroke += STEP * (c.pace * 16.0 / c.size.max(0.2)).min(26.0) * 0.6;
}

#[cfg(test)]
mod tests;
