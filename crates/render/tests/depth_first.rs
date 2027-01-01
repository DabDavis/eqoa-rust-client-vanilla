//! The zones' solid depth drawn before the frame's colours
//! (`Renderer::set_depth_first`, on by itself on a built-in card) changes no
//! byte: walls behind walls, two at one depth (the later shows), a wall's
//! second solid layer, a cut-out before and behind, a blended batch and a
//! blended layer, a prop moved between frames, a body among them, under a sky
//! of three blends and Improved Sky's; under the PS2's light, Dynamic
//! Lighting and the shadow maps. The controls: it draws some run in every lit
//! frame and none under the PS2's, and the views differ; with the cut-outs taken
//! for solid, planted by hand, it fails. And a zone
//! uploaded before Dynamic Lighting is on is drawn first once it is. Needs a
//! graphics adapter; without one it says so and passes.

use glam::{Mat4, Vec3};
use render::{Draw, GroupPart, Lights, PointLight, Renderer, View};

const SIZE: u32 = 256;
const VIEWS: usize = 24;

fn layer(texture: i32, blend: i32) -> esf::Layer {
    esf::Layer { flags: 0, texture, wrap: 0, blend, color: [255, 255, 255, if blend == 0 { 255 } else { 120 }], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

/// A box `w` across and `h` high, its faces out (or in, a sky's), a batch for each of `layers`.
fn block(w: f32, h: f32, inward: bool, layers: &[Vec<esf::Layer>]) -> esf::Model {
    let mut m = esf::Model::default();
    let mut indices = Vec::new();
    for (n, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::NEG_Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::NEG_Z, Vec3::Y, Vec3::X)] {
        let base = m.pos.len() as u32;
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.pos.push(((n + u * a + v * b) * Vec3::new(w, h, w)).to_array());
            m.uv.push([a * 2.3, b * 2.3]);
            m.normal.push(n.to_array());
            m.color.push([0.05, 0.05, 0.05, 1.0]);
        }
        let quad = if inward { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] };
        indices.extend(quad.map(|i| base + i));
    }
    for l in layers {
        m.batches.push(esf::Batch { material: 0, layers: l.clone(), indices: indices.clone(), lod: None });
    }
    m
}

/// 7 has holes.
fn image(id: i32) -> Option<esf::Image> {
    let a = if id == 7 { 0 } else { 255 };
    let c: [[u8; 4]; 4] = match id {
        5 => [[200, 60, 40, 255], [60, 200, 40, 255], [40, 60, 200, 255], [220, 220, 60, 255]],
        _ => [[30, 30, 30, 255], [250, 250, 250, a], [250, 120, 250, 255], [90, 90, 90, a]],
    };
    Some(esf::Image { width: 2, height: 2, rgba: c.concat(), alpha: false })
}

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(), ..Default::default() })) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    eprintln!("on {}", adapter.get_info().name);
    Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap())
}

/// At Freeport's distance from the origin, where a float steps 2 mm.
const AT: Vec3 = Vec3::new(25_300.0, 54.0, 15_700.0);

fn view(k: usize) -> View {
    let a = k as f32 / VIEWS as f32 * std::f32::consts::TAU;
    let eye = AT + Vec3::new((k % 5) as f32 * 7.0 - 14.0, 6.0 + (k % 3) as f32 * 9.0, (k % 7) as f32 * 6.0 - 18.0);
    let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.3, 400.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::new(a.cos(), -0.15, a.sin()), Vec3::Y);
    let sky = glam::camera::rh::view::look_at_mat4(Vec3::ZERO, Vec3::new(a.cos(), -0.15, a.sin()), Vec3::Y);
    let lights = [PointLight { at: AT + Vec3::new(5.0, 8.0, 6.0), range: 40.0, color: Vec3::new(0.9, 0.5, 0.2), fixed: true, over_bake: false, key: 7 }];
    View {
        eye,
        sky_view_proj: Some(proj * sky),
        sun: Vec3::splat(0.7),
        sun_dir: Vec3::new(0.5, -1.0, 0.3).normalize(),
        ambient: Vec3::splat(0.2),
        clear: Vec3::new(0.1, 0.2, 0.3),
        lights: Some(Lights::new(&lights)),
        camera: Some((proj, v)),
        ..View::daylight(proj * v)
    }
}

/// Each view's picture, and the runs drawn first.
fn pictures(device: &wgpu::Device, queue: &wgpu::Queue, lit: bool, shadows: bool, first: bool, pieces: bool, late: bool) -> Vec<(Vec<u8>, u32)> {
    let mut r = Renderer::new(device, queue, render::TARGET_FORMAT);
    r.set_depth_first(device, first);
    r.set_pieces(pieces);
    let light = |r: &mut Renderer| {
        r.set_dynamic_lighting(device, lit);
        r.set_sun_shadows(device, shadows);
        r.set_light_shadows(device, shadows);
    };
    if !late {
        light(&mut r);
    }
    r.scroll_time = Some(0.0);
    let here = |x: f32, y: f32, z: f32| Mat4::from_translation(AT + Vec3::new(x, y, z)).to_cols_array_2d();
    // the same wall twice, and its second solid layer
    let (wall, over) = (block(3.0, 8.0, false, &[vec![layer(5, 0)]]), block(3.0, 8.0, false, &[vec![layer(6, 0), layer(5, 3)], vec![layer(7, 0), layer(6, 0)]]));
    let cut = block(2.0, 9.0, false, &[vec![layer(7, 0)], vec![layer(5, 3)]]);
    let ground = block(150.0, 1.0, false, &[vec![layer(6, 0), layer(5, 3)]]);
    let ring: Vec<_> = (0..40).map(|k| here((k as f32 * 0.9).cos() * (12.0 + k as f32), 0.0, (k as f32 * 0.9).sin() * (12.0 + k as f32))).collect();
    let cuts: Vec<_> = (0..20).map(|k| here((k as f32 * 1.3).cos() * (9.0 + 2.0 * k as f32), 0.0, (k as f32 * 1.3).sin() * (9.0 + 2.0 * k as f32))).collect();
    let some: Vec<_> = ring.iter().copied().step_by(3).collect();
    let (floor, prop) = ([here(0.0, -8.0, 0.0)], [here(6.0, 3.0, 9.0)]);
    let part = |model, instances, moves| GroupPart { model, instances, statics: &[], moves, baked: false };
    let mut group = r.upload_group(device, queue, &[part(&cut, &cuts, false), part(&wall, &ring, false), part(&ground, &floor, false), part(&over, &some, false), part(&wall, &prop, true)], &image);
    if late {
        light(&mut r);
        r.relight(device, &mut group);
    }
    let body = r.upload(device, queue, &over, &[here(-7.0, 1.0, 5.0)], &image);
    let mut sky = r.upload(device, queue, &block(5.0, 5.0, true, &[vec![layer(6, 0)], vec![layer(5, 3)], vec![layer(5, 1)]]), &[Mat4::IDENTITY.to_cols_array_2d()], &image);
    sky.sky = true;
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
    (0..VIEWS)
        .map(|k| {
            r.set_group_instances(queue, &group, 4, &[here(6.0 + k as f32, 3.0, 9.0 - k as f32)]);
            let mut enc = device.create_command_encoder(&Default::default());
            r.draw(queue, &mut enc, &tv, &depth, &view(k), &[Draw::Model(&sky), Draw::Group(&group), Draw::Model(&body)]);
            let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (SIZE * SIZE * 4) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            enc.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE * 4), rows_per_image: None } }, t.size());
            queue.submit([enc.finish()]);
            back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            (back.slice(..).get_mapped_range().unwrap().to_vec(), r.depth_first_drawn())
        })
        .collect()
}

#[test]
fn the_depth_drawn_first_changes_no_byte() {
    let Some((device, queue)) = gpu() else { return };
    for sky in [false, true] {
        render::skyglow::set_look(sky.then(|| render::skyglow::SkyLook { sky: Vec3::new(0.3, 0.5, 0.8), to_sun: Vec3::new(-0.5, 1.0, -0.3).normalize(), sun: Vec3::ONE, strength: 1.0, clear: 1.0, band: 0.5 }));
        for (lit, shadows, pieces) in [(false, false, false), (true, false, false), (true, true, false), (true, true, true)] {
            let (old, new) = (pictures(&device, &queue, lit, shadows, false, pieces, false), pictures(&device, &queue, lit, shadows, true, pieces, pieces));
            for (k, (a, b)) in old.iter().zip(&new).enumerate() {
                let n = a.0.iter().zip(&b.0).filter(|(x, y)| x != y).count();
                assert_eq!(n, 0, "view {k}, lit {lit}, shadows {shadows}, pieces {pieces}, sky {sky}: bytes that differ");
                assert_eq!(a.1, 0, "off, nothing drawn first");
                assert_eq!(b.1 > 0, lit, "view {k}: drawn first under the lit programs alone");
            }
            assert!(old.windows(2).all(|w| w[0].0 != w[1].0), "every view is another picture");
        }
    }
    render::skyglow::set_look(None);
}
