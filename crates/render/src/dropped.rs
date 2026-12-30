//! Buffers of models and groups let go, destroyed a frame later.
//!
//! wgpu's WebGPU backend destroys nothing on a drop: a dropped buffer waits
//! for the browser's garbage collector, which does not see the graphics
//! memory it holds. The models of creatures gone and rebuilt and the zones
//! let go piled up for hours until the browser ran out of graphics memory
//! (Firefox's "out of graphics memory" and Chrome's "MakeResident has failed
//! due to excessive video memory usage" crash reports of 2026-12, hours in,
//! as zones loaded). On a page drawing with WebGPU (`enable`) they are kept
//! here as they are dropped and destroyed at the frame after the next
//! (`sweep`), when the frames that drew them are long submitted. Elsewhere
//! wgpu frees what nothing holds by itself.

use std::cell::{Cell, RefCell};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    /// Dropped since the last sweep, and in the frame before it.
    static KEPT: RefCell<(Vec<wgpu::Buffer>, Vec<wgpu::Buffer>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

/// Whether the buffers of models and groups dropped on this thread are
/// destroyed (a page's WebGPU). Only where `sweep` is called every frame.
pub fn enable(on: bool) {
    ON.with(|c| c.set(on));
}

/// A model's or a group's buffers, as it is dropped.
pub(crate) fn keep<'a>(buffers: impl IntoIterator<Item = &'a wgpu::Buffer>) {
    if ON.try_with(Cell::get).unwrap_or(false) {
        let _ = KEPT.try_with(|k| k.borrow_mut().0.extend(buffers.into_iter().cloned()));
    }
}

/// At the start of a frame, before any of it is encoded: the buffers dropped
/// before the last sweep destroyed. How many.
pub fn sweep() -> usize {
    KEPT.try_with(|k| {
        let (new, old) = &mut *k.borrow_mut();
        let n = old.len();
        for b in old.drain(..) {
            b.destroy();
        }
        std::mem::swap(new, old);
        n
    })
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use crate::{Renderer, dropped};

    fn model() -> esf::Model {
        let layer = esf::Layer { flags: 0, texture: 7, wrap: 0, blend: 0, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
        esf::Model {
            pos: vec![[-3.0, -3.0, 0.5], [3.0, -3.0, 0.5], [0.0, 3.0, 0.5]],
            uv: vec![[0.5, 0.5]; 3],
            normal: vec![[0.0, 0.0, 1.0]; 3],
            color: vec![[0.0, 0.0, 0.0, 1.0]; 3],
            batches: vec![esf::Batch { material: 0, layers: vec![layer], indices: vec![0, 1, 2], lod: None }],
            ..Default::default()
        }
    }

    /// A model or a group dropped on a thread that keeps them (a page's
    /// WebGPU) is destroyed at the second sweep after, not before: a buffer
    /// of it held on to is refused a write only then. The control: a thread
    /// that does not (everywhere else) destroys nothing. Needs a graphics
    /// adapter (any backend); without one it says so and passes.
    #[test]
    fn a_dropped_models_buffers_are_destroyed_a_frame_later() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut r = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
        let none = |_: i32| None::<esf::Image>;
        let written = |b: &wgpu::Buffer| {
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            queue.write_buffer(b, 0, &[0; 16]);
            queue.submit([]);
            pollster::block_on(scope.pop()).is_none()
        };
        for on in [false, true] {
            dropped::enable(on);
            let m = r.upload(&device, &queue, &model(), &[crate::IDENTITY], &none);
            let g = r.upload_group(&device, &queue, &[crate::GroupPart { model: &model(), instances: &[crate::IDENTITY], statics: &[[0.0, 0.0, 0.0, 1.0]], moves: false, baked: false }], &none);
            // ones a write may go to (a copy destination)
            let held = [m.instances.clone(), m.batches[0].2[0].uniform.clone(), g.statics.clone()];
            drop((m, g));
            assert!(held.iter().all(written), "a frame yet to be submitted may still draw them");
            assert_eq!(dropped::sweep(), 0, "enabled {on}: nothing dropped before the frame before");
            assert!(held.iter().all(written), "nor at the first sweep");
            let n = dropped::sweep();
            if on {
                // the model's vertices, palette, instances, statics, indices
                // and layer uniform; the group's four
                assert_eq!(n, 10);
                assert!(!held.iter().any(written), "destroyed at the second");
            } else {
                assert_eq!(n, 0);
                assert!(held.iter().all(written), "the control: kept by no one, left to wgpu");
            }
        }
        dropped::enable(false);
    }
}
