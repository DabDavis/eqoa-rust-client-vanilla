//! A pack's textures on a zone, bound by parts (`render::detail`), draw what
//! the whole ones draw, byte for byte: nine walls of nine noisy textures four
//! times their surfaces' size, 10 to 800 units off, and the ground under them
//! in chunks, walked up to and past, with Texture Filtering off and at 8. The
//! parts take a fraction of the memory. The control: the parts left as they
//! were bound at the start of the walk draw another picture at its end. And all
//! of it again with the ground recorded in pieces (`Renderer::set_pieces`), each
//! of which is to be bound to what is found for it.
//! Needs a graphics adapter (any backend); without one it says so and passes.

use glam::{Mat4, Vec3};
use render::packed::{Bytes, Format, Level, Packed};
use render::{Draw, GroupPart, Renderer, TextureSource, View};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const NATIVE: u32 = 64;
const PACK: u32 = 256;
const WALLS: [f32; 9] = [10.0, 35.0, 45.0, 70.0, 85.0, 120.0, 200.0, 500.0, 800.0];

type Made = VecDeque<(u64, Option<Arc<Packed>>)>;
struct Queue(Mutex<Made>);

impl render::Pack for Queue {
    fn levels(&self, _: &esf::Container, _: &esf::Surface, _: esf::Era) -> Option<Vec<esf::Image>> {
        None
    }
    fn replaces(&self, _: u64, _: &esf::Container, _: &esf::Surface, _: esf::Era) -> bool {
        true
    }
    fn generation(&self) -> u64 {
        1
    }
    fn take_model(&self) -> Option<(u64, Option<Arc<Packed>>)> {
        self.0.lock().unwrap().pop_front()
    }
}

/// Noise, each texture its own, and its levels each the mean of the last.
fn levels(id: i32, side: u32) -> Vec<esf::Image> {
    let mut x = (id as u32).wrapping_mul(0x9E37_79B9) | 1;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        (x >> 8) as u8
    };
    let rgba = (0..side * side).flat_map(|_| [next(), next(), next(), 255]).collect();
    let mut out = vec![esf::Image { width: side, height: side, rgba, alpha: false }];
    while out[out.len() - 1].width > 1 {
        let l = render::packmem::halve(&out[out.len() - 1]);
        out.push(l);
    }
    out
}

/// The pack's textures, whole at once or asked for by parts.
struct Source {
    parts: Option<Arc<Queue>>,
}

impl TextureSource for Source {
    fn image(&self, id: i32) -> Option<esf::Image> {
        self.levels(id).into_iter().next()
    }
    fn levels(&self, id: i32) -> Vec<esf::Image> {
        levels(id, PACK)
    }
    fn own_levels(&self, id: i32) -> Vec<esf::Image> {
        levels(id + 100, NATIVE)
    }
    fn key(&self, id: i32) -> u64 {
        id as u32 as u64 | 1 << 40
    }
    fn own_key(&self, id: i32) -> u64 {
        id as u32 as u64
    }
    fn native_size(&self, _: i32) -> Option<(u32, u32)> {
        Some((NATIVE, NATIVE))
    }
    fn part_size(&self, _: i32) -> Option<(u32, u32, u32)> {
        self.parts.as_ref().map(|_| (PACK, PACK, PACK.ilog2() + 1))
    }
    fn request_part(&self, id: i32, key: u64, skip: u32) -> bool {
        let levels = levels(id, PACK).into_iter().skip(skip as usize).map(|l| Level { width: l.width, height: l.height, data: Bytes::owned(l.rgba) }).collect();
        self.parts.as_ref().unwrap().0.lock().unwrap().push_back((key, Some(Arc::new(Packed { format: Format::Rgba8, levels, alpha_min: 255 }))));
        true
    }
}

/// A square of `n` by `n` cells, `s` across and turned by `m`, texture `id`.
fn square(id: i32, n: u32, s: f32, m: Mat4, repeat: f32) -> esf::Model {
    let layer = esf::Layer { flags: 0, texture: id, wrap: 0, blend: 0, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
    let (mut pos, mut uv, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for y in 0..=n {
        for x in 0..=n {
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            pos.push(m.transform_point3(Vec3::new((u - 0.5) * s, (v - 0.5) * s, 0.0)).to_array());
            uv.push([u * repeat, v * repeat]);
            if x < n && y < n {
                let i = y * (n + 1) + x;
                indices.extend([i, i + 1, i + n + 2, i, i + n + 2, i + n + 1]);
            }
        }
    }
    let k = pos.len();
    esf::Model { pos, uv, normal: vec![[0.0, 0.0, 1.0]; k], color: vec![[1.0; 4]; k], batches: vec![esf::Batch { material: 0, layers: vec![layer], indices, lod: None }], ..Default::default() }
}

#[test]
fn a_zone_bound_by_parts_draws_what_the_whole_textures_draw() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
    for pieces in [false, true] {
        walk(&adapter, &device, &queue, pieces);
    }
}

/// The walk, the ground recorded whole or in `pieces`.
fn walk(adapter: &wgpu::Adapter, device: &wgpu::Device, queue: &wgpu::Queue, pieces: bool) {
    let pack = Arc::new(Queue(Default::default()));
    // the walls to either side by turns, so that none hides the next
    let walls: Vec<esf::Model> = WALLS.iter().enumerate().map(|(i, &d)| square(i as i32 + 1, 1, d * 0.5, Mat4::from_translation(Vec3::new(d * if i % 2 == 0 { -0.35 } else { 0.35 }, d * 0.1, -d)), 4.0)).collect();
    let ground = square(50, 48, 2000.0, Mat4::from_translation(Vec3::new(0.0, -6.0, 0.0)) * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2), 200.0);
    let part = |model| GroupPart { model, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false };
    let parts: Vec<GroupPart> = walls.iter().chain([&ground]).map(part).collect();
    let scene = |eye: Vec3| {
        let proj = glam::camera::rh::proj::directx::perspective(55f32.to_radians(), 16.0 / 9.0, 0.5, 5000.0);
        let at = Mat4::from_translation(-eye);
        View { eye, view_proj: proj * at, camera: Some((proj, at)), sun: Vec3::ZERO, ambient: Vec3::ONE, ..View::daylight(proj) }
    };
    let (whole, by_parts) = (Source { parts: None }, Source { parts: Some(pack.clone()) });
    let mut a = Renderer::new(device, queue, render::TARGET_FORMAT);
    let ga = a.upload_group(device, queue, &parts, &whole);
    render::set_pack(Some(pack.clone()));
    let mut b = Renderer::new(device, queue, render::TARGET_FORMAT);
    b.set_pieces(pieces);
    let mut gb = b.upload_group(device, queue, &parts, &by_parts);
    let shot = |r: &mut Renderer, g: &render::GpuGroup, eye: Vec3| render::capture(device, queue, r, 640, 360, &scene(eye), &[Draw::Group(g)], None);
    let mut frame = |b: &mut Renderer, g: &mut render::GpuGroup, eye: Vec3| {
        b.take_stand_ins(device, queue);
        b.tend_detail(device, queue, std::iter::once(&mut *g), eye, &by_parts);
        shot(b, g, eye)
    };
    let differ = |x: &[u8], y: &[u8]| x.iter().zip(y).filter(|(p, q)| p != q).count();
    // before any part is in: the game's own
    assert!(differ(&shot(&mut a, &ga, Vec3::ZERO), &shot(&mut b, &gb, Vec3::ZERO)) > 1000, "the pack is drawn apart from the game's own");
    for _ in 0..80 {
        frame(&mut b, &mut gb, Vec3::ZERO);
    }
    let whole_bytes = render::packmem::bytes((PACK, PACK, PACK.ilog2() + 1)) * (WALLS.len() as u64 + 1);
    let used = b.pack_memory().used;
    eprintln!("{} ({:?}): {used} bytes by parts, {whole_bytes} whole", adapter.get_info().name, adapter.get_info().backend);
    assert!(used < whole_bytes * 7 / 10, "less memory: {used} of {whole_bytes}");
    let mut checked = 0;
    for filtering in [1, 8] {
        render::set_anisotropy(filtering);
        for step in 0..=300 {
            // up to and past the walls to 300 off, and back
            let eye = Vec3::new(0.0, 0.0, -if filtering == 1 { step as f32 } else { 300.0 - step as f32 });
            let now = frame(&mut b, &mut gb, eye);
            if step % 20 == 0 {
                let n = differ(&shot(&mut a, &ga, eye), &now);
                assert_eq!(n, 0, "{n} bytes differ {} units on, filtering {filtering}, pieces {pieces}", -eye.z);
                checked += 1;
            }
        }
    }
    render::set_anisotropy(1);
    // the control: the parts as they are here, seen from 440 on
    let there = Vec3::new(0.0, 0.0, -440.0);
    assert!(differ(&shot(&mut a, &ga, there), &shot(&mut b, &gb, there)) > 100, "a part left behind is seen");
    eprintln!("{checked} pictures the same; (runs recorded, casters, parts asked for) {:?}", b.detail_counts());
    render::set_pack(None);
}
