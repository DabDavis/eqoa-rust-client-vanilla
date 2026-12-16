//! A model wholly outside the view (`Renderer::draw`'s `seen`) is left out
//! of the world's passes, as a zone's runs are: the frame byte for byte the
//! one drawn without it, through the PS2's light and through Dynamic
//! Lighting, near the origin and out at Freeport's x 25,300; the model is
//! not counted as drawn. The controls: the same box in view is drawn and
//! counted.
//! Needs a graphics adapter (any backend); without one it says so and passes.

use glam::{Mat4, Vec3};
use render::{Draw, Lights, Renderer, View};

const SIZE: u32 = 96;
/// The camera's height over the floor; a 90° view takes in 2·HALF.
const HALF: f32 = 20.0;
const FREEPORT: Vec3 = Vec3::new(25_300.0, 60.0, 15_700.0);

/// A layer of colour `color` (the floor white, the boxes red, so a box shows
/// against the floor however both are lit).
fn layer(color: [u8; 4]) -> esf::Layer {
    esf::Layer { flags: 0, texture: 0, wrap: 1, blend: 0, color, uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

/// A quad of corners `c` facing `n`.
fn quad(c: [Vec3; 4], n: Vec3) -> (Vec<[f32; 3]>, Vec<u32>, Vec<[f32; 3]>) {
    let front = (c[1] - c[0]).cross(c[2] - c[0]).dot(n) > 0.0;
    let indices = if front { vec![0, 1, 2, 0, 2, 3] } else { vec![0, 2, 1, 0, 3, 2] };
    (c.iter().map(|p| p.to_array()).collect(), indices, vec![n.to_array(); 4])
}

fn model(quads: &[([Vec3; 4], Vec3)], color: [u8; 4]) -> esf::Model {
    let mut m = esf::Model::default();
    let mut indices = Vec::new();
    for &(c, n) in quads {
        let (pos, idx, nrm) = quad(c, n);
        let base = m.pos.len() as u32;
        indices.extend(idx.iter().map(|i| i + base));
        m.pos.extend(pos);
        m.normal.extend(nrm);
        m.uv.extend([[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
        m.color.extend([[0.0, 0.0, 0.0, 1.0]; 4]);
    }
    m.batches = vec![esf::Batch { material: 0, layers: vec![layer(color)], indices, lod: None }];
    m
}

fn floor() -> esf::Model {
    let s = HALF;
    model(&[([Vec3::new(-s, 0.0, -s), Vec3::new(-s, 0.0, s), Vec3::new(s, 0.0, s), Vec3::new(s, 0.0, -s)], Vec3::Y)], [255; 4])
}

/// A box round `c`, `h` out each way, its six faces outward.
fn cube(c: Vec3, h: f32) -> esf::Model {
    let mut quads = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let mut n = Vec3::ZERO;
            n[axis] = sign;
            let (u, v) = (Vec3::new(n.y.abs() + n.z.abs(), n.x.abs(), 0.0), Vec3::new(0.0, n.z.abs(), n.x.abs() + n.y.abs()));
            quads.push(([c + (n - u - v) * h, c + (n - u + v) * h, c + (n + u + v) * h, c + (n + u - v) * h], n));
        }
    }
    model(&quads, [255, 40, 40, 255])
}

/// Looking straight down from HALF over `origin`.
fn view(origin: Vec3, lit: bool) -> View {
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
    let eye = origin + Vec3::new(0.0, HALF, 0.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, origin, Vec3::new(0.0, 0.0, -1.0));
    View { eye, sun: Vec3::X, sun_dir: Vec3::new(1.0, -1.0, 0.0).normalize(), ambient: Vec3::splat(0.2), clear: Vec3::ZERO, lights: lit.then(Lights::default), ..View::daylight(proj * v) }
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

#[test]
fn a_model_outside_the_view_is_left_out() {
    let Some(g) = gpu() else { return };
    let none = |_: i32| None;
    for origin in [Vec3::ZERO, FREEPORT] {
        for lit in [false, true] {
            let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
            r.set_dynamic_lighting(&g.device, lit);
            let at = (Mat4::from_translation(origin)).to_cols_array_2d();
            let f = r.upload(&g.device, &g.queue, &floor(), &[at], &none);
            // past the view's edge (its half width 17 at the box's middle,
            // 16 at its top), above and behind the camera, and in view
            let beside = r.upload(&g.device, &g.queue, &cube(Vec3::new(19.5, 3.0, 0.0), 1.0), &[at], &none);
            let behind = r.upload(&g.device, &g.queue, &cube(Vec3::new(0.0, HALF + 6.0, 0.0), 1.0), &[at], &none);
            let inside = r.upload(&g.device, &g.queue, &cube(Vec3::new(4.0, 3.0, -2.0), 1.0), &[at], &none);
            let mut shot = |draws: &[Draw]| {
                let px = render::capture(&g.device, &g.queue, &mut r, SIZE, SIZE, &view(origin, lit), draws, None);
                (px, r.drawn.get().0)
            };
            let (alone, n_alone) = shot(&[Draw::Model(&f)]);
            let (outside, n_outside) = shot(&[Draw::Model(&f), Draw::Model(&beside), Draw::Model(&behind)]);
            let (seen, n_seen) = shot(&[Draw::Model(&f), Draw::Model(&beside), Draw::Model(&behind), Draw::Model(&inside)]);
            assert!(outside == alone, "at {origin}, lit {lit}: the frame with the boxes outside the view is the floor's alone");
            assert_eq!((n_alone, n_outside), (1, 1), "at {origin}, lit {lit}: the boxes outside the view not drawn");
            assert!(seen != alone, "the control at {origin}, lit {lit}: the box in view shows");
            assert_eq!(n_seen, 2, "the control at {origin}, lit {lit}: the box in view drawn");
        }
    }
}
