//! A frame's commands finished in pieces, on threads kept for it.
//!
//! wgpu only notes a pass's draws as they are recorded; all the work (its
//! checks, its tracking, the driver's own calls) is done when the encoder is
//! finished, about 2 microseconds a draw, and in a busy town that is the
//! frame's largest single cost on the processor. An encoder is finished alone,
//! whatever others are doing, so the frame's one encoder is cut (`cut`) where
//! a large part of it ends (each of the sun's shadow maps, the lamps', the
//! world's solid half) and each piece goes to a thread while the frame goes on
//! recording the next. `submit` then sends them together, in the order they
//! were recorded: the same commands, in the same order, so the same picture.
//!
//! A frame of two eyes (`next_view`) writes one set of uniforms twice, and
//! `Queue::write_buffer`'s writes all land before the next submission. The
//! second eye's writes (`write`) are therefore kept, and copied into place by
//! a piece of their own between the first eye's commands and the second's.
//! The two eyes then go in one submission too.
//!
//! Only a frame that calls `begin` is cut (the game's own, `eqoa::viewer`).
//! Anywhere else, in a browser, on Android and on a machine with one or two
//! processors `cut` does nothing, `write` writes at once and `next_view` submits
//! what there is, as each did before.

#[cfg(not(target_arch = "wasm32"))]
use std::cell::RefCell;

/// `bytes` to `at` in `buffer` before the commands recorded from here on, and
/// after those of the views before (`next_view`).
pub fn write(queue: &wgpu::Queue, buffer: &wgpu::Buffer, at: u64, bytes: &[u8]) {
    #[cfg(not(target_arch = "wasm32"))]
    if FRAME.with_borrow_mut(|f| f.as_mut().is_some_and(|f| f.keep(buffer, at, bytes))) {
        return;
    }
    queue.write_buffer(buffer, at, bytes);
}

/// `old` destroyed: at once, or in a frame being cut once it is sent. wgpu
/// destroys nothing while an encoder is being finished, so the frame would
/// stand and wait for its own pieces (a quarter of its time, in Freeport).
pub fn destroy(old: wgpu::Buffer) {
    #[cfg(not(target_arch = "wasm32"))]
    if FRAME.with_borrow(|f| f.is_some()) {
        FRAME.with_borrow_mut(|f| f.as_mut().expect("just seen").gone.push(old));
        return;
    }
    old.destroy();
}

/// A frame about to be recorded, to be cut into pieces until `submit`. Until
/// then nothing else may be submitted that must come after a part of it.
pub fn begin(device: &wgpu::Device) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let threads = threads();
        FRAME.set((threads > 0).then(|| Frame { device: device.clone(), draws: 0, parts: Vec::new(), views: Vec::new(), gone: Vec::new() }));
        if threads > 0 {
            // (a frame begun and never sent leaves nothing behind)
            POOL.with_borrow_mut(|p| p.get_or_insert_with(|| Pool::new(threads)).take_back(|_, _| ()));
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = device;
}

/// `draws` more draw calls were recorded into `encoder`, and a pass ended:
/// once it holds enough of them (`PIECE`) it is a piece, finished on a thread,
/// and `encoder` a new one for what comes after. Nothing outside `begin` and
/// `submit`.
pub fn cut(encoder: &mut wgpu::CommandEncoder, draws: u32) {
    #[cfg(not(target_arch = "wasm32"))]
    FRAME.with_borrow_mut(|f| {
        if let Some(f) = f {
            f.draws = f.draws.saturating_add(draws);
            if f.draws < PIECE {
                return;
            }
            f.draws = 0;
            let next = f.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("a piece of the frame") });
            let piece = std::mem::replace(encoder, next);
            let at = f.parts.len();
            f.parts.push(None);
            POOL.with_borrow_mut(|p| p.as_mut().expect("made by `begin`").send(at, piece));
        }
    });
    #[cfg(target_arch = "wasm32")]
    let _ = (encoder, draws);
}

/// The draws after which a pass goes on in another piece (`splits`).
pub const LONG: u32 = 400;

/// Whether a long pass is worth ending and going on with in another piece: in
/// a frame being cut, but not on a phone or a standalone headset, whose
/// graphics chips draw a pass a tile at a time and pay for each one begun.
pub fn splits() -> bool {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    return FRAME.with_borrow(|f| f.is_some());
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    false
}

/// One view of the frame is recorded, and another comes that writes the same
/// uniforms.
pub fn next_view(device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
    #[cfg(not(target_arch = "wasm32"))]
    if FRAME.with_borrow(|f| f.is_some()) {
        cut(encoder, PIECE);
        FRAME.with_borrow_mut(|f| {
            let f = f.as_mut().expect("just seen");
            f.views.push(View { at: f.parts.len(), bytes: Vec::new(), writes: Vec::new() });
            // its writes' own place, filled by `submit`
            f.parts.push(None);
        });
        return;
    }
    let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("after a view") });
    queue.submit([std::mem::replace(encoder, next).finish()]);
}

/// The frame's pieces and what `encoder` still holds, sent in their order.
pub fn submit(queue: &wgpu::Queue, encoder: wgpu::CommandEncoder) -> wgpu::SubmissionIndex {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(mut f) = FRAME.take() {
        let last = encoder.finish();
        for v in &f.views {
            f.parts[v.at] = Some(v.copies(&f.device));
        }
        POOL.with_borrow_mut(|p| p.as_mut().expect("made by `begin`").take_back(|at, piece| f.parts[at] = Some(piece)));
        let sent = queue.submit(f.parts.into_iter().map(|p| p.expect("every piece is back")).chain([last]));
        f.gone.iter().for_each(|b| b.destroy());
        return sent;
    }
    queue.submit([encoder.finish()])
}

/// The draws a piece holds at the least: about 0.3 ms of finishing, where a
/// piece itself costs a few hundredths.
#[cfg(not(target_arch = "wasm32"))]
const PIECE: u32 = 150;

/// How many threads finish pieces beside the caller's: the machine's
/// processors but two (the frame's own, and one for the rest of the game), three
/// at most: a frame is some eight to twelve pieces, and the creatures' posing
/// has threads of its own (`vi::posemany`). None on Android: not tried on a
/// phone yet.
#[cfg(not(target_arch = "wasm32"))]
fn threads() -> usize {
    static THREADS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *THREADS.get_or_init(|| if cfg!(target_os = "android") { 0 } else { std::thread::available_parallelism().map_or(0, |n| n.get().saturating_sub(2)).min(3) })
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static FRAME: RefCell<Option<Frame>> = const { RefCell::new(None) };
    static POOL: RefCell<Option<Pool>> = const { RefCell::new(None) };
}

/// The frame being recorded.
#[cfg(not(target_arch = "wasm32"))]
struct Frame {
    device: wgpu::Device,
    /// The draws recorded since the last cut.
    draws: u32,
    /// In the order they are sent; none until it is back.
    parts: Vec<Option<wgpu::CommandBuffer>>,
    /// The views after the first.
    views: Vec<View>,
    /// To destroy once it is sent (`destroy`).
    gone: Vec<wgpu::Buffer>,
}

/// A later view's writes.
#[cfg(not(target_arch = "wasm32"))]
struct View {
    /// Its copies' place in `Frame::parts`.
    at: usize,
    /// The writes' bytes, end to end.
    bytes: Vec<u8>,
    /// Where each goes, and which of `bytes` it is.
    writes: Vec<(wgpu::Buffer, u64, std::ops::Range<usize>)>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Frame {
    /// Keeps a write for the view being recorded; false in the first, whose
    /// writes are the submission's own.
    fn keep(&mut self, buffer: &wgpu::Buffer, at: u64, bytes: &[u8]) -> bool {
        let Some(v) = self.views.last_mut() else { return false };
        if !bytes.is_empty() {
            let from = v.bytes.len();
            v.bytes.extend_from_slice(bytes);
            v.writes.push((buffer.clone(), at, from..v.bytes.len()));
        }
        true
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl View {
    /// Every write kept, in the order they were made.
    fn copies(&self, device: &wgpu::Device) -> wgpu::CommandBuffer {
        use crate::BufferInit;
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("a view's writes") });
        if !self.writes.is_empty() {
            let from = device.buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("a view's writes"), contents: &self.bytes, usage: wgpu::BufferUsages::COPY_SRC });
            for (buffer, at, bytes) in &self.writes {
                enc.copy_buffer_to_buffer(&from, bytes.start as u64, buffer, *at, bytes.len() as u64);
            }
        }
        enc.finish()
    }
}

/// A piece and its place in the frame.
#[cfg(not(target_arch = "wasm32"))]
type Piece = (usize, wgpu::CommandEncoder);

#[cfg(not(target_arch = "wasm32"))]
struct Shared {
    /// Pieces to finish, and whether the pool is gone.
    queue: std::sync::Mutex<(std::collections::VecDeque<Piece>, bool)>,
    ready: std::sync::Condvar,
}

/// Threads kept for finishing pieces, frame after frame.
#[cfg(not(target_arch = "wasm32"))]
struct Pool {
    shared: std::sync::Arc<Shared>,
    done: std::sync::mpsc::Receiver<std::thread::Result<(usize, wgpu::CommandBuffer)>>,
    /// Sent, not yet back.
    out: usize,
}

#[cfg(not(target_arch = "wasm32"))]
impl Pool {
    fn new(threads: usize) -> Pool {
        let shared = std::sync::Arc::new(Shared { queue: std::sync::Mutex::new((std::collections::VecDeque::new(), false)), ready: std::sync::Condvar::new() });
        let (tx, done) = std::sync::mpsc::channel();
        for i in 0..threads {
            let (shared, tx) = (shared.clone(), tx.clone());
            // (one that will not start leaves its share to the others and the caller)
            let _ = std::thread::Builder::new().name(format!("frame piece {}", i + 1)).spawn(move || work(&shared, &tx));
        }
        Pool { shared, done, out: 0 }
    }

    fn send(&mut self, at: usize, piece: wgpu::CommandEncoder) {
        lock(&self.shared.queue).0.push_back((at, piece));
        self.out += 1;
        self.shared.ready.notify_one();
    }

    /// Every piece sent, finished, in no set order; the caller finishes too
    /// while any wait for a thread. A thread's panic is the caller's.
    fn take_back(&mut self, mut back: impl FnMut(usize, wgpu::CommandBuffer)) {
        loop {
            let next = lock(&self.shared.queue).0.pop_front();
            let Some((at, piece)) = next else { break };
            self.out -= 1;
            back(at, piece.finish());
        }
        let mut panic = None;
        while self.out > 0 {
            self.out -= 1;
            match self.done.recv().expect("the pieces' threads") {
                Ok((at, piece)) => back(at, piece),
                Err(p) => panic = Some(p),
            }
        }
        if let Some(p) = panic {
            std::panic::resume_unwind(p);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Pool {
    /// Tells the threads to stop, without a `join` or a wait for the lock:
    /// the pool goes with its thread's locals, at the program's exit, when
    /// Windows has already ended the others (`vi::posemany`'s `Pool`).
    fn drop(&mut self) {
        if let Ok(mut q) = self.shared.queue.try_lock() {
            q.1 = true;
        }
        self.shared.ready.notify_all();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A kept thread: a piece at a time, until the pool is gone.
#[cfg(not(target_arch = "wasm32"))]
fn work(shared: &Shared, tx: &std::sync::mpsc::Sender<std::thread::Result<(usize, wgpu::CommandBuffer)>>) {
    loop {
        let (at, piece) = {
            let mut q = lock(&shared.queue);
            loop {
                if let Some(p) = q.0.pop_front() {
                    break p;
                }
                if q.1 {
                    return;
                }
                q = shared.ready.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || (at, piece.finish())));
        if tx.send(r).is_err() {
            return;
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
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

    /// Two views' frame: each writes one uniform (the second twice, once
    /// partly over the other) and copies it out in several pieces. Every copy
    /// holds its own view's value, as when each view was submitted before the
    /// next. The control: written at once, the last value reaches both.
    #[test]
    fn each_view_reads_its_own_writes_and_pieces_keep_their_order() {
        let Some((device, queue)) = gpu() else { return };
        let buffer = |size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        const N: u64 = 12;
        let run = |cut_up: bool, kept: bool| {
            let uniform = buffer(16, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC);
            let out = buffer(2 * N * 16, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC);
            let hand = buffer(4, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC);
            let back = buffer(2 * N * 16, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
            if cut_up {
                begin(&device);
            }
            let mut enc = device.create_command_encoder(&Default::default());
            for view in 0..2u64 {
                let put = |at, bytes: &[u8]| if kept { write(&queue, &uniform, at, bytes) } else { queue.write_buffer(&uniform, at, bytes) };
                put(0, &[view as u8 + 1; 16]);
                if view == 1 {
                    put(8, &[7; 4]);
                }
                for k in 0..N {
                    // (each copy over the one before, one place on: their order shows)
                    enc.copy_buffer_to_buffer(&uniform, 0, &out, (view * N + k) * 16, 16);
                    if k > 0 {
                        enc.copy_buffer_to_buffer(&out, (view * N + k - 1) * 16 + 4, &hand, 0, 4);
                        enc.copy_buffer_to_buffer(&hand, 0, &out, (view * N + k) * 16, 4);
                    }
                    cut(&mut enc, PIECE);
                }
                if view == 0 {
                    if kept {
                        next_view(&device, &queue, &mut enc);
                    } else {
                        cut(&mut enc, PIECE);
                    }
                }
            }
            enc.copy_buffer_to_buffer(&out, 0, &back, 0, 2 * N * 16);
            submit(&queue, enc);
            back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            back.slice(..).get_mapped_range().unwrap().to_vec()
        };
        let whole = run(false, true);
        assert_eq!((whole[0], whole[(N * 16) as usize], whole[(N * 16 + 8) as usize]), (1, 2, 7), "each view its own");
        for _ in 0..50 {
            assert_eq!(run(true, true), whole);
        }
        if threads() > 0 {
            assert_ne!(run(true, false), whole, "the control: all written before the one submission");
        }
        // a frame begun and never sent leaves nothing for the next
        begin(&device);
        let mut enc = device.create_command_encoder(&Default::default());
        cut(&mut enc, PIECE);
        drop(enc);
        assert_eq!(run(true, true), whole);
    }

    /// A piece that fails its checks says so to the program as it would alone.
    #[test]
    fn a_pieces_error_is_heard() {
        let Some((device, queue)) = gpu() else { return };
        let heard = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let h = heard.clone();
        device.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| h.lock().unwrap().push_str(&e.to_string())));
        let small = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let other = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        begin(&device);
        let mut enc = device.create_command_encoder(&Default::default());
        cut(&mut enc, PIECE);
        submit(&queue, enc);
        assert_eq!(*heard.lock().unwrap(), "", "the control: a good one says nothing");
        begin(&device);
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&small, 0, &other, 0, 64);
        cut(&mut enc, PIECE);
        submit(&queue, enc);
        assert_ne!(*heard.lock().unwrap(), "");
    }
}
