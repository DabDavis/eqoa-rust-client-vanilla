//! Ray Tracing (`render::rt`): Sun Shadows traced instead of drawn into the
//! map, the same scenes as `sun_shadows.rs` (a box over a floor seen from
//! above, the sun at 45°, its light travelling +x and down, so the box's
//! shadow lands on the floor beside it, x 1 to 5).
//!
//! - The shadow is there (ambient alone) and the open floor is lit exactly
//!   as Dynamic Lighting alone lights it: near the origin and out at
//!   Freeport's x 25,300; as a model and as a zone's group; and no cascade
//!   is drawn (the map's draw calls 0), the instances traced through counted.
//! - A cut-out group member casts its shape (its texture's mask), a skinned
//!   model casts where its palette puts it, a ceiling casts and the
//!   underside of a thin thing does not shadow its own top.
//! - No shadow while the sun is under the horizon; Ray Tracing turned off
//!   again shadows through the map as before.
//!
//! Needs an adapter that traces rays (ray queries: Vulkan or Metal on a
//! recent card); without one it says so and passes.

use glam::{Mat4, Vec3};
use render::{Draw, GroupPart, Lights, Renderer, View};

const SIZE: u32 = 128;
const HALF: f32 = 20.0;
const FREEPORT: Vec3 = Vec3::new(25_300.0, 60.0, 15_700.0);

fn layer(texture: i32, blend: i32) -> esf::Layer {
    esf::Layer { flags: 0, texture, wrap: 1, blend, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

fn quad(c: [Vec3; 4], n: Vec3, alpha: f32, l: esf::Layer) -> esf::Model {
    let front = (c[1] - c[0]).cross(c[2] - c[0]).dot(n) > 0.0;
    let indices = if front { vec![0, 1, 2, 0, 2, 3] } else { vec![0, 2, 1, 0, 3, 2] };
    esf::Model {
        pos: c.iter().map(|p| p.to_array()).collect(),
        uv: vec![[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        normal: vec![n.to_array(); 4],
        color: vec![[0.0, 0.0, 0.0, alpha]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![l], indices, lod: None }],
        ..Default::default()
    }
}

fn floor(half: f32, alpha: f32) -> esf::Model {
    let s = half;
    quad([Vec3::new(-s, 0.0, -s), Vec3::new(-s, 0.0, s), Vec3::new(s, 0.0, s), Vec3::new(s, 0.0, -s)], Vec3::Y, alpha, layer(0, 0))
}

fn cube(c: Vec3, h: f32, l: esf::Layer) -> esf::Model {
    let mut m = esf::Model::default();
    let mut indices = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let mut n = Vec3::ZERO;
            n[axis] = sign;
            let (u, v) = (Vec3::new(n.y.abs() + n.z.abs(), n.x.abs(), 0.0), Vec3::new(0.0, n.z.abs(), n.x.abs() + n.y.abs()));
            let corners = [c + (n - u - v) * h, c + (n - u + v) * h, c + (n + u + v) * h, c + (n + u - v) * h];
            let q = quad(corners, n, 1.0, l.clone());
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

fn view(origin: Vec3, sun_dir: Vec3) -> View {
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
    let eye = origin + Vec3::new(0.0, HALF, 0.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, origin, Vec3::new(0.0, 0.0, -1.0));
    View { eye, sun: Vec3::X, sun_dir: sun_dir.normalize(), ambient: Vec3::splat(0.1), clear: Vec3::ZERO, lights: Some(Lights::default()), ..View::daylight(proj * v) }
}

const SUN45: Vec3 = Vec3::new(1.0, -1.0, 0.0);

fn pixel(x: f32, z: f32) -> (u32, u32) {
    let px = ((x / HALF) * 0.5 + 0.5) * SIZE as f32;
    let py = ((z / HALF) * 0.5 + 0.5) * SIZE as f32;
    (px as u32, py as u32)
}

fn at(origin: Vec3, m: Mat4) -> [[f32; 4]; 4] {
    (Mat4::from_translation(origin) * m).to_cols_array_2d()
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// A device that traces rays, as the game asks for one while Ray Tracing
/// is on (`packed::device_descriptor`).
fn gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance), ..Default::default() })) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    if !render::rt::supported(&adapter) {
        eprintln!("SKIP: {} does not trace rays", adapter.get_info().name);
        return None;
    }
    // the card it runs on (`WGPU_POWER_PREF=low`: a laptop's built-in one, an AMD Radeon here)
    eprintln!("GPU: {} ({:?})", adapter.get_info().name, adapter.get_info().backend);
    render::rt::set_wanted(true);
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
    assert!(render::rt::device_has(&device), "asked for while wanted");
    Some(Gpu { device, queue })
}

fn shot(g: &Gpu, r: &mut Renderer, view: &View, draws: &[Draw]) -> Vec<u8> {
    render::capture(&g.device, &g.queue, r, SIZE, SIZE, view, draws, None)
}

fn red(px: &[u8], (x, y): (u32, u32)) -> f32 {
    px[((y * SIZE + x) * 4) as usize] as f32 / 255.0
}

fn close(got: f32, want: f32) -> bool {
    (got - want).abs() <= 2.5 / 255.0
}

/// Dynamic Lighting on, Sun Shadows as `sun`, traced as `traced`.
fn renderer(g: &Gpu, sun: bool, traced: bool) -> Renderer {
    let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    r.set_dynamic_lighting(&g.device, true);
    r.set_sun_shadows(&g.device, sun);
    r.set_ray_tracing(&g.device, traced);
    assert_eq!(r.ray_tracing(), traced);
    r
}

const SHADE: (f32, f32) = (3.5, 0.0);
const OPEN: (f32, f32) = (-8.0, 0.0);
const LIT: f32 = 0.1 + std::f32::consts::FRAC_1_SQRT_2;

/// The open floor (all but the box `lo`..`hi` in the floor's x, z) of `on`
/// within a level of `off` (no acne, no stripes).
fn open_floor_worst(on: &[u8], off: &[u8], lo: (f32, f32), hi: (f32, f32)) -> u8 {
    let (lo, hi) = (pixel(lo.0, lo.1), pixel(hi.0, hi.1));
    let mut worst = 0u8;
    for y in 0..SIZE {
        for x in 0..SIZE {
            if (lo.0..=hi.0).contains(&x) && (lo.1..=hi.1).contains(&y) {
                continue;
            }
            let k = ((y * SIZE + x) * 4) as usize;
            worst = worst.max(on[k].abs_diff(off[k]));
        }
    }
    worst
}

#[test]
fn a_box_shadows_the_floor_beside_it_traced() {
    let Some(g) = gpu() else { return };
    let none = |_: i32| None;
    for origin in [Vec3::ZERO, FREEPORT] {
        for grouped in [false, true] {
            let frame = |sun: bool| {
                let mut r = renderer(&g, sun, true);
                let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[at(origin, Mat4::IDENTITY)], &none);
                let boxm = cube(Vec3::new(0.0, 3.0, 0.0), 1.0, layer(0, 0));
                let b = r.upload(&g.device, &g.queue, &boxm, &[at(origin, Mat4::IDENTITY)], &none);
                let grp = r.upload_group(&g.device, &g.queue, &[GroupPart { model: &boxm, instances: &[at(origin, Mat4::IDENTITY)], statics: &[], moves: false, baked: false }], &none);
                let d = if grouped { Draw::Group(&grp) } else { Draw::Model(&b) };
                let px = shot(&g, &mut r, &view(origin, SUN45), &[Draw::Model(&f), d]);
                (px, r.ray_traced(), r.sun_shadow_drawn())
            };
            let ((on, traced, drawn), (off, ..)) = (frame(true), frame(false));
            let p = |(x, z): (f32, f32)| pixel(x, z);
            assert!(close(red(&on, p(SHADE)), 0.1), "at {origin} (grouped {grouped}): the shadow, the ambient alone: {}", red(&on, p(SHADE)));
            assert!(close(red(&on, p(OPEN)), LIT), "at {origin} (grouped {grouped}): the open floor: {}", red(&on, p(OPEN)));
            assert!(close(red(&off, p(SHADE)), LIT), "the control at {origin}: Sun Shadows off light the shadow's place: {}", red(&off, p(SHADE)));
            let worst = open_floor_worst(&on, &off, (-2.0, -2.5), (6.0, 2.5));
            assert!(worst <= 1, "at {origin} (grouped {grouped}): the open floor off Dynamic Lighting's by {worst}");
            let traced = traced.expect("traced");
            assert_eq!(traced.instances, 2, "the floor and the box traced through: {traced:?}");
            assert_eq!(drawn, Some((0, 0)), "no cascade drawn");
        }
    }
}

/// A quad half see-through (its texture's right half clear) casts its left
/// half alone, through its mask: as a zone's member, as a model, and as a
/// skinned model (posed with the movers); the control, an opaque texture,
/// casts both.
#[test]
fn a_cut_out_casts_its_shape() {
    let Some(g) = gpu() else { return };
    let tex = |id: i32| {
        (id == 1 || id == 2).then(|| {
            let clear = if id == 1 { 0 } else { 255 };
            esf::Image { width: 2, height: 2, rgba: vec![255, 255, 255, 255, 255, 255, 255, clear, 255, 255, 255, 255, 255, 255, 255, clear].chunks(4).flat_map(|c| c.to_vec()).collect(), alpha: true }
        })
    };
    let card = |id, skinned: bool| {
        let mut m = quad([Vec3::new(-1.0, 3.0, -1.0), Vec3::new(-1.0, 3.0, 1.0), Vec3::new(1.0, 3.0, 1.0), Vec3::new(1.0, 3.0, -1.0)], Vec3::Y, 1.0, layer(id, 0));
        if skinned {
            m.bones = vec![[0, 255, 255, 255]; 4];
            m.weights = vec![[255, 0, 0, 0]; 4];
        }
        m
    };
    // 0 a group's member, 1 a model, 2 a skinned model
    let frame = |id, how: u8| {
        let mut r = renderer(&g, true, true);
        let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &|_| None);
        let model = card(id, how == 2);
        let c = r.upload(&g.device, &g.queue, &model, &[render::IDENTITY], &tex);
        if how == 2 {
            r.set_palette(&g.queue, &c, &[render::IDENTITY]);
        }
        let grp = r.upload_group(&g.device, &g.queue, &[GroupPart { model: &model, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }], &tex);
        let d = if how == 0 { Draw::Group(&grp) } else { Draw::Model(&c) };
        shot(&g, &mut r, &view(Vec3::ZERO, SUN45), &[Draw::Model(&f), d])
    };
    let (left, right) = (pixel(2.5, 0.0), pixel(3.6, 0.0));
    for how in [0, 1, 2] {
        let cut = frame(1, how);
        assert!(close(red(&cut, left), 0.1), "the opaque half's shadow ({how}): {}", red(&cut, left));
        assert!(red(&cut, right) > 0.7, "the clear half casts nothing ({how}): {}", red(&cut, right));
        let whole = frame(2, how);
        assert!(close(red(&whole, right), 0.1), "the control: an opaque card casts there ({how}): {}", red(&whole, right));
    }
}

/// A skinned box casts where its palette puts it (posed by the compute
/// pass): moved 8 toward −z, its shadow goes with it; the control, the
/// palette's identity, casts at z 0.
#[test]
fn a_skinned_model_casts_where_its_skin_puts_it() {
    let Some(g) = gpu() else { return };
    let none = |_: i32| None;
    let mut body = cube(Vec3::new(0.0, 3.0, 0.0), 1.0, layer(0, 0));
    body.bones = vec![[0, 255, 255, 255]; body.pos.len()];
    body.weights = vec![[255, 0, 0, 0]; body.pos.len()];
    body.skinned = true;
    let frame = |moved: bool| {
        let mut r = renderer(&g, true, true);
        let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &none);
        let b = r.upload(&g.device, &g.queue, &body, &[render::IDENTITY], &none);
        let m = if moved { Mat4::from_translation(Vec3::new(0.0, 0.0, -8.0)) } else { Mat4::IDENTITY };
        r.set_palette(&g.queue, &b, &[m.to_cols_array_2d()]);
        let px = shot(&g, &mut r, &view(Vec3::ZERO, SUN45), &[Draw::Model(&f), Draw::Model(&b)]);
        (px, r.ray_traced().expect("traced"))
    };
    let (moved, traced) = frame(true);
    assert!(close(red(&moved, pixel(3.5, -8.0)), 0.1), "the shadow under the moved body: {}", red(&moved, pixel(3.5, -8.0)));
    assert!(red(&moved, pixel(3.5, 0.0)) > 0.7, "none where it was: {}", red(&moved, pixel(3.5, 0.0)));
    assert_eq!(traced.posed, 1, "the body posed: {traced:?}");
    let (still, _) = frame(false);
    assert!(close(red(&still, pixel(3.5, 0.0)), 0.1), "the control: unmoved, at z 0: {}", red(&still, pixel(3.5, 0.0)));
}

/// A ceiling casts, and the underside of a thin thing 0.1 over its top
/// does not shadow that top; the pair's shadow is on the floor.
#[test]
fn a_ceiling_casts_and_an_underside_does_not() {
    let Some(g) = gpu() else { return };
    let none = |_: i32| None;
    let square = |y: f32, n: Vec3| quad([Vec3::new(-1.0, y, -1.0), Vec3::new(-1.0, y, 1.0), Vec3::new(1.0, y, 1.0), Vec3::new(1.0, y, -1.0)], n, 1.0, layer(0, 0));
    let mut r = renderer(&g, true, true);
    let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &none);
    let ceiling = r.upload(&g.device, &g.queue, &square(3.0, Vec3::NEG_Y), &[render::IDENTITY], &none);
    let px = shot(&g, &mut r, &view(Vec3::ZERO, SUN45), &[Draw::Model(&f), Draw::Model(&ceiling)]);
    assert!(close(red(&px, pixel(3.0, 0.0)), 0.1), "a ceiling's shadow on the floor: {}", red(&px, pixel(3.0, 0.0)));
    let top = r.upload(&g.device, &g.queue, &square(3.0, Vec3::Y), &[render::IDENTITY], &none);
    let under = r.upload(&g.device, &g.queue, &square(3.1, Vec3::NEG_Y), &[render::IDENTITY], &none);
    let px = shot(&g, &mut r, &view(Vec3::ZERO, SUN45), &[Draw::Model(&f), Draw::Model(&top), Draw::Model(&under)]);
    assert!(close(red(&px, (SIZE / 2, SIZE / 2)), LIT), "the card's top under its own underside: {}", red(&px, (SIZE / 2, SIZE / 2)));
    assert!(close(red(&px, pixel(3.0, 0.0)), 0.1), "and the pair's shadow on the floor: {}", red(&px, pixel(3.0, 0.0)));
}

/// By night (the sun under the horizon) nothing is shadowed and nothing is
/// traced; Ray Tracing turned off again shadows through the map, its
/// cascades drawn, the group's bundles made again for it.
#[test]
fn night_and_off_again() {
    let Some(g) = gpu() else { return };
    let none = |_: i32| None;
    let mut r = renderer(&g, true, true);
    let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &none);
    let boxm = cube(Vec3::new(0.0, 3.0, 0.0), 1.0, layer(0, 0));
    let mut grp = r.upload_group(&g.device, &g.queue, &[GroupPart { model: &boxm, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }], &none);
    let night = Vec3::new(1.0, 1.0, 0.0);
    let px = shot(&g, &mut r, &view(Vec3::ZERO, night), &[Draw::Model(&f), Draw::Group(&grp)]);
    assert!(red(&px, pixel(SHADE.0, SHADE.1)) < 0.2, "by night the floor is the ambient's, shadow or none");
    let px = shot(&g, &mut r, &view(Vec3::ZERO, SUN45), &[Draw::Model(&f), Draw::Group(&grp)]);
    assert!(close(red(&px, pixel(SHADE.0, SHADE.1)), 0.1), "traced by day: {}", red(&px, pixel(SHADE.0, SHADE.1)));
    r.set_ray_tracing(&g.device, false);
    r.relight(&g.device, &mut grp);
    let px = shot(&g, &mut r, &view(Vec3::ZERO, SUN45), &[Draw::Model(&f), Draw::Group(&grp)]);
    assert!(close(red(&px, pixel(SHADE.0, SHADE.1)), 0.1), "the map's shadow again: {}", red(&px, pixel(SHADE.0, SHADE.1)));
    assert!(r.sun_shadow_drawn().is_some_and(|(_, d)| d > 0), "its cascades drawn: {:?}", r.sun_shadow_drawn());
    assert!(r.ray_traced().is_none(), "nothing traced");
}

/// A ball of about `2 · n²` triangles round `c`, every vertex on bone 0.
fn ball(c: Vec3, r: f32, n: u32) -> esf::Model {
    let mut m = esf::Model::default();
    for i in 0..=n {
        for j in 0..=n {
            let (th, ph) = (std::f32::consts::PI * i as f32 / n as f32, std::f32::consts::TAU * j as f32 / n as f32);
            let d = Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
            m.pos.push((c + d * r).to_array());
            m.normal.push(d.to_array());
            m.uv.push([0.0, 0.0]);
            m.color.push([0.0, 0.0, 0.0, 1.0]);
        }
    }
    let mut indices = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let (a, b) = (i * (n + 1) + j, (i + 1) * (n + 1) + j);
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m.bones = vec![[0, 255, 255, 255]; m.pos.len()];
    m.weights = vec![[255, 0, 0, 0]; m.pos.len()];
    m.skinned = true;
    m.batches = vec![esf::Batch { material: 0, layers: vec![layer(0, 0)], indices, lod: None }];
    m
}

/// How a frame's time grows with skinned bodies (2,048 triangles each),
/// traced and through the map: run by hand (`--ignored --nocapture`).
#[test]
#[ignore]
fn bench_skinned_bodies() {
    let Some(g) = gpu() else { return };
    let none = |_: i32| None;
    for count in [1usize, 16, 64] {
        for traced in [false, true] {
            let mut r = renderer(&g, true, traced);
            let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &none);
            let bodies: Vec<_> = (0..count)
                .map(|k| {
                    let at = Vec3::new((k % 8) as f32 * 4.0 - 14.0, 2.0, (k / 8) as f32 * 4.0 - 14.0);
                    r.upload(&g.device, &g.queue, &ball(at, 1.0, 32), &[render::IDENTITY], &none)
                })
                .collect();
            let mut draws = vec![Draw::Model(&f)];
            draws.extend(bodies.iter().map(Draw::Model));
            let v = view(Vec3::ZERO, SUN45);
            let frames = 200;
            let mut times = Vec::new();
            for k in 0..frames + 10 {
                for b in &bodies {
                    r.set_palette(&g.queue, b, &[Mat4::from_translation(Vec3::new(0.0, (k as f32 * 0.1).sin() * 0.3, 0.0)).to_cols_array_2d()]);
                }
                let t = std::time::Instant::now();
                render::capture(&g.device, &g.queue, &mut r, 512, 512, &v, &draws, None);
                if k >= 10 {
                    times.push(t.elapsed().as_secs_f64() * 1000.0);
                }
            }
            times.sort_by(f64::total_cmp);
            eprintln!("bench: {count} bodies, {}: median {:.3} ms ({:?})", if traced { "traced" } else { "map" }, times[times.len() / 2], r.ray_traced());
        }
    }
}

/// The human off the disc (`EQOA_ISO`), every node turned and moved its own
/// way, casts the same shadow traced as through the map: the floor's pixels
/// shadowed in one and not the other are few (the map's soft edge). The
/// control: the bind pose's shadow (an identity palette) differs from it.
#[test]
fn the_real_human_casts_as_the_map_does() {
    let Some(g) = gpu() else { return };
    let Some(path) = std::env::var_os("EQOA_ISO") else {
        eprintln!("SKIP: no EQOA_ISO");
        return;
    };
    let mut iso = iso::Iso::open(std::path::Path::new(&path)).expect("the disc");
    let mut lib = esf::Library::new();
    let file = lib.add("CHAR.ESF", esf::Container::open(iso.read("CHAR.ESF").unwrap()).unwrap());
    let r = lib.file(file).models().into_iter().find(|r| r.dict_id == 0x70D898C6u32 as i32).expect("the human");
    let mut body = lib.build_model(esf::Ref { file, node: r.node }).expect("built");
    assert!(body.weights.iter().any(|w| w.iter().any(|&x| x > 0)), "weighted");
    // as a walking body is built: weighted, not flagged skinned (its bind
    // pose's shadow was traced for it, where vs_main skins it all the same)
    body.skinned = false;
    let none = |_: i32| None;
    // stood up over the floor, 4 units tall (`bounds`), its nodes each turned
    let (lo, hi) = body.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), p| (a.min(Vec3::from(*p)), b.max(Vec3::from(*p))));
    eprintln!("human bounds {lo} {hi}, {} vertices", body.pos.len());
    let scale = 4.0 / (hi - lo).max_element();
    // facing somewhere (the walker's model matrix turns it) and out at
    // Freeport's x, as a player's body stands
    let place = Mat4::from_translation(Vec3::new(0.0, -lo.y * scale + 0.5, 0.0)) * Mat4::from_rotation_y(1.1) * Mat4::from_scale(Vec3::splat(scale));
    let posed: Vec<[[f32; 4]; 4]> = (0..render::MAX_BONES).map(|k| (Mat4::from_rotation_y(k as f32 * 0.35) * Mat4::from_rotation_x((k % 5) as f32 * 0.2)).to_cols_array_2d()).collect();
    let frame = |traced: bool, palette: &[[[f32; 4]; 4]]| {
        let mut r = renderer(&g, true, traced);
        let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &none);
        let mut b = r.upload(&g.device, &g.queue, &body, &[place.to_cols_array_2d()], &none);
        r.set_palette(&g.queue, &b, palette);
        if let Some(l) = std::env::var("HUMAN_LEVEL").ok().and_then(|l| l.parse().ok()) {
            b.level = Some(l);
        }
        shot(&g, &mut r, &view(Vec3::ZERO, SUN45), &[Draw::Model(&f), Draw::Model(&b)])
    };
    let shadowed = |px: &[u8]| -> Vec<bool> { (0..SIZE * SIZE).map(|k| px[(k * 4) as usize] < 60).collect() };
    let (map, traced) = (shadowed(&frame(false, &posed)), shadowed(&frame(true, &posed)));
    let bind = shadowed(&frame(true, &vec![render::IDENTITY; render::MAX_BONES]));
    let differ = |a: &[bool], b: &[bool]| a.iter().zip(b).filter(|(x, y)| x != y).count();
    let n = map.iter().filter(|s| **s).count();
    eprintln!("human: {n} pixels shadowed by the map, {} traced, {} differ; the bind pose differs by {}", traced.iter().filter(|s| **s).count(), differ(&map, &traced), differ(&bind, &map));
    assert!(n > 20, "the map shadows the floor: {n}");
    assert!(differ(&map, &traced) * 4 <= n, "traced as the map: {} of {n} differ", differ(&map, &traced));
    assert!(differ(&bind, &map) * 4 > n, "the control: the bind pose's shadow is another");
}

/// With Light Shadows on too, the sun traced and a fire's light traced as
/// well (`Renderer::lamps_traced`, no map): the box shadows the sun's light
/// beside it, the fire still lights the floor round it, and a frame by
/// night (the sun's term none) draws as well.
#[test]
fn light_shadows_with_a_traced_sun() {
    let Some(g) = gpu() else { return };
    let none = |_: i32| None;
    let mut r = renderer(&g, true, true);
    r.set_light_shadows(&g.device, true);
    assert!(r.ray_tracing() && r.light_shadows() && r.lamps_traced());
    let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &none);
    let boxm = cube(Vec3::new(0.0, 3.0, 0.0), 1.0, layer(0, 0));
    let grp = r.upload_group(&g.device, &g.queue, &[GroupPart { model: &boxm, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }], &none);
    let fire = render::PointLight { at: Vec3::new(-10.0, 2.0, -10.0), range: 8.0, color: Vec3::new(0.0, 1.0, 0.0), fixed: false, over_bake: false, key: 7 };
    let lit = |sun_dir: Vec3| View { lights: Some(Lights::new(&[fire])), ..view(Vec3::ZERO, sun_dir) };
    let green = |px: &[u8], (x, y): (u32, u32)| px[((y * SIZE + x) * 4 + 1) as usize] as f32 / 255.0;
    let px = shot(&g, &mut r, &lit(SUN45), &[Draw::Model(&f), Draw::Group(&grp)]);
    assert!(close(red(&px, pixel(SHADE.0, SHADE.1)), 0.1), "the traced sun's shadow with Light Shadows on: {}", red(&px, pixel(SHADE.0, SHADE.1)));
    assert!(close(red(&px, pixel(OPEN.0, OPEN.1)), LIT), "the open floor sunlit: {}", red(&px, pixel(OPEN.0, OPEN.1)));
    assert!(green(&px, pixel(-10.0, -10.0)) > 0.5, "the fire lights the floor under it: {}", green(&px, pixel(-10.0, -10.0)));
    let px = shot(&g, &mut r, &lit(Vec3::new(1.0, 1.0, 0.0)), &[Draw::Model(&f), Draw::Group(&grp)]);
    assert!(green(&px, pixel(-10.0, -10.0)) > 0.5, "and by night: {}", green(&px, pixel(-10.0, -10.0)));
}

/// Light Shadows traced (Ray Tracing with Sun Shadows on): a fire's light is
/// stopped by a box between it and the floor (a ray to the light, no map:
/// none drawn), by day and by night; the control with Light Shadows off
/// lights the same spot through the box, as Dynamic Lighting does. A light
/// inside a model's box (a spell's light in its target) is stopped by the
/// zones alone: the model holding it casts nothing for it, a group's box
/// still does.
#[test]
fn light_shadows_traced() {
    let Some(g) = gpu() else { return };
    let none = |_: i32| None;
    let fire = render::PointLight { at: Vec3::new(-10.0, 3.0, -10.0), range: 16.0, color: Vec3::new(0.0, 1.0, 0.0), fixed: false, over_bake: false, key: 7 };
    let green = |px: &[u8], (x, y): (u32, u32)| px[((y * SIZE + x) * 4 + 1) as usize] as f32 / 255.0;
    // past the box from the fire: its ray to the fire passes x -7 at y 1.5
    let behind = pixel(-4.0, -10.0);
    let beside = pixel(-10.0, -4.0);
    let night = Vec3::new(1.0, 1.0, 0.0);
    let frame = |lamps: bool, sun_dir: Vec3| {
        let mut r = renderer(&g, true, true);
        r.set_light_shadows(&g.device, lamps);
        assert_eq!(r.lamps_traced(), lamps);
        let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &none);
        let boxm = cube(Vec3::new(-7.0, 1.0, -10.0), 0.9, layer(0, 0));
        let grp = r.upload_group(&g.device, &g.queue, &[GroupPart { model: &boxm, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }], &none);
        let v = View { lights: Some(Lights::new(&[fire])), ..view(Vec3::ZERO, sun_dir) };
        let px = shot(&g, &mut r, &v, &[Draw::Model(&f), Draw::Group(&grp)]);
        (px, r.light_shadow_drawn())
    };
    for sun_dir in [SUN45, night] {
        let ((on, drawn), (off, _)) = (frame(true, sun_dir), frame(false, sun_dir));
        assert!(green(&off, behind) > 0.3, "the control ({sun_dir}): the fire lights the floor past the box: {}", green(&off, behind));
        assert!(close(green(&on, behind), 0.1), "traced ({sun_dir}): the box's shadow, the ambient alone: {}", green(&on, behind));
        assert!(close(green(&on, beside), green(&off, beside)), "traced ({sun_dir}): the open floor as lit: {} {}", green(&on, beside), green(&off, beside));
        assert_eq!(drawn, None, "no light's map made");
    }
    // the fire inside a model's box (closed round it, 1 off it): lit round
    // the model all the same; the same box as a zone's group shadows all
    let shell = cube(fire.at, 1.0, layer(0, 0));
    let held = |grouped: bool| {
        let mut r = renderer(&g, true, true);
        r.set_light_shadows(&g.device, true);
        let f = r.upload(&g.device, &g.queue, &floor(HALF, 1.0), &[render::IDENTITY], &none);
        let m = r.upload(&g.device, &g.queue, &shell, &[render::IDENTITY], &none);
        let grp = r.upload_group(&g.device, &g.queue, &[GroupPart { model: &shell, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }], &none);
        let d = if grouped { Draw::Group(&grp) } else { Draw::Model(&m) };
        let v = View { lights: Some(Lights::new(&[fire])), ..view(Vec3::ZERO, night) };
        shot(&g, &mut r, &v, &[Draw::Model(&f), d])
    };
    let (model, group) = (held(false), held(true));
    assert!(green(&model, behind) > 0.3, "a model holding the light casts nothing for it: {}", green(&model, behind));
    assert!(close(green(&group, behind), 0.1), "a group's box round it shadows the floor: {}", green(&group, behind));
}
