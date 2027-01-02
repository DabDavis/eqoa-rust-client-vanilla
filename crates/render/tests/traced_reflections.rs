//! Traced Reflections (`render::rt::reflect`, `waterrt.wgsl`): Improved
//! Water's reflection a ray through the world's acceleration structure in
//! place of its short one across the screen. A pool seen low along it, a
//! green wall standing at its far edge.
//!
//! - The camera tipped down so the wall is above the frame: the screen's ray
//!   cannot see it (the water stays as it was), the traced one can (the
//!   water under it turns green).
//! - The camera level so the wall is in the frame: both reflect it, the
//!   traced one from the frame's own pixels where they show what it hit.
//! - Off again, the screen's ray as before.
//!
//! Traced Reflections are set for the process (`rt::set_reflect`) before its
//! device is made, so they have a test binary of their own. Needs an adapter
//! that traces rays and gives a hit's vertices back; without one it says so
//! and passes.

use glam::{Mat4, Vec3};
use render::{Draw, GpuGroup, GroupPart, Lights, Renderer, View};
use std::sync::Mutex;

const SIZE: u32 = 128;

/// The tests one at a time: Traced Reflections are the process's.
static ONE: Mutex<()> = Mutex::new(());

fn layer(blend: i32, color: [u8; 4]) -> esf::Layer {
    esf::Layer { flags: 0, texture: 0, wrap: 0, blend, color, uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

/// A quad over the corners `c` (in order), facing `n`, both windings when
/// `both`, its vertex colour `rgb`.
fn quad(c: [[f32; 3]; 4], n: [f32; 3], rgb: [f32; 3], l: esf::Layer, both: bool) -> esf::Model {
    let mut indices = vec![0, 1, 2, 0, 2, 3];
    if both {
        indices.extend([0, 2, 1, 0, 3, 2]);
    }
    esf::Model {
        pos: c.to_vec(),
        uv: vec![[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        normal: vec![n; 4],
        color: vec![[rgb[0], rgb[1], rgb[2], 1.0]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![l], indices, lod: None }],
        ..Default::default()
    }
}

/// The pool (z -30 to 10, its water at 0 over a dark floor at -3) and the
/// green wall along its far edge, from the water up to 25.
fn scene() -> Vec<esf::Model> {
    let mut water = quad([[-40.0, 0.0, -30.0], [-40.0, 0.0, 10.0], [40.0, 0.0, 10.0], [40.0, 0.0, -30.0]], [0.0, 1.0, 0.0], [0.0, 0.0, 0.3], layer(3, [60, 40, 200, 128]), false);
    water.water_batches = vec![true];
    let floor = quad([[-40.0, -3.0, -30.0], [-40.0, -3.0, 10.0], [40.0, -3.0, 10.0], [40.0, -3.0, -30.0]], [0.0, 1.0, 0.0], [0.1, 0.0, 0.0], layer(0, [255; 4]), false);
    let wall = quad([[-40.0, 0.0, -30.0], [40.0, 0.0, -30.0], [40.0, 25.0, -30.0], [-40.0, 25.0, -30.0]], [0.0, 0.0, 1.0], [0.0, 0.2, 0.0], layer(0, [0, 255, 0, 255]), true);
    vec![floor, wall, water]
}

/// From 2 over the pool's near edge, looking toward the wall pitched down
/// by `pitch` degrees, 30 degrees of view: tipped 20 down, the frame's top
/// edge is 5 below level and the wall above it; level, the wall is in it.
/// No sun on the wall's face; the zone's ambient lights it.
fn view(pitch: f32) -> View {
    let proj = glam::camera::rh::proj::directx::perspective(30f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(0.0, 2.0, 10.0);
    let p = pitch.to_radians();
    let at = eye + Vec3::new(0.0, -p.sin(), -p.cos());
    let v = glam::camera::rh::view::look_at_mat4(eye, at, Vec3::Y);
    View { eye, sun: Vec3::splat(0.4), sun_dir: Vec3::new(1.0, -1.0, 0.0).normalize(), ambient: Vec3::splat(0.9), clear: Vec3::ZERO, lights: Some(Lights::default()), ..View::daylight(proj * v) }
}

/// A device that traces rays with Traced Reflections `reflect` set, and a
/// renderer with Dynamic Lighting, Sun Shadows, Ray Tracing and Improved
/// Water on.
fn setup(reflect: bool) -> Option<(wgpu::Device, wgpu::Queue, Renderer)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance), ..Default::default() })) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    if !render::rt::supported(&adapter) || !adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_HIT_VERTEX_RETURN) {
        eprintln!("SKIP: {} does not trace rays with their hits' vertices", adapter.get_info().name);
        return None;
    }
    // the card it runs on (`WGPU_POWER_PREF=low`: a laptop's built-in one, an AMD Radeon here)
    eprintln!("GPU: {} ({:?})", adapter.get_info().name, adapter.get_info().backend);
    render::rt::set_wanted(true);
    render::rt::set_reflect(reflect);
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    r.scroll_time = Some(0.0);
    r.set_dynamic_lighting(&device, true);
    r.set_sun_shadows(&device, true);
    r.set_ray_tracing(&device, true);
    r.set_water(&device, &queue, true);
    assert!(r.ray_tracing() && r.water());
    assert_eq!(r.traced_reflections(), reflect, "Traced Reflections run as set");
    Some((device, queue, r))
}

fn upload(d: &wgpu::Device, q: &wgpu::Queue, r: &mut Renderer, models: &[esf::Model]) -> GpuGroup {
    let none = |_: i32| None;
    let parts: Vec<GroupPart> = models.iter().map(|m| GroupPart { model: m, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }).collect();
    r.upload_group(d, q, &parts, &none)
}

/// The frame as the viewer comes to it (the copy made from the second, the
/// group's runs recorded again where that changed them), the last picture.
fn shot(d: &wgpu::Device, q: &wgpu::Queue, r: &mut Renderer, v: &View, grp: &mut GpuGroup) -> Vec<u8> {
    for _ in 0..3 {
        render::capture(d, q, r, SIZE, SIZE, v, &[Draw::Group(grp)], None);
        r.rewater(d, grp);
    }
    render::capture(d, q, r, SIZE, SIZE, v, &[Draw::Group(grp)], None)
}

fn rgb(px: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * SIZE + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

/// The most green less red over the rows `rows` of the frame's middle.
fn green(px: &[u8], rows: std::ops::Range<u32>) -> i32 {
    rows.flat_map(|y| (16..112).map(move |x| (x, y))).map(|(x, y)| rgb(px, x, y)).map(|c| c[1] as i32 - c[0] as i32).max().unwrap()
}

fn picture(reflect: bool, pitch: f32) -> Option<Vec<u8>> {
    let (d, q, mut r) = setup(reflect)?;
    let mut grp = upload(&d, &q, &mut r, &scene());
    let px = shot(&d, &q, &mut r, &view(pitch), &mut grp);
    let _ = Mat4::IDENTITY;
    Some(px)
}

#[test]
fn the_traced_ray_sees_what_stands_off_the_frame() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(screen) = picture(false, 20.0) else { return };
    let Some(traced) = picture(true, 20.0) else { return };
    // the frame is all water (the wall above its top edge)
    let (was, now) = (green(&screen, 0..64), green(&traced, 0..64));
    eprintln!("off the frame: the screen's ray {was}, the traced ray {now}");
    // (the bottom through the water is a little greener than red: `water_bottom`)
    assert!(was < 26, "the screen's ray cannot see the wall above the frame: {was}");
    assert!(now > was + 25, "the traced ray reflects it: {now} (the screen's {was})");
    // the water nearest the camera, looked at steeply, mirrors little either way
    let (near_was, near_now) = (green(&screen, 120..128), green(&traced, 120..128));
    // (a ripple leans toward the wall here and there)
    assert!(near_now - near_was < 20, "steep water mirrors little: {near_now} (the screen's {near_was})");
}

#[test]
fn in_the_frame_both_reflect_it() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(screen) = picture(false, 2.0) else { return };
    let Some(traced) = picture(true, 2.0) else { return };
    // the wall stands in the frame's top half, the same both ways
    assert_eq!(rgb(&traced, 64, 40), rgb(&screen, 64, 40), "the wall");
    // the water under its foot: green both ways, from the frame's pixels
    let (was, now) = (green(&screen, 70..90), green(&traced, 70..90));
    eprintln!("in the frame: the screen's ray {was}, the traced ray {now}");
    assert!(was > 25 && now > 25, "both reflect the wall: the screen's {was}, the traced {now}");
    assert!((was - now).abs() < 40, "and alike: the screen's {was}, the traced {now}");
}
