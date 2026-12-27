//! A freeze: the game's thread gone into one call from the event loop and not
//! come back. A stall's line (`stall`) is said by the frame after it, and a
//! freeze has no frame after it: the window stops answering, the player closes
//! it, and nothing is left to look at (Live petitions 6267, 7329 and 7464:
//! three stops within half a unit of one another on Neriak's bridge, on
//! Windows, "it doesnt close just stops responding").
//!
//! A thread of its own looks once a second (`start`). A call still under way
//! after [`FROZEN`] looks in a row, once a frame of the world has been drawn,
//! is written as a crash report (`crashfile`), which goes where a crash's does
//! at the next start and login: which call it is, the last phase its frame
//! finished and what it was at (`doing`), whether it waits for the sound's
//! driver, the disc's read under way. [`STILL`] looks in, it is written again,
//! with how far the driver had run on meanwhile. The game coming back takes
//! the report away and the log says how long it stood: the stall's line says
//! the rest.
//!
//! Looks are counted, not the clock: a computer put to sleep stops this
//! thread as it stops the game's. A window of the desktop's the game waits on
//! (the disc's file dialog, a message box) is no freeze (`resting`).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// Looks, a second apart, at one call before it is taken as frozen. A player
/// closes a window that does not answer within a few seconds of it.
const FROZEN: u32 = 8;
/// Looks after which it is written once more, with what moved meanwhile.
const STILL: u32 = 30;

/// Where the game's thread is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    /// the call from the event loop
    call: &'static str,
    /// the last phase its frame finished (`viewer::Perf`'s names)
    passed: &'static str,
    /// what it is at, where that can wait on something outside the game
    doing: &'static str,
}

/// The calls so far, begun and ended: odd while one is under way.
static CALLS: AtomicU64 = AtomicU64::new(0);
static PLACE: Mutex<Place> = Mutex::new(Place { call: "", passed: "", doing: "" });
/// A frame of the world has been drawn.
static IN_WORLD: AtomicBool = AtomicBool::new(false);
/// The desktop's windows the game waits on now (`resting`).
static RESTING: AtomicU32 = AtomicU32::new(0);

fn place() -> std::sync::MutexGuard<'static, Place> {
    PLACE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A call from the event loop begins.
pub fn enter(call: &'static str) {
    *place() = Place { call, ..Place::default() };
    CALLS.fetch_or(1, Ordering::Relaxed);
}

/// The call ends.
pub fn leave() {
    let n = CALLS.load(Ordering::Relaxed);
    CALLS.store((n | 1) + 1, Ordering::Relaxed);
}

/// The frame under way finished `phase`.
pub fn passed(phase: &'static str) {
    let mut p = place();
    p.passed = phase;
    p.doing = "";
}

/// The game's thread goes into something outside the game that may not come
/// back: the graphics driver's calls. Until the next phase or `doing`.
pub fn doing(what: &'static str) {
    place().doing = what;
}

/// A frame of the world was drawn: from now a call that does not come back is
/// a freeze.
pub fn in_world() {
    if !IN_WORLD.load(Ordering::Relaxed) {
        IN_WORLD.store(true, Ordering::Relaxed);
    }
    #[cfg(not(target_arch = "wasm32"))]
    stand_test();
}

/// `EQOA_FREEZE_TEST=<at>,<for>`: the game's thread stands for `<for>` ms at
/// the end of a frame, `<at>` ms after the first frame of the world, once a
/// run.
#[cfg(not(target_arch = "wasm32"))]
fn stand_test() {
    static AT: std::sync::OnceLock<Option<(std::time::Instant, Duration)>> = std::sync::OnceLock::new();
    static DONE: AtomicBool = AtomicBool::new(false);
    let at = AT.get_or_init(|| {
        let spec = std::env::var("EQOA_FREEZE_TEST").ok()?;
        let (at, long) = spec.split_once(',')?;
        Some((std::time::Instant::now() + Duration::from_millis(at.parse().ok()?), Duration::from_millis(long.parse().ok()?)))
    });
    if let Some((at, long)) = at
        && std::time::Instant::now() >= *at
        && !DONE.swap(true, Ordering::Relaxed)
    {
        doing("EQOA_FREEZE_TEST");
        std::thread::sleep(*long);
    }
}

/// While it lives the game waits on a window of the desktop's: no freeze.
pub struct Resting(());

pub fn resting() -> Resting {
    RESTING.fetch_add(1, Ordering::Relaxed);
    Resting(())
}

impl Drop for Resting {
    fn drop(&mut self) {
        RESTING.fetch_sub(1, Ordering::Relaxed);
    }
}

/// What a look finds.
#[derive(Debug, PartialEq)]
enum Seen {
    Nothing,
    /// the call has stood this many looks: write it (the first time, and once
    /// more)
    Write(u32),
    /// the call written has ended, after this many looks
    Back(u32),
}

/// The looks so far at the call under way.
#[derive(Debug, Default)]
struct Looks {
    /// the call last seen under way, and the looks it has stood
    call: u64,
    stood: u32,
    /// a report of it is written
    written: bool,
}

impl Looks {
    /// A look: `calls` as `CALLS` stands, `watched` whether a call that does
    /// not come back is a freeze now.
    fn look(&mut self, calls: u64, watched: bool) -> Seen {
        if calls & 1 == 1 && calls == self.call && watched {
            self.stood += 1;
            if self.stood == FROZEN || self.stood == STILL {
                self.written = true;
                return Seen::Write(self.stood);
            }
            return Seen::Nothing;
        }
        let was = std::mem::replace(self, Looks { call: calls, stood: 0, written: false });
        if was.written { Seen::Back(was.stood) } else { Seen::Nothing }
    }
}

/// The report's words after "panic: ": what a player and a GM read first.
fn words(p: &Place, looks: u32) -> String {
    let mut s = format!("the game stood still {looks} s in {}", if p.call.is_empty() { "a call" } else { p.call });
    if !p.passed.is_empty() {
        s += &format!(", after its frame's {:?}", p.passed);
    }
    if !p.doing.is_empty() {
        s += &format!(", at {}", p.doing);
    }
    s
}

/// The sound's driver at a look: whether the game's thread waits for it, how
/// often it has asked, whether it mixes now and the steps it has made.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Sound {
    pub waiting: bool,
    pub asked: u64,
    pub mixing: bool,
    pub steps: u64,
}

#[cfg(not(target_arch = "wasm32"))]
fn sound_line(first: &Sound, now: &Sound) -> String {
    format!(
        "the game's thread {}, {} asks meanwhile; its driver {}, {} steps meanwhile",
        if now.waiting { "waits for its lock" } else { "does not wait for its lock" },
        now.asked.saturating_sub(first.asked),
        if now.mixing { "mixes" } else { "does not mix" },
        now.steps.saturating_sub(first.steps)
    )
}

/// The watch, on a thread of its own from the game's start.
#[cfg(not(target_arch = "wasm32"))]
pub fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = std::thread::Builder::new().name("freeze".into()).spawn(watch);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn watch() {
    let mut looks = Looks::default();
    let mut file: Option<std::path::PathBuf> = None;
    let mut first = Sound::default();
    let mut said = String::new();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let watched = IN_WORLD.load(Ordering::Relaxed) && RESTING.load(Ordering::Relaxed) == 0;
        let calls = CALLS.load(Ordering::Relaxed);
        if calls & 1 == 0 || calls != looks.call {
            first = crate::audio::sound_now();
        }
        match looks.look(calls, watched) {
            Seen::Nothing => {}
            // no word of it on the log's pipe before the file is written: the
            // log may be what the game waits on
            Seen::Write(n) => {
                let Ok(p) = PLACE.try_lock().map(|p| *p) else { continue };
                said = words(&p, n);
                let sound = sound_line(&first, &crate::audio::sound_now());
                let disc = crate::stall::disc::going().map_or("no read under way".to_string(), |(what, d)| format!("{} read for {} ms, still under way", what.name(), d.as_millis()));
                file = crate::logfile::keep_freeze(&said, &[("sound", sound), ("disc", disc)], file.as_deref());
            }
            Seen::Back(n) => {
                if let Some(f) = file.take() {
                    crate::crashfile::let_go(&f);
                }
                crate::say(&format!("freeze: {said}; it came back after {n} s"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call that stands is written at its eighth look and once more at its
    /// thirtieth, and its end is said with how long it stood. The controls:
    /// calls that end between looks, one not watched (no frame of the world
    /// yet, the file dialog up) and the loop's own wait are never written.
    #[test]
    fn a_call_that_stands_is_written() {
        let mut l = Looks::default();
        // a call a look, each ended by the next: 1, 3, 5...
        for k in 0..60 {
            assert_eq!(l.look(2 * k + 1, true), Seen::Nothing);
        }
        // the loop waiting for an event (an even count) for a minute
        for _ in 0..60 {
            assert_eq!(l.look(200, true), Seen::Nothing);
        }
        // one call, and it stands
        let mut wrote = Vec::new();
        for k in 0..=40 {
            match l.look(201, true) {
                Seen::Write(n) => wrote.push((k, n)),
                s => assert_eq!(s, Seen::Nothing),
            }
        }
        assert_eq!(wrote, [(FROZEN, FROZEN), (STILL, STILL)]);
        assert_eq!(l.look(202, true), Seen::Back(40));
        assert_eq!(l.look(202, true), Seen::Nothing);
        // not watched: however long
        for _ in 0..100 {
            assert_eq!(l.look(203, false), Seen::Nothing);
        }
        // and one that ended before it was written says nothing
        for _ in 0..FROZEN {
            assert_eq!(l.look(205, true), Seen::Nothing);
        }
        assert_eq!(l.look(206, true), Seen::Nothing);
    }

    /// The count is odd inside a call and even outside, one call after another,
    /// and a call never entered (`leave` alone) leaves it even.
    #[test]
    fn calls_count_in_and_out() {
        let n = CALLS.load(Ordering::Relaxed);
        enter("a test");
        let inside = CALLS.load(Ordering::Relaxed);
        assert_eq!(inside & 1, 1, "{n} {inside}");
        passed("walk");
        doing("the picture shown");
        assert_eq!(*place(), Place { call: "a test", passed: "walk", doing: "the picture shown" });
        passed("play");
        assert_eq!(place().doing, "", "the next phase is past it");
        leave();
        let out = CALLS.load(Ordering::Relaxed);
        assert!(out & 1 == 0 && out > inside, "{inside} {out}");
    }

    /// The report's line names the call, the phase before and what it was at.
    #[test]
    fn a_freeze_names_its_place() {
        let p = Place { call: "a frame", passed: "flora", doing: "the window's next picture" };
        assert_eq!(words(&p, 8), "the game stood still 8 s in a frame, after its frame's \"flora\", at the window's next picture");
        assert_eq!(words(&Place { call: "a key", ..Default::default() }, 30), "the game stood still 30 s in a key");
    }
}
