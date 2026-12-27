//! The world drawn for two eyes in one frame, off unless `EQOA_STEREO` asks
//! (both in the window) or the VR Headset row or `EQOA_VR` does (a headset's,
//! on Windows): one game update and one culling, the draw run once an eye.

#[cfg(windows)]
mod blit;
pub mod eyes;
pub mod hands;
// (what these tests do not use of the lab's own)
#[cfg(all(test, windows))]
#[allow(dead_code)]
mod fake;
#[cfg_attr(not(windows), path = "none.rs")]
pub mod headset;
pub mod pair;
pub mod panel;
pub mod pointer;
pub mod snap;
pub mod standing;
// what the game does not use of it yet
#[cfg(windows)]
#[allow(dead_code)]
mod xr;

use eyes::{Camera, Eye};
use glam::{DMat4, Mat4, Quat, Vec3, Vec4};
use render::{View, wgpu};

/// `EQOA_STEREO=<metres between the eyes>[,<degrees up the picture>]`: both
/// eyes side by side in the window, at the game's field of view unless given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Switch {
    pub ipd: f32,
    pub fov: Option<f32>,
}

impl Switch {
    fn parse(s: &str) -> Option<Switch> {
        let mut n = s.split(',').map(|v| v.trim().parse::<f32>().ok());
        let ipd = n.next()?.filter(|v| (0.0..=1.0).contains(v))?;
        let fov = match n.next() {
            Some(v) => Some(v.filter(|v| (10.0..=150.0).contains(v))?),
            None => None,
        };
        n.next().is_none().then_some(Switch { ipd, fov })
    }

    /// Its eyes, for a picture `aspect` wide each; `game` the game's
    /// projection at that shape.
    pub fn eyes(&self, game: Mat4, aspect: f32) -> [Eye; 2] {
        let (x, y) = match self.fov {
            Some(f) => {
                let t = (f.to_radians() * 0.5).tan();
                (t * aspect, t)
            }
            None => (1.0 / game.x_axis.x, 1.0 / game.y_axis.y),
        };
        [-0.5, 0.5].map(|k| Eye { tan: [-x, x, y, -y], offset: Vec3::new(k * self.ipd, 0.0, 0.0), turn: Quat::IDENTITY })
    }
}

/// The switch, read once.
pub fn switch() -> Option<Switch> {
    static GIVEN: std::sync::OnceLock<Option<Switch>> = std::sync::OnceLock::new();
    *GIVEN.get_or_init(|| {
        let v = std::env::var("EQOA_STEREO").ok()?;
        let s = Switch::parse(&v);
        crate::say(&match s {
            Some(s) => format!("stereo: both eyes side by side, {} m apart", s.ipd),
            None => format!("stereo: EQOA_STEREO={v} is not <metres>[,<degrees>]: off"),
        });
        s
    })
}

/// Whether the world is drawn for two eyes: what is made for one view is off.
pub fn on() -> bool {
    switch().is_some() || headset::drawn()
}

/// Whether shadows are traced in a frame, on a device that `can`: with the
/// Ray Tracing row on (`row`), and for a headset whatever it says, with
/// `shadows` on (their maps cost two eyes more than the rays do).
pub fn traces(row: bool, shadows: bool, can: bool) -> bool {
    row || (headset::drawn() && shadows && can)
}

/// What a start with a headset made (`headset::open`), for the renderer.
pub struct Opened {
    pub instance: wgpu::Instance,
    /// The window's; none offscreen.
    pub surface: Option<wgpu::Surface<'static>>,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub headset: headset::Headset,
}

/// The frame's eyes on the game's camera at `at` (`camera` its projection and
/// view for a picture's shape): in a headset's frame (`headset`) its own
/// (`seen`; none, the frame is flat), else the switch's, each half of a window
/// `aspect` wide.
pub fn rig(headset: bool, seen: Option<[Eye; 2]>, camera: impl Fn(f32) -> (Mat4, Mat4), aspect: f32, at: Vec3) -> Option<Rig> {
    if headset {
        return Some(Rig::new(seen?, camera(aspect), at));
    }
    let s = switch()?;
    let game = camera(aspect * 0.5);
    Some(Rig::new(s.eyes(game.0, aspect * 0.5), game, at))
}

/// A frame's two eyes on the level base camera, made once a frame.
#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub base: DMat4,
    pub eyes: [Eye; 2],
    pub near: f32,
    pub far: f32,
}

impl Rig {
    /// `eyes` on the game's camera `(proj, view)` at `at`, made level.
    pub fn new(eyes: [Eye; 2], (proj, view): (Mat4, Mat4), at: Vec3) -> Rig {
        let (near, far) = eyes::planes(proj);
        Rig { base: eyes::level(view, at), eyes, near, far }
    }

    /// The projection and view everything is culled through.
    pub fn cull(&self) -> (Mat4, Mat4) {
        eyes::cull(self.base, &self.eyes, self.near, self.far)
    }

    pub fn camera(&self, eye: usize) -> Camera {
        eyes::camera(self.base, &self.eyes[eye], self.near, self.far)
    }
}

impl Camera {
    /// The view with no translation, the sky's.
    pub fn sky_view(&self) -> Mat4 {
        let mut rot = self.view;
        rot.w_axis = Vec4::W;
        rot
    }

    /// The frame's `view` through this eye. `View::eye` stays the frame's:
    /// the fans, the shadows and the footprints are placed from it, and are
    /// left out under any other.
    pub fn view_of(&self, view: &View) -> View {
        View {
            view_proj: self.proj * self.view,
            camera: Some((self.proj, self.view)),
            sky_view_proj: view.sky_view_proj.map(|_| crate::fog::with_far(self.lens, crate::fog::SKY_FAR) * self.sky_view()),
            ..*view
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_read_as_written() {
        assert_eq!(Switch::parse("0.064"), Some(Switch { ipd: 0.064, fov: None }));
        assert_eq!(Switch::parse("0, 90"), Some(Switch { ipd: 0.0, fov: Some(90.0) }));
        for bad in ["", "on", "-0.06", "64", "NaN", "0.06,", "0.06,x", "0.06,180", "0.06,90,1"] {
            assert_eq!(Switch::parse(bad), None, "{bad}");
        }
    }

    /// The left eye first, at the game's own field of view unless given.
    #[test]
    fn the_switchs_eyes() {
        let game = crate::walker::projection(0.9);
        let [l, r] = Switch { ipd: 0.06, fov: None }.eyes(game, 0.9);
        assert!((l.offset.x + 0.03).abs() < 1e-7 && (r.offset.x - 0.03).abs() < 1e-7);
        let (near, far) = eyes::planes(game);
        assert!(eyes::projection(l.tan, near, far).abs_diff_eq(game, 2e-3));
        let [l, _] = Switch { ipd: 0.06, fov: Some(90.0) }.eyes(game, 0.5);
        assert!((l.tan[2] - 1.0).abs() < 1e-6 && (l.tan[1] - 0.5).abs() < 1e-6);
    }

    /// An eye's view keeps the frame's eye and is drawn through its own
    /// matrices (`View::from_eye` takes them only where they agree).
    #[test]
    fn an_eyes_view_keeps_the_frames_eye() {
        let at = Vec3::new(25_312.4, 54.2, 15_733.8);
        let view = glam::camera::rh::view::look_to_mat4(at, Vec3::new(0.6, -0.3, 0.7).normalize(), Vec3::Y);
        let proj = crate::walker::projection(0.9);
        let rig = Rig::new(Switch { ipd: 0.064, fov: None }.eyes(proj, 0.9), (proj, view), at);
        let frame = View { eye: at, sky_view_proj: Some(Mat4::IDENTITY), ..View::daylight(proj * view) };
        let c = rig.camera(0);
        let v = c.view_of(&frame);
        assert_eq!(v.eye, at);
        assert_eq!(v.from_eye(), render::from_eye(c.proj, c.view, at));
        assert_ne!(v.from_eye(), rig.camera(1).view_of(&frame).from_eye());
        assert_eq!(rig.camera(0).view_of(&frame).sky_view_proj, rig.camera(1).view_of(&frame).sky_view_proj, "the sky is too far to shift");
    }
}
