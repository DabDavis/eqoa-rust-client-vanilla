//! The lighting's, the water's and the storms' drawing programs compiled ahead of their
//! use (`render::ahead`): what the thread made and threw away is what the
//! renderer then makes, so turning everything on compiles nothing more. Its
//! own binary: the pipeline cache is process-wide. Vulkan only
//! (`WGPU_BACKEND=vulkan`): elsewhere it skips.

use render::ahead::{self, Want};
use render::{pipecache, rt, Renderer};
use std::time::{Duration, Instant};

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

/// The cache's bytes in an order of their own: a driver may give the same
/// pipelines back in another.
fn kept(device: &wgpu::Device) -> (usize, u64) {
    let data = pipecache::of(device).expect("open").get_data().expect("kept");
    (data.len(), data.iter().map(|&b| b as u64).sum())
}

#[test]
fn the_renderer_makes_nothing_the_thread_has_not() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let dir = std::env::temp_dir().join(format!("eqoa-ahead-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    pipecache::set_folder(Some(dir.clone()));
    rt::set_wanted(true);
    if !adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        // nothing kept: nothing is made ahead, and the frame waits for nothing
        let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
        let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
        assert!(r.programs_ready(&device, &queue, Want { lit: true, water: true, ..Default::default() }) && !ahead::at_work());
        eprintln!("SKIP: {} ({:?}) has no pipeline cache", adapter.get_info().name, adapter.get_info().backend);
        return;
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    println!("{} ({:?}), traces: {}", adapter.get_info().name, adapter.get_info().backend, r.ray_traceable());

    // nothing asked for: nothing to wait for
    assert!(r.programs_ready(&device, &queue, Want::default()) && !ahead::at_work());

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
    let mut before = kept(&device);
    // (a driver whose cache holds nothing of what it compiled, llvmpipe's: the
    // bytes say nothing there; the rest is held)
    let keeps = before.0 > 1024;
    for (name, want) in steps {
        let (frames, waited) = wait(&mut r, &device, &queue, want);
        assert!(frames > 0, "{name}: nothing was made ahead");
        let made = kept(&device);
        assert_eq!(ahead::error(), None, "{name}");
        assert!(!keeps || made.0 > before.0, "{name}: the thread added nothing to the cache");
        let took = turn(&mut r, &device, &queue, want);
        let after = kept(&device);
        println!("{name}: ahead in {waited:.0?} over {frames} frames, then {took:.0?} on the frame; {} KB kept", after.0 / 1024);
        assert_eq!(made, after, "{name}: the renderer compiled what the thread had not");
        // the renderer drew what was asked, not less
        assert_eq!((r.dynamic_lighting(), r.water()), (want.lit, want.water), "{name}");
        assert_eq!(r.sun_shadow_drawn().is_some(), want.sun, "{name}");
        // and turned to less, or back, nothing is waited for
        for less in [Want { points: false, ..want }, Want { water: false, ..want }, want] {
            assert!(r.programs_ready(&device, &queue, less), "{name}: {less:?}");
        }
        before = after;
    }

    // changed while a thread is at it: that one stops, the next is begun, and
    // what was asked last is what is ready
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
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
