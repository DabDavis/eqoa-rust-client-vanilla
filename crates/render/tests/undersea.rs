//! Improved Water from under it (`render::undersea`) and the life in it
//! (`render::sealife`), over a bare sky and a floor:
//! - with no water round the eye, or Improved Water off, the frame is as it
//!   was, byte for byte;
//! - in it, looking up is brighter than looking down, and what is far is the
//!   water's colour;
//! - the same frame at the same place under any surface farther off is murkier;
//! - what blends (a spell) is seen in it, before open water and under the
//!   surface, and is not seen through the surface from over it;
//! - a creature is drawn where it is, none once it is let go.
//! Needs a graphics adapter (any backend); without one it says so and passes.

use glam::{Mat4, Vec3};
use render::sealife::{Art, Body, SKIN, Vertex, moves};
use render::undersea::Under;
use render::{Renderer, View};

const SIZE: u32 = 64;

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap())
}

fn view(toward: Vec3) -> View {
    let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(100.0, 40.0, 100.0);
    let v: Mat4 = glam::camera::rh::view::look_at_mat4(eye, eye + toward, Vec3::X + Vec3::Y * 0.01);
    View { eye, sun: Vec3::splat(0.6), ambient: Vec3::splat(0.4), sun_dir: Vec3::new(0.3, -1.0, 0.2), clear: Vec3::new(0.5, 0.5, 0.5), ..View::daylight(proj * v) }
}

fn sea(level: f32) -> Under {
    Under { level, deep: 30.0, fresh: 0.0, rough: 0.2, sunny: 1.0 }
}

fn mean(p: &[u8]) -> [f32; 3] {
    [0, 1, 2].map(|k| p.chunks(4).map(|t| t[k] as f32).sum::<f32>() / (p.len() / 4) as f32)
}

#[test]
fn the_water_round_the_eye() {
    let Some((d, q)) = gpu() else { return };
    let mut r = Renderer::new(&d, &q, render::TARGET_FORMAT);
    let shot = |r: &mut Renderer, toward: Vec3, under: Option<Under>| {
        r.under = under;
        render::capture(&d, &q, r, SIZE, SIZE, &view(toward), &[], None)
    };
    let (up, down, level) = (Vec3::Y, Vec3::NEG_Y, Vec3::Z);
    let dry = shot(&mut r, level, None);
    assert!(!r.draws_undersea());
    assert!(shot(&mut r, level, Some(sea(50.0))) == dry, "Improved Water off: as it was");
    r.set_water(&d, &q, true);
    assert!(r.draws_undersea());
    assert!(shot(&mut r, level, None) == dry, "no water round the eye: as it was");
    assert!(shot(&mut r, down, Some(sea(39.0))) == shot(&mut r, down, None), "the surface under the eye: as it was");
    let (a, b, c) = (mean(&shot(&mut r, up, Some(sea(50.0)))), mean(&shot(&mut r, down, Some(sea(50.0)))), mean(&shot(&mut r, level, Some(sea(50.0)))));
    assert!(a[1] > b[1] * 1.5 && a[2] > b[2], "up {a:?}, down {b:?}");
    assert!(c[2] > c[0] * 1.5, "the far is the water's: {c:?}");
    let deep = mean(&shot(&mut r, level, Some(sea(75.0))));
    assert!(deep[1] < c[1], "darker deeper: {deep:?} under {c:?}");
    r.set_water(&d, &q, false);
    assert!(shot(&mut r, level, Some(sea(50.0))) == dry, "off again");
}

/// A spell in the water is drawn after its haze, so neither the deep behind
/// it nor the surface over it paints it out; one over the water is behind the
/// surface. With the eye over the water both are as they were.
#[test]
fn a_spell_is_seen_in_the_water() {
    use render::billboard::{Batch, Quad};
    let Some((d, q)) = gpu() else { return };
    let mut r = Renderer::new(&d, &q, render::TARGET_FORMAT);
    r.set_water(&d, &q, true);
    let none = |_: i32| -> Option<esf::Image> { None };
    let eye = Vec3::new(100.0, 40.0, 100.0);
    let mut shot = |toward: Vec3, far: Option<f32>, level: f32| {
        r.under = Some(sea(level));
        let view = view(toward);
        let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.1, 1000.0);
        let v = proj.inverse() * view.view_proj;
        let spark = far.map(|far| Batch { texture: 0, blend: 3, ztest: true, zwrite: false, quads: vec![Quad { center: (eye + toward * far).to_array(), half: [far * 0.2; 2], frame: 0, color: [1.0, 0.2, 0.0, 1.0] }] });
        let all: Vec<Batch> = spark.into_iter().collect();
        let p = render::capture(&d, &q, &mut r, SIZE, SIZE, &view, &[], Some((v, proj, &all, &none)));
        let k = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
        [p[k], p[k + 1], p[k + 2]]
    };
    for (what, toward) in [("before open water", Vec3::Z), ("under the surface", Vec3::Y)] {
        let (with, without) = (shot(toward, Some(4.0), 50.0), shot(toward, None, 50.0));
        assert!(with[0] > 100 && with[0] > without[0].saturating_add(40), "{what}: {with:?}, without it {without:?}");
    }
    assert_eq!(shot(Vec3::Y, Some(30.0), 50.0), shot(Vec3::Y, None, 50.0), "over the surface: behind it");
    assert!(shot(Vec3::Y, Some(30.0), 39.9)[0] > 100, "the eye over the water: seen");
}

#[test]
fn a_creature_is_drawn_where_it_is() {
    let Some((d, q)) = gpu() else { return };
    let mut r = Renderer::new(&d, &q, render::TARGET_FORMAT);
    let corner = |x: f32, y: f32| Vertex { pos: [x, y, 0.0], normal: [0.0, 0.0, 1.0], uv: [x + 0.5, y + 0.5], part: [0.0; 2] };
    let quad = [corner(-0.5, -0.5), corner(0.5, -0.5), corner(-0.5, 0.5), corner(0.5, 0.5)];
    let art = Art {
        // (the second hangs loose: both its sides are drawn)
        vertices: [quad, quad.map(|v| Vertex { part: [0.0, 0.5], ..v })].concat(),
        indices: vec![0, 1, 2, 1, 3, 2, 4, 5, 6, 5, 7, 6],
        shapes: vec![(0..6, false), (6..12, true)],
        skins: vec![[255, 0, 0, 255].repeat(SKIN * SKIN), [0, 255, 0, 255].repeat(SKIN * SKIN)],
    };
    let v = view(Vec3::Z);
    let shot = |r: &mut Renderer| render::capture(&d, &q, r, SIZE, SIZE, &v, &[], None);
    let none = shot(&mut r);
    let fish = Body { at: [100.0, 40.0, 110.0], size: 4.0, ahead: [0.0, 0.0, 1.0], tall: 1.0, tint: [1.0; 4], motion: [0.0, 0.0, 0.0, moves::STILL], look: [0.0; 4] };
    r.life.bodies = vec![vec![fish], vec![]];
    assert!(shot(&mut r) == none, "no art: nothing drawn");
    r.set_sealife(&d, &q, Some(&art));
    let one = shot(&mut r);
    let at = |p: &[u8], x: u32, y: u32| -> [u8; 3] { std::array::from_fn(|k| p[((y * SIZE + x) * 4) as usize + k]) };
    let (middle, edge) = (at(&one, 32, 32), at(&one, 2, 2));
    assert!(middle[0] > 60 && middle[1] < 30, "red in the middle: {middle:?}");
    assert_eq!(edge, at(&none, 2, 2), "and nowhere else");
    assert_eq!(r.sealife_drawn(), (1, 2));
    r.life.bodies = vec![vec![], vec![Body { look: [1.0, 0.0, 0.0, 0.0], ..fish }]];
    let clear = at(&shot(&mut r), 32, 32);
    assert!(clear[1] > clear[0] && clear != at(&none, 32, 32), "seen through: {clear:?}");
    r.life.clear();
    assert!(shot(&mut r) == none, "gone");
}
