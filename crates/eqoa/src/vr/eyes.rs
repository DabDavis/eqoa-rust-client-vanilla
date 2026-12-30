//! The two eyes' cameras, pure maths: an eye is a place, a turn and four
//! tangents against a level base camera, in metres (a world unit is one),
//! right-handed, +X right, +Y up, looking down -Z: OpenXR's space, and the
//! view space `look_to_mat4` makes.

use glam::{DMat4, DVec3, DVec4, Mat4, Quat, Vec3, Vec4};

/// One eye against the base camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// The half angles' tangents: left, right, up, down, signed as OpenXR's
    /// (`XrFovf`: left and down are negative in a symmetric view).
    pub tan: [f32; 4],
    /// Where the eye is from the base camera (the left eye's x is negative).
    pub offset: Vec3,
    /// How it is turned from it.
    pub turn: Quat,
}

/// An eye's matrices as the renderer takes them.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub view: Mat4,
    /// The projection, with what `view`'s translation lost to single
    /// precision put back in front of it (`camera`): the world is drawn
    /// through `proj * view`.
    pub proj: Mat4,
    /// The projection alone, for what has no place in the world (the sky).
    pub lens: Mat4,
}

/// The off-centre projection of `tan` (`Eye::tan`), depth 0 at `near` to 1 at
/// `far`: glam's `directx::perspective` for a symmetric one.
pub fn projection([l, r, u, d]: [f32; 4], near: f32, far: f32) -> Mat4 {
    let k = far / (near - far);
    Mat4::from_cols(
        Vec4::new(2.0 / (r - l), 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 / (u - d), 0.0, 0.0),
        Vec4::new((r + l) / (r - l), (u + d) / (u - d), k, -1.0),
        Vec4::new(0.0, 0.0, near * k, 0.0),
    )
}

/// The near and far planes of a projection made as `projection` makes it.
pub fn planes(proj: Mat4) -> (f32, f32) {
    let (a, b) = (proj.z_axis.z as f64, proj.w_axis.z as f64);
    ((b / a) as f32, (b / (a + 1.0)) as f32)
}

/// The game's `view` with its pitch taken out, at `at` (its eye): the horizon
/// level, the heading kept (straight up or down, the way its top points).
pub fn level(view: Mat4, at: Vec3) -> DMat4 {
    let row = |v: Vec4| DVec3::new(v.x as f64, v.y as f64, v.z as f64);
    let (up, forward) = (row(view.row(1)), -row(view.row(2)));
    let flat = DVec3::new(forward.x, 0.0, forward.z);
    let top = DVec3::new(up.x, 0.0, up.z) * -forward.y.signum();
    let f = if flat.length() > 1e-4 { flat } else { top }.normalize_or(DVec3::NEG_Z);
    let s = f.cross(DVec3::Y);
    let at = at.as_dvec3();
    DMat4::from_cols(
        DVec4::new(s.x, 0.0, -f.x, 0.0),
        DVec4::new(0.0, 1.0, 0.0, 0.0),
        DVec4::new(s.z, 0.0, -f.z, 0.0),
        DVec4::new(-s.dot(at), -at.y, f.dot(at), 1.0),
    )
}

/// The game's `view` as it is, pitch and all, at `at` (its eye), in doubles:
/// what `level` is for a head that turns nothing (`vr::lock`).
pub fn fixed(view: Mat4, at: Vec3) -> DMat4 {
    let row = |v: Vec4| DVec3::new(v.x as f64, v.y as f64, v.z as f64);
    let back = row(view.row(2)).normalize_or(DVec3::Z);
    let side = row(view.row(1)).cross(back).normalize_or(DVec3::X);
    let up = back.cross(side);
    let at = at.as_dvec3();
    DMat4::from_cols(
        DVec4::new(side.x, up.x, back.x, 0.0),
        DVec4::new(side.y, up.y, back.y, 0.0),
        DVec4::new(side.z, up.z, back.z, 0.0),
        DVec4::new(-side.dot(at), -up.dot(at), -back.dot(at), 1.0),
    )
}

/// The view matrix of `eye` on the base camera `base` (a view matrix too:
/// `level`'s, or the game's own in doubles).
pub fn eye_view(base: DMat4, eye: &Eye) -> DMat4 {
    let turn = eye.turn.as_dquat().normalize();
    DMat4::from_quat(turn.inverse()) * DMat4::from_translation(-eye.offset.as_dvec3()) * base
}

/// `eye`'s matrices on `base`. A view's translation in single precision steps
/// 2 to 4 mm at the world's far coordinates, each eye's rounded its own way: a
/// twentieth of the distance between them, changing as the camera moves. What
/// the rounding lost goes into the projection, where it is held exactly.
pub fn camera(base: DMat4, eye: &Eye, near: f32, far: f32) -> Camera {
    let exact = eye_view(base, eye);
    let view = exact.as_mat4();
    let lens = projection(eye.tan, near, far);
    let lost = exact * view.as_dmat4().inverse();
    Camera { view, proj: (lens.as_dmat4() * lost).as_mat4(), lens }
}

/// The projection and the view of one camera that sees all that either eye
/// does and a little more, for what is culled once for both.
pub fn cull(base: DMat4, eyes: &[Eye; 2], near: f32, far: f32) -> (Mat4, Mat4) {
    /// How far each side is widened, and the steepest side taken.
    const WIDER: f32 = 1.05;
    const STEEPEST: f32 = 20.0;
    let turn = eyes[0].turn.normalize().slerp(eyes[1].turn.normalize(), 0.5);
    let (mut lo, mut hi, mut deep) = (Vec3::splat(-0.05), Vec3::splat(0.05), 1.0f32);
    for e in eyes {
        let [l, r, u, d] = e.tan;
        for (x, y) in [(l, u), (r, u), (l, d), (r, d)] {
            let ray = turn.inverse() * (e.turn.normalize() * Vec3::new(x, y, -1.0));
            let depth = (-ray.z).max(1e-3);
            let side = (ray / depth).clamp(Vec3::splat(-STEEPEST), Vec3::splat(STEEPEST));
            (lo, hi, deep) = (lo.min(side), hi.max(side), deep.max(depth));
        }
    }
    let (lo, hi) = (lo * WIDER, hi * WIDER);
    // drawn back until both eyes are inside it
    let centre = (eyes[0].offset + eyes[1].offset) * 0.5;
    let (mut back, mut behind) = (0.0f32, 0.0f32);
    for e in eyes {
        let p = turn.inverse() * (e.offset - centre);
        back = back.max(p.z + (p.x / hi.x).max(p.x / lo.x).max(p.y / hi.y).max(p.y / lo.y));
        behind = behind.max(-p.z);
    }
    let back = back + near;
    let eye = Eye { tan: [lo.x, hi.x, hi.y, lo.y], offset: centre + turn * Vec3::new(0.0, 0.0, back), turn };
    (projection(eye.tan, near, far * deep * WIDER + back + behind), eye_view(base, &eye).as_mat4())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEAR: f32 = 0.3;
    const FAR: f32 = 900.0;
    /// Out where the world's coordinates are large.
    const AT: Vec3 = Vec3::new(25_312.37, 54.21, 15_733.83);

    fn ahead(x: f32) -> Eye {
        Eye { tan: [-1.0, 1.0, 1.0, -1.0], offset: Vec3::new(x, 0.0, 0.0), turn: Quat::IDENTITY }
    }

    fn game(dir: Vec3) -> Mat4 {
        glam::camera::rh::view::look_to_mat4(AT, dir.normalize(), Vec3::Y)
    }

    fn ndc(m: DMat4, p: DVec3) -> DVec3 {
        let c = m * p.extend(1.0);
        c.truncate() / c.w
    }

    /// Where the world's point `p` lands for the camera, as it is drawn.
    fn drawn(c: &Camera, p: DVec3) -> DVec3 {
        ndc(render::from_eye(c.proj, c.view, AT).as_dmat4(), p - AT.as_dvec3())
    }

    #[test]
    fn a_symmetric_eye_is_the_games_projection() {
        for (fov, aspect) in [(55f32, 1.5f32), (90.0, 1.0), (110.0, 0.8)] {
            let t = (fov.to_radians() * 0.5).tan();
            let want = glam::camera::rh::proj::directx::perspective(fov.to_radians(), aspect, NEAR, FAR);
            let got = projection([-t * aspect, t * aspect, t, -t], NEAR, FAR);
            assert!(got.abs_diff_eq(want, 1e-6), "{got} {want}");
            let (n, f) = planes(want);
            assert!((n - NEAR).abs() < 1e-5 && (f / FAR - 1.0).abs() < 1e-3, "{n} {f}");
        }
    }

    /// A head that turns nothing sees what the flat game does, whichever way
    /// its camera is tilted. The control: made level, it does not.
    #[test]
    fn a_fixed_base_is_the_games_view() {
        for dir in [Vec3::new(0.3, -0.6, -0.8), Vec3::new(-0.5, 0.4, 0.2), Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.02, -0.999, 0.01)] {
            let view = game(dir);
            let base = fixed(view, AT);
            let ahead = AT.as_dvec3() + dir.normalize().as_dvec3() * 10.0;
            assert!(base.transform_point3(ahead).abs_diff_eq(DVec3::new(0.0, 0.0, -10.0), 1e-4), "{dir}: {}", base.transform_point3(ahead));
            assert!((base.transform_point3(AT.as_dvec3())).length() < 1e-6);
            let turn = |m: DMat4| glam::DMat3::from_mat4(m);
            assert!(turn(base).abs_diff_eq(glam::Mat3::from_mat4(view).as_dmat3(), 1e-5), "{dir}");
            if dir.y != 0.0 {
                assert!(!turn(level(view, AT)).abs_diff_eq(turn(base), 0.1), "the control, {dir}");
            }
        }
    }

    /// An off-centre eye's four sides are the picture's, its near and far
    /// planes 0 and 1. The control: left for right, they are not.
    #[test]
    fn an_off_centre_eyes_sides_are_the_pictures() {
        let tan = [-1.2f32, 0.9, 0.8, -1.1];
        let off = |t: [f32; 4]| {
            let m = projection(t, NEAR, FAR).as_dmat4();
            let [l, r, u, d] = tan.map(|t| t as f64);
            (ndc(m, DVec3::new(l, u, -1.0) * 5.0).truncate() - glam::DVec2::new(-1.0, 1.0)).length().max((ndc(m, DVec3::new(r, d, -1.0) * 5.0).truncate() - glam::DVec2::new(1.0, -1.0)).length())
        };
        assert!(off(tan) < 1e-5, "{}", off(tan));
        assert!(off([-tan[1], -tan[0], tan[2], tan[3]]) > 0.1, "the control, mirrored: {}", off([-tan[1], -tan[0], tan[2], tan[3]]));
        let m = projection(tan, NEAR, FAR).as_dmat4();
        assert!(ndc(m, DVec3::new(0.1, 0.0, -NEAR as f64)).z.abs() < 1e-5);
        assert!((ndc(m, DVec3::new(0.1, 0.0, -FAR as f64)).z - 1.0).abs() < 1e-5);
    }

    /// How much further right the left eye sees the point `far` metres ahead.
    fn shift(ipd: f32, far: f64) -> f64 {
        let dir = Vec3::new(0.6, 0.0, -0.8);
        let base = level(game(dir), AT);
        let p = AT.as_dvec3() + dir.as_dvec3() * far;
        let [l, r] = [-ipd / 2.0, ipd / 2.0].map(|x| drawn(&camera(base, &ahead(x), NEAR, FAR), p).x);
        l - r
    }

    /// A near thing is further right in the left eye than in the right, a far
    /// one less, by the distance between them over the depth. The control:
    /// the eyes swapped, further left.
    #[test]
    fn a_near_thing_is_further_right_in_the_left_eye() {
        let (near, far) = (shift(0.064, 2.0), shift(0.064, 40.0));
        assert!((near - 0.032).abs() < 1e-4 && (far - 0.0016).abs() < 1e-4, "{near} {far}");
        assert!(shift(-0.064, 2.0) < -0.03, "the control, the eyes swapped");
        assert_eq!(shift(0.0, 2.0), 0.0);
    }

    /// Both eyes keep their distance from each other at the world's far
    /// coordinates, wherever the camera stands. The control: without the
    /// rounding put back, they stray.
    #[test]
    fn the_eyes_keep_their_distance_far_from_the_origin() {
        let dir = Vec3::new(0.37, -0.2, 0.81);
        let (mut worst, mut plain) = (0f64, 0f64);
        for k in 0..200 {
            let at = AT + Vec3::new(0.013, 0.0, 0.017) * k as f32;
            let base = level(glam::camera::rh::view::look_to_mat4(at, dir.normalize(), Vec3::Y), at);
            for x in [-0.032f32, 0.032] {
                let c = camera(base, &ahead(x), NEAR, FAR);
                let p = base.inverse().transform_point3(DVec3::new(0.1, 0.2, -1.0));
                let want = 0.1 - x as f64;
                let seen = |proj| ndc(render::from_eye(proj, c.view, at).as_dmat4(), p - at.as_dvec3()).x;
                worst = worst.max((seen(c.proj) - want).abs());
                plain = plain.max((seen(c.lens) - want).abs());
            }
        }
        assert!(worst < 1e-5, "{worst} m at a metre");
        assert!(plain > 3e-4, "the control: {plain} m");
    }

    /// What is straight ahead of an eye moved and turned is in the middle of
    /// its picture. The control: turned the other way, it is not.
    #[test]
    fn an_eye_looks_where_it_is_turned() {
        let base = level(game(Vec3::new(0.3, 0.0, 0.9)), AT);
        let turn = Quat::from_rotation_y(0.4) * Quat::from_rotation_x(-0.3);
        let eye = Eye { offset: Vec3::new(0.1, -0.2, 0.3), turn, ..ahead(0.0) };
        let p = base.inverse().transform_point3((eye.offset + turn * Vec3::NEG_Z * 7.0).as_dvec3());
        let off = |e: &Eye| drawn(&camera(base, e, NEAR, FAR), p).truncate().length();
        assert!(off(&eye) < 1e-5, "{}", off(&eye));
        assert!(off(&Eye { turn: turn.inverse(), ..eye }) > 0.3, "the control");
        // turned to the left, a thing ahead of the base is to the right
        let left = Eye { turn: Quat::from_rotation_y(0.2), ..ahead(0.0) };
        assert!(drawn(&camera(base, &left, NEAR, FAR), base.inverse().transform_point3(DVec3::NEG_Z * 5.0)).x > 0.1);
    }

    /// The base keeps the heading and puts the horizon in the middle. The
    /// control: the game's own view, looking down, does not.
    #[test]
    fn the_base_is_level() {
        for dir in [Vec3::new(0.5, -0.6, 0.4), Vec3::new(-0.2, 0.7, -0.3), Vec3::new(0.001, -1.0, 0.0)] {
            let view = game(dir);
            let flat = DVec3::new(dir.x as f64, 0.0, dir.z as f64).normalize();
            let p = AT.as_dvec3() + flat * 100.0;
            let level = level(view, AT).transform_point3(p);
            assert!(level.abs_diff_eq(DVec3::NEG_Z * 100.0, 0.05), "{dir}: {level}");
            assert!(view.as_dmat4().transform_point3(p).normalize().y.abs() > 0.5, "the control");
        }
        // already level: the game's view itself
        let view = game(Vec3::new(0.6, 0.0, -0.8));
        assert!(level(view, AT).as_mat4().abs_diff_eq(view, 4e-3));
        // straight down: the way its top points
        let down = Mat4::from_quat(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
        assert!(level(down, Vec3::ZERO).abs_diff_eq(DMat4::IDENTITY, 1e-6), "{}", level(down, Vec3::ZERO));
    }

    /// How far outside the camera `(proj, view)` the worst corner of either
    /// eye's frustum is, in its picture's half widths (negative: inside).
    fn outside(base: DMat4, eyes: &[Eye; 2], (proj, view): (Mat4, Mat4)) -> f64 {
        let m = render::from_eye(proj, view, AT).as_dmat4();
        let mut worst = f64::MIN;
        for e in eyes {
            let from = eye_view(base, e).inverse();
            let [l, r, u, d] = e.tan;
            for (x, y) in [(l, u), (r, u), (l, d), (r, d)] {
                for z in [NEAR, 2.0, 50.0, FAR] {
                    let c = m * (from.transform_point3((Vec3::new(x, y, -1.0) * z).as_dvec3()) - AT.as_dvec3()).extend(1.0);
                    worst = worst.max(c.x.abs() / c.w - 1.0).max(c.y.abs() / c.w - 1.0).max(-c.z / c.w).max(c.z / c.w - 1.0);
                    if c.w <= 0.0 {
                        return f64::MAX;
                    }
                }
            }
        }
        worst
    }

    /// The camera culled through holds both eyes' views: side by side, off
    /// centre and canted apart, and leaning far from the base. The control:
    /// the first eye's own does not.
    #[test]
    fn what_either_eye_sees_is_culled_by_neither() {
        let base = level(game(Vec3::new(0.5, -0.6, 0.4)), AT);
        let headset = |tan, x: f32, turn: Quat, lean: Vec3| Eye { tan, offset: lean + turn * Vec3::new(x, 0.0, 0.0), turn: turn * Quat::from_rotation_y(-x.signum() * 0.09) };
        let (lt, rt) = ([-1.3, 0.9, 1.0, -1.2], [-0.9, 1.3, 1.0, -1.2]);
        let turned = Quat::from_rotation_y(1.1) * Quat::from_rotation_x(-0.5) * Quat::from_rotation_z(0.3);
        let lean = Vec3::new(0.4, -0.3, 0.6);
        for eyes in [
            [ahead(-0.032), ahead(0.032)],
            [headset(lt, -0.032, Quat::IDENTITY, Vec3::ZERO), headset(rt, 0.032, Quat::IDENTITY, Vec3::ZERO)],
            [headset(lt, -0.032, turned, lean), headset(rt, 0.032, turned, lean)],
        ] {
            let both = outside(base, &eyes, cull(base, &eyes, NEAR, FAR));
            assert!(both < 0.0, "{both}");
            let c = camera(base, &eyes[0], NEAR, FAR);
            let one = outside(base, &eyes, (c.proj, c.view));
            assert!(one > 1e-3, "the control, one eye's own: {one}");
        }
    }
}
