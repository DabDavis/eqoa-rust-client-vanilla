//! The world let go off the window's thread as play ends.
//!
//! What a world leaves is some 300 MB in very many small pieces, its collision
//! most of them, and freeing it touches every one. With the program's memory
//! out on the disk (the computer slept with the game up, or ran short) each is
//! read back first, and the window stands still for as long: over a minute on a
//! player's laptop whose connection had ended meanwhile, until the freeze watch
//! started the game again (Live petition 8415). So the big parts go to a thread
//! of their own ([`let_go`]) and the game's screens come up at once.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant};

/// Those threads still at work ([`at_work`]).
#[cfg(not(target_arch = "wasm32"))]
static AT_WORK: AtomicUsize = AtomicUsize::new(0);

/// One of them, from before its start to its end, a panic's or a refused start's
/// too.
#[cfg(not(target_arch = "wasm32"))]
struct Work;

#[cfg(not(target_arch = "wasm32"))]
impl Work {
    fn new() -> Work {
        AT_WORK.fetch_add(1, Ordering::AcqRel);
        Work
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Work {
    fn drop(&mut self) {
        AT_WORK.fetch_sub(1, Ordering::AcqRel);
    }
}

/// `what` dropped on a thread of its own, a tuple's parts in their order; here
/// where no thread starts. Its stack is the game's own size: what is dropped may
/// be nested as deep.
#[cfg(not(target_arch = "wasm32"))]
pub fn let_go<T: Send + 'static>(what: T) {
    let work = Work::new();
    let _ = std::thread::Builder::new().name("let go".into()).stack_size(16 << 20).spawn(move || {
        let _work = work;
        let t = Instant::now();
        drop(what);
        eprintln!("the world let go in {} ms, off the window's thread", t.elapsed().as_millis());
    });
}

/// A page has one thread, and none of its memory on a disk: dropped here.
#[cfg(target_arch = "wasm32")]
pub fn let_go<T>(what: T) {
    drop(what);
}

/// Whether any of them is still at work.
#[cfg(not(target_arch = "wasm32"))]
pub fn at_work() -> bool {
    AT_WORK.load(Ordering::Acquire) > 0
}

/// Waits for them, at most that long: the program's end, which no thread should
/// meet inside the graphics driver.
#[cfg(not(target_arch = "wasm32"))]
pub fn wait(most: Duration) {
    let t = Instant::now();
    while at_work() && t.elapsed() < most {
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex, mpsc};

    /// Dropped only once it is told to be, as a world whose memory is out on the
    /// disk is dropped slowly.
    struct Slow(mpsc::Receiver<()>, Arc<Mutex<Vec<&'static str>>>);
    impl Drop for Slow {
        fn drop(&mut self) {
            let _ = self.0.recv_timeout(Duration::from_secs(60));
            self.1.lock().unwrap().push("slow");
        }
    }

    struct Quick(Arc<Mutex<Vec<&'static str>>>);
    impl Drop for Quick {
        fn drop(&mut self) {
            self.0.lock().unwrap().push("quick");
        }
    }

    /// The one who lets go does not wait for it, and it goes, in its order; the
    /// program's end waits for it, but not for ever.
    #[test]
    fn what_is_let_go_is_dropped_without_a_wait() {
        let gone = Arc::new(Mutex::new(Vec::new()));
        let (go, wait_for) = mpsc::channel();
        let_go((Slow(wait_for, gone.clone()), Quick(gone.clone())));
        // here it is still held: this thread did not wait
        assert!(gone.lock().unwrap().is_empty() && at_work());
        let t = Instant::now();
        wait(Duration::from_millis(30));
        assert!(at_work() && t.elapsed() >= Duration::from_millis(30), "waited its time, and no longer");
        go.send(()).unwrap();
        wait(Duration::from_secs(60));
        assert!(!at_work());
        assert_eq!(*gone.lock().unwrap(), ["slow", "quick"]);
    }
}
