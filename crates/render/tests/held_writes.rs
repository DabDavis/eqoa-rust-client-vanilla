//! A frame's model writes held and sent together (`Renderer::hold_writes`,
//! `send_writes_in` into the frame's encoder, or `send_writes` on their own:
//! one staging buffer and a copy each, natively) draw what the
//! same writes made at once draw: every one in place, in its order (a later
//! write over an earlier one, a shorter one leaving the rest of a longer),
//! before the work submitted after them. The control: until sent, a held
//! write is not in place (so the writes really were held). A model destroyed
//! while its writes are held has them let go instead of copied into its
//! destroyed buffers, a validation error; a write made at once to a destroyed
//! model is refused (so `destroy` really destroys). After `send_writes`,
//! writes are made at once again. Needs a graphics adapter (any backend);
//! without one it says so and passes.

use render::{Draw, GpuModel, IDENTITY, Renderer, TextureSource, View};

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap())
}

/// Texture 7: white.
struct White;

impl TextureSource for White {
    fn image(&self, id: i32) -> Option<esf::Image> {
        (id == 7).then(|| esf::Image { width: 4, height: 4, rgba: [255u8; 4].repeat(16), alpha: false })
    }
}

/// A grey triangle round the origin, 2 units ahead, every vertex skinned
/// wholly to node 66.
fn model() -> esf::Model {
    let layer = esf::Layer { flags: 0, texture: 7, wrap: 0, blend: 0, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.0, uv_rate: [0.0; 2], emissive: [0; 4] };
    let s = 0.6;
    esf::Model {
        pos: vec![[-s, -s, -2.0], [s, -s, -2.0], [0.0, s, -2.0]],
        uv: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
        normal: vec![[0.0, 0.0, 1.0]; 3],
        color: vec![[0.4, 0.4, 0.4, 1.0]; 3],
        bones: vec![[66, 255, 255, 255]; 3],
        weights: vec![[255, 0, 0, 0]; 3],
        skinned: true,
        batches: vec![esf::Batch { material: 0, layers: vec![layer], indices: vec![0, 1, 2], lod: None }],
        ..Default::default()
    }
}

/// One frame's writes, as play makes them: the whole palette with node 66
/// moved `dx` across, then the first 10 nodes alone (node 66 keeps `dx`);
/// the instance far off the view, then moved `dy` up (the second is where
/// it is); its static light green, then `red` (the second is its light).
fn writes(r: &Renderer, queue: &wgpu::Queue, m: &GpuModel, dx: f32, dy: f32, red: f32) {
    let mut palette = vec![IDENTITY; 68];
    palette[66][3] = [dx, 0.0, 0.0, 1.0];
    r.set_palette(queue, m, &palette);
    r.set_palette(queue, m, &[IDENTITY; 10]);
    let mut away = IDENTITY;
    away[3] = [0.0, 50.0, 0.0, 1.0];
    r.set_instances(queue, m, &[away]);
    let mut at = IDENTITY;
    at[3] = [0.0, dy, 0.0, 1.0];
    r.set_instances(queue, m, &[at]);
    r.set_static_lights(queue, m, &[[0.0, 0.5, 0.0, 1.0]]);
    r.set_static_lights(queue, m, &[[red, 0.0, 0.0, 1.0]]);
}

/// What `f` raised as a validation error, if anything.
fn refused(device: &wgpu::Device, f: impl FnOnce()) -> Option<String> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    f();
    pollster::block_on(scope.pop()).map(|e| e.to_string())
}

fn view() -> View {
    let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.5, 100.0);
    View { sun: glam::Vec3::ZERO, ambient: glam::Vec3::ONE, clear: glam::Vec3::ZERO, ..View::daylight(proj) }
}

#[test]
fn held_writes_draw_what_writes_made_at_once_draw() {
    let Some((device, queue)) = gpu() else { return };
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    let m = r.upload(&device, &queue, &model(), &[IDENTITY], &White);
    let view = view();
    let shot = |r: &mut Renderer| render::capture(&device, &queue, r, 32, 32, &view, &[Draw::Model(&m)], None);
    let frames = [(0.0, 0.0, 0.0), (1.2, 0.3, 0.4), (-0.9, -0.5, 0.8), (0.4, 0.6, 0.2)];
    let mut before = None;
    for (k, &(dx, dy, red)) in frames.iter().enumerate() {
        // the frame's writes made at once
        writes(&r, &queue, &m, dx, dy, red);
        let at_once = shot(&mut r);
        assert!(at_once.chunks(4).any(|p| p[0] > 0), "frame {k}: the triangle is drawn");
        // the frame before's put back, then this frame's held
        let (pdx, pdy, pred) = if k == 0 { (2.0, -2.0, 1.0) } else { frames[k - 1] };
        writes(&r, &queue, &m, pdx, pdy, pred);
        let back = shot(&mut r);
        assert_ne!(back, at_once, "frame {k}: the control, the frame before draws otherwise");
        if let Some(b) = &before {
            assert_eq!(&back, b, "frame {k}: the frame before as it was drawn");
        }
        r.hold_writes();
        writes(&r, &queue, &m, dx, dy, red);
        // the control: held, not yet in place
        assert_eq!(shot(&mut r), back, "frame {k}: a held write waits until it is sent");
        if k % 2 == 0 {
            assert_eq!(r.send_writes(&device, &queue), 6, "frame {k}: every write sent");
        } else {
            // as the frame's first commands, its own encoder's (the game's way)
            let mut enc = device.create_command_encoder(&Default::default());
            assert_eq!(r.send_writes_in(&device, &queue, &mut enc), 6, "frame {k}: every write sent");
            queue.submit([enc.finish()]);
        }
        let held = shot(&mut r);
        let differ = held.chunks(4).zip(at_once.chunks(4)).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "frame {k}: held and sent, the same picture as written at once");
        before = Some(held);
    }
    // sent: nothing held now, a write is in place at once again
    assert_eq!(r.send_writes(&device, &queue), 0, "nothing more to send");
    writes(&r, &queue, &m, 2.0, -2.0, 1.0);
    assert_ne!(Some(shot(&mut r)), before, "after send_writes, written at once");
}

#[test]
fn a_model_destroyed_while_its_writes_are_held_has_them_let_go() {
    let Some((device, queue)) = gpu() else { return };
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    // the control: written at once, a destroyed model's write is refused
    let gone = r.upload(&device, &queue, &model(), &[IDENTITY], &White);
    gone.destroy();
    let err = refused(&device, || {
        r.set_instances(&queue, &gone, &[IDENTITY]);
        queue.submit([]);
    });
    assert!(err.is_some(), "a write to a destroyed model made at once is a validation error");

    let view = view();
    let kept = r.upload(&device, &queue, &model(), &[IDENTITY], &White);
    let palette = vec![IDENTITY; 68];
    r.set_palette(&queue, &kept, &palette);
    let still = render::capture(&device, &queue, &mut r, 32, 32, &view, &[Draw::Model(&kept)], None);
    let gone = r.upload(&device, &queue, &model(), &[IDENTITY], &White);
    let mut sent = 0;
    let err = refused(&device, || {
        r.hold_writes();
        r.set_palette(&queue, &gone, &palette);
        writes(&r, &queue, &kept, 1.0, 0.4, 0.5);
        r.set_instances(&queue, &gone, &[IDENTITY]);
        gone.destroy();
        sent = r.send_writes(&device, &queue);
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
    });
    assert_eq!(err, None, "the destroyed model's held writes let go: no error");
    assert_eq!(sent, 6, "the other model's six sent, the destroyed one's two not");
    let moved = render::capture(&device, &queue, &mut r, 32, 32, &view, &[Draw::Model(&kept)], None);
    assert_ne!(moved, still, "the other model's writes are in place");
}
