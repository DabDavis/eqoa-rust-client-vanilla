//! The map's overlay slot (`Map::overlay`): a layer is told once for each
//! picture the map draws, the minimap's and the world map's, with a `project`
//! that puts a world point where the map puts it; with none, the map's quads
//! are what they were.

use super::testing::{FREEPORT, up};
use super::*;
use crate::hooks::MapOverlay;
use std::cell::RefCell;
use std::rc::Rc;

/// One call: the world, whether it was the minimap, the rectangle, and where
/// `project` put the player's place and a place a thousand east and south of it.
#[derive(Clone, Debug, PartialEq)]
struct Call {
    world: i32,
    mini: bool,
    bounds: [f32; 4],
    player: [f32; 2],
    east: [f32; 2],
    south: [f32; 2],
}

#[derive(Default)]
struct Recorder {
    calls: Rc<RefCell<Vec<Call>>>,
    /// a quad of its own on the picture
    draws: bool,
}

impl MapOverlay for Recorder {
    fn draw(&self, ui: &mut Ui, white: usize, world: i32, project: &dyn Fn([f32; 2]) -> [f32; 2], bounds: [f32; 4], mini: bool) {
        let [x, z] = FREEPORT;
        self.calls.borrow_mut().push(Call { world, mini, bounds, player: project([x, z]), east: project([x + 1000.0, z]), south: project([x, z + 1000.0]) });
        if self.draws {
            let p = project([x, z]);
            ui.push(Quad { tex: white, blend: 3, pos: [[p[0] - 1.0, p[1] - 1.0], [p[0] + 1.0, p[1] - 1.0], [p[0] + 1.0, p[1] + 1.0], [p[0] - 1.0, p[1] + 1.0]], uv: [[0.5, 0.5]; 4], color: [1.0, 0.0, 1.0, 1.0], clip: None });
        }
    }
}

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).ok()
}

/// One frame of the minimap (`mini`) or of the world map, the quads it composed.
fn frame(device: &wgpu::Device, queue: &wgpu::Queue, mini: bool, overlay: Option<Recorder>) -> Vec<([[f32; 2]; 4], [f32; 4])> {
    let size = (1024, 768);
    let mut map = up(size);
    map.open = !mini;
    map.overlay = overlay.map(|o| Box::new(o) as Box<dyn MapOverlay>);
    let lib = esf::Library::new();
    let vui = crate::pointer::testing::vui();
    let cx = Context {
        lib: &lib,
        device,
        queue,
        format: wgpu::TextureFormat::Rgba8Unorm,
        size,
        dt: 0.0,
        player: Some(([FREEPORT[0], 0.0, FREEPORT[1]], 0.0)),
        world: 0,
        origin: [0.0; 2],
        group: Vec::new(),
        in_group: false,
        target: None,
        sticks: [0.0; 4],
        keyboard: true,
        words: None,
        vui: Some(&vui),
        quest_marks: None,
        quest_filters: false,
    };
    map.layers(&cx);
    if mini {
        map.mini_frame(&cx, &mini::MiniView::default());
    } else {
        map.compose(&cx);
    }
    map.layers.as_ref().expect("layers").ui.quads.iter().map(|q| (q.pos, q.color)).collect()
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1.0 && (a[1] - b[1]).abs() < 1.0
}

/// The overlay is called once for each picture, with the world's index, the
/// kind of map, a rectangle and a `project` that agrees with the map: the
/// player's place is where the map has the player (the minimap's middle), east
/// is to the right, z grows down the north-up minimap and a step south is straight down
/// (the frame's units are not square, so lengths are not compared). With no overlay the quads are the same but for the
/// overlay's own.
#[test]
fn an_overlay_is_told_once_for_each_picture_with_the_maps_own_projection() {
    let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let Some((device, queue)) = device() else {
        eprintln!("SKIP an_overlay_is_told_once_for_each_picture_with_the_maps_own_projection: no graphics adapter");
        return;
    };
    for mini in [true, false] {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let with = frame(&device, &queue, mini, Some(Recorder { calls: calls.clone(), draws: false }));
        let none = frame(&device, &queue, mini, None);
        let calls = calls.borrow();
        assert_eq!(calls.len(), 1, "once for the {} picture", if mini { "minimap's" } else { "world map's" });
        let c = &calls[0];
        assert_eq!((c.world, c.mini), (0, mini));
        let [l, t, r, b] = c.bounds;
        assert!(l < r && t < b, "a rectangle: {:?}", c.bounds);
        assert!(c.player[0] >= l && c.player[0] <= r && c.player[1] >= t && c.player[1] <= b, "the player is on the picture: {c:?}");
        if mini {
            assert!(near(c.player, [(l + r) / 2.0, (t + b) / 2.0]), "the minimap has the player in the middle: {c:?}");
            assert!(c.south[1] > c.player[1], "z grows downward on the north-up minimap: {c:?}");
        }
        assert!(c.east[0] > c.player[0] && (c.east[1] - c.player[1]).abs() < 0.01, "east is to the right: {c:?}");
        assert!((c.south[0] - c.player[0]).abs() < 0.01 && (c.south[1] - c.player[1]).abs() > 1.0, "south is straight down: {c:?}");
        // with none: what the overlay did not draw is the same
        assert_eq!(with, none, "an overlay that draws nothing leaves the quads as they were");
    }

    // an overlay that draws one quad adds one (and no overlay draws none)
    for mini in [true, false] {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let with = frame(&device, &queue, mini, Some(Recorder { calls, draws: true }));
        let none = frame(&device, &queue, mini, None);
        assert_eq!(with.len(), none.len() + 1, "its one quad is among the map's");
        assert!(with.iter().any(|(_, color)| *color == [1.0, 0.0, 1.0, 1.0]));
        assert!(!none.iter().any(|(_, color)| *color == [1.0, 0.0, 1.0, 1.0]));
    }
}
