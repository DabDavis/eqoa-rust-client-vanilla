//! A model's draws kept as a bundle (`render`'s `bundles`, on in a browser on
//! WebGPU) are the draws given to the pass one by one, byte for byte: a crowd
//! of boxes over a floor, under the sun and lamps, with nothing lit, Dynamic
//! Lighting, and the shadow maps. Each thing that changes what a model draws
//! changes the frame it changes in, though its bundle was recorded before: its
//! place, its level of detail, a layer taken away, a layer's texture and blend,
//! being hidden, another lighting. The controls: each step's picture differs
//! from the one before it, and the frames did execute bundles. Needs a graphics
//! adapter (any backend); without one it says so and passes.

use glam::{Mat4, Vec3};
use render::{Draw, Lights, PointLight, Renderer, View};

const SIZE: u32 = 256;

fn layer(texture: i32, blend: i32) -> esf::Layer {
    esf::Layer { flags: 0, texture, wrap: 1, blend, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

/// A quad of corners `c` facing `n` (its winding made front that way).
fn quad(c: [Vec3; 4], n: Vec3, l: esf::Layer) -> esf::Model {
    let front = (c[1] - c[0]).cross(c[2] - c[0]).dot(n) > 0.0;
    let indices = if front { vec![0, 1, 2, 0, 2, 3] } else { vec![0, 2, 1, 0, 3, 2] };
    esf::Model {
        pos: c.iter().map(|p| p.to_array()).collect(),
        uv: vec![[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        normal: vec![n.to_array(); 4],
        color: vec![[0.0, 0.0, 0.0, 1.0]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![l], indices, lod: None }],
        ..Default::default()
    }
}

/// The floor, `half` out each way at y 0, facing up.
fn floor(half: f32) -> esf::Model {
    let s = half;
    quad([Vec3::new(-s, 0.0, -s), Vec3::new(-s, 0.0, s), Vec3::new(s, 0.0, s), Vec3::new(s, 0.0, -s)], Vec3::Y, layer(0, 0))
}

/// A box from `lo` to `hi`, its six faces outward.
fn cuboid(lo: Vec3, hi: Vec3, l: esf::Layer) -> esf::Model {
    let (c, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let mut m = esf::Model::default();
    let mut indices = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let mut n = Vec3::ZERO;
            n[axis] = sign;
            let (u, v) = (Vec3::new(n.y.abs() + n.z.abs(), n.x.abs(), 0.0), Vec3::new(0.0, n.z.abs(), n.x.abs() + n.y.abs()));
            let corners = [c + (n - u - v) * h, c + (n - u + v) * h, c + (n + u + v) * h, c + (n + u - v) * h];
            let q = quad(corners, n, l.clone());
            let base = m.pos.len() as u32;
            indices.extend(q.batches[0].indices.iter().map(|i| i + base));
            m.pos.extend(q.pos);
            m.uv.extend(q.uv);
            m.normal.extend(q.normal);
            m.color.extend(q.color);
        }
    }
    m.batches = vec![esf::Batch { material: 0, layers: vec![l], indices, lod: None }];
    m
}

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap())
}

/// From `x` along, over the boxes and down at them.
fn view(x: f32) -> View {
    let proj = glam::camera::rh::proj::directx::perspective(80f32.to_radians(), 1.0, 0.3, 200.0);
    let eye = Vec3::new(x, 14.0, 20.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(x, 0.0, 0.0), Vec3::Y);
    let lamp = |at, key| PointLight { at, range: 14.0, color: Vec3::new(0.9, 0.5, 0.2), fixed: true, over_bake: false, key };
    let lights = [lamp(Vec3::new(-6.0, 3.0, 0.0), 7), lamp(Vec3::new(7.0, 4.0, 3.0), 8)];
    View { eye, sun: Vec3::splat(0.7), sun_dir: Vec3::new(0.5, -1.0, 0.3).normalize(), ambient: Vec3::splat(0.2), clear: Vec3::new(0.1, 0.2, 0.3), lights: Some(Lights::new(&lights)), ..View::daylight(proj * v) }
}

fn white(id: i32) -> Option<esf::Image> {
    (id == 5).then(|| esf::Image { width: 2, height: 2, rgba: [[255, 40, 40, 255], [40, 255, 40, 255], [40, 40, 255, 255], [255, 255, 40, 255]].concat(), alpha: false })
}

/// The scene's frames, a change to the models before each: its picture, twice
/// (the second and third frames of one state are drawn from bundles).
fn frames(device: &wgpu::Device, queue: &wgpu::Queue, shadows: bool, keeps: bool) -> (Vec<Vec<u8>>, u64) {
    let mut r = Renderer::new(device, queue, render::TARGET_FORMAT);
    r.set_keeps(keeps);
    r.set_dynamic_lighting(device, true);
    r.set_sun_shadows(device, shadows);
    r.set_light_shadows(device, shadows);
    r.scroll_time = Some(0.0);
    let ground = r.upload(device, queue, &floor(16.0), &[Mat4::IDENTITY.to_cols_array_2d()], &white);
    // a near level of two parts (its last faces a solid part of their own,
    // after the far one: parts of a level lie together in the model's one
    // index buffer, in another order than the batches) and a far, narrower
    // one, each but that part of two layers
    let mut m = cuboid(Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 1.2, 0.3), layer(5, 0));
    m.batches[0].layers.push(layer(5, 1));
    m.batches[0].lod = Some(0);
    let far: Vec<u32> = m.batches[0].indices[..18].to_vec();
    let mut b = m.batches[0].clone();
    (b.indices, b.lod) = (far, Some(1));
    m.batches.push(b);
    let mut part = m.batches[0].clone();
    part.indices = m.batches[0].indices.split_off(24);
    part.layers.truncate(1);
    m.batches.push(part);
    let mut boxes: Vec<_> = (0..64).map(|_| r.upload(device, queue, &m, &[Mat4::IDENTITY.to_cols_array_2d()], &white)).collect();
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: render::TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let (tv, depth) = (t.create_view(&Default::default()), render::depth_view(device, SIZE, SIZE));
    let mut out = Vec::new();
    for step in 0..8 {
        for (i, b) in boxes.iter_mut().enumerate() {
            match step {
                0 | 1 => {
                    let at = Vec3::new((i % 8) as f32 * 2.0 - 7.0, step as f32 * 0.5, (i / 8) as f32 * 2.0 - 7.0);
                    r.set_instances(queue, b, &[Mat4::from_translation(at).to_cols_array_2d()]);
                }
                2 => b.level = Some(1),
                3 => b.passes_used = 1,
                4 => r.set_layer(device, queue, b, 1, 0, 6, 0, [0.4, 0.9, 0.4, 1.0], None, &white),
                5 => r.set_layer(device, queue, b, 1, 0, 6, 3, [0.4, 0.9, 0.4, 0.5], None, &white),
                6 => b.visible = i % 3 != 0,
                _ => {}
            }
        }
        if step == 7 {
            r.set_dynamic_lighting(device, false);
        }
        for _ in 0..3 {
            let items: Vec<Draw> = std::iter::once(&ground).chain(&boxes).map(Draw::Model).collect();
            let mut enc = device.create_command_encoder(&Default::default());
            r.draw(queue, &mut enc, &tv, &depth, &view(0.0), &items);
            let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (SIZE * SIZE * 4) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            enc.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE * 4), rows_per_image: None } }, t.size());
            queue.submit([enc.finish()]);
            back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            out.push(back.slice(..).get_mapped_range().unwrap().to_vec());
        }
    }
    (out, r.kept_drawn())
}

#[test]
fn kept_draws_are_the_draws_given() {
    let Some((device, queue)) = gpu() else { return };
    for shadows in [false, true] {
        let (given, none) = frames(&device, &queue, shadows, false);
        let (kept, bundles) = frames(&device, &queue, shadows, true);
        assert_eq!(none, 0);
        assert!(bundles > 64 * 8, "the control: bundles were drawn ({bundles})");
        for step in 1..8 {
            assert_ne!(given[step * 3], given[step * 3 - 1], "the control: step {step} shows");
        }
        for (f, (a, b)) in given.iter().zip(&kept).enumerate() {
            let off = a.iter().zip(b).filter(|(a, b)| a != b).count();
            assert_eq!(off, 0, "shadows {shadows}, step {}, frame {}: bytes that differ", f / 3, f % 3);
        }
    }
}
