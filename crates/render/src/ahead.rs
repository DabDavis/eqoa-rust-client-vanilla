//! Dynamic Lighting's, the shadows', Improved Water's and Advanced Weather's
//! drawing programs (their pipelines), compiled before a frame needs them, on a thread of
//! their own.
//!
//! A driver compiles a pipeline the first time it sees it, and these are the
//! large ones: 6 to 13 s on the frame's thread as a player came into the
//! world, the window dead meanwhile (Slagbreath 7601, 7685, 7686), again
//! after every update that changed a shader and with every new driver. So
//! the same pipelines are made here first, over maps of no size, and kept for
//! the renderer (`kept`), whose own makers then find them made. Until they are
//! there the world is drawn as it was, and what the options ask for comes on
//! by itself.
//!
//! - Natively, on Vulkan, DirectX 12 and Metal (`off_the_frame`). GL has one
//!   context, which the frame would wait for as long as the driver compiles:
//!   there `Renderer::programs_ready` is true at once and the frame makes
//!   them, as it did.
//! - The thread runs the renderer's own makers (`lit::Lit::new`,
//!   `sunshadow::Sun::new`, `lightshadow::Points::new`, `depthfirst`'s, `water`'s), so the
//!   pipelines are the same; `dry` has them make their maps and tables small.
//!   A test holds that the renderer then has none compiled.
//! - Traced Light and Traced Reflections are the program's (`rt::gi`,
//!   `rt::reflect`), and this thread can be ahead of the frame that sets
//!   them: on it they answer as `Want` has them (`asked`).
//! - The game waits for it as it ends (`finish`): a driver's library let go
//!   of under a thread inside it can hang or crash.

use crate::rt;

/// What the options ask of the world's lighting and water, as far as it
/// takes programs of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Want {
    /// Dynamic Lighting; the two shadows are drawn only with it.
    pub lit: bool,
    pub sun: bool,
    pub points: bool,
    /// Ray Tracing, on a device that traces: Sun Shadows traced.
    pub traced: bool,
    /// Traced Light and Traced Reflections, with it.
    pub gi: Option<rt::Gi>,
    pub reflect: bool,
    /// Improved Water.
    pub water: bool,
    /// Advanced Weather, through whichever sun there is.
    pub storm: bool,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))] // a page makes none ahead
impl Want {
    /// Without what is not drawn: the shadows with no lighting, what is
    /// traced with no sun's shadows, a traced reflection with no water.
    fn drawn(self) -> Want {
        let sun = self.lit && self.sun;
        let traced = sun && self.traced;
        Want { lit: self.lit, sun, points: self.lit && self.points, traced, gi: self.gi.filter(|_| traced), reflect: traced && self.water && self.reflect, water: self.water, storm: self.storm }
    }

    /// Whether what was made for it holds every program `o` takes (`drawn`,
    /// both). The sun's differ by what is traced; Traced Light's knobs (its
    /// strengths, Dark Places) are its uniform's. The lights' maps are not
    /// made with the sun's shadows traced: the lights' are too then.
    fn has(&self, o: &Want) -> bool {
        let gi = match (self.gi, o.gi) {
            (Some(a), Some(b)) => a.same_but_knobs(&b),
            (a, b) => a.is_none() && b.is_none(),
        };
        (!o.lit || self.lit)
            && (!o.water || self.water)
            // (its light is the sun's: none, the maps' or the rays')
            && (!o.storm || self.storm && (!o.sun || self.sun && self.traced == o.traced))
            && (!o.sun || self.sun && self.traced == o.traced && gi && self.reflect == o.reflect)
            && (!o.points || o.traced || self.points && !self.traced)
    }
}

/// How many of these pipelines (`kept`) the calling thread has had the driver
/// compile: none for one that was handed over.
pub fn compiled() -> u32 {
    crate::kept::compiled()
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{at_work, error, finish};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::{asked, dry, Ahead};

#[cfg(target_arch = "wasm32")]
pub(crate) use page::{asked, dry, Ahead};

/// In a page: no thread (wgpu's handles stay on the page's own) and no
/// cache; the frame makes them.
#[cfg(target_arch = "wasm32")]
mod page {
    #[derive(Default)]
    pub(crate) struct Ahead;
    impl Ahead {
        pub(crate) fn lend(&self) {}
    }
    pub(crate) fn dry() -> bool {
        false
    }
    pub(crate) fn asked() -> Option<super::Want> {
        None
    }
}

#[cfg(target_arch = "wasm32")]
impl crate::Renderer {
    /// Whether `want`'s programs are there to be made at once: in a page
    /// always, nothing being made ahead (`ahead`).
    pub fn programs_ready(&mut self, _: &wgpu::Device, _: &wgpu::Queue, _: Want) -> bool {
        true
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Want;
    use crate::kept::{Hand, Keep, Lent};
    use crate::{lightshadow, lit, sunshadow, tempest, water};
    use std::cell::Cell;
    use std::future::Future;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// The threads at work, and whether the program ends (`finish`).
    static AT_WORK: AtomicUsize = AtomicUsize::new(0);
    static ENDING: AtomicBool = AtomicBool::new(false);
    /// What the device refused of the last thread's (`error`).
    static ERROR: Mutex<Option<String>> = Mutex::new(None);

    thread_local! {
        /// On such a thread, what it makes the programs of.
        static MAKING: Cell<Option<Want>> = const { Cell::new(None) };
    }

    /// Whether this thread makes programs to throw them away: its maps and
    /// tables need no size.
    pub(crate) fn dry() -> bool {
        MAKING.get().is_some()
    }

    /// What this thread makes programs of (`rt::gi`, `rt::reflect`); `None`
    /// on any other.
    pub(crate) fn asked() -> Option<Want> {
        MAKING.get()
    }

    /// A renderer's: what was made ahead for its device, and the thread at it.
    #[derive(Default)]
    pub(crate) struct Ahead {
        made: Vec<Want>,
        job: Option<Job>,
        /// the pipelines themselves
        keep: Keep,
    }

    struct Job {
        want: Want,
        /// told to stop at its next step (something else is wanted, the
        /// renderer is gone)
        stop: Arc<AtomicBool>,
        over: Arc<AtomicBool>,
    }

    impl Ahead {
        /// What it holds is found by what this thread makes meanwhile.
        pub(crate) fn lend(&self) -> Lent {
            self.keep.lend()
        }
    }

    impl Drop for Ahead {
        fn drop(&mut self) {
            if let Some(j) = &self.job {
                j.stop.store(true, Ordering::Relaxed);
            }
        }
    }

    /// Counts a thread at work until it ends, whichever way.
    struct AtWork(Arc<AtomicBool>);

    impl Drop for AtWork {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
            AT_WORK.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// What the makers take of a renderer: its handles, shared.
    struct Parts {
        device: wgpu::Device,
        queue: wgpu::Queue,
        layouts: [wgpu::BindGroupLayout; 3],
        frame_buf: wgpu::Buffer,
        format: wgpu::TextureFormat,
        /// The zones' depth is drawn first (`depthfirst`).
        first: bool,
    }

    /// Whether the device's pipelines are compiled off the frame's thread: not
    /// GL's (the module's doc).
    fn off_the_frame(device: &wgpu::Device) -> bool {
        use wgpu::Backend::{Dx12, Metal, Vulkan};
        matches!(crate::device_info(device).backend, Vulkan | Dx12 | Metal)
    }

    impl crate::Renderer {
        /// Whether `want`'s programs are compiled (`ahead`), so that
        /// `set_dynamic_lighting`, `set_water` and the rest take a moment. The
        /// first time it is asked for something new it has them compiled on a
        /// thread, and is `false` until they are; asked for something else
        /// meanwhile, that thread stops at its next step and the new is begun.
        /// Always `true` where none are made off the frame (`off_the_frame`).
        pub fn programs_ready(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, want: Want) -> bool {
            let want = want.drawn();
            if !want.lit && !want.water && !want.storm || !off_the_frame(device) {
                return true;
            }
            if let Some(j) = self.ahead.job.take_if(|j| j.over.load(Ordering::Acquire)) {
                if !j.stop.load(Ordering::Relaxed) {
                    self.ahead.made.push(j.want);
                }
            }
            if self.ahead.made.iter().any(|m| m.has(&want)) {
                return true;
            }
            if let Some(j) = &self.ahead.job {
                if !j.want.has(&want) {
                    j.stop.store(true, Ordering::Relaxed);
                }
                return false;
            }
            let parts = Parts {
                device: device.clone(),
                queue: queue.clone(),
                layouts: [&self.frame_layout, &self.material_layout, &self.palette_layout].map(Clone::clone),
                frame_buf: self.frame_buf.clone(),
                format: self.format,
                first: self.first_wanted,
            };
            let (stop, over) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
            AT_WORK.fetch_add(1, Ordering::AcqRel);
            let (at_work, stopped) = (AtWork(over.clone()), stop.clone());
            let hand = self.ahead.keep.hand();
            let spawned = std::thread::Builder::new().name("drawing programs".into()).stack_size(16 << 20).spawn(move || {
                let at_work = at_work;
                MAKING.set(Some(want));
                make(&parts, want, &stopped, hand);
                drop(at_work);
            });
            if spawned.is_err() {
                // no thread to be had: the frame makes them
                self.ahead.made.push(want);
                return true;
            }
            self.ahead.job = Some(Job { want, stop, over });
            false
        }
    }

    /// `want`'s pipelines made and kept for the renderer, in the order it makes
    /// its own (what holds them is thrown away: its maps have no size). What
    /// the device refuses here is only said, and nothing kept: the renderer
    /// makes its own, whose refusal is what counts.
    fn make(p: &Parts, want: Want, stop: &AtomicBool, hand: Hand) {
        let began = Instant::now();
        hand.begin();
        let device = &p.device;
        let scopes = [wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Internal, wgpu::ErrorFilter::Validation].map(|f| device.push_error_scope(f));
        let on = || !stop.load(Ordering::Relaxed) && !ENDING.load(Ordering::Relaxed) && !crate::device_lost(device);
        let layouts = [&p.layouts[0], &p.layouts[1], &p.layouts[2]];
        let water = (want.water && on()).then(|| water::Water::new(device, &p.queue, &p.frame_buf, [layouts[1], layouts[2]], p.format));
        let lit = (want.lit && on()).then(|| lit::Lit::new(device, layouts, p.format));
        let sun = lit.as_ref().filter(|_| want.sun && on()).and_then(|l| sunshadow::Sun::new(device, layouts, &p.frame_buf, l, p.format, want.traced));
        // with the sun's shadows traced the lights' are too (`lamps_traced`)
        let maps = want.points && !sun.as_ref().is_some_and(|s| s.traced());
        let points = lit.as_ref().filter(|_| maps && on()).and_then(|l| lightshadow::Points::new(device, layouts, l, sun.as_ref(), p.format));
        if water.is_some() && on() {
            // (and from under it)
            crate::undersea::Undersea::new(device, p.format);
        }
        if let Some(w) = &water {
            for k in 0..4 {
                if on() {
                    w.over_lighting(device, k, [layouts[1], layouts[2]], lit.as_ref(), sun.as_ref(), points.as_ref());
                }
            }
        }
        if lit.is_some() && p.first && on() {
            crate::depthfirst::DepthFirst::new(device, layouts, true, p.format);
        }
        if want.storm && on() {
            tempest::Tempest::new(p.format).make(device, &p.queue, layouts, sun.as_ref());
        }
        let whole = on();
        let mut refused = None;
        for s in scopes.into_iter().rev() {
            // (wgpu's own backends answer a scope at once)
            let mut said = std::pin::pin!(s.pop());
            if let std::task::Poll::Ready(Some(e)) = said.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
                refused.get_or_insert_with(|| e.to_string().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect::<String>());
            }
        }
        hand.over(refused.is_none());
        eprintln!(
            "graphics: the lighting's, the water's and the storms' drawing programs {} ahead of their use ({:.0?}){}",
            if whole { "compiled" } else { "left" },
            began.elapsed(),
            refused.as_ref().map(|e| format!(", refused: {e}")).unwrap_or_default()
        );
        *ERROR.lock().unwrap_or_else(|e| e.into_inner()) = refused;
    }

    /// What the device refused of the last ones made ahead, if anything.
    pub fn error() -> Option<String> {
        ERROR.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Whether a thread is at it (`finish` has it to wait for).
    pub fn at_work() -> bool {
        AT_WORK.load(Ordering::Acquire) > 0
    }

    /// The program ends: no more is begun, and a thread still at it is waited
    /// for (up to 10 s: a pipeline or two).
    pub fn finish() {
        ENDING.store(true, Ordering::Relaxed);
        let deadline = Instant::now() + Duration::from_secs(10);
        while at_work() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Want;
    use crate::rt::{Dark, Gi, GiMode};

    #[test]
    fn what_was_made_covers_what_takes_no_more() {
        let all = Want { lit: true, sun: true, points: true, water: true, ..Want::default() };
        for less in [
            Want { water: false, ..all },
            Want { sun: false, ..all },
            Want { points: false, ..all },
            Want { sun: false, points: false, ..all },
            Want { lit: false, ..all }.drawn(),
        ] {
            assert!(all.has(&less) && !less.has(&all), "{less:?}");
        }
        // traced: a sun of its own, and no maps of the lights' made
        let traced = Want { traced: true, ..all };
        assert!(!all.has(&traced) && !traced.has(&all));
        assert!(traced.has(&Want { points: false, ..traced }) && Want { points: false, ..traced }.has(&traced));
        assert!(!traced.has(&Want { sun: false, traced: false, ..all }));
        // Traced Light: by its way, never its knobs
        let sky = Want { gi: Some(Gi::with(GiMode::Sky)), ..traced };
        let bounce = |d| Want { gi: Some(Gi::with(GiMode::Bounce).dark(d)), ..traced };
        assert!(!traced.has(&sky) && !sky.has(&traced) && !sky.has(&bounce(Dark::Fill)));
        assert!(bounce(Dark::Fill).has(&bounce(Dark::Torches)));
        assert!(!traced.has(&Want { reflect: true, ..traced }));
    }

    #[test]
    fn what_is_not_drawn_asks_for_nothing() {
        let off = Want { sun: true, points: true, traced: true, gi: Some(Gi::with(GiMode::Sky)), reflect: true, ..Want::default() };
        assert_eq!(off.drawn(), Want::default());
        // no sun's shadows: nothing traced, the water's rays with it
        let no_sun = Want { lit: true, points: true, traced: true, gi: Some(Gi::with(GiMode::Sky)), reflect: true, water: true, ..Want::default() };
        assert_eq!(no_sun.drawn(), Want { lit: true, points: true, water: true, ..Want::default() });
        // a traced reflection is the water's
        let dry = Want { lit: true, sun: true, traced: true, reflect: true, ..Want::default() };
        assert_eq!(dry.drawn(), Want { reflect: false, ..dry });
    }
}
