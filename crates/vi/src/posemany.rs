//! A frame's creatures posed on threads kept for it: each one's
//! `VIHSprite::Process`, skin palette (`SetBlendMatrices`) and centre
//! transform (`calc_trans_about_center`).
//!
//! A pose reads only its own skeleton and its own clips and writes only its
//! own skeleton, and `F` keeps no state of its own (the EE's rounding and its
//! flushing are in the arithmetic, not in the thread), so a sprite posed on
//! another thread is the same arithmetic on the same values as one posed
//! after another: the same bits. Which thread takes which sprite does not
//! matter, and nothing else the frame does is moved: `Play::frame` lends each
//! sprite as soon as what comes before its pose is done (the threads pose
//! while it goes on with the next creature) and takes them back before what
//! comes after, one after another as ever.
//!
//! The sprites and their clips are MOVED to the threads and back (no shared
//! borrow, nothing unsafe). A browser has the one thread (`wasm32`): every
//! sprite posed where it is lent, as ever; elsewhere the caller picks how many.

use crate::fpu::Model;
use crate::geom::Matrix44;
use crate::hsprite::{AnimScene, HSprite};

/// One sprite's pose at `level` (`None`: not posed this frame, its last pose
/// stands), the palette its skin is drawn by, from the nodes just posed (made
/// again by a caller that moves them after), and its centre transform under
/// `actor`.
pub fn pose_one<M: Model>(h: &mut HSprite<M>, sc: &AnimScene<M>, level: Option<i32>, actor: &Matrix44<M>) -> Matrix44<M> {
    if let Some(level) = level {
        h.process(level, sc);
        h.set_blend_matrices();
    }
    h.calc_trans_about_center(actor, sc)
}

/// Sprites sent to a thread at a time.
#[cfg(not(target_arch = "wasm32"))]
const CHUNK: usize = 4;

/// A sprite lent to the threads: it and its clips, moved out of their places,
/// its key (the caller's: its slot), and, once posed, its centre transform.
#[cfg(not(target_arch = "wasm32"))]
struct Lent<M: Model> {
    key: usize,
    h: HSprite<M>,
    sc: AnimScene<M>,
    level: Option<i32>,
    actor: Matrix44<M>,
    centre: Matrix44<M>,
}

#[cfg(not(target_arch = "wasm32"))]
type Batch<M> = Vec<Lent<M>>;

#[cfg(not(target_arch = "wasm32"))]
struct Shared<M: Model> {
    /// Batches to pose, and whether the pool is gone.
    queue: std::sync::Mutex<(std::collections::VecDeque<Batch<M>>, bool)>,
    ready: std::sync::Condvar,
}

/// Threads kept for posing, frame after frame. `lend` each sprite, then
/// `take_back` them all; a thread's panic is the caller's. With one thread
/// (and on `wasm32`) `lend` poses the sprite where it is.
pub struct Pool<M: Model> {
    #[cfg(not(target_arch = "wasm32"))]
    shared: std::sync::Arc<Shared<M>>,
    #[cfg(not(target_arch = "wasm32"))]
    done: std::sync::mpsc::Receiver<std::thread::Result<Batch<M>>>,
    #[cfg(not(target_arch = "wasm32"))]
    workers: Vec<std::thread::JoinHandle<()>>,
    /// Lent, not yet sent.
    #[cfg(not(target_arch = "wasm32"))]
    filling: Batch<M>,
    /// Sent, not yet back.
    #[cfg(not(target_arch = "wasm32"))]
    out: usize,
    #[cfg(target_arch = "wasm32")]
    _m: std::marker::PhantomData<M>,
}

impl<M: Model + Send> Pool<M> {
    /// `threads` in all: the caller's and `threads - 1` kept.
    pub fn new(threads: usize) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let shared = std::sync::Arc::new(Shared { queue: std::sync::Mutex::new((std::collections::VecDeque::new(), false)), ready: std::sync::Condvar::new() });
            let (tx, done) = std::sync::mpsc::channel();
            let workers = (1..threads.max(1))
                .map(|i| {
                    let (shared, tx) = (shared.clone(), tx.clone());
                    std::thread::Builder::new().name(format!("pose {i}")).spawn(move || work(&shared, &tx)).expect("a posing thread")
                })
                .collect();
            Pool { shared, done, workers, filling: Vec::new(), out: 0 }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = threads;
            Pool { _m: std::marker::PhantomData }
        }
    }

    /// A sprite to pose (`pose_one`): `Some(centre)` when posed here and now
    /// (one thread), `None` when lent, its place left empty until
    /// `take_back` puts it back under `key`.
    pub fn lend(&mut self, key: usize, h: &mut HSprite<M>, sc: &mut AnimScene<M>, level: Option<i32>, actor: Matrix44<M>) -> Option<Matrix44<M>> {
        #[cfg(not(target_arch = "wasm32"))]
        if !self.workers.is_empty() {
            self.filling.push(Lent { key, h: std::mem::replace(h, HSprite::new(0)), sc: std::mem::take(sc), level, actor, centre: actor });
            if self.filling.len() == CHUNK {
                self.send();
            }
            return None;
        }
        Some(pose_one(h, sc, level, &actor))
    }

    /// Every sprite lent since the last, posed, handed back (`back(key,
    /// sprite, clips, centre)`) in no set order; the caller poses too while
    /// any are waiting for a thread.
    pub fn take_back(&mut self, mut back: impl FnMut(usize, HSprite<M>, AnimScene<M>, Matrix44<M>)) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if !self.filling.is_empty() {
                self.send();
            }
            let mut give = |b: Batch<M>| {
                for l in b {
                    back(l.key, l.h, l.sc, l.centre);
                }
            };
            loop {
                let next = lock(&self.shared.queue).0.pop_front();
                let Some(mut b) = next else { break };
                run_batch(&mut b);
                give(b);
                self.out -= 1;
            }
            let mut panic = None;
            while self.out > 0 {
                match self.done.recv().expect("the posing threads") {
                    Ok(b) => give(b),
                    Err(p) => panic = Some(p),
                }
                self.out -= 1;
            }
            if let Some(p) = panic {
                std::panic::resume_unwind(p);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = &mut back;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn send(&mut self) {
        let b = std::mem::take(&mut self.filling);
        lock(&self.shared.queue).0.push_back(b);
        self.out += 1;
        self.shared.ready.notify_one();
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<M: Model> Drop for Pool<M> {
    /// Tells the threads to stop and lets them go, without a `join`: the pool
    /// is dropped with its thread's locals, at the program's exit, and on
    /// Windows `ExitProcess` has already ended the threads by then, so a
    /// `join` panics ("threads should not terminate unexpectedly", two crash
    /// reports on 2026-12-12). For the same reason the stop flag's lock is
    /// only tried: one held by a thread that was ended stays held.
    fn drop(&mut self) {
        for _ in 0..1000 {
            match self.shared.queue.try_lock() {
                Ok(mut q) => {
                    q.1 = true;
                    break;
                }
                Err(std::sync::TryLockError::Poisoned(e)) => {
                    e.into_inner().1 = true;
                    break;
                }
                Err(std::sync::TryLockError::WouldBlock) => std::thread::yield_now(),
            }
        }
        self.shared.ready.notify_all();
        self.workers.clear();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_batch<M: Model>(b: &mut Batch<M>) {
    for l in b {
        l.centre = pose_one(&mut l.h, &l.sc, l.level, &l.actor);
    }
}

/// A kept thread: a batch at a time, posed and sent back, until the pool is
/// gone.
#[cfg(not(target_arch = "wasm32"))]
fn work<M: Model>(shared: &Shared<M>, tx: &std::sync::mpsc::Sender<std::thread::Result<Batch<M>>>) {
    loop {
        let mut b = {
            let mut q = lock(&shared.queue);
            loop {
                if let Some(b) = q.0.pop_front() {
                    break b;
                }
                if q.1 {
                    return;
                }
                q = shared.ready.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            run_batch(&mut b);
            b
        }));
        if tx.send(r).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fpu::{Ee, F};
    use crate::hsprite::{Anim, Frame, Frames, LOOP, ONCE};
    use crate::quat::Quat;
    use crate::vect::Vect3;
    use std::collections::HashMap;

    /// A clip of `nf` frames over `nn` nodes, each frame's values from `seed`
    /// (rotations, scales and places that need the emulated rounding).
    fn clip(seed: u32, nn: usize, nf: i32) -> Anim<Ee> {
        let mut x = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
        let mut r = move || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x % 20_000) as f32 / 10_000.0 - 1.0
        };
        let frames = (0..nf as usize * nn)
            .map(|_| {
                let (a, b, c, d) = (r(), r(), r(), r());
                let n = (a * a + b * b + c * c + d * d).sqrt().max(1e-3);
                Frame { rot: Quat { x: F::new(a / n), y: F::new(b / n), z: F::new(c / n), w: F::new(d / n) }, scale: F::new(1.0 + r() * 0.1), trans: Vect3::new(F::new(r()), F::new(r() * 3.0), F::new(r())) }
            })
            .collect();
        Anim { num_nodes: nn as i32, num_frames: nf, play_rate: F::new(30.0), play_speed: F::ONE, playback_type: LOOP, nodes: (0..nn).map(|k| (100 + k as i32, k as i32 * nf)).collect(), frames: Frames::Full(frames), triggers: vec![(100, F::new(3.5))] }
    }

    /// Sprites of `nn` nodes in a chain and a branch, each with two plays
    /// (the second blending in) of its own clips, and the scenes they read.
    fn crowd(n: usize, nn: usize) -> (Vec<HSprite<Ee>>, Vec<AnimScene<Ee>>) {
        let mut hs = Vec::new();
        let mut scs = Vec::new();
        for i in 0..n {
            let ids: HashMap<i32, i32> = (0..nn).map(|k| (100 + k as i32, k as i32)).collect();
            let sc = AnimScene { time: 0, anims: vec![clip(i as u32 * 2 + 1, nn, 40 + i as i32 % 7), clip(i as u32 * 2 + 2, nn, 25)], ref_maps: vec![ids] };
            let mut h = HSprite::<Ee>::new(0);
            h.add_root();
            for k in 1..nn {
                h.add(if k % 3 == 0 { 0 } else { k as i32 - 1 });
            }
            h.triggers.push(crate::hsprite::Trigger { id: 100, tripped: 0, time: 0 });
            h.add_play(0, LOOP, F::ONE, &sc);
            h.add_play(1, ONCE, F::new(0.75), &sc);
            hs.push(h);
            scs.push(sc);
        }
        (hs, scs)
    }

    /// Every sprite's whole state, floats as their exact values.
    fn state(hs: &[HSprite<Ee>], centres: &[Matrix44<Ee>]) -> String {
        format!("{hs:?} {centres:?}")
    }

    /// `frames` frames of a crowd of 37 posed at 16 ms steps through a pool
    /// of `threads` (each sprite lent in turn and all taken back), every third
    /// one unposed in its turn (centre only), with a level of detail that
    /// changes; the state after each frame. `nudge`: that sprite's clock a
    /// millisecond on in the last frame.
    fn run(threads: usize, frames: i64, nudge: Option<usize>) -> Vec<String> {
        let mut pool = Pool::<Ee>::new(threads);
        let (mut hs, mut scs) = crowd(37, 9);
        let mut out = Vec::new();
        for t in 1..=frames {
            let mut centres = vec![Matrix44::default(); hs.len()];
            for (i, (h, sc)) in hs.iter_mut().zip(scs.iter_mut()).enumerate() {
                sc.time = t * 16 + i as i64;
                if nudge == Some(i) && t == frames {
                    sc.time += 1;
                }
                let level = ((i as i64 + t) % 3 != 0).then_some((i as i32 + t as i32) % 3 - 1);
                let actor = Matrix44::translate(&Vect3::new(F::new(i as f32), F::ZERO, F::new(t as f32 * 0.5)));
                if let Some(c) = pool.lend(i, h, sc, level, actor) {
                    centres[i] = c;
                }
            }
            pool.take_back(|i, h, sc, c| {
                hs[i] = h;
                scs[i] = sc;
                centres[i] = c;
            });
            out.push(state(&hs, &centres));
        }
        out
    }

    /// Through a pool of 2, 3, 4 and 8 threads, every frame's every sprite and
    /// centre transform is the same, bit for bit, as posed one after another
    /// on the one thread.
    #[test]
    fn threads_pose_as_one_thread_does() {
        let one = run(1, 12, None);
        assert!(one.windows(2).all(|w| w[0] != w[1]), "the poses move from frame to frame");
        for threads in [2, 3, 4, 8] {
            assert_eq!(run(threads, 12, None), one, "{threads} threads");
        }
    }

    /// A posed sprite with a skin comes back with the palette its nodes make
    /// (`set_blend_matrices` after the pose, as the frame did it); one not
    /// posed keeps the palette it had.
    #[test]
    fn a_posed_sprite_brings_its_palette() {
        for threads in [1, 4] {
            let mut pool = Pool::<Ee>::new(threads);
            let (mut hs, mut scs) = crowd(6, 9);
            for h in &mut hs {
                h.attach_skin(0);
                h.nodes.iter_mut().for_each(|n| n.inv_bind_world = Matrix44::identity());
            }
            let mut last: Vec<String> = hs.iter().map(|h| format!("{:?}", h.blend)).collect();
            for t in 1..6i64 {
                for (i, (h, sc)) in hs.iter_mut().zip(scs.iter_mut()).enumerate() {
                    sc.time = t * 40;
                    let _ = pool.lend(i, h, sc, (i % 2 == 0).then_some(-1), Matrix44::identity());
                }
                pool.take_back(|i, h, sc, _| (hs[i], scs[i]) = (h, sc));
                for (i, h) in hs.iter_mut().enumerate() {
                    let came = format!("{:?}", h.blend);
                    if i % 2 == 0 {
                        assert_ne!(came, last[i], "{threads} threads, sprite {i} at {t}: it moved");
                        assert!(h.set_blend_matrices());
                        assert_eq!(came, format!("{:?}", h.blend), "{threads} threads, sprite {i} at {t}");
                    } else {
                        assert_eq!(came, last[i], "{threads} threads, sprite {i} at {t}: not posed");
                    }
                    last[i] = came;
                }
            }
        }
    }

    /// The negative control: one sprite's clock a millisecond on in the last
    /// frame, and the comparison sees it (on one thread and on four).
    #[test]
    fn a_pose_a_millisecond_off_is_seen() {
        let one = run(1, 12, None);
        for threads in [1, 4] {
            let off = run(threads, 12, Some(20));
            assert_eq!(off[..11], one[..11], "{threads}: the frames before");
            assert_ne!(off[11], one[11], "{threads}: the last frame");
        }
    }

    /// A lent sprite is gone from its place until taken back; with one thread
    /// nothing is lent. A frame of fewer sprites than a batch comes back too.
    #[test]
    fn lent_sprites_come_back() {
        let (mut hs, mut scs) = crowd(3, 4);
        let mut one = Pool::<Ee>::new(1);
        assert!(one.lend(0, &mut hs[0], &mut scs[0], Some(-1), Matrix44::identity()).is_some());
        let mut pool = Pool::<Ee>::new(4);
        for (i, (h, sc)) in hs.iter_mut().zip(scs.iter_mut()).enumerate() {
            assert!(pool.lend(i, h, sc, Some(-1), Matrix44::identity()).is_none());
            assert!(h.nodes.is_empty() && sc.anims.is_empty(), "moved out");
        }
        let mut n = 0;
        pool.take_back(|i, h, sc, _| {
            hs[i] = h;
            scs[i] = sc;
            n += 1;
        });
        assert_eq!(n, 3);
        assert!(hs.iter().all(|h| h.nodes.len() == 4) && scs.iter().all(|sc| sc.anims.len() == 2));
    }
}
