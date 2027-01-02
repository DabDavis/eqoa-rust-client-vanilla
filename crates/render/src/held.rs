//! A frame's model writes held and sent together (`Renderer::hold_writes`,
//! `Renderer::send_writes_in`, `Renderer::send_writes`).
//!
//! Every creature in play is placed and posed each frame: its instance matrix
//! and its skin palette are written (`Renderer::set_instances`,
//! `set_palette`), and so are the things it wears and holds, two or three
//! writes a creature, and each animated prop of the zones streamed in
//! (`set_group_instances`). `Queue::write_buffer` makes a staging buffer for
//! each write (wgpu's `StagingBuffer::new`), records a copy from it, and frees
//! it once the GPU is done (`Queue::maintain`'s `TempResource` drops): about
//! 8% of the main thread's time in play on Freeport's docks. Held, a frame's
//! writes share one staging buffer, and their copies are the first commands
//! of the frame's own command encoder (or of one submitted at once); a write
//! that goes on where the one before it in the same buffer ended (a group's
//! next member) is one copy with it.
//!
//! What is drawn is the same. Every held write lands, in the order it was
//! made (a later write over an earlier one, a shorter one leaving the rest of
//! a longer), before the frame's commands, as `write_buffer`'s writes land
//! before the next submission's. While writes are held, work submitted that
//! draws the models written sends them first, as its own first commands (the
//! indoor minimap's), and until the copies are submitted nothing may write
//! their buffers another way (a `write_buffer` would land first). A model
//! destroyed in between (`GpuModel::destroy`) has its held writes let go: a
//! copy into a destroyed buffer is a validation error, and nothing draws it
//! any more.
//!
//! In a browser on WebGPU each `writeBuffer` crosses to the page and to the
//! browser's graphics process, which stages it on its own: there the held
//! bytes go in one `writeBuffer` into a buffer kept for them (`on_page`), and
//! the copies are the encoder's. On a page's WebGL2 nothing is held: the
//! writes are made at once, as ever.

use crate::BufferInit;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The writes held since `hold` (`Renderer::hold_writes`), until sent.
pub(crate) struct Held {
    /// Holding now.
    on: bool,
    /// The writes' bytes, end to end, in their order.
    bytes: Vec<u8>,
    writes: Vec<Write>,
    /// Never holding (`of`).
    never: bool,
    /// Whether the writes are staged in a buffer kept from frame to frame
    /// (`page`), as in a browser, where natively each frame's own is made
    /// mapped.
    paged: bool,
    page: Option<wgpu::Buffer>,
}

impl Default for Held {
    fn default() -> Held {
        Held { on: false, never: false, bytes: Vec::new(), writes: Vec::new(), paged: cfg!(target_arch = "wasm32"), page: None }
    }
}

/// One held write: `len` bytes from `from` in `Held::bytes`, to `at` in
/// `buffer`; `gone` is its model's mark of being destroyed (none for a
/// group's, never destroyed).
struct Write {
    buffer: wgpu::Buffer,
    at: u64,
    from: u64,
    len: u64,
    gone: Option<Arc<AtomicBool>>,
}

impl Held {
    /// The writes of the models on `device`: held unless it is a page's WebGL2.
    pub(crate) fn of(device: &wgpu::Device) -> Held {
        Held { never: cfg!(target_arch = "wasm32") && crate::device_info(device).backend != wgpu::Backend::BrowserWebGpu, ..Held::default() }
    }

    /// Holds every write from now until sent (`of`).
    pub(crate) fn hold(&mut self) {
        self.on = !self.never;
    }

    /// `bytes` to `at` in `buffer` (of a model whose mark of being destroyed
    /// is `gone`): held while holding, otherwise written now as ever.
    pub(crate) fn write(&mut self, queue: &wgpu::Queue, buffer: &wgpu::Buffer, at: u64, bytes: &[u8], gone: Option<&Arc<AtomicBool>>) {
        if !self.on {
            queue.write_buffer(buffer, at, bytes);
            return;
        }
        // nothing to copy (`write_buffer` writes nothing either)
        if bytes.is_empty() {
            return;
        }
        debug_assert!(at % wgpu::COPY_BUFFER_ALIGNMENT == 0 && bytes.len() as u64 % wgpu::COPY_BUFFER_ALIGNMENT == 0, "a copy's place and size are 4-byte aligned");
        let from = self.bytes.len() as u64;
        self.bytes.extend_from_slice(bytes);
        let len = bytes.len() as u64;
        // going on where the write before it ended, in the same buffer: one
        // copy with it (its bytes go on where that one's ended too)
        if let Some(last) = self.writes.last_mut()
            && last.buffer == *buffer
            && last.at + last.len == at
            && last.from + last.len == from
        {
            last.len += len;
            return;
        }
        self.writes.push(Write { buffer: buffer.clone(), at, from, len, gone: gone.cloned() });
    }

    /// Stops holding; what was held, recorded into `encoder` (`record`).
    /// Returns how many writes were.
    pub(crate) fn send_in(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) -> usize {
        self.on = false;
        self.record(device, queue, encoder)
    }

    /// Stops holding; what was held, recorded into a command buffer of its
    /// own (`record`) submitted now. Returns how many writes were.
    pub(crate) fn send(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> usize {
        self.on = false;
        if self.writes.is_empty() {
            return 0;
        }
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("held writes") });
        let sent = self.record(device, queue, &mut enc);
        queue.submit([enc.finish()]);
        sent
    }

    /// The held writes into `encoder`: one staging buffer with every write's
    /// bytes, and a copy from it to each write's place, in the order they were
    /// made; a write whose model was destroyed since let go. Returns how many
    /// were recorded; nothing is held afterwards.
    fn record(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) -> usize {
        self.writes.retain(|w| !w.gone.as_ref().is_some_and(|g| g.load(Ordering::Relaxed)));
        let sent = self.writes.len();
        if sent > 0 {
            let staging = if self.paged {
                self.on_page(device, queue)
            } else {
                device.buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("held writes"),
                    contents: &self.bytes,
                    usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
                })
            };
            for w in &self.writes {
                encoder.copy_buffer_to_buffer(&staging, w.from, &w.buffer, w.at, w.len);
            }
        }
        // their buffers let go; the allocations kept for the next frame's
        self.writes.clear();
        self.bytes.clear();
        sent
    }

    /// The held bytes in the page's kept buffer: one `writeBuffer`, which
    /// lands before the next submission, as the copies out of it are in it.
    /// Made again, larger by half, when they do not fit.
    fn on_page(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Buffer {
        let need = self.bytes.len() as u64;
        if self.page.as_ref().is_none_or(|b| b.size() < need) {
            if let Some(old) = self.page.take() {
                old.destroy();
            }
            self.page = Some(device.create_buffer(&wgpu::BufferDescriptor { label: Some("held writes"), size: (need + need / 2).next_multiple_of(256), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false }));
        }
        let staging = self.page.clone().expect("just made");
        queue.write_buffer(&staging, 0, &self.bytes);
        staging
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return None;
        };
        Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap())
    }

    /// `b`'s bytes, read back.
    fn read(device: &wgpu::Device, queue: &wgpu::Queue, b: &wgpu::Buffer) -> Vec<u8> {
        let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: b.size(), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(b, 0, &back, 0, b.size());
        queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        back.slice(..).get_mapped_range().unwrap().to_vec()
    }

    /// Held writes land as the same writes made at once do, in their order:
    /// one over another wins, a shorter one leaves the rest of a longer. A
    /// write going on where the one before it ended in the same buffer is one
    /// copy with it, and only then (another buffer's write between, or a
    /// gap, keeps them apart). A write whose model was destroyed is let go,
    /// with no error. The control: until sent, nothing held is in place.
    /// Needs a graphics adapter (any backend); without one it says so and
    /// passes.
    #[test]
    fn held_writes_land_as_writes_made_at_once() {
        let Some((device, queue)) = gpu() else { return };
        for paged in [false, true] {
            held_as_at_once(&device, &queue, paged);
        }
    }

    /// The writes staged as natively, or as on a page (`paged`).
    fn held_as_at_once(device: &wgpu::Device, queue: &wgpu::Queue, paged: bool) {
        let make = || device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 256, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        // which buffer (a 0, b 1), where, the bytes' value and count
        let script: [(usize, u64, u8, usize); 8] = [
            (0, 0, 1, 64),
            (0, 64, 2, 64),  // on from the last: one copy with it
            (1, 0, 3, 32),   // another buffer
            (0, 128, 4, 32), // a's, but b's between: a copy of its own
            (0, 32, 5, 16),  // over the first, a gap before it: its own
            (0, 48, 6, 16),  // on from the last: one with it
            (1, 64, 7, 32),  // a gap after b's own: its own
            (1, 96, 8, 16),  // on from the last: one with it
        ];
        let (once, held) = ([make(), make()], [make(), make()]);
        for &(k, at, v, n) in &script {
            queue.write_buffer(&once[k], at, &vec![v; n]);
        }
        queue.submit([]);
        let mut h = Held { paged, ..Default::default() };
        h.hold();
        for &(k, at, v, n) in &script {
            h.write(&queue, &held[k], at, &vec![v; n], None);
        }
        assert_eq!(h.writes.len(), 5, "eight writes, three of them on from the one before");
        // a model's write, the model destroyed before it is sent
        let gone = Arc::new(AtomicBool::new(false));
        let doomed = make();
        h.write(&queue, &doomed, 0, &[9; 16], Some(&gone));
        assert_eq!(read(&device, &queue, &held[0]), vec![0; 256], "the control: nothing held is in place before it is sent");
        gone.store(true, Ordering::Relaxed);
        doomed.destroy();
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut enc = device.create_command_encoder(&Default::default());
        assert_eq!(h.send_in(&device, &queue, &mut enc), 5, "the destroyed one's let go");
        queue.submit([enc.finish()]);
        assert_eq!(pollster::block_on(scope.pop()).map(|e| e.to_string()), None, "no copy into the destroyed buffer");
        for k in 0..2 {
            let (a, b) = (read(&device, &queue, &once[k]), read(&device, &queue, &held[k]));
            assert_ne!(a, vec![0; 256], "the control: buffer {k} was written");
            assert_eq!(b, a, "buffer {k}: held and sent, the bytes the writes made at once left");
        }
        // sent, nothing is held: a write is made at once again
        h.write(&queue, &held[0], 0, &[10; 4], None);
        queue.submit([]);
        assert_eq!(read(&device, &queue, &held[0])[..4], [10; 4]);
        assert!(h.writes.is_empty() && h.bytes.is_empty());
        // held again, more than before: a kept staging buffer takes it
        for v in [11u8, 12] {
            let big: Vec<_> = (0..2).map(|_| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 4096, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false })).collect();
            h.hold();
            for (k, b) in big.iter().enumerate() {
                h.write(&queue, b, 0, &vec![v + 10 * k as u8; 4096], None);
            }
            assert_eq!(h.send(&device, &queue), 2);
            for (k, b) in big.iter().enumerate() {
                assert_eq!(read(&device, &queue, b), vec![v + 10 * k as u8; 4096]);
            }
        }
    }
}
