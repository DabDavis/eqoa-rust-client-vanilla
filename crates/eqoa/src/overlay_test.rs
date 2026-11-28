//! The overlay slot (`App::overlay`): a layer made on one graphics device
//! draws on the next after a loss, and the viewer's calls into it stand where
//! the game needs them. A test reads `viewer.rs` for the lines no behaviour
//! test reaches without a window.

use crate::hooks::{Overlay, OverlayFrame};
use render::wgpu;

/// A layer with one resource of its own, made on the device it first draws
/// on and made again only when told the device was (`device_remade`). Each
/// frame it writes a mark into that resource and copies it out.
#[derive(Default)]
struct Marker {
    mark: Option<wgpu::Buffer>,
    out: Option<wgpu::Buffer>,
}

impl Marker {
    fn buffers(&mut self, device: &wgpu::Device) -> (&wgpu::Buffer, &wgpu::Buffer) {
        let mark = self.mark.get_or_insert_with(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mark"),
                size: 4,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        });
        let out = self.out.get_or_insert_with(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("out"),
                size: 4,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        (mark, out)
    }
}

impl Overlay for Marker {
    fn frame(&mut self, f: OverlayFrame<'_>) -> Option<wgpu::CommandBuffer> {
        let (device, queue) = (f.device, f.queue);
        let (mark, out) = self.buffers(device);
        queue.write_buffer(mark, 0, &[0xAB; 4]);
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(mark, 0, out, 0, 4);
        Some(enc.finish())
    }

    fn device_remade(&mut self) {
        self.mark = None;
        self.out = None;
    }
}

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
    pollster::block_on(adapter.request_device(&Default::default())).ok()
}

/// One frame of the layer on this device, submitted, and what it copied out.
fn draw(layer: &mut Marker, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let depth = render::depth_view(device, 1, 1);
    let buffer = layer.frame(OverlayFrame {
        window: None,
        device,
        queue,
        format: wgpu::TextureFormat::Rgba8Unorm,
        size: (1, 1),
        target: &view,
        depth: &depth,
        ui: None,
        view_proj: None,
        play: None,
        walker: None,
        server: None,
    });
    queue.submit(buffer);
    let out = layer.out.as_ref().expect("the layer drew");
    let (tx, rx) = std::sync::mpsc::channel();
    out.slice(..).map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    let bytes = out.slice(..).get_mapped_range().unwrap().to_vec();
    out.unmap();
    bytes
}

/// A graphics device lost and made again: the layer is told, makes its
/// resources again, and its mark is on the new device's picture as it was on
/// the old's.
#[test]
fn a_layer_outlives_the_device() {
    let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let (Some((a, qa)), Some((b, qb))) = (device(), device()) else {
        eprintln!("SKIP a_layer_outlives_the_device: no graphics adapter");
        return;
    };
    let mut layer = Marker::default();
    assert_eq!(draw(&mut layer, &a, &qa), [0xAB; 4], "on the first device");
    layer.device_remade();
    assert_eq!(draw(&mut layer, &b, &qb), [0xAB; 4], "on the device that replaced it");

    // negative control: not told, the layer draws with a resource of the old
    // device and the new one refuses it
    let mut stale = Marker::default();
    assert_eq!(draw(&mut stale, &a, &qa), [0xAB; 4]);
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        draw(&mut stale, &b, &qb);
    }));
    assert!(refused.is_err(), "a layer not told of the new device was drawn with the old one's resource");
}

/// The text of `body`'s function in `viewer.rs`, from its signature to the
/// next function of the same level.
fn function<'a>(source: &'a str, signature: &str) -> &'a str {
    let at = source.find(signature).unwrap_or_else(|| panic!("viewer.rs has no `{signature}`"));
    let rest = &source[at + signature.len()..];
    let end = rest.find("\n    fn ").into_iter().chain(rest.find("\n    pub fn ")).min().unwrap_or(rest.len());
    &source[at..at + signature.len() + end]
}

/// Each call into the overlay stands in its function, and in order where the
/// order is the point: the layer recorded before the HUD is made, submitted
/// after the scene's final resolve.
#[test]
fn the_call_lines_stand_where_the_game_is() {
    let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/viewer.rs")).unwrap();
    let has = |signature: &str, line: &str| {
        assert!(function(&source, signature).contains(line), "`{signature}` lacks `{line}`");
    };
    assert!(
        source.contains("overlay: Option<Box<dyn crate::hooks::Overlay>>,"),
        "App holds the layer"
    );
    has("fn reattach(", "if let Some(o) = &mut self.overlay { o.device_remade(); }");
    {
        // the layer is told once the new device is in `self.gfx`
        let recover = function(&source, "fn reattach(");
        let put = recover.find("self.gfx = Some(g);").expect("reattach puts the new graphics in place");
        let told = recover.find("o.device_remade()").expect("reattach tells the layer");
        assert!(put < told, "reattach tells the layer before the new device is in place");
    }
    has("fn exiting(", "self.overlay = None;");
    has("fn device_event(", "o.holds_mouse()");
    has("fn window_event(", "if self.overlay_event(&event) { return; }");
    has("fn overlay_event(", "o.event(&g.window, event, self.play.as_mut())");

    // before the world: the layer's buffer goes in with the scene's, after it
    let pregame = function(&source, "fn host_frame(");
    let resolve = pregame.find("g.renderer.scale.resolve(").expect("the pregame resolves the scene");
    let record = pregame.find("let over = self.overlay.as_mut()").expect("the pregame records the layer");
    let submit = pregame.find(".chain(over)").expect("the pregame submits the layer");
    assert!(resolve < record && record < submit, "the pregame's layer is recorded after the scene's resolve and submitted with it");

    // in the world: recorded before the HUD is made, submitted after the final resolve
    let redraw = &source[source.rfind("self.last_view = Some(view.view_proj);").unwrap()..];
    let record = redraw.find("let over = ").expect("the frame records the layer");
    let statement = &redraw[record..record + redraw[record..].find(';').unwrap()];
    assert!(statement.contains("o.frame("), "`let over` records the layer through `o.frame(`");
    let hud = redraw.find("p.hud(").expect("the frame makes the HUD");
    let resolve = redraw.find("g.renderer.scale.resolve(").expect("the frame resolves the scene");
    let submit = redraw.find(".chain(over)").expect("the frame submits the layer");
    assert!(record < hud, "the layer is recorded before the HUD is made");
    assert!(hud < resolve && resolve < submit, "the layer is submitted after the scene's final resolve");
}

/// With no layer (or no graphics yet) the event is not looked at: the guard is
/// the function's first line, ahead of the game's pointer rule.
#[test]
fn without_a_layer_the_event_is_not_looked_at() {
    let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/viewer.rs")).unwrap();
    let body = function(&source, "fn overlay_event(");
    let guard = body.find("if self.overlay.is_none() || self.gfx.is_none() { return false; }").expect("a guard for no layer");
    let shut = body.find("self.pointer_shut(").expect("the pointer rule");
    assert!(guard < shut, "the guard comes before the pointer rule");
}
