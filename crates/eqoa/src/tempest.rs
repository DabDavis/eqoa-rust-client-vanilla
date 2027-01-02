//! Advanced Weather's half in the game (the client's own, off by default;
//! `render::tempest` draws it): what of a storm stays from frame to frame.
//!
//! - The shelter map (`Shelter`): the height of the highest thing over each
//!   cell of ground round the player, asked of the collision world a few
//!   rays a frame, nearest first, so nothing falls, lies or mists under a
//!   roof, an awning or a bridge. A liquid's surface counts: its bed is not
//!   rained on.
//! - What lies on the ground (`Lying`): the hollows fill while it rains and
//!   drain after; snow and sand gather and go.
//! - The lightning's strikes (`Strike`): the atmosphere's flash (its own
//!   time and strength) given a place, a bolt, and the way its light comes.
//! - The waterspouts (`Spouts`): in heavy rain only, over open, deep water
//!   only. Each square's come from its storm's own seed and clock, which the
//!   server sends every player near it the same: all see one in one place.
//!
//! The weather itself is the game's and the server's, as `weather` has it.

use glam::Vec3;
use crate::weather_zones::{SQUARE, Square};
use render::tempest::{BOLT_JOINTS, LIQUID, SHELTER_CELL, SHELTER_CELLS, SHELTER_UNKNOWN, SPOUTS, Spout, Storm};
use vi::coll::{CollRay, EnvRay};
use vi::fpu::{Ee, F};
use vi::scene::{Filter, FilterKind};
use vi::vect::Vect3;
use vi::world::World;

/// Rays in the first frame of a place, in a frame while the map is behind, in
/// one that has only a walk to keep up with, and a second going over it again
/// (the zones stream in, a door opens), whatever the frame rate. A ray in Freeport takes some 25 us.
const FIRST: usize = 300;
const BEHIND: usize = 60;
const FOLLOW: usize = 24;
const AGAIN: f32 = 240.0;
/// How far over the player a cell's ray starts, and how far under it ends.
const OVER: f32 = 120.0;
const UNDER: f32 = 80.0;
/// The height where nothing was found: open, however far down the ground is
/// (from a cliff, a tower), and known (over `SHELTER_UNKNOWN`).
const NOTHING: f32 = -50_000.0;
/// A cell looked at from this much higher or lower is looked at again.
const STALE: f32 = 40.0;

/// How fast its storm, drawn at `intensity`, thins once the weather it is of
/// has gone, to the game's own (`weather_zones::FALL_PER_S`): from heavy to
/// clear in 8 seconds, the more slowly the less there is of it (a haze's last
/// tenth hides as much as half of the rest).
pub fn clearing(intensity: f32) -> f32 {
    0.4 * (0.25 + intensity.clamp(0.0, 1.0))
}

/// The device would not take its shaders (a page's WebGL2), or has them to
/// compile yet (`render::ahead`).
static REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What the renderer says of it (`Renderer::tempest_refused`): refused, the
/// game's own weather is drawn as with the option off.
pub fn set_refused(refused: bool) {
    REFUSED.store(refused, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the options ask for it, drawn or not.
pub fn asked() -> bool {
    crate::settings::client().advanced_weather > 0
}

/// Whether the options' Advanced Weather is on, and drawn; and at Ultra.
pub fn on() -> bool {
    crate::settings::client().advanced_weather > 0 && !REFUSED.load(std::sync::atomic::Ordering::Relaxed)
}

fn ultra() -> bool {
    crate::settings::client().advanced_weather > 1
}

pub struct Shelter {
    cells: Vec<f32>,
    /// the world's cell each was looked at for, and the player's height then
    of: Vec<Option<([i32; 2], f32)>>,
    /// the cells round the player, nearest first
    order: Vec<[i32; 2]>,
    /// where the going over again is in `order`
    round: usize,
    /// the player's cell and height all of the map was last found current for
    whole: Option<([i32; 2], f32)>,
    /// it is so still: no cell found wanting since
    complete: bool,
    /// rays owed to the going over again
    owed: f32,
    new: bool,
    /// what the last going through `order` found
    swept: Option<Swept>,
    /// `sea`, as the cells are
    lowest: Option<f32>,
}

/// What a going through `order` leaves known for the next frame's, the player
/// in the same cell: they need not all be looked through again.
#[derive(Clone, Copy, Debug)]
struct Swept {
    mid: [i32; 2],
    /// so many of `order`, from the first, were looked at for where they are
    to: usize,
    /// and from no lower and no higher than this
    low: f32,
    high: f32,
}

impl Default for Shelter {
    fn default() -> Self {
        let n = SHELTER_CELLS as i32;
        let mut order: Vec<[i32; 2]> = (-n / 2..n / 2).flat_map(|z| (-n / 2..n / 2).map(move |x| [x, z])).collect();
        order.sort_by_key(|[x, z]| x * x + z * z);
        Shelter { cells: vec![SHELTER_UNKNOWN; SHELTER_CELLS * SHELTER_CELLS], of: vec![None; SHELTER_CELLS * SHELTER_CELLS], order, round: 0, whole: None, complete: false, owed: 0.0, new: true, swept: None, lowest: None }
    }
}

/// A world cell's place in the map.
fn place(c: [i32; 2]) -> usize {
    let n = SHELTER_CELLS as i32;
    (c[1].rem_euclid(n) * n + c[0].rem_euclid(n)) as usize
}

impl Shelter {
    /// Another world, or a move across this one: nothing known.
    pub fn forget(&mut self) {
        self.cells.fill(SHELTER_UNKNOWN);
        self.of.fill(None);
        (self.whole, self.complete, self.owed) = (None, false, 0.0);
        (self.swept, self.lowest) = (None, None);
        self.new = true;
    }

    /// The lowest liquid's surface in the map, for what lies past it.
    fn sea(&self) -> Option<f32> {
        self.lowest
    }

    fn find_sea(&self) -> Option<f32> {
        self.cells.iter().copied().filter(|&h| h > LIQUID * 0.5).reduce(f32::min).map(|h| h - LIQUID)
    }

    /// How open the sky is past the map, under this much of a roof (0 to 1),
    /// the player's feet at `y`: closed where most of the map has something
    /// over it (a roofed city), open from a hut's door.
    fn beyond(&self, roof: f32, y: f32) -> f32 {
        let (mut open, mut known) = (0, 0);
        for &h in self.cells.iter().filter(|&&h| h != SHELTER_UNKNOWN) {
            known += 1;
            open += (h > LIQUID * 0.5 || h < y + 4.0) as u32;
        }
        let share = ((open as f32 / known.max(1) as f32 - 0.25) / 0.25).clamp(0.0, 1.0);
        1.0 - roof.clamp(0.0, 1.0) * (1.0 - share)
    }

    /// The map brought up to the player at `at`, `dt` seconds on, `height` answering for a
    /// cell's middle (x, z).
    fn step(&mut self, at: Vec3, dt: f32, mut height: impl FnMut(f32, f32) -> f32) {
        let mid = [(at.x / SHELTER_CELL).floor() as i32, (at.z / SHELTER_CELL).floor() as i32];
        let here = self.of[place(mid)].is_some_and(|(c, _)| c == mid);
        let most = if !here {
            FIRST
        } else if self.whole.is_some_and(|(c, _)| (c[0] - mid[0]).abs().max((c[1] - mid[1]).abs()) < 8) {
            FOLLOW
        } else {
            BEHIND
        };
        let mut left = most;
        let mut moved = false;
        let mut look = |s: &mut Self, c: [i32; 2]| {
            let k = place(c);
            let h = height((c[0] as f32 + 0.5) * SHELTER_CELL, (c[1] as f32 + 0.5) * SHELTER_CELL);
            moved |= s.cells[k] != h;
            (s.cells[k], s.of[k]) = (h, Some((c, at.y)));
        };
        let whole = self.complete && self.whole.is_some_and(|(c, y)| c == mid && (y - at.y).abs() < 1.0);
        // from where the last frame's left off, the player in the same cell
        // and no cell before that stale for the height now
        let last = self.swept.filter(|s| s.mid == mid);
        let on = last.filter(|s| (at.y - s.low).abs() < STALE && (at.y - s.high).abs() < STALE);
        let mut s = on.unwrap_or(Swept { mid, to: 0, low: at.y, high: at.y });
        (s.low, s.high) = (s.low.min(at.y), s.high.max(at.y));
        let mut lost = false;
        for i in if whole { 0..0 } else { s.to..self.order.len() } {
            let o = self.order[i];
            let c = [mid[0] + o[0], mid[1] + o[1]];
            let k = place(c);
            if let Some((_, y)) = self.of[k].filter(|(of, y)| *of == c && (y - at.y).abs() < STALE) {
                (s.low, s.high) = (s.low.min(y), s.high.max(y));
                s.to += (s.to == i) as usize;
                continue;
            }
            self.complete = false;
            if left == 0 {
                // (the last frame's going through found those after already)
                if last.is_some() {
                    break;
                }
                // another cell's height is not this one's
                if self.of[k].is_some_and(|(of, _)| of != c) {
                    (self.cells[k], self.of[k]) = (SHELTER_UNKNOWN, None);
                    lost = true;
                }
                continue;
            }
            left -= 1;
            look(self, c);
            s.to += (s.to == i) as usize;
        }
        self.swept = Some(s);
        if left == most {
            if !whole {
                (self.whole, self.complete) = (Some((mid, at.y)), true);
            }
            self.owed = (self.owed + AGAIN * dt.max(0.0)).min(FOLLOW as f32);
            for _ in 0..self.owed as usize {
                self.owed -= 1.0;
                let o = self.order[self.round % self.order.len()];
                self.round = (self.round + 1) % self.order.len();
                look(self, [mid[0] + o[0], mid[1] + o[1]]);
            }
        }
        if moved || lost {
            self.new = true;
            self.lowest = self.find_sea();
        }
    }

    /// The map where it has changed since last asked, or `all` the same (a
    /// renderer that has none: the graphics device made again).
    pub fn take_new(&mut self, all: bool) -> Option<&[f32]> {
        (std::mem::take(&mut self.new) || all).then_some(&self.cells[..])
    }
}

/// The highest thing at (x, z) in `world`, from `OVER` over `y` down: what
/// collides, or a liquid's surface over it (its height and `LIQUID`).
fn highest(world: &mut World<Ee>, x: f32, y: f32, z: f32) -> f32 {
    highest_in(world, x, y + OVER, y - UNDER, z)
}

/// The same from `top` down to `low`.
pub(crate) fn highest_in(world: &mut World<Ee>, x: f32, top: f32, low: f32, z: f32) -> f32 {
    let top = Vect3::of(x, top, z);
    let mut end = Vect3::of(x, low, z);
    let mut r = CollRay::default();
    r.init(top, end);
    let mut f = Filter::new(FilterKind::Scene, -1);
    let hit = world.collide_ray(&mut r, &mut f);
    if hit {
        end = r.hit_point();
    }
    let mut e = EnvRay::default();
    e.init(top, end, 0xF);
    if world.collide_env(&mut e) && e.hit_point().y.0 > end.y.0 { e.hit_point().y.0 + LIQUID } else if hit { end.y.0 } else { NOTHING }
}

/// What has gathered on the ground, 0 to 1 each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lying {
    pub pools: f32,
    pub snow: f32,
    pub sand: f32,
}

/// Seconds from none to all of it, and back.
const POOLS_S: (f32, f32) = (25.0, 75.0);
const SNOW_S: (f32, f32) = (50.0, 60.0);
const SAND_S: (f32, f32) = (40.0, 30.0);

impl Lying {
    /// `last` brought on by `dt` seconds under a storm this hard. With no
    /// last (a place come to), most of what such a storm leaves.
    pub fn step(last: Option<Lying>, dt: f32, rain: f32, snow: f32, sand: f32) -> Lying {
        // a light storm leaves less, however long
        let most = |v: f32| v.clamp(0.0, 1.0).powf(0.45);
        // rain takes the snow off
        let to = Lying { pools: most(rain), snow: most(snow) * (1.0 - rain.clamp(0.0, 1.0)), sand: most(sand) * 0.8 };
        let Some(l) = last else { return Lying { pools: to.pools * 0.8, snow: to.snow * 0.8, sand: to.sand * 0.8 } };
        let go = |v: f32, to: f32, (up, down): (f32, f32)| {
            let s = dt.max(0.0) / if to > v { up } else { down };
            v + (to - v).clamp(-s, s)
        };
        Lying { pools: go(l.pools, to.pools, POOLS_S), snow: go(l.snow, to.snow, SNOW_S), sand: go(l.sand, to.sand, SAND_S) }
    }
}

/// A strike of the lightning: where, and its bolt (none seen for one inside
/// the clouds).
#[derive(Clone, Debug, Default)]
pub struct Strike {
    pub at: Vec3,
    pub bolt: Vec<(Vec3, f32)>,
}

fn next(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// How high the bolts start over the player.
const CLOUDS: f32 = 170.0;

impl Strike {
    /// A strike seen from `eye` looking along `look`, by `seed`, as far as the
    /// game has it (`away`, 0.1 to 0.8: a far one is dimmer and its thunder
    /// later, `Atmosphere::reset_lightning`): most of them before the eye, one
    /// in four in the clouds with no bolt.
    pub fn new(eye: Vec3, look: Vec3, ground: f32, away: f32, seed: u32) -> Strike {
        let mut s = seed.wrapping_mul(0x9E37_79B9) | 1;
        for _ in 0..4 {
            next(&mut s);
        }
        let ahead = look.z.atan2(look.x);
        let turn = if next(&mut s) < 0.7 { (next(&mut s) - 0.5) * 1.3 } else { (next(&mut s) - 0.5) * std::f32::consts::TAU };
        let far = 90.0 + 420.0 * away.clamp(0.0, 1.0);
        let foot = Vec3::new(eye.x + (ahead + turn).cos() * far, ground - 4.0, eye.z + (ahead + turn).sin() * far);
        if next(&mut s) < 0.25 {
            return Strike { at: foot + Vec3::Y * CLOUDS, bolt: Vec::new() };
        }
        let top = Vec3::new(foot.x + (next(&mut s) - 0.5) * 70.0, ground + CLOUDS, foot.z + (next(&mut s) - 0.5) * 70.0);
        let mut bolt = jagged(top, foot, 4, 0.16, &mut s).into_iter().map(|p| (p, 2.6)).collect::<Vec<_>>();
        let main: Vec<Vec3> = bolt.iter().map(|b| b.0).collect();
        // two branches off it, each a joint short of the ground
        for from in [4 + (next(&mut s) * 3.0) as usize, 8 + (next(&mut s) * 3.0) as usize] {
            let a = main[from];
            let side = Vec3::new(next(&mut s) - 0.5, 0.0, next(&mut s) - 0.5).normalize_or(Vec3::X);
            let b = a + side * (25.0 + 30.0 * next(&mut s)) - Vec3::Y * (25.0 + 35.0 * next(&mut s));
            for (k, p) in jagged(a, b, 3, 0.2, &mut s).into_iter().enumerate() {
                let w = 1.5 - 0.12 * k as f32;
                bolt.push((p, if k == 0 { -w } else { w }));
            }
        }
        bolt.truncate(BOLT_JOINTS);
        Strike { at: foot + Vec3::Y * (CLOUDS * 0.4), bolt }
    }

    /// The way its light travels to `at`: down from it, never so low that a
    /// step in the ground shadows the street.
    pub fn light(&self, at: Vec3) -> Vec3 {
        let d = at - self.at;
        let flat = d.x.hypot(d.z);
        Vec3::new(d.x, -flat * 0.6, d.z).normalize_or(Vec3::NEG_Y)
    }
}

/// A line from `a` to `b` broken `levels` times at its middles, each moved
/// aside by up to `rough` of its length.
fn jagged(a: Vec3, b: Vec3, levels: u32, rough: f32, s: &mut u32) -> Vec<Vec3> {
    let mut line = vec![a, b];
    for _ in 0..levels {
        let mut out = Vec::with_capacity(line.len() * 2);
        for w in line.windows(2) {
            let len = (w[1] - w[0]).length();
            let aside = Vec3::new(next(s) - 0.5, (next(s) - 0.5) * 0.4, next(s) - 0.5) * (2.0 * rough * len);
            out.extend([w[0], (w[0] + w[1]) * 0.5 + aside]);
        }
        out.push(b);
        line = out;
    }
    line
}

/// How far from the player a waterspout may stand (heavy rain's fog ends at
/// 400).
pub const SPOUT_REACH: f32 = 360.0;
/// The least rain there is one in, and that brings all of it: heavy rain is 1,
/// moderate 0.5.
const SPOUT_RAIN: (f32, f32) = (0.75, 0.95);
/// The places in a square one may come at, each on its own; how long after
/// one's start the next may start there; and how many of them do.
const SPOUT_PLACES: u32 = 4;
const SPOUT_EVERY: f64 = 150.0;
const SPOUT_CHANCE: f32 = 0.35;
/// Seconds for it to come down, and to go.
const SPOUT_COMES: f32 = 14.0;
const SPOUT_GOES: f32 = 12.0;
/// Units a second it goes with the wind.
const SPOUT_PACE: f32 = 0.8;
/// Open water all round it this far out, and this deep.
const SPOUT_ROOM: f32 = 20.0;
const SPOUT_DEEP: f32 = 3.0;
/// Milliseconds before the world is asked again where there was no water: the
/// zones stream in.
const SPOUT_AGAIN: i64 = 3000;

/// One a storm's clock has now, wherever it is: over water or not.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Due {
    key: (i32, i32, u32, i64),
    /// where it is now, and where it begins and ends
    at: [f32; 2],
    path: [[f32; 2]; 2],
    down: f32,
    thick: f32,
    lean: [f32; 2],
    age: f32,
    size: f32,
}

/// Those of square `q` now.
fn due(q: &Square) -> Vec<Due> {
    let hard = ((q.rain - SPOUT_RAIN.0) / (SPOUT_RAIN.1 - SPOUT_RAIN.0)).clamp(0.0, 1.0);
    if hard <= 0.0 {
        return Vec::new();
    }
    let seeded = |n: u32| {
        let mut s = q.seed ^ (q.sx as u32).wrapping_mul(0x9E37_79B9) ^ (q.sz as u32).wrapping_mul(0x85EB_CA6B) ^ n.wrapping_mul(0xC2B2_AE35);
        s = (s ^ (s >> 15)).wrapping_mul(0x2C1B_3C6D) | 1;
        for _ in 0..6 {
            next(&mut s);
        }
        s
    };
    (0..SPOUT_PLACES)
        .filter_map(|place| {
            let clock = q.time_s + next(&mut seeded(place)) as f64 * SPOUT_EVERY;
            let turn = (clock / SPOUT_EVERY).floor();
            let mut s = seeded(place + SPOUT_PLACES * (1 + turn as i64 as u32));
            let r: [f32; 8] = std::array::from_fn(|_| next(&mut s));
            let age = (clock - turn * SPOUT_EVERY) as f32;
            let life = 80.0 + 50.0 * r[0];
            if (r[1] >= SPOUT_CHANCE && !q.preview) || age >= life {
                return None;
            }
            let wind = Vec3::new(q.wind[0], 0.0, q.wind[1]).normalize_or(Vec3::new((r[2] * std::f32::consts::TAU).cos(), 0.0, (r[2] * std::f32::consts::TAU).sin()));
            let middle = [(q.sx as f32 + r[3]) * SQUARE, (q.sz as f32 + r[4]) * SQUARE];
            let along = |t: f32| [middle[0] + wind.x * SPOUT_PACE * (t - life * 0.5), middle[1] + wind.z * SPOUT_PACE * (t - life * 0.5)];
            let ease = |v: f32| v.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * v.clamp(0.0, 1.0));
            Some(Due {
                key: (q.sx, q.sz, place, turn as i64),
                at: along(age),
                path: [along(0.0), along(life)],
                down: ease(age / SPOUT_COMES),
                thick: ease((life - age) / SPOUT_GOES) * hard,
                lean: [wind.x * (22.0 + 26.0 * r[5]) + 16.0 * (r[6] - 0.5), wind.z * (22.0 + 26.0 * r[5]) + 16.0 * (r[6] - 0.5)],
                age,
                size: 0.75 + 0.6 * r[7],
            })
        })
        .collect()
}

/// The height of the water a spout may go along `path` over: open to the sky,
/// deep, level and with room round it all the way. None where any of it is
/// land, a pier, a pond, a liquid that is not water, or not in yet.
fn open_water(world: &mut World<Ee>, path: [[f32; 2]; 2], y: f32) -> Option<f32> {
    let mut level: Option<f32> = None;
    for step in 0..=4 {
        let t = step as f32 / 4.0;
        let c = [0, 1].map(|i| path[0][i] + (path[1][i] - path[0][i]) * t);
        for (dx, dz) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let (x, z) = (c[0] + dx * SPOUT_ROOM, c[1] + dz * SPOUT_ROOM);
            let h = highest_in(world, x, y + 250.0, y - 400.0, z);
            if h <= LIQUID * 0.5 {
                return None;
            }
            let h = h - LIQUID;
            let water = |world: &World<Ee>, under: f32| world.env_flags(&Vect3::of(x, h - under, z)) == 1;
            if !water(world, 0.25) || !water(world, SPOUT_DEEP) || level.is_some_and(|l| (l - h).abs() > 0.5) {
                return None;
            }
            // the bed, or a rock short of the top
            let mut r = CollRay::default();
            r.init(Vect3::of(x, h, z), Vect3::of(x, h - SPOUT_DEEP, z));
            if world.collide_ray(&mut r, &mut Filter::new(FilterKind::Scene, -1)) {
                return None;
            }
            level = level.or(Some(h));
        }
    }
    level
}

/// What is known of a spout's place, and how much of it is drawn.
#[derive(Clone, Copy, Debug)]
struct Known {
    water: Option<f32>,
    asked: i64,
    shown: f32,
    /// as last drawn: what is left of it goes on from there once its storm is
    /// another
    last: Option<Spout>,
}

/// The waterspouts near the player.
#[derive(Default)]
struct Spouts {
    known: std::collections::HashMap<(i32, i32, u32, i64), Known>,
}

impl Spouts {
    /// Those to draw, the player at `at` in `rain` this hard: one place a
    /// frame is asked of the world.
    fn step(&mut self, world: &mut World<Ee>, squares: &[Square], at: Vec3, rain: f32, time: i64, dt: f32) -> Vec<Spout> {
        let near = |d: &Due| (d.at[0] - at.x).hypot(d.at[1] - at.z);
        let mut due: Vec<Due> = squares.iter().flat_map(due).filter(|d| near(d) < SPOUT_REACH).collect();
        due.sort_by(|a, b| near(a).total_cmp(&near(b)));
        self.known.retain(|k, v| v.shown > 0.0 || due.iter().any(|d| d.key == *k));
        let stale = |k: Option<&Known>| k.is_none_or(|k| k.water.is_none() && !(0..SPOUT_AGAIN).contains(&(time - k.asked)));
        if let Some(d) = due.iter().find(|d| stale(self.known.get(&d.key))) {
            let water = open_water(world, d.path, at.y);
            self.known.insert(d.key, Known { water, asked: time, shown: 0.0, last: None });
        }
        // none seen from where it hardly rains
        let here = ((rain - 0.4) / 0.35).clamp(0.0, 1.0);
        let mut out = Vec::new();
        for k in self.known.iter_mut().filter(|(key, _)| !due.iter().any(|d| d.key == **key)).map(|(_, k)| k) {
            k.shown = (k.shown - dt / 4.0).max(0.0);
            out.extend(k.last.map(|l| Spout { thick: k.shown * here, age: l.age + dt, ..l }).filter(|l| l.thick > 0.0));
            k.last = k.last.map(|l| Spout { age: l.age + dt, ..l });
        }
        for d in &due {
            let Some(k) = self.known.get_mut(&d.key) else { continue };
            let Some(y) = k.water else { continue };
            if out.len() >= SPOUTS {
                break;
            }
            // one come upon, and one whose storm is called off, over seconds
            let edge = ((SPOUT_REACH - near(d)) / 40.0).clamp(0.0, 1.0);
            k.shown += (d.thick * edge - k.shown).clamp(-dt / 4.0, dt / 4.0);
            let spout = Spout { at: Vec3::new(d.at[0], y, d.at[1]), down: d.down, thick: k.shown * here, lean: d.lean, age: d.age, size: d.size };
            k.last = Some(spout);
            if spout.thick > 0.0 {
                out.push(spout);
            }
        }
        // the farthest first, to be drawn over by the nearer
        out.sort_by(|a, b| b.at.distance_squared(at).total_cmp(&a.at.distance_squared(at)));
        out
    }
}

/// What `weather::Weather` keeps for it.
#[derive(Default)]
pub struct Tempest {
    pub shelter: Shelter,
    lying: Option<Lying>,
    stepped: Option<i64>,
    strike: Option<Strike>,
    /// the squares it rains on round the player (`Weather::set_squares`)
    pub squares: Vec<Square>,
    spouts: Spouts,
    /// the camera is in a liquid: no storm is drawn
    pub under: bool,
    /// the loading screen is up: the zones are not in, nothing is known
    pub loading: bool,
    /// how much of the outdoors' weather there is here (`frame`)
    out: f32,
    /// the flash as drawn, and the last frame's seconds
    lit: f32,
    dt: f32,
    storm: Storm,
}

/// A frame's weather, as `Weather::frame` has it: each kind through the
/// options' Weather, the ground's wet, the roof over the player and how much
/// it is outdoors.
#[derive(Clone, Copy, Debug, Default)]
pub struct Falling {
    pub rain: f32,
    pub snow: f32,
    pub sand: f32,
    pub whiteout: f32,
    pub wet: f32,
    pub wind: [f32; 2],
    pub roof: f32,
    pub outdoors: f32,
}

impl Tempest {
    /// Another place: what lay in the last does not lie here.
    pub fn forget(&mut self) {
        self.shelter.forget();
        (self.lying, self.stepped, self.strike) = (None, None, None);
        self.spouts = Spouts::default();
    }

    /// One frame at scene time `time` (ms), the player's feet at `at`.
    pub fn frame(&mut self, world: &mut World<Ee>, at: Vec3, f: Falling, time: i64) {
        if !on() || self.loading {
            if self.stepped.is_some() {
                self.forget();
            }
            return;
        }
        let dt = self.stepped.map_or(0.0, |t| (time - t).max(0) as f32 / 1000.0);
        (self.stepped, self.dt) = (Some(time), dt);
        let snow = f.snow.max(f.whiteout);
        let lying = Lying::step(self.lying, dt, f.rain, snow, f.sand);
        self.lying = Some(lying);
        // deep in a dungeon there is no weather to draw
        let out = ((f.outdoors - 0.01) / 0.09).clamp(0.0, 1.0);
        let hard = 1.0 + 1.4 * f.sand + 1.2 * f.whiteout + 0.6 * f.rain;
        // a retail storm has no wind of its own: a little
        let still = (1.0 - f.wind[0].hypot(f.wind[1]) / 0.5).max(0.0);
        let wind = [f.wind[0] + 2.2 * still, f.wind[1] + 0.9 * still];
        self.out = out;
        self.storm = Storm {
            rain: f.rain * out,
            snow: f.snow * out,
            sand: f.sand * out,
            whiteout: f.whiteout * out,
            // even a light rain wets the ground through, and it is damp while
            // a hollow holds water
            wet: f.wet.sqrt().max(lying.pools * 0.5) * out,
            pools: lying.pools,
            snow_lying: lying.snow * out,
            sand_lying: lying.sand * out,
            // and it steams while the hollows drain
            // (a shower's, no more than its puddles)
            mist: (f.wet.sqrt() * (0.85 - 0.5 * f.rain) * (lying.pools * 4.0).min(1.0)).max(lying.pools * (1.0 - f.rain) * 0.8).clamp(0.0, 1.0) * out,
            clouds: (f.rain.max(snow).powf(0.5) * 0.95 + f.sand * 0.4 + f.wet * 0.25).clamp(0.0, 1.0) * out,
            wind: wind.map(|w| w * hard),
            at,
            roof: f.roof,
            ultra: ultra(),
            ..Default::default()
        };
        if self.storm.any() {
            self.shelter.step(at, dt, |x, z| highest(world, x, at.y, z));
            self.storm.spouts = self.spouts.step(world, &self.squares, at, self.storm.rain, time, dt);
        }
    }

    /// The atmosphere's flash this frame: its first frame makes the strike.
    pub fn flash(&mut self, flash: Option<F<Ee>>, away: F<Ee>, eye: Vec3, look: Vec3) {
        let now = flash.map_or(0.0, |f| f.0).clamp(0.0, 1.0);
        // as the rain: none deep indoors, or with the options' Weather at 0
        let share = if crate::settings::client().weather == 0 { 0.0 } else { self.out };
        if flash.is_none() || !on() || self.loading || share <= 0.0 {
            self.strike = None;
            (self.storm.flash, self.lit) = (0.0, 0.0);
            return;
        }
        let (at, seed) = (self.storm.at, self.stepped.unwrap_or(0) as u32);
        let s = self.strike.get_or_insert_with(|| Strike::new(eye, look, at.y, away.0, seed));
        // the game's flash is a new number every frame drawn: at a display's
        // rate, over a whole lit scene, a strobe. It rises at once and falls
        // over a tenth of a second
        self.lit = now.max(self.lit * (-self.dt / 0.1).exp());
        (self.storm.flash, self.storm.bolt_at) = (self.lit * share, s.at);
        self.storm.bolt.clone_from(&s.bolt);
    }

    /// The way the lightning's light comes now, where there is some.
    pub fn flash_light(&self) -> Option<Vec3> {
        self.strike.as_ref().map(|s| s.light(self.storm.at))
    }

    /// The storm to draw in `view`: with a rainbow where the rain thins over
    /// wet ground and the sun, not yet high, gets through.
    pub fn storm(&self, view: &render::View) -> Option<Storm> {
        if !on() || self.stepped.is_none() || self.under {
            return None;
        }
        let mut s = self.storm.clone();
        s.sea = self.shelter.sea().unwrap_or(-1e9);
        if s.roof > 0.0 {
            s.beyond = self.shelter.beyond(s.roof, s.at.y);
        }
        let up = -view.sun_dir.normalize_or(Vec3::NEG_Y).y;
        if s.flash <= 0.0 && (0.03..0.66).contains(&up) {
            let thin = (1.0 - s.rain / 0.4).clamp(0.0, 1.0);
            s.rainbow = thin * s.wet * view.sun.max_element().clamp(0.0, 1.0) * ((0.66 - up) / 0.2).clamp(0.0, 1.0);
        }
        s.any().then_some(s)
    }

    pub fn describe(&self) -> String {
        let s = &self.storm;
        let known = self.shelter.of.iter().filter(|o| o.is_some()).count();
        format!("advanced weather: on {}, rain {:.2} snow {:.2} sand {:.2} whiteout {:.2}, wet {:.2} pools {:.2} snow lying {:.2} sand {:.2}, roof {:.2}, shelter {known} cells, waterspouts {:?}, flash {:.2} ({} joints)", on(), s.rain, s.snow, s.sand, s.whiteout, s.wet, s.pools, s.snow_lying, s.sand_lying, s.roof, s.spouts.iter().map(|p| (p.at.to_array().map(|v| v.round()), p.down, p.thick)).collect::<Vec<_>>(), s.flash, s.bolt.len())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The map knows every cell round the player within a few seconds, each
    /// by its own place in the world, keeps what it knows as the player
    /// walks, and gives a new cell none of the old one's height. The
    /// control: a cell not looked at yet is unknown.
    #[test]
    fn the_shelter_map_follows_the_player() {
        let mut s = Shelter::default();
        let roof = |x: f32, _z: f32| if x < 25_300.0 { 90.0 } else { 60.0 };
        let mut at = Vec3::new(25_300.0, 60.0, 15_730.0);
        s.step(at, 0.0, roof);
        assert_eq!(s.of.iter().filter(|o| o.is_some()).count(), FIRST, "the control: the rest unknown");
        assert!(s.take_new(false).is_some_and(|c| c.contains(&SHELTER_UNKNOWN)));
        let all = |s: &Shelter, at: Vec3| {
            let mid = [(at.x / SHELTER_CELL).floor() as i32, (at.z / SHELTER_CELL).floor() as i32];
            s.order.iter().all(|o| {
                let c = [mid[0] + o[0], mid[1] + o[1]];
                s.cells[place(c)] == roof((c[0] as f32 + 0.5) * SHELTER_CELL, 0.0)
            })
        };
        for _ in 0..160 {
            s.step(at, 0.0, roof);
        }
        assert!(all(&s, at));
        // a walk of ten units: only the new cells asked for
        at.x += 10.5;
        let mut asked = 0;
        s.step(at, 0.0, |x, z| {
            asked += 1;
            roof(x, z)
        });
        assert_eq!(asked, FOLLOW, "a walk is no new place");
        for _ in 0..40 {
            s.step(at, 0.0, roof);
        }
        assert!(all(&s, at));
        // still, and nothing new: a few again, and nothing to send
        s.take_new(false);
        let mut asked = 0;
        s.step(at, 0.0, |x, z| {
            asked += 1;
            roof(x, z)
        });
        assert_eq!((asked, s.take_new(false).is_none()), (0, true), "no time gone by");
        // as many a second at 30 frames as at 165
        for fps in [30, 165] {
            let mut asked = 0;
            for _ in 0..fps * 2 {
                s.step(at, 1.0 / fps as f32, |x, z| {
                    asked += 1;
                    roof(x, z)
                });
            }
            assert!((asked as f32 - AGAIN * 2.0).abs() <= 2.0, "{asked} at {fps}");
        }
        // three cells off and straight back, before that is caught up with:
        // what was written over is asked again
        let there = at + Vec3::X * 3.0 * SHELTER_CELL;
        s.step(there, 0.0, roof);
        for _ in 0..20 {
            s.step(at, 0.0, roof);
        }
        assert!(all(&s, at), "back where it was whole");
    }

    /// `Shelter::step` with all of `order` looked through every frame: what it
    /// must do, the same rays in the same order.
    fn step_through_all(s: &mut Shelter, at: Vec3, dt: f32, mut height: impl FnMut(f32, f32) -> f32) {
        let mid = [(at.x / SHELTER_CELL).floor() as i32, (at.z / SHELTER_CELL).floor() as i32];
        let here = s.of[place(mid)].is_some_and(|(c, _)| c == mid);
        let near = s.whole.is_some_and(|(c, _)| (c[0] - mid[0]).abs().max((c[1] - mid[1]).abs()) < 8);
        let most = if !here { FIRST } else if near { FOLLOW } else { BEHIND };
        let mut left = most;
        let mut look = |s: &mut Shelter, c: [i32; 2]| {
            let k = place(c);
            let h = height((c[0] as f32 + 0.5) * SHELTER_CELL, (c[1] as f32 + 0.5) * SHELTER_CELL);
            s.new |= s.cells[k] != h;
            (s.cells[k], s.of[k]) = (h, Some((c, at.y)));
        };
        let whole = s.complete && s.whole.is_some_and(|(c, y)| c == mid && (y - at.y).abs() < 1.0);
        for i in 0..if whole { 0 } else { s.order.len() } {
            let c = [mid[0] + s.order[i][0], mid[1] + s.order[i][1]];
            let k = place(c);
            if s.of[k].is_some_and(|(of, y)| of == c && (y - at.y).abs() < STALE) {
                continue;
            }
            s.complete = false;
            if left == 0 {
                if s.of[k].is_some_and(|(of, _)| of != c) {
                    (s.cells[k], s.of[k]) = (SHELTER_UNKNOWN, None);
                    s.new = true;
                }
                continue;
            }
            left -= 1;
            look(s, c);
        }
        if left == most {
            if !whole {
                (s.whole, s.complete) = (Some((mid, at.y)), true);
            }
            s.owed = (s.owed + AGAIN * dt.max(0.0)).min(FOLLOW as f32);
            for _ in 0..s.owed as usize {
                s.owed -= 1.0;
                let o = s.order[s.round % s.order.len()];
                s.round = (s.round + 1) % s.order.len();
                look(s, [mid[0] + o[0], mid[1] + o[1]]);
            }
        }
    }

    /// The map gone on with from where the last frame left it is the map looked
    /// through whole every frame, ray for ray: standing, walking, running
    /// back, up and down further than a cell keeps (`STALE`), moved far off,
    /// the sea's height and what is new with it.
    #[test]
    fn the_shelter_goes_on_where_it_left_off() {
        let (mut a, mut b) = (Shelter::default(), Shelter::default());
        let mut seed = 77u32;
        let mut at = Vec3::new(25_300.0, 54.0, 15_700.0);
        let (mut stood, mut asked_in_all) = (0, 0);
        for frame in 0..6000u32 {
            let r: [f32; 5] = std::array::from_fn(|_| next(&mut seed));
            let pace = match frame / 200 % 6 { 0 => 0.0, 1 => 0.15, 2 => 0.6, 3 => 0.02, 4 => 3.0, _ => 0.3 };
            at += Vec3::new((r[0] - 0.4) * pace, (r[1] - 0.5) * if frame / 100 % 5 == 3 { 30.0 } else { pace }, (r[2] - 0.5) * pace);
            if r[3] < 0.002 {
                at.x += 500.0 * (r[4] - 0.5);
            }
            if frame % 1500 == 1499 {
                a.forget();
                b.forget();
            }
            // (the world changes now and then, and by the height asked from)
            let world = |x: f32, z: f32| match ((x * 0.1).sin() * (z * 0.13).cos() * 10.0 + (frame / 700) as f32) as i32 { v @ 0..=3 => v as f32 + LIQUID, v => v as f32 + (at.y / 50.0).floor() };
            let (mut of_a, mut of_b) = (Vec::new(), Vec::new());
            a.step(at, 0.01, |x, z| { of_a.push((x, z)); world(x, z) });
            step_through_all(&mut b, at, 0.01, |x, z| { of_b.push((x, z)); world(x, z) });
            assert!(of_a == of_b && a.cells == b.cells && a.of == b.of, "frame {frame} at {at}");
            assert_eq!((a.sea(), a.complete), (b.find_sea(), b.complete), "frame {frame}");
            assert_eq!(a.take_new(false).is_some(), b.take_new(false).is_some(), "frame {frame}");
            stood += of_a.is_empty() as u32;
            asked_in_all += of_a.len();
        }
        assert!(stood < 6000 && asked_in_all > 20_000, "the control: it was asked of");
    }

    /// Past the map: closed in a roofed city, open from a hut in a street and
    /// wherever the player is under the sky.
    #[test]
    fn a_roofed_city_is_roofed_past_the_map() {
        let at = Vec3::new(0.0, 50.0, 0.0);
        let full = |f: fn(f32) -> f32| {
            let mut s = Shelter::default();
            (0..400).for_each(|_| s.step(at, 0.0, |x, _| f(x)));
            s
        };
        let city = full(|x| if x > 60.0 { 50.0 } else { 80.0 });
        assert_eq!((city.beyond(1.0, 50.0), city.beyond(0.0, 50.0)), (0.0, 1.0));
        let hut = full(|x| if x.abs() < 6.0 { 58.0 } else { 50.0 });
        assert_eq!(hut.beyond(1.0, 50.0), 1.0);
    }

    /// The sea past the map is the lowest liquid in it now: not a pond left
    /// behind, nor whichever of two was asked last. The control: one seen.
    #[test]
    fn the_sea_is_what_the_map_holds() {
        let mut s = Shelter::default();
        let at = Vec3::new(0.0, 50.0, 0.0);
        let fill = |s: &mut Shelter, at: Vec3, f: fn(f32) -> f32| (0..400).for_each(|_| s.step(at, 0.03, |x, _| f(x)));
        fill(&mut s, at, |x| if x > 30.0 { 48.0 + LIQUID } else if x < -30.0 { 10.0 + LIQUID } else { 50.0 });
        assert_eq!(s.sea(), Some(10.0));
        fill(&mut s, at + Vec3::X * 400.0, |_| NOTHING);
        assert_eq!(s.sea(), None, "left behind");
        assert!(NOTHING > SHELTER_UNKNOWN);
    }

    /// What lies gathers by the clock whatever the frame rate, no more than
    /// its storm leaves, and goes after; rain takes the snow.
    #[test]
    fn it_gathers_and_goes() {
        let run = |fps: u32, secs: u32, from: Lying, rain: f32, snow: f32| (0..fps * secs).fold(from, |l, _| Lying::step(Some(l), 1.0 / fps as f32, rain, snow, 0.0));
        let (a, b) = (run(30, 10, Lying::default(), 0.0, 1.0), run(165, 10, Lying::default(), 0.0, 1.0));
        assert!((a.snow - b.snow).abs() < 1e-3 && (a.snow - 0.2).abs() < 1e-2, "{a:?} {b:?}");
        let light = run(30, 200, Lying::default(), 0.0, 0.15);
        assert!(light.snow < 0.5 && light.snow > 0.3, "a light snow: {light:?}");
        assert_eq!(run(30, 90, a, 0.0, 0.0).snow, 0.0, "gone");
        assert_eq!(run(30, 90, Lying { snow: 1.0, ..a }, 1.0, 1.0), Lying { pools: 1.0, ..Default::default() });
        assert!(Lying::step(None, 0.0, 0.0, 1.0, 0.0).snow > 0.5, "a place come to in a storm");
    }

    /// A bolt runs from the clouds to the ground, its branches start at it,
    /// it fits the uniform, and its light comes down on the player.
    #[test]
    fn a_strike() {
        let (mut bolts, mut ahead) = (0, 0);
        for seed in 1..200 {
            let eye = Vec3::new(25_300.0, 62.0, 15_730.0);
            let s = Strike::new(eye, Vec3::X, 60.0, 0.1 + (seed % 8) as f32 * 0.1, seed);
            assert!(s.light(eye).y < -0.4, "{:?}", s.light(eye));
            ahead += (s.at.x > eye.x) as u32;
            let Some(((top, _), _)) = s.bolt.split_first() else { continue };
            bolts += 1;
            assert!(s.bolt.len() <= BOLT_JOINTS && top.y == 60.0 + CLOUDS);
            let end = s.bolt.iter().position(|b| b.1 < 0.0).expect("a branch");
            assert!(s.bolt[end - 1].0.y < 60.0, "to the ground");
            assert!(s.bolt[..end].iter().any(|b| b.0 == s.bolt[end].0), "off the bolt");
        }
        assert!((110..190).contains(&bolts) && ahead > 130, "{bolts} {ahead}");
    }

    /// The options' Advanced Weather at `advanced` and Weather at `weather`,
    /// for this test's thread; as they were once it is let go, so a run of
    /// every test on one thread leaves the next one the defaults.
    pub(crate) struct Options(crate::settings::ClientOptions);

    impl Options {
        pub(crate) fn set(advanced: u8, weather: u8) -> Options {
            let was = crate::settings::client();
            crate::settings::set_client(crate::settings::ClientOptions { advanced_weather: advanced, weather, ..was });
            Options(was)
        }
    }

    impl Drop for Options {
        fn drop(&mut self) {
            crate::settings::set_client(self.0);
        }
    }

    /// A world made here, of one zone: nothing in it, or a sea up to `sea`.
    pub(crate) fn world(sea: Option<f32>) -> World<Ee> {
        let record = |ty: u16, children: u32, body: &[u8]| [&ty.to_le_bytes()[..], &[0; 2], &(body.len() as u32).to_le_bytes(), &children.to_le_bytes(), body].concat();
        // no node, one leaf: the zone
        let tree = record(0x8230, 0, &[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
        let mut file = b"FJBO".to_vec();
        file.resize(24, 0);
        file[16] = 24;
        file.extend(record(0x8000, 1, &record(0x8200, 1, &tree)));
        let mut lib = esf::Library::new();
        let f = lib.add("WORLD.ESF", esf::Container::parse(file).unwrap());
        let mut w = World::load(&lib, f).unwrap();
        let mut zone = vi::world::Zone { rooms: vec![Default::default()], leaves: vec![(0, 0), (0, 1)], ..Default::default() };
        if let Some(y) = sea {
            zone.nodes = vec![vi::world::Node { plane: vi::geom::Plane { n: Vect3::of(0.0, 1.0, 0.0), d: F::new(-y) }, front: 0x4000_0000, back: 0x4000_0001 }];
        }
        w.zones = vec![zone];
        w
    }

    const AT: Vec3 = Vec3::new(25_300.0, 60.0, 15_730.0);

    /// How many cells of the shelter map have been asked of the world.
    pub(crate) fn known(t: &Tempest) -> usize {
        t.shelter.of.iter().filter(|o| o.is_some()).count()
    }

    fn view() -> render::View {
        render::View::daylight(glam::Mat4::IDENTITY)
    }

    fn storm_of(f: Falling) -> Falling {
        Falling { outdoors: 1.0, wind: [4.0, 1.0], ..f }
    }

    fn raining(rain: f32, seed: u32, time_s: f64) -> Vec<Square> {
        (30..33).flat_map(|sz| (49..52).map(move |sx| Square { sx, sz, rain, wind: [4.0, 1.0], seed, time_s, preview: false })).collect()
    }

    /// Waterspouts come in heavy rain and in no less, some of the time, and
    /// each player's client has the same ones in the same places whenever it
    /// was sent the storm.
    #[test]
    fn waterspouts_are_heavy_rains_and_everybodys() {
        let count = |rain: f32| (0..400).map(|k| raining(rain, 7 + k, k as f64 * 3.7).iter().flat_map(due).count()).sum::<usize>() as f32 / 3600.0;
        assert_eq!((count(0.0), count(0.15), count(0.5), count(0.75)), (0.0, 0.0, 0.0, 0.0), "none in light and moderate rain");
        let heavy = count(1.0);
        assert!((0.5..1.5).contains(&heavy), "about one a square of open sea in heavy rain: {heavy}");
        let of = |seed, t| raining(1.0, seed, t).iter().flat_map(due).collect::<Vec<_>>();
        assert_eq!(of(9, 200.0), of(9, 200.0));
        assert_ne!(of(9, 200.0), of(10, 200.0), "the control: another storm has others");
        // and none jumps from one frame to the next
        for k in 0..30_000 {
            let (a, b) = (of(9, k as f64 / 30.0), of(9, (k + 1) as f64 / 30.0));
            for d in &b {
                match a.iter().find(|p| p.key == d.key) {
                    Some(p) => assert!((p.at[0] - d.at[0]).hypot(p.at[1] - d.at[1]) < 0.1 && (p.thick - d.thick).abs() < 0.01 && (p.down - d.down).abs() < 0.01, "{p:?} {d:?}"),
                    None => assert!(d.down < 0.01, "begins up in the clouds: {d:?}"),
                }
            }
            for p in a.iter().filter(|p| !b.iter().any(|d| d.key == p.key)) {
                assert!(p.thick < 0.01, "and is gone before its end: {p:?}");
            }
        }
    }

    /// Over deep, open water alone: not on land, in lava, over a shallow, in a
    /// pond or where no zone is in.
    #[test]
    fn waterspouts_keep_to_open_water() {
        let path = [[25_300.0, 15_700.0], [25_350.0, 15_740.0]];
        let y = open_water(&mut world(Some(50.0)), path, 60.0).expect("the open sea");
        assert!((y - 50.0).abs() < 0.1, "{y}");
        assert_eq!(open_water(&mut world(None), path, 60.0), None, "land");
        let mut lava = world(Some(50.0));
        lava.zones[0].leaves[1].1 = 2;
        assert_eq!(open_water(&mut lava, path, 60.0), None, "another liquid");
        let mut none = world(Some(50.0));
        none.zones[0] = Default::default();
        assert_eq!(open_water(&mut none, path, 60.0), None, "nothing in yet");
        // the sea with its shore across the path: water where x is under `shore`
        let shore = |x: f32| {
            let mut w = world(Some(50.0));
            w.zones[0].nodes[0].back = 1;
            w.zones[0].nodes.push(vi::world::Node { plane: vi::geom::Plane { n: Vect3::of(1.0, 0.0, 0.0), d: F::new(-x) }, front: 0x4000_0000, back: 0x4000_0001 });
            w
        };
        assert!(open_water(&mut shore(25_400.0), path, 60.0).is_some(), "the control: the shore well off");
        for x in [25_360.0, 25_330.0, 25_290.0] {
            assert_eq!(open_water(&mut shore(x), path, 60.0), None, "a shore at {x}");
        }
    }

    /// A storm's frames: one over the sea in heavy rain, at the water's
    /// height; none in moderate rain or snow or over land; and one whose storm
    /// is called off fades, never gone in a frame.
    #[test]
    fn a_storm_brings_waterspouts_and_takes_them() {
        let _o = Options::set(1, 100);
        let most = |sea: Option<f32>, square: f32, f: Falling| {
            let (mut w, mut t) = (world(sea), Tempest::default());
            let mut most = 0;
            for k in 0..900i64 {
                t.squares = raining(square, 3, k as f64 / 5.0);
                t.frame(&mut w, AT, storm_of(f), k * 200);
                let s = t.storm(&view()).unwrap();
                assert!(s.spouts.len() <= SPOUTS && s.spouts.iter().all(|p| (p.at.y - 50.0).abs() < 0.1 && (p.at.x - AT.x).hypot(p.at.z - AT.z) < SPOUT_REACH));
                most = most.max(s.spouts.len());
            }
            (most, w, t)
        };
        let rain = |rain| Falling { rain, ..Default::default() };
        assert_eq!(most(Some(50.0), 0.5, rain(0.5)).0, 0, "moderate rain");
        assert_eq!(most(None, 1.0, rain(1.0)).0, 0, "land");
        assert_eq!(most(Some(50.0), 1.0, Falling { snow: 1.0, ..Default::default() }).0, 0, "snow where the player is");
        assert!(most(Some(50.0), 1.0, rain(1.0)).0 > 0, "heavy rain over the sea");
        let (mut w, mut t) = (world(Some(50.0)), Tempest::default());
        let mut now = 0;
        while !t.storm.spouts.iter().any(|p| p.thick > 0.9) {
            t.squares = raining(1.0, 3, now as f64 / 1000.0);
            t.frame(&mut w, AT, storm_of(rain(1.0)), now);
            now += 33;
            assert!(now < 900_000);
        }
        t.squares.clear();
        let mut before = t.storm.spouts.iter().map(|p| p.thick).fold(0.0, f32::max);
        let mut frames = 0;
        while before > 0.0 {
            t.frame(&mut w, AT, storm_of(rain(1.0)), now);
            now += 33;
            frames += 1;
            let left = t.storm.spouts.iter().map(|p| p.thick).fold(0.0, f32::max);
            assert!(before - left < 0.02, "{before} to {left}");
            before = left;
        }
        assert!((90..140).contains(&frames), "{frames} frames");
        assert!(t.spouts.known.is_empty() || t.spouts.known.values().all(|k| k.shown == 0.0));
    }

    /// Under the loading screen nothing is asked of the world and nothing
    /// kept; once it is down the map is what the zones hold and the storm has
    /// left most of what it leaves. The control: with no loading said, the
    /// world with its zones not in is taken for open sky.
    #[test]
    fn nothing_is_asked_under_the_loading_screen() {
        let _o = Options::set(1, 100);
        let snow = storm_of(Falling { snow: 1.0, ..Default::default() });
        let (mut bare, mut sea) = (world(None), world(Some(50.0)));
        let mut t = Tempest::default();
        // a storm in the place left
        for k in 0..60 {
            t.frame(&mut sea, AT, snow, k * 33);
        }
        assert!(known(&t) > FIRST && t.lying.is_some() && t.storm(&view()).is_some());
        t.loading = true;
        for k in 60..120 {
            t.frame(&mut bare, AT, snow, k * 33);
            t.flash(Some(F::new(1.0)), F::new(0.1), AT, Vec3::X);
            assert_eq!((known(&t), t.lying, t.stepped), (0, None, None), "nothing asked, nothing kept");
            assert!(t.shelter.cells.iter().all(|&h| h == SHELTER_UNKNOWN));
            assert!(t.storm(&view()).is_none() && t.flash_light().is_none(), "nothing drawn");
        }
        t.loading = false;
        t.frame(&mut sea, AT, snow, 120 * 33);
        assert_eq!(known(&t), FIRST);
        assert_eq!(t.shelter.cells.iter().filter(|&&h| h == 50.0 + LIQUID).count(), FIRST, "the zones' own heights");
        let lying = t.storm(&view()).unwrap().snow_lying;
        assert!((lying - 0.8).abs() < 1e-3, "most of it lies at once: {lying}");
        let mut c = Tempest::default();
        c.frame(&mut bare, AT, snow, 0);
        assert_eq!(c.shelter.cells.iter().filter(|&&h| h == NOTHING).count(), FIRST, "the control");
    }

    /// The lightning is as the rain: by how much is outdoors, none deep
    /// indoors, none with the options' Weather at 0, and what is not drawn
    /// leaves no strike and no light behind. The control: outdoors, all of it.
    #[test]
    fn the_lightning_is_the_outdoors() {
        let mut w = world(None);
        let flash = |t: &mut Tempest, w: &mut World<Ee>, outdoors: f32, time: i64| {
            t.frame(w, AT, Falling { rain: 1.0, outdoors, ..Default::default() }, time);
            t.flash(Some(F::new(0.8)), F::new(0.1), AT, Vec3::X);
            (t.storm.flash, t.flash_light().is_some(), t.strike.is_some())
        };
        let on = Options::set(1, 100);
        let mut t = Tempest::default();
        assert_eq!(flash(&mut t, &mut w, 1.0, 1000), (0.8, true, true), "the control: outdoors");
        assert_eq!(flash(&mut t, &mut w, 0.0, 1033), (0.0, false, false), "indoors, with a strike under way");
        assert_eq!(t.lit, 0.0);
        let half = flash(&mut Tempest::default(), &mut w, 0.055, 1000);
        assert!((half.0 - 0.4).abs() < 1e-3 && half.1, "half way in: {half:?}");
        // a strike under way, then none: the next is another
        flash(&mut t, &mut w, 1.0, 1066);
        let was = t.strike.as_ref().unwrap().at;
        t.flash(None, F::new(0.1), AT, Vec3::X);
        assert_eq!((t.storm.flash, t.lit, t.flash_light()), (0.0, 0.0, None), "over");
        flash(&mut t, &mut w, 1.0, 5000);
        assert_ne!(t.strike.as_ref().unwrap().at, was, "another");
        drop(on);
        let _o = Options::set(1, 0);
        assert_eq!(flash(&mut t, &mut w, 1.0, 5033), (0.0, false, false), "Weather at 0");
    }

    /// The storm's own wind, where the sample has none, goes as the sample's
    /// comes: no step anywhere, all of it at 0, none of it from 0.5 on.
    #[test]
    fn the_small_wind_gives_way_smoothly() {
        let _o = Options::set(1, 100);
        let mut w = world(None);
        let mut t = Tempest::default();
        let mut blown = |x: f32| {
            t.frame(&mut w, AT, Falling { snow: 0.5, outdoors: 1.0, wind: [x, 0.0], ..Default::default() }, 0);
            t.storm.wind
        };
        assert_eq!(blown(0.0), [2.2, 0.9], "the small one");
        for x in [0.5, 0.501, 1.0, 4.0] {
            assert_eq!(blown(x), [x, 0.0], "the sample's own");
        }
        let mut last = blown(0.0);
        for k in 1..=1000 {
            let now = blown(k as f32 * 0.001);
            let moved = (now[0] - last[0]).hypot(now[1] - last[1]);
            assert!(moved < 0.006, "a jump of {moved} at {}", k as f32 * 0.001);
            last = now;
        }
    }

    /// A ray that meets nothing is open sky however far down the ground is.
    /// The control: the sea in the ray's reach is its height.
    #[test]
    fn nothing_found_is_open_sky() {
        assert_eq!(highest(&mut world(None), AT.x, AT.y, AT.z), NOTHING);
        assert_eq!(highest(&mut world(Some(50.0)), AT.x, AT.y, AT.z), 50.0 + LIQUID, "the control");
        // the disc's own ground at Freeport, from by it and from far over it
        let Some(mut w) = crate::walker::tests::tunaria_round(25275.0, 15766.0) else { return };
        let mut far = 0;
        for k in 0..64 {
            let (x, z) = (25_240.0 + (k % 8) as f32 * 9.0, 15_730.0 + (k / 8) as f32 * 9.0);
            let near = highest(&mut w, x, 60.0, z);
            assert_ne!(near, NOTHING, "the control: something at ({x}, {z})");
            far += (highest(&mut w, x, 60.0 + 400.0, z) == NOTHING) as u32;
        }
        assert_eq!(far, 64, "from a height, nothing in reach: open");
    }

    /// With the camera in a liquid no storm is drawn, and it is back, as it
    /// was, once out.
    #[test]
    fn no_storm_under_water_and_it_comes_back() {
        let _o = Options::set(1, 100);
        let mut t = Tempest::default();
        t.frame(&mut world(None), AT, storm_of(Falling { rain: 1.0, ..Default::default() }), 0);
        let was = t.storm(&view());
        assert!(was.is_some(), "the control");
        t.under = true;
        assert_eq!(t.storm(&view()), None);
        t.under = false;
        assert_eq!(t.storm(&view()), was);
    }

    /// The rainbow is the wet ground's, a low sun's and the thin rain's, made
    /// again each frame: none in heavy rain, by night, at noon, in a flash or
    /// on dry ground. The control: one as the rain thins.
    #[test]
    fn the_rainbow_comes_and_goes() {
        let _o = Options::set(1, 100);
        let bow = |rain: f32, wet: f32, up: f32, flash: f32| {
            let mut t = Tempest::default();
            t.frame(&mut world(None), AT, storm_of(Falling { rain, wet, ..Default::default() }), 0);
            t.storm.flash = flash;
            let v = render::View { sun_dir: Vec3::new((1.0 - up * up).sqrt(), -up, 0.0), sun: Vec3::ONE, ..view() };
            t.storm(&v).map_or(0.0, |s| s.rainbow)
        };
        assert!(bow(0.0, 1.0, 0.3, 0.0) > 0.9, "the control");
        assert!((bow(0.2, 1.0, 0.3, 0.0) - 0.5).abs() < 0.01);
        for (what, b) in [("heavy", bow(1.0, 1.0, 0.3, 0.0)), ("night", bow(0.0, 1.0, -0.2, 0.0)), ("noon", bow(0.0, 1.0, 0.9, 0.0)), ("a flash", bow(0.0, 1.0, 0.3, 0.5)), ("dry", bow(0.0, 0.0, 0.3, 0.0))] {
            assert_eq!(b, 0.0, "{what}");
        }
    }
}
