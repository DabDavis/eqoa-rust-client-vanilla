//! The water the eye is in, for Improved Water seen from under it (Options >
//! Extended > Graphics > World; drawn by `render::undersea`): its surface's
//! height over the eye, its depth, whether it is the sea, and how much sun
//! gets into it. A look only; nothing here runs with the option off, nor for
//! lava, slime or mud, which keep the game's own fog.

use glam::Vec3;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use render::undersea::{LAPS, Under};
use vi::coll::{CollRay, EnvRay};
use vi::fpu::Ee;
use vi::scene::{Filter, FilterKind};
use vi::vect::Vect3;
use vi::world::World;

/// A volume's flag of water, among the liquids' (`World::env_flags`).
const WATER: u32 = 1;
/// How far over the eye its surface is looked for, and under it the bottom.
const OVER: f32 = 400.0;
const UNDER: f32 = 60.0;
/// How near the sea's height a surface is the sea's (`waves`).
const SAME: f32 = 1.0;
/// How long the bottom's depth takes to follow the bottom (s).
const FOLLOWS_S: f32 = 0.6;

/// Tunaria's sea, the same height on all its shores (rivers and lakes are not).
const SEA: f32 = 51.32;

/// The sea's height in world `land`: Tunaria's own; none round Lake Rathe;
/// elsewhere that of the open water near (`waves`), if there is any.
pub fn sea_level(land: Option<i32>, open: Option<f32>) -> Option<f32> {
    match land {
        None | Some(0) => Some(SEA),
        Some(1) => None,
        _ => open,
    }
}

/// Whether the renderer has Improved Water on and what it takes from under it
/// (`Renderer::draws_undersea`): its programs may still be on their way, or
/// refused, and until then the water is the game's.
static DRAWN: AtomicBool = AtomicBool::new(false);
/// And whether this frame's eye is in water whose surface was found (`frame`):
/// where it was not there is no haze, and the game's fog stays.
static HAZED: AtomicBool = AtomicBool::new(false);

pub fn set_drawn(on: bool) {
    DRAWN.store(on && !crate::vr::on(), Relaxed);
    HAZED.store(false, Relaxed);
}

/// Whether the water of `flags` is drawn as Improved Water from under it, its
/// own haze for the game's fog.
pub fn drawn_in(flags: u32) -> bool {
    flags != !0 && flags & 0xF == WATER && HAZED.load(Relaxed)
}

/// The water at `at` in `world`, or just under it: the height of its surface.
pub fn surface_over(world: &mut World<Ee>, at: Vec3) -> Option<f32> {
    let wet = |w: &World<Ee>, y: f32| {
        let f = w.env_flags(&Vect3::of(at.x, y, at.z));
        f != !0 && f & 0xF == WATER
    };
    let from = if wet(world, at.y) {
        at.y
    } else if wet(world, at.y - LAPS) {
        at.y - LAPS
    } else {
        return None;
    };
    let mut r = EnvRay::default();
    r.init(Vect3::of(at.x, from, at.z), Vect3::of(at.x, from + OVER, at.z), 0xF);
    // (the first leaf reported is the one it starts in: on from there)
    let mut top = from;
    for _ in 0..8 {
        if !world.collide_env(&mut r) {
            break;
        }
        let y = r.hit_point().y.0;
        if y > top && !wet(world, y + 0.02) {
            return Some(y);
        }
        top = top.max(y) + 0.01;
        r.init(Vect3::of(at.x, top, at.z), Vect3::of(at.x, from + OVER, at.z), 0xF);
    }
    None
}

/// What is kept from frame to frame.
#[derive(Default)]
pub struct Undersea {
    deep: Option<(i64, f32)>,
}

impl Undersea {
    /// The water the eye at `eye` is in at scene time `now` (ms): `sea` the
    /// open sea's height near it and how rough it is, `sunny` how much sun
    /// there is over it.
    pub fn frame(&mut self, world: &mut World<Ee>, eye: Vec3, sea: Option<(f32, f32)>, sunny: f32, now: i64) -> Option<Under> {
        let Some(level) = DRAWN.load(Relaxed).then(|| surface_over(world, eye)).flatten() else {
            self.deep = None;
            return None;
        };
        HAZED.store(true, Relaxed);
        let mut r = CollRay::default();
        r.init(Vect3::of(eye.x, level - 0.05, eye.z), Vect3::of(eye.x, level - UNDER, eye.z));
        let found = if world.collide_ray(&mut r, &mut Filter::new(FilterKind::Scene, -1)) { level - r.hit_point().y.0 } else { UNDER };
        let deep = match self.deep {
            Some((then, d)) => d + (found - d) * (1.0 - (-((now - then).max(0) as f32) / 1000.0 / FOLLOWS_S).exp()),
            None => found,
        };
        self.deep = Some((now, deep));
        let salt = sea.filter(|s| (s.0 - level).abs() < SAME);
        Some(Under { level, deep, fresh: if salt.is_some() { 0.0 } else { 1.0 }, rough: salt.map_or(0.15, |s| s.1), sunny })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off Freeport, with the disc: the surface over an eye in the sea is the
    /// sea's, at any depth and with the eye just over it; well over it and on
    /// land there is none.
    #[test]
    fn the_surface_is_found_from_under_it() {
        let Some(mut w) = crate::walker::tests::tunaria_round(25225.0, 16600.0) else { return };
        for y in [30.0, 46.0, 51.2, SEA + LAPS * 0.5] {
            let got = surface_over(&mut w, Vec3::new(25225.0, y, 16600.0)).unwrap_or_else(|| panic!("none over {y}"));
            assert!((got - SEA).abs() < 0.05, "{got} over {y}");
        }
        for (what, at) in [("in the air", Vec3::new(25225.0, 53.0, 16600.0)), ("on land", Vec3::new(25150.0, 57.0, 16668.0))] {
            assert_eq!(surface_over(&mut w, at), None, "{what}");
        }
    }

    #[test]
    fn whose_sea() {
        assert_eq!((sea_level(Some(0), Some(48.0)), sea_level(Some(1), Some(48.0)), sea_level(Some(2), Some(48.0))), (Some(SEA), None, Some(48.0)));
    }
}
