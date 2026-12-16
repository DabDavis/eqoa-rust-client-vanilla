//! The PS2 particles' cost (`Renderer::set_ps2_particles`), measured: the Red
//! Swarming Death's swarm (nine emitters of 14 faint puffs, blend 3, no Z
//! write: claude-notes/red-swarming-death-particles-20261109.md) drawn over a
//! 1920 by 1080 frame and a 2560 by 1440 one, frame after frame, the particles' switch on and off.
//! Ignored by default (a timing, not a check): run with
//! `cargo test -p render --release --test particles16_perf -- --ignored --nocapture`.

use glam::{Mat4, Vec3};
use render::billboard::{Batch, Quad};
use render::Renderer;


/// A 64 by 64 puff: white, its alpha a soft disc (the swarm's 8-bit puff).
fn puff(id: i32) -> Option<esf::Image> {
    (id == 7).then(|| {
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64 {
            for x in 0..64 {
                let (dx, dy) = (x as f32 - 31.5, y as f32 - 31.5);
                let a = (1.0 - (dx * dx + dy * dy).sqrt() / 32.0).max(0.0);
                rgba.extend([255, 255, 255, (a * 255.0) as u8]);
            }
        }
        esf::Image { width: 64, height: 64, rgba, alpha: true }
    })
}

/// `swarms` swarms of nine emitters of 14 puffs each round `at`, the
/// swarm's sizes (half 0.376 to 0.75, times its 1.3) and alphas (red,
/// 0.25 to 0.1), its formation 1.6 across.
fn swarm(at: Vec3, swarms: usize) -> Vec<Batch> {
    let mut out = Vec::new();
    for s in 0..swarms {
        let base = at + Vec3::new(s as f32 * 2.5, 0.0, 0.0);
        for e in 0..9 {
            let a = e as f32 / 9.0 * std::f32::consts::TAU;
            let node = base + Vec3::new(a.cos() * 0.8, (e % 3) as f32 * 0.4, a.sin() * 0.8);
            let quads = (0..14)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    let half = (0.376 + 0.374 * t) * 1.3;
                    Quad { center: (node + Vec3::new(0.0, t * 0.5, 0.0)).to_array(), half: [half, half], frame: 0, color: [0.94, 0.24, 0.24, 0.25 - 0.15 * t] }
                })
                .collect();
            out.push(Batch { texture: 7, blend: 3, ztest: true, zwrite: false, quads });
        }
    }
    out
}

/// The GPU's milliseconds for a frame of `batches`, the switch at `on`: the
/// median over `frames` frames, each bracketed by timestamps in its encoder.
#[allow(clippy::too_many_arguments)]
fn time(device: &wgpu::Device, queue: &wgpu::Queue, (w, h): (u32, u32), on: bool, batches: &[Batch], view: Mat4, proj: Mat4, frames: usize) -> f64 {
    let mut r = Renderer::new(device, queue, render::TARGET_FORMAT);
    r.set_ps2_sums(true);
    r.set_ps2_particles(on);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("perf"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: render::TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let tv = target.create_view(&Default::default());
    let depth = render::depth_view(device, w, h);
    let n = frames as u32 * 2;
    let qs = device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: n });
    let size = u64::from(n) * 8;
    let resolve = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    // a warm-up: pipelines and targets made
    for _ in 0..10 {
        let mut enc = device.create_command_encoder(&Default::default());
        r.draw_billboards(device, queue, &mut enc, &tv, &depth, view, proj, batches, &puff);
        queue.submit([enc.finish()]);
    }
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    for i in 0..frames as u32 {
        let mut enc = device.create_command_encoder(&Default::default());
        enc.write_timestamp(&qs, 2 * i);
        r.draw_billboards(device, queue, &mut enc, &tv, &depth, view, proj, batches, &puff);
        enc.write_timestamp(&qs, 2 * i + 1);
        queue.submit([enc.finish()]);
    }
    let mut enc = device.create_command_encoder(&Default::default());
    enc.resolve_query_set(&qs, 0..n, &resolve, 0);
    enc.copy_buffer_to_buffer(&resolve, 0, &read, 0, size);
    queue.submit([enc.finish()]);
    read.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let period = f64::from(queue.get_timestamp_period());
    let data = read.slice(..).get_mapped_range().expect("mapped");
    let ts: &[u64] = bytemuck::cast_slice(&data);
    let mut ms: Vec<f64> = ts.chunks(2).map(|p| p[1].saturating_sub(p[0]) as f64 * period / 1e6).collect();
    ms.sort_by(f64::total_cmp);
    ms[ms.len() / 2]
}

#[test]
#[ignore]
fn the_swarm_with_and_without_the_ps2_particles() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("an adapter");
    let info = adapter.get_info();
    println!("adapter: {} ({:?}, {:?})", info.name, info.backend, info.device_type);
    assert!(render::fog16::supported(&adapter), "no float colour buffers");
    let want = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    assert!(adapter.features().contains(want), "the adapter has no timestamps inside encoders");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: want, ..Default::default() })).unwrap();
    let eye = Vec3::new(0.0, 1.5, 0.0);
    for size in [(1920, 1080), (2560, 1440)] {
        let proj: Mat4 = glam::camera::rh::proj::directx::perspective(1.0, size.0 as f32 / size.1 as f32, 0.5, 1000.0);
        for (what, dist, swarms, behind) in [
            ("one swarm 12 away", 12.0, 1, false),
            ("one swarm 4 away", 4.0, 1, false),
            ("three swarms 8 away", 8.0, 3, false),
            ("one swarm 12 away + one behind the eye", 12.0, 1, true),
        ] {
            let at = Vec3::new(0.0, 1.0, -dist);
            let view = glam::camera::rh::view::look_at_mat4(eye, at, Vec3::Y);
            let mut b = swarm(at, swarms);
            if behind {
                b.extend(swarm(Vec3::new(0.0, 1.0, 6.0), 1));
            }
            let off = time(&device, &queue, size, false, &b, view, proj, 300);
            let on = time(&device, &queue, size, true, &b, view, proj, 300);
            println!("{}x{} {what}: GPU Exact {off:.3} ms, PS2 {on:.3} ms ({:+.3} ms)", size.0, size.1, on - off);
        }
    }
}

/// A digest of each scene's picture at 1920 by 1080, the PS2 particles on
/// (sums, then the sequential reference): to compare two builds' pictures.
#[test]
#[ignore]
fn the_swarm_pictures_digest() {
    use std::hash::{Hash, Hasher};
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("an adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let (w, h) = (1920, 1080);
    let proj: Mat4 = glam::camera::rh::proj::directx::perspective(1.0, w as f32 / h as f32, 0.5, 1000.0);
    let eye = Vec3::new(0.0, 1.5, 0.0);
    for sequential in [false, true] {
        for (what, dist, swarms, behind) in [("near", 4.0, 1, false), ("three", 8.0, 3, false), ("behind", 12.0, 1, true)] {
            let at = Vec3::new(0.0, 1.0, -dist);
            let v = glam::camera::rh::view::look_at_mat4(eye, at, Vec3::Y);
            let mut b = swarm(at, swarms);
            if behind {
                b.extend(swarm(Vec3::new(0.0, 1.0, 6.0), 1));
            }
            let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
            r.set_ps2_sums(true);
            r.set_ps2_particles(true);
            r.set_ps2_sequential(sequential);
            let view = render::View { clear: Vec3::new(0.2, 0.3, 0.4), ..render::View::daylight(proj * v) };
            let px = render::capture(&device, &queue, &mut r, w, h, &view, &[], Some((v, proj, &b, &puff)));
            let mut hs = std::collections::hash_map::DefaultHasher::new();
            px.hash(&mut hs);
            println!("digest sequential={sequential} {what}: {:016x}", hs.finish());
        }
    }
}
