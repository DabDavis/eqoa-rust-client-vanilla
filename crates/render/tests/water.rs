//! Improved Water (`render::water`): a pool seen from above, its floor red,
//! shallow on the left and deep on the right, its water a blue alpha layer.
//!
//! - Off, a group whose batches are tagged water draws byte for byte as the
//!   same group untagged, and as one in a renderer that never had it on.
//! - On, the water changes and nothing else does: the floor outside the
//!   pool is the same.
//! - The shoreline: on, the shallow water fades and its floor shows; the
//!   deep water keeps its alpha.
//! - The opaque copy is made only in a frame some water is in view.
//! - Turned on or off, only the runs with water in them are recorded again.
//! - With Dynamic Lighting, Sun Shadows and Light Shadows on it draws too,
//!   and is not the game's water.
//! Needs a graphics adapter (any backend); without one it says so and passes.

use glam::{Mat4, Vec3};
use render::{Draw, GpuGroup, GroupPart, Lights, PointLight, Renderer, View};

const SIZE: u32 = 64;
/// The pool's half-width, and the camera's height over it.
const HALF: f32 = 20.0;

fn layer(blend: i32, alpha: u8) -> esf::Layer {
    esf::Layer { flags: 0, texture: 0, wrap: 0, blend, color: [255, 255, 255, alpha], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

/// A quad over x `x0..x1`, z `-z..z` at height `y`, its colour `rgb`, up.
fn quad(x0: f32, x1: f32, z: f32, y: f32, rgb: [f32; 3], l: esf::Layer) -> esf::Model {
    let c = [rgb[0], rgb[1], rgb[2], 1.0];
    esf::Model {
        pos: vec![[x0, y, -z], [x0, y, z], [x1, y, z], [x1, y, -z]],
        uv: vec![[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        normal: vec![[0.0, 1.0, 0.0]; 4],
        color: vec![c; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![l], indices: vec![0, 1, 2, 0, 2, 3], lod: None }],
        ..Default::default()
    }
}

/// The floor: shallow (0.1 under the water) on the left, deep (3) on the
/// right, red; the water over the middle of it (x -12 to 12), blue, half
/// alpha, tagged water when `tagged`.
fn pool(tagged: bool) -> Vec<esf::Model> {
    let mut water = quad(-12.0, 12.0, 12.0, 0.0, [0.0, 0.0, 0.8], layer(3, 128));
    if tagged {
        water.water_batches = vec![true];
    }
    vec![quad(-HALF, 0.0, HALF, -0.1, [0.8, 0.0, 0.0], layer(0, 255)), quad(0.0, HALF, HALF, -3.0, [0.8, 0.0, 0.0], layer(0, 255)), water]
}

/// The camera HALF over the pool's centre, looking down, +x to the right;
/// no sun (the glints aside), a black sky.
fn view() -> View {
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(0.0, HALF, 0.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0));
    View { eye, sun: Vec3::ZERO, ambient: Vec3::ZERO, sun_dir: Vec3::new(0.3, -1.0, 0.2), clear: Vec3::ZERO, ..View::daylight(proj * v) }
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    Some(Gpu { device, queue })
}

fn upload(g: &Gpu, r: &mut Renderer, models: &[esf::Model]) -> GpuGroup {
    let none = |_: i32| None;
    let parts: Vec<GroupPart> = models.iter().map(|m| GroupPart { model: m, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }).collect();
    r.upload_group(&g.device, &g.queue, &parts, &none)
}

/// The frame as the viewer comes to it: a first with the water just come
/// into view (no copy yet: the scene is drawn where the copy can read it
/// from the next), the group's runs recorded again where that changed them
/// (as the viewer does each frame), then the frame again.
fn shot(g: &Gpu, r: &mut Renderer, v: &View, grp: &mut GpuGroup) -> Vec<u8> {
    for _ in 0..2 {
        render::capture(&g.device, &g.queue, r, SIZE, SIZE, v, &[Draw::Group(grp)], None);
        r.rewater(&g.device, grp);
    }
    render::capture(&g.device, &g.queue, r, SIZE, SIZE, v, &[Draw::Group(grp)], None)
}

fn rgb(px: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * SIZE + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

/// The mean colour of the 9 by 9 pixels round (x, y): the ripples shade each
/// pixel its own way.
fn about(px: &[u8], x: u32, y: u32) -> [u8; 3] {
    let all: Vec<[u8; 3]> = (y - 4..=y + 4).flat_map(|y| (x - 4..=x + 4).map(move |x| (x, y))).map(|(x, y)| rgb(px, x, y)).collect();
    [0, 1, 2].map(|c| (all.iter().map(|p| p[c] as u32).sum::<u32>() / all.len() as u32) as u8)
}

/// Pixels over the shallow water, the deep water, and the floor outside it.
const SHALLOW: (u32, u32) = (20, 32);
const DEEP: (u32, u32) = (44, 32);
const DRY: [(u32, u32); 2] = [(2, 32), (61, 32)];

#[test]
fn off_it_is_the_games_water() {
    let Some(g) = gpu() else { return };
    let v = view();
    let mut never = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    let mut plain = upload(&g, &mut never, &pool(false));
    let game = shot(&g, &mut never, &v, &mut plain);
    let mut tagged = upload(&g, &mut never, &pool(true));
    assert!(shot(&g, &mut never, &v, &mut tagged) == game, "tags alone changed the picture");
    // a renderer that had it on, then off again
    let mut was = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    was.set_water(&g.device, &g.queue, true);
    let mut grp = upload(&g, &mut was, &pool(true));
    let on = shot(&g, &mut was, &v, &mut grp);
    assert!(on != game, "the control: on is another picture");
    was.set_water(&g.device, &g.queue, false);
    assert!(!was.water());
    assert!(shot(&g, &mut was, &v, &mut grp) == game, "off again: not the game's water");
    // the water as the game draws it: half blue over the red floor
    let [r_, _, b] = rgb(&game, SHALLOW.0, SHALLOW.1);
    assert!((95..=110).contains(&r_) && (95..=110).contains(&b), "the game's water: {:?}", rgb(&game, SHALLOW.0, SHALLOW.1));
}

#[test]
fn on_only_the_water_changes_and_the_shallows_fade() {
    let Some(g) = gpu() else { return };
    let v = view();
    let mut off = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    let mut a = upload(&g, &mut off, &pool(true));
    let game = shot(&g, &mut off, &v, &mut a);
    let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    r.set_water(&g.device, &g.queue, true);
    let mut b = upload(&g, &mut r, &pool(true));
    let px = shot(&g, &mut r, &v, &mut b);
    for (x, y) in DRY {
        assert_eq!(rgb(&px, x, y), rgb(&game, x, y), "the floor outside the pool at ({x}, {y})");
    }
    let (shallow, deep) = (about(&px, SHALLOW.0, SHALLOW.1), about(&px, DEEP.0, DEEP.1));
    // the deep water: half blue over its floor, the red of it dimmed by the
    // 3 units of water over it (`water_bottom`)
    assert!((65..=90).contains(&deep[0]) && deep[2] >= 85, "the deep water: {deep:?}");
    // the shallow water fades to its floor (0.1 under it: about an eighth of
    // its alpha left), with what foam there is
    assert!(shallow[0] >= 160 && shallow[2] <= 60, "the shallows show their floor: {shallow:?} (the game's {:?})", rgb(&game, SHALLOW.0, SHALLOW.1));
    // and the water moves: another time, another picture
    r.scroll_time = Some(3.7);
    let later = shot(&g, &mut r, &v, &mut b);
    assert!(later != px, "the ripples do not move");
}

#[test]
fn the_copy_is_made_only_while_water_is_in_view() {
    let Some(g) = gpu() else { return };
    let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    r.set_water(&g.device, &g.queue, true);
    let mut grp = upload(&g, &mut r, &pool(true));
    shot(&g, &mut r, &view(), &mut grp);
    let (made, bytes) = r.water_copies();
    assert!(made >= 1, "the pool in view: a copy each frame");
    assert!(bytes > 0 && bytes <= 256 * 256 * 8, "a 64-pixel frame's copy: {bytes} bytes");
    // from beyond its edge, looking away from it: none
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(60.0, HALF, 0.0);
    let away = View { view_proj: proj * glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::X, Vec3::Y), eye, ..view() };
    render::capture(&g.device, &g.queue, &mut r, SIZE, SIZE, &away, &[Draw::Group(&grp)], None);
    assert_eq!(r.water_copies().0, made, "no water in view, no copy");
    // and none at all with no water tagged
    let mut dry = upload(&g, &mut r, &pool(false));
    render::capture(&g.device, &g.queue, &mut r, SIZE, SIZE, &view(), &[Draw::Group(&dry)], None);
    assert_eq!(r.rewater(&g.device, &mut dry), 0);
    assert_eq!(r.water_copies().0, made, "a pool not tagged: no copy");
}

#[test]
fn only_runs_with_water_are_recorded_again() {
    let Some(g) = gpu() else { return };
    let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    // 40 parts: the first run of 32 dry, the water in the second
    let mut models: Vec<esf::Model> = (0..39).map(|k| quad(k as f32, k as f32 + 0.5, 0.5, -1.0, [0.5; 3], layer(0, 255))).collect();
    models.push(pool(true).pop().unwrap());
    let mut grp = upload(&g, &mut r, &models);
    assert_eq!(r.rewater(&g.device, &mut grp), 0, "nothing changed");
    r.set_water(&g.device, &g.queue, true);
    assert_eq!(r.rewater(&g.device, &mut grp), 1, "on: the run with water, alone");
    assert_eq!(r.rewater(&g.device, &mut grp), 0, "and only once");
    r.set_water(&g.device, &g.queue, true);
    assert_eq!(r.rewater(&g.device, &mut grp), 0, "on again: nothing");
    r.set_water(&g.device, &g.queue, false);
    assert_eq!(r.rewater(&g.device, &mut grp), 1, "off: that run again");
}

#[test]
fn two_river_sections_meet_without_a_lighting_step() {
    let Some(g) = gpu() else { return };
    let v = View { sun: Vec3::splat(0.65), sun_dir: Vec3::new(0.6, -0.8, 0.0), ..view() };
    let mut left = quad(-HALF, 0.0, HALF, 0.0, [0.0; 3], layer(3, 220));
    let mut right = quad(0.0, HALF, HALF, 0.0, [0.0; 3], layer(3, 220));
    left.water_batches = vec![true];
    right.water_batches = vec![true];
    for pos in left.pos.iter_mut().chain(&mut right.pos) {
        pos[1] = pos[2] * 0.001;
    }
    // The same river edge in two zones. The right mesh inherits a bank
    // normal and a different sun bake at the join, as in Mayfly Glade.
    for k in [0, 1] {
        right.normal[k] = [0.6, 0.8, 0.0];
        right.color[k][3] = 0.4;
    }
    for lit in [false, true] {
        let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
        r.scroll_time = Some(1.25);
        r.set_dynamic_lighting(&g.device, lit);
        let mut grp = upload(&g, &mut r, &[left.clone(), right.clone()]);
        // (over the whole length of the join: a seam is there all along it,
        // a ripple only here and there)
        let step = |px: &[u8]| ((8..56).map(|y| rgb(px, 31, y)[0] as i32 - rgb(px, 32, y)[0] as i32).sum::<i32>() / 48).unsigned_abs();
        let off = shot(&g, &mut r, &v, &mut grp);
        assert!(step(&off) > 30, "control should show the seam, lit={lit}");
        r.set_water(&g.device, &g.queue, true);
        let on = shot(&g, &mut r, &v, &mut grp);
        assert!(step(&on) < 5, "river brightness jumps by {}, lit={lit}", step(&on));

        // A flat, partly shaded pool crossing the same boundary must not
        // grow a bright stripe through its middle.
        let mut pool = quad(-HALF, HALF, HALF, 0.0, [0.0; 3], layer(3, 220));
        pool.water_batches = vec![true];
        for c in &mut pool.color {
            c[3] = 0.4;
        }
        let mut flat = upload(&g, &mut r, &[pool]);
        let px = shot(&g, &mut r, &v, &mut flat);
        assert!(rgb(&px, 32, 24)[0] < 80, "flat water lost its shade, lit={lit}");
    }
}

/// The game's clear night is violet, and the sea under it is not: neither the
/// sky in its mirror, its foam and ripples nor the haze near by. Far off, where
/// the fog has it all, it is the sky's own. A day's sky is mirrored as it is.
#[test]
fn a_violet_night_is_no_purple_sea() {
    let Some(g) = gpu() else { return };
    let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(0.0, 2.0, 18.0);
    let at = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(0.0, 0.0, 6.0), Vec3::Y);
    // (22:00: the light comes from under the horizon; the fog a pixel's own,
    // as one quad's corners are behind the eye)
    let night = Vec3::new(90.0, 0.0, 255.0) / 255.0;
    let mut water = quad(-HALF, HALF, HALF, 0.0, [0.1, 0.2, 0.2], layer(3, 220));
    water.water_batches = vec![true];
    let models = [quad(-HALF, HALF, HALF, -0.3, [0.0; 3], layer(0, 255)), water];
    let violet = |c: [u8; 3]| c[0].min(c[2]) as i32 - c[1] as i32;
    for lit in [false, true] {
        let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
        r.scroll_time = Some(1.25);
        r.set_dynamic_lighting(&g.device, lit);
        r.set_water(&g.device, &g.queue, true);
        let mut grp = upload(&g, &mut r, &models);
        let mut look = |sky: Vec3, fog: Option<(f32, f32, Vec3)>| {
            let v = View { eye, sun: sky, ambient: Vec3::splat(0.3), sun_dir: Vec3::new(0.5, 0.87, 0.0), clear: sky, fog, storm_fog: 1.0, ..View::daylight(proj * at) };
            about(&shot(&g, &mut r, &v, &mut grp), 32, 30)
        };
        for fog in [None, Some((1.0, 60.0, night))] {
            let c = look(night, fog);
            assert!(violet(c) < 4, "the night's sea, lit={lit}, fog={}: {c:?}", fog.is_some());
        }
        let far = look(night, Some((0.5, 1.0, night)));
        assert!(violet(far) > 60, "the control: all fog, the sky's own, lit={lit}: {far:?}");
    }
    for c in [Vec3::new(0.4, 0.6, 1.0), Vec3::new(0.77, 0.36, 0.73), Vec3::new(1.0, 0.69, 0.22)] {
        assert_eq!(render::moonlit(c), c, "a day's sky and a sunset's stay");
    }
    let moon = render::moonlit(night);
    assert!(moon.x < moon.y && moon.y < moon.z, "{moon}");
}

#[test]
fn it_draws_with_dynamic_lighting_and_both_shadows() {
    let Some(g) = gpu() else { return };
    let lights = Lights::new(&[PointLight { at: Vec3::new(2.0, 3.0, 1.0), range: 15.0, color: Vec3::new(0.6, 0.6, 0.3), fixed: false, over_bake: false, key: 1 }]);
    let v = View { lights: Some(lights), sun: Vec3::splat(0.5), ..view() };
    let make = |water: bool| {
        let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
        // the waves where they were in the other picture
        r.scroll_time = Some(1.25);
        r.set_dynamic_lighting(&g.device, true);
        r.set_sun_shadows(&g.device, true);
        r.set_light_shadows(&g.device, true);
        r.set_water(&g.device, &g.queue, water);
        r
    };
    let mut off = make(false);
    let mut a = upload(&g, &mut off, &pool(true));
    let game = shot(&g, &mut off, &v, &mut a);
    let mut on = make(true);
    assert!(on.water(), "on with every lighting");
    let mut b = upload(&g, &mut on, &pool(true));
    let px = shot(&g, &mut on, &v, &mut b);
    assert!(px != game, "lit, the water is not the game's");
    for (x, y) in DRY {
        assert_eq!(rgb(&px, x, y), rgb(&game, x, y), "lit, the floor outside the pool at ({x}, {y})");
    }
    // turned on after the lighting's pipelines were made, and the other way
    let mut late = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    late.scroll_time = Some(1.25);
    late.set_water(&g.device, &g.queue, true);
    late.set_dynamic_lighting(&g.device, true);
    late.set_sun_shadows(&g.device, true);
    late.set_light_shadows(&g.device, true);
    let mut c = upload(&g, &mut late, &pool(true));
    assert!(shot(&g, &mut late, &v, &mut c) == px, "the order they were turned on in matters not");
    let _ = Mat4::IDENTITY;
}

/// Seen low along the water toward a green wall standing at its far edge:
/// on, the water under the wall's foot takes the wall's green (the scene's
/// reflection, read from a copy whose texture is larger than the frame);
/// off, it is the game's blue over the red floor.
#[test]
fn the_water_reflects_what_stands_beside_it() {
    let Some(g) = gpu() else { return };
    let mut water = quad(-30.0, 30.0, 1.0, 0.0, [0.0, 0.0, 0.8], layer(3, 128));
    // over z -40 to 10 (the quad's z runs -z..z: move it)
    for p in &mut water.pos {
        p[2] = if p[2] < 0.0 { -40.0 } else { 10.0 };
    }
    water.water_batches = vec![true];
    let mut floor = quad(-30.0, 30.0, 1.0, -3.0, [0.5, 0.0, 0.0], layer(0, 255));
    for p in &mut floor.pos {
        p[2] = if p[2] < 0.0 { -40.0 } else { 10.0 };
    }
    // the wall at z -30, facing the camera, from the water up
    let c = [0.0, 0.9, 0.0, 1.0];
    let wall = esf::Model {
        pos: vec![[-30.0, 0.0, -30.0], [30.0, 0.0, -30.0], [30.0, 12.0, -30.0], [-30.0, 12.0, -30.0]],
        uv: vec![[0.0; 2]; 4],
        normal: vec![[0.0, 0.0, 1.0]; 4],
        color: vec![c; 4],
        // both windings: seen from either side
        batches: vec![esf::Batch { material: 0, layers: vec![layer(0, 255)], indices: vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], lod: None }],
        ..Default::default()
    };
    let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(0.0, 1.5, 10.0);
    let v = View { view_proj: proj * glam::camera::rh::view::look_at_mat4(eye, Vec3::new(0.0, 0.0, -30.0), Vec3::Y), eye, ..view() };
    let models = [floor, wall, water];
    let mut off = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    let mut a = upload(&g, &mut off, &models);
    let game = shot(&g, &mut off, &v, &mut a);
    let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
    r.scroll_time = Some(0.0);
    r.set_water(&g.device, &g.queue, true);
    let mut b = upload(&g, &mut r, &models);
    let px = shot(&g, &mut r, &v, &mut b);
    assert!(r.water_copies().1 > (SIZE * SIZE * 8) as u64, "the copy's texture is larger than the frame");
    // the water's rows under the wall's foot (the frame's middle down)
    let green = |p: &[u8]| (33..48).flat_map(|y| (8..56).map(move |x| (x, y))).map(|(x, y)| rgb(p, x, y)[1] as u32).max().unwrap();
    let (was, now) = (green(&game), green(&px));
    assert!(was < 30, "the game's water has no green: {was}");
    assert!(now > was + 40, "on, the wall's green reflected in it: {now} (the game's {was})");
    // and the wall itself is the same
    assert_eq!(rgb(&px, 32, 20), rgb(&game, 32, 20), "the wall");
}

/// A storm's waves (`Renderer::sea`): with none, or none here (the water
/// sheltered), byte for byte the calm water; in a storm the deep water is
/// another picture, more so in a harder one, it moves, and nothing outside
/// the pool changes. Seen from the side, with every lighting too.
#[test]
fn a_storm_raises_waves_on_open_water_only() {
    let Some(g) = gpu() else { return };
    let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(0.0, 9.0, 22.0);
    let side = View { view_proj: proj * glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y), eye, sun: Vec3::splat(0.5), ambient: Vec3::splat(0.2), ..view() };
    let sea = |strength: f32, open: u8| Some(render::Sea { strength, toward: [0.8, 0.6], level: Some(0.0), open: Box::new([open; render::SEA_CELLS * render::SEA_CELLS]) });
    for lit in [false, true] {
        let mut r = Renderer::new(&g.device, &g.queue, render::TARGET_FORMAT);
        r.scroll_time = Some(1.25);
        r.set_dynamic_lighting(&g.device, lit);
        r.set_sun_shadows(&g.device, lit);
        r.set_water(&g.device, &g.queue, true);
        // deep all over: no shore
        let mut models = pool(true);
        models[0].pos.iter_mut().for_each(|p| p[1] = -3.0);
        let mut grp = upload(&g, &mut r, &models);
        let calm = shot(&g, &mut r, &side, &mut grp);
        let mut with = |r: &mut Renderer, s: Option<render::Sea>, t: f32| {
            r.sea = s;
            r.scroll_time = Some(t);
            shot(&g, r, &side, &mut grp)
        };
        assert!(with(&mut r, sea(0.0, 255), 1.25) == calm, "lit {lit}: no storm, the calm water");
        assert!(with(&mut r, sea(1.0, 0), 1.25) == calm, "lit {lit}: a storm on sheltered water");
        let apart = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>();
        let (light, heavy) = (with(&mut r, sea(0.15, 255), 1.25), with(&mut r, sea(1.0, 255), 1.25));
        assert!(apart(&light, &calm) > 1000 && apart(&heavy, &calm) > apart(&light, &calm) * 3 / 2, "lit {lit}: {} light, {} heavy", apart(&light, &calm), apart(&heavy, &calm));
        assert!(with(&mut r, sea(1.0, 255), 2.0) != heavy, "lit {lit}: the waves stand still");
        for (x, y) in [(1, 60), (62, 60), (32, 2)] {
            assert_eq!(rgb(&heavy, x, y), rgb(&calm, x, y), "lit {lit}: outside the pool at ({x}, {y})");
        }
        assert!(with(&mut r, None, 1.25) == calm, "lit {lit}: calm again");
    }
}
