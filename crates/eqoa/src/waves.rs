//! The waves a storm raises on open water, for Improved Water (Options >
//! Extended > Graphics > World; `render::Sea`, `water.wgsl`'s `water_waves`):
//! how hard the storm has worked the sea so far, and where the water is open
//! enough for it. The more rain, snow or sand, the higher; in clear weather
//! a gentle swell. A look only: the swimming, the collision and what the
//! server knows are the game's. Nothing here runs with the option off.

use crate::tempest::{Falling, highest_in};
use glam::Vec3;
use render::{SEA_CELL, SEA_CELLS, Sea};
use vi::coll::CollRay;
use vi::fpu::Ee;
use vi::scene::{Filter, FilterKind};
use vi::vect::Vect3;
use vi::world::World;

/// The seconds a sea takes to rise from calm to its highest, and to go down.
const RISES_S: f32 = 30.0;
const FALLS_S: f32 = 75.0;
/// What there always is on open water: a gentle swell.
const SWELL: f32 = 0.2;
/// The way the waves run, always the one: they are seen at all times, and
/// another way would be other waves, at once.
const TOWARD: [f32; 2] = [0.926, 0.379];
/// Cells asked of the world in a frame while some are not known, and a second
/// once all are (the zones stream in).
const BEHIND: usize = 24;
const AGAIN: f32 = 60.0;
/// How long the waves take to rise where the water is found to be open (s).
const OPENS_S: f32 = 2.0;
/// How far over and under the player water is looked for (from a cliff the sea
/// is far down).
const OVER: f32 = 120.0;
const UNDER: f32 = 400.0;
/// Water this deep has its waves whole.
const DEEP: f32 = 3.0;
/// The cells each way round one that say how open it is: 11 by 11, 264 units
/// (a river as wide as Mayfly Glade's, 80 or so, is a third of that; a
/// straight shore's sea is half).
const ROUND: i32 = 5;
/// `highest_in`'s mark of a liquid's surface.
const LIQUID: f32 = render::tempest::LIQUID;

const N: i32 = SEA_CELLS as i32;

fn place(c: [i32; 2]) -> usize {
    (c[1].rem_euclid(N) * N + c[0].rem_euclid(N)) as usize
}

fn smooth(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// The water open to the sky at (x, z): its height, and its depth to `DEEP`;
/// depth 0 on land, under a roof or a pier and in a liquid that is not water.
/// `None` where nothing is: the zone is not in.
fn depth(world: &mut World<Ee>, x: f32, y: f32, z: f32) -> Option<(f32, f32)> {
    let h = highest_in(world, x, y + OVER, y - UNDER, z);
    if h < y - UNDER - 1.0 {
        return None;
    }
    if h <= LIQUID * 0.5 {
        return Some((0.0, h));
    }
    let h = h - LIQUID;
    if world.env_flags(&Vect3::of(x, h - 0.1, z)) != 1 {
        return Some((0.0, h));
    }
    let mut r = CollRay::default();
    r.init(Vect3::of(x, h, z), Vect3::of(x, h - DEEP, z));
    Some((if world.collide_ray(&mut r, &mut Filter::new(FilterKind::Scene, -1)) { (h - r.hit_point().y.0).clamp(0.0, DEEP) } else { DEEP }, h))
}

/// A cell looked at: which, the depth of its water and its height (`None`:
/// nothing there yet).
type Cell = ([i32; 2], Option<(f32, f32)>);

pub struct Waves {
    /// 0 to 1, `None` before the first frame of a place: a storm already
    /// there has its sea up
    strength: Option<f32>,
    stepped: Option<i64>,
    known: Vec<Option<Cell>>,
    /// how open the water is, as found, and as drawn: eased toward it, so no
    /// wave comes or goes at once
    found: Vec<u8>,
    eased: Vec<f32>,
    open: Box<[u8; SEA_CELLS * SEA_CELLS]>,
    /// the player's cell `found` was made for, and whether what is round the
    /// player has been looked at since it came here
    made: Option<[i32; 2]>,
    begun: bool,
    settled: bool,
    /// the sea's height
    level: Option<f32>,
    order: Vec<[i32; 2]>,
    round: usize,
    owed: f32,
}

impl Default for Waves {
    fn default() -> Self {
        let mut order: Vec<[i32; 2]> = (-N / 2..N / 2).flat_map(|z| (-N / 2..N / 2).map(move |x| [x, z])).collect();
        order.sort_by_key(|[x, z]| x * x + z * z);
        Waves { strength: None, stepped: None, known: vec![None; SEA_CELLS * SEA_CELLS], found: vec![0; SEA_CELLS * SEA_CELLS], eased: vec![0.0; SEA_CELLS * SEA_CELLS], open: Box::new([0; SEA_CELLS * SEA_CELLS]), made: None, begun: false, settled: false, level: None, order, round: 0, owed: 0.0 }
    }
}

impl Waves {
    /// Another place: its sea is not the last one's.
    pub fn forget(&mut self) {
        (self.strength, self.stepped, self.made, self.owed) = (None, None, None, 0.0);
        self.known.fill(None);
        self.found.fill(0);
        self.eased.fill(0.0);
        self.open.fill(0);
        (self.begun, self.settled, self.level) = (false, false, None);
    }

    /// One frame at scene time `time` (ms), the player's feet at `at`.
    pub fn frame(&mut self, world: &mut World<Ee>, at: Vec3, f: &Falling, loading: bool, time: i64) {
        // (Underwater Life asks it where the sea is)
        let c = crate::settings::client();
        if !(c.improved_water || c.underwater_life != crate::sealife::OFF) || loading {
            if self.stepped.is_some() {
                self.forget();
            }
            return;
        }
        let dt = self.stepped.map_or(0.0, |t| (time - t).max(0) as f32 / 1000.0);
        self.stepped = Some(time);
        self.blow(f, dt);
        self.look(at, dt, |x, z| depth(world, x, at.y, z));
    }

    /// The storm works the sea up, or leaves it to go down.
    fn blow(&mut self, f: &Falling, dt: f32) {
        // deep in a dungeon there is no weather
        let out = ((f.outdoors - 0.01) / 0.09).clamp(0.0, 1.0);
        let storm = f.rain.max(f.snow).max(f.sand).max(f.whiteout).clamp(0.0, 1.0) * out;
        self.strength = Some(match self.strength {
            None => storm,
            Some(s) => s + (storm - s).clamp(-dt / FALLS_S, dt / RISES_S),
        });
    }

    /// Where the water is open round `at`, `depth` answering for a cell's
    /// middle: the unknown cells first, the nearest first, then all again.
    fn look(&mut self, at: Vec3, dt: f32, mut depth: impl FnMut(f32, f32) -> Option<(f32, f32)>) {
        let mid = [at.x, at.z].map(|v| (v / SEA_CELL).floor() as i32);
        let mut left = BEHIND;
        let mut new = self.made != Some(mid);
        let mut ask = |known: &mut Vec<Option<Cell>>, c: [i32; 2]| {
            let d = depth((c[0] as f32 + 0.5) * SEA_CELL, (c[1] as f32 + 0.5) * SEA_CELL);
            known[place(c)].replace((c, d)) != Some((c, d))
        };
        // (a place come into the map has nothing of the one gone from there)
        if new {
            for o in &self.order {
                let c = [mid[0] + o[0], mid[1] + o[1]];
                let k = place(c);
                if self.known[k].is_none_or(|k| k.0 != c) {
                    (self.found[k], self.eased[k], self.open[k]) = (0, 0.0, 0);
                }
            }
        }
        // (all there is round the player is known, and it has not moved on)
        if new || !self.settled {
            self.settled = true;
            for o in &self.order {
                let c = [mid[0] + o[0], mid[1] + o[1]];
                if self.known[place(c)].is_some_and(|(of, _)| of == c) {
                    continue;
                }
                if left == 0 {
                    self.settled = false;
                    break;
                }
                left -= 1;
                new |= ask(&mut self.known, c);
            }
        }
        if left == BEHIND {
            // (slower where there is no water at all)
            self.owed = (self.owed + if self.level.is_some() { AGAIN } else { AGAIN * 0.2 } * dt).min(BEHIND as f32);
            while self.owed >= 1.0 {
                self.owed -= 1.0;
                let o = self.order[self.round % self.order.len()];
                self.round = (self.round + 1) % self.order.len();
                new |= ask(&mut self.known, [mid[0] + o[0], mid[1] + o[1]]);
            }
        }
        if new {
            self.made = Some(mid);
            self.measure(mid);
        }
        // nothing is drawn before what is near is known; then it is there
        let near = self.order[..121].iter().all(|o| {
            let c = [mid[0] + o[0], mid[1] + o[1]];
            self.known[place(c)].is_some_and(|k| k.0 == c)
        });
        let first = near && !self.begun;
        self.begun |= near;
        if self.begun {
            let step = if first { f32::INFINITY } else { dt * 255.0 / OPENS_S };
            for ((e, &f), o) in self.eased.iter_mut().zip(&self.found).zip(self.open.iter_mut()) {
                let f = f as f32;
                if *e != f {
                    *e += (f - *e).clamp(-step, step);
                    *o = e.round() as u8;
                }
            }
        }
    }

    /// How open the water is in each cell round `mid`: by how much of what lies
    /// round it is water (a river, a pond or a moat is sheltered) and its
    /// depth; and the height of the most open, the sea's.
    fn measure(&mut self, mid: [i32; 2]) {
        // the sums of all before each cell, along both ways: a square's is four
        // of them, however wide (each cell by each of its 121 neighbours was
        // half a millisecond)
        const W: usize = SEA_CELLS + 1;
        let (mut wet, mut all) = ([0u16; W * W], [0u16; W * W]);
        let corner = [mid[0] - N / 2, mid[1] - N / 2];
        let at = |x: usize, z: usize| {
            let c = [corner[0] + x as i32, corner[1] + z as i32];
            self.known[place(c)].filter(|k| k.0 == c).and_then(|k| k.1)
        };
        for z in 0..SEA_CELLS {
            for x in 0..SEA_CELLS {
                let d = at(x, z);
                let i = (z + 1) * W + x + 1;
                wet[i] = d.is_some_and(|d| d.0 > 0.3) as u16 + wet[i - 1] + wet[i - W] - wet[i - W - 1];
                all[i] = d.is_some() as u16 + all[i - 1] + all[i - W] - all[i - W - 1];
            }
        }
        let (mut best, mut level) = (0.0, None);
        let mut found = vec![0u8; SEA_CELLS * SEA_CELLS];
        for z in 0..SEA_CELLS {
            for x in 0..SEA_CELLS {
                let Some((deep, high)) = at(x, z) else { continue };
                let r = ROUND as usize;
                let (x0, x1, z0, z1) = (x.saturating_sub(r), (x + r + 1).min(SEA_CELLS), z.saturating_sub(r), (z + r + 1).min(SEA_CELLS));
                let sum = |s: &[u16; W * W]| (s[z1 * W + x1] + s[z0 * W + x0] - s[z0 * W + x1] - s[z1 * W + x0]) as f32;
                let open = smooth((sum(&wet) / sum(&all) - 0.4) / 0.25) * (0.4 + 0.6 * smooth(deep / DEEP));
                found[place([corner[0] + x as i32, corner[1] + z as i32])] = (open * 255.0).round() as u8;
                if deep > 0.3 && open > best {
                    (best, level) = (open, Some(high));
                }
            }
        }
        self.found = found;
        self.level = level;
    }

    pub fn describe(&self) -> String {
        let asked = self.known.iter().flatten().count();
        let wet = self.known.iter().flatten().filter(|k| k.1.is_some_and(|d| d.0 > 0.3)).count();
        format!("waves: storm {:.2}, {asked} cells asked, {wet} water, {} open, the sea at {:?}", self.strength.unwrap_or(0.0), self.open.iter().filter(|&&o| o > 127).count(), self.level)
    }

    /// The open sea's height near, where it has been found.
    pub fn level(&self) -> Option<f32> {
        self.level
    }

    /// The waves to draw, if there are any.
    pub fn sea(&self) -> Option<Sea> {
        let storm = self.strength?;
        Some(Sea { strength: SWELL + (1.0 - SWELL) * storm, toward: TOWARD, level: self.level, open: self.open.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storm(rain: f32, wind: [f32; 2]) -> Falling {
        Falling { rain, wind, outdoors: 1.0, ..Default::default() }
    }

    /// The sea rises with the storm over half a minute, no faster at any
    /// frame rate, higher the harder it rains, and goes down more slowly.
    #[test]
    fn a_storm_raises_the_sea_and_it_goes_down() {
        for fps in [30, 165] {
            let mut w = Waves::default();
            let dt = 1.0 / fps as f32;
            w.blow(&storm(0.0, [0.0; 2]), 0.0);
            assert_eq!(w.sea().map(|s| s.strength), Some(SWELL), "a swell in clear weather");
            let mut run = |w: &mut Waves, rain: f32, s: i32| (0..s * fps).for_each(|_| w.blow(&storm(rain, [4.0, 1.0]), dt));
            run(&mut w, 1.0, 15);
            assert!((w.strength.unwrap() - 0.5).abs() < 0.01, "half up at {fps} fps: {:?}", w.strength);
            run(&mut w, 1.0, 30);
            assert_eq!(w.strength, Some(1.0));
            run(&mut w, 0.5, 60);
            assert!((w.strength.unwrap() - 0.5).abs() < 0.01, "a lesser storm's");
            run(&mut w, 0.0, 20);
            assert!(w.sea().is_some_and(|s| s.strength > SWELL), "still high after the rain");
            run(&mut w, 0.0, 30);
            assert_eq!(w.sea().map(|s| s.strength), Some(SWELL), "a swell again");
        }
    }

    /// A storm there on arrival has its sea up.
    #[test]
    fn a_storm_on_arrival() {
        let mut w = Waves::default();
        assert!(w.sea().is_none(), "nothing known yet");
        w.blow(&storm(1.0, [0.0, 3.0]), 0.0);
        assert_eq!(w.sea().map(|s| s.strength), Some(1.0));
    }

    /// The open sea has its waves whole, its shore less, a river and a pond
    /// none, and dry land none; a cell the player walked away from is not
    /// taken for the one now at its place.
    #[test]
    fn rivers_and_ponds_are_sheltered() {
        let world = |x: f32, z: f32| -> Option<(f32, f32)> {
            let sea = x > 1250.0;
            let river = (z - 1000.0).abs() < 40.0;
            let pond = (x - 900.0).hypot(z - 1200.0) < 45.0;
            Some((if sea || river || pond { DEEP } else { 0.0 }, 50.0))
        };
        let mut w = Waves::default();
        let at = Vec3::new(1150.0, 0.0, 1150.0);
        (0..140).for_each(|_| w.look(at, 0.033, world));
        let open = |w: &Waves, x: f32, z: f32| w.open[place([(x / SEA_CELL).floor() as i32, (z / SEA_CELL).floor() as i32])];
        assert_eq!(open(&w, 1400.0, 1200.0), 255, "the open sea");
        let shore = open(&w, 1262.0, 1250.0);
        assert!((40..200).contains(&shore), "its shore: {shore}");
        assert!(open(&w, 1000.0, 1000.0) < 12, "the river: {}", open(&w, 1000.0, 1000.0));
        assert!(open(&w, 900.0, 1200.0) < 12, "the pond: {}", open(&w, 900.0, 1200.0));
        assert_eq!(open(&w, 1000.0, 1300.0), 0, "dry land");
        // on over the land: no sea comes along
        let far = Vec3::new(1150.0 - 768.0, 0.0, 1500.0);
        w.look(far, 0.033, world);
        assert_eq!(open(&w, far.x, far.z), 0);
        assert!(w.open.iter().all(|&o| o == 0), "another place's sea");
    }

    /// Water found to be open gets its waves over `OPENS_S`, never at once.
    #[test]
    fn waves_rise_where_the_water_opens() {
        let mut w = Waves::default();
        let at = Vec3::new(1150.0, 0.0, 1150.0);
        (0..140).for_each(|_| w.look(at, 0.033, |_, _| Some((0.0, 50.0))));
        assert!(w.open.iter().all(|&o| o == 0) && w.level.is_none());
        let (mut last, mut most) = (w.open.clone(), 0);
        for _ in 0..1000 {
            w.look(at, 0.033, |_, _| Some((DEEP, 50.0)));
            most = most.max(w.open.iter().zip(last.iter()).map(|(a, b)| a.abs_diff(*b)).max().unwrap());
            last = w.open.clone();
        }
        assert!(w.open.iter().all(|&o| o == 255) && w.level == Some(50.0));
        assert!(most <= 6, "a step of {most} in a frame");
    }

    /// What it costs while the map fills, and after.
    #[test]
    #[ignore = "a measurement"]
    fn cost() {
        for frames in [43, 2000] {
            let mut w = Waves::default();
            let at = std::time::Instant::now();
            (0..frames).for_each(|_| w.look(Vec3::new(1150.0, 0.0, 1150.0), 0.016, |x, _| Some((if x > 1250.0 { DEEP } else { 0.0 }, 50.0))));
            eprintln!("{frames} frames: {:.1} us each", at.elapsed().as_secs_f64() * 1e6 / frames as f64);
        }
    }

    /// Off, nothing is asked of the world; in a sea, the waves are drawn.
    #[test]
    fn only_with_improved_water() {
        let was = crate::settings::client();
        let mut world = crate::tempest::tests::world(Some(50.0));
        let mut w = Waves::default();
        let at = Vec3::new(25_300.0, 60.0, 15_730.0);
        for on in [false, true] {
            crate::settings::set_client(crate::settings::ClientOptions { improved_water: on, ..was.clone() });
            (0..140).for_each(|k| w.frame(&mut world, at, &storm(1.0, [4.0, 1.0]), false, k * 33));
            let sea = w.sea();
            assert_eq!(sea.is_some(), on);
            assert_eq!(sea.is_some_and(|s| s.open.iter().all(|&o| o == 255)), on, "all open sea");
        }
        w.frame(&mut world, at, &storm(1.0, [4.0, 1.0]), true, 5000);
        assert!(w.sea().is_none(), "none under the loading screen");
        crate::settings::set_client(was);
    }
}
