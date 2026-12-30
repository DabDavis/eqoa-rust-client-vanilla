//! Traced Light (`render::rt::Gi`, `rtgi`): the light that fills a scene
//! traced after the opaque half of each frame and read back by the next
//! frame's receivers. A floor seen from above, as `ray_tracing.rs`'s.
//!
//! - Sky Light: the floor at a box's foot darker than the open floor, which
//!   is as it was; at strength 0 the picture is Ray Tracing's alone.
//! - Bounce Light: a red wall in the sun reddens the floor beside it, not
//!   the floor far from it.
//! - Bounce Light by night: a torch among sixteen lights bounces its light
//!   steadily, with no pixel sparkling from one frame to the next.
//! - Bounce Light on a body its bones pose (a character's) as it moves: even
//!   across it, not speckled, as a still box beside it is.
//! - Bounce Light on a plant (the radial flora, no normal): the sun on it
//!   alike above the eye's height and below it.
//! - Bounce Light on a blade of the grown grass: one light from every side.
//! - Bounce Light as the camera turns: what a quick turn brings into view
//!   (outside the frame before, nothing traced for it yet) lit as the rest of
//!   the frame has it, by night in the open and in a closed room.
//! - Dark Places (`rt::Dark`): Painted Fill lights the floor under a roof
//!   with its painted light and leaves the open floor as Bounce Light has
//!   it; Torches Only takes the lamp past its reach there and changes
//!   nothing in the open by day; the shares see a roof, a box's foot, and
//!   the eye goes indoors under the roof; Painted Fill under an awning by
//!   day, where a wall sees some of the sky, even and still.
//! - Light Shadows traced with it: a lamp's shadow edge cast by a wall's end
//!   beside it fades over the width its flame's ball gives it (a point's
//!   was a knife's edge across the floor, Guk's lanterns' "blue squares"),
//!   holds still, and keeps its dark side; a light of the moment's stays
//!   sharp (its own ray).
//! - Torches Only with the camera gone up through a room's ceiling and back:
//!   the room as it was, the eye held while the ceiling stood between the
//!   camera and where it looks from (two seconds at most); nothing
//!   changed while nothing stands between.
//!
//! Traced Light is set for the process (`rt::set_gi`) before its device is
//! made, so it has a test binary of its own. Needs an adapter that traces
//! rays and gives a hit's vertices back; without one it says so and passes.

use glam::{Mat4, Vec3};
use render::rt::{Dark, Gi, GiMode};
use render::{Draw, Lights, Renderer, View};
use std::sync::Mutex;

const SIZE: u32 = 128;
const HALF: f32 = 20.0;

/// The tests one at a time: Traced Light is the process's.
static ONE: Mutex<()> = Mutex::new(());

fn layer(color: [u8; 4]) -> esf::Layer {
    esf::Layer { flags: 0, texture: 0, wrap: 1, blend: 0, color, uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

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

fn floor() -> esf::Model {
    let s = HALF;
    quad([Vec3::new(-s, 0.0, -s), Vec3::new(-s, 0.0, s), Vec3::new(s, 0.0, s), Vec3::new(s, 0.0, -s)], Vec3::Y, layer([255; 4]))
}

fn cube(c: Vec3, h: f32) -> esf::Model {
    let mut m = esf::Model::default();
    let mut indices = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let mut n = Vec3::ZERO;
            n[axis] = sign;
            let (u, v) = (Vec3::new(n.y.abs() + n.z.abs(), n.x.abs(), 0.0), Vec3::new(0.0, n.z.abs(), n.x.abs() + n.y.abs()));
            let corners = [c + (n - u - v) * h, c + (n - u + v) * h, c + (n + u + v) * h, c + (n + u - v) * h];
            let q = quad(corners, n, layer([255; 4]));
            let base = m.pos.len() as u32;
            indices.extend(q.batches[0].indices.iter().map(|i| i + base));
            m.pos.extend(q.pos);
            m.uv.extend(q.uv);
            m.normal.extend(q.normal);
            m.color.extend(q.color);
        }
    }
    m.batches = vec![esf::Batch { material: 0, layers: vec![layer([255; 4])], indices, lod: None }];
    m
}

/// The floor from above, the sun at 45° travelling +x (`sun` its colour),
/// the zone's ambient `ambient`.
fn view(sun: Vec3, ambient: f32) -> View {
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
    let eye = Vec3::new(0.0, HALF, 0.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0));
    View { eye, sun, sun_dir: Vec3::new(1.0, -1.0, 0.0).normalize(), ambient: Vec3::splat(ambient), clear: Vec3::splat(0.6), lights: Some(Lights::default()), ..View::daylight(proj * v) }
}

fn pixel(x: f32, z: f32) -> usize {
    let px = (((x / HALF) * 0.5 + 0.5) * SIZE as f32) as u32;
    let py = (((z / HALF) * 0.5 + 0.5) * SIZE as f32) as u32;
    ((py * SIZE + px) * 4) as usize
}

/// A device that traces rays with Traced Light `gi` set, and a renderer
/// with Dynamic Lighting, Sun Shadows and Ray Tracing on.
fn setup(gi: Option<Gi>) -> Option<(wgpu::Device, wgpu::Queue, Renderer)> {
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
    render::rt::set_gi(gi);
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    r.set_dynamic_lighting(&device, true);
    r.set_sun_shadows(&device, true);
    r.set_ray_tracing(&device, true);
    assert!(r.ray_tracing());
    assert_eq!(r.traced_light(), gi.is_some(), "Traced Light runs as set");
    Some((device, queue, r))
}

/// The scene drawn `frames` times (the light gathered over them), the last
/// picture.
fn frames(d: &wgpu::Device, q: &wgpu::Queue, r: &mut Renderer, view: &View, draws: &[Draw], frames: u32) -> Vec<u8> {
    let mut px = Vec::new();
    for _ in 0..frames {
        px = render::capture(d, q, r, SIZE, SIZE, view, draws, None);
    }
    px
}

fn sky(strength: f32) -> Gi {
    let mut g = Gi::with(GiMode::Sky);
    g.strength = strength;
    g
}

#[test]
fn sky_light_darkens_a_boxs_foot_and_not_the_open_floor() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    // the ambient alone (no sun): the painted light is all there is
    let v = view(Vec3::ZERO, 0.5);
    let picture = |gi: Option<Gi>| {
        let (d, q, mut r) = setup(gi)?;
        let f = r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
        let b = r.upload(&d, &q, &cube(Vec3::new(0.0, 1.0, 0.0), 1.0), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
        Some(frames(&d, &q, &mut r, &v, &[Draw::Model(&f), Draw::Model(&b)], 24))
    };
    let Some(off) = picture(None) else { return };
    let Some(on) = picture(Some(sky(1.0))) else { return };
    let Some(zero) = picture(Some(sky(0.0))) else { return };
    let (foot, open) = (pixel(1.3, 0.0), pixel(-14.0, 12.0));
    eprintln!("off foot {} open {}; sky foot {} open {}; strength 0 foot {}", off[foot], off[open], on[foot], on[open], zero[foot]);
    // a half-size texel is 0.6 units here: the foot's few tenths of a unit
    // are not resolved, the darkening beside the box is
    assert!((on[foot] as f32) < off[foot] as f32 * 0.92, "the box's foot darker: {} against {}", on[foot], off[foot]);
    assert!(on[open].abs_diff(off[open]) <= 6, "the open floor as it was: {} against {}", on[open], off[open]);
    let worst = zero.iter().zip(&off).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    assert!(worst <= 1, "strength 0: Ray Tracing's picture, off by {worst}");
}

/// A posed model walks away. The patch beside its foot stays in view
/// throughout, so depth and normal alone cannot invalidate the shadow.
fn trail(gi: Gi, lamp: bool, follow: bool) {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    let Some((d, q, mut r)) = setup(Some(gi)) else { return };
    let mut v = view(Vec3::ZERO, if gi.mode == GiMode::Sky { 0.5 } else { 0.22 });
    if lamp {
        r.set_light_shadows(&d, true);
        let light = render::PointLight { at: Vec3::new(-12.0, 8.0, 0.0), range: 32.0, color: Vec3::ONE, fixed: true, over_bake: false, key: 3 };
        v = View { lights: Some(Lights::new(&[light])), ..view(Vec3::ZERO, 0.0) };
    }
    let f = r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let mut body = cube(Vec3::ZERO, 2.0);
    body.batches[0].layers[0].color = [16, 16, 16, 255];
    body.bones = vec![[0, 255, 255, 255]; body.pos.len()];
    body.weights = vec![[255, 0, 0, 0]; body.pos.len()];
    body.skinned = true;
    let b = r.upload(&d, &q, &body, &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let draws = [Draw::Model(&f), Draw::Model(&b)];
    let (eye, proj) = (v.eye, v.view_proj);
    let mut shot = |z, count, rows: i32| {
        let delta = Vec3::Z * (rows as f32 * (2.0 * HALF / SIZE as f32));
        v.eye = eye - delta;
        v.view_proj = proj * Mat4::from_translation(delta);
        r.set_palette(&q, &b, &[Mat4::from_translation(Vec3::new(0.0, 2.0, z)).to_cols_array_2d()]);
        frames(&d, &q, &mut r, &v, &draws, count)
    };
    let open = shot(-13.0, 24, 0);
    let still = shot(0.0, 32, 0);
    // Three screen pixels is one and a half traced texels. Following
    // the walk exercises interpolation between previous-frame samples.
    let step = if follow { 3 } else { 0 };
    for z in 1..=11 {
        shot(-(z as f32), 1, step * z);
    }
    let moved = shot(-12.0, 2, step * 12);
    // Eight rows across the old contact shadow, farther out for the
    // shadow thrown by the lamp. Compare with the same floor in the clear.
    let left = if lamp { 76 } else { 73 };
    let loss = |frame: &[u8], rows: usize| {
        let mut sum = 0;
        for y in 60..68 {
            for x in left..left + 6 {
                let i = (y * SIZE as usize + x) * 4;
                sum += open[i].saturating_sub(frame[i + rows * SIZE as usize * 4]) as u32;
            }
        }
        sum as f32 / 48.0
    };
    let (shadow, trail) = (loss(&still, 0), loss(&moved, (step * 12) as usize));
    eprintln!("{:?} lamp {lamp} follow {follow}: shadow {shadow:.2}, trail {trail:.2}", gi.mode);
    assert!(shadow >= 5.0, "the body at rest should cast a shadow: {shadow}");
    assert!(trail <= 2.0, "a shadow remained after the body moved: {trail}");
}

#[test]
fn sky_light_leaves_no_trail() {
    trail(sky(1.0), false, false);
}

#[test]
fn sky_light_leaves_no_trail_as_the_camera_follows() {
    trail(sky(1.0), false, true);
}

#[test]
fn bounce_light_leaves_no_trail() {
    let mut gi = Gi::with(GiMode::Bounce);
    gi.debug = 1;
    trail(gi, false, false);
}

#[test]
fn a_fixed_lamp_leaves_no_trail() {
    trail(Gi::with(GiMode::Bounce), true, false);
}

/// A dark posed body, a deep cup seen from above, is gone from where it
/// stood: the ground it covered never takes the light of the body's own
/// surface, which stood there last frame (a smear in the body's shape behind
/// everyone who ran, jibrish's recording of 2026-12-30).
#[test]
fn ground_a_body_covered_does_not_keep_the_bodys_light() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    let mut gi = Gi::with(GiMode::Bounce);
    gi.debug = 1;
    let Some((d, q, mut r)) = setup(Some(gi)) else { return };
    let v = view(Vec3::ZERO, 0.22);
    let f = r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let mut body = esf::Model::default();
    let mut indices = Vec::new();
    let dark = || layer([16, 16, 16, 255]);
    let (s, lo, hi) = (3.0, 3.0, 11.0);
    let mut parts = vec![quad([Vec3::new(-s, lo, -s), Vec3::new(-s, lo, s), Vec3::new(s, lo, s), Vec3::new(s, lo, -s)], Vec3::Y, dark())];
    for (x, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let (out, along) = (Vec3::new(x, 0.0, z) * s, Vec3::new(z, 0.0, x) * s);
        let (bottom, top) = (Vec3::Y * lo, Vec3::Y * hi);
        parts.push(quad([out - along + bottom, out - along + top, out + along + top, out + along + bottom], -out, dark()));
    }
    for p in parts {
        let base = body.pos.len() as u32;
        indices.extend(p.batches[0].indices.iter().map(|i| i + base));
        body.pos.extend(p.pos);
        body.uv.extend(p.uv);
        body.normal.extend(p.normal);
        body.color.extend(p.color);
    }
    body.batches = vec![esf::Batch { material: 0, layers: vec![dark()], indices, lod: None }];
    body.bones = vec![[0, 255, 255, 255]; body.pos.len()];
    body.weights = vec![[255, 0, 0, 0]; body.pos.len()];
    body.skinned = true;
    let b = r.upload(&d, &q, &body, &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let draws = [Draw::Model(&f), Draw::Model(&b)];
    let mut shot = |x: f32, count| {
        r.set_palette(&q, &b, &[Mat4::from_translation(Vec3::new(x, 0.0, 0.0)).to_cols_array_2d()]);
        frames(&d, &q, &mut r, &v, &draws, count)
    };
    let open = shot(14.0, 32);
    shot(0.0, 32);
    let gone = shot(14.0, 1);
    let mut loss = 0;
    for y in 60..68 {
        for x in 60..68 {
            let i = (y * SIZE as usize + x) * 4;
            loss += open[i].saturating_sub(gone[i]) as u32;
        }
    }
    let loss = loss as f32 / 64.0;
    eprintln!("the ground a body covered: open {}, off by {loss:.2}", open[pixel(0.0, 0.0)]);
    assert!(loss <= 4.0, "the ground kept the light of the body that stood before it: {loss}");
}

#[test]
fn bounce_light_carries_a_red_walls_colour_to_the_floor_beside_it() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    let Some((d, q, mut r)) = setup(Some(Gi::with(GiMode::Bounce))) else { return };
    // a red wall at x 3 facing −x, toward the sun's side; a dim sun, so the
    // floor's light is in the middle of the tone curve, not its shoulder
    let wall = quad([Vec3::new(3.0, 0.0, -12.0), Vec3::new(3.0, 8.0, -12.0), Vec3::new(3.0, 8.0, 12.0), Vec3::new(3.0, 0.0, 12.0)], Vec3::NEG_X, layer([255, 40, 40, 255]));
    let f = r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let w = r.upload(&d, &q, &wall, &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let px = frames(&d, &q, &mut r, &view(Vec3::splat(0.45), 0.15), &[Draw::Model(&f), Draw::Model(&w)], 24);
    let red = |k: usize| px[k] as f32 - px[k + 1] as f32;
    let (near, far) = (pixel(2.2, 0.0), pixel(-16.0, 0.0));
    eprintln!("near {:?} far {:?}", &px[near..near + 3], &px[far..far + 3]);
    assert!(px[near + 1] > 20, "the floor lit: {:?}", &px[near..near + 3]);
    assert!(red(near) > red(far) + 4.0, "redder beside the wall: {} against {}", red(near), red(far));
}

#[test]
fn bounce_light_lights_a_plant_alike_above_and_below_the_eyes_height() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    let Some((d, q, mut r)) = setup(Some(Gi::with(GiMode::Bounce))) else { return };
    // a radial flora plant (`upload_flora`: no normal) standing on the floor,
    // 3 tall, square to an eye 4 before it at half its height and looking
    // level; the sun high, from behind the eye's left
    let s = 1.5;
    let plant = esf::Model {
        pos: vec![[-s, -s, 0.0], [s, -s, 0.0], [s, s, 0.0], [-s, -s, 0.0], [s, s, 0.0], [-s, s, 0.0]],
        uv: vec![[0.0, 0.0]; 6],
        normal: vec![[0.0, 1.0, 0.0]; 6],
        color: vec![[1.0, 1.0, 1.0, 1.0]; 6],
        batches: vec![esf::Batch { material: 0, layers: vec![layer([200, 200, 200, 255])], indices: vec![0, 1, 2, 3, 4, 5], lod: None }],
        ..Default::default()
    };
    let f = r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let p = r.upload_flora(&d, &q, &plant, 1, &none);
    r.set_instances(&q, &p, &[Mat4::from_translation(Vec3::new(0.0, s, 0.0)).to_cols_array_2d()]);
    r.set_static_lights(&q, &p, &[[0.0, 0.0, 0.0, 1.0]]);
    let eye = Vec3::new(0.0, s, 4.0);
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
    let look = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(0.0, s, 0.0), Vec3::Y);
    let v = View { view_proj: proj * look, eye, sun_dir: Vec3::new(0.3, -1.0, -0.4).normalize(), ..view(Vec3::splat(0.5), 0.15) };
    let px = frames(&d, &q, &mut r, &v, &[Draw::Model(&f), Draw::Instances(&p, 0..1)], 24);
    // a sixth of the plant's height above the eye's level and below it
    let at = |row: u32| ((row * SIZE + SIZE / 2) * 4) as usize;
    let (above, below) = (at(SIZE / 2 - 8), at(SIZE / 2 + 8));
    eprintln!("above the eye {:?}, below {:?}", &px[above..above + 3], &px[below..below + 3]);
    assert!(px[below + 1] > 40, "the plant lit below the eye: {:?}", &px[below..below + 3]);
    // turned toward the eye, a plant's up was down above the eye's height:
    // no sun there, a line across every plant at the horizon
    for c in 0..3 {
        assert!(px[above + c].abs_diff(px[below + c]) <= 8, "the plant alike above and below the eye: {:?} against {:?}", &px[above..above + 3], &px[below..below + 3]);
    }
}

/// Live petition 8214: a blade of the grown grass under Bounce Light has one
/// light, seen from its front, its back or its side; its normal turned toward the
/// eye went dark from behind, and the grass flickered as the camera went round.
/// The control: the same leaf as an ordinary model is another brightness from
/// behind.
#[test]
fn bounce_light_lights_a_blade_alike_from_every_side() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    // 3 wide and 3 tall, leaning along z as `ground.rs` has a blade's normal
    let n = Vec3::new(0.0, 1.0, 0.43).normalize().to_array();
    let blade = esf::Model {
        pos: vec![[-1.5, 0.0, 0.0], [1.5, 0.0, 0.0], [1.5, 3.0, 0.0], [-1.5, 3.0, 0.0]],
        uv: vec![[0.5, 0.34]; 4],
        normal: vec![n; 4],
        color: vec![[0.2, 0.2, 0.2, 1.0]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![layer([255; 4])], indices: vec![0, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0], lod: None }],
        ..Default::default()
    };
    let from = |grown: bool, at: Vec3| -> Option<[i32; 3]> {
        let (d, q, mut r) = setup(Some(Gi::with(GiMode::Bounce)))?;
        let f = r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
        let b = if grown { r.upload_ground(&d, &q, &blade, &none, true) } else { r.upload(&d, &q, &blade, &[Mat4::IDENTITY.to_cols_array_2d()], &none) };
        let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.3, 800.0);
        let look = glam::camera::rh::view::look_at_mat4(at, Vec3::new(0.0, 1.5, 0.0), Vec3::Y);
        let v = View { view_proj: proj * look, eye: at, sun_dir: Vec3::new(0.3, -1.0, -0.4).normalize(), ..view(Vec3::splat(0.5), 0.15) };
        let px = frames(&d, &q, &mut r, &v, &[Draw::Model(&f), Draw::Model(&b)], 24);
        let k = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
        Some([0, 1, 2].map(|c| px[k + c] as i32))
    };
    let eyes = [Vec3::new(0.0, 2.6, 4.0), Vec3::new(0.0, 2.6, -4.0), Vec3::new(3.0, 2.6, 2.6), Vec3::new(3.0, 2.6, -2.6)];
    let Some(front) = from(true, eyes[0]) else { return };
    let apart = |a: [i32; 3], b: [i32; 3]| (0..3).map(|c| (a[c] - b[c]).abs()).max().unwrap();
    assert!(front[1] > 40, "lit: {front:?}");
    for at in &eyes[1..] {
        let seen = from(true, *at).unwrap();
        eprintln!("a blade from {at}: {seen:?}, from its front {front:?}");
        assert!(apart(front, seen) <= 10, "alike from {at}: {seen:?} against {front:?}");
    }
    let (a, b) = (from(false, eyes[0]).unwrap(), from(false, eyes[1]).unwrap());
    eprintln!("the control: {a:?}, from behind {b:?}");
    assert!(apart(a, b) > 25, "the control: {a:?} against {b:?}");
}

/// One frame's change from the last, of a scene's bounce light alone: the
/// pixels moved by more than `by` (each channel of 255), and the mean.
fn change(a: &[u8], b: &[u8], by: u8) -> (usize, f32) {
    let moved = a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| (0..3).any(|c| p[c].abs_diff(q[c]) > by)).count();
    let mean = b.chunks(4).map(|p| (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0).sum::<f32>() / (b.len() / 4) as f32;
    (moved, mean)
}

#[test]
fn bounce_light_by_lamps_holds_still_from_frame_to_frame() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    // the bounce light alone (debug view 1), by night: no sun, a dim sky
    let mut gi = Gi::with(GiMode::Bounce);
    gi.debug = 1;
    let Some((d, q, mut r)) = setup(Some(gi)) else { return };
    // a pale wall at x 3 facing −x; a torch before its foot among fifteen
    // lights out of reach (Freeport by night: a street's torches, a
    // fountain's strings of bulbs), as the game lists sixteen
    let wall = quad([Vec3::new(3.0, 0.0, -12.0), Vec3::new(3.0, 8.0, -12.0), Vec3::new(3.0, 8.0, 12.0), Vec3::new(3.0, 0.0, 12.0)], Vec3::NEG_X, layer([220, 200, 180, 255]));
    let f = r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let w = r.upload(&d, &q, &wall, &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let mut lamps = vec![render::PointLight { at: Vec3::new(1.5, 2.0, 0.0), range: 10.0, color: Vec3::new(1.0, 0.75, 0.45), fixed: true, over_bake: false, key: 1 }];
    lamps.extend((0..15).map(|k| render::PointLight { at: Vec3::new(-300.0 - 10.0 * k as f32, 2.0, 0.0), range: 8.0, color: Vec3::ONE, fixed: true, over_bake: false, key: k + 2 }));
    let mut v = view(Vec3::ZERO, 0.05);
    v.lights = Some(Lights::new(&lamps));
    let draws = [Draw::Model(&f), Draw::Model(&w)];
    let before = frames(&d, &q, &mut r, &v, &draws, 48);
    let after = frames(&d, &q, &mut r, &v, &draws, 1);
    let (moved, mean) = change(&before, &after, 12);
    let near = pixel(1.5, 0.0);
    let most = before.iter().zip(&after).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    eprintln!(
        "moved by more than 4: {}, 8: {}, 12: {moved} of {} pixels, at most {most}; mean {mean:.2}; by the torch {:?}",
        change(&before, &after, 4).0,
        change(&before, &after, 8).0,
        SIZE * SIZE,
        &after[near..near + 3]
    );
    // the torch picked alike among the sixteen: 37 pixels moved by more than
    // 12 and one by 127, the mean 13.81; picked by what each gives, none and
    // 12 at most, the mean 13.93 (the same light, gathered steadily)
    assert!(after[near] > 8, "the torch's light bounced onto the floor round it: {:?}", &after[near..near + 3]);
    assert!(most <= 32, "a pixel sparkled from one frame to the next: moved by {most}");
    assert!(moved * 1000 < (SIZE * SIZE) as usize, "{moved} pixels moved by more than 12 from one frame to the next");
}

/// The lightest less the darkest of the pixels within `r` of the picture's
/// point over (`x`, `z`) at height `y` (the eye overhead at `HALF`), and
/// their mean, by the mean of their channels.
fn spread(px: &[u8], x: f32, y: f32, z: f32, r: i32) -> (u8, f32) {
    let k = HALF / (HALF - y);
    let (cx, cz) = ((((x * k / HALF) * 0.5 + 0.5) * SIZE as f32) as i32, (((z * k / HALF) * 0.5 + 0.5) * SIZE as f32) as i32);
    let mut v = Vec::new();
    for dz in -r..=r {
        for dx in -r..=r {
            let i = (((cz + dz) * SIZE as i32 + cx + dx) * 4) as usize;
            v.push(((px[i] as u32 + px[i + 1] as u32 + px[i + 2] as u32) / 3) as u8);
        }
    }
    let mean = v.iter().map(|&a| a as f32).sum::<f32>() / v.len() as f32;
    (v.iter().max().unwrap() - v.iter().min().unwrap(), mean)
}

/// A body its bones pose (a character walking: each frame its palette moves
/// it) under Bounce Light, its light alone (debug view 1): even across a
/// side half turned to the sky and half to the sunlit floor (its rays meet
/// either, as a face's do) as it bobs, as the same side of a still box
/// beside it. Read from last frame's texels, which follow the eye alone, the
/// side took another spot's light and its own texels' one ray each (their
/// depth changed every frame, so none kept a history): speckled, as
/// jibrish's video of 2026-12-09 showed a face and hands as he walked.
#[test]
fn bounce_light_on_a_moving_posed_body_is_even() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    let mut gi = Gi::with(GiMode::Bounce);
    gi.debug = 1;
    let Some((d, q, mut r)) = setup(Some(gi)) else { return };
    let mut body = cube(Vec3::ZERO, 2.0);
    body.bones = vec![[0, 255, 255, 255]; body.pos.len()];
    body.weights = vec![[255, 0, 0, 0]; body.pos.len()];
    body.skinned = true;
    // each box turned 45 degrees about z: its +x side faces up and +x
    let turn = Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_4);
    let still_at = Vec3::new(-9.0, 2.0, 0.0);
    let f = r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let b = r.upload(&d, &q, &body, &[Mat4::IDENTITY.to_cols_array_2d()], &none);
    let still = r.upload(&d, &q, &cube(Vec3::ZERO, 2.0), &[(Mat4::from_translation(still_at) * turn).to_cols_array_2d()], &none);
    let v = view(Vec3::splat(0.9), 0.2);
    let draws = [Draw::Model(&f), Draw::Model(&b), Draw::Model(&still)];
    // the side's middle: its centre's offset turned
    let side = turn.transform_vector3(Vec3::new(2.0, 0.0, 0.0));
    // up and down a unit and a half each frame
    let mut px = Vec::new();
    let mut worst = 0u8;
    for k in 0..48 {
        let up = if k % 2 == 0 { 1.5 } else { 0.0 };
        let at = Vec3::new(4.0, 2.0 + up, 0.0);
        r.set_palette(&q, &b, &[(Mat4::from_translation(at) * turn).to_cols_array_2d()]);
        px = render::capture(&d, &q, &mut r, SIZE, SIZE, &v, &draws, None);
        if k >= 24 {
            let s = at + side;
            worst = worst.max(spread(&px, s.x, s.y, s.z, 2).0);
        }
    }
    let s = Vec3::new(4.0, 2.0, 0.0) + side;
    let (moving, lit) = spread(&px, s.x, s.y, s.z, 2);
    let c = still_at + side;
    let (calm, calm_lit) = spread(&px, c.x, c.y, c.z, 2);
    eprintln!("the moving body's side: spread {moving} (worst of the last 24 frames {worst}), mean {lit:.1}; the still box's: spread {calm}, mean {calm_lit:.1}");
    assert!(lit > 8.0, "the bounce light reaches the moving body's side: mean {lit:.1}");
    assert!(worst <= calm.max(4) + 8, "the moving body's side speckled: {worst} from darkest to lightest, the still box's {calm}");
}

/// A roof over the floor from x `x0` to `x1` at height `y`, just over the
/// eye (out of the picture, in the rays' way), reaching far on z (at ±60 a
/// grazing eighth of the rays up passed its sides to the sky).
fn roof(x0: f32, x1: f32, y: f32) -> esf::Model {
    let z = 400.0;
    quad([Vec3::new(x0, y, -z), Vec3::new(x0, y, z), Vec3::new(x1, y, z), Vec3::new(x1, y, -z)], Vec3::NEG_Y, layer([255; 4]))
}

/// The floor and `more` drawn with Traced Light `gi` in `v`, `n` frames.
fn scene(gi: Gi, v: &View, more: &[esf::Model], n: u32) -> Option<Vec<u8>> {
    let none = |_: i32| None;
    let (d, q, mut r) = setup(Some(gi))?;
    let mut models = vec![r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none)];
    for m in more {
        models.push(r.upload(&d, &q, m, &[Mat4::IDENTITY.to_cols_array_2d()], &none));
    }
    let draws: Vec<Draw> = models.iter().map(Draw::Model).collect();
    Some(frames(&d, &q, &mut r, v, &draws, n))
}

#[test]
fn painted_fill_lights_a_roofed_floor_and_leaves_the_open_one() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    // no sun, the ambient: under the roof nothing but its bounce of the sky
    // lights the floor; the painted light (the ambient here) fills it
    let v = view(Vec3::ZERO, 0.5);
    let half = [roof(-400.0, 0.0, HALF + 1.0)];
    let Some(neither) = scene(Gi::with(GiMode::Bounce), &v, &half, 32) else { return };
    let Some(fill) = scene(Gi::with(GiMode::Bounce).dark(Dark::Fill), &v, &half, 32) else { return };
    let (under, open) = (pixel(-16.0, 0.0), pixel(14.0, 0.0));
    eprintln!("neither under {} open {}; fill under {} open {}", neither[under], neither[open], fill[under], fill[open]);
    assert!(fill[under] as f32 > neither[under] as f32 + 15.0, "the roofed floor filled: {} against {}", fill[under], neither[under]);
    assert!(fill[open].abs_diff(neither[open]) <= 4, "the open floor as Bounce Light has it: {} against {}", fill[open], neither[open]);
}

/// Under an awning ([`awning`]) with Traced Light `gi`: the most a row's
/// blue spreads, the most a pixel moved from one frame to the next, how
/// many moved by more than 4 of how many, and the rows' blue.
struct Awning {
    spread: f32,
    most: u8,
    moved: usize,
    n: usize,
    blue: Vec<f32>,
}

/// Freeport's gate of a morning: a wall (z 0, facing +z) with an awning
/// jutting out over it (y 6, out to z 3); under it a spot on the wall sees
/// the less of the sky overhead the nearer the awning, and Painted Fill
/// fills it the more. The sun (travelling +x) on the ground before the wall,
/// not on the wall; the wall's painted light blue, as the PS2 painted that
/// wall by the gate's violet braziers. The awning is the same all along x,
/// so each of the wall's rows under it is one light: what spreads along a
/// row is noise.
fn awning(gi: Gi) -> Option<Awning> {
    let none = |_: i32| None;
    let (d, q, mut r) = setup(Some(gi))?;
    let s = HALF;
    let mut wall = quad([Vec3::new(-s, 0.0, 0.0), Vec3::new(-s, 12.0, 0.0), Vec3::new(s, 12.0, 0.0), Vec3::new(s, 0.0, 0.0)], Vec3::Z, layer([220, 200, 180, 255]));
    wall.color = vec![[0.1, 0.2, 0.55, 1.0]; 4];
    let canopy = quad([Vec3::new(-s, 6.0, 0.0), Vec3::new(-s, 6.0, 3.0), Vec3::new(s, 6.0, 3.0), Vec3::new(s, 6.0, 0.0)], Vec3::NEG_Y, layer([220, 220, 220, 255]));
    let models: Vec<_> = [floor(), wall, canopy].iter().map(|m| r.upload(&d, &q, m, &[Mat4::IDENTITY.to_cols_array_2d()], &none)).collect();
    let draws: Vec<Draw> = models.iter().map(Draw::Model).collect();
    let eye = Vec3::new(0.0, 3.0, 9.0);
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
    let vp = proj * glam::camera::rh::view::look_at_mat4(eye, Vec3::new(0.0, 3.0, 0.0), Vec3::Y);
    let v = View { view_proj: vp, eye, ..view(Vec3::splat(0.45), 0.15) };
    // a still view's time to gather all it holds (the sky seen overhead, 256
    // frames)
    let before = frames(&d, &q, &mut r, &v, &draws, 320);
    let after = frames(&d, &q, &mut r, &v, &draws, 1);
    // the wall's pixel at (x, y)
    let at = |x: f32, y: f32| {
        let c = vp * Vec3::new(x, y, 0.0).extend(1.0);
        let (u, w) = (c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
        ((w * SIZE as f32) as usize * SIZE as usize + (u * SIZE as f32) as usize) * 4
    };
    // under the awning, each row's spread of blue from x −5 to 5 (one light,
    // so what spreads is noise), its mean, and one frame's change there
    let mut a = Awning { spread: 0.0, most: 0, moved: 0, n: 0, blue: Vec::new() };
    for k in 0..10 {
        let y = 1.5 + 0.45 * k as f32;
        let row: Vec<usize> = (0..=40).map(|i| at(-5.0 + 0.25 * i as f32, y)).collect();
        let blue: Vec<f32> = row.iter().map(|&p| after[p + 2] as f32).collect();
        let mean = blue.iter().sum::<f32>() / blue.len() as f32;
        let sd = (blue.iter().map(|b| (b - mean) * (b - mean)).sum::<f32>() / blue.len() as f32).sqrt();
        a.spread = a.spread.max(sd);
        a.blue.push(mean);
        for &p in &row {
            let m = (0..3).map(|c| before[p + c].abs_diff(after[p + c])).max().unwrap_or(0);
            a.most = a.most.max(m);
            a.moved += (m > 4) as usize;
            a.n += 1;
        }
    }
    Some(a)
}

#[test]
fn painted_fill_under_an_awning_is_even_and_holds_still() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(fill) = awning(Gi::with(GiMode::Bounce).dark(Dark::Fill)) else { return };
    let Some(neither) = awning(Gi::with(GiMode::Bounce)) else { return };
    for (name, a) in [("fill", &fill), ("neither", &neither)] {
        let rows: Vec<String> = a.blue.iter().map(|b| format!("{b:.0}")).collect();
        eprintln!("{name}: rows' blue {}; the most a row spreads {:.1}; one frame: {} of {} pixels moved by more than 4, at most {}", rows.join(" "), a.spread, a.moved, a.n, a.most);
    }
    // the fill there: the rows near the awning bluer than without it
    assert!(fill.blue[9] > neither.blue[9] + 10.0, "filled under the awning: {:.0} against {:.0}", fill.blue[9], neither.blue[9]);
    // the grains a frame's one ray leaves in a spot's share of the sky seen
    // overhead, which the fill's darkness steepens, gathered out: the fill as
    // even as the light without it, and still. Gathered over the light's 24
    // frames a row spread by 15.5 (without the fill 0.9), 22 of 410 pixels
    // moved by more than 4 and one by 20, and the top row stood at 103 for
    // its 50 here
    assert!(fill.spread <= neither.spread + 1.5, "the fill under the awning mottled: a row's blue spread by {:.1} (without it {:.1})", fill.spread, neither.spread);
    assert!(fill.most <= 12, "a pixel under the awning sparkled from one frame to the next: moved by {}", fill.most);
    assert!(fill.moved * 50 < fill.n, "{} of {} pixels under the awning moved by more than 4 from one frame to the next", fill.moved, fill.n);
}

#[test]
fn torches_only_take_the_lamp_further_and_leave_the_day() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    // a lamp in the middle of a roofed floor, its own reach 8
    let lamp = render::PointLight { at: Vec3::new(0.0, 3.0, 0.0), range: 8.0, color: Vec3::splat(0.6), fixed: false, over_bake: false, key: 7 };
    let night = View { lights: Some(Lights::new(&[lamp])), ..view(Vec3::ZERO, 0.05) };
    let all = [roof(-400.0, 400.0, HALF + 1.0)];
    let torches = Gi::with(GiMode::Bounce).dark(Dark::Torches);
    let Some(neither) = scene(Gi::with(GiMode::Bounce), &night, &all, 32) else { return };
    let Some(lit) = scene(torches, &night, &all, 32) else { return };
    let (near, far) = (pixel(4.0, 0.0), pixel(12.0, 0.0));
    eprintln!("neither near {} far {}; torches near {} far {}", neither[near], neither[far], lit[near], lit[far]);
    assert!(lit[near] as f32 > neither[near] as f32 + 20.0, "brighter by the lamp: {} against {}", lit[near], neither[near]);
    assert!(lit[far] as f32 > neither[far] as f32 + 20.0, "past the lamp's own reach: {} against {}", lit[far], neither[far]);
    // by day in the open, the same lamp: as Bounce Light has it (the eye
    // outdoors, the lamp the game's)
    let day = View { lights: Some(Lights::new(&[lamp])), ..view(Vec3::splat(0.45), 0.15) };
    let Some(a) = scene(Gi::with(GiMode::Bounce), &day, &[], 32) else { return };
    let Some(b) = scene(torches, &day, &[], 32) else { return };
    let worst = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
    assert!(worst <= 3, "the open day unchanged, off by {worst}");
}

/// By night indoors the personal light took Torches Only's boost (Guk's
/// lamps x2, reach x2) and lit the whole room from the player outward
/// (jibrish, 2026-12-08): the same light as a lamp and as the personal light, in a
/// roofed room under Torches Only. The lamp reaches past its own range; the
/// personal light keeps the game's strength, reach and exposure, as without
/// Dark Places.
#[test]
fn torches_only_leave_the_personal_light_the_games() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (at, range, color) = (Vec3::new(0.0, 3.0, 0.0), 8.0, Vec3::splat(0.6));
    let lamp = render::PointLight { at, range, color, fixed: false, over_bake: false, key: 7 };
    let base = view(Vec3::ZERO, 0.05);
    let as_lamp = View { lights: Some(Lights::new(&[lamp])), ..base };
    let as_own = View { point: Some((at, range, color)), ..base };
    let all = [roof(-400.0, 400.0, HALF + 1.0)];
    let torches = Gi::with(GiMode::Bounce).dark(Dark::Torches);
    let Some(lamp_lit) = scene(torches, &as_lamp, &all, 32) else { return };
    let Some(own) = scene(torches, &as_own, &all, 32) else { return };
    let Some(dark) = scene(torches, &base, &all, 32) else { return };
    let Some(own_plain) = scene(Gi::with(GiMode::Bounce), &as_own, &all, 32) else { return };
    let (near, far) = (pixel(4.0, 0.0), pixel(12.0, 0.0));
    eprintln!(
        "torches: lamp near {} far {}; personal near {} far {}; none near {} far {}; personal without Dark Places near {} far {}",
        lamp_lit[near], lamp_lit[far], own[near], own[far], dark[near], dark[far], own_plain[near], own_plain[far]
    );
    assert!(own[near] as f32 > dark[near] as f32 + 10.0, "the personal light still lights round it: {} against {}", own[near], dark[near]);
    assert!(lamp_lit[far] as f32 > own[far] as f32 + 20.0, "a lamp boosted past its reach, the personal light not: {} against {}", lamp_lit[far], own[far]);
    assert!(own[far].abs_diff(dark[far]) <= 4, "nothing of the personal light past its own reach: {} against {}", own[far], dark[far]);
    // nor the torches' raised exposure: as bright round the player as without
    // Dark Places (before, 176 against 103: the room washed out)
    assert!(own[near].abs_diff(own_plain[near]) <= 4, "the personal light as without Dark Places: {} against {}", own[near], own_plain[near]);
}

#[test]
fn dark_places_shares_see_a_roof_and_a_boxs_foot_and_the_eye_goes_indoors() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let v = view(Vec3::ZERO, 0.5);
    // the debug view: red the share of rays that ran clear, green the sky
    // seen overhead, blue how far the eye is indoors
    let mut g = Gi::with(GiMode::Bounce).dark(Dark::Fill);
    g.debug = 3;
    let b = cube(Vec3::new(0.0, 1.0, 0.0), 1.0);
    let Some(open) = scene(g, &v, std::slice::from_ref(&b), 32) else { return };
    let Some(roofed) = scene(g, &v, &[b, roof(-400.0, 400.0, HALF + 1.0)], 32) else { return };
    let (foot, floor) = (pixel(1.3, 0.0), pixel(-14.0, 12.0));
    let at = |px: &[u8], k: usize| [px[k], px[k + 1], px[k + 2]];
    eprintln!("open: floor {:?} foot {:?}; roofed: floor {:?}", at(&open, floor), at(&open, foot), at(&roofed, floor));
    let (o, r) = (at(&open, floor), at(&roofed, floor));
    assert!(o[0] > 230 && o[1] > 230 && o[2] < 25, "the open floor clear, under the sky, the eye outdoors: {o:?}");
    assert!(r[1] < 25 && r[2] > 230, "under the roof no sky, the eye indoors: {r:?}");
    assert!((open[foot] as f32) < o[0] as f32 - 30.0, "a box's foot less clear: {} against {}", open[foot], o[0]);
}

/// A closed room, `h` its half size round `c`: its six faces toward its
/// middle, pale.
fn room(c: Vec3, h: Vec3) -> Vec<esf::Model> {
    let mut faces = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let corner = |sa: f32, sb: f32| {
                let mut p = c;
                p[axis] += sign * h[axis];
                p[a] += sa * h[a];
                p[b] += sb * h[b];
                p
            };
            let mut n = Vec3::ZERO;
            n[axis] = -sign;
            faces.push(quad([corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0)], n, layer([200, 190, 170, 255])));
        }
    }
    faces
}

/// Each 8-column band's mean (of the three channels) over the picture's rows
/// `rows` (fractions of its height).
fn bands(px: &[u8], rows: (f32, f32)) -> Vec<f32> {
    let (y0, y1) = ((SIZE as f32 * rows.0) as u32, (SIZE as f32 * rows.1) as u32);
    (0..SIZE / 8)
        .map(|k| {
            let mut sum = 0.0;
            let mut n = 0.0;
            for y in y0..y1 {
                for x in k * 8..k * 8 + 8 {
                    let i = ((y * SIZE + x) * 4) as usize;
                    sum += (px[i] as f32 + px[i + 1] as f32 + px[i + 2] as f32) / 3.0;
                    n += 1.0;
                }
            }
            sum / n
        })
        .collect()
}

/// The scene drawn from `look(0)` until its light has gathered, then turned
/// at once by `yaw` degrees (a quick turn at a low frame rate): the bands of
/// the first frame after the turn, the next, and the turned view settled.
#[allow(clippy::type_complexity)]
fn turned(d: &wgpu::Device, q: &wgpu::Queue, r: &mut Renderer, look: &dyn Fn(f32) -> View, draws: &[Draw], yaw: f32, rows: (f32, f32)) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    frames(d, q, r, &look(0.0), draws, 30);
    let first = frames(d, q, r, &look(yaw), draws, 1);
    let next = frames(d, q, r, &look(yaw), draws, 1);
    let settled = frames(d, q, r, &look(yaw), draws, 30);
    (bands(&first, rows), bands(&next, rows), bands(&settled, rows))
}

/// The worst band's difference from the settled view's, as its share.
fn worst(a: &[f32], settled: &[f32]) -> f32 {
    a.iter().zip(settled).map(|(a, b)| (a - b).abs() / b.max(1.0)).fold(0.0f32, f32::max)
}

fn show(v: &[f32]) -> String {
    v.iter().map(|x| format!("{x:.0}")).collect::<Vec<_>>().join(" ")
}

/// Freeport's docks by night (jibrish, 2026-12-08: "the full right or left
/// half when turning", a dark side coming in with every turn): open sand
/// under a night sky, a lamp to one side, no sun. The camera turns half its
/// view at once, as a quick turn does at twenty frames a second; the half
/// that comes into view has nothing traced for it. The sky's light overhead
/// stood in for it, dimmed to less than half of what the open sand gathers
/// from the whole sky, so the new half came in dark for a frame each time.
/// It takes the frame's light for a surface facing its way.
#[test]
fn bounce_light_lights_what_a_quick_turn_brings_into_view_by_night() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    let Some((d, q, mut r)) = setup(Some(Gi::with(GiMode::Bounce))) else { return };
    let sand = layer([210, 180, 130, 255]);
    let s = 200.0;
    let ground = quad([Vec3::new(-s, 0.0, -s), Vec3::new(-s, 0.0, s), Vec3::new(s, 0.0, s), Vec3::new(s, 0.0, -s)], Vec3::Y, sand);
    let mut models = vec![ground];
    // a few crates and a wall about, as the docks have
    for (x, z) in [(-6.0, -10.0), (5.0, -14.0), (12.0, -6.0), (-12.0, -4.0), (9.0, 2.0)] {
        models.push(cube(Vec3::new(x, 1.0, z), 1.0));
    }
    models.push(quad([Vec3::new(-20.0, 0.0, -24.0), Vec3::new(-20.0, 5.0, -24.0), Vec3::new(20.0, 5.0, -24.0), Vec3::new(20.0, 0.0, -24.0)], Vec3::Z, layer([180, 160, 140, 255])));
    let uploaded: Vec<_> = models.iter().map(|m| r.upload(&d, &q, m, &[Mat4::IDENTITY.to_cols_array_2d()], &none)).collect();
    let draws: Vec<Draw> = uploaded.iter().map(Draw::Model).collect();
    let lamp = render::PointLight { at: Vec3::new(-5.0, 2.5, -3.0), range: 9.0, color: Vec3::new(1.0, 0.75, 0.45), fixed: true, over_bake: false, key: 1 };
    let eye = Vec3::new(0.0, 4.0, 6.0);
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
    // looking −z and down 25°, turned `yaw` degrees to the right (+x)
    let look = |yaw: f32| {
        let (s, c) = yaw.to_radians().sin_cos();
        let (ds, dc) = 25f32.to_radians().sin_cos();
        let v = glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::new(s * dc, -ds, -c * dc), Vec3::Y);
        View {
            view_proj: proj * v,
            eye,
            sun: Vec3::ZERO,
            sun_dir: Vec3::new(0.3, 0.9, 0.2).normalize(),
            ambient: Vec3::new(0.32, 0.3, 0.42),
            clear: Vec3::new(0.25, 0.18, 0.55),
            lights: Some(Lights::new(&[lamp])),
            ..View::daylight(proj * v)
        }
    };
    // the rows of the ground (the top quarter is the sky and the far wall)
    let (first, next, settled) = turned(&d, &q, &mut r, &look, &draws, 45.0, (0.3, 1.0));
    eprintln!("turned  {}\nnext    {}\nsettled {}", show(&first), show(&next), show(&settled));
    assert!(settled.iter().all(|&x| x > 6.0), "the sand lit by the night sky: {}", show(&settled));
    let (w1, w2) = (worst(&first, &settled), worst(&next, &settled));
    assert!(w1 < 0.15, "the turned frame against the settled: off by {:.0}% in a band\nturned  {}\nsettled {}", w1 * 100.0, show(&first), show(&settled));
    assert!(w2 < 0.15, "the frame after the turn against the settled: off by {:.0}% in a band\nnext    {}\nsettled {}", w2 * 100.0, show(&next), show(&settled));
}

/// A room by day lit through a slit in its roof (jibrish, 2026-12-09:
/// speckles, flicker and shadows that move in one spot, every lighting option
/// on): the sun lights a strip of the floor, and the rest of the room only by
/// what bounces off that strip, which a texel's one ray meets now and then and
/// then many times brighter than the room (a long tail). The view held still,
/// its light alone (debug view 1): settled, each pixel holds still from frame
/// to frame and the walls are even, not speckled; and the light it settles to
/// is the room's (`settled_light`, the mean, within a little of what the
/// frames before the change gathered).
#[test]
fn bounce_light_in_a_room_lit_through_a_slit_holds_still() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    let mut gi = Gi::with(GiMode::Bounce);
    gi.debug = 1;
    let Some((d, q, mut r)) = setup(Some(gi)) else { return };
    let mut models = room(Vec3::new(0.0, 3.0, 0.0), Vec3::new(8.0, 3.0, 8.0));
    // the roof (the +y face) in two halves either side of a slit 1.2 wide
    models.remove(3);
    let plaster = layer([200, 190, 170, 255]);
    models.push(quad([Vec3::new(-8.0, 6.0, -8.0), Vec3::new(-8.0, 6.0, 8.0), Vec3::new(-0.6, 6.0, 8.0), Vec3::new(-0.6, 6.0, -8.0)], Vec3::NEG_Y, plaster.clone()));
    models.push(quad([Vec3::new(0.6, 6.0, -8.0), Vec3::new(0.6, 6.0, 8.0), Vec3::new(8.0, 6.0, 8.0), Vec3::new(8.0, 6.0, -8.0)], Vec3::NEG_Y, plaster));
    let uploaded: Vec<_> = models.iter().map(|m| r.upload(&d, &q, m, &[Mat4::IDENTITY.to_cols_array_2d()], &none)).collect();
    let draws: Vec<Draw> = uploaded.iter().map(Draw::Model).collect();
    // from a corner, across the room to the far wall and the floor before it
    let eye = Vec3::new(-6.5, 2.5, 6.5);
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
    let look = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(4.0, 1.5, -4.0), Vec3::Y);
    let mut v = View { view_proj: proj * look, eye, ..view(Vec3::splat(0.9), 0.4) };
    v.sun_dir = Vec3::new(0.1, -1.0, 0.15).normalize();
    frames(&d, &q, &mut r, &v, &draws, 48);
    let shots: Vec<Vec<u8>> = (0..16).map(|_| frames(&d, &q, &mut r, &v, &draws, 1)).collect();
    let luma = |p: &[u8]| (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0;
    let n = (SIZE * SIZE) as usize;
    // each pixel's largest one-frame change, and the frames' mean picture
    let mut most = vec![0.0f32; n];
    let mut mean = vec![0.0f32; n];
    for (k, s) in shots.iter().enumerate() {
        for i in 0..n {
            let y = luma(&s[i * 4..i * 4 + 3]);
            mean[i] += y / shots.len() as f32;
            if k > 0 {
                most[i] = most[i].max((y - luma(&shots[k - 1][i * 4..i * 4 + 3])).abs());
            }
        }
    }
    // a speck: a pixel of the last frame off the 3 × 3 round it (their median) by more than 10
    let last = &shots[shots.len() - 1];
    let mut specks = 0;
    for y in 1..SIZE as usize - 1 {
        for x in 1..SIZE as usize - 1 {
            let mut round: Vec<f32> = (0..9).map(|k| luma(&last[((y + k / 3 - 1) * SIZE as usize + x + k % 3 - 1) * 4..][..3])).collect();
            round.sort_by(f32::total_cmp);
            if (luma(&last[(y * SIZE as usize + x) * 4..][..3]) - round[4]).abs() > 10.0 {
                specks += 1;
            }
        }
    }
    let over = |by: f32| most.iter().filter(|&&m| m > by).count();
    let worst = most.iter().fold(0.0f32, |a, &b| a.max(b));
    let lit = mean.iter().sum::<f32>() / n as f32;
    eprintln!("room by a slit: moved by more than 4: {}, 8: {}, 16: {} of {n}, at most {worst:.0}; specks {specks}; mean {lit:.2}", over(4.0), over(8.0), over(16.0));
    assert!(lit > 6.0, "the room lit by what bounces off the sunlit strip: mean {lit:.2}");
    assert!(over(8.0) * 200 < n, "{} pixels moved by more than 8 from one frame to the next", over(8.0));
    assert!(specks * 200 < n, "{specks} specks in a settled frame");
}

/// Klick'Anon's halls (jibrish, 2026-12-08: in first person "a big square
/// shadow moving around" as he turned): a closed room lit by a dim lamp, the
/// day outside. The camera turns half its view at once; the sky's light
/// overhead, many times the room's own, lit the half that came into view.
/// It takes the room's light for a surface facing its way.
#[test]
fn bounce_light_lights_what_a_quick_turn_brings_into_view_in_a_closed_room() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let none = |_: i32| None;
    let Some((d, q, mut r)) = setup(Some(Gi::with(GiMode::Bounce))) else { return };
    let faces: Vec<_> = room(Vec3::new(0.0, 3.0, 0.0), Vec3::new(8.0, 3.0, 8.0)).iter().map(|m| r.upload(&d, &q, m, &[Mat4::IDENTITY.to_cols_array_2d()], &none)).collect();
    let draws: Vec<Draw> = faces.iter().map(Draw::Model).collect();
    let lamp = render::PointLight { at: Vec3::new(0.0, 4.5, -2.0), range: 14.0, color: Vec3::new(0.45, 0.36, 0.25), fixed: true, over_bake: false, key: 1 };
    let eye = Vec3::new(0.0, 2.0, 4.0);
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
    let look = |yaw: f32| {
        let (s, c) = yaw.to_radians().sin_cos();
        let v = glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::new(s, 0.0, -c), Vec3::Y);
        let mut v = View { view_proj: proj * v, eye, ..view(Vec3::splat(0.6), 0.5) };
        v.lights = Some(Lights::new(&[lamp]));
        v
    };
    let (first, next, settled) = turned(&d, &q, &mut r, &look, &draws, 45.0, (0.25, 0.75));
    eprintln!("turned  {}\nnext    {}\nsettled {}", show(&first), show(&next), show(&settled));
    assert!(settled.iter().all(|&x| x > 8.0), "the room lit by its lamp: {}", show(&settled));
    let (w1, w2) = (worst(&first, &settled), worst(&next, &settled));
    assert!(w1 < 0.2, "the turned frame against the settled: off by {:.0}% in a band\nturned  {}\nsettled {}", w1 * 100.0, show(&first), show(&settled));
    assert!(w2 < 0.2, "the frame after the turn against the settled: off by {:.0}% in a band\nnext    {}\nsettled {}", w2 * 100.0, show(&next), show(&settled));
}

/// A wall standing on the floor from z 0 on (x 1, 10 high) and a lamp just
/// off its end, 1 to its side and 0.5 before it: the end's shadow on the
/// floor runs out along z = 0.5 x - 0.5, lit before it, dark behind the wall.
/// A point light's edge is a pixel or two wide all the way out; a flame's
/// ball (`rtgi.wgsl`'s `LAMP_SIZE`) widens it the farther from the wall's
/// end (Guk's lanterns hung by edges and openings cast their straight lines
/// across whole rooms, 2026-12-09).
fn edge_scene(lamp_fixed: bool, n: u32) -> Option<(Vec<u8>, Vec<u8>)> {
    let (d, q, mut r) = setup(Some(Gi::with(GiMode::Bounce)))?;
    r.set_light_shadows(&d, true);
    let none = |_: i32| None;
    let wall = quad([Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 10.0, 0.0), Vec3::new(1.0, 10.0, 400.0), Vec3::new(1.0, 0.0, 400.0)], Vec3::NEG_X, layer([255; 4]));
    let models = [r.upload(&d, &q, &floor(), &[Mat4::IDENTITY.to_cols_array_2d()], &none), r.upload(&d, &q, &wall, &[Mat4::IDENTITY.to_cols_array_2d()], &none)];
    let draws: Vec<Draw> = models.iter().map(Draw::Model).collect();
    let lamp = render::PointLight { at: Vec3::new(0.0, 1.0, -0.5), range: 30.0, color: Vec3::splat(0.9), fixed: lamp_fixed, over_bake: false, key: 3 };
    let night = View { lights: Some(Lights::new(&[lamp])), ..view(Vec3::ZERO, 0.0) };
    let a = frames(&d, &q, &mut r, &night, &draws, n);
    assert!(r.lamps_traced(), "Light Shadows traced");
    let b = frames(&d, &q, &mut r, &night, &draws, 1);
    Some((a, b))
}

/// The pixels across the shadow's edge at `x` (z from 0 to 10) that are
/// between a fifth and four fifths of the way from the dark side to the lit
/// one; and the lit and dark sides' red.
fn edge_width(px: &[u8], x: f32) -> (usize, f32, f32) {
    let row: Vec<f32> = (0..=64).map(|k| px[pixel(x, k as f32 * 10.0 / 64.0)] as f32).collect();
    let lit = row[..8].iter().cloned().fold(0.0, f32::max);
    let dark = row[row.len() - 8..].iter().cloned().fold(255.0, f32::min);
    let (lo, hi) = (dark + 0.2 * (lit - dark), dark + 0.8 * (lit - dark));
    let between: Vec<usize> = (0..=64).filter(|&k| row[k] > lo && row[k] < hi).map(|k| pixel(x, k as f32 * 10.0 / 64.0)).collect();
    let mut cols: Vec<usize> = between.iter().map(|p| p / 4 / SIZE as usize).collect();
    cols.dedup();
    (cols.len(), lit, dark)
}

#[test]
fn a_lamps_shadow_edge_fades_by_its_flames_size_and_holds_still() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((soft, next)) = edge_scene(true, 48) else { return };
    let Some((sharp, _)) = edge_scene(false, 48) else { return };
    let (w_soft, lit, dark) = edge_width(&soft, 9.0);
    let (w_sharp, lit_s, dark_s) = edge_width(&sharp, 9.0);
    let (moved, _) = change(&soft, &next, 8);
    eprintln!("edge at x 9: fixed lamp {w_soft} px (lit {lit} dark {dark}); light of the moment {w_sharp} px (lit {lit_s} dark {dark_s}); next frame {moved} px moved by more than 8");
    assert!(lit > dark + 60.0, "the wall still shadows the floor: lit {lit} dark {dark}");
    assert!(w_sharp <= 3, "a light of the moment's own ray: a sharp edge, {w_sharp} px");
    assert!(w_soft >= 6, "the fixed lamp's edge fades over its flame's width: {w_soft} px");
    assert!(moved == 0, "the edge holds still: {moved} px moved by more than 8");
}

/// The whole picture's mean (of the three channels).
fn mean(px: &[u8]) -> f32 {
    px.chunks(4).map(|p| (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0).sum::<f32>() / (px.len() / 4) as f32
}

/// A room lit by a lamp under Torches Only, with Light Shadows, and a dark
/// room over its ceiling, the camera looking at the character's head from
/// `path`'s places one after another at sixty frames a second, told where it
/// looks from (`Renderer::set_camera_focus`) or not; each frame's picture.
fn ceiling_path(focus: bool, path: &[(Vec3, u32)]) -> Option<Vec<Vec<u8>>> {
    let none = |_: i32| None;
    let (d, q, mut r) = setup(Some(Gi::with(GiMode::Bounce).dark(Dark::Torches)))?;
    r.set_light_shadows(&d, true);
    let mut models = room(Vec3::new(0.0, 3.0, 0.0), Vec3::new(8.0, 3.0, 8.0));
    models.extend(room(Vec3::new(0.0, 9.0, 0.0), Vec3::new(8.0, 3.0, 8.0)));
    let gpu: Vec<_> = models.iter().map(|m| r.upload(&d, &q, m, &[Mat4::IDENTITY.to_cols_array_2d()], &none)).collect();
    let draws: Vec<Draw> = gpu.iter().map(Draw::Model).collect();
    let lamp = render::PointLight { at: Vec3::new(0.0, 3.0, -4.0), range: 6.0, color: Vec3::new(0.5, 0.4, 0.25), fixed: true, over_bake: false, key: 1 };
    let head = Vec3::new(0.0, 1.5, 0.0);
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.1, 800.0);
    r.set_camera_focus(focus.then_some(head));
    let mut out = Vec::new();
    let mut t = 0u32;
    for &(eye, n) in path {
        let v = glam::camera::rh::view::look_at_mat4(eye, head, Vec3::Y);
        let mut v = View { view_proj: proj * v, eye, ..view(Vec3::ZERO, 0.05) };
        v.lights = Some(Lights::new(&[lamp]));
        for _ in 0..n {
            t += 1;
            r.scroll_time = Some(t as f32 / 60.0);
            out.push(render::capture(&d, &q, &mut r, SIZE, SIZE, &v, &draws, None));
        }
    }
    Some(out)
}

/// Icetomb's altar room (jibrish, 2026-12-09: "shadows doing the flicker
/// thing", "a lot on orb or sky"): his far camera went up through the
/// room's icy ceiling, which the camera's sweep does not meet, and came
/// back. Over the ceiling the eye took the dark place there for its own,
/// and back in the room the room came back far too bright, settling over
/// most of a second (85% over in his room). Told where the camera looks
/// from, the eye holds while the ceiling stands between: after the frame
/// that comes back (the light's history taken again, as after any cut) the
/// room is as it was. Told nothing, it is as before (here 22% over for half
/// a second, the scene's check that it shows the flash). With the camera in
/// the room, where nothing stands between, the focus changes not a pixel.
#[test]
fn torches_only_room_comes_back_as_it_was_after_the_camera_goes_through_its_ceiling() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (inside, above) = (Vec3::new(0.0, 4.5, 6.0), Vec3::new(0.0, 8.0, 6.0));
    // three seconds in the room (the eye settled from its start), a second
    // over its ceiling, a second back
    let path = [(inside, 180), (above, 60), (inside, 60)];
    let Some(fixed) = ceiling_path(true, &path) else { return };
    let Some(before) = ceiling_path(false, &path) else { return };
    let settled = mean(&fixed[179]);
    let back = |v: &[Vec<u8>]| v[241..].iter().map(|p| mean(p)).collect::<Vec<_>>();
    let (b, b0) = (back(&fixed), back(&before));
    let worst = |v: &[f32]| v.iter().map(|x| (x - settled).abs() / settled).fold(0.0f32, f32::max);
    let show = |v: &[f32]| v.iter().step_by(4).map(|x| format!("{x:.0}")).collect::<Vec<_>>().join(" ");
    eprintln!("settled {settled:.1}; back in the room, every fourth frame after the first:\nfixed  {}\nbefore {}", show(&b), show(&b0));
    assert!(settled > 8.0, "the room lit by its lamp: {settled:.1}");
    // the camera in the room: the focus changes nothing
    let same = fixed[..180].iter().zip(&before[..180]).map(|(a, b)| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0)).max().unwrap_or(0);
    assert_eq!(same, 0, "with nothing between the camera and its focus, the picture as before");
    assert!(worst(&b0) > 0.15, "this scene shows the flash: off by {:.0}%\nbefore {}", worst(&b0) * 100.0, show(&b0));
    assert!(worst(&b) < 0.03, "the room back as it was: off by {:.1}%\nfixed  {}", worst(&b) * 100.0, show(&b));
}

/// The eye holds two seconds at most (`rtgi.wgsl`'s `HOLD_MOST`): a far
/// camera that stays over a low ceiling, still seeing the room through it,
/// goes on seeing that, and the eye takes it as it did before. Four seconds
/// over the ceiling: back in the room, the light is as it was without the
/// focus, within a little (the two seconds' hold behind it).
#[test]
fn the_eye_holds_two_seconds_at_most_while_the_camera_is_cut_off() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (inside, above) = (Vec3::new(0.0, 4.5, 6.0), Vec3::new(0.0, 8.0, 6.0));
    let path = [(inside, 180), (above, 240), (inside, 1)];
    let Some(fixed) = ceiling_path(true, &path) else { return };
    let Some(before) = ceiling_path(false, &path) else { return };
    let settled = mean(&fixed[179]);
    let (back, back_before) = (mean(&fixed[420]), mean(&before[420]));
    eprintln!("settled {settled:.1}; back after four seconds over the ceiling {back:.1}, without the focus {back_before:.1}");
    assert!(back > settled * 1.1, "after the hold the eye took the other side: {back:.1} against settled {settled:.1}");
    assert!((back - back_before).abs() < back_before * 0.1, "as without the focus, within a little: {back:.1} against {back_before:.1}");
}

/// Bounce Light keeps the shadows Ray Tracing alone casts: a fire's by
/// someone it burns beside (in the room their body may move in, not in the
/// body), the sun's by a thing low over the floor, and the personal light's
/// on the ground under the body it rides over. Each place against its like
/// across the light, where nothing stands.
#[test]
fn bounce_light_keeps_the_shadows_of_things_near_their_light_or_their_floor() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((d, q, mut r)) = setup(Some(Gi::with(GiMode::Bounce))) else { return };
    r.set_light_shadows(&d, true);
    assert!(r.lamps_traced());
    let mut lit = |v: View, m: &esf::Model, shade: f32, open: f32| {
        let f = r.upload(&d, &q, &floor(), &[render::IDENTITY], &|_| None);
        let m = r.upload(&d, &q, m, &[render::IDENTITY], &|_| None);
        let px = frames(&d, &q, &mut r, &v, &[Draw::Model(&f), Draw::Model(&m)], 60);
        let at = |x: f32| px[pixel(x, 0.0)] as f32;
        eprintln!("shade {} open {}", at(shade), at(open));
        at(shade) / at(open).max(1.0)
    };
    let body = |x: f32| {
        let mut m = cube(Vec3::new(x, 1.0, 0.0), 1.0);
        m.skinned = true;
        m
    };
    let night = |lights: Lights, point| View { sun_dir: Vec3::Y, lights: Some(lights), point, ..view(Vec3::ZERO, 0.02) };
    let fire = render::PointLight { at: Vec3::new(0.0, 3.0, 0.0), range: 20.0, color: Vec3::ONE, fixed: true, over_bake: false, key: 7 };
    let by_fire = lit(night(Lights::new(&[fire]), None), &body(3.0), 6.0, -6.0);
    assert!(by_fire < 0.6, "a fire beside a body: {by_fire}");
    let own = lit(night(Lights::default(), Some((Vec3::new(0.0, 3.2, 0.0), 20.0, Vec3::ONE))), &body(0.0), 1.8, 5.0);
    assert!(own < 0.6, "the ground under the personal light's own body: {own}");
    let s = 6.0;
    let mat = quad([Vec3::new(-s, 0.45, -s), Vec3::new(-s, 0.45, s), Vec3::new(0.0, 0.45, s), Vec3::new(0.0, 0.45, -s)], Vec3::Y, layer([255; 4]));
    let v = View { sun_dir: Vec3::new(1.0, -0.6, 0.0).normalize(), ..view(Vec3::splat(0.6), 0.05) };
    let sun = lit(v, &mat, 0.3, 6.0);
    assert!(sun < 0.7, "a thing low over the floor by day: {sun}");
}
