//! A frame cut into pieces (`render::pieces`) is the frame drawn whole, byte
//! for byte: a crowd of boxes over a floor, more than one pass's piece holds
//! (`pieces::LONG`), under the sun and lamps, for one view and for two eyes in
//! one frame, with nothing lit, Dynamic Lighting, and the shadow maps. The
//! controls: the two eyes' pictures differ from each other, and so do the
//! frames as the boxes move. And a buffer destroyed as the frame is recorded
//! goes once the frame is sent. Needs a graphics adapter (any backend);
//! without one it says so and passes.

use glam::{Mat4, Vec3};
use render::{Draw, Lights, PointLight, Renderer, View, pieces};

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

/// Three frames of the scene, each view's picture end to end.
fn frames(device: &wgpu::Device, queue: &wgpu::Queue, lit: bool, shadows: bool, eyes: &[f32], cut: bool) -> Vec<Vec<u8>> {
    let mut r = Renderer::new(device, queue, render::TARGET_FORMAT);
    r.set_dynamic_lighting(device, lit);
    r.set_sun_shadows(device, shadows);
    r.set_light_shadows(device, shadows);
    let none = |_: i32| None;
    let ground = r.upload(device, queue, &floor(16.0), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let solid = cuboid(Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 1.2, 0.3), layer(0, 0));
    let boxes: Vec<_> = (0..22 * 22).map(|_| r.upload(device, queue, &solid, &[Mat4::IDENTITY.to_cols_array_2d()], &none)).collect();
    assert!(boxes.len() as u32 > pieces::LONG);
    let targets: Vec<_> = eyes
        .iter()
        .map(|_| {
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
            (t.create_view(&Default::default()), t, render::depth_view(device, SIZE, SIZE))
        })
        .collect();
    (0..3)
        .map(|f| {
            r.scroll_time = Some(f as f32 * 0.4);
            for (i, b) in boxes.iter().enumerate() {
                let at = Vec3::new((i % 22) as f32 * 1.3 - 13.6, (f as f32 * 0.7 + i as f32).sin().abs() * 0.5, (i / 22) as f32 * 1.3 - 13.6);
                r.set_instances(queue, b, &[Mat4::from_translation(at).to_cols_array_2d()]);
            }
            let items: Vec<Draw> = std::iter::once(&ground).chain(&boxes).map(Draw::Model).collect();
            if cut {
                pieces::begin(device);
            }
            let mut enc = device.create_command_encoder(&Default::default());
            for (k, (x, (tv, _, depth))) in eyes.iter().zip(&targets).enumerate() {
                let v = view(*x);
                r.set_eye(k as u32, eyes.len() as u32, Some(view(eyes[0]).view_proj));
                r.draw(queue, &mut enc, tv, depth, &v, &items);
                if k + 1 < eyes.len() {
                    pieces::next_view(device, queue, &mut enc);
                }
            }
            r.set_eye(0, 1, None);
            let each = (SIZE * SIZE * 4) as u64;
            let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: each * eyes.len() as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            for (k, (_, t, _)) in targets.iter().enumerate() {
                let layout = wgpu::TexelCopyBufferLayout { offset: each * k as u64, bytes_per_row: Some(SIZE * 4), rows_per_image: None };
                enc.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout }, t.size());
            }
            pieces::submit(queue, enc);
            back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            back.slice(..).get_mapped_range().unwrap().to_vec()
        })
        .collect()
}

#[test]
fn a_frame_in_pieces_is_the_frame_whole() {
    let Some((device, queue)) = gpu() else { return };
    for (lit, shadows) in [(false, false), (true, false), (true, true)] {
        for eyes in [&[0.0][..], &[-0.6, 0.6][..]] {
            let whole = frames(&device, &queue, lit, shadows, eyes, false);
            assert_ne!(whole[0], whole[2], "the control: the boxes move");
            if let [_, _] = eyes {
                let (l, r) = whole[2].split_at(whole[2].len() / 2);
                assert_ne!(l, r, "the control: each eye its own");
            }
            let pieces = frames(&device, &queue, lit, shadows, eyes, true);
            for f in 0..3 {
                let off = whole[f].iter().zip(&pieces[f]).filter(|(a, b)| a != b).count();
                assert_eq!(off, 0, "lit {lit}, shadows {shadows}, {} views, frame {f}: bytes that differ", eyes.len());
            }
        }
    }
}

#[test]
fn a_buffer_destroyed_in_a_frame_goes_once_it_is_sent() {
    let Some((device, queue)) = gpu() else { return };
    let make = || device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    let refused = |b: &wgpu::Buffer| {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        queue.write_buffer(b, 0, &[1; 16]);
        pollster::block_on(scope.pop()).is_some()
    };
    let (old, now) = (make(), make());
    pieces::begin(&device);
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(&old, 0, &now, 0, 16);
    pieces::cut(&mut enc, u32::MAX);
    pieces::destroy(old.clone());
    pieces::submit(&queue, enc);
    assert!(refused(&old), "gone once it is sent");
    pieces::destroy(now.clone());
    assert!(refused(&now), "and at once with no frame");
}
