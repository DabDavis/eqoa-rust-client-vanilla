//! The mods' layer over the game's frame: what the viewer's overlay slot
//! (`hooks::Overlay`) holds in this build. It owns the mod runtime, offers it
//! each window event, records its drawing before the HUD and hands it back to
//! be submitted after the scene's final resolve.
use crate::modhost::Runtime;
use crate::hooks::{Overlay, OverlayFrame};
use crate::play::Play;
use render::wgpu;
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use winit::{
    event::{ElementState, WindowEvent},
    window::Window,
};

thread_local! {
    /// The live layer's runtime, for the scripted keys of a report run
    /// (`scripted_input`), which reach it without a window event.
    static LIVE: RefCell<Weak<RefCell<Runtime>>> = const { RefCell::new(Weak::new()) };
}

pub(crate) struct Layer {
    runtime: Rc<RefCell<Runtime>>,
}

impl Layer {
    pub(crate) fn from_env() -> Self {
        let runtime = Rc::new(RefCell::new(Runtime::from_env()));
        LIVE.with(|live| *live.borrow_mut() = Rc::downgrade(&runtime));
        Self { runtime }
    }
}

/// A key a report run scripted, offered to the live layer as a window's key
/// is; false when there is none.
pub(crate) fn scripted_key(
    id: usize,
    logical: &winit::keyboard::Key,
    text: Option<&str>,
    state: ElementState,
    plain_play: bool,
) -> bool {
    let live = LIVE.with(|live| live.borrow().upgrade());
    live.is_some_and(|rt| {
        rt.borrow_mut()
            .scripted_key(id, logical, text, state, plain_play)
    })
}

/// Whether a native game window (a mercenary's inventory or spells, the dye
/// picker) owns the keyboard: its keys go to the game, not to addons. Window
/// keys and scripted keys (`scripted_input::step`) both ask this.
pub(crate) fn native_owns_keys(play: Option<&Play>) -> bool {
    play.is_some_and(|p| p.typing.is_none() && (p.merc_win_owns() || p.dyepick_owns()))
}

impl Overlay for Layer {
    fn event(
        &mut self,
        window: &Window,
        event: &WindowEvent,
        mut play: Option<&mut Play>,
    ) -> bool {
        let native_key =
            matches!(event, WindowEvent::KeyboardInput { .. }) && native_owns_keys(play.as_deref());
        let release = match event {
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Released,
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Released,
            _ => false,
        };
        // A release still clears any ownership acquired before focus changed.
        if native_key && !release {
            return false;
        }
        let plain_play = crate::modhost::is_plain_play(play.as_deref_mut());
        if matches!(event, WindowEvent::KeyboardInput { .. }) {
            // where the Mods & Addons window would not be shown or usable, its key does nothing
            crate::modhost::controls::set_manager_blocked(
                play.as_deref_mut().is_none_or(|p| p.manager_key_blocked()),
            );
        }
        let consumed = self.runtime.borrow_mut().event(window, event, plain_play);
        consumed && !native_key
    }

    fn holds_mouse(&self) -> bool {
        self.runtime.borrow().captures_motion()
    }

    /// Run Lua before the native HUD consumes its drawing, but record the ImGui
    /// overlay separately: submission stays after the scene's final scale resolve.
    fn frame(&mut self, f: OverlayFrame<'_>) -> Option<wgpu::CommandBuffer> {
        let OverlayFrame {
            window,
            device,
            queue,
            format,
            size,
            target,
            depth,
            ui,
            view_proj,
            play,
            walker,
            server,
        } = f;
        let window = window?;
        // This frame's view for `eqoa.camera.project`, before the mods' Lua runs over the frame.
        if let Some(view_proj) = view_proj {
            crate::modhost::api::world_overlays::set_view(view_proj, size);
        }
        let probe = crate::modhost::probe::scope("mods: the world snapshot");
        let snapshot = play.map_or_else(Default::default, |p| p.host_snapshot(walker));
        drop(probe);
        crate::modhost::api::world_overlays::set_plates(
            play.map(|p| p.host_plate_points()).unwrap_or_default(),
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        self.runtime.borrow_mut().draw(
            window,
            device,
            queue,
            format,
            &mut encoder,
            target,
            snapshot,
            server,
        );
        // The full map is submitted after the stock HUD. Consume mod HUD commands
        // separately into this final overlay so they remain above the map too.
        if let Some(p) = play.filter(|p| p.map.open)
            && crate::modhost::ui::hud_layer::has_queued_commands()
            && let Some(ui) = ui
        {
            compose_map_addon_hud(p, ui, |ui| {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("mod HUD over map"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                ui.draw(device, &mut pass, size);
            });
        }
        Some(encoder.finish())
    }

    /// Device recovery drops every GPU object. Flush addon state before the
    /// replacement runtime lazily attaches to the new device and reloads it.
    fn device_remade(&mut self) {
        self.runtime.borrow_mut().renew();
    }
}

fn compose_map_addon_hud(
    p: &Play,
    ui: &mut render::ui::Ui,
    draw: impl FnOnce(&mut render::ui::Ui),
) {
    let quads = std::mem::take(&mut ui.quads);
    let shift = std::mem::replace(&mut ui.shift, [0.0; 2]);
    p.draw_map_addon_hud(ui);
    if !ui.quads.is_empty() {
        draw(ui);
    }
    ui.quads = quads;
    ui.shift = shift;
}
#[cfg(test)]
mod tests {
    #[test]
    fn map_overlay_consumes_real_mod_commands_and_restores_native_ui() {
        use crate::modhost::vm::host::Host;
        use crate::modhost::ui::hud_layer;
        use render::wgpu;
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, _) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut ui = render::ui::Ui::new(
            &device,
            wgpu::TextureFormat::Rgba8Unorm,
            render::DEPTH_FORMAT,
        );
        let mut p = crate::play::Play::ui_fixture();
        p.map.open = true;
        p.hud.as_mut().unwrap().1.white = Some(0);
        let h = Host::new().unwrap();
        h.snapshot.set(p.host_snapshot(None));
        h.execute("assert(eqoa.hud.panel{x=100,y=100,w=80,h=40})")
            .unwrap();
        assert!(hud_layer::has_queued_commands());
        ui.shift = [11., 22.];
        let mut drew = false;
        super::compose_map_addon_hud(&p, &mut ui, |ui| {
            drew = true;
            assert_eq!(ui.shift, [0., 0.]);
            assert!(!ui.quads.is_empty(), "real panel reached final map overlay");
            assert!(ui.quads.iter().any(|q| q.pos[0] == [102., 102.]));
        });
        assert!(drew);
        assert!(!hud_layer::has_queued_commands());
        assert!(ui.quads.is_empty());
        assert_eq!(ui.shift, [11., 22.]);
        p.map.open = false;
        h.execute("assert(eqoa.hud.panel{x=100,y=100,w=80,h=40})")
            .unwrap();
        let mut drew_closed = false;
        super::compose_map_addon_hud(&p, &mut ui, |_| drew_closed = true);
        assert!(
            !drew_closed,
            "no empty overlay pass when native composition is unavailable"
        );
        assert!(hud_layer::has_queued_commands());
        hud_layer::clear_addon(&h.addon_id());
    }
    use super::*;
    // The GPU test below checks submission behavior. This source-level contract
    // also guards the live call site: preparing after p.hud loses the current
    // frame's native mod primitives even if the submission itself is correct.
    #[test]
    fn live_redraw_prepares_mods_before_native_hud_and_submits_after_resolve() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/viewer.rs"),
        )
        .unwrap();
        let redraw = &source[source
            .rfind("self.last_view = Some(view.view_proj);")
            .unwrap()..];
        let prepare = redraw.find("let over = ").unwrap();
        let statement = &redraw[prepare..prepare + redraw[prepare..].find(';').unwrap()];
        assert!(statement.contains("o.frame("), "`let over` must record the layer through `o.frame(`");
        let hud = redraw.find("p.hud(").unwrap();
        let resolve = redraw.find("g.renderer.scale.resolve(").unwrap();
        let submit = redraw.find(".chain(over)").unwrap();
        assert!(
            prepare < hud && hud < resolve && resolve < submit,
            "Lua preparation must precede native HUD consumption; overlay submits after scene resolve"
        );
    }
    #[test]
    fn addon_overlay_recorded_first_is_submitted_after_the_scene() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let instance = wgpu::Instance::default();
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let record = |color| {
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(color),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            encoder
        };
        let pixels = || {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 256,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(256),
                        rows_per_image: Some(1),
                    },
                },
                texture.size(),
            );
            queue.submit([encoder.finish()]);
            let (tx, rx) = std::sync::mpsc::channel();
            buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            rx.recv().unwrap().unwrap();
            buffer.slice(..).get_mapped_range().unwrap()[..4].to_vec()
        };
        let overlay = record(wgpu::Color::BLUE).finish();
        let scene = record(wgpu::Color::RED);
        queue.submit(std::iter::once(scene.finish()).chain(Some(overlay)));
        assert_eq!(
            pixels(),
            [0, 0, 255, 255],
            "overlay must remain above the later-recorded scene"
        );
        // Negative control: recording order submitted directly loses the overlay.
        let overlay = record(wgpu::Color::BLUE).finish();
        let scene = record(wgpu::Color::RED).finish();
        queue.submit([overlay, scene]);
        assert_eq!(pixels(), [255, 0, 0, 255]);
    }
}
