//! The main hand's pointer: where its ray meets the 2D layer's panel, the
//! camera a creature is picked through along it, and how it is drawn (a beam
//! in the world, a diamond on the panel). Pure but for the drawing.

use glam::{DMat4, DVec3, Mat4, Quat, Vec3};
use render::overlay::{Corner, Tri};

/// A flat picture before the seat, squarely facing it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pub centre: Vec3,
    /// metres
    pub size: (f32, f32),
    pub pixels: (u32, u32),
}

impl Board {
    /// The 2D layer's panel over the world.
    pub fn panel() -> Board {
        Board { centre: super::panel::middle(), size: super::panel::metres(), pixels: super::panel::SIZE }
    }

    /// The pixel a ray from `from` along `dir` meets, and how far off.
    pub fn hit(&self, from: Vec3, dir: Vec3) -> Option<([f32; 2], f32)> {
        if dir.z > -1e-3 {
            return None;
        }
        let t = (self.centre.z - from.z) / dir.z;
        if t <= 0.0 {
            return None;
        }
        let p = from + dir * t - self.centre;
        let (u, v) = (p.x / self.size.0 + 0.5, 0.5 - p.y / self.size.1);
        ((0.0..1.0).contains(&u) && (0.0..1.0).contains(&v)).then(|| ([u * self.pixels.0 as f32, v * self.pixels.1 as f32], t))
    }
}

/// The hand's tremor taken out of where it points: a small move is followed
/// slowly, a large one at once.
#[derive(Default)]
pub struct Steady(Option<Quat>);

impl Steady {
    /// Degrees a frame at which the pointer keeps up with the hand.
    const FREE: f32 = 1.5;

    pub fn frame(&mut self, turn: Option<Quat>) -> Option<Quat> {
        self.0 = turn.map(|q| match self.0 {
            Some(was) => was.slerp(q, (was.angle_between(q).to_degrees() / Self::FREE).clamp(0.2, 1.0)).normalize(),
            None => q,
        });
        self.0
    }
}

/// A ray in the world, in doubles: a hand at the world's far coordinates
/// would step 2 mm at a time in singles.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub from: DVec3,
    pub dir: DVec3,
}

impl Ray {
    /// The seat's ray `from` along `dir` seen from `base` (`vr::Rig::base`).
    pub fn of(base: DMat4, from: Vec3, dir: Vec3) -> Ray {
        let world = base.inverse();
        Ray { from: world.transform_point3(from.as_dvec3()), dir: world.transform_vector3(dir.as_dvec3()).normalize() }
    }

    /// The camera looking along it, narrow, so what the game's click finds in
    /// the middle of its picture is what the hand points at
    /// (`Play::creature_at_for`, which reaches a sixth of the height round
    /// a creature: 3 degrees here).
    pub fn sight(&self) -> Mat4 {
        const DEGREES: f32 = 20.0;
        let up = if self.dir.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
        let view = glam::camera::rh::view::look_to_mat4(self.from.as_vec3(), self.dir.as_vec3(), up);
        let t = (DEGREES.to_radians() * 0.5).tan();
        super::eyes::projection([-t * 4.0 / 3.0, t * 4.0 / 3.0, t, -t], 0.05, 1000.0) * view
    }

    /// The beam, `reach` metres of it, and with `dot` a spot at its end, from
    /// `eye` (as `Standing::rings` holds them) and turned to `head`.
    pub fn beam(&self, eye: Vec3, head: DVec3, reach: f32, dot: bool, color: [f32; 3]) -> Vec<Tri> {
        let eye = eye.as_dvec3();
        let end = self.from + self.dir * reach as f64;
        let start = self.from + self.dir * 0.05f64.min(reach as f64);
        let across = |at: DVec3| self.dir.cross(at - head).normalize_or(DVec3::X);
        // as wide to the eye all along: a thread, not a pole
        let wide = |at: DVec3| ((at - head).length() * 0.0012).max(0.001);
        let c = |at: DVec3, alpha: f32| Corner { pos: (at - eye).as_vec3().to_array(), uv: [0.0; 2], color: [color[0], color[1], color[2], alpha] };
        let quad = |[a, b, c, d]: [Corner; 4]| [[a, b, c], [a, c, d]].map(|corners| Tri { texture: 0, blend: 3, wrap: 0, corners });
        let (s, e) = (across(start) * wide(start), across(end) * wide(end));
        let mut out = quad([c(start - s, 0.7), c(start + s, 0.7), c(end + e, 0.15), c(end - e, 0.15)]).to_vec();
        if dot {
            let away = (end - head).normalize_or(DVec3::NEG_Z);
            let side = away.cross(DVec3::Y).normalize_or(DVec3::X);
            let up = side.cross(away);
            let r = (end - head).length() * 0.006;
            out.extend(quad([c(end - side * r, 0.9), c(end + up * r, 0.9), c(end + side * r, 0.9), c(end - up * r, 0.9)]));
        }
        out
    }
}

/// The pointer on the panel at frame point `at`, over all else there.
pub fn draw(r: &mut dyn vi::ui::Raster, at: [f32; 2], held: bool) {
    let at = at.map(|v| v.round() as i32);
    let mut diamond = |s: i32, color: [f32; 4]| r.fill_fan(color, [[at[0], at[1] - s], [at[0] + s, at[1]], [at[0], at[1] + s], [at[0] - s, at[1]]]);
    diamond(6, [0.0, 0.0, 0.0, 0.8]);
    diamond(4, if held { [1.0, 0.75, 0.2, 1.0] } else { [1.0, 1.0, 1.0, 1.0] });
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOARD: Board = Board { centre: Vec3::new(0.0, -0.15, -2.0), size: (2.2, 1.65), pixels: (1440, 1080) };

    #[test]
    fn a_ray_meets_the_panel_where_it_points() {
        let from = Vec3::new(0.2, -0.4, -0.3);
        for want in [[720.0, 540.0], [10.0, 10.0], [1430.0, 1070.0]] {
            let p = BOARD.centre + Vec3::new((want[0] / 1440.0 - 0.5) * 2.2, (0.5 - want[1] / 1080.0) * 1.65, 0.0);
            let (at, far) = BOARD.hit(from, (p - from).normalize()).unwrap();
            assert!((at[0] - want[0]).abs() < 0.05 && (at[1] - want[1]).abs() < 0.05, "{at:?}");
            assert!((far - (p - from).length()).abs() < 1e-4);
        }
        assert_eq!(BOARD.hit(from, Vec3::Z), None, "behind");
        assert_eq!(BOARD.hit(from, Vec3::new(1.0, 0.0, -1.0).normalize()), None, "past its side");
        assert_eq!(BOARD.hit(Vec3::new(0.0, 0.0, -3.0), Vec3::NEG_Z), None, "from past it");
    }

    #[test]
    fn a_tremor_is_calmed_and_a_swing_followed() {
        let mut s = Steady::default();
        let at = |d: f32| Quat::from_rotation_y(d.to_radians());
        assert_eq!(s.frame(Some(at(0.0))), Some(at(0.0)));
        let small = s.frame(Some(at(0.1))).unwrap().angle_between(at(0.0)).to_degrees();
        assert!(small < 0.05, "{small}");
        assert!(s.frame(Some(at(20.0))).unwrap().angle_between(at(20.0)) < 1e-3);
        s.frame(None);
        assert_eq!(s.frame(Some(at(3.0))), Some(at(3.0)), "back: no slide from where it was");
    }

    /// What the hand points at is in the middle of its camera, at the world's
    /// far coordinates and however the seat is turned.
    #[test]
    fn the_sight_looks_along_the_hand() {
        let at = Vec3::new(25_312.4, 54.2, 15_733.8);
        let view = glam::camera::rh::view::look_to_mat4(at, Vec3::new(0.6, -0.3, 0.7).normalize(), Vec3::Y);
        let base = super::super::eyes::level(view, at);
        let ray = Ray::of(base, Vec3::new(0.2, -0.4, -0.3), Vec3::new(-0.3, 0.1, -1.0).normalize());
        let p = (ray.from + ray.dir * 12.0).as_vec3();
        let c = ray.sight() * p.extend(1.0);
        assert!(c.w > 0.0 && (c.x / c.w).abs() < 0.01 && (c.y / c.w).abs() < 0.01, "{c}");
        let off = (ray.from + ray.dir * 12.0 + DVec3::Y * 2.0).as_vec3();
        let c = ray.sight() * off.extend(1.0);
        assert!((c.y / c.w).abs() > 0.5, "the control: {c}");
    }

    #[test]
    fn the_beam_starts_at_the_hand_and_ends_where_told() {
        let ray = Ray { from: DVec3::new(25_000.2, 50.0, 15_000.0), dir: DVec3::NEG_Z };
        let eye = Vec3::new(25_000.0, 50.0, 15_000.0);
        let tris = ray.beam(eye, eye.as_dvec3(), 5.0, true, [1.0; 3]);
        assert_eq!((tris.len(), ray.beam(eye, eye.as_dvec3(), 5.0, false, [1.0; 3]).len()), (4, 2));
        let z: Vec<f32> = tris.iter().flat_map(|t| t.corners).map(|c| c.pos[2]).collect();
        assert!(z.iter().all(|z| (-5.1..=0.0).contains(z)) && z.iter().any(|z| (z + 5.0).abs() < 1e-3), "{z:?}");
    }
}
