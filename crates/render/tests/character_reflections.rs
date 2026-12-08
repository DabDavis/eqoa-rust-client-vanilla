//! Character Reflections (`Renderer::set_character_reflections`, with
//! Improved Water): a green figure standing in the water far down a long
//! pool, seen low along the water, 70 units off: past the reach of Improved
//! Water's ray across the screen, so only the mirrored figure can put it in
//! the water.
//!
//! - Off, the water under the figure has none of its green.
//! - On, with the water's plane given, the figure's green is in the water
//!   under its foot; the figure itself and the floor beside the pool are as
//!   they were.
//! - On with no plane (no water at the player), or a plane at another
//!   height than this water's, there is no figure in it.
//! - Turned off again, the picture is the one a renderer that never had it
//!   draws, and the mirror target is let go.
//! Needs a graphics adapter (any backend); without one it says so and passes.

use glam::Vec3;
use render::{Draw, GpuGroup, GpuModel, GroupPart, Renderer, View};

const SIZE: u32 = 128;

fn layer(blend: i32, alpha: u8) -> esf::Layer {
    esf::Layer { flags: 0, texture: 0, wrap: 0, blend, color: [255, 255, 255, alpha], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

/// A flat quad over x `-x..x`, z `z0..z1` at height `y`, coloured `rgb`, up.
fn flat(x: f32, z0: f32, z1: f32, y: f32, rgb: [f32; 3], l: esf::Layer) -> esf::Model {
    esf::Model {
        pos: vec![[-x, y, z0], [-x, y, z1], [x, y, z1], [x, y, z0]],
        uv: vec![[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        normal: vec![[0.0, 1.0, 0.0]; 4],
        color: vec![[rgb[0], rgb[1], rgb[2], 1.0]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![l], indices: vec![0, 1, 2, 0, 2, 3], lod: None }],
        ..Default::default()
    }
}

/// The figure: green, 8 wide, from 1 under the water to 5 over it, at z
/// -60, both windings.
fn figure() -> esf::Model {
    let c = [0.0, 0.9, 0.0, 1.0];
    esf::Model {
        pos: vec![[-4.0, -1.0, -60.0], [4.0, -1.0, -60.0], [4.0, 5.0, -60.0], [-4.0, 5.0, -60.0]],
        uv: vec![[0.0; 2]; 4],
        normal: vec![[0.0, 0.0, 1.0]; 4],
        color: vec![c; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![layer(0, 255)], indices: vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], lod: None }],
        ..Default::default()
    }
}

/// The pool: a dark red floor 3 under a blue half-alpha water (tagged), x
/// -10 to 10, z -80 to 10, and a grey floor beside it (x 10 to 40) at the
/// water's height.
fn pool() -> Vec<esf::Model> {
    let mut water = flat(10.0, -80.0, 10.0, 0.0, [0.0, 0.0, 0.8], layer(3, 128));
    water.water_batches = vec![true];
    let mut side = flat(15.0, -80.0, 10.0, 0.0, [0.5, 0.5, 0.5], layer(0, 255));
    for p in &mut side.pos {
        p[0] += 25.0;
    }
    vec![flat(10.0, -80.0, 10.0, -3.0, [0.4, 0.0, 0.0], layer(0, 255)), side, water]
}

/// The camera 1.5 over the water at z 10, looking down the pool at the
/// figure's foot; no sun, a black sky.
fn view() -> View {
    let proj = glam::camera::rh::proj::directx::perspective(40f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(0.0, 1.5, 10.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(0.0, 0.0, -60.0), Vec3::Y);
    View { eye, sun: Vec3::ZERO, ambient: Vec3::ZERO, sun_dir: Vec3::new(0.3, -1.0, 0.2), clear: Vec3::ZERO, ..View::daylight(proj * v) }
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    Some(Gpu { device, queue })
}

struct Scene {
    pool: GpuGroup,
    figure: GpuModel,
}

fn scene(g: &Gpu, r: &mut Renderer) -> Scene {
    let none = |_: i32| None;
    let models = pool();
    let parts: Vec<GroupPart> = models.iter().map(|m| GroupPart { model: m, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }).collect();
    let pool = r.upload_group(&g.device, &g.queue, &parts, &none);
    let figure = r.upload(&g.device, &g.queue, &figure(), &[render::IDENTITY], &none);
    r.set_instances(&g.queue, &figure, &[render::IDENTITY]);
    Scene { pool, figure }
}

/// The frame as the viewer comes to it (`water.rs`'s tests' `shot`): the
/// copy, and the mirror target with it, made by the first frames, the
/// pool's runs recorded again where that changed them, then the frame.
fn shot(g: &Gpu, r: &mut Renderer, s: &mut Scene) -> Vec<u8> {
    let v = view();
    for _ in 0..2 {
        render::capture(&g.device, &g.queue, r, SIZE, SIZE, &v, &[Draw::Group(&s.pool), Draw::Model(&s.figure)], None);
        r.rewater(&g.device, &mut s.pool);
    }
    render::capture(&g.device, &g.queue, r, SIZE, SIZE, &v, &[Draw::Group(&s.pool), Draw::Model(&s.figure)], None)
}

fn rgb(px: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * SIZE + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

/// Where a point (in the world) falls in the frame.
fn pixel(p: Vec3) -> (u32, u32) {
    let c = view().view_proj * p.extend(1.0);
    let n = c.truncate() / c.w;
    assert!(c.w > 0.0 && n.x.abs() < 1.0 && n.y.abs() < 1.0, "{p} is in the frame");
    (((n.x * 0.5 + 0.5) * SIZE as f32) as u32, ((0.5 - n.y * 0.5) * SIZE as f32) as u32)
}

/// The most green less red and blue over the water under the figure's foot:
/// its mirror image's pixels (the figure 2.5 to 4.5 over the water,
/// mirrored: their reflections lie 47 to 52 units of ray from it, past the
/// screen's ray's 38).
fn green_in_water(px: &[u8]) -> i32 {
    let (x0, y0) = pixel(Vec3::new(-2.5, -2.5, -60.0));
    let (x1, y1) = pixel(Vec3::new(2.5, -4.5, -60.0));
    (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))).map(|(x, y)| rgb(px, x, y)).map(|c| c[1] as i32 - c[0].max(c[2]) as i32).max().unwrap()
}

fn renderer(g: &Gpu) -> Renderer {
    let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    r.scroll_time = Some(0.0);
    r.set_water(&g.device, &g.queue, true);
    r
}

#[test]
fn a_figure_in_the_water_is_reflected_only_when_on() {
    let Some(g) = gpu() else { return };
    let mut off = renderer(&g);
    let mut a = scene(&g, &mut off);
    let water = shot(&g, &mut off, &mut a);
    let before = green_in_water(&water);
    assert!(before < 10, "Improved Water alone: the figure is past its ray's reach ({before})");

    let mut r = renderer(&g);
    r.set_character_reflections(true);
    assert!(r.character_reflections(), "set, with Improved Water");
    r.set_mirror_plane(Some(0.0));
    let mut b = scene(&g, &mut r);
    let px = shot(&g, &mut r, &mut b);
    let now = green_in_water(&px);
    assert!(now > 40, "on: the figure's green in the water under it: {now} (off {before})");
    // the figure over the water, and the floor beside the pool, as they were
    let body = pixel(Vec3::new(0.0, 3.0, -60.0));
    assert_eq!(rgb(&px, body.0, body.1), rgb(&water, body.0, body.1), "the figure itself");
    let side = pixel(Vec3::new(14.0, 0.0, -40.0));
    assert_eq!(rgb(&px, side.0, side.1), rgb(&water, side.0, side.1), "the floor beside the pool");
    assert!(r.water_copies().1 > off.water_copies().1, "the mirror target made with the copy");

    // no water at the player: no figure in it
    r.set_mirror_plane(None);
    let none = green_in_water(&shot(&g, &mut r, &mut b));
    assert!(none < 10, "no plane: {none}");
    // a plane at another height than this water's: none either
    r.set_mirror_plane(Some(5.0));
    let other = green_in_water(&shot(&g, &mut r, &mut b));
    assert!(other < 10, "a plane 5 over this water: {other}");
}

#[test]
fn off_again_it_draws_as_never_on() {
    let Some(g) = gpu() else { return };
    let mut never = renderer(&g);
    let mut a = scene(&g, &mut never);
    let plain = shot(&g, &mut never, &mut a);
    let mut r = renderer(&g);
    r.set_character_reflections(true);
    r.set_mirror_plane(Some(0.0));
    let mut b = scene(&g, &mut r);
    let on = shot(&g, &mut r, &mut b);
    assert!(on != plain, "on, the water is drawn otherwise");
    r.set_character_reflections(false);
    assert!(!r.character_reflections());
    assert!(shot(&g, &mut r, &mut b) == plain, "off again: the picture of a renderer that never had it");
    assert_eq!(r.water_copies().1, never.water_copies().1, "and the mirror target let go");
}
