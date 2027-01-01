//! What stands at a place in the world though it is laid out flat (the names
//! over heads and what goes with them, the damage numbers, the rime and cinder
//! marks, the target's rings): made once a frame, then seen through each eye,
//! so it is as far off as its creature. Each is square to the head's place and
//! level with the world however the head is turned or tilted.

use super::{Rig, eyes};
use glam::{DMat4, DVec3, Vec3};
use render::overlay::Tri;
use render::text::Stand;
use render::ui::{Quad, WHOLE, frame_from_ndc};

/// The game's view up, half of it as a tangent (55 degrees), over the PS2's
/// 448 lines: how large a line of the flat game is seen.
const GAME_TAN: f64 = 0.520567;
/// What stands in the world against that size: a name is seen as large as on a
/// screen that fills the game's own view, however far its creature (the flat
/// game draws every name one size), about 1.8 pixels of an eye 1760 high and
/// 96 degrees up to a texel of the font.
const SIZE: f64 = 1.0;
/// A pixel of the PS2's, as a tangent.
const PIXEL: f64 = 2.0 * GAME_TAN * SIZE / render::text::SCREEN_H as f64;
/// The 2D layer's 640 pixels across fill a 4:3 picture 448 high: each is this
/// much of its height wide (a font's label has square ones).
const WIDE: f32 = render::text::SCREEN_H * 4.0 / 3.0 / render::ui::SCREEN_W;

/// The head: the middle of the eyes, and which way it is turned.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    at: DVec3,
    forward: DVec3,
    side: DVec3,
}

impl Head {
    pub fn of(rig: &Rig) -> Head {
        let [l, r] = &rig.eyes;
        let turn = l.turn.normalize().slerp(r.turn.normalize(), 0.5).as_dquat();
        let world = rig.base.inverse();
        Head {
            at: world.transform_point3(((l.offset + r.offset) * 0.5).as_dvec3()),
            forward: world.transform_vector3(turn * DVec3::NEG_Z).normalize(),
            side: world.transform_vector3(turn * DVec3::X).normalize(),
        }
    }

    /// Where something at `at` is laid out.
    pub fn stand(&self, at: Vec3) -> Stand {
        self.stand_near(at.as_dvec3())
    }

    /// The same of something at arm's length, whose place singles would step
    /// 2 mm at a time.
    pub fn stand_near(&self, at: DVec3) -> Stand {
        Stand::before(at, self.at, self.side, PIXEL)
    }

    /// `px` of a thing's pixels as a tangent from the head.
    pub fn tangent(px: f32) -> f32 {
        px * PIXEL as f32
    }

    /// The one camera the game's rules for the names go by (which are kept,
    /// which meet), so both eyes show the same: the flat game's 4:3 view from
    /// the head, looking where it does but level, so a tilt changes no name.
    pub fn rules(&self) -> DMat4 {
        let t = (GAME_TAN * SIZE) as f32;
        let right = self.forward.cross(DVec3::Y).normalize_or(self.side);
        let look = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, self.forward.as_vec3(), right.cross(self.forward).as_vec3());
        eyes::projection([-t * 4.0 / 3.0, t * 4.0 / 3.0, t, -t], 0.05, 1000.0).as_dmat4() * look.as_dmat4() * DMat4::from_translation(-self.at)
    }

    /// The lines of a flat window whose names are as many pixels high as an
    /// eye's `height` pixels up its view (`lod::plate_scale`'s least size).
    pub fn lines(eye: &eyes::Eye, height: u32) -> u32 {
        let up = (eye.tan[2] - eye.tan[3]).max(0.1) as f64;
        (2.0 * GAME_TAN * SIZE * height as f64 / up).round() as u32
    }
}

/// A frame's, but the names (`render::text::Text::standing`).
#[derive(Default)]
pub struct Standing {
    /// Quads round each place, in the PS2's pixels right and down from it, in
    /// the order drawn.
    pub quads: Vec<(Stand, Vec<Quad>)>,
    /// The target's rings, from the frame's eye (`View::eye`).
    pub rings: Vec<Tri>,
}

impl Standing {
    /// `tris` of the world as `rings` holds them, for a frame seen from `eye`.
    pub fn set_rings(&mut self, mut tris: Vec<Tri>, eye: Vec3) {
        for c in tris.iter_mut().flat_map(|t| &mut t.corners) {
            c.pos = (Vec3::from(c.pos) - eye).to_array();
        }
        self.rings = tris;
    }

    /// The quads as an eye of `size` pixels sees them through `to_clip`, for
    /// its 2D layer; none that reaches behind it.
    pub fn seen(&self, to_clip: &DMat4, size: (u32, u32)) -> Vec<Quad> {
        let mut out = Vec::new();
        for (stand, quads) in &self.quads {
            for q in quads {
                let at = q.pos.map(|p| stand.seen(to_clip, [p[0] * WIDE, p[1]]).map(|n| frame_from_ndc(size, n)));
                if let [Some(a), Some(b), Some(c), Some(d)] = at {
                    out.push(Quad { pos: [a, b, c, d], clip: Some(WHOLE), ..*q });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::Switch;
    use super::*;
    use crate::vr::eyes::Eye;
    use glam::{Mat4, Quat};

    const AT: Vec3 = Vec3::new(25_312.4, 54.2, 15_733.8);

    fn rig(ipd: f32, turn: Quat) -> Rig {
        let proj = crate::walker::projection(1.0);
        let view = glam::camera::rh::view::look_to_mat4(AT, Vec3::NEG_Z, Vec3::Y);
        let eyes = Switch { ipd, fov: Some(90.0) }.eyes(proj, 1.0).map(|e| Eye { offset: turn * e.offset, turn, ..e });
        Rig::new(eyes, (proj, view), AT)
    }

    fn clip(r: &Rig, eye: usize) -> DMat4 {
        let frame = render::View { eye: AT, ..render::View::daylight(Mat4::IDENTITY) };
        r.camera(eye).view_of(&frame).world_to_clip()
    }

    /// Where `at`'s quad, 20 pixels wide and 10 high, falls for each eye.
    fn seen(r: &Rig, at: Vec3) -> [[[f32; 2]; 4]; 2] {
        let q = Quad { tex: 0, blend: 3, pos: [[-10.0, -5.0], [10.0, -5.0], [10.0, 5.0], [-10.0, 5.0]], uv: [[0.0; 2]; 4], color: [1.0; 4], clip: None };
        let s = Standing { quads: vec![(Head::of(r).stand(at), vec![q])], rings: vec![] };
        [0, 1].map(|k| s.seen(&clip(r, k), (1000, 1000))[0].pos)
    }

    fn middle(p: [[f32; 2]; 4]) -> [f32; 2] {
        [(p[0][0] + p[2][0]) / 2.0, (p[0][1] + p[2][1]) / 2.0]
    }

    /// A thing's shift between the eyes is its creature's depth, near and far,
    /// ahead and to a side, and it is seen one size at each. The controls:
    /// eyes in one place shift nothing and see the very same; another
    /// creature's depth is not its.
    #[test]
    fn a_things_shift_is_its_creatures_depth() {
        // the frame's 640 pixels are the picture's width: 2 in tangents
        let depth = |ipd: f32, at: Vec3| {
            let [l, r] = seen(&rig(ipd, Quat::IDENTITY), at).map(middle);
            0.064 / ((l[0] - r[0]) * 2.0 / 640.0)
        };
        for (x, z) in [(0.0, 3.0), (1.0, 5.0), (-4.0, 12.0), (0.0, 20.0)] {
            let at = AT + Vec3::new(x, 0.5, -z);
            let d = depth(0.064, at);
            assert!((d / z - 1.0).abs() < 0.02, "{z}: {d}");
            assert!((d / (z + 2.0) - 1.0).abs() > 0.05, "the control: not one two metres behind it");
            let [l, r] = seen(&rig(0.0, Quat::IDENTITY), at);
            assert_eq!(l, r, "the control: one place");
        }
        let wide = |z: f32| { let p = seen(&rig(0.0, Quat::IDENTITY), AT - Vec3::Z * z)[0]; p[1][0] - p[0][0] };
        assert!((wide(3.0) / wide(20.0) - 1.0).abs() < 1e-2, "{} {}", wide(3.0), wide(20.0));
    }

    /// The head tilted, a thing stays level in the world: in the eye's picture
    /// it leans the other way by as much. The control: untilted it does not
    /// lean, so a thing fixed to the picture would fail. The names kept go by
    /// a camera a tilt does not change, though a turn of the head does.
    #[test]
    fn a_thing_stays_level_as_the_head_tilts() {
        let at = AT + Vec3::new(0.0, 0.0, -5.0);
        let lean = |turn: Quat| {
            let p = seen(&rig(0.064, turn), at)[0].map(|[x, y]| [x * WIDE, y]);
            (p[1][1] - p[0][1]).atan2(p[1][0] - p[0][0])
        };
        let tilt = Quat::from_rotation_z(0.4);
        assert!((lean(tilt).abs() - 0.4).abs() < 0.01, "{}", lean(tilt));
        assert!(lean(Quat::IDENTITY).abs() < 1e-3, "the control: {}", lean(Quat::IDENTITY));
        let rules = |turn: Quat| Head::of(&rig(0.064, turn)).rules();
        assert!(rules(tilt).abs_diff_eq(rules(Quat::IDENTITY), 0.05));
        assert!(!rules(Quat::from_rotation_y(0.4)).abs_diff_eq(rules(Quat::IDENTITY), 1.0), "the control: turned");
    }

    /// The names' rules see a creature where the flat game's camera would, a
    /// pixel the size it stands at; behind the head there is none.
    #[test]
    fn the_rules_camera_measures_in_the_things_pixels() {
        let h = Head::of(&rig(0.064, Quat::IDENTITY));
        let stand = h.stand(AT - Vec3::Z * 7.0);
        let [x, y] = stand.seen(&h.rules(), [32.0 * WIDE, -22.4]).unwrap();
        assert!((x - 0.1).abs() < 1e-3 && (y - 0.1).abs() < 1e-3, "{x} {y}");
        assert!(h.stand(AT + Vec3::Z * 7.0).seen(&h.rules(), [0.0; 2]).is_none());
    }
}
