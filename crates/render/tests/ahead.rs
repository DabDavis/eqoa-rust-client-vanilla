//! The lighting's, the water's and the storms' drawing programs compiled ahead of their
//! use (`render::ahead`): what the thread made is what the renderer then draws
//! with, so turning everything on has the driver compile nothing on the
//! frame, with the driver's cache open and without one (DirectX 12, Metal),
//! and the picture is the one the frame's own programs draw. Its own binary:
//! the pipeline cache is process-wide. Not on GL, whose programs the frame
//! makes: there it says so and passes.

use glam::Vec3;
use render::ahead::{self, Want};
use render::{pipecache, rt, Draw, GroupPart, Lights, PointLight, Renderer, View};
use std::time::{Duration, Instant};

const SIZE: u32 = 96;

/// `programs_ready` asked as the frames ask it, until it is `true`: how many
/// times it was not, and how long that was.
fn wait(r: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue, want: Want) -> (u32, Duration) {
    let (mut frames, began) = (0, Instant::now());
    while !r.programs_ready(device, queue, want) {
        frames += 1;
        assert!(began.elapsed() < Duration::from_secs(600), "{want:?} never ready");
        std::thread::sleep(Duration::from_millis(16));
    }
    (frames, began.elapsed())
}

/// The options turned to `want`, as the world's frame turns them.
fn turn(r: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue, want: Want) -> Duration {
    let began = Instant::now();
    r.set_traced_light(device, want.gi);
    r.set_traced_reflections(device, want.reflect);
    r.set_sun_shadows(device, want.sun);
    r.set_light_shadows(device, want.points);
    r.set_ray_tracing(device, want.traced);
    r.set_dynamic_lighting(device, want.lit);
    r.set_water(device, queue, want.water);
    if want.storm {
        r.warm_tempest(device, queue);
    }
    began.elapsed()
}

/// A quad over x `x`, z -9 to 9 at height `y`, `rgb`, facing up.
fn quad(x: [f32; 2], y: f32, rgb: [f32; 3], blend: i32, alpha: u8) -> esf::Model {
    let l = esf::Layer { flags: 0, texture: 0, wrap: 0, blend, color: [255, 255, 255, alpha], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
    esf::Model {
        pos: vec![[x[0], y, -9.0], [x[0], y, 9.0], [x[1], y, 9.0], [x[1], y, -9.0]],
        uv: vec![[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        normal: vec![[0.0, 1.0, 0.0]; 4],
        color: vec![[rgb[0], rgb[1], rgb[2], 1.0]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![l], indices: vec![0, 1, 2, 0, 2, 3], lod: None }],
        ..Default::default()
    }
}

/// What `r` draws: a floor with a pool over its right half and a slab over the
/// left, which the sun and a lamp under the camera both throw a shadow of.
fn picture(r: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    r.scroll_time = Some(1.25);
    let mut water = quad([1.0, 9.0], 0.0, [0.0, 0.0, 0.8], 3, 128);
    water.water_batches = vec![true];
    let models = [quad([-10.0, 10.0], -0.5, [0.2, 0.1, 0.0], 0, 255), quad([-6.0, -3.0], 2.0, [0.0, 0.2, 0.0], 0, 255), water];
    let parts: Vec<GroupPart> = models.iter().map(|m| GroupPart { model: m, instances: &[render::IDENTITY], statics: &[], moves: false, baked: false }).collect();
    let mut g = r.upload_group(device, queue, &parts, &|_| None);
    let eye = Vec3::new(0.0, 12.0, 0.0);
    let proj = glam::camera::rh::proj::directx::perspective(80f32.to_radians(), 1.0, 0.1, 1000.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0));
    let lamp = PointLight { at: Vec3::new(-2.0, 5.0, 1.0), range: 18.0, color: Vec3::new(0.7, 0.5, 0.2), fixed: true, over_bake: false, key: 1 };
    let view = View { eye, sun: Vec3::splat(0.5), sun_dir: Vec3::new(0.5, -1.0, 0.2).normalize(), ambient: Vec3::splat(0.15), lights: Some(Lights::new(&[lamp])), ..View::daylight(proj * v) };
    for _ in 0..2 {
        render::capture(device, queue, r, SIZE, SIZE, &view, &[Draw::Group(&g)], None);
        r.rewater(device, &mut g);
    }
    render::capture(device, queue, r, SIZE, SIZE, &view, &[Draw::Group(&g)], None)
}

/// The cache's bytes in an order of their own: a driver may give the same
/// pipelines back in another.
fn kept(device: &wgpu::Device) -> Option<(usize, u64)> {
    let data = pipecache::of(device)?.get_data()?;
    Some((data.len(), data.iter().map(|&b| b as u64).sum()))
}

/// What an adapter's device and a renderer on it are asked for, more at a time.
fn steps(r: &Renderer) -> Vec<(&'static str, Want)> {
    let maps = Want { lit: true, sun: true, points: true, water: true, ..Default::default() };
    let mut steps = vec![
        ("Improved Water alone", Want { water: true, ..Default::default() }),
        ("Dynamic Lighting", Want { lit: true, water: true, ..Default::default() }),
        ("both shadows", maps),
        ("Advanced Weather", Want { storm: true, ..maps }),
    ];
    if r.ray_traceable() {
        let traced = Want { traced: true, ..maps };
        steps.push(("Ray Tracing", traced));
        steps.push(("Advanced Weather, traced", Want { storm: true, ..traced }));
        if r.traced_light_capable() {
            steps.push(("Traced Light and Reflections", Want { gi: Some(rt::Gi::with(rt::GiMode::Bounce)), reflect: true, ..traced }));
        }
    }
    steps
}

#[test]
fn the_renderer_compiles_nothing_the_thread_has() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let dir = std::env::temp_dir().join(format!("eqoa-ahead-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    rt::set_wanted(true);
    let device = || device_of(&adapter);
    if adapter.get_info().backend == wgpu::Backend::Gl {
        // nothing is made ahead, and the frame waits for nothing
        let (device, queue) = device();
        let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
        assert!(r.programs_ready(&device, &queue, Want { lit: true, water: true, ..Default::default() }) && !ahead::at_work());
        eprintln!("SKIP: {} ({:?}): the frame makes them", adapter.get_info().name, adapter.get_info().backend);
        return;
    }

    for cache in [None, Some(dir.clone())] {
        pipecache::set_folder(cache.clone());
        let (device, queue) = device();
        let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
        assert!(cache.is_some() || pipecache::of(&device).is_none(), "the cache is closed");
        println!("{} ({:?}), traces: {}, the driver's cache {}", adapter.get_info().name, adapter.get_info().backend, r.ray_traceable(), if pipecache::of(&device).is_some() { "open" } else { "closed" });

        // nothing asked for: nothing to wait for
        assert!(r.programs_ready(&device, &queue, Want::default()) && !ahead::at_work());

        let mut before = kept(&device);
        // (a driver whose cache holds nothing of what it compiled, llvmpipe's: the
        // bytes say nothing there; the rest is held)
        let keeps = before.is_some_and(|b| b.0 > 1024);
        for (name, want) in steps(&r) {
            let (frames, waited) = wait(&mut r, &device, &queue, want);
            assert!(frames > 0, "{name}: nothing was made ahead");
            let made = kept(&device);
            assert_eq!(ahead::error(), None, "{name}");
            assert!(!keeps || made > before, "{name}: the thread added nothing to the cache");
            let compiled = ahead::compiled();
            let took = turn(&mut r, &device, &queue, want);
            assert_eq!(ahead::compiled(), compiled, "{name}: the renderer had pipelines compiled");
            let after = kept(&device);
            println!("{name}: ahead in {waited:.0?} over {frames} frames, then {took:.0?} on the frame");
            assert_eq!(made, after, "{name}: the renderer compiled what the thread had not, past `kept`");
            // the renderer drew what was asked, not less
            assert_eq!((r.dynamic_lighting(), r.water()), (want.lit, want.water), "{name}");
            assert_eq!(r.sun_shadow_drawn().is_some(), want.sun, "{name}");
            // and turned to less, or back, nothing is waited for or compiled
            for less in [Want { points: false, ..want }, Want { water: false, ..want }, want] {
                assert!(r.programs_ready(&device, &queue, less), "{name}: {less:?}");
                turn(&mut r, &device, &queue, less);
            }
            assert_eq!(ahead::compiled(), compiled, "{name}: turned off and on again");
            before = after;
        }
        // turned back to the maps from the rays: made before, so there still
        let compiled = ahead::compiled();
        let maps = Want { lit: true, sun: true, points: true, water: true, ..Default::default() };
        assert!(r.programs_ready(&device, &queue, maps));
        turn(&mut r, &device, &queue, maps);
        assert_eq!(ahead::compiled(), compiled, "back to the maps");

        // the picture is the one the frame's own programs draw (a device of its
        // own, where nothing was made ahead: the control, it compiles them)
        let ours = picture(&mut r, &device, &queue);
        let (other, its) = device_of(&adapter);
        let mut own = Renderer::new(&other, &its, render::TARGET_FORMAT);
        turn(&mut own, &other, &its, maps);
        assert!(ahead::compiled() >= compiled + 40, "the control compiled {}", ahead::compiled() - compiled);
        assert!(picture(&mut own, &other, &its) == ours, "drawn with what was handed over as with the frame's own");
        let mut plain = Renderer::new(&other, &its, render::TARGET_FORMAT);
        assert!(picture(&mut plain, &other, &its) != ours, "(and the lighting, the shadows and the water are in it)");

        // the renderer gone, nothing is kept for its device: the next one's
        // frame compiles its own
        drop(r);
        let mut next = Renderer::new(&device, &queue, render::TARGET_FORMAT);
        let compiled = ahead::compiled();
        turn(&mut next, &device, &queue, Want { lit: true, ..Default::default() });
        // (a PC's built-in card draws the zones' depth first: one more, and a
        // tested one of each of the sky's five and Improved Sky's three)
        let info = adapter.get_info();
        let first = info.device_type == wgpu::DeviceType::IntegratedGpu && matches!(info.backend, wgpu::Backend::Vulkan | wgpu::Backend::Dx12);
        assert_eq!(ahead::compiled(), compiled + if first { 19 } else { 10 }, "kept past its renderer");
    }

    // changed while a thread is at it: that one stops, the next is begun, and
    // what was asked last is what is ready
    let maps = Want { lit: true, sun: true, points: true, water: true, ..Default::default() };
    let (device, queue) = device();
    let mut other = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    assert!(!other.programs_ready(&device, &queue, maps) && ahead::at_work());
    let water = Want { water: true, ..Default::default() };
    // (the first holds it too: it goes on, and is waited for)
    assert!(!other.programs_ready(&device, &queue, water));
    wait(&mut other, &device, &queue, maps);
    assert!(other.programs_ready(&device, &queue, water));

    // the renderer let go of under it, and the program's end: it stops
    let mut third = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    assert!(!third.programs_ready(&device, &queue, maps));
    drop(third);
    ahead::finish();
    assert!(!ahead::at_work());

    pipecache::set_folder(None);
    let _ = std::fs::remove_dir_all(&dir);
}

fn device_of(adapter: &wgpu::Adapter) -> (wgpu::Device, wgpu::Queue) {
    pollster::block_on(adapter.request_device(&render::packed::device_descriptor(adapter))).unwrap()
}
