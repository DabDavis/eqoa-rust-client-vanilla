//! Real-disc, offline interaction and framebuffer coverage for both HUDs.
use super::*;
use crate::hudlayout::{self, Beyond, Piece};
use std::path::Path;
use std::time::Duration;

type Size = (u32, u32);
type Rect = [f32; 4];

#[test]
#[ignore = "manual real-disc offline GPU, PC mouse cursor menu"]
fn offline_pc_cursor_menu() {
    use crate::pointer::key;
    use crate::settings;
    let (lib, source, out) = offline_assets();
    settings::testing::reset(false);
    hudlayout::testing_reset();
    settings::set_ui_mode(true).unwrap();
    let mut p = fixture_play();
    p.session.conn = None;
    let mut world = World::new(lib, &source, &mut p);
    let size = (640, 480);
    for _ in 0..12 { world.frame(&mut p, size); }
    p.open_options();
    // Extended > HUD > Mouse. Choose Menu Arrow and the smallest size.
    for k in [key::DOWN, key::DOWN, key::DOWN, key::CROSS, key::DOWN, key::CROSS,
        key::DOWN, key::DOWN, key::DOWN, key::DOWN, key::DOWN, key::DOWN, key::DOWN, key::CROSS,
        key::DOWN, key::DOWN, key::DOWN, key::DOWN, key::CROSS, key::DOWN, key::LEFT] {
        p.panel_key(k, true);
        p.panel_key(k, false);
    }
    for _ in 0..12 { world.frame(&mut p, size); }
    crate::texpack::write_png(&out.join("cursor-menu.png"), size.0, size.1, &world.pixels(&mut p, size)).unwrap();
    let c = settings::client().pc_cursor;
    assert_eq!((c.name(), c.pixels()), ("Menu Arrow", 16));
}

#[test]
#[ignore = "manual real-disc offline GPU, color vision menu and HUD"]
fn offline_color_vision() {
    use crate::pointer::key;
    use crate::settings;
    let (lib, source, out) = offline_assets();
    settings::testing::reset(false);
    hudlayout::testing_reset();
    settings::set_ui_mode(false).unwrap();
    let mut p = fixture_play();
    p.session.conn = None;
    p.target_info = Some(2);
    p.rings.con = Some(0);
    let mut world = World::new(lib, &source, &mut p);
    let mut capture = |p: &mut Play, size: Size, file: &str| {
        for _ in 0..12 { world.frame(p, size); }
        let image = world.pixels(p, size);
        crate::texpack::write_png(&out.join(file), size.0, size.1, &image).unwrap();
    };
    let size = (960, 540);
    capture(&mut p, size, "original.png");
    let mut opts = settings::client();
    opts.vision.change(crate::accessibility::MODE, 1);
    opts.vision.contrast = true;
    opts.combat_text = crate::damage::Layout::Split;
    settings::set_client(opts);
    p.damage.add_row(-120, 1, None, 1.0);
    p.damage.add_row(120, 1, None, 1.0);
    capture(&mut p, size, "controller.png");
    // Check the widest number against a bright fill and the empty gauge.
    p.entities.slots[0].as_mut().unwrap().p19 = 255;
    p.entities.slots[1].as_mut().unwrap().p19 = 0;
    capture(&mut p, (1920, 1080), "health-bars.png");
    p.entities.slots[0].as_mut().unwrap().p19 = 75;
    p.entities.slots[1].as_mut().unwrap().p19 = 128;
    settings::set_ui_mode(true).unwrap();
    capture(&mut p, (640, 480), "pc.png");
    p.open_options();
    assert_eq!(p.mode, 34);
    let press = |p: &mut Play, k| {
        p.panel_key(k, true);
        p.panel_key(k, false);
    };
    for k in [key::DOWN, key::DOWN, key::DOWN, key::CROSS] { press(&mut p, k); }
    // Search follows the last folder even when Touch or Mercenaries is hidden.
    for _ in 0..12 { press(&mut p, key::DOWN); }
    for k in [key::UP, key::CROSS, key::CROSS, key::RIGHT] { press(&mut p, k); }
    capture(&mut p, (640,480), "color-vision.png");
    assert_eq!(settings::client().vision.value(crate::accessibility::MODE), "Deuteranopia");
    for k in [key::TRIANGLE, key::DOWN, key::CROSS, key::LEFT] { press(&mut p, k); }
    capture(&mut p, (640,480), "name-tags.png");
    assert!(!settings::client().vision.cue(crate::accessibility::Cue::Player));
    assert!(settings::client().vision.cue(crate::accessibility::Cue::Pet));
    for k in [key::TRIANGLE, key::DOWN, key::CROSS, key::RIGHT] { press(&mut p, k); }
    capture(&mut p, size, "custom.png");
    assert_eq!(settings::client().vision.value(crate::accessibility::MODE), "Custom");
}

/// One-Handed Mode: the strip on either side in both interfaces and at the
/// sizes' ends, what it asks, the Action Menu's pages and the options' pages.
#[test]
#[ignore = "manual real-disc offline GPU, One-Handed Mode"]
fn offline_one_handed() {
    use crate::onehand::{Layout, Press, Settings};
    use crate::settings;
    let (lib, source, out) = offline_assets();
    settings::testing::reset(false);
    hudlayout::testing_reset();
    settings::set_ui_mode(false).unwrap();
    let mut p = fixture_play();
    p.session.conn = None;
    let mut world = World::new(lib, &source, &mut p);
    let set = |s: Settings| settings::set_client(settings::ClientOptions { onehand: s, ..settings::client() });
    let mut capture = |p: &mut Play, size: Size, file: &str| {
        for _ in 0..12 {
            p.one_hand_frame(glam::Vec3::ZERO);
            world.frame(p, size);
        }
        crate::texpack::write_png(&out.join(file), size.0, size.1, &world.pixels(p, size)).unwrap();
    };
    let on = |layout| Settings { layout, ..Default::default() };
    capture(&mut p, (960, 540), "oh-off.png");
    for (l, name) in [(Layout::Mouse, "mouse"), (Layout::LeftKeys, "left"), (Layout::RightPad, "rightpad")] {
        set(on(l));
        capture(&mut p, (960, 540), &format!("oh-{name}.png"));
    }
    set(Settings { size: 200, ..on(Layout::RightKeys) });
    capture(&mut p, (640, 480), "oh-largest-4x3.png");
    set(on(Layout::Mouse));
    p.action_menu();
    for page in 0..5 {
        capture(&mut p, (960, 540), &format!("oh-menu{page}.png"));
        p.one_hand_press(Press::Page(1));
    }
    p.action_menu();
    settings::set_ui_mode(true).unwrap();
    set(on(Layout::Mouse));
    capture(&mut p, (1920, 1080), "oh-pc.png");
    // what it asks, where the server limits it
    p.session.automation = Some(net::session::Automation { off: 0x3F, splits: true, pressed: true, ..Default::default() });
    p.one_hand_ask();
    capture(&mut p, (960, 540), "oh-asks.png");
    p.session.automation = None;
    p.open_options();
    capture(&mut p, (640, 480), "oh-options.png");
}

// Keep one static world, camera and GPU for every input and timed observation.
// This also makes the terrain behind each chat pane a stable pixel reference.
pub(super) struct World {
    lib: esf::Library,
    walker: crate::walker::Walker,
    stream: crate::stream::Streamer,
    body: render::GpuModel,
    renderer: render::Renderer,
    device: wgpu::Device,
    queue: wgpu::Queue,
    view: render::View,
}

impl World {
    pub(super) fn new(mut lib: esf::Library, source: &crate::viewer::Source, p: &mut Play) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
        let mut renderer = render::Renderer::new(&device, &queue, render::TARGET_FORMAT);
        p.loading.wait = None;
        p.take_modules(None);
        p.attach_ui(&mut renderer, &device, &queue, render::TARGET_FORMAT, &lib);
        let scene = source.scene(&lib);
        let view = source.camera(scene.bounds).view(scene.bounds, 16. / 9.);
        let (mut walker, model, mut stream) = source.walker(&mut lib, &scene).unwrap();
        let at = glam::Vec3::from(walker.cam.walk.phys.position.to_array());
        stream.update(at, &mut walker.scene, &lib, crate::stream::Gpu { renderer: &mut renderer, device: &device, queue: &queue }, None);
        let (matrix, palette) = walker.pose();
        let mut body = renderer.upload(&device, &queue, &model, &[matrix], &render::library_textures(&lib));
        renderer.set_palette(&queue, &body, &palette);
        crate::play::place_body(&mut body, &walker, matrix);
        Self { lib, walker, stream, body, renderer, device, queue, view }
    }

    pub(super) fn frame(&mut self, p: &mut Play, size: Size) {
        let (projection, view) = self.walker.view(size.0 as f32 / size.1 as f32);
        self.view.view_proj = projection * view;
        self.view.eye = self.walker.eye_position();
        p.attach_ui(&mut self.renderer, &self.device, &self.queue, render::TARGET_FORMAT, &self.lib);
        p.map_frame(&self.walker, &self.lib, &self.device, &self.queue, render::TARGET_FORMAT, size, 1./30., [0.; 4]);
        p.hud(self.renderer.ui.as_mut().unwrap(), &self.walker, i64::from(p.session.now()), self.view.view_proj, size, true);
    }

    pub(super) fn pixels(&mut self, p: &Play, size: Size) -> Vec<u8> {
        let items: Vec<_> = self.stream.draws().chain(std::iter::once(render::Draw::Model(&self.body))).collect();
        render::capture_around(&self.device, &self.queue, &mut self.renderer, size.0, size.1, &self.view, &items, None, None,
            |encoder, color, depth, render_size| p.map.draw_mini(&self.device, encoder, color, depth, size, render_size))
    }
}

fn rect(piece: Piece) -> Rect { hudlayout::drawn(piece).unwrap_or_else(|| panic!("{piece:?} missing")) }
fn size_of(r: Rect) -> [f32; 2] { [r[2] - r[0], r[3] - r[1]] }
fn in_rect(r: Rect, x: f32, y: f32) -> [f32; 2] { [r[0] + x * (r[2]-r[0]), r[1] + y * (r[3]-r[1])] }
fn pixel(size: Size, at: [f32; 2]) -> [f32; 2] { render::ui::window_from_frame(size, at) }
fn mouse(size: Size, at: [f32; 2]) -> (f64, f64) { let [x, y] = pixel(size, at); (x.into(), y.into()) }

fn resize(world: &mut World, p: &mut Play, size: Size, piece: Piece) {
    let before = rect(piece);
    let previous = hudlayout::piece_scale_percent(piece);
    let dims = size_of(before);
    let screen = Beyond::of(size).screen();
    // Use a rendered handle whose direction has room for a real pointer.
    let (from, to, sign) = hudlayout::scale_grips(piece).into_iter().find_map(|(r, sign)| {
        let from = in_rect(r, 0.5, 0.5);
        let to = [from[0] + dims[0] * 0.18 * sign[0], from[1] + dims[1] * 0.18 * sign[1]];
        (to[0] >= screen[0] && to[1] >= screen[1] && to[0] < screen[2] && to[1] < screen[3]).then_some((from, to, sign))
    }).unwrap_or_else(|| panic!("no on-screen scaling handle for {piece:?}: {before:?}"));
    if !crate::settings::pc_mode() {
        p.test_pad_drag(size, from, to);
    } else {
        assert!(p.hud_press(pixel(size, from), size), "{piece:?} size handle");
        assert_eq!(hudlayout::dragged(), Some(piece), "handle must belong to its own piece");
        assert!(p.hud_drag(pixel(size, to), size));
        assert!(p.hud_release());
    }
    world.frame(p, size);
    let painted = rect(piece);
    let after = size_of(painted);
    let next = hudlayout::piece_scale_percent(piece);
    assert!(next > previous && after[0] > dims[0] * 1.04 && after[1] > dims[1] * 1.04, "{piece:?}: {dims:?}/{previous}% → {after:?}/{next}%");
    let fixed = |r: Rect| [r[if sign[0] > 0. { 0 } else { 2 }], r[if sign[1] > 0. { 1 } else { 3 }]];
    let anchor = fixed(before);
    let fits = (0..2).all(|axis| {
        let outward = anchor[axis] + sign[axis] * after[axis];
        outward >= screen[axis] && outward <= screen[axis + 2]
    });
    if fits {
        let a = pixel(size, anchor);
        let b = pixel(size, fixed(painted));
        assert!((a[0]-b[0]).abs() <= 1.5 && (a[1]-b[1]).abs() <= 1.5, "{piece:?} changed its opposite painted corner: {a:?} → {b:?}, handle {sign:?}");
    }
    eprintln!("HUD handle {piece:?}: {previous}% → {next}%, {before:?} → {painted:?}, fixed corner {anchor:?} checked={fits}");
}

fn hit(p: &mut Play, size: Size, at: [f32;2]) -> bool {
    let (x, y) = mouse(size, at);
    p.point(crate::mouse::Click::Target(x, y), size, false)
}

fn cast_slots(p: &Play) -> Vec<u8> {
    p.session.record.as_ref().unwrap().iter().filter_map(|(channel, data)|
        (*channel == drdp::TYPE_GUARANTEED && data.starts_with(&[0x32, 0])).then(|| data[6])).collect()
}

fn added_area(current: Rect, original: Rect) -> [f32; 2] {
    for y in [0.67, 0.88, 0.12, 0.94, 0.06] { for x in [0.08, 0.92, 0.5] {
        let q = in_rect(current, x, y);
        if q[0] < original[0] - 1. || q[0] > original[2] + 1. || q[1] < original[1] - 1. || q[1] > original[3] + 1. {
            return q;
        }
    }}
    panic!("no newly occupied area in {current:?} compared with {original:?}");
}

fn check_hits(world: &mut World, p: &mut Play, size: Size, original: [Rect;2]) {
    let mini = rect(Piece::Minimap);
    let rim = added_area(mini, original[0]);
    assert!(p.map.mini_contains(pixel(size, rim)), "map layer's wheel/hover rectangle at {size:?}");
    assert!(!p.map.mini_contains(pixel(size, [mini[0] - 4., rim[1]])), "beyond the drawn left roller");
    assert!(hit(p, size, rim) && p.map.open, "clicking the resized minimap opens the map");
    p.map.close();
    assert!(hit(p, size, in_rect(rect(Piece::Player), 0.91, 0.52)));
    assert_eq!(p.target, 0x100, "clicking the scaled player's status bars targets self");
    p.target = 0x200;
    world.frame(p, size);
    let spells = rect(Piece::SpellBars);
    p.session.record = Some(Vec::new());
    assert!(hit(p, size, in_rect(spells, 0.15, 0.875)), "bar one, second gem");
    assert!(hit(p, size, in_rect(spells, 0.95, 0.125)), "bar four, tenth gem");
    let mut edge = crate::binds::KeyEdge::default();
    edge.pc_mode = true;
    let Some(crate::binds::Sent::Slot(bar, gem)) = edge.key("2", true, false, false, &crate::settings::binds()) else { panic!("2 must resolve to an equipped gem"); };
    p.keyboard_slot_edge(bar, gem, true, false);
    p.keyboard_slot_edge(bar, gem, false, false);
    assert_eq!(cast_slots(p), [1, 39, 1], "rendered cells and keyboard dispatch on {size:?}");
    let pane = added_area(rect(Piece::Chat1), original[1]);
    assert!(p.chat_wheel(mouse(size, pane), size, 1.), "detached pane takes wheel in its resized bounds");
    assert!(p.chat_wheel(mouse(size, pane), size, -1.));
    eprintln!("{size:?}: minimap hit/wheel area, player selection, cast slots [1,39,1], detached chat wheel verified");
}

// Convert each pane's bounds into the physical framebuffer for independent
// measurements of color changes and the seam beneath the tabs.
fn physical(size: Size, r: Rect) -> [usize; 4] {
    let a = pixel(size, [r[0], r[1]]);
    let b = pixel(size, [r[2], r[3]]);
    [a[0].ceil().max(0.) as usize, a[1].ceil().max(0.) as usize,
        b[0].floor().min(size.0 as f32) as usize, b[1].floor().min(size.1 as f32) as usize]
}

fn difference(size: Size, a: &[u8], b: &[u8], r: [usize; 4]) -> usize {
    let mut count = 0;
    for y in r[1]..r[3] { for x in r[0]..r[2] {
        let i = 4 * (y * size.0 as usize + x);
        if (0..3).any(|c| a[i+c].abs_diff(b[i+c]) > 8) { count += 1; }
    }}
    count
}

fn wait_until(p: &Play, start: u32, millis: u32) {
    let elapsed = p.session.now().wrapping_sub(start);
    std::thread::sleep(Duration::from_millis(u64::from(millis.saturating_sub(elapsed))));
}

fn fade(world: &mut World, p: &mut Play, size: Size, out: &Path) {
    let mut options = crate::settings::client();
    assert!(!options.chat_wake_on_message, "incoming traffic is passive in the default PC profile");
    options.chat_fade_seconds = 1;
    options.chat_wake_on_message = true;
    crate::settings::set_client(options);
    p.chat_moved((size.0 as f64 / 2., size.1 as f64 / 2.), size);
    let start = p.session.now();
    p.add_chat("Friend: The gate is open.".into(), [1.; 4]);
    p.add_chat("Tester tells you, 'Keep watch.'".into(), [1.; 4]);
    let capture = |world: &mut World, p: &mut Play| {
        world.frame(p, size);
        world.pixels(p, size)
    };
    let active = capture(world, p);
    let main = physical(size, rect(Piece::Chat));
    let tells = physical(size, rect(Piece::Chat1));
    wait_until(p, start, 1500);
    let mid_time = p.session.now().wrapping_sub(start);
    let half = capture(world, p);
    wait_until(p, start, 2120);
    let idle = capture(world, p);
    for r in [main, tells] {
        let full = difference(size, &active, &idle, r);
        let fading = difference(size, &half, &idle, r);
        assert!(full > 400 && fading > 100 && difference(size, &half, &active, r) > 100, "progressive fade at {mid_time}ms: {r:?}, full={full}, half={fading}");
        // This strip crosses the tab's bottom and the panel's top. A gap
        // exposes the same terrain as the fully faded frame for an entire row.
        let left = r[0] + 12;
        for y in r[1] + 4..(r[1] + 36).min(r[3]) {
            let count = difference(size, &active, &idle, [left, y, left + 18, y + 1]);
            assert!(count >= 3, "daylight between chat header and panel at physical row {y} of {r:?}");
        }
    }
    let mut options = crate::settings::client();
    options.chat_wake_on_message = false;
    crate::settings::set_client(options);
    p.add_chat("You hit a training dummy for 24 damage.".into(), [1.;4]);
    p.add_chat("Tester tells you, 'Checking the idle feed.'".into(), [1.;4]);
    let passive = capture(world, p);
    assert!(difference(size, &idle, &passive, main) < 30 && difference(size, &idle, &passive, tells) < 30,
        "passive incoming combat and tells must leave idle panes faded");
    let mut options = crate::settings::client();
    options.chat_wake_on_message = true;
    crate::settings::set_client(options);
    // The hidden panes retain their actual pointer targets.
    p.chat_moved(mouse(size, in_rect(rect(Piece::Chat1), 0.6, 0.6)), size);
    let hover = capture(world, p);
    assert!(difference(size, &idle, &hover, tells) > 400 && difference(size, &idle, &hover, main) < 30);
    p.add_chat("Friend: The group is ready.".into(), [1.; 4]);
    let incoming = capture(world, p);
    assert!(difference(size, &idle, &incoming, main) > 400 && difference(size, &idle, &incoming, tells) > 400);
    p.chat_moved((size.0 as f64 / 2., size.1 as f64 / 2.), size);
    let reset = p.session.now();
    wait_until(p, reset, 2120);
    let idle_again = capture(world, p);
    assert!(difference(size, &idle, &idle_again, main) < 30 && difference(size, &idle, &idle_again, tells) < 30);
    p.add_chat("Tester tells you, 'Only the Tells pane should wake.'".into(), [1.; 4]);
    let routed = capture(world, p);
    assert!(difference(size, &idle, &routed, tells) > 400 && difference(size, &idle, &routed, main) < 30);
    let mut options = crate::settings::client();
    options.chat_fade_seconds = 0;
    crate::settings::set_client(options);
    let off = capture(world, p);
    assert!(difference(size, &idle, &off, main) > 400);
    // Stack the Main and Tells crops for easy comparison across frames,
    // even when their actual positions lie on opposite sides of the screen.
    let width = (main[2]-main[0]).max(tells[2]-tells[0]);
    let height = main[3]-main[1] + 3 + tells[3]-tells[1];
    for (name, pixels) in [("active", active), ("mid", half), ("idle", idle), ("hover-tells", hover), ("incoming", incoming), ("routed-tell", routed)] {
        let mut rows = vec![0; 4 * width * height];
        for (r, offset) in [(main, 0), (tells, main[3] - main[1] + 3)] {
            for y in r[1]..r[3] {
                let from = 4 * (y * size.0 as usize + r[0]);
                let to = 4 * (offset + y - r[1]) * width;
                let length = 4 * (r[2] - r[0]);
                rows[to..to+length].copy_from_slice(&pixels[from..from+length]);
            }
        }
        crate::texpack::write_png(&out.join(format!("offline-pc-chat-{name}.png")), width as u32, height as u32, &rows).unwrap();
    }
    eprintln!("chat elapsed {mid_time}ms midfade, 2120ms fully faded; passive combat and tells stay hidden, optional incoming/hover wake and delay Off restore the relevant panes; no exposed terrain between the tabs and panels at {main:?}, {tells:?}");
}

#[test]
#[ignore = "manual real-disc offline GPU, PC and Controller"]
fn offline_target_of_target_moves_resizes_and_hides() {
    use crate::settings;

    let (lib, source, out) = offline_assets();
    settings::testing::reset(false);
    hudlayout::testing_reset();
    let mut p = fixture_play();
    let target = p.target;
    p.target_info = Some(1);
    p.entities.slots[1].as_mut().unwrap().creature.as_mut().unwrap().target = 0x100;
    let mut world = World::new(lib, &source, &mut p);
    let size = (960, 540);
    let piece = Piece::TargetOfTarget;
    let enable = |on| settings::set_client(settings::ClientOptions { target_of_target_bar: on, ..settings::client() });

    for pc in [false, true] {
        settings::set_ui_mode(pc).unwrap();
        world.frame(&mut p, size);
        assert!(hudlayout::drawn(piece).is_none(), "off by default");
        enable(true);
        for _ in 0..8 { world.frame(&mut p, size); }
        let original = rect(piece);
        assert!(original[1] >= rect(Piece::Target)[3], "bar is below the target, PC={pc}");
        assert!(original[3] <= Beyond::of(size).screen()[3], "bar fits on screen, PC={pc}");
        let mode = if pc { "pc" } else { "controller" };
        let pixels = world.pixels(&p, size);
        let rgba = pixels.as_chunks::<4>().0;
        let [left, top] = pixel(size, in_rect(original, 0.0, 0.65)).map(|v| v.floor() as usize);
        let [right, bottom] = pixel(size, [original[2], original[3]]).map(|v| v.ceil() as usize);
        assert!((top..bottom).any(|y| {
            let row = y * size.0 as usize;
            rgba[row + left..row + right].iter().any(|&[r, g, b, _]| r > 120 && r > g.saturating_add(64) && r > b.saturating_add(64))
        }), "health fill is visible, PC={pc}");
        crate::texpack::write_png(&out.join(format!("target-of-target-{mode}.png")), size.0, size.1, &pixels).unwrap();

        // a left click on the bar as drawn targets the creature it shows
        let [x, y] = pixel(size, in_rect(original, 0.5, 0.5));
        assert!(p.point(crate::mouse::Click::Target(x.into(), y.into()), size, false), "the bar's click, PC={pc}");
        assert_eq!(p.target, 0x100, "its creature targeted, PC={pc}");
        p.target = target;
        p.target_info = Some(1);
        world.frame(&mut p, size);
        assert_eq!(rect(piece), original, "the target back, the bar back, PC={pc}");

        p.target = u32::MAX;
        world.frame(&mut p, size);
        assert!(hudlayout::drawn(piece).is_none(), "no target in play");
        hudlayout::set_unlocked(true);
        world.frame(&mut p, size);
        let from = in_rect(rect(piece), 0.5, 0.6);
        assert!(p.hud_press(pixel(size, from), size));
        assert_eq!(hudlayout::dragged(), Some(piece));
        assert!(p.hud_drag(pixel(size, [from[0] + 170.0, from[1] - 12.0]), size) && p.hud_release());
        world.frame(&mut p, size);
        assert!(rect(piece)[0] > original[0] + 100.0);
        resize(&mut world, &mut p, size, piece);
        let saved = hudlayout::layout();

        hudlayout::set_unlocked(false);
        hudlayout::testing_reset();
        assert_eq!(hudlayout::layout(), saved);
        p.target = target;
        world.frame(&mut p, size);
        assert!(rect(piece)[0] > original[0] + 100.0);
        enable(false);
        world.frame(&mut p, size);
        assert!(hudlayout::drawn(piece).is_none(), "toggle hides the bar");
    }
}

#[test]
#[ignore = "manual real-disc offline GPU, PC and Controller"]
fn offline_buff_tooltip_above_a_moved_bar() {
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
    let mut p = fixture_play();
    let mut world = World::new(lib, &source, &mut p);
    let size = (1440, 810);
    p.session.buffs_offer = true;
    p.session.agree_buffs(true);
    p.session.buffs_at = p.session.now();
    p.session.buffs = FIXTURE_SPELLS.iter().enumerate().map(|(i, &(name, _, icon, ..))| net::buffs::Line {
        id: i as u32 + 1, name: name.into(), icon: icon as u32, whose: net::buffs::ON_PLAYER,
        left_ms: 240_000, removable: true, stacks: 0,
    }).collect();
    let black = p.hud.as_ref().unwrap().1.surface(vi::ui::icon_id("black")).unwrap();
    for (pc, mode, scale) in [(true, "pc", 100), (false, "controller", 125)] {
        crate::settings::set_ui_mode(pc).unwrap();
        // Move the stacked spells out of the way so the buff row is visible.
        assert!(crate::settings::save_hud_layout(&format!("effects l 110 t 378\nsize effects {scale}\nspellbars r -100 b -245\n")));
        hudlayout::testing_reset();
        p.spell_hover(None, size);
        for _ in 0..8 { world.frame(&mut p, size); }
        let bar = rect(Piece::Effects);
        let icon = in_rect(bar, 0.56, 0.5);
        p.spell_hover(Some(pixel(size, icon)), size);
        world.frame(&mut p, size);
        assert_eq!(rect(Piece::Effects), bar, "the tooltip must not move or enlarge the bar");
        crate::texpack::write_png(&out.join(format!("buff-tooltip-{mode}.png")), size.0, size.1, &world.pixels(&p, size)).unwrap();
        let ui = world.renderer.ui.as_ref().unwrap();
        let tip = ui.quads.iter().rev().find(|q| q.tex == black && q.color[3] == 0.8
            && q.pos[0][0] < icon[0] && q.pos[2][0] > icon[0] && (q.pos[2][1] - bar[1]).abs() < 6.)
            .expect("tooltip backdrop above the hovered buff");
        let [l, t, r, b] = tip.clip.unwrap_or([0, 0, 640, 448]);
        assert!(tip.pos.iter().all(|&[x, y]| x >= l as f32 && x <= r as f32 && y >= t as f32 && y <= b as f32),
            "{mode}: buff tooltip {:?} cut by {:?}", tip.pos, tip.clip);
    }
}

#[test]
#[ignore = "manual real-disc offline GPU, PC and Controller"]
fn offline_map_tooltip_and_bars_move_independently() {
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
    let mut p = fixture_play();
    let mut world = World::new(lib, &source, &mut p);
    let size = (960, 540);
    let tip = Piece::MapTooltip;
    // Put a friendly NPC at the center of the map for a real hover after Lock.
    let npc = p.entities.slots[1].as_mut().unwrap();
    npc.actor_pos = world.walker.cam.walk.phys.position.to_array();
    npc.creature.as_mut().unwrap().npc_flags |= 0x80;
    for pc in [false, true] {
        crate::settings::set_ui_mode(pc).unwrap();
        p.chat_line("/hud move");
        for _ in 0..8 { world.frame(&mut p, size); }
        let drag = |p: &mut Play, piece, from: [f32; 2], delta: [f32; 2]| {
            let to = [from[0] + delta[0], from[1] + delta[1]];
            if pc {
                assert!(p.hud_press(pixel(size, from), size));
                assert_eq!(hudlayout::dragged(), Some(piece));
                assert!(p.hud_drag(pixel(size, to), size) && p.hud_release());
            } else {
                p.test_pad_drag(size, from, to);
            }
        };
        let bars = if pc { Piece::SpellBars } else { Piece::QuickMenus };
        assert_eq!(hudlayout::layout().get(tip), None, "the other interface has its own layout");
        let (auto, original, map) = (rect(tip), rect(bars), rect(Piece::Minimap));
        drag(&mut p, bars, in_rect(original, 0.15, 0.06), if pc { [55., -55.] } else { [-520., 145.] });
        for _ in 0..3 { world.frame(&mut p, size); }
        let moved = rect(bars);
        assert_ne!(moved, original);
        assert_eq!(rect(Piece::Minimap), map);
        assert_eq!(rect(tip), auto, "bars moved the default tooltip");
        drag(&mut p, tip, in_rect(auto, 0.5, 0.5), [-75., 50.]);
        world.frame(&mut p, size);
        assert_eq!(&rect(tip)[..2], &[auto[0] - 75., auto[1] + 50.]);
        resize(&mut world, &mut p, size, tip);
        assert_eq!(rect(bars), moved);
        let placed = rect(tip);
        let pin = [placed[2] - 6., placed[1] + 5.];
        assert!(p.hud_press(pixel(size, pin), size) && p.hud_release());
        p.chat_line("/hud lock");
        hudlayout::testing_reset();
        p.map.mini_hover(Some(pixel(size, in_rect(map, 0.5, 0.5))));
        world.frame(&mut p, size);
        assert_eq!(&rect(tip)[..2], &placed[..2], "the NPC card uses the saved position");
        assert_ne!(size_of(rect(tip)), size_of(placed));
        p.chat_line("/hud move");
        world.frame(&mut p, size);
        assert_eq!(rect(tip), placed);
        assert!(hudlayout::scale_grips(tip).is_empty());
        assert_eq!(rect(bars), moved);
        drag(&mut p, bars, in_rect(moved, 0.15, 0.06), if pc { [25., -25.] } else { [-60., 0.] });
        world.frame(&mut p, size);
        assert_ne!(rect(bars), moved);
        assert_eq!(rect(tip), placed, "bars moved a pinned tooltip");
        let mode = if pc { "pc" } else { "controller" };
        crate::texpack::write_png(&out.join(format!("map-tooltip-{mode}.png")), size.0, size.1, &world.pixels(&p, size)).unwrap();
        p.map.mini_hover(None);
        p.chat_line("/hud lock");
    }
}

/// The spells' tooltip in Move HUD on both interfaces, the Controller's with
/// its quick menus and its stacked bars: a sample to drag and size, and then
/// a real spell's where it was put.
#[test]
#[ignore = "manual real-disc offline GPU, PC and Controller"]
fn offline_spell_tooltip_moves() {
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    let mut p = fixture_play();
    for a in p.abilities.values_mut() {
        a.desc = "Calls down a burning bolt that strikes the target at once, then burns for a while after. The heat grows with the caster's skill, and a target weak to fire takes more.".into();
    }
    let mut world = World::new(lib, &source, &mut p);
    let size = (960, 540);
    let tip = Piece::SpellTooltip;
    let black = p.hud.as_ref().unwrap().1.surface(vi::ui::icon_id("black")).unwrap();
    // the tooltip's backdrop as drawn: none is up without one
    let card = |world: &World| world.renderer.ui.as_ref().unwrap().quads.iter().rev().find(|q| q.tex == black && q.color[3] == 0.85)
        .map(|q| [q.pos[0][0], q.pos[0][1], q.pos[2][0], q.pos[2][1]]);
    for (name, pc, stacked) in [("pc", true, false), ("menus", false, false), ("stacked", false, true)] {
        crate::settings::set_ui_mode(pc).unwrap();
        crate::settings::set_client(crate::settings::ClientOptions { stacked_bars: stacked, ..crate::settings::client() });
        hudlayout::testing_reset();
        hudlayout::reset();
        let save = |world: &mut World, p: &Play, what: &str| crate::texpack::write_png(&out.join(format!("spell-tip-{name}-{what}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
        for _ in 0..8 { world.frame(&mut p, size); }
        let bars = if pc || stacked { Piece::SpellBars } else { Piece::QuickMenus };
        assert!(hudlayout::drawn(tip).is_none() && card(&world).is_none(), "{name}: no pointer, no tooltip");
        let r = rect(bars);
        let gem = (0..40).flat_map(|x| (0..40).map(move |y| [x as f32 / 40.0, y as f32 / 40.0])).map(|[x, y]| in_rect(r, x, y))
            .find(|&at| { p.spell_hover(Some(pixel(size, at)), size); world.frame(&mut p, size); card(&world).is_some() })
            .expect("a spell under the pointer");
        save(&mut world, &p, "hover");
        p.chat_line("/hud move");
        for _ in 0..3 { world.frame(&mut p, size); }
        save(&mut world, &p, "move");
        let auto = rect(tip);
        let from = in_rect(auto, 0.5, 0.6);
        let to = [from[0] - (auto[0] - 40.0), from[1] - (auto[1] - 150.0)];
        if pc {
            assert!(p.hud_press(pixel(size, from), size));
            assert_eq!(hudlayout::dragged(), Some(tip));
            assert!(p.hud_drag(pixel(size, to), size) && p.hud_release());
        } else {
            p.test_pad_drag(size, from, to);
        }
        world.frame(&mut p, size);
        assert_eq!(&rect(tip)[..2], &[40.0, 150.0], "{name}");
        resize(&mut world, &mut p, size, tip);
        let placed = rect(tip);
        p.chat_line("/hud lock");
        hudlayout::testing_reset();
        p.spell_hover(Some(pixel(size, gem)), size);
        world.frame(&mut p, size);
        let shown = card(&world).expect("the spell's tooltip");
        assert!((shown[0] - placed[0]).abs() <= 1.0 && (shown[1] - placed[1]).abs() <= 1.0, "{name}: {shown:?} at {placed:?}");
        assert!(hudlayout::drawn(tip).is_none(), "{name}: not a piece in play");
        save(&mut world, &p, "placed");
        p.spell_hover(None, size);
    }
}

#[test]
#[ignore = "manual real-disc offline GPU, Controller"]
fn offline_controller_hud_edits_and_raid_input() {
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
    crate::settings::set_ui_mode(false).unwrap();
    let mut p = fixture_play();
    let mut world = World::new(lib, &source, &mut p);
    let size = (960, 540);
    let b = Beyond::of(size);
    p.chat_line("/hud");
    for _ in 0..8 { world.frame(&mut p, size); }
    for (piece, at) in hudlayout::drawn_all() {
        assert!(!hudlayout::scale_grips(piece).is_empty(), "missing Controller grip for {piece:?} at {at:?}");
    }
    crate::texpack::write_png(&out.join("offline-controller-move-hud.png"), size.0, size.1, &world.pixels(&p, size)).unwrap();
    for piece in [Piece::Player, Piece::Target, Piece::Chat, Piece::QuickMenus] {
        resize(&mut world, &mut p, size, piece);
        hudlayout::reset();
        world.frame(&mut p, size);
    }
    let chat = rect(Piece::Chat);
    let grip = [chat[0] + 9., chat[1] + 6.];
    assert!(p.hud_press(pixel(size, grip), size));
    assert!(p.hud_drag(pixel(size, [grip[0] + 90., grip[1] - 34.]), size) && p.hud_release());
    world.frame(&mut p, size);
    let resized = size_of(rect(Piece::Chat));
    assert!(resized[0] < size_of(chat)[0] && resized[1] > size_of(chat)[1]);
    p.fake_roll(1);
    world.frame(&mut p, size);
    let piece = Piece::RaidPrompts;
    let initial = rect(piece);
    let from = in_rect(initial, 0.5, 0.6);
    assert!(p.hud_press(pixel(size, from), size));
    assert_eq!(hudlayout::dragged(), Some(piece));
    assert!(p.hud_drag(pixel(size, [from[0] - 200., from[1] - 35.]), size) && p.hud_release());
    world.frame(&mut p, size);
    assert!(rect(piece)[0] < initial[0] - 190.);
    resize(&mut world, &mut p, size, piece);
    let moved = rect(piece);
    let pin = [moved[2] - 6., moved[1] + 5.];
    assert!(p.hud_press(pixel(size, pin), size) && p.hud_release());
    world.frame(&mut p, size);
    assert!(hudlayout::scale_grips(piece).is_empty());
    p.chat_line("/hud lock");
    let saved = hudlayout::layout();
    crate::settings::set_ui_mode(true).unwrap();
    assert_eq!(hudlayout::layout(), hudlayout::Layout::default());
    crate::settings::set_ui_mode(false).unwrap();
    assert_eq!(hudlayout::layout(), saved);
    world.frame(&mut p, size);
    assert_eq!(size_of(rect(Piece::Chat)), resized);
    assert_eq!(rect(piece), moved);
    assert!(p.rolls_cover(pixel(size, hudlayout::frame_point(piece, [450., 180.], b)), size));
    assert!(!p.rolls_cover(pixel(size, [450., 180.]), size));
}

#[test]
#[ignore = "manual real-disc offline GPU, 960x540 and 640x480"]
fn offline_resized_hud_inputs_and_timed_chat() {
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
    crate::settings::set_ui_mode(true).unwrap();
    crate::settings::set_chat_detached(1, true).unwrap();
    let mut p = fixture_play();
    for i in 0..15 { p.add_chat(format!("Tester tells you, 'Line {i}.'"), [1.;4]); }
    let mut world = World::new(lib, &source, &mut p);
    let wide = (960, 540);
    for _ in 0..8 { world.frame(&mut p, wide); }
    let sizes = [wide, (640, 480)];
    let original = sizes.map(|size| {
        world.frame(&mut p, size);
        world.frame(&mut p, size);
        [rect(Piece::Minimap), rect(Piece::Chat1)]
    });
    hudlayout::set_unlocked(true);
    world.frame(&mut p, wide);
    world.frame(&mut p, wide);
    for (piece, _) in hudlayout::drawn_all() {
        assert!(!hudlayout::scale_grips(piece).is_empty(), "visible unlocked {piece:?} should expose a size handle");
    }
    let pieces = [Piece::Target, Piece::Player, Piece::Minimap, Piece::SpellBars, Piece::Chat1];
    for piece in pieces { resize(&mut world, &mut p, wide, piece); }
    // Move the detached pane a short distance inside its current column.
    // Either horizontal or vertical separation allows independent sampling.
    let tells = rect(Piece::Chat1);
    let main = rect(Piece::Chat);
    let sideways = tells[0] >= main[2] || main[0] >= tells[2];
    let delta = if sideways { [-14., 14.] } else { [0., -(tells[3] - main[1] + 16.).max(20.)] };
    let at = in_rect(tells, 0.55, 0.55);
    assert!(p.hud_press(pixel(wide, at), wide));
    assert_eq!(hudlayout::dragged(), Some(Piece::Chat1));
    assert!(p.hud_drag(pixel(wide, [at[0]+delta[0], at[1]+delta[1]]), wide) && p.hud_release());
    world.frame(&mut p, wide);
    let moved = rect(Piece::Chat1);
    assert_ne!(moved, tells);
    assert!(moved[2] <= main[0] || main[2] <= moved[0] || moved[3] <= main[1] || main[3] <= moved[1], "expected independent panes: Main={main:?}, Tells={moved:?}");
    let target = rect(Piece::Target);
    let pin = [target[2] - 6., target[1] + 5.];
    assert!(p.hud_press(pixel(wide, pin), wide) && p.hud_release());
    assert!(hudlayout::layout().to_text().contains("pin target\n"), "the displayed pin controls the target");
    world.frame(&mut p, wide);
    assert!(hudlayout::scale_grips(Piece::Target).is_empty(), "pinned target has no active resize control");
    let center = in_rect(target, 0.5, 0.5);
    assert!(p.hud_press(pixel(wide, center), wide));
    assert!(!p.hud_drag(pixel(wide, [center[0]+20., center[1]+10.]), wide));
    assert!(p.hud_release());
    world.frame(&mut p, wide);
    crate::texpack::write_png(&out.join("offline-pc-move-hud.png"), wide.0, wide.1, &world.pixels(&p, wide)).unwrap();
    let saved = hudlayout::layout();
    hudlayout::set_unlocked(false);
    hudlayout::testing_reset();
    crate::settings::set_ui_mode(false).unwrap();
    assert!(pieces.into_iter().all(|piece| hudlayout::piece_scale_percent(piece) == 100), "Controller uses its own native HUD sizes");
    crate::settings::set_ui_mode(true).unwrap();
    assert!(hudlayout::layout().to_text().contains("pin target\n"));
    assert_eq!(hudlayout::layout(), saved, "saved sizes, pins and placements survive the reload");
    for (size, original) in sizes.into_iter().zip(original) {
        world.frame(&mut p, size);
        world.frame(&mut p, size);
        check_hits(&mut world, &mut p, size, original);
        crate::texpack::write_png(&out.join(format!("offline-resized-hud-{}x{}.png", size.0, size.1)), size.0, size.1, &world.pixels(&p, size)).unwrap();
    }
    world.frame(&mut p, wide);
    world.frame(&mut p, wide);
    fade(&mut world, &mut p, wide, &out);
}

/// The mail icon (`mailicon`) on both interfaces, a touch screen's pad over
/// it, a tall chat box and Move HUD: up at the right, clear of the pieces in
/// play and of the pad, and gone with no mail.
#[test]
#[ignore = "manual real-disc offline GPU, the mail icon"]
fn offline_mail_icon() {
    use crate::settings;
    let (lib, source, out) = offline_assets();
    settings::testing::reset(false);
    hudlayout::testing_reset();
    let mut p = fixture_play();
    p.session.conn = None;
    let mut world = World::new(lib, &source, &mut p);
    let mut pad = crate::touch::TouchPad::new(true);
    let overlaps = |a: Rect, b: Rect| a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1];
    for (name, pc, touch, size) in [
        ("mail-controller", false, false, (960, 540)),
        ("mail-pc", true, false, (960, 540)),
        ("mail-controller-4x3", false, false, (640, 480)),
        ("mail-pc-4x3", true, false, (640, 480)),
        ("mail-touch-landscape", false, true, (844, 390)),
        ("mail-touch-portrait", false, true, (390, 844)),
        ("mail-tall-chat", false, false, (960, 540)),
    ] {
        settings::set_ui_mode(pc).unwrap();
        hudlayout::testing_reset();
        if name == "mail-tall-chat" {
            settings::set_client(settings::ClientOptions { chat_rows: 12, ..settings::client() });
        }
        pad.shown = touch;
        let mut draw = |p: &mut Play| {
            for _ in 0..4 {
                world.frame(p, size);
                p.draw_touch(world.renderer.ui.as_mut().unwrap(), &world.device, &world.queue, &mut pad, size);
            }
            world.pixels(p, size)
        };
        p.mail_status(&[1, 0, 0, 0, 0]);
        draw(&mut p);
        assert_eq!(hudlayout::drawn(Piece::Mail), None, "{name}: no mail, no icon");
        p.mail_status(&[1, 1, 0, 0, 0]);
        let image = draw(&mut p);
        crate::texpack::write_png(&out.join(format!("{name}.png")), size.0, size.1, &image).unwrap();
        let icon = rect(Piece::Mail);
        let screen = Beyond::of(size).screen();
        assert!(icon[0] >= screen[0] && icon[1] >= screen[1] && icon[2] <= screen[2] && icon[3] <= screen[3], "{name}: on the screen, {icon:?}");
        assert!(icon[0] > (screen[0] + screen[2]) * 0.5, "{name}: at the right, {icon:?}");
        assert!(icon[1] > (screen[1] + screen[3]) * 0.5, "{name}: low, {icon:?}");
        for (piece, r) in hudlayout::drawn_all() {
            let transient = piece.clicks_through() || matches!(piece, Piece::MapTooltip | Piece::SpellTooltip | Piece::TargetInfo | Piece::RaidPrompts | Piece::Focus);
            assert!(transient || !overlaps(icon, r), "{name}: {piece:?} {r:?} under {icon:?}");
        }
        for r in crate::touch::covered() {
            assert!(!overlaps(icon, r), "{name}: the pad {r:?} over {icon:?}");
        }
        assert_eq!(crate::touch::covered().is_empty(), !touch, "{name}");
        eprintln!("{name}: icon {icon:?} on screen {screen:?}, pieces {:?}", hudlayout::drawn_all());
    }
    // Move HUD shows it with no mail, to be placed; a drag keeps it there
    settings::set_ui_mode(true).unwrap();
    hudlayout::testing_reset();
    p.mail_status(&[1, 0, 0, 0, 0]);
    let size = (960, 540);
    hudlayout::set_unlocked(true);
    for _ in 0..4 { world.frame(&mut p, size); }
    let at = rect(Piece::Mail);
    crate::texpack::write_png(&out.join("mail-move-hud.png"), size.0, size.1, &world.pixels(&mut p, size)).unwrap();
    let from = in_rect(at, 0.5, 0.5);
    assert!(p.hud_press(pixel(size, from), size), "its middle is its own, not its Pin's");
    assert_eq!(hudlayout::dragged(), Some(Piece::Mail));
    assert!(p.hud_drag(pixel(size, [from[0] - 150.0, from[1] - 100.0]), size));
    assert!(p.hud_release());
    for _ in 0..4 { world.frame(&mut p, size); }
    let moved = rect(Piece::Mail);
    assert!((moved[0] - (at[0] - 150.0)).abs() <= 1.0 && (moved[1] - (at[1] - 100.0)).abs() <= 1.0, "{at:?} -> {moved:?}");
    hudlayout::set_unlocked(false);
    p.mail_status(&[1, 1, 0, 0, 0]);
    for _ in 0..4 { world.frame(&mut p, size); }
    assert_eq!(rect(Piece::Mail), moved, "placed, it stays there with mail");
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
}

/// The chess window: a table free, a player waiting, a game with a piece picked up, a
/// pawn's promotion, a draw offered, a game over and the leaderboard, in both interfaces.
#[test]
#[ignore = "manual real-disc offline GPU, the chess window"]
fn offline_chess() {
    use crate::chess::tests::{bytes, FIRST};
    use crate::pointer::key::{CIRCLE, CROSS, UP};
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
    let mut p = fixture_play();
    p.session.conn = None;
    let mut world = World::new(lib, &source, &mut p);
    // a table as the server writes one (`protocol/opcodes_chess.go`)
    let table = |phase: u8, you: u8, flags: u8, bet: u32, board: &[(usize, u8)], last: [u8; 2], made: u16, moves: &str, draw: u8, result: &str, legal: &[[u8; 3]]| {
        let mut b = vec![1, 1, flags];
        let text = |b: &mut Vec<u8>, s: &str| {
            b.extend((s.len() as u32).to_le_bytes());
            b.extend(s.as_bytes());
        };
        text(&mut b, "Chess Table One");
        b.extend([phase, you]);
        for n in [100_000, bet, 7] {
            b.extend(n.to_le_bytes());
        }
        for (name, rating, moved, ms) in [("Shadowmender", 1412u16, if phase == 3 { 18i16 } else { 0 }, 431_000u32), ("Bramblefoot", 1388, if phase == 3 { -18 } else { 0 }, 52_000)] {
            text(&mut b, name);
            b.extend(rating.to_le_bytes());
            b.extend(moved.to_le_bytes());
            b.extend(ms.to_le_bytes());
        }
        b.extend([(made % 2) as u8, draw]);
        let first = &bytes(FIRST)[68..];
        let mut squares: [u8; 64] = first[..64].try_into().unwrap();
        for (sq, q) in board {
            squares[*sq] = *q;
        }
        b.extend(squares);
        b.extend(last);
        b.extend(made.to_le_bytes());
        text(&mut b, moves);
        text(&mut b, result);
        b.push(legal.len() as u8);
        b.extend(legal.iter().flatten());
        b
    };
    let game = [(12, 0), (28, 1), (52, 0), (36, 7), (6, 0), (21, 2), (57, 0), (42, 8), (5, 0), (26, 3)];
    let knight = [[21u8, 36, 0], [21, 38, 0], [21, 27, 0], [21, 23, 0], [21, 6, 0]];
    let moves = "e4 e5 Nf3 Nc6 Bc4 Bc5 b4 Bxb4 c3 Ba5 d4 exd4";
    for (pc, size) in [(false, (960, 720)), (true, (1280, 720)), (false, (640, 480))] {
        crate::settings::set_ui_mode(pc).unwrap();
        hudlayout::testing_reset();
        p.mode = 0;
        let tag = format!("chess-{}-{}", if pc { "pc" } else { "pad" }, size.0);
        let mut shot = |p: &mut Play, name: &str| {
            for _ in 0..4 { world.frame(p, size); }
            crate::texpack::write_png(&out.join(format!("{tag}-{name}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
        };
        p.chess_data(&table(0, 0, 3, 0, &[], [255; 2], 0, "", 0, "", &[]));
        shot(&mut p, "free");
        assert!(p.chess_owns(), "{tag}: opened");
        p.chess_data(&table(1, 0, 2, 25_000, &[], [255; 2], 0, "", 0, "", &[]));
        shot(&mut p, "offer");
        p.chess_data(&table(1, 3, 2, 25_000, &[], [255; 2], 0, "", 0, "", &[]));
        shot(&mut p, "waiting");
        p.chess_data(&table(2, 1, 2, 25_000, &game, [61, 34], 6, moves, 0, "", &knight));
        for k in [UP, UP] { p.chess_key(k, true); }
        shot(&mut p, "game");
        let at = p.chess.wnd.square_at(21);
        for k in p.chess_point(at) { p.chess_key(k, true); }
        shot(&mut p, "picked");
        p.chess_data(&table(2, 2, 6, 25_000, &game, [5, 26], 7, moves, 1, "", &[]));
        shot(&mut p, "black-draw-offered");
        p.chess_data(&table(2, 1, 2, 0, &[(52, 1), (60, 0)], [255; 2], 40, moves, 0, "", &[[52, 60, 5], [52, 60, 4], [52, 60, 3], [52, 60, 2]]));
        for sq in [52, 60] {
            let at = p.chess.wnd.square_at(sq);
            for k in p.chess_point(at) { p.chess_key(k, true); }
            shot(&mut p, "promotion");
        }
        p.chess_data(&table(3, 1, 2, 25_000, &game, [5, 26], 7, moves, 0, "Checkmate. Shadowmender wins 50,000 tunar.", &[]));
        shot(&mut p, "over");
        p.chess_key(CIRCLE, true);
        let mut b = vec![1u8, 2, 5, 14];
        for i in 0..14u16 {
            let name = ["Shadowmender", "Bramblefoot", "Yulia", "Xandar"][i as usize % 4];
            b.extend((name.len() as u32).to_le_bytes());
            b.extend(name.as_bytes());
            for n in [1500 - 17 * i, 20 - i, 3 + i, i % 4] { b.extend(n.to_le_bytes()); }
        }
        for n in [3u16, 1466, 18, 5, 2] { b.extend(n.to_le_bytes()); }
        p.chess_data(&b);
        shot(&mut p, "leaders");
        p.chess_key(CROSS, true);
        p.mode = 0;
    }
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
}

/// The group finder's icon at the minimap's corner and its window, both pages, the
/// seat picker, in both interfaces; a click on the icon opens the window and one
/// beside it the map.
#[test]
#[ignore = "manual real-disc offline GPU, the group finder"]
fn offline_group_finder() {
    use crate::groupfinder::{Asker, Listing, Mate, Standing, tests::{group, list, looker, players, standing}};
    use crate::pointer::key::{CIRCLE, CROSS, TRIANGLE};
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
    let mut p = fixture_play();
    p.session.conn = None;
    p.session.group_finder = true;
    let mut world = World::new(lib, &source, &mut p);
    let healer = 0b11_1000_0000;
    let mut groups = vec![
        group(1, "Kardinal", (1, 60), "Lower Guk, bring a light. Two hours or so"),
        group(2, "Bramblefoot", (15, 27), "Need a bard!"),
        group(3, "Yulia", (38, 52), ""),
        group(4, "Ponce", (45, 60), "Class quest help, then XP till late tonight ok"),
        group(5, "Xandar", (50, 60), "2 healers and a tank for Permafrost"),
        group(6, "Shadowmender", (52, 60), "All damage welcome"),
        group(7, "Last", (5, 12), "Scrolled off"),
    ];
    groups[1].at_once = true;
    groups[3].asked = true;
    groups[5].fits = false;
    let mine = Standing {
        listed: Some(Listing { at_once: false, min: 45, max: 60, seats: [healer, 1 << 11 | 1 << 12, (1 << 15) - 1], note: "Lower Guk, bring a light. Two hours or so".into() }),
        may: true,
        mates: vec![Mate { name: "Bramblefoot".into(), class: 9, level: 50, seat: 0 }],
        asking: vec![Asker { id: 1, name: "Yulia".into(), class: 12, level: 49 }, Asker { id: 2, name: "Xandar".into(), class: 3, level: 55 }],
        looking: None,
    };
    let mut looking: Vec<_> = [("Yulia", 12, 36), ("Xandar", 3, 33), ("Shadowmender", 8, 38), ("Ponce", 14, 30), ("Kardinal", 0, 41), ("Last", 6, 50)].iter().enumerate().map(|(i, l)| looker(i as u32, l.0, l.1, l.2)).collect();
    looking[0].auto = true;
    looking[2].auto = true;
    looking[1].invited = true;
    for (pc, size) in [(false, (960, 720)), (true, (960, 540)), (false, (640, 480))] {
        crate::settings::set_ui_mode(pc).unwrap();
        hudlayout::testing_reset();
        p.mode = 0;
        let tag = format!("finder-{}-{}", if pc { "pc" } else { "pad" }, size.0);
        let mut shot = |p: &mut Play, name: &str| {
            for _ in 0..6 { world.frame(p, size); }
            crate::texpack::write_png(&out.join(format!("{tag}-{name}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
        };
        p.group_finder_data(&standing(&Standing { may: true, ..Default::default() }));
        shot(&mut p, "icon");
        p.group_finder_data(&standing(&mine));
        shot(&mut p, "icon-asked");
        let hud = &p.hud.as_ref().unwrap().2;
        let map = rect(Piece::Minimap);
        assert_eq!(hud.pick([(map[0] + map[2]) / 2., (map[1] + map[3]) / 2.]), Some(crate::hud::Pick::Minimap));
        let corner = (0..60).flat_map(|y| (0..60).map(move |x| [map[0] - 20. + x as f32, map[3] - 40. + y as f32])).filter(|&q| hud.pick(q) == Some(crate::hud::Pick::GroupFinder)).count();
        assert!(corner > 200, "{tag}: the icon can be clicked, {corner}");
        crate::settings::set_client(crate::settings::ClientOptions { minimap_scroll: false, ..crate::settings::client() });
        shot(&mut p, "icon-plain-frame");
        crate::settings::set_client(crate::settings::ClientOptions { minimap_scroll: true, finder_button: false, ..crate::settings::client() });
        shot(&mut p, "icon-hidden");
        let hud = &p.hud.as_ref().unwrap().2;
        let map = rect(Piece::Minimap);
        assert!((0..60).flat_map(|y| (0..60).map(move |x| [map[0] - 20. + x as f32, map[3] - 40. + y as f32])).all(|q| hud.pick(q) != Some(crate::hud::Pick::GroupFinder)), "{tag}: hidden, no click");
        crate::settings::set_client(crate::settings::ClientOptions { finder_button: true, ..crate::settings::client() });
        p.open_group_finder();
        shot(&mut p, "asking");
        p.group_finder_data(&standing(&Standing { asking: Vec::new(), ..mine.clone() }));
        shot(&mut p, "waiting");
        p.group_finder_data(&standing(&mine));
        p.group_finder_key(CIRCLE, true);
        p.group_finder_data(&standing(&Standing { may: true, ..Default::default() }));
        p.group_finder_data(&list(3, &groups));
        p.group_finder_data(&players(3, &looking));
        shot(&mut p, "list");
        p.group_finder_key(crate::pointer::key::LEFT, true);
        p.group_finder_key(crate::pointer::key::LEFT, false);
        shot(&mut p, "high-first");
        p.group_finder_key(crate::pointer::key::RIGHT, true);
        p.group_finder_key(crate::pointer::key::RIGHT, false);
        p.group_finder_data(&list(3, &[]));
        shot(&mut p, "empty");
        p.group_finder_data(&standing(&Standing { may: true, looking: Some(true), ..Default::default() }));
        shot(&mut p, "looking");
        p.group_finder_data(&standing(&Standing { may: true, ..Default::default() }));
        p.group_finder_key(CIRCLE, true);
        shot(&mut p, "players");
        let full: Vec<_> = ["Bramblefoot", "Yulia", "Xandar"].iter().map(|n| Mate { name: n.to_string(), class: 9, level: 34, seat: 0 }).collect();
        p.group_finder_data(&standing(&Standing { mates: full, ..Default::default() }));
        shot(&mut p, "players-full");
        p.group_finder_key(CIRCLE, true);
        p.group_finder_key(CIRCLE, true);
        p.group_finder_data(&list(3, &groups));
        shot(&mut p, "list-grouped");
        p.group_finder_data(&standing(&Standing { may: true, ..Default::default() }));
        p.group_finder_key(CIRCLE, true);
        p.group_finder_key(CIRCLE, true);
        shot(&mut p, "mine");
        p.group_finder_key(CROSS, true);
        shot(&mut p, "pick");
        for k in [crate::pointer::key::DOWN, CROSS] {
            p.group_finder_key(k, true);
            p.group_finder_key(k, false);
        }
        shot(&mut p, "classes");
        p.group_finder_key(TRIANGLE, true);
        p.group_finder_key(TRIANGLE, true);
        shot(&mut p, "closed");
        assert_eq!(p.mode, 0);
        // the welcome's cards, and the finder after them
        p.greet_group_finder();
        for card in ["welcome-1", "welcome-2", "welcome-3", "welcome-after"] {
            shot(&mut p, card);
            p.group_finder_key(CROSS, true);
        }
        p.mode = 0;
        shot(&mut p, "welcome-gone");
    }
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
}

/// The new player's tutorial, every card in each interface and by each kind of control.
#[test]
#[ignore = "manual real-disc offline GPU, the tutorial's cards"]
fn offline_tutorial() {
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
    let mut p = fixture_play();
    p.session.conn = None;
    p.session.group_finder = true;
    let mut world = World::new(lib, &source, &mut p);
    for (tag, pc, size, keyboard, touched) in [("pc", true, (1280, 720), true, false), ("pad", false, (1280, 720), false, false), ("pad43", false, (640, 480), false, false), ("touch", false, (1280, 590), false, true)] {
        crate::settings::set_ui_mode(pc).unwrap();
        hudlayout::testing_reset();
        p.mode = 0;
        p.tutorial.boon = Some("4x experience for 4 hours".into());
        p.tutorial_command("all");
        let mut n = 0;
        while p.tutorial.touring() {
            n += 1;
            assert!(n <= crate::tutorial::TOUR.len(), "{tag}: the tour does not end");
            (p.keyboard, p.touched) = (keyboard, touched);
            for _ in 0..4 { world.frame(&mut p, size); }
            crate::texpack::write_png(&out.join(format!("tut-{tag}-{n}.png")), size.0, size.1, &world.pixels(&mut p, size)).unwrap();
            assert!(p.tutorial_press(p.tutorial.hit(true)), "{tag} {n}");
        }
        assert_eq!(n, crate::tutorial::TOUR.len(), "{tag}");
        // a new character's own: who has its first quest, and the way there
        p.dump.player.level = 1;
        p.session.quest_marks_offer = true;
        p.session.quest_marks = vec![net::session::QuestMark { kind: 1, world: p.player.world as u8, x: p.last_pos[0] + 60.0, z: p.last_pos[2] + 30.0, npc: "Commander Nothard".into(),
            quests: vec![net::session::MarkQuest { name: "The Militia Bracer".into(), levels: (1, 60), ..Default::default() }] }];
        p.tutorial.begin();
        for _ in 0..4 { world.frame(&mut p, size); }
        crate::texpack::write_png(&out.join(format!("tut-{tag}-walk.png")), size.0, size.1, &world.pixels(&mut p, size)).unwrap();
        p.last_pos[0] += 10.0;
        for _ in 0..90 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            world.frame(&mut p, size);
        }
        crate::texpack::write_png(&out.join(format!("tut-{tag}-quest.png")), size.0, size.1, &world.pixels(&mut p, size)).unwrap();
        assert_eq!(p.tutorial.topic(), Some(crate::tutorial::Topic::Quest), "{tag}");
        p.dump.player.level = 35;
        // hidden, the bar says it still
        assert!(p.tutorial_press(p.tutorial.hit(true)));
        for _ in 0..4 { world.frame(&mut p, size); }
        crate::texpack::write_png(&out.join(format!("tut-{tag}-small.png")), size.0, size.1, &world.pixels(&mut p, size)).unwrap();
        p.tutorial_command("off");
    }
    // creation's last page with its Tutorial row: on, skipped, [OG]'s row, and alone
    use crate::{pointer::key, pregame::client::create};
    let form = net::session::NewChar { name: "Newcomer".into(), race: 0, city: 1, class: 0, ..create::blank_form() };
    let size = (960, 720);
    for (tag, offered, keys) in [("on", true, vec![]), ("off", true, vec![key::RIGHT]), ("og", true, vec![key::UP]), ("alone", false, vec![])] {
        create::set_hardcore_offered(offered);
        create::set_og_offered(offered);
        world.frame(&mut p, size);
        let ui = world.renderer.ui.as_mut().unwrap();
        ui.begin(size);
        let (vui, assets) = p.ui_parts().unwrap();
        create::tests_review(vui, &mut assets.raster(ui), &form, &keys);
        ui.end();
        crate::texpack::write_png(&out.join(format!("tut-review-{tag}.png")), size.0, size.1, &world.pixels(&p, size)).unwrap();
    }
    create::set_hardcore_offered(false);
    create::set_og_offered(false);
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
}
