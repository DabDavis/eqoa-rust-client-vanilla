//! A zone's members drawn from one instance buffer, each from its first
//! instance, are the members drawn each from a buffer of its own (a group of
//! that member alone, whose first instance is 0), byte for byte: forty members
//! of one to three instances, each with its own static lights, some with a
//! texture's alpha tested, one moving, unlit, lit, and under the sun's and a
//! lamp's shadow maps. OpenGL (a page's WebGL2 too) has no first instance and
//! moves the buffer's start for it: run it with WGPU_BACKEND=gl as well as
//! without. The controls: the members' static lights and places show, as does
//! the shadow. EQOA_TEST_PICTURES=<folder> writes the pictures there, to hold
//! against another build's. Needs a graphics adapter; without one it says so
//! and passes.

use glam::{Mat4, Vec3};
use render::{Draw, GroupPart, Lights, PointLight, Renderer, View};

const SIZE: u32 = 256;
const MEMBERS: usize = 40;

/// An upright cross of two boards on a foot, its second part of `texture`.
fn thing(tall: f32, texture: i32) -> esf::Model {
    let layer = |texture| esf::Layer { flags: 0, texture, wrap: 1, blend: 0, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
    let mut m = esf::Model::default();
    let mut quad = |c: [[f32; 3]; 4], n: [f32; 3]| {
        let base = m.pos.len() as u32;
        m.pos.extend(c);
        m.uv.extend([[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
        m.normal.extend([n; 4]);
        m.color.extend([[0.0, 0.0, 0.0, 1.0]; 4]);
        [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|i| base + i)
    };
    let foot = quad([[-0.7, 0.1, -0.7], [-0.7, 0.1, 0.7], [0.7, 0.1, 0.7], [0.7, 0.1, -0.7]], [0.0, 1.0, 0.0]);
    let a = quad([[-0.6, 0.1, 0.0], [-0.6, tall, 0.0], [0.6, tall, 0.0], [0.6, 0.1, 0.0]], [0.0, 0.0, 1.0]);
    let b = quad([[0.0, 0.1, -0.6], [0.0, tall, -0.6], [0.0, tall, 0.6], [0.0, 0.1, 0.6]], [1.0, 0.0, 0.0]);
    m.batches = vec![esf::Batch { material: 0, layers: vec![layer(5)], indices: foot.to_vec(), lod: None }, esf::Batch { material: 1, layers: vec![layer(texture)], indices: [a, b].concat(), lod: None }];
    m
}

/// 5 a solid pattern; 6 clear in two of its quarters.
fn image(id: i32) -> Option<esf::Image> {
    let hole = if id == 6 { 0 } else { 255 };
    let px = |x: usize, y: usize| match (x / 4, y / 4) {
        (0, 0) => [230, 90, 60, 255],
        (1, 0) => [60, 200, 90, hole],
        (0, _) => [70, 90, 220, hole],
        _ => [220, 210, 80, 255],
    };
    Some(esf::Image { width: 8, height: 8, rgba: (0..64).flat_map(|i| px(i % 8, i / 8)).collect(), alpha: id == 6 })
}

fn view(k: usize) -> View {
    let a = k as f32 * 1.1;
    let eye = Vec3::new(a.sin() * 17.0, 11.0, a.cos() * 17.0);
    let proj = glam::camera::rh::proj::directx::perspective(65f32.to_radians(), 1.0, 0.3, 200.0);
    let lights = [PointLight { at: Vec3::new(2.0, 4.0, 1.0), range: 16.0, color: Vec3::new(0.9, 0.5, 0.2), fixed: true, over_bake: false, key: 7 }];
    View { eye, sun: Vec3::splat(0.6), sun_dir: Vec3::new(0.5, -1.0, 0.3).normalize(), ambient: Vec3::splat(0.2), clear: Vec3::new(0.1, 0.2, 0.3), lights: Some(Lights::new(&lights)), ..View::daylight(proj * glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y)) }
}

#[test]
fn a_zones_members_from_one_buffer_are_each_from_its_own() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() })).unwrap();
    let backend = adapter.get_info().backend;
    eprintln!("{} ({backend:?})", adapter.get_info().name);
    let models: Vec<esf::Model> = (0..MEMBERS).map(|k| thing(1.0 + (k % 5) as f32 * 0.5, 5 + (k % 3 == 1) as i32)).collect();
    let mut n = 0;
    let places: Vec<Vec<[[f32; 4]; 4]>> = (0..MEMBERS)
        .map(|k| {
            (0..1 + k % 3)
                .map(|_| {
                    n += 1;
                    (Mat4::from_translation(Vec3::new((n % 10) as f32 * 2.2 - 10.0, 0.0, (n / 10) as f32 * 2.2 - 9.0)) * Mat4::from_rotation_y(n as f32 * 0.7)).to_cols_array_2d()
                })
                .collect()
        })
        .collect();
    // (the last three: none of their own)
    let statics = |plain: bool| -> Vec<Vec<[f32; 4]>> { (0..MEMBERS).map(|k| if plain || k + 3 > MEMBERS { Vec::new() } else { (0..1 + k % 3).map(|i| [(k % 7) as f32 * 0.08, (i as f32) * 0.2, (k % 4) as f32 * 0.1, 1.0]).collect() }).collect() };
    let mut shadowless = Vec::new();
    for (name, lit, shadows) in [("unlit", false, false), ("lit", true, false), ("shadows", true, true)] {
        let pictures = |apart: bool, plain: bool| -> Vec<Vec<u8>> {
            let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
            r.set_dynamic_lighting(&device, lit);
            r.set_sun_shadows(&device, shadows);
            r.set_light_shadows(&device, shadows);
            r.scroll_time = Some(0.0);
            let statics = statics(plain);
            let parts: Vec<GroupPart> = (0..MEMBERS).map(|k| GroupPart { model: &models[k], instances: &places[k], statics: &statics[k], moves: k == 20, baked: false }).collect();
            let groups: Vec<_> = if apart { parts.chunks(1).map(|p| r.upload_group(&device, &queue, p, &image)).collect() } else { vec![r.upload_group(&device, &queue, &parts, &image)] };
            let items: Vec<Draw> = groups.iter().map(Draw::Group).collect();
            (0..6)
                .map(|k| {
                    r.scroll_time = Some(k as f32 * 0.2);
                    render::capture(&device, &queue, &mut r, SIZE, SIZE, &view(k), &items, None)
                })
                .collect()
        };
        let (one, own) = (pictures(false, false), pictures(true, false));
        for (k, (a, b)) in one.iter().zip(&own).enumerate() {
            let off = a.iter().zip(b).filter(|(a, b)| a != b).count();
            assert_eq!(off, 0, "{name}, view {k}, {backend:?}: bytes that differ");
            if let Some(dir) = std::env::var_os("EQOA_TEST_PICTURES") {
                std::fs::write(std::path::Path::new(&dir).join(format!("{backend:?}-{name}-{k}.rgba")), a).unwrap();
            }
        }
        assert!(one != pictures(false, true), "{name}: the control: the static lights show");
        assert_ne!(one[0], one[1], "{name}: the control: two views");
        if shadows {
            assert_ne!(one, shadowless, "the control: the shadows show");
        }
        shadowless = one;
    }
}
