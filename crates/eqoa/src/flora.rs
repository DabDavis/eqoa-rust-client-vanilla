//! The radial flora (`VIRadialFloraSystem`, `vi::flora`, held to the decomp
//! by the decomp's oracle, `oracle_flora`): the plants the game grows round the camera
//! out of each zone's flora tables, a 3 x 3 grid of 40-unit swatches that
//! follows it, the plants within 40 units drawn farthest first and faded out
//! from 10. `VIScene::Render` updates it at the camera before the world draws
//! and draws it between the rooms' deferred list and the actors': here its
//! draws go after the zone groups and before the moving models (`viewer`).
//!
//! The client's: zones stream in after arriving, where CLIENT resets the
//! flora once, after `EnterWorld` has loaded the zones round the player. So
//! a swatch made over a zone not in yet (and grown empty) is let go when the
//! zone comes in, and the next update makes it again as the game would have
//! made it (each swatch is seeded off its own sub-cell). Each flora sprite is
//! a model of its own on the GPU (`Renderer::upload_flora`), made when a
//! plant of it is first drawn, with room for Render's 700; a run of plants of
//! one model in the drawing order is one draw (`Draw::Instances`), so they
//! are drawn in the game's order.
//!
//! Two of the client's own (Heirloom petition 3197, 2026-11-26, Graphics >
//! Foliage), the game's by default: Foliage Density, more plants grown by
//! the game's own rule (`vi::flora::System::density`: the game's plants
//! first, then a pass or two more off seeds of their own), with room for
//! that many more drawn; and Foliage Reacts, the plants round a player or a
//! creature leaning away from it and easing back once it has passed
//! (`vi::field::lean`): each plant's instance matrix sheared at its root, so
//! the vertex shader bends it (its top furthest) with nothing new on the GPU.
//! A third (Heirloom petition 3356, 2026-11-27): Foliage Distance, the
//! plants drawn out to 1.5, 2 or 3 times the game's 40 units on a grid of as
//! many more swatches, the game's fade stretched to the radius and the outer
//! quarter grown in from nothing (`vi::flora::System::distance`); Retail,
//! the game's, exactly as before.
//!
//! Denser or farther than the game's, thousands of plants are drawn where the
//! game draws 700 at most: those are picked, faded and put in order by
//! `vi::field` (2026-12-29, Slagbreath 8042 and 7858: at 3x and 300% they
//! took a third of a frame, half of it picking them and half their draws, one
//! nearly every plant). At the game's density and distance they are the
//! game's own list, `System::render`'s, in its order.

use esf::Library;
use glam::Mat4;
use render::wgpu;
use std::collections::HashMap;
use vi::field::{Field, Stand, bent, ease, key, lean};
use vi::flora::{Drawn, Frustum, System};
use vi::fpu::{Ee, F};
use vi::geom::Plane;
use vi::vect::Vect3;
use vi::world::World;

pub use vi::field::Mover;

/// How many swatches past the nine round the eye are grown a frame, with
/// Foliage Distance farther: each is about a millisecond's work, and its
/// plants are still nothing where it first comes in (`vi::field`).
const SWATCHES_A_FRAME: usize = 1;

/// The plants of `drawn` that the options' Flora draws at `share`
/// (`settings::share_keeps`): each by where it stands, so a plant is drawn
/// at every frame or at none, whatever the order `Render` sorts them in; at
/// all of it `drawn` as it is (the game's), at 0 none. The flora's state
/// (`vi::flora`, its swatches and `rand()`) is the game's either way.
pub fn kept(mut drawn: Vec<Drawn<Ee>>, share: u8) -> Vec<Drawn<Ee>> {
    if share < crate::settings::SHARE_FULL {
        drawn.retain(|d| crate::settings::share_keeps(plant_key(d), share));
    }
    drawn
}

/// Where a plant stands: its world matrix's place.
fn root(d: &Drawn<Ee>) -> [f32; 3] {
    let t = &d.world.m[3];
    [t.x.0, t.y.0, t.z.0]
}

/// A plant's key: where it stands, to the bit.
fn plant_key(d: &Drawn<Ee>) -> u64 {
    key(root(d))
}

#[derive(Default)]
pub struct Flora {
    sys: System<Ee>,
    /// The plants at a density or a distance past the game's (`own`: none).
    field: Field,
    /// The game's own: this frame's by their sprites, and whether they are
    /// what is drawn (`frame`).
    stands: Vec<(i32, Stand)>,
    own: bool,
    /// Each flora sprite's model (by scene sprite), or None where it builds none.
    models: HashMap<usize, Option<render::GpuModel>>,
    /// Which zones were in at the last frame (`World::loaded`).
    loaded: Vec<bool>,
    /// This frame's draws: a model and its instances' range.
    runs: Vec<(usize, std::ops::Range<u32>)>,
    /// The plants grown, drawn and leaning at the last frame (`describe`).
    grown: usize,
    drawn: usize,
    leaning: usize,
    /// The game's plants' leans (Foliage Reacts), and when they last moved.
    react: React,
    last: Option<web_time::Instant>,
}

impl Flora {
    pub fn new() -> Self {
        Self::default()
    }

    /// `VIScene::Render`'s two calls: `Update(cam.m_position)`, then
    /// `Render(cam)` through the view's frustum (`view_proj`'s planes, the
    /// window's own shape: a wide window sees the plants at its sides).
    /// `movers`: the players and creatures round the eye, which the plants
    /// lean from with Foliage Reacts on. `whole`: every swatch grown now (a
    /// shot, which has no frames to come).
    pub fn frame(&mut self, world: &mut World<Ee>, eye: &Vect3<Ee>, view_proj: Mat4, movers: &[Mover], whole: bool) {
        let c = crate::settings::client();
        // Foliage Density: every swatch grown again, and the models made
        // again with room for as many more drawn
        let density = c.foliage_density.clamp(1, vi::flora::DENSITY_MOST);
        // and Foliage Distance: the grid grown again, its models with room
        // for the radius's area
        let distance = crate::settings::foliage_distance_drawn(&c);
        if self.sys.density != density || self.sys.distance != distance {
            self.sys.density = density;
            self.sys.distance = distance;
            self.sys.reset();
            self.field.clear();
            self.models.clear();
            self.runs.clear();
        }
        self.sys.at_once = if whole { usize::MAX } else { SWATCHES_A_FRAME };
        let came: Vec<i32> = world.loaded.iter().enumerate().filter(|&(z, &now)| now && !self.loaded.get(z).copied().unwrap_or(false)).map(|(z, _)| z as i32).collect();
        if !came.is_empty() {
            for s in self.sys.swatches.iter_mut() {
                if s.as_ref().is_some_and(|s| came.contains(&s.loc.zone)) {
                    *s = None;
                }
            }
        }
        self.loaded.clone_from(&world.loaded);
        self.sys.update(world, eye);
        self.grown = self.sys.swatches.iter().flatten().map(|s| s.insts.len()).sum();
        let now = web_time::Instant::now();
        let dt = self.last.replace(now).map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32()).min(0.25);
        let at = eye.to_array();
        let near = c.foliage_reacts.then(|| nearest(movers, at, self.sys.radius().0));
        let planes = crate::particles::frustum(view_proj).map(|p| p.to_array());
        self.own = density == 1 && distance == vi::flora::DISTANCE_RETAIL;
        if self.own {
            self.game(eye, &planes, c.flora, near.as_deref(), dt);
        } else {
            let share = |k| crate::settings::share_keeps(k, c.flora);
            let keep: Option<&dyn Fn(u64) -> bool> = if c.flora < crate::settings::SHARE_FULL { Some(&share) } else { None };
            self.field.frame(&self.sys, &planes, at, keep, near.as_deref(), dt);
            (self.drawn, self.leaning) = self.field.drawn();
        }
    }

    /// The game's plants (`VIRadialFloraSystem::Render`), in its order.
    fn game(&mut self, eye: &Vect3<Ee>, planes: &[[f32; 4]; 6], share: u8, movers: Option<&[Mover]>, dt: f32) {
        let mut fr = Frustum::<Ee>::default();
        for (q, p) in fr.planes.iter_mut().zip(planes) {
            *q = Plane { n: Vect3::of(-p[0], -p[1], -p[2]), d: F::new(-p[3]) };
        }
        let drawn = kept(self.sys.render(&fr, eye), share);
        let leans = match movers {
            Some(m) => self.react.step(drawn.iter().map(|d| (plant_key(d), root(d))), m, dt),
            None => {
                self.react = React::default();
                Vec::new()
            }
        };
        self.drawn = drawn.len();
        self.leaning = leans.iter().filter(|l| **l != [0.0, 0.0]).count();
        for (_, s) in &mut self.stands {
            s.places.clear();
            s.fades.clear();
        }
        self.runs.clear();
        for (k, d) in drawn.iter().enumerate() {
            let Ok(sprite) = usize::try_from(d.prim) else { continue };
            let i = self.stands.iter().position(|s| s.0 == d.prim).unwrap_or_else(|| {
                self.stands.push((d.prim, Stand::default()));
                self.stands.len() - 1
            });
            let s = &mut self.stands[i].1;
            let at = s.places.len() as u32;
            s.places.push(bent(d.world.to_cols(), leans.get(k).copied().unwrap_or_default()));
            s.fades.push([0.0, 0.0, 0.0, d.alpha.0]);
            match self.runs.last_mut() {
                Some((m, r)) if *m == sprite && r.end == at => r.end += 1,
                _ => self.runs.push((sprite, at..at + 1)),
            }
        }
    }

    /// The plants of `frame` given to the GPU: each model made the first time
    /// a plant of it is drawn (`world.sprite_refs`: the flora sprite's
    /// record), its instances and their fades written in the drawing order,
    /// and a run of one model a draw.
    pub fn upload(&mut self, renderer: &mut render::Renderer, device: &wgpu::Device, queue: &wgpu::Queue, lib: &Library, world: &World<Ee>) {
        let shown: Vec<(i32, &Stand)> = if self.own { self.stands.iter().map(|(p, s)| (*p, s)).collect() } else { self.field.stands().collect() };
        if !self.own {
            self.runs.clear();
            self.runs.extend(self.field.runs().iter().filter_map(|(m, r)| Some((usize::try_from(shown[*m].0).ok()?, r.clone()))));
        }
        for (sprite, s) in shown {
            let Ok(sprite) = usize::try_from(sprite) else { continue };
            if s.places.is_empty() {
                continue;
            }
            let model = self.models.entry(sprite).or_insert_with(|| {
                let r = world.sprite_refs.get(sprite)?;
                let m = lib.file(r.file).build_model(r.node)?;
                Some(renderer.upload_flora(device, queue, &m, self.sys.drawn_most(), &render::library_textures(lib)))
            });
            if let Some(g) = model {
                renderer.set_plants(queue, g, &s.places, &s.fades);
            }
        }
        let models = &self.models;
        self.runs.retain(|(s, _)| models.get(s).is_some_and(|m| m.is_some()));
    }

    /// This frame's draws, farthest plant first.
    pub fn draws(&self) -> impl Iterator<Item = render::Draw<'_>> {
        self.runs.iter().filter_map(|(s, r)| self.models.get(s)?.as_ref().map(|m| render::Draw::Instances(m, r.clone())))
    }

    /// Lets every plant go (Flora turned off): the swatches are grown again
    /// when it is turned on.
    pub fn clear(&mut self) {
        self.sys.reset();
        self.field.clear();
        self.stands.clear();
        self.runs.clear();
        self.react = React::default();
        (self.grown, self.drawn, self.leaning) = (0, 0, 0);
    }

    pub fn describe(&self) -> String {
        let swatches = self.sys.swatches.iter().flatten().count();
        format!(
            "flora: {} plants in {swatches} swatches, {} drawn in {} runs, {} models, density {}, distance {}%, {} leaning",
            self.grown,
            self.drawn,
            self.runs.len(),
            self.models.values().flatten().count(),
            self.sys.density,
            self.sys.distance,
            self.leaning
        )
    }
}

/// The most bodies the plants lean from at once: the nearest the eye.
pub const MOVERS: usize = 8;
/// How far past the flora's radius (the game's 40, or Foliage Distance's) a
/// body is looked for round the eye: a body's reach.
const MOVER_PAST: f32 = 8.0;

/// The `MOVERS` bodies nearest `eye`, within the flora's `radius` and
/// `MOVER_PAST`, nearest first.
pub fn nearest(movers: &[Mover], eye: [f32; 3], radius: f32) -> Vec<Mover> {
    let d2 = |m: &Mover| (0..3).map(|k| (m.at[k] - eye[k]) * (m.at[k] - eye[k])).sum::<f32>();
    let range = radius + MOVER_PAST;
    let mut v: Vec<(f32, Mover)> = movers.iter().map(|m| (d2(m), *m)).filter(|(d, m)| *d < range * range && m.reach > 0.0 && d.is_finite()).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().take(MOVERS).map(|(_, m)| m).collect()
}

/// The game's plants' leans: each drawn one's by where it stands
/// (`plant_key`), eased from frame to frame; a plant first drawn (grown,
/// come into the view, or in a shot) starts at its lean, as it would stand
/// with the body there; one no longer drawn is let go.
#[derive(Default)]
struct React {
    bent: HashMap<u64, [f32; 2]>,
}

impl React {
    /// The leans of `plants` (one each, in their order: a key and a root)
    /// from `movers`, `dt` seconds on.
    fn step(&mut self, plants: impl Iterator<Item = (u64, [f32; 3])>, movers: &[Mover], dt: f32) -> Vec<[f32; 2]> {
        let mut out = Vec::new();
        let mut kept = HashMap::with_capacity(self.bent.len());
        for (key, root) in plants {
            let to = lean(root, movers);
            let now = self.bent.get(&key).map_or(to, |&was| ease(was, to, dt));
            kept.insert(key, now);
            out.push(now);
        }
        self.bent = kept;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vi::geom::Matrix44;

    fn plant(x: f32, z: f32) -> Drawn<Ee> {
        let mut world = Matrix44::<Ee>::identity();
        world.m[3].x = F::new(x);
        world.m[3].z = F::new(z);
        Drawn { world, prim: 0, pal: 0, alpha: F::ONE }
    }

    /// The ease: toward the lean quickly, back slowly, never past it; a plant
    /// first drawn at its lean; one no longer drawn let go; with nobody round
    /// every lean is none.
    #[test]
    fn leans_ease_in_and_back() {
        let mut r = React::default();
        let body = [Mover { at: [1.0, 0.0, 0.0], reach: 1.5 }];
        let plant = || std::iter::once((7u64, [0.0f32, 0.0, 0.0]));
        let to = lean([0.0, 0.0, 0.0], &body);
        assert_eq!(React::default().step(plant(), &body, 0.0), vec![to], "first drawn: at its lean");
        assert_eq!(r.step(plant(), &[], 1.0 / 60.0), vec![[0.0, 0.0]], "upright with nobody round");
        let first = r.step(plant(), &body, 1.0 / 60.0)[0];
        assert!(first[0] < 0.0 && first[0] > to[0], "on its way: {first:?} to {to:?}");
        let mut l = first;
        for _ in 0..60 {
            l = r.step(plant(), &body, 1.0 / 60.0)[0];
        }
        assert!((l[0] - to[0]).abs() < 1e-3, "there after a second: {l:?}");
        let back = r.step(plant(), &[], 1.0 / 60.0)[0];
        assert!(back[0] < 0.0 && back[0] > l[0], "easing back, not snapped: {back:?}");
        let in_step = (first[0] / to[0]).abs();
        let out_step = ((back[0] - l[0]) / l[0]).abs();
        assert!(out_step < in_step, "slower back ({out_step}) than in ({in_step})");
        for _ in 0..300 {
            l = r.step(plant(), &[], 1.0 / 60.0)[0];
        }
        assert_eq!(l, [0.0, 0.0], "upright again");
        r.step(std::iter::empty(), &[], 1.0 / 60.0);
        assert!(r.bent.is_empty(), "let go once not drawn");
        let mut fresh = React::default();
        assert_eq!(fresh.step(plant(), &[], 0.5), vec![[0.0, 0.0]], "nobody round: none");
    }

    /// The nearest bodies to the eye, `MOVERS` at most, none out of range.
    #[test]
    fn the_nearest_bodies() {
        let all: Vec<Mover> = (0..20).map(|k| Mover { at: [k as f32 * 4.0, 0.0, 0.0], reach: 1.0 }).collect();
        let n = nearest(&all, [0.0, 0.0, 0.0], 40.0);
        assert_eq!(n.len(), MOVERS);
        assert_eq!(n[0].at[0], 0.0);
        assert!(n.iter().all(|m| m.at[0] < 48.0));
        assert!(nearest(&all, [1000.0, 0.0, 0.0], 40.0).is_empty(), "none in range");
        // Foliage Distance: the bodies out at the farther plants are felt
        let one = [Mover { at: [100.0, 0.0, 0.0], reach: 1.0 }];
        assert!(nearest(&one, [0.0, 0.0, 0.0], 40.0).is_empty(), "past the game's 40");
        assert_eq!(nearest(&one, [0.0, 0.0, 0.0], 120.0).len(), 1, "inside 3x's 120");
    }

    /// Flora at all of it is `Render`'s list as it is, in its order; below,
    /// the plants kept are the same whatever order they come in, fewer at a
    /// lower share and none at 0. The control: half keeps some, not all.
    #[test]
    fn flora_keeps_the_same_plants_at_any_order() {
        let all: Vec<Drawn<Ee>> = (0..400).map(|k| plant((k % 20) as f32 * 1.7, (k / 20) as f32 * 2.3)).collect();
        let at = |v: &[Drawn<Ee>]| v.iter().map(|d| (d.world.m[3].x.0.to_bits(), d.world.m[3].z.0.to_bits())).collect::<Vec<_>>();
        assert_eq!(at(&kept(all.clone(), 100)), at(&all), "all: the game's list, in its order");
        assert!(kept(all.clone(), 0).is_empty(), "none");
        let half = kept(all.clone(), 50);
        assert!(!half.is_empty() && half.len() < all.len(), "the control: {}", half.len());
        let mut back = all.clone();
        back.reverse();
        let mut b = at(&kept(back, 50));
        b.reverse();
        assert_eq!(b, at(&half), "the same plants, sorted otherwise");
        let fewer = kept(all.clone(), 20);
        assert!(fewer.len() < half.len(), "fewer at 20 than at 50");
        let h = at(&half);
        assert!(at(&fewer).iter().all(|p| h.contains(p)), "a plant drawn at 20 is drawn at 50");
    }
}
