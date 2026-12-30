//! `thread_local!` for Android, all of a program's over one of the system's keys.
//!
//! On Android each of std's `thread_local!`s takes a `pthread_key_t` of its
//! own the first time any thread touches it, and bionic has 128 of them a
//! process (`PTHREAD_KEYS_MAX`), the libraries' among them. The one past the
//! last ends the program: "fatal runtime error: out of TLS keys, aborting".
//! The client had 133 on 2026-12-26 and 157 on 2026-12-30, so it closed by
//! itself in whatever a player did that touched one more.
//!
//! A crate that has any takes this macro in std's place there, once, at its root:
//!
//! ```ignore
//! #[cfg(target_os = "android")]
//! #[macro_use]
//! extern crate locals;
//! ```
//!
//! Every `thread_local!` in it then is a [`Local`], used as std's `LocalKey`
//! is (what of it the client uses). Written `std::thread_local!` it would
//! still be std's: the test in `tests/roots.rs` finds those, and a crate
//! without the lines above. Elsewhere nothing changes: std's take no key
//! there (Linux, Windows, a Mac), or there are no threads (a page).
//!
//! As std's: a value is made when its thread first asks for it, stays where it
//! is, and is dropped as the thread ends; asked for after that, `try_with`
//! says so and the others panic. Dropped in the order they were first touched.

#![cfg(unix)]

use std::cell::{Cell, RefCell, UnsafeCell};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// As std's macro.
#[macro_export]
macro_rules! thread_local {
    () => {};
    ($(#[$a:meta])* $v:vis static $n:ident: $t:ty = const $init:block $(; $($rest:tt)*)?) => {
        $crate::thread_local!(@one [$(#[$a])*] $v $n, $t, $init);
        $($crate::thread_local!($($rest)*);)?
    };
    ($(#[$a:meta])* $v:vis static $n:ident: $t:ty = $init:expr $(; $($rest:tt)*)?) => {
        $crate::thread_local!(@one [$(#[$a])*] $v $n, $t, $init);
        $($crate::thread_local!($($rest)*);)?
    };
    (@one [$(#[$a:meta])*] $v:vis $n:ident, $t:ty, $init:expr) => {
        $(#[$a])*
        $v static $n: $crate::Local<$t> = $crate::Local::new({
            fn init() -> $t {
                $init
            }
            init
        });
    };
}

/// A value a thread, as std's `LocalKey`.
pub struct Local<T: 'static> {
    /// Its place in each thread's table, from 1; 0 until it is first asked for.
    place: AtomicUsize,
    init: fn() -> T,
}

/// The thread has dropped the value: it is ending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gone;

/// A value in a table: the box it is in, and what drops that.
#[derive(Clone, Copy)]
enum Slot {
    Empty,
    Held(*mut (), unsafe fn(*mut ())),
    Dropped,
}

/// A thread's values.
#[derive(Default)]
struct Table {
    slots: Vec<Slot>,
    /// Their places in the order they were made.
    order: Vec<usize>,
}

/// The one key.
fn key() -> libc::pthread_key_t {
    static KEY: OnceLock<libc::pthread_key_t> = OnceLock::new();
    *KEY.get_or_init(|| {
        let mut k = 0;
        // SAFETY: `k` is written, `end` is a destructor of the shape asked for
        let r = unsafe { libc::pthread_key_create(&mut k, Some(end)) };
        assert_eq!(r, 0, "no key for the thread's values");
        k
    })
}

/// This thread's table, made at the first call.
fn table() -> *mut UnsafeCell<Table> {
    let k = key();
    // SAFETY: the key's value is null or what is set here, freed only in `end`
    unsafe {
        let t = libc::pthread_getspecific(k).cast::<UnsafeCell<Table>>();
        if !t.is_null() {
            return t;
        }
        let t = Box::into_raw(Box::<UnsafeCell<Table>>::default());
        let r = libc::pthread_setspecific(k, t.cast());
        assert_eq!(r, 0, "no room for the thread's values");
        t
    }
}

/// `f` on this thread's table. `f` calls nothing of anyone else's, so no other
/// borrow of the table is alive.
fn on_table<R>(f: impl FnOnce(&mut Table) -> R) -> R {
    // SAFETY: the thread's own, and borrowed once (above)
    unsafe { f(&mut *(*table()).get()) }
}

/// The thread ends: its values dropped, the table there meanwhile, since one
/// value's drop may ask for another's (or make it).
unsafe extern "C" fn end(t: *mut libc::c_void) {
    // SAFETY: `t` is the table `table` made; the system has set the key to null
    unsafe {
        libc::pthread_setspecific(key(), t);
        let mut at = 0;
        while let Some((value, drop)) = on_table(|t| {
            while let Some(&i) = t.order.get(at) {
                at += 1;
                if let Slot::Held(v, d) = std::mem::replace(&mut t.slots[i], Slot::Dropped) {
                    return Some((v, d));
                }
            }
            None
        }) {
            drop(value);
        }
        libc::pthread_setspecific(key(), std::ptr::null());
        std::mem::drop(Box::from_raw(t.cast::<UnsafeCell<Table>>()));
    }
}

unsafe fn drop_box<T>(v: *mut ()) {
    // SAFETY: made by `Box::into_raw` of a `Box<T>` in `Local::value`
    unsafe { drop(Box::from_raw(v.cast::<T>())) }
}

impl<T: 'static> Local<T> {
    #[doc(hidden)]
    pub const fn new(init: fn() -> T) -> Local<T> {
        Local { place: AtomicUsize::new(0), init }
    }

    fn place(&self) -> usize {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        match self.place.load(Ordering::Relaxed) {
            0 => {
                let mine = NEXT.fetch_add(1, Ordering::Relaxed);
                // (another thread's first: its place, and this one stays empty)
                self.place.compare_exchange(0, mine, Ordering::Relaxed, Ordering::Relaxed).map_or_else(|other| other, |_| mine)
            }
            p => p,
        }
    }

    fn value(&'static self) -> Result<*mut T, Gone> {
        let p = self.place();
        let slot = |t: &mut Table| t.slots.get(p).copied().unwrap_or(Slot::Empty);
        match on_table(slot) {
            Slot::Held(v, _) => return Ok(v.cast()),
            Slot::Dropped => return Err(Gone),
            Slot::Empty => {}
        }
        // no borrow of the table here: `init` may ask for others
        let new = Box::new((self.init)());
        match on_table(slot) {
            Slot::Empty => {
                let v = Box::into_raw(new).cast::<()>();
                on_table(|t| {
                    if t.slots.len() <= p {
                        t.slots.resize(p + 1, Slot::Empty);
                    }
                    t.slots[p] = Slot::Held(v, drop_box::<T>);
                    t.order.push(p);
                });
                Ok(v.cast())
            }
            // `init` asked for this very one: that one stays, it may be lent
            Slot::Held(v, _) => Ok(v.cast()),
            Slot::Dropped => Err(Gone),
        }
    }

    pub fn try_with<R>(&'static self, f: impl FnOnce(&T) -> R) -> Result<R, Gone> {
        // SAFETY: in its box until the thread ends, and lent only shared; `f`
        // cannot keep it, nor hand it to a thread `T` may not go to
        self.value().map(|v| f(unsafe { &*v }))
    }

    #[track_caller]
    pub fn with<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        self.try_with(f).expect("a thread's value asked for after it was dropped")
    }
}

impl<T: 'static> Local<Cell<T>> {
    #[track_caller]
    pub fn set(&'static self, v: T) {
        self.with(|c| c.set(v))
    }

    #[track_caller]
    pub fn get(&'static self) -> T
    where
        T: Copy,
    {
        self.with(Cell::get)
    }

    #[track_caller]
    pub fn take(&'static self) -> T
    where
        T: Default,
    {
        self.with(Cell::take)
    }

    #[track_caller]
    pub fn replace(&'static self, v: T) -> T {
        self.with(|c| c.replace(v))
    }
}

impl<T: 'static> Local<RefCell<T>> {
    #[track_caller]
    pub fn with_borrow<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        self.with(|c| f(&c.borrow()))
    }

    #[track_caller]
    pub fn with_borrow_mut<R>(&'static self, f: impl FnOnce(&mut T) -> R) -> R {
        self.with(|c| f(&mut c.borrow_mut()))
    }

    #[track_caller]
    pub fn set(&'static self, v: T) {
        self.with(|c| *c.borrow_mut() = v)
    }

    #[track_caller]
    pub fn take(&'static self) -> T
    where
        T: Default,
    {
        self.with(RefCell::take)
    }

    #[track_caller]
    pub fn replace(&'static self, v: T) -> T {
        self.with(|c| c.replace(v))
    }
}
