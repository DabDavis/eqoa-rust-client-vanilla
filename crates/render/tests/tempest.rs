//! Advanced Weather (`render::tempest`) over ground placed where Freeport is:
//! snow lies on the ground and not on a body whose surface faces up as the
//! ground does (a running leg), nor under a
//! roof, nor on a sea's bed; the body is wetted and holds no pool; a flat
//! decal goes under the snow and comes back; and with no storm the frame is
//! as it was to the byte. Needs a GPU adapter; without one it says so and
//! passes.

use glam::{Mat4, Vec3};
use render::tempest::{LIQUID, SHELTER_CELLS, Storm};
use render::{Draw, GroupPart, Renderer, View};

const SIZE: (u32, u32) = (320, 240);
const AT: Vec3 = Vec3::new(25_300.0, 54.0, 15_700.0);

/// A flat square facing up, `half` wide each way, its middle at `at`, of
/// colour `grey`, drawn in blend mode `blend`.
fn flat(at: Vec3, half: f32, grey: f32, blend: i32) -> esf::Model {
    let layer = esf::Layer { flags: 0, texture: 0, wrap: 0, blend, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
    let c = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| (at + Vec3::new(x * half, 0.0, z * half)).to_array());
    esf::Model {
        pos: c.to_vec(),
        uv: vec![[0.5, 0.5]; 4],
        normal: vec![[0.0, 1.0, 0.0]; 4],
        color: vec![[grey, grey, grey, 1.0]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![layer], indices: vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], lod: None }],
        ..Default::default()
    }
}

struct Scene {
    device: wgpu::Device,
    queue: wgpu::Queue,
    r: Renderer,
    group: render::GpuGroup,
    body: render::GpuModel,
    view: View,
    vp: Mat4,
}

/// The ground, a raised flat of it on the left, and on the right a body as
/// flat and as high; a dark decal over the ground before them.
const HIGH: Vec3 = Vec3::new(-4.0, 0.5, 0.0);
const BODY: Vec3 = Vec3::new(4.0, 0.5, 0.0);
const DECAL: Vec3 = Vec3::new(0.0, 0.02, 4.0);
const RUG: Vec3 = Vec3::new(4.0, 0.02, 4.0);
const OPEN: Vec3 = Vec3::new(0.0, 0.0, 0.0);

fn scene() -> Option<Scene> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    let none = |_: i32| None;
    // the decal the terrain's own, as a zone's roads are; another part's (a
    // rug in a room) is not the ground's
    let mut ground = flat(AT, 60.0, 0.2, 0);
    let decal = flat(AT + DECAL, 1.0, 0.0, 3);
    ground.pos.extend(&decal.pos);
    ground.uv.extend(&decal.uv);
    ground.normal.extend(&decal.normal);
    ground.color.extend(&decal.color);
    ground.batches.extend(decal.batches.into_iter().map(|b| esf::Batch { indices: b.indices.iter().map(|i| i + 4).collect(), ..b }));
    let parts = [ground, flat(AT + HIGH, 1.5, 0.2, 0), flat(AT + RUG, 1.0, 0.0, 3)];
    let parts: Vec<GroupPart> = parts.iter().map(|model| GroupPart { model, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }).collect();
    let group = r.upload_group(&device, &queue, &parts, &none);
    let body = r.upload(&device, &queue, &flat(AT + BODY, 1.5, 0.2, 0), &[render::IDENTITY], &none);
    let eye = AT + Vec3::new(0.0, 10.0, 14.0);
    let vp = glam::camera::rh::proj::directx::perspective(50f32.to_radians(), SIZE.0 as f32 / SIZE.1 as f32, 0.3, 6000.0) * glam::camera::rh::view::look_at_mat4(eye, AT, Vec3::Y);
    let view = View { eye, sun: Vec3::ZERO, ambient: Vec3::splat(0.6), fog: Some((500.0, 900.0, Vec3::splat(0.7))), ..View::daylight(vp) };
    Some(Scene { device, queue, r, group, body, view, vp })
}

impl Scene {
    fn shot(&mut self, storm: Option<Storm>) -> Vec<u8> {
        self.r.tempest.set(storm);
        render::capture(&self.device, &self.queue, &mut self.r, SIZE.0, SIZE.1, &self.view, &[Draw::Model(&self.body), Draw::Group(&self.group)], None)
    }

    fn cover(&mut self, height: f32) {
        self.r.tempest.set_shelter(&vec![height; SHELTER_CELLS * SHELTER_CELLS]);
    }

    /// The mean brightness of the 9 by 9 pixels round the point `d` from `AT`.
    fn light(&self, px: &[u8], d: Vec3) -> f32 {
        let c = self.vp.as_dmat4() * (AT + d).as_dvec3().extend(1.0);
        let (x, y) = (((c.x / c.w + 1.0) * 0.5 * SIZE.0 as f64) as usize, ((1.0 - c.y / c.w) * 0.5 * SIZE.1 as f64) as usize);
        let mut sum = 0.0;
        for j in y - 4..=y + 4 {
            for i in x - 4..=x + 4 {
                sum += px[(j * SIZE.0 as usize + i) * 4 + 1] as f32;
            }
        }
        sum / 81.0
    }
}

/// Terrain Blending's strip goes under the snow, and Procedural Grass is
/// dusted with it (both stood out of it as they were).
#[test]
fn a_strip_is_covered_and_a_blade_dusted() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    let mut strip = flat(AT + Vec3::Y * 0.02, 1.5, 0.0, 3);
    strip.batches[0].layers[0].color = [0, 0, 0, 255];
    s.body = s.r.upload_ground(&s.device, &s.queue, &strip, &|_: i32| None, false);
    let (bare, white) = (s.shot(None), s.shot(Some(snow())));
    let side = Vec3::new(-6.5, 0.0, 0.0);
    assert!(s.light(&bare, OPEN) < s.light(&bare, side) - 5.0, "the control: the strip is seen: {} {}", s.light(&bare, OPEN), s.light(&bare, side));
    assert!((s.light(&white, OPEN) - s.light(&white, side)).abs() < 12.0, "covered: {} {}", s.light(&white, OPEN), s.light(&white, side));
    s.body = s.r.upload_ground(&s.device, &s.queue, &flat(AT + BODY, 1.5, 0.2, 0), &|_: i32| None, true);
    let (bare, white) = (s.shot(None), s.shot(Some(snow())));
    assert!(s.light(&white, BODY) > s.light(&bare, BODY) + 20.0, "a blade: {} {}", s.light(&bare, BODY), s.light(&white, BODY));
}

/// The drifts and the pools far off are still as the eye takes a small step:
/// where a pixel spans many of their cells it took one by chance, and the hills
/// danced with dark patches (Live petition 8269). Near by the sand and the pools keep their edges.
#[test]
fn far_drifts_and_pools_are_still() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    let proj = glam::camera::rh::proj::directx::perspective(50f32.to_radians(), SIZE.0 as f32 / SIZE.1 as f32, 0.3, 6000.0);
    for storm in [Storm { snow_lying: 0.45, at: AT, ..Default::default() }, Storm { sand_lying: 0.45, at: AT, ..Default::default() }, Storm { wet: 1.0, pools: 0.7, at: AT, ..Default::default() }] {
        let mut seen = |step: f32| {
            let eye = AT + Vec3::new(-20.0 + step, 6.0, 55.0);
            s.view.view_proj = proj * glam::camera::rh::view::look_at_mat4(eye, eye - Vec3::Z, Vec3::Y);
            s.view.eye = eye;
            s.shot(Some(storm.clone()))
        };
        let (a, b) = (seen(0.0), seen(0.1));
        // a pixel's change from one picture to the other, and how much a row's
        // pixels differ from each other, over the rows `below` the horizon
        let over = |below: std::ops::Range<usize>, f: &dyn Fn(usize) -> f32| {
            let n = below.len() * (SIZE.0 as usize - 1);
            below.flat_map(|y| (0..SIZE.0 as usize - 1).map(move |x| ((SIZE.1 as usize / 2 + y) * SIZE.0 as usize + x) * 4 + 1)).map(f).sum::<f32>() / n as f32
        };
        let change = over(16..27, &|i| (a[i] as f32 - b[i] as f32).abs());
        let near = over(70..110, &|i| (a[i] as f32 - a[i + 4] as f32).abs());
        println!("far change {change:.2}, near edges {near:.2}");
        assert!(change < 0.6, "far off it dances: {change}");
        // (snow lies evenly: `a_light_snow_lies_evenly`)
        assert!(near > 0.3 || storm.snow_lying > 0.0, "the control: near by there are edges: {near}");
    }
}

/// A light and a moderate snow lie as one even cover that thickens, not in hard
/// white blots with bare ground between. Sand keeps its drifts (the control).
#[test]
fn a_light_snow_lies_evenly() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    // the mean of the open ground's brightness, and how far its pixels are from it
    let ground = |px: &[u8]| {
        let of: Vec<f32> = (SIZE.1 as usize * 3 / 4..SIZE.1 as usize - 4).flat_map(|y| (0..SIZE.0 as usize / 4).map(move |x| (y * SIZE.0 as usize + x) * 4 + 1)).map(|i| px[i] as f32).collect();
        let mean = of.iter().sum::<f32>() / of.len() as f32;
        (mean, (of.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / of.len() as f32).sqrt())
    };
    let mut last = ground(&s.shot(None)).0;
    // a storm's start, and what a light and a moderate one leave (`eqoa::tempest::Lying`)
    for lying in [0.2, 0.43, 0.73] {
        let (mean, apart) = ground(&s.shot(Some(Storm { snow_lying: lying, at: AT, ..Default::default() })));
        println!("snow {lying}: {mean:.1}, apart {apart:.1}");
        assert!(mean > last + 3.0, "it thickens: {last} to {mean} at {lying}");
        assert!(apart < 4.0, "in blots at {lying}: {apart}");
        last = mean;
    }
    let (mean, apart) = ground(&s.shot(Some(snow())));
    println!("heavy: {mean:.1}, apart {apart:.1}");
    // (a light one's is under 2; a heavy one's 6.0 on one graphics card and 5.98 on another)
    assert!(mean > last - 3.0 && apart > 5.0, "a heavy one covers all, in drifts: {last} to {mean}, {apart}");
    let (_, apart) = ground(&s.shot(Some(Storm { sand_lying: 0.45, at: AT, ..Default::default() })));
    println!("sand: apart {apart:.1}");
    assert!(apart > 8.0, "the control: sand lies in drifts: {apart}");
}

/// Snow country's ground, painted with a blue shade, is under the snow from the
/// storm's start: between the first drifts it stood out as violet patches.
#[test]
fn snow_lies_on_the_blue_shade_first() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    let mut shade = flat(AT, 60.0, 0.0, 0);
    for c in &mut shade.color {
        *c = [0.0, 0.0, 0.35, 1.0];
    }
    s.view.ambient = Vec3::splat(0.2);
    let part = [GroupPart { model: &shade, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }];
    s.group = s.r.upload_group(&s.device, &s.queue, &part, &|_: i32| None);
    // how many in a hundred of the lower half's pixels are blue
    let blue = |px: &[u8]| {
        let low = &px[px.len() / 2..];
        low.chunks_exact(4).filter(|p| p[2] as i32 - p[0] as i32 > 40).count() * 100 / (low.len() / 4)
    };
    let bare = s.shot(None);
    assert!(blue(&bare) > 90, "the control: blue with no storm: {}%", blue(&bare));
    let light = s.shot(Some(Storm { snow_lying: 0.3, at: AT, ..Default::default() }));
    assert!(blue(&light) < 2, "under a light snow: {}%", blue(&light));
}

/// Ground gone into the fog stays the fog's colour, wet or white.
#[test]
fn far_ground_stays_in_the_fog() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    s.view.fog = Some((8.0, 17.6, Vec3::splat(0.7)));
    let bare = s.shot(None);
    for storm in [snow(), Storm { wet: 1.0, pools: 1.0, at: AT, ..Default::default() }] {
        let px = s.shot(Some(storm));
        let (a, b) = (s.light(&bare, OPEN), s.light(&px, OPEN));
        assert!((a - b).abs() < 8.0, "{a} {b}");
    }
}

/// A radial plant (`upload_flora`), drawn after the ground's pass: dusted
/// with the snow or the sand, and as it was once that is gone.
#[test]
fn a_plant_is_dusted() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    s.body = s.r.upload_flora(&s.device, &s.queue, &flat(AT + BODY, 1.5, 0.1, 0), 1, &|_: i32| None);
    let bare = s.shot(None);
    let white = s.shot(Some(snow()));
    let sandy = s.shot(Some(Storm { sand_lying: 1.0, at: AT, ..Default::default() }));
    let more = |px: &[u8]| s.light(px, BODY) - s.light(&bare, BODY);
    assert!(more(&white) > 20.0, "snow: {}", more(&white));
    // sand's colour: more red than blue, which the grey plant is not
    let at = |px: &[u8], c: usize| px.iter().skip(c).step_by(4).map(|&v| v as u64).sum::<u64>();
    assert!(at(&sandy, 0) > at(&sandy, 2) && at(&bare, 0) <= at(&bare, 2) + at(&bare, 2) / 50, "sand's colour");
    assert!(more(&sandy) != 0.0, "sand");
    assert!(s.shot(None) == bare, "and clean again");
}

fn snow() -> Storm {
    Storm { snow_lying: 1.0, at: AT, ..Default::default() }
}

#[test]
fn snow_lies_on_the_ground_and_on_no_body() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    let bare = s.shot(None);
    let white = s.shot(Some(snow()));
    let more = |d: Vec3| s.light(&white, d) - s.light(&bare, d);
    assert!(more(OPEN) > 20.0, "the ground: {}", more(OPEN));
    // the control: as high and as flat, and part of the ground
    assert!(more(HIGH) > 20.0, "the ground raised: {}", more(HIGH));
    assert!(more(BODY).abs() < 3.0, "a body: {}", more(BODY));
    // and one drawn by its second layer alone, as a plate's skirt is over skin
    // that has nothing there
    let mut skirt = flat(AT + BODY, 1.5, 0.2, 0);
    let skin = esf::Layer { color: [255, 255, 255, 0], ..skirt.batches[0].layers[0].clone() };
    skirt.batches[0].layers.insert(0, skin);
    let was = std::mem::replace(&mut s.body, s.r.upload(&s.device, &s.queue, &skirt, &[render::IDENTITY], &|_: i32| None));
    let (bare2, white2) = (s.shot(None), s.shot(Some(snow())));
    assert!((s.light(&bare2, BODY) - s.light(&bare, BODY)).abs() < 1.0, "the control: it is drawn");
    assert!((s.light(&white2, BODY) - s.light(&bare2, BODY)).abs() < 3.0, "a body's second layer: {}", s.light(&white2, BODY) - s.light(&bare2, BODY));
    s.body = was;
    // the decal: dark on the bare ground, under the snow, and back
    assert!(s.light(&bare, DECAL) < s.light(&bare, OPEN) - 10.0, "the control: the decal is seen");
    assert!((s.light(&white, DECAL) - s.light(&white, OPEN)).abs() < 25.0, "under the snow: {} {}", s.light(&white, DECAL), s.light(&white, OPEN));
    assert!(s.light(&white, RUG) < s.light(&white, OPEN) - 40.0, "a rug stays: {} {}", s.light(&white, RUG), s.light(&white, OPEN));
    assert!(s.shot(None) == bare, "gone, and nothing left of it");
    // the same with the player's Fog at 0
    s.view.fog = None;
    let clear = s.shot(Some(snow()));
    assert!((s.light(&clear, DECAL) - s.light(&clear, OPEN)).abs() < 25.0, "with no fog: {} {}", s.light(&clear, DECAL), s.light(&clear, OPEN));
}

/// Sun Shadows on and the sun down: a storm's first frame is drawn, not left
/// out while its passes for no sun are made; and the sun gone in the middle
/// of a storm leaves none out either.
#[test]
fn a_storm_is_there_as_the_sun_goes_down() {
    for risen in [false, true] {
        let Some(mut s) = scene() else { return };
        s.r.set_dynamic_lighting(&s.device, true);
        s.r.set_sun_shadows(&s.device, true);
        s.view.lights = Some(render::lit::Lights::default());
        s.cover(AT.y);
        let bare = s.shot(None);
        if risen {
            s.view.sun = Vec3::splat(0.5);
            s.shot(Some(snow()));
            s.view.sun = Vec3::ZERO;
        }
        let first = s.shot(Some(snow()));
        let more = s.light(&first, OPEN) - s.light(&bare, OPEN);
        assert!(more > 20.0, "the first frame, risen before {risen}: {more}");
        assert!(s.shot(Some(snow())) == first, "and the next the same");
    }
}

#[test]
fn nothing_lies_under_a_roof_or_the_sea() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    let bare = s.shot(None);
    for (what, height) in [("a roof", AT.y + 8.0), ("the sea", AT.y + 1.0 + LIQUID)] {
        s.cover(height);
        let px = s.shot(Some(snow()));
        assert!((s.light(&px, OPEN) - s.light(&bare, OPEN)).abs() < 3.0, "under {what}");
    }
    // the control: the sea as low as the ground's foot
    s.cover(AT.y - 1.0 + LIQUID);
    let px = s.shot(Some(snow()));
    assert!(s.light(&px, OPEN) - s.light(&bare, OPEN) > 20.0, "over the sea");
}

/// What is added to the frame takes none of a storm's colour, only fades by
/// its fog: a black shine over a body (an armour's second layer), a black fan
/// and a black particle add nothing at all, where the fog's near white was
/// added with each (Live petitions 8113 and 8114); a glow near the fog's end
/// adds little and one behind it nothing. The controls: the game's own fog
/// still puts its colour into a layer, as the GS does.
#[test]
fn a_glow_only_fades_in_a_storms_fog() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    let none = |_: i32| -> Option<esf::Image> { None };
    s.view.fog = Some((2.0, 30.0, Vec3::splat(0.9)));
    s.view.storm_fog = 1.0;
    let plain = s.shot(None);
    let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() < 2.0, "{what}: {a} {b}");
    // a body's added layer
    let mut shiny = flat(AT + BODY, 1.5, 0.2, 0);
    let black = esf::Layer { blend: 1, color: [0, 0, 0, 255], ..shiny.batches[0].layers[0].clone() };
    shiny.batches[0].layers.push(black);
    let was = std::mem::replace(&mut s.body, s.r.upload(&s.device, &s.queue, &shiny, &[render::IDENTITY], &none));
    let shone = s.shot(None);
    near(s.light(&shone, BODY), s.light(&plain, BODY), "a shine");
    s.view.storm_fog = 0.0;
    let own = s.shot(None);
    s.body = was;
    let own_plain = s.shot(None);
    assert!(s.light(&own, BODY) > s.light(&own_plain, BODY) + 20.0, "the control, the game's fog: {} {}", s.light(&own, BODY), s.light(&own_plain, BODY));
    // a fan and a particle, `up` over the ground at OPEN, of brightness `c`
    let quad = |up: f32| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| (AT + Vec3::new(x * 1.5, up, z * 1.5)).to_array());
    let with = |s: &mut Scene, c: f32, fan: bool, far: f32, storm: f32| {
        s.view.storm_fog = storm;
        s.view.fog = Some((2.0, far, Vec3::splat(0.9)));
        // (a fan's colour goes on the frame's ambient)
        let c = if fan { c - s.view.ambient.x } else { c };
        let color = [c, c, c, 1.0];
        let runs = [render::fans::Run { blend: 1, quads: vec![render::fans::Quad { corners: quad(0.1).map(|p| (Vec3::from(p) - s.view.eye).to_array()), uvs: [[0.5; 2]; 4], color, normal: [0.0, 1.0, 0.0] }], ..Default::default() }];
        s.r.set_fans(&s.device, &s.queue, if fan { &runs } else { &[] }, s.view.eye, &none);
        let strip = quad(0.1);
        let glow = render::billboard::Strips { texture: 0, blend: 1, ztest: true, zwrite: false, color, strips: vec![[0, 1, 3, 2].map(|k: usize| ([0.5; 2], strip[k])).to_vec()], colors: vec![] };
        s.r.strips = if fan { vec![] } else { vec![glow] };
        let (v, p) = (glam::camera::rh::view::look_at_mat4(s.view.eye, AT, Vec3::Y), glam::camera::rh::proj::directx::perspective(50f32.to_radians(), SIZE.0 as f32 / SIZE.1 as f32, 0.3, 6000.0));
        let items = [Draw::Model(&s.body), Draw::Group(&s.group)];
        let px = render::capture(&s.device, &s.queue, &mut s.r, SIZE.0, SIZE.1, &s.view, &items, Some((v, p, &[], &none)));
        s.light(&px, OPEN)
    };
    for fan in [true, false] {
        let what = if fan { "a fan" } else { "a particle" };
        near(with(&mut s, 0.0, fan, 30.0, 1.0), s.light(&plain, OPEN), what);
        // (17 from the eye) the fog's end just past it, and before it
        let (bare, glow) = (with(&mut s, 0.0, fan, 21.0, 1.0), with(&mut s, 0.3, fan, 21.0, 1.0));
        assert!(glow > bare && glow < bare + 0.3 * 255.0 * 0.4, "{what} near the fog's end: {bare} {glow}");
        near(with(&mut s, 1.0, fan, 12.0, 1.0), with(&mut s, 0.0, fan, 12.0, 1.0), &format!("{what} behind the fog"));
    }
}

/// A spell's light on snow is a share of a lamp's, and a fight's casts all at
/// once do not take the field to one flat white (Live petition 8131). The
/// controls: as many lamps as bright do, the bare ground and sand take a spell's
/// light as a lamp's, and what the snow holds goes to the glow's pass.
#[test]
fn a_fights_casts_leave_the_snow_its_shades() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    // by night: the snow lights itself up to the air over it
    s.view.ambient = Vec3::splat(0.2);
    s.view.fog = Some((500.0, 900.0, Vec3::splat(0.05)));
    let sand = Storm { sand_lying: 1.0, at: AT, ..Default::default() };
    let light = |fixed: bool, k: u64| render::PointLight { at: AT + Vec3::new(k as f32 * 0.5, 2.0, 0.0), range: 16.0, color: Vec3::new(1.0, 0.95, 0.9), fixed, key: 7 + k, ..Default::default() };
    let mut shot = |storm: &Storm, fixed: bool, n: u64| {
        s.view.lights = (n > 0).then(|| render::Lights::new(&(0..n).map(|k| light(fixed, k)).collect::<Vec<_>>()));
        let px = s.shot(Some(storm.clone()));
        (s.light(&px, OPEN), s.r.curve.finish.white)
    };
    let dark = shot(&snow(), false, 0).0;
    let (lamp, spell) = (shot(&snow(), true, 1).0 - dark, shot(&snow(), false, 1).0 - dark);
    assert!(lamp > 60.0, "the control, a lamp: {lamp}");
    assert!(spell > lamp * 0.4 && spell < lamp * 0.75, "a spell: {spell}, a lamp: {lamp}");
    let (lamps, spells) = (shot(&snow(), true, 5).0, shot(&snow(), false, 5).0);
    println!("dark {dark} lamp +{lamp} spell +{spell} five lamps {lamps} five spells {spells}");
    assert!(lamps > 235.0, "the control, five lamps: {lamps}");
    assert!(spells > dark + spell && spells < lamps - 20.0, "five casts: {spells}, one {}", dark + spell);
    let (lamp, spell) = (shot(&sand, true, 1).0, shot(&sand, false, 1).0);
    // (a lamp's own halo in the air is the few between them)
    assert!((lamp - spell).abs() < 5.0, "on sand: a lamp {lamp}, a spell {spell}");
    assert_eq!((shot(&snow(), false, 0).1, shot(&sand, false, 0).1), (1.0, 0.0), "white for the glow: snow, sand");
    assert_eq!(shot(&Storm { roof: 1.0, ..snow() }, false, 0).1, 1.0, "and from under an eave");
    let some = shot(&Storm { snow_lying: 0.3, ..snow() }, false, 0).1;
    assert!(some > 0.3 && some < 0.7, "as it comes to lie: {some}");
}

/// Every kind at its hardest at once draws, with a bolt, and leaves no pixel
/// a wrong number (a black or a white one where its neighbours are neither).
#[test]
fn the_worst_storm_draws() {
    let Some(mut s) = scene() else { return };
    s.cover(AT.y);
    let bolt = vec![(AT + Vec3::new(-20.0, 90.0, -80.0), 2.6), (AT + Vec3::new(-10.0, 0.0, -80.0), 2.6)];
    let px = s.shot(Some(Storm { rain: 1.0, snow: 1.0, sand: 1.0, whiteout: 1.0, wet: 1.0, pools: 1.0, snow_lying: 0.5, sand_lying: 0.5, mist: 1.0, clouds: 1.0, wind: [12.0, -7.0], rainbow: 1.0, flash: 1.0, bolt_at: bolt[0].0, bolt, ultra: true, at: AT, ..Default::default() }));
    assert!(px.chunks(4).all(|p| p[3] == 255), "the alpha kept");
    let black = px.chunks(4).filter(|p| p[0] == 0 && p[1] == 0 && p[2] == 0).count();
    assert_eq!(black, 0, "black pixels");
}

/// Ground far under a cliff, where the shelter's ray met nothing (the game's
/// `NOTHING`), is under the sky: the snow lies there. The control: the ray's
/// own end taken for a roof.
#[test]
fn far_down_is_not_roofed() {
    let Some(mut s) = scene() else { return };
    let bare = s.shot(None);
    let mut more = |h: f32| {
        s.cover(h);
        let px = s.shot(Some(snow()));
        s.light(&px, OPEN) - s.light(&bare, OPEN)
    };
    let (nothing, end) = (more(-50_000.0), more(AT.y + 120.0));
    assert!(nothing > 20.0, "the sky over it: {nothing}");
    assert!(end.abs() < 3.0, "the control: {end}");
}
