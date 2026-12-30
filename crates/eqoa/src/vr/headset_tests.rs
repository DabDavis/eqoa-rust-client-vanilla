//! The headset's frames against the tests' own runtime (`fake`).

use super::super::fake::{self, Gpu, Layer, Told, mock};
use super::*;
use glam::Mat4;
use openxr::sys;

const FLAT: (u32, u32) = (64, 32);

/// `test` with a headset drawn to by each API.
fn on_each_api(test: fn(Gpu)) {
    for api in [XrApi::Dx12, XrApi::Vulkan] {
        eprintln!("{api:?}");
        if let Some(gpu) = fake::gpu(api) {
            test(gpu);
        }
    }
}

fn api_of(gpu: &Gpu) -> XrApi {
    match gpu.adapter.get_info().backend {
        wgpu::Backend::Vulkan => XrApi::Vulkan,
        _ => XrApi::Dx12,
    }
}

fn open(gpu: &Gpu) -> Headset {
    fake::set_up(gpu.luid);
    Headset::new(fake::start(api_of(gpu)).unwrap().open_session(&gpu.device, &gpu.queue, 1.0).unwrap(), &gpu.device)
}

/// `view` filled with one colour.
fn fill(enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, [r, g, b, a]: [f64; 4]) {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    });
}

/// A frame's drawing sent: the eyes filled and shown, or the flat picture.
fn draw(gpu: &Gpu, h: &mut Headset, world: bool) {
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    if world {
        for t in h.targets().unwrap() {
            fill(&mut enc, t.color, [0.0, 1.0, 0.0, 1.0]);
        }
        h.show_world(&gpu.device, &mut enc, None, None, false);
    } else {
        let v = h.picture(&gpu.device, FLAT);
        fill(&mut enc, &v, [1.0, 0.2, 0.0, 0.0]);
        h.show_picture(&gpu.device, &mut enc, None);
    }
    gpu.queue.submit([enc.finish()]);
}

/// A frame of the world with the 2D layer before it, all of it `flat`'s colour
/// (multiplied by its alpha); the window's picture of it, 40 by 44.
fn draw_with_panel(gpu: &Gpu, h: &mut Headset, p: &Panel, flat: [f64; 4]) -> wgpu::Texture {
    let window = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 40, height: 44, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: xr::EYE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    for t in h.targets().unwrap() {
        fill(&mut enc, t.color, [0.0, 1.0, 0.0, 1.0]);
    }
    fill(&mut enc, &p.color, flat);
    h.show_world(&gpu.device, &mut enc, Some((&window.create_view(&Default::default()), (40, 44))), Some(p), false);
    gpu.queue.submit([enc.finish()]);
    window
}

/// A wide window with Fill Window: the eye's picture over all of it, the 2D
/// layer where the eye has it; the control, off: black at the sides. With no
/// panel it is covered too.
#[test]
fn the_window_is_filled() {
    on_each_api(the_window_is_filled_on);
}

fn the_window_is_filled_on(gpu: Gpu) {
    let mut h = open(&gpu);
    let p = Panel::new(&gpu.device, xr::EYE_FORMAT);
    h.poll();
    let size = (128u32, 72u32);
    for (fill_it, paneled) in [(true, true), (true, false), (false, true)] {
        h.begin();
        let window = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: xr::EYE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        for t in h.targets().unwrap() {
            fill(&mut enc, t.color, [0.0, 1.0, 0.0, 1.0]);
        }
        fill(&mut enc, &p.color, [1.0, 0.0, 0.0, 1.0]);
        h.show_world(&gpu.device, &mut enc, Some((&window.create_view(&Default::default()), size)), paneled.then_some(&p), fill_it);
        gpu.queue.submit([enc.finish()]);
        h.end();
        let bytes = fake::read_texture(&gpu, &window);
        let at = |x: u32, y: u32| { let i = ((y * size.0 + x) * 4) as usize; [bytes[i], bytes[i + 1], bytes[i + 2]] };
        for (x, y) in [(0, 0), (127, 0), (0, 71), (127, 71)] {
            assert_eq!(at(x, y), if fill_it { [0, 255, 0] } else { [0, 0, 0] }, "{x},{y} fill {fill_it}");
        }
        assert_eq!(at(64, 36), if paneled { [255, 0, 0] } else { [0, 255, 0] }, "the middle");
    }
    drop(h);
    fake::check_debug_layer(&gpu);
}

/// Frames begun and not ended.
fn left_open() -> usize {
    mock(|m| m.begun - m.frames.len())
}

/// The headset's eyes through the game's cameras are the runtime's own: its
/// lopsided view, its place and its turn. The controls: left for right, up
/// for down, or the head turned the other way, they are not.
#[test]
fn the_headsets_eyes_make_the_rig() {
    let fovs = [EyeFov { left: -1.3, right: 0.8, up: 0.9, down: -1.1 }, EyeFov { left: -0.8, right: 1.3, up: 0.9, down: -1.1 }];
    let turn = Quat::from_rotation_y(0.4) * Quat::from_rotation_x(-0.2) * Quat::from_rotation_z(0.1);
    let places = [-0.032f32, 0.032].map(|x| Vec3::new(0.1, -0.05, 0.2) + turn * Vec3::new(x, 0.0, 0.0));
    let at = Vec3::new(120.0, 7.0, -35.0);
    let game = |aspect: f32| (crate::walker::projection(aspect), glam::camera::rh::view::look_to_mat4(at, Vec3::NEG_Z, Vec3::Y));
    let off = |eyes: [Eye; 2]| {
        let rig = super::super::rig(true, Some(eyes), game, 1.5, at, false).unwrap();
        let mut worst = 0f32;
        for k in 0..2 {
            let c = rig.camera(k);
            let want = fovs[k].projection(rig.near, rig.far) * Mat4::from_rotation_translation(turn, places[k]).inverse();
            for p in [Vec3::new(0.3, 0.2, -2.0), Vec3::new(-1.0, 0.5, -4.0)] {
                worst = worst.max((c.proj * c.view).project_point3(at + p).distance(want.project_point3(p)));
            }
        }
        worst
    };
    let eyes = [0, 1].map(|k| eye(fovs[k], places[k], turn));
    assert!(off(eyes) < 2e-3, "{}", off(eyes));
    let mirrored = eyes.map(|e| Eye { tan: [-e.tan[1], -e.tan[0], e.tan[2], e.tan[3]], ..e });
    let flipped = eyes.map(|e| Eye { tan: [e.tan[0], e.tan[1], -e.tan[3], -e.tan[2]], ..e });
    let turned = eyes.map(|e| Eye { turn: e.turn.inverse(), ..e });
    for (what, wrong) in [("mirrored", mirrored), ("flipped", flipped), ("turned", turned), ("swapped", [eyes[1], eyes[0]])] {
        assert!(off(wrong) > 0.02, "the control, {what}: {}", off(wrong));
    }
    // in the headset with no world to show: flat, never the window's pair
    assert!(super::super::rig(true, None, game, 1.5, at, false).is_none());
}

/// Every frame begun is ended, whatever way the game's frame went. The
/// control: a frame let go by hand stays open, and the count sees it.
#[test]
fn every_begun_frame_is_ended() {
    on_each_api(every_begun_frame_is_ended_on);
}

fn every_begun_frame_is_ended_on(gpu: Gpu) {
    let mut h = open(&gpu);
    h.begin();
    assert!(!h.begun(), "not before the runtime says so");
    assert!(!showing());
    assert_eq!(h.poll(), Some(true));
    assert!(showing());

    h.begin();
    assert_eq!((h.begun(), left_open()), (true, 1));
    draw(&gpu, &mut h, true);
    h.end();
    assert!(matches!(fake::last_frame()[..], [Layer::World { .. }]));
    h.begin();
    draw(&gpu, &mut h, false);
    h.end();
    assert!(matches!(fake::last_frame()[..], [Layer::Panel { .. }]));
    // left early with nothing drawn: ended empty, and once
    h.begin();
    h.end();
    h.end();
    assert_eq!((fake::last_frame(), left_open(), mock(|m| m.frames.len())), (vec![], 0, 3));
    // left open: ended by the next begun, by the poll, and by the drop
    h.begin();
    h.begin();
    assert_eq!(left_open(), 1);
    assert_eq!((h.poll(), left_open()), (Some(true), 0));
    // not to be shown: no eyes, the flat picture for the window alone
    mock(|m| m.should_render = false);
    h.begin();
    assert!(h.begun() && h.eyes().is_none());
    draw(&gpu, &mut h, false);
    h.end();
    assert_eq!((fake::last_frame(), left_open()), (vec![], 0));
    mock(|m| m.should_render = true);
    h.begin();
    draw(&gpu, &mut h, true);
    drop(h);
    assert_eq!((fake::last_frame(), left_open(), showing()), (vec![], 0, false));

    let mut h = open(&gpu);
    h.poll();
    h.begin();
    drop(h.frame.take());
    h.end();
    assert_eq!(left_open(), 1, "the control");
    drop(h);
    fake::check_debug_layer(&gpu);
}

/// The flat picture stands 2.4 m wide 2.5 m ahead of where the player first
/// looked, opaque whatever alpha the game left. The control: the picture's
/// own alpha is nothing.
#[test]
fn the_flat_picture_is_opaque_on_its_panel() {
    on_each_api(the_flat_picture_is_opaque_on_its_panel_on);
}

fn the_flat_picture_is_opaque_on_its_panel_on(gpu: Gpu) {
    let mut h = open(&gpu);
    h.poll();
    h.begin();
    draw(&gpu, &mut h, false);
    h.end();
    let layers = fake::last_frame();
    let [Layer::Panel { pose, size, chain, .. }] = &layers[..] else { panic!("{layers:?}") };
    assert_eq!(*size, (2.4, 1.2));
    let (head, turn) = mock(|m| m.head);
    let p = Vec3::new(pose.position.x, pose.position.y, pose.position.z);
    assert!(p.abs_diff_eq(head + turn * Vec3::NEG_Z * 2.5, 1e-4), "{p}");
    let (bytes, size) = fake::shown(&gpu, *chain);
    assert_eq!(size, FLAT);
    assert!(bytes.chunks(4).all(|p| p == [255, 51, 0, 255]), "{:?}", &bytes[..4]);
    let own = fake::read_texture(&gpu, h.picture.as_ref().unwrap());
    assert!(own.chunks(4).all(|p| p == [255, 51, 0, 0]), "the control: {:?}", &own[..4]);
    drop(h);
    fake::check_debug_layer(&gpu);
}

/// A frame of the world with the 2D layer: both layers, the world first, the
/// layer where `panel` says from where the player first looked, blended by its
/// alpha; the window has it too. The controls: the world
/// alone is one layer, and the next frame's world alone leaves the panel out.
#[test]
fn a_world_frame_carries_the_panel_before_it() {
    on_each_api(a_world_frame_carries_the_panel_before_it_on);
}

fn a_world_frame_carries_the_panel_before_it_on(gpu: Gpu) {
    let mut h = open(&gpu);
    let p = Panel::new(&gpu.device, xr::EYE_FORMAT);
    h.poll();
    h.begin();
    draw(&gpu, &mut h, true);
    h.end();
    assert!(matches!(fake::last_frame()[..], [Layer::World { .. }]), "the control");
    h.begin();
    let window = draw_with_panel(&gpu, &mut h, &p, [0.2, 0.2, 0.0, 0.4]);
    h.end();
    let layers = fake::last_frame();
    let [Layer::World { chains, .. }, Layer::Panel { pose, size, chain, flags }] = &layers[..] else { panic!("{layers:?}") };
    assert!(!chains.contains(chain));
    assert!((size.0 - 2.2).abs() < 1e-5 && (size.1 - 1.65).abs() < 1e-5, "{size:?}");
    let bits = openxr::CompositionLayerFlags::from_raw(*flags);
    assert!(bits.contains(openxr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA) && !bits.contains(openxr::CompositionLayerFlags::UNPREMULTIPLIED_ALPHA));
    let (head, turn) = mock(|m| m.head);
    let at = Vec3::new(pose.position.x, pose.position.y, pose.position.z);
    assert!(at.abs_diff_eq(head + turn * Vec3::new(0.0, -0.15, -2.0), 1e-4), "{at}");
    let (bytes, size) = fake::shown(&gpu, *chain);
    assert_eq!(size, panel::SIZE);
    assert_eq!(bytes[..3], [51, 51, 0]);
    // the window shows the left eye with the panel over its middle, the world
    // alone at its corner
    let window = fake::read_texture(&gpu, &window);
    let at = |x: usize, y: usize| [0, 1, 2].map(|k| window[(y * 40 + x) * 4 + k] as i32);
    assert!(at(20, 23).iter().zip([51, 204, 0]).all(|(a, b)| (a - b).abs() <= 1), "{:?}", at(20, 23));
    assert_eq!(at(0, 0), [0, 255, 0]);
    h.begin();
    draw(&gpu, &mut h, true);
    h.end();
    assert!(matches!(fake::last_frame()[..], [Layer::World { .. }]), "the control");
    drop(h);
    fake::check_debug_layer(&gpu);
}

/// The runtime blends light, the game its colours as they are: the panel's
/// alpha is what makes the two agree over black and over white, and nearer
/// between. The control: the layer's own alpha, off over white or mid grey.
#[test]
fn the_panel_covers_as_much_in_light_as_in_colours() {
    on_each_api(the_panel_covers_as_much_in_light_as_in_colours_on);
}

fn the_panel_covers_as_much_in_light_as_in_colours_on(gpu: Gpu) {
    let mut h = open(&gpu);
    let p = Panel::new(&gpu.device, xr::EYE_FORMAT);
    h.poll();
    let light = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let colour = |l: f64| if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
    for (c, a) in [(0.0, 0.0), (0.0, 0.5), (0.5, 0.5), (0.2, 0.7), (0.3, 1.0), (0.3, 0.0)] {
        h.begin();
        draw_with_panel(&gpu, &mut h, &p, [c, c, c, a]);
        h.end();
        let layers = fake::last_frame();
        let [_, Layer::Panel { chain, .. }] = &layers[..] else { panic!("{layers:?}") };
        let (bytes, _) = fake::shown(&gpu, *chain);
        assert!((bytes[0] as f64 / 255.0 - c).abs() < 0.003, "its colours are kept");
        let off = |alpha: f64, behind: f64| (colour((light(c) + (1.0 - alpha) * light(behind)).min(1.0)) - (c + (1.0 - a) * behind).min(1.0)).abs();
        let given = bytes[3] as f64 / 255.0;
        for (behind, most) in [(0.0, 0.01), (1.0, 0.01), (0.5, 0.1)] {
            // (light alone added is dimmer over a picture than colour added)
            if behind == 0.5 && a == 0.0 {
                continue;
            }
            assert!(off(given, behind) < most, "{c} {a} over {behind}: {}", off(given, behind));
        }
        if a == 0.5 {
            assert!(off(a, 1.0).max(off(a, 0.5)) > 0.1, "the control, {c}: {} {}", off(a, 1.0), off(a, 0.5));
        }
    }
    drop(h);
    fake::check_debug_layer(&gpu);
}

/// The headset paused, lost and closed: the forced-off effects follow, no
/// frame is begun, and nothing panics.
#[test]
fn vr_ends_without_harm() {
    on_each_api(vr_ends_without_harm_on);
}

fn vr_ends_without_harm_on(gpu: Gpu) {
    // lost as a frame begins
    let mut h = open(&gpu);
    let traces = super::super::traces;
    assert!(!traces(false, true, true) && traces(true, true, true), "on the screen the row says");
    assert_eq!(h.poll(), Some(true));
    assert!(super::super::on());
    assert!(traces(false, true, true), "in a headset the shadows are traced whatever it says");
    assert!(!traces(false, false, true) && !traces(false, true, false), "the controls: no shadows, no rays");
    mock(|m| m.lose_session = true);
    h.begin();
    assert_eq!((h.begun(), showing(), h.poll()), (false, false, None));
    drop(h);
    // the runtime's own end, with a frame open
    for told in [Told::InstanceLoss, Told::State(sys::SessionState::LOSS_PENDING)] {
        let mut h = open(&gpu);
        h.poll();
        h.begin();
        mock(|m| m.told.push_back(told));
        assert_eq!((h.poll(), left_open(), showing()), (None, 0, false));
        h.begin();
        assert!(!h.begun());
    }
    // the headset taken off, put on again and closed
    let mut h = open(&gpu);
    assert!(!super::super::on(), "not before it draws");
    h.poll();
    mock(|m| (m.pause, m.told) = (true, [Told::State(sys::SessionState::STOPPING)].into()));
    h.begin();
    draw(&gpu, &mut h, true);
    assert_eq!((h.poll(), left_open(), showing()), (Some(false), 0, false));
    h.begin();
    assert!(!h.begun() && super::super::on(), "paused: no frame, the effects still off");
    mock(|m| m.told.push_back(Told::State(sys::SessionState::READY)));
    assert_eq!((h.poll(), showing()), (Some(true), true));
    mock(|m| m.told.push_back(Told::State(sys::SessionState::STOPPING)));
    assert_eq!((h.poll(), showing(), super::super::on()), (None, false, false));
    // a quit closes the session
    let mut h = open(&gpu);
    h.poll();
    h.begin();
    h.quit();
    assert_eq!((mock(|m| m.calls.clone()), left_open()), (vec!["begin session", "end session"], 0));
    assert!(!showing());
    // before the session began: just let go
    open(&gpu).quit();
    fake::check_debug_layer(&gpu);
}

/// The recentre key's and the headset's own: from the next frame where the
/// head looks is ahead and where it is the seat, level, its pitch and roll
/// still its own, and the panel stands before it there. The controls: before
/// it the head is seen as it moved and the panel stays; in the frame under way
/// nothing moves; and the runtime's waits for its time.
#[test]
fn a_recentre_makes_where_the_head_is_the_seat() {
    on_each_api(a_recentre_makes_where_the_head_is_the_seat_on);
}

fn a_recentre_makes_where_the_head_is_the_seat_on(gpu: Gpu) {
    let mut h = open(&gpu);
    let p = Panel::new(&gpu.device, xr::EYE_FORMAT);
    h.poll();
    // a frame: the head's place and turn as the game has them, and the
    // panel's as the runtime does
    let frame = |h: &mut Headset| {
        h.begin();
        let [l, r] = h.eyes().unwrap();
        draw_with_panel(&gpu, h, &p, [0.2, 0.2, 0.0, 0.4]);
        h.end();
        let layers = fake::last_frame();
        let [_, Layer::Panel { pose, .. }] = &layers[..] else { panic!("{layers:?}") };
        let (o, q) = (pose.orientation, pose.position);
        ((l.offset + r.offset) / 2.0, l.turn, Vec3::new(q.x, q.y, q.z), Quat::from_xyzw(o.x, o.y, o.z, o.w))
    };
    let (_, _, first, _) = frame(&mut h);
    let tilt = Quat::from_rotation_x(-0.3) * Quat::from_rotation_z(0.25);
    for (key, yaw) in [(true, 0.3f32), (false, -2.0)] {
        let (at, turn) = (Vec3::new(0.4, 1.3, -0.2) * yaw, Quat::from_rotation_y(yaw) * tilt);
        let (_, was, stood, _) = frame(&mut h);
        mock(|m| m.head = (at, turn));
        let (place, seen, panel, _) = frame(&mut h);
        assert!(place.length() > 0.2 && !seen.abs_diff_eq(tilt, 0.1) && !seen.abs_diff_eq(was, 0.1), "the control: moved {place} {seen}");
        assert_eq!(panel, stood, "the control: the panel stays");
        if key {
            h.begin();
            h.recentre();
            assert!(h.eyes().unwrap()[0].turn.abs_diff_eq(seen, 1e-5), "the control: not the frame under way");
            h.end();
        } else {
            mock(|m| m.told.push_back(Told::SpaceChange(i64::MAX)));
            h.poll();
            assert!(frame(&mut h).1.abs_diff_eq(seen, 1e-5), "the control: not before its time");
            mock(|m| m.told.push_back(Told::SpaceChange(0)));
            h.poll();
        }
        let (place, seen, panel, faces) = frame(&mut h);
        assert!(place.length() < 1e-4 && seen.abs_diff_eq(tilt, 1e-4), "{place} {seen}");
        let level = Quat::from_rotation_y(yaw);
        assert!(panel.abs_diff_eq(at + level * Vec3::new(0.0, -0.15, -2.0), 1e-4) && panel != first, "{panel}");
        assert!(faces.dot(level).abs() > 0.99999, "level, facing the seat: {faces}");
    }
    drop(h);
    fake::check_debug_layer(&gpu);
}

/// View Lock: however the head turns, tilts and moves, the eyes, the panel and
/// the hand stay as they were to it, and the runtime is given both layers in
/// the head's own space, so that it turns neither back. Off again, where the
/// player then looks is ahead. The controls: before it and after it the same
/// move is seen, and the layers are the room's.
#[test]
fn view_lock_holds_the_picture_to_the_head() {
    on_each_api(view_lock_holds_the_picture_to_the_head_on);
}

fn view_lock_holds_the_picture_to_the_head_on(gpu: Gpu) {
    let mut h = open(&gpu);
    let p = Panel::new(&gpu.device, xr::EYE_FORMAT);
    h.poll();
    let frame = |h: &mut Headset| {
        h.begin();
        let eyes = h.eyes().unwrap();
        let hand = h.hands().hand[1].aim.unwrap();
        draw_with_panel(&gpu, h, &p, [0.2, 0.2, 0.0, 0.4]);
        h.end();
        let layers = fake::last_frame();
        let [Layer::World { poses, .. }, Layer::Panel { pose, .. }] = &layers[..] else { panic!("{layers:?}") };
        let place = |p: &openxr::sys::Posef| Vec3::new(p.position.x, p.position.y, p.position.z);
        (eyes, hand, place(&poses[0]), place(pose), mock(|m| m.spaces.clone()))
    };
    let lying = (Vec3::new(0.3, -0.9, 0.4), Quat::from_rotation_y(0.8) * Quat::from_rotation_x(1.4) * Quat::from_rotation_z(0.3));
    let sitting = mock(|m| m.head);
    // the hand moves with the body
    let put = |(at, turn): (Vec3, Quat)| mock(|m| {
        m.head = (at, turn);
        m.aims[1] = (at + turn * Vec3::new(0.2, -0.3, -0.3), turn);
    });
    put(sitting);
    let before = frame(&mut h);
    assert_eq!(before.4, [fake::SEAT; 2]);
    h.lock(true);
    let first = frame(&mut h);
    assert_eq!(first.4, [fake::HEAD; 2], "both held to the head");
    for (k, x) in [(0, -0.5), (1, 0.5)] {
        assert!(first.0[k].offset.abs_diff_eq(Vec3::new(x * fake::EYE_GAP, 0.0, 0.0), 1e-5) && first.0[k].turn.abs_diff_eq(Quat::IDENTITY, 1e-5), "{:?}", first.0[k]);
    }
    assert!(first.3.abs_diff_eq(panel::middle(), 1e-5), "straight ahead of the eyes: {}", first.3);
    put(lying);
    let second = frame(&mut h);
    for k in 0..2 {
        assert!(second.0[k].offset.abs_diff_eq(first.0[k].offset, 1e-5) && second.0[k].turn.abs_diff_eq(first.0[k].turn, 1e-4), "nothing moved: {:?}", second.0[k]);
    }
    assert!(second.2.abs_diff_eq(first.2, 1e-5) && second.3.abs_diff_eq(first.3, 1e-5) && second.1.0.abs_diff_eq(first.1.0, 1e-4), "{second:?}");
    h.lock(false);
    let after = frame(&mut h);
    assert_eq!(after.4, [fake::SEAT; 2]);
    let middle = (after.0[0].offset + after.0[1].offset) / 2.0;
    let ahead = after.0[0].turn * Vec3::NEG_Z;
    assert!(middle.length() < 1e-4 && ahead.x.abs() < 1e-3 && ahead.y > 0.5, "made ahead where they are, still looking up: {middle} {ahead}");
    put(sitting);
    let control = frame(&mut h);
    assert!((control.0[0].offset - after.0[0].offset).length() > 0.3, "the control: moved, and seen");
    drop(h);
    fake::check_debug_layer(&gpu);
}

/// What the window shows of the left eye before a recentre, with the head
/// turned, tilted and moved, and after it: a made-up world, ahead a red post,
/// a yellow one each 30 degrees to the sides, sky, ground and the horizon,
/// with the 2D layer a white pane. Written to `EQOA_OFFLINE_HUD_OUT`.
#[test]
#[ignore = "writes pictures"]
fn recentre_pictures() {
    let Ok(out) = std::env::var("EQOA_OFFLINE_HUD_OUT") else { return };
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    let mut h = open(&gpu);
    let p = Panel::new(&gpu.device, xr::EYE_FORMAT);
    let blit = Blit::new(&gpu.device, xr::EYE_FORMAT);
    let texture = |(width, height): (u32, u32), usage| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: xr::EYE_FORMAT,
            usage: usage | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    };
    h.poll();
    let picture = |h: &mut Headset, name: &str| {
        h.begin();
        let eyes = h.eyes().unwrap();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        for (e, t) in eyes.iter().zip(h.targets().unwrap()) {
            let (wide, high) = t.size;
            let mut px = Vec::new();
            for (y, x) in (0..high).flat_map(|y| (0..wide).map(move |x| (y, x))) {
                let at = |i: u32, n: u32, from: f32, to: f32| from + (to - from) * (i as f32 + 0.5) / n as f32;
                let d = (e.turn * Vec3::new(at(x, wide, e.tan[0], e.tan[1]), at(y, high, e.tan[2], e.tan[3]), -1.0)).normalize();
                let (yaw, up) = (d.x.atan2(-d.z).to_degrees(), d.y.asin().to_degrees());
                let post = (yaw - (yaw / 30.0).round() * 30.0).abs() < 1.0 && (-20.0..30.0).contains(&up);
                px.extend(match () {
                    _ if post && yaw.abs() < 15.0 => [220u8, 30, 30, 255],
                    _ if post => [230, 200, 40, 255],
                    _ if up.abs() < 0.4 => [0, 0, 0, 255],
                    _ if up > 0.0 => [110, 160, 220, 255],
                    _ => [70, 120, 60, 255],
                });
            }
            let world = texture(t.size, wgpu::TextureUsages::COPY_DST);
            gpu.queue.write_texture(world.as_image_copy(), &px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wide * 4), rows_per_image: None }, world.size());
            blit.lay(&gpu.device, &mut enc, (&world.create_view(&Default::default()), t.size), (t.color, t.size));
        }
        fill(&mut enc, &p.color, [0.4, 0.4, 0.4, 0.5]);
        let windows = [("", (640, 704), false), ("-bars", (1280, 720), false), ("-filled", (1280, 720), true)].map(|(end, size, fill)| {
            let window = texture(size, wgpu::TextureUsages::COPY_SRC);
            h.show_world(&gpu.device, &mut enc, Some((&window.create_view(&Default::default()), size)), Some(&p), fill);
            (end, size, window)
        });
        gpu.queue.submit([enc.finish()]);
        h.end();
        for (end, size, window) in windows {
            crate::viewer::write_png(&format!("{out}/{name}{end}.png"), size.0, size.1, &fake::read_texture(&gpu, &window)).unwrap();
        }
    };
    picture(&mut h, "d3-recentre-start");
    mock(|m| {
        let turn = m.head.1 * Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-0.15) * Quat::from_rotation_z(0.2);
        m.head = (m.head.0 + Vec3::new(0.3, 0.1, 0.2), turn);
    });
    picture(&mut h, "d3-recentre-before");
    h.recentre();
    picture(&mut h, "d3-recentre-after");
}

/// `EQOA_VR` 1 and 0 go before the VR Headset row; without either the row
/// says, Off by default.
#[test]
fn the_switch_goes_before_the_row() {
    use crate::settings::{ClientOptions, client, set_client, testing};
    testing::reset(false);
    let row = || client().vr_headset;
    assert!(!wanted(None, row, || 0), "Off by default");
    for on in [false, true] {
        set_client(ClientOptions { vr_headset: on, ..client() });
        assert_eq!([None, Some(""), Some("1"), Some(" 0 ")].map(|v| wanted(v, row, || 0)), [on, on, true, false]);
    }
    testing::reset(false);
}

/// With the row on the first window alone takes the headset, by the place
/// `open` asks for; `EQOA_VR=1` takes it in any window and 0 in none. The
/// control: with the row off no window does, nor is its place asked for.
#[test]
fn the_row_is_the_first_windows() {
    use crate::multibox;
    let on = |given: Option<&str>| {
        [0, 1, 4].map(|n| {
            multibox::testing::set_place(Some(n));
            wanted(given, || true, multibox::place)
        })
    };
    assert_eq!([on(None), on(Some("1")), on(Some("0"))], [[true, false, false], [true; 3], [false; 3]]);
    assert!(!wanted(None, || false, || panic!("the control")));
    multibox::testing::set_place(None);
}

/// Vulkan first, whether or not its card traces, then DirectX 12, and the reason said; a runtime or
/// headset not there ends it at once. The controls: a switch that names one
/// tries that one alone, and a word that is neither, none.
#[test]
fn vulkan_is_tried_first() {
    use XrApi::{Dx12, Vulkan};
    let gone_wrong = || XrError::NoVulkan("no image".into());
    // what is tried where `fails` says how each goes, and what comes of it
    let run = |forced: Option<&str>, fails: &dyn Fn(XrApi) -> Option<XrError>| {
        let mut tried = Vec::new();
        let r = tries(forced).and_then(|t| {
            first_to_start(&t, |api| {
                tried.push(api);
                fails(api).map_or(Ok(api), Err)
            })
        });
        (r, tried)
    };
    let (r, tried) = run(None, &|_| None);
    assert_eq!((r.unwrap().0, tried), (Vulkan, vec![Vulkan]));
    let (r, tried) = run(None, &|api| (api == Vulkan).then(gone_wrong));
    assert_eq!((r.unwrap(), tried), ((Dx12, gone_wrong().to_string()), vec![Vulkan, Dx12]));
    let (r, _) = run(None, &|api| Some(if api == Vulkan { gone_wrong() } else { XrError::NoD3D12("no card".into()) }));
    let why = r.unwrap_err();
    assert!(why.contains("no image") && why.contains("no card"), "{why}");
    for gone in [XrError::NoRuntime, XrError::NoHeadset] {
        let (r, tried) = run(None, &|_| Some(gone.clone()));
        assert_eq!((r.unwrap_err(), tried.len()), (gone.to_string(), 1));
    }
    assert_eq!(run(Some("dx12"), &|_| None).1, [Dx12], "the control");
    let (r, tried) = run(Some("vulkan"), &|_| Some(gone_wrong()));
    assert!(r.is_err() && tried == [Vulkan], "the control: no other tried");
    let (r, tried) = run(Some("metal"), &|_| None);
    assert!(r.is_err() && tried.is_empty(), "the control");
}

/// The same over the tests' runtime, each session made and drawn to: Vulkan
/// where it can, DirectX 12 where the runtime has no Vulkan or its Vulkan
/// asks what the card has not. The control: nothing missing, no fallback.
#[test]
fn a_vulkan_that_fails_leaves_directx_to_start() {
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    if !fake::has(XrApi::Vulkan) {
        return;
    }
    let go = |change: fn(&mut fake::Mock)| {
        first_to_start(&tries(None).unwrap(), |api| {
            fake::set_up(gpu.luid);
            mock(change);
            let system = fake::start(api)?;
            let made = system.make_graphics(fake::descriptor(), None, fake::device)?;
            let mut h = Headset::new(system.open_session(&made.device, &made.queue, 1.0)?, &made.device);
            h.poll();
            h.begin();
            assert!(h.begun());
            h.end();
            assert_eq!(left_open(), 0);
            Ok(h.session.api())
        })
        .unwrap()
    };
    assert_eq!(go(|_| ()), (XrApi::Vulkan, "the first choice".into()), "the control");
    let (api, why) = go(|m| m.apis = vec![XrApi::Dx12]);
    assert!(api == XrApi::Dx12 && why.contains("can't use Vulkan"), "{why}");
    let (api, why) = go(|m| m.device_needs += " VK_XX_not_there");
    assert!(api == XrApi::Dx12 && why.contains("VK_XX_not_there"), "{why}");
}

/// The controllers reach the game: each hand's own buttons, and its place
/// from the seat however the room is turned; while the headset's own menu is
/// up, none; and the pad's vibration in both hands.
#[test]
fn the_controllers_are_read_from_the_seat() {
    on_each_api(the_controllers_are_read_from_the_seat_on);
}

fn the_controllers_are_read_from_the_seat_on(gpu: Gpu) {
    let mut h = open(&gpu);
    assert!(mock(|m| m.attached), "taken before the first frame");
    let (head, yaw) = mock(|m| m.head);
    let (place, turn) = (Vec3::new(0.2, -0.3, -0.25), Quat::from_rotation_x(-0.3) * Quat::from_rotation_y(0.2));
    mock(|m| {
        m.aims[1] = (head + yaw * place, yaw * turn);
        m.inputs = vec![("stick", 0, [0.25, 1.0]), ("trigger", 1, [0.75, 0.0]), ("grip", 0, [0.5, 0.0]), ("lower", 1, [1.0, 0.0]), ("menu", 0, [1.0, 0.0])];
    });
    assert_eq!(h.hands(), Hands::default(), "no frame begun");
    while h.poll() != Some(true) {}
    h.begin();
    let hands = h.hands();
    let [l, r] = hands.hand;
    use super::super::hands::button;
    assert!(hands.live);
    assert_eq!((l.stick, l.squeeze, l.trigger, l.buttons), ([0.25, 1.0], 0.5, 0.0, button::MENU));
    assert_eq!((r.stick, r.squeeze, r.trigger, r.buttons), ([0.0; 2], 0.0, 0.75, button::LOWER));
    let (at, q) = r.aim.unwrap();
    assert!(at.distance(place) < 1e-4 && q.angle_between(turn) < 1e-3, "{at} {q}");
    // the headset's menu
    mock(|m| m.focused = false);
    h.begin();
    assert_eq!(h.hands(), Hands::default());
    mock(|m| m.focused = true);
    h.begin();
    assert_eq!(h.hands(), hands, "and back");
    h.rumble([0, 255], 300);
    h.rumble([0, 0], 0);
    assert_eq!(mock(|m| m.shakes.clone()), [(0, 1.0, 300), (1, 1.0, 300), (0, 0.0, 0), (1, 0.0, 0)]);
}

/// Each controller's buttons are bound to what it has; one a runtime does
/// not know leaves the rest; with none known VR still starts, without them.
#[test]
fn the_controllers_a_runtime_does_not_know_are_passed_over() {
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    let started = |unknown: Vec<&'static str>| {
        fake::set_up(gpu.luid);
        mock(|m| m.unknown = unknown);
        let mut h = Headset::new(fake::start(XrApi::Dx12).unwrap().open_session(&gpu.device, &gpu.queue, 1.0).unwrap(), &gpu.device);
        while h.poll() != Some(true) {}
        h.begin();
        (h.begun(), h.hands().live, mock(|m| m.bound.clone()))
    };
    let (begun, live, bound) = started(vec![]);
    assert_eq!((begun, live, bound.len()), (true, true, 3));
    let touch = &bound.iter().find(|b| b.0.ends_with("touch_controller")).unwrap().1;
    let to = |hand: &str, input: &str| touch.iter().find(|b| b.1 == format!("/user/hand/{hand}/input/{input}")).map(|b| b.0.as_str());
    assert_eq!([to("left", "x/click"), to("right", "a/click"), to("left", "menu/click")], [Some("lower"), Some("lower"), Some("menu")]);
    assert_eq!([to("right", "x/click"), to("left", "a/click"), to("right", "menu/click")], [None; 3], "Touch has none there");
    let (begun, live, bound) = started(vec!["index_controller"]);
    assert_eq!((begun, live, bound.len()), (true, true, 2));
    let (begun, live, _) = started(vec!["index_controller", "touch_controller", "simple_controller"]);
    assert_eq!((begun, live), (true, false));
}

/// What the pointer points at is what was shown: the 2D layer's panel over
/// the world, the flat frame by its own size, and nothing with neither.
#[test]
fn the_board_is_the_picture_shown() {
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    let mut h = open(&gpu);
    while h.poll() != Some(true) {}
    let p = Panel::new(&gpu.device, xr::EYE_FORMAT);
    h.begin();
    draw_with_panel(&gpu, &mut h, &p, [0.5; 4]);
    h.end();
    assert_eq!(h.board(), Some(Board { centre: panel::middle(), size: panel::metres(), pixels: panel::SIZE }));
    h.begin();
    draw(&gpu, &mut h, false);
    h.end();
    let flat = h.board().unwrap();
    assert_eq!(flat.pixels, FLAT);
    assert!((flat.size.0 / flat.size.1 - 2.0).abs() < 1e-5);
    h.begin();
    draw(&gpu, &mut h, true);
    h.end();
    assert_eq!(h.board(), None);
}

/// A hand on the panel: every frame finds it there from the last one's board,
/// and shows the world and the panel. The control: the frame ended as the
/// pointer moved (`App::window_event` does) is an empty one, has no eyes to
/// draw and leaves no board, so the next misses the hand.
#[test]
fn the_pointed_at_panel_is_shown_every_frame() {
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    let mut h = open(&gpu);
    while h.poll() != Some(true) {}
    let p = Panel::new(&gpu.device, xr::EYE_FORMAT);
    let mut frame = |ended: bool| {
        h.begin();
        let hit = h.board().and_then(|b| b.hit(Vec3::ZERO, panel::middle().normalize())).is_some();
        if hit && ended {
            h.end();
        }
        if h.eyes().is_some() {
            draw_with_panel(&gpu, &mut h, &p, [0.5; 4]);
        }
        h.end();
        assert_eq!(left_open(), 0);
        (hit, matches!(fake::last_frame()[..], [Layer::World { .. }, Layer::Panel { .. }]))
    };
    assert_eq!(frame(false), (false, true), "nothing to point at yet");
    for n in 0..5 {
        assert_eq!(frame(false), (true, true), "frame {n}");
    }
    assert_eq!([0; 4].map(|_| frame(true)), [(true, false), (false, true), (true, false), (false, true)], "the control");
}

/// A start that never came back leaves its marker: the next start skips the
/// headset, once. The headset's first picture takes it away, an empty frame
/// does not; so do a failure and the game's end. The control: with no file to
/// keep, no start is skipped.
#[test]
fn a_start_that_died_is_skipped_once() {
    let file = std::env::temp_dir().join(format!("eqoa-vr-start-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let begin = || Marker::begin(Some(file.clone()));
    std::mem::forget(begin().expect("nothing before it"));
    assert!(file.exists(), "written before the runtime is loaded");
    assert!(begin().is_none() && !file.exists(), "skipped, once");
    drop(begin().expect("and tried again"));
    assert!(!file.exists(), "a start that failed cleanly");
    for _ in 0..2 {
        std::mem::forget(Marker::begin(None).expect("the control"));
    }
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    let start = || {
        let mut h = open(&gpu);
        h.marker = begin();
        while h.poll() != Some(true) {}
        h.begin();
        h.end();
        assert!(h.marker.is_some() && file.exists(), "nothing shown yet");
        h
    };
    let mut h = start();
    h.begin();
    draw(&gpu, &mut h, false);
    h.end();
    assert!(!file.exists(), "the first picture");
    drop(h);
    start().quit();
    assert!(!file.exists(), "the game's end");
    let mut h = start();
    mock(|m| m.lose_session = true);
    h.begin();
    assert!(!file.exists() && h.poll().is_none(), "a failure");
}

/// An image the runtime never gives ends VR in about a second, and the game
/// goes on. The control: one that comes does not.
#[test]
fn an_image_that_never_comes_ends_vr() {
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    let mut h = open(&gpu);
    while h.poll() != Some(true) {}
    h.begin();
    draw(&gpu, &mut h, true);
    h.end();
    assert_eq!(h.poll(), Some(true), "the control");
    mock(|m| (m.stuck, m.waits) = (true, Vec::new()));
    h.begin();
    draw(&gpu, &mut h, true);
    h.end();
    assert_eq!((mock(|m| m.waits.clone()), h.poll(), showing(), left_open()), (vec![1_000_000_000], None, false, 0));
}

/// A flat frame larger than the runtime's largest picture is made to fit it,
/// in its shape and all of it. The control: one that fits is its own size.
#[test]
fn the_flat_picture_fits_the_runtimes_largest() {
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    for (most, want) in [((48, 4096), (48, 24)), ((4096, 8), (16, 8)), ((4096, 4096), FLAT), ((0, 0), FLAT)] {
        fake::set_up(gpu.luid);
        mock(|m| m.max_picture = most);
        let mut h = Headset::new(fake::start(XrApi::Dx12).unwrap().open_session(&gpu.device, &gpu.queue, 1.0).unwrap(), &gpu.device);
        while h.poll() != Some(true) {}
        h.begin();
        draw(&gpu, &mut h, false);
        h.end();
        let layers = fake::last_frame();
        let [Layer::Panel { chain, size: metres, .. }] = &layers[..] else { panic!("{layers:?}") };
        let (bytes, size) = fake::shown(&gpu, *chain);
        assert_eq!(size, want, "{most:?}");
        assert!((metres.0 / metres.1 - 2.0).abs() < 1e-5);
        assert!([0, bytes.len() - 4].iter().all(|&i| bytes[i] > 200), "{most:?}: corner to corner");
        assert_eq!(h.board().unwrap().pixels, FLAT, "pointed at in the frame's own pixels");
    }
}

/// A button pressed and let go between two frames is down for one. The
/// controls: one let go as it was seen down is not pressed again, and one
/// that did not change is not pressed.
#[test]
fn a_press_between_two_frames_is_kept() {
    use super::super::hands::button;
    let Some(gpu) = fake::gpu(XrApi::Dx12) else { return };
    let mut h = open(&gpu);
    while h.poll() != Some(true) {}
    let mut frame = |down: bool, changed: bool| {
        mock(|m| {
            m.inputs = if down { vec![("upper", 0, [1.0, 0.0])] } else { Vec::new() };
            m.changed = if changed { vec![("upper", 0)] } else { Vec::new() };
        });
        h.begin();
        let b = h.hands().hand.map(|h| h.buttons);
        h.end();
        b
    };
    assert_eq!(frame(false, false), [0, 0], "the control");
    assert_eq!(frame(false, true), [button::UPPER, 0], "between the two");
    assert_eq!(frame(false, false), [0, 0], "for one frame");
    assert_eq!(frame(true, true), [button::UPPER, 0]);
    assert_eq!(frame(false, true), [0, 0], "the control: let go");
}

/// A frame begun says when it is shown, a period after the last; none begun,
/// nothing.
#[test]
fn a_begun_frame_says_when_it_is_shown() {
    on_each_api(|gpu| {
        let mut h = open(&gpu);
        assert_eq!(h.shown_at(), None);
        h.poll();
        h.begin();
        let first = h.shown_at().unwrap();
        h.end();
        assert_eq!(h.shown_at(), None);
        h.begin();
        assert_eq!(h.shown_at(), Some(first + 11_000_000));
        h.end();
    });
}
