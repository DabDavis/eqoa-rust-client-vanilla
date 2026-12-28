//! A zone's terrain recorded in pieces (`Renderer::set_pieces`, on in a
//! browser) is the terrain recorded whole, byte for byte, from every side: a
//! hilly ground wider than a chunked member must be, of a large batch of two
//! layers (the second blended), small batches, a decal lying in the ground's
//! own plane (which of two at one depth shows is the draws' order), a blended
//! batch, and props before and after it; under the PS2's light, Dynamic
//! Lighting and both shadow maps. The controls: whole, every view draws as
//! much; in pieces, fewer draws where less is in view, and the pictures from
//! two sides differ. Needs a graphics adapter; without one it says so and
//! passes.

use glam::{Mat4, Vec3};
use render::{Draw, GroupPart, Lights, PointLight, Renderer, View};

const SIZE: u32 = 256;
/// Quads a side of the ground, each 4 wide: 12,800 triangles.
const SIDE: usize = 80;
/// The pictures (`view`).
const VIEWS: usize = 72;

fn layer(texture: i32, blend: i32) -> esf::Layer {
    esf::Layer { flags: 0, texture, wrap: 1, blend, color: [255, 255, 255, if blend == 0 { 255 } else { 120 }], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

/// The ground: every quad in the first batch; every fifth again, in the same
/// plane, in one of six small batches; every seventh in a blended one.
fn ground() -> esf::Model {
    let mut m = esf::Model::default();
    let half = SIDE as f32 * 2.0;
    for z in 0..=SIDE {
        for x in 0..=SIDE {
            let (x, z) = (x as f32 * 4.0 - half, z as f32 * 4.0 - half);
            m.pos.push([x, (x * 0.07).sin() * 5.0 + (z * 0.09).cos() * 4.0, z]);
            m.uv.push([x * 0.25, z * 0.25]);
            m.normal.push(Vec3::new(0.2, 1.0, -0.1).normalize().to_array());
            m.color.push([0.0, 0.0, 0.0, 1.0]);
        }
    }
    let quad = |q: usize| {
        let a = (q / SIDE * (SIDE + 1) + q % SIDE) as u32;
        let (b, c, d) = (a + 1, a + SIDE as u32 + 1, a + SIDE as u32 + 2);
        [a, c, b, b, c, d]
    };
    let quads = |keep: &dyn Fn(usize) -> bool| (0..SIDE * SIDE).filter(|&q| keep(q)).flat_map(quad).collect::<Vec<u32>>();
    let batch = |layers: Vec<esf::Layer>, indices| esf::Batch { material: 0, layers, indices, lod: None };
    m.batches.push(batch(vec![layer(5, 0), layer(6, 3)], quads(&|_| true)));
    for k in 0..6 {
        m.batches.push(batch(vec![layer(6 - k % 2, 0)], quads(&|q| q % 30 == k as usize * 5)));
    }
    m.batches.push(batch(vec![layer(5, 1)], quads(&|q| q % 7 == 0)));
    m
}

/// An upright board, seen from both sides.
fn board() -> esf::Model {
    esf::Model {
        pos: vec![[-1.5, 0.0, 0.0], [1.5, 0.0, 0.0], [1.5, 14.0, 0.0], [-1.5, 14.0, 0.0]],
        uv: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        normal: vec![[0.0, 0.0, 1.0]; 4],
        color: vec![[0.0, 0.0, 0.0, 1.0]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![layer(6, 0)], indices: vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], lod: None }],
        ..Default::default()
    }
}

fn image(id: i32) -> Option<esf::Image> {
    let c: [[u8; 4]; 4] = if id == 5 { [[200, 60, 40, 255], [60, 200, 40, 255], [40, 60, 200, 255], [220, 220, 60, 255]] } else { [[30, 30, 30, 255], [250, 250, 250, 255], [250, 120, 250, 255], [90, 90, 90, 255]] };
    Some(esf::Image { width: 2, height: 2, rgba: c.concat(), alpha: false })
}

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap())
}

/// The first 24 from over the ground's middle, each turned a sixteenth
/// further round and looking level, down or steeply down; the rest straight
/// down at a small part of it, from one side of it to the other, so that the
/// pieces come into view by their edges alone.
fn view(k: usize) -> View {
    let a = k as f32 / 16.0 * std::f32::consts::TAU;
    let (eye, down) = match k.checked_sub(24) {
        None => (Vec3::new(3.0, 16.0, -5.0), [0.1, 0.6, 3.0][k % 3]),
        Some(n) => (Vec3::new((n * 37 % 23) as f32 * 12.0 - 130.0, 16.0, n as f32 * 5.0 - 120.0), 40.0),
    };
    let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.3, 400.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::new(a.cos(), -down, a.sin()), Vec3::Y);
    let lights = [PointLight { at: Vec3::new(12.0, 10.0, 6.0), range: 40.0, color: Vec3::new(0.9, 0.5, 0.2), fixed: true, over_bake: false, key: 7 }];
    View { eye, sun: Vec3::splat(0.7), sun_dir: Vec3::new(0.5, -1.0, 0.3).normalize(), ambient: Vec3::splat(0.2), clear: Vec3::new(0.1, 0.2, 0.3), lights: Some(Lights::new(&lights)), ..View::daylight(proj * v) }
}

/// Each view's picture, and its draw calls.
fn pictures(device: &wgpu::Device, queue: &wgpu::Queue, lit: bool, shadows: bool, pieces: bool) -> Vec<(Vec<u8>, u32)> {
    let mut r = Renderer::new(device, queue, render::TARGET_FORMAT);
    r.set_pieces(pieces);
    r.set_dynamic_lighting(device, lit);
    r.set_sun_shadows(device, shadows);
    r.set_light_shadows(device, shadows);
    r.scroll_time = Some(0.0);
    let (ground, board) = (ground(), board());
    let at = |x: f32, z: f32| [Mat4::from_translation(Vec3::new(x, 0.0, z)).to_cols_array_2d()];
    let places: Vec<_> = (0..24).map(|k| at((k % 6) as f32 * 40.0 - 100.0, (k / 6) as f32 * 50.0 - 75.0)).collect();
    let here = [Mat4::IDENTITY.to_cols_array_2d()];
    let mut parts: Vec<GroupPart> = places.iter().map(|p| GroupPart { model: &board, instances: p, statics: &[], moves: false, baked: false }).collect();
    parts.insert(11, GroupPart { model: &ground, instances: &here, statics: &[], moves: false, baked: false });
    let group = r.upload_group(device, queue, &parts, &image);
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
    for k in 0..VIEWS {
        let mut enc = device.create_command_encoder(&Default::default());
        r.draw(queue, &mut enc, &tv, &depth, &view(k), &[Draw::Group(&group)]);
        let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (SIZE * SIZE * 4) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        enc.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE * 4), rows_per_image: None } }, t.size());
        queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        out.push((back.slice(..).get_mapped_range().unwrap().to_vec(), r.drawn.get().1));
    }
    out
}

#[test]
fn a_terrain_in_pieces_is_the_terrain() {
    let Some((device, queue)) = gpu() else { return };
    for (lit, shadows) in [(false, false), (true, false), (true, true)] {
        let whole = pictures(&device, &queue, lit, shadows, false);
        let pieces = pictures(&device, &queue, lit, shadows, true);
        for (k, (a, b)) in whole.iter().zip(&pieces).enumerate() {
            let off = a.0.iter().zip(&b.0).filter(|(a, b)| a != b).count();
            assert_eq!(off, 0, "lit {lit}, shadows {shadows}, view {k}: bytes that differ");
        }
        assert_ne!(whole[0].0, whole[8].0, "the control: two sides are two pictures");
        let (least, most) = (pieces.iter().map(|p| p.1).min().unwrap(), pieces.iter().map(|p| p.1).max().unwrap());
        assert!(least < most, "the control: pieces out of view are left out ({least} to {most} draws)");
    }
}
