//! The options' picture finish (the owner's of 2026-12-07), each off by
//! default and the picture then exactly as before:
//!
//! - Edge Smoothing (`render::finish`): a hard stair edge comes out with
//!   steps between its two sides; a flat picture is kept byte for byte, and
//!   the paint on a surface is not smeared.
//! - Glow (`render::finish`): a bright patch lights the dark round it and the
//!   far corner stays dark; a picture with nothing bright is kept; the
//!   Brightness table still takes every pixel; with Halo a bright disc keeps
//!   the darker crater in it (the glow goes round a bright thing, not over
//!   it), with Full (Glow as first made) both go to white.
//! - Texture Filtering (`render::set_anisotropy`, shader.wgsl's `gs_texel`):
//!   a surface faced square takes the GS's level at every depth as with it
//!   off; a floor of fine stripes running away from the camera shimmers much
//!   less (its far rows nearer their average).
//! - HDR Lighting (`render::set_hdr`, lit.wgsl): a light that takes a grey
//!   floor past full brightens it past the grey, toward white and never
//!   past it; with no light past full the picture is as with it off.
//!
//! Needs a graphics adapter (any backend); without one it says so and passes.

use glam::Vec3;
use render::finish::GlowLook;
use render::{Draw, Lights, PointLight, Renderer, TextureSource, View};

/// The global switches (`set_anisotropy`, `set_hdr`, `set_mipmaps`) are the
/// process's: one test at a time.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap())
}

/// A texture's bytes, row after row.
fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture, (w, h): (u32, u32)) -> Vec<u8> {
    let row = (w * 4).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buf.slice(..).get_mapped_range().unwrap();
    (0..h as usize).flat_map(|y| data[y * row as usize..y * row as usize + w as usize * 4].to_vec()).collect()
}

const W: u32 = 32;

/// `px` (W x W RGBA) as the scene, through the curve's passes: Edge Smoothing
/// and Glow as asked, then the table (`table`, or none) into a target; that
/// target's bytes.
fn finished(device: &wgpu::Device, queue: &wgpu::Queue, px: &[u8], fxaa: bool, glow: GlowLook, table: Option<[u8; 256]>) -> Vec<u8> {
    in_snow(device, queue, px, fxaa, glow, table, 0.0)
}

/// `finished` with `white` of the ground about under snow.
fn in_snow(device: &wgpu::Device, queue: &wgpu::Queue, px: &[u8], fxaa: bool, glow: GlowLook, table: Option<[u8; 256]>, white: f32) -> Vec<u8> {
    let mut r = Renderer::new(device, queue, render::TARGET_FORMAT);
    r.curve.finish.white = white;
    r.curve.set(table);
    r.curve.finish.set(fxaa, glow);
    let scene = r.curve.scene_target(device, (W, W)).expect("the scene's texture");
    drop(scene);
    queue.write_texture(
        r.curve.scene_texture().unwrap().as_image_copy(),
        px,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(W * 4), rows_per_image: Some(W) },
        wgpu::Extent3d { width: W, height: W, depth_or_array_layers: 1 },
    );
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: W, height: W, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: render::TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut enc = device.create_command_encoder(&Default::default());
    assert!(r.curve.finishing(), "either on: the passes wait for the plates");
    r.curve.finish_scene(queue, &mut enc);
    r.curve.apply(queue, &mut enc, &target.create_view(&Default::default()));
    queue.submit([enc.finish()]);
    read(device, queue, &target, (W, W))
}

fn picture(f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let f = &f;
    (0..W).flat_map(|y| (0..W).flat_map(move |x| f(x, y)).collect::<Vec<_>>()).collect()
}

fn at(px: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

#[test]
fn off_there_is_no_pass() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    assert!(r.curve.scene_target(&device, (W, W)).is_none(), "no table, Edge Smoothing and Glow off: the target itself");
    assert!(!r.curve.finishing());
    r.curve.finish.set(true, GlowLook::Off);
    assert!(r.curve.scene_target(&device, (W, W)).is_some(), "Edge Smoothing: the scene in the curve's texture");
    r.curve.finish.set(false, GlowLook::Off);
    assert!(r.curve.scene_target(&device, (W, W)).is_none(), "and off again: none");
}

/// What is drawn after Edge Smoothing (the name plates) goes where it left the
/// scene (`Curve::scene_now`), and the last pass shows it, with Glow and
/// without; with Edge Smoothing off, or the champagne, the scene stays put.
#[test]
fn what_comes_after_edge_smoothing_is_shown() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    // (one renderer through all of them: what one frame kept is made again for the next)
    for (fxaa, glow, woozy) in [(true, GlowLook::Halo, false), (true, GlowLook::Off, false), (false, GlowLook::Halo, false), (true, GlowLook::Halo, true), (true, GlowLook::Off, false)] {
        r.curve.finish.set(fxaa, glow);
        r.curve.finish.woozy = woozy.then_some(render::finish::Woozy { amount: 1.0, time: 0.0, sway: false });
        let scene = r.curve.scene_target(&device, (W, W)).expect("the scene's texture");
        assert!(r.curve.scene_now().is_none(), "nothing has gone over it yet");
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: W, height: W, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: render::TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut enc = device.create_command_encoder(&Default::default());
        let fill = |enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, k: f64| {
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: k, g: k, b: k, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        };
        fill(&mut enc, &scene, 0.2);
        r.curve.finish_scene(&queue, &mut enc);
        let now = r.curve.scene_now();
        assert_eq!(now.is_some(), fxaa && !woozy, "{fxaa} {glow:?} {woozy}");
        fill(&mut enc, now.as_ref().unwrap_or(&scene), 0.4);
        r.curve.apply(&queue, &mut enc, &target.create_view(&Default::default()));
        queue.submit([enc.finish()]);
        assert_eq!(at(&read(&device, &queue, &target, (W, W)), 9, 9), [102, 102, 102, 255], "{fxaa} {glow:?} {woozy}");
    }
}

#[test]
fn edge_smoothing_steps_a_stair_and_keeps_the_flat() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    // a stair: white below a line two pixels across for one down
    let stair = picture(|x, y| if 2 * y > x + 8 { [255, 255, 255, 255] } else { [0, 0, 0, 255] });
    let out = finished(&device, &queue, &stair, true, GlowLook::Off, None);
    let between = out.chunks(4).filter(|p| p[0] > 20 && p[0] < 235).count();
    assert!(between >= 8, "steps between black and white along the stair: {between}");
    for (x, y) in [(28, 2), (2, 28)] {
        assert_eq!(at(&out, x, y), at(&stair, x, y), "away from the edge as it was at ({x}, {y})");
    }
    let flat = picture(|x, y| [(x * 3) as u8, (y * 2) as u8, 90, 255]);
    let gentle = finished(&device, &queue, &flat, true, GlowLook::Off, None);
    assert_eq!(gentle, flat, "a gentle picture, no edges: byte for byte");
}

/// A painted hill against a pale sky, as an eye would see it (each pixel the
/// mean of 256 points) and as it is drawn (each its middle's point): smoothed,
/// the hill's side comes to less than half as far from the first, and the
/// paint on it (contrasts of up to a third, four pixels apart) stays about as
/// near it as it was: 24.7 to 10.8 of 255, and 3.9 to 4.4. A blend along every
/// contrast, the way before, took the paint to 9.8 ("makes everything blurry
/// and washed out", Live petition 8133) and the side only to 18.0.
#[test]
fn edge_smoothing_keeps_the_paint_on_a_surface() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    let hill = |x: f32, y: f32| y > 9.3 + 0.31 * x;
    let light = |x: f32, y: f32| match hill(x, y) {
        true => 0.42 + 0.17 * (1.5 * x + 0.5 * y).sin() * (0.4 * x - 1.4 * y).cos(),
        false => 0.8,
    };
    let mean = |x: u32, y: u32| (0..256).map(|i| light(x as f32 + ((i % 16) as f32 + 0.5) / 16.0, y as f32 + ((i / 16) as f32 + 0.5) / 16.0)).sum::<f32>() / 256.0 * 255.0;
    let drawn = picture(|x, y| {
        let v = (light(x as f32 + 0.5, y as f32 + 0.5) * 255.0).round() as u8;
        [v, v, v, 255]
    });
    let smooth = finished(&device, &queue, &drawn, true, GlowLook::Off, None);
    // how far a picture is from the eye's, on the hill's side and on the hill
    let far = |px: &[u8], side: bool| -> f32 {
        let (mut sum, mut n) = (0.0, 0.0);
        for (x, y) in (2..W - 2).flat_map(|x| (2..W - 2).map(move |y| (x, y))) {
            let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(i, j)| hill(x as f32 + i, y as f32 + j));
            let (cut, on) = (corners.iter().any(|&c| c != corners[0]), corners.iter().all(|&c| c));
            if (side && cut) || (!side && on) {
                sum += (at(px, x, y)[0] as f32 - mean(x, y)).powi(2);
                n += 1.0;
            }
        }
        assert!(n > 20.0);
        (sum / n).sqrt()
    };
    let (side, paint) = ((far(&drawn, true), far(&smooth, true)), (far(&drawn, false), far(&smooth, false)));
    assert!(side.1 < 0.5 * side.0, "the hill's side: {side:?}");
    assert!(paint.1 < 1.25 * paint.0, "the paint on it: {paint:?}");
}

#[test]
fn glow_lights_the_dark_round_a_bright_patch() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    let patch = picture(|x, y| if (14..18).contains(&x) && (14..18).contains(&y) { [255, 240, 200, 255] } else { [10, 10, 10, 255] });
    let out = finished(&device, &queue, &patch, false, GlowLook::Halo, None);
    let near = at(&out, 20, 16);
    assert!(near[0] > 20, "four pixels off the patch, lit by it: {near:?}");
    assert!(at(&out, 16, 16)[0] >= 254, "the patch itself still full: {:?}", at(&out, 16, 16));
    assert_eq!(at(&out, 0, 0), [10, 10, 10, 255], "the far corner as it was");
    let dim = picture(|x, y| [(60 + x * 3) as u8, (50 + y * 3) as u8, 100, 255]);
    assert_eq!(finished(&device, &queue, &dim, false, GlowLook::Halo, None), dim, "nothing bright: byte for byte");
    // the Brightness table over the scene and its glow
    let turned: [u8; 256] = std::array::from_fn(|i| 255 - i as u8);
    let through = finished(&device, &queue, &patch, false, GlowLook::Halo, Some(turned));
    assert_eq!(at(&through, 0, 0), [245, 245, 245, 255], "the corner through the table");
    assert!(at(&through, 20, 16)[0] < 235, "the glow through it too: {:?}", at(&through, 20, 16));
    // both: the stair smoothed and the glow over it
    let both = finished(&device, &queue, &patch, true, GlowLook::Halo, None);
    assert!(at(&both, 20, 16)[0] > 20, "Glow with Edge Smoothing: {:?}", at(&both, 20, 16));
}

#[test]
fn glow_keeps_a_bright_things_own_detail() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    // a moon: an 8x8 disc at 250 with a 2x2 crater at 215 in it, on a dark sky.
    // Added over the disc, the glow took both to 255 and the crater was gone.
    let moon = picture(|x, y| match (x, y) {
        (15..17, 15..17) => [215, 215, 215, 255],
        (12..20, 12..20) => [250, 250, 250, 255],
        _ => [40, 30, 90, 255],
    });
    let out = finished(&device, &queue, &moon, false, GlowLook::Halo, None);
    let (rim, crater) = (at(&out, 13, 13)[0], at(&out, 15, 15)[0]);
    assert!(crater < 245, "the crater not washed to white: {crater}");
    assert!(rim >= crater + 12, "the rim still brighter than the crater: {rim} against {crater}");
    assert!(rim <= 252, "the rim lifted next to nothing: {rim}");
    let sky = at(&out, 10, 16);
    assert!(sky[2] > 95, "the halo round it on the sky: {sky:?}");
    // Full, Glow as first made: over the disc too, the crater washed out
    let full = finished(&device, &queue, &moon, false, GlowLook::Full, None);
    assert_eq!((at(&full, 13, 13)[0], at(&full, 15, 15)[0]), (255, 255), "Full: rim and crater both full");
    assert!(at(&full, 10, 16)[2] >= sky[2], "and as much round it: {:?}", at(&full, 10, 16));
}

/// Full in snow is Halo (Live petition 8131): a field at 235 with a cast's 4x4
/// white in its middle went to one flat white about it. The controls: with no
/// snow Full does that, and Halo is the same with snow as without.
#[test]
fn full_does_not_wash_out_a_snow_field() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    let field = picture(|x, y| if (14..18).contains(&x) && (14..18).contains(&y) { [255, 255, 255, 255] } else { [215, 222, 235, 255] });
    let white = |px: &[u8]| px.chunks(4).filter(|p| p[..3].iter().all(|&c| c >= 245)).count();
    let look = |glow, snow| in_snow(&device, &queue, &field, false, glow, None, snow);
    let (full, halo) = (look(GlowLook::Full, 0.0), look(GlowLook::Halo, 0.0));
    assert!(white(&full) > 60, "the control, no snow: {}", white(&full));
    assert!(white(&halo) <= 20, "Halo: {}", white(&halo));
    assert!(look(GlowLook::Halo, 1.0) == halo, "Halo is Halo in snow");
    assert!(look(GlowLook::Full, 1.0) == halo, "Full in snow is Halo, byte for byte");
    let half = white(&look(GlowLook::Full, 0.5));
    assert!((white(&halo)..white(&full)).contains(&half), "between them as the snow comes: {half}");
    assert!(look(GlowLook::Full, 7.0) == halo && look(GlowLook::Full, -1.0) == full, "and no further");
}

/// Texture 7: three levels, 64 red, 32 green, 16 blue (tests/mipmaps.rs's);
/// texture 9: 64 rows, black and white in turn, its levels averaged.
struct Textures;

impl TextureSource for Textures {
    fn image(&self, id: i32) -> Option<esf::Image> {
        self.levels(id).into_iter().next()
    }
    fn levels(&self, id: i32) -> Vec<esf::Image> {
        match id {
            7 => [(64u32, [255u8, 0, 0, 255]), (32, [0, 255, 0, 255]), (16, [0, 0, 255, 255])]
                .iter()
                .map(|&(side, c)| esf::Image { width: side, height: side, rgba: c.repeat((side * side) as usize), alpha: false })
                .collect(),
            9 => {
                let base: Vec<u8> = (0..64u32).flat_map(|y| (0..64u32).flat_map(move |_| if y % 2 == 0 { [255u8, 255, 255, 255] } else { [0, 0, 0, 255] })).collect();
                let mut levels = vec![esf::Image { width: 64, height: 64, rgba: base, alpha: false }];
                for side in [32u32, 16, 8, 4, 2, 1] {
                    levels.push(esf::Image { width: side, height: side, rgba: [128u8, 128, 128, 255].repeat((side * side) as usize), alpha: false });
                }
                levels
            }
            _ => Vec::new(),
        }
    }
}

fn layer(texture: i32) -> esf::Layer {
    esf::Layer { flags: 0, texture, wrap: 0, blend: 0, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }
}

/// The centre pixel of texture 7's square on at depth `d` (tests/mipmaps.rs's).
fn square(device: &wgpu::Device, queue: &wgpu::Queue, r: &mut Renderer, d: f32) -> [u8; 3] {
    let s = d * 2.0;
    let model = esf::Model {
        pos: vec![[-s, -s, -d], [s, -s, -d], [s, s, -d], [-s, -s, -d], [s, s, -d], [-s, s, -d]],
        uv: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        normal: vec![[0.0, 0.0, 1.0]; 6],
        color: vec![[1.0, 1.0, 1.0, 1.0]; 6],
        batches: vec![esf::Batch { material: 0, layers: vec![layer(7)], indices: vec![0, 1, 2, 3, 4, 5], lod: None }],
        ..Default::default()
    };
    let m = r.upload(device, queue, &model, &[render::IDENTITY], &Textures);
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.5, 100_000.0);
    let view = View { sun: Vec3::ZERO, ambient: Vec3::ONE, ..View::daylight(proj) };
    let px = render::capture(device, queue, r, 4, 4, &view, &[Draw::Model(&m)], None);
    let i = (2 * 4 + 2) * 4;
    [px[i], px[i + 1], px[i + 2]]
}

/// A floor of texture 9 one unit under the eye, running 400 units ahead, its
/// stripes across the view; the picture 64 x 64.
fn floor(device: &wgpu::Device, queue: &wgpu::Queue, r: &mut Renderer) -> Vec<u8> {
    let (w, near, far) = (40.0f32, 1.0f32, 400.0f32);
    // a stripe a quarter of a unit: the texture's 64 rows over 16 units
    let v = |z: f32| z / 16.0;
    let model = esf::Model {
        pos: vec![[-w, -1.0, -near], [w, -1.0, -near], [w, -1.0, -far], [-w, -1.0, -near], [w, -1.0, -far], [-w, -1.0, -far]],
        uv: vec![[0.0, v(near)], [1.0, v(near)], [1.0, v(far)], [0.0, v(near)], [1.0, v(far)], [0.0, v(far)]],
        normal: vec![[0.0, 1.0, 0.0]; 6],
        color: vec![[1.0, 1.0, 1.0, 1.0]; 6],
        batches: vec![esf::Batch { material: 0, layers: vec![layer(9)], indices: vec![0, 1, 2, 3, 4, 5, 0, 2, 1, 3, 5, 4], lod: None }],
        ..Default::default()
    };
    let m = r.upload(device, queue, &model, &[render::IDENTITY], &Textures);
    let proj = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.5, 100_000.0);
    let view = View { sun: Vec3::ZERO, ambient: Vec3::ONE, ..View::daylight(proj) };
    render::capture(device, queue, r, 64, 64, &view, &[Draw::Model(&m)], None)
}

/// How far a band of the floor's rows strays from mid grey, on average.
fn shimmer(px: &[u8], rows: std::ops::Range<u32>) -> f32 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for y in rows {
        for x in 8..56u32 {
            sum += (px[((y * 64 + x) * 4) as usize] as f32 - 128.0).abs();
            n += 1.0;
        }
    }
    sum / n
}

#[test]
fn texture_filtering_keeps_the_gs_level_and_calms_a_slant() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    render::set_mipmaps(true);
    let one = 2f32.powf(1.0 - render::gs_lod_k(0.8));
    for n in [1u8, 16] {
        render::set_anisotropy(n);
        assert_eq!(render::texel_mode(), n as f32);
        for (d, want) in [(40.0, [255, 0, 0]), (one, [0, 255, 0]), (one * 2.0, [0, 0, 255])] {
            let got = square(&device, &queue, &mut r, d);
            assert!(got.iter().zip(want).all(|(a, b)| (*a as i32 - b as i32).abs() <= 3), "Texture Filtering {n}x, a square on at {d}: {got:?}, want {want:?}");
        }
    }
    render::set_anisotropy(1);
    let off = floor(&device, &queue, &mut r);
    render::set_anisotropy(16);
    let on = floor(&device, &queue, &mut r);
    render::set_anisotropy(1);
    // the rows below the horizon, where the stripes are finer than a pixel
    let band = 33..44;
    let (a, b) = (shimmer(&off, band.clone()), shimmer(&on, band.clone()));
    eprintln!("shimmer off {a:.1}, 16x {b:.1}");
    assert!(b < a * 0.6, "16x calmer than off: {b:.1} against {a:.1}");
    assert_eq!(floor(&device, &queue, &mut r), off, "off again: as before");
    render::set_mipmaps(false);
    render::set_anisotropy(16);
    assert_eq!(render::texel_mode(), 0.0, "Mipmaps off: the base, Texture Filtering or not");
    render::set_anisotropy(1);
    render::set_mipmaps(true);
}

/// A grey floor 20 under the eye, looking down, lit by `lights` and the
/// personal light `personal` (the ambient 0.5); the centre pixel's red.
fn lit_floor(device: &wgpu::Device, queue: &wgpu::Queue, r: &mut Renderer, lights: &[PointLight], personal: Option<(Vec3, f32, Vec3)>) -> (u8, Vec<u8>) {
    let s = 20.0;
    let model = esf::Model {
        pos: vec![[-s, 0.0, -s], [-s, 0.0, s], [s, 0.0, s], [s, 0.0, -s]],
        uv: vec![[0.0, 0.0]; 4],
        normal: vec![[0.0, 1.0, 0.0]; 4],
        color: vec![[0.0, 0.0, 0.0, 1.0]; 4],
        batches: vec![esf::Batch { material: 0, layers: vec![esf::Layer { color: [160, 160, 160, 255], ..layer(0) }], indices: vec![0, 1, 2, 0, 2, 3], lod: None }],
        ..Default::default()
    };
    let none = |_: i32| None;
    let m = r.upload(device, queue, &model, &[render::IDENTITY], &none);
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.1, 1000.0);
    let eye = Vec3::new(0.0, 20.0, 0.0);
    let v = glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0));
    let view = View { eye, sun: Vec3::ZERO, ambient: Vec3::splat(0.5), sun_dir: Vec3::new(0.0, -1.0, 0.0), clear: Vec3::ZERO, lights: Some(Lights::new(lights)), point: personal, ..View::daylight(proj * v) };
    let px = render::capture(device, queue, r, 32, 32, &view, &[Draw::Model(&m)], None);
    (px[((16 * 32 + 16) * 4) as usize], px)
}

#[test]
fn hdr_lighting_brightens_past_the_colour_and_never_past_white() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = gpu() else { return };
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    r.set_dynamic_lighting(&device, true);
    let lamp = [PointLight { at: Vec3::new(0.0, 1.0, 0.0), range: 30.0, color: Vec3::splat(2.0), fixed: false, over_bake: false, key: 0 }];
    // the same lamp as the personal light: it stays full at most, as ever
    let own = Some((Vec3::new(0.0, 1.0, 0.0), 30.0, Vec3::splat(2.0)));
    render::set_hdr(false);
    let (plain, _) = lit_floor(&device, &queue, &mut r, &lamp, None);
    let (dark_off, dark_off_px) = lit_floor(&device, &queue, &mut r, &[], None);
    let (own_off, own_off_px) = lit_floor(&device, &queue, &mut r, &[], own);
    render::set_hdr(true);
    let (bright, _) = lit_floor(&device, &queue, &mut r, &lamp, None);
    let (dark_on, dark_on_px) = lit_floor(&device, &queue, &mut r, &[], None);
    let (own_on, own_on_px) = lit_floor(&device, &queue, &mut r, &[], own);
    let (both, _) = lit_floor(&device, &queue, &mut r, &lamp, own);
    render::set_hdr(false);
    // the layer's grey is 160: lit to full at most, the grey
    assert!((plain as i32 - 160).abs() <= 2, "off: the grey at full: {plain}");
    assert!(bright > plain + 40 && bright < 255, "on: past the grey toward white, not clipped: {bright}");
    assert!((dark_off as i32 - 80).abs() <= 2, "the ambient alone, half the grey: {dark_off}");
    assert_eq!(dark_on_px, dark_off_px, "no light past full: as off, byte for byte ({dark_on})");
    assert!((own_off as i32 - 160).abs() <= 2, "the personal light, off: the grey at full: {own_off}");
    assert_eq!(own_on_px, own_off_px, "the personal light never past full: as off, byte for byte ({own_on})");
    assert!(both > plain + 40 && both < 255, "a scene light past the personal one: {both}");
}
