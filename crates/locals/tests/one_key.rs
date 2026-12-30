//! `locals` does as std's `thread_local!`, over one key.
#![cfg(unix)]

use std::cell::{Cell, RefCell};
use std::sync::Mutex;

/// The tests count the process's keys: one at a time.
static ALONE: Mutex<()> = Mutex::new(());

/// How many more keys the system would give.
fn keys_left() -> usize {
    let mut got = Vec::new();
    let mut k = 0;
    while unsafe { libc::pthread_key_create(&mut k, None) } == 0 {
        got.push(k);
    }
    got.iter().for_each(|&k| assert_eq!(unsafe { libc::pthread_key_delete(k) }, 0));
    got.len()
}

macro_rules! many {
    ($($n:ident)*) => { locals::thread_local! { $(static $n: Cell<u32> = const { Cell::new(7) };)* } const ALL: &[&locals::Local<Cell<u32>>] = &[$(&$n),*]; };
}
many!(A0 A1 A2 A3 A4 A5 A6 A7 A8 A9 B0 B1 B2 B3 B4 B5 B6 B7 B8 B9);

#[test]
fn however_many_there_are_they_take_one_key() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    A0.set(1);
    let before = keys_left();
    ALL.iter().for_each(|l| l.set(l.get() + 1));
    assert_eq!(keys_left(), before);
    assert_eq!((A0.get(), B9.get()), (2, 8));
    // the control: a key each is seen
    let mut k = 0;
    assert_eq!(unsafe { libc::pthread_key_create(&mut k, None) }, 0);
    assert_eq!(keys_left(), before - 1);
    unsafe { libc::pthread_key_delete(k) };
}

static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Says(&'static str);
impl Drop for Says {
    fn drop(&mut self) {
        // another's value, still there or made now, and its own, gone
        let other = LATE.try_with(|l| l.get());
        let own = FIRST.try_with(|_| ()).is_ok();
        SAID.lock().unwrap().push(format!("{} {other:?} {own}", self.0));
    }
}

locals::thread_local! {
    /// (a doc comment, and one with no const)
    static FIRST: Says = Says("first");
    pub(crate) static SECOND: RefCell<Vec<Says>> = RefCell::new(vec![Says("second")]);
    static LATE: Cell<u32> = const { Cell::new(5) };
    static NESTED: u32 = LATE.with(|l| l.get()) + 1;
    #[allow(dead_code)]
    static ITSELF: Cell<u32> = { let n = DEPTH.get(); DEPTH.set(n + 1); if n == 0 { ITSELF.set(40) } Cell::new(n) };
    static DEPTH: Cell<u32> = const { Cell::new(0) }
}

#[test]
fn each_thread_has_its_own_and_drops_them_as_it_ends() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    LATE.set(9);
    std::thread::spawn(|| {
        FIRST.with(|_| ());
        SECOND.with_borrow_mut(|v| v.push(Says("pushed")));
        assert_eq!(NESTED.with(|n| *n), 6, "this thread's own");
    })
    .join()
    .unwrap();
    assert_eq!(*SAID.lock().unwrap(), ["first Ok(5) false", "second Ok(5) false", "pushed Ok(5) false"]);
    assert_eq!(LATE.replace(1), 9);
    assert_eq!(LATE.take(), 1);
}

#[test]
fn one_whose_making_asks_for_itself_keeps_the_one_it_lent() {
    std::thread::spawn(|| assert_eq!(ITSELF.get(), 40)).join().unwrap();
}

#[test]
fn threads_that_ask_first_at_once_agree() {
    locals::thread_local! { static N: Cell<usize> = const { Cell::new(0) }; static M: Cell<usize> = const { Cell::new(0) }; }
    let go = std::sync::Barrier::new(16);
    std::thread::scope(|s| {
        for i in 0..16 {
            let go = &go;
            s.spawn(move || {
                go.wait();
                for k in 0..1000 {
                    N.set(N.get() + i);
                    M.set(M.get() + 1);
                    assert_eq!((N.get(), M.get()), (i * (k + 1), k + 1));
                }
            });
        }
    });
}
