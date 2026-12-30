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
//! driver, the disc's read under way, the graphics lost before it and why
//! (`gpulost::story`), and then the calls the game's thread is
//! in and whether it waits or runs (`stackof`; the first of these reports a
//! player's client wrote, Live 7583, named a part of the frame and nothing in
//! it). [`STILL`] looks in, it is written again, with how far the driver had
//! run on meanwhile. The game coming back takes the report away and the log
//! says how long it stood: the stall's line says the rest.
//!
//! [`GONE`] looks in, on Windows, a game that stands for good
//! ([`Stands::for_good`]: its thread in the graphics driver at every look, or
//! waiting in the same calls all the while, at the same thing) is started again in its place
//! (`gpulost::relaunch`), this thread ending the program: a graphics driver
//! that stops answers no call, the one that makes the graphics again after a
//! loss among them, and both windows a player had open stood dead until they
//! were closed by hand (Live 7583 and 7589: twice in an hour, one in the
//! frame's present, the other in the loss's recovery). The server lets a
//! silent client's character go after a minute, so nothing of the run is left
//! to come back to by then.
//!
//! Looks are counted, not the clock: a computer put to sleep stops this
//! thread as it stops the game's. A window of the desktop's the game waits on
//! (the disc's file dialog, a message box) is no freeze (`resting`).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use web_time::Instant;

/// Looks, a second apart, at one call before it is taken as frozen. A player
/// closes a window that does not answer within a few seconds of it.
const FROZEN: u32 = 8;
/// Looks after which it is written once more, with what moved meanwhile.
const STILL: u32 = 30;
/// Looks after which it is written a last time, and a game that stands for
/// good is started again (`start_again`).
const GONE: u32 = 60;
/// Between the two looks a report takes at the game's thread.
#[cfg(not(target_arch = "wasm32"))]
const BETWEEN: Duration = Duration::from_millis(500);
/// The longest a report waits for them: a thread deep in a driver may never
/// let itself be looked at.
#[cfg(not(target_arch = "wasm32"))]
const LOOK_MOST: Duration = Duration::from_secs(10);
/// The most calls a report says; and how many of the first of those that are
/// not sure to be under way (`stackof`), after which only the game's own are.
#[cfg(not(target_arch = "wasm32"))]
const CALLS_SAID: usize = 120;
#[cfg(not(target_arch = "wasm32"))]
const LEFT_SAID: usize = 40;

/// Where the game's thread is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    /// the call from the event loop
    call: &'static str,
    /// the last phase its frame finished (`viewer::Perf`'s names)
    passed: &'static str,
    /// what it is at, where that can wait on something outside the game
    doing: &'static str,
    /// and which one of those
    of: Of,
}

/// Which one of what the game's thread is at: kept as it is, and put into
/// words only when a report is written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Of {
    #[default]
    Nothing,
    /// a message's opcode, a model's id
    Number(u32),
    /// a zone's place in its world
    Index(usize),
    /// a name's first letters, zeros after it
    Name([u8; 24]),
}

impl Of {
    /// A message of the server's: its opcode where it carries one, else its
    /// name.
    pub fn message(e: &net::session::Event) -> Of {
        match e {
            net::session::Event::Opcode { op, .. } => Of::Number(*op as u32),
            e => Of::Name(first_word(e)),
        }
    }
}

impl std::fmt::Display for Of {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Of::Nothing => Ok(()),
            Of::Number(n) => write!(f, " {n:#06x}"),
            Of::Index(n) => write!(f, " {n}"),
            Of::Name(n) => write!(f, " {}", String::from_utf8_lossy(n).trim_end_matches('\0')),
        }
    }
}

/// The first word `{:?}` says of `d`, an enum's variant's name: what it
/// carries is not written out (every message of every frame is asked).
fn first_word(d: &dyn std::fmt::Debug) -> [u8; 24] {
    struct First([u8; 24]);
    impl std::fmt::Write for First {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            for (to, b) in self.0.iter_mut().zip(s.bytes().take_while(u8::is_ascii_alphanumeric)) {
                *to = b;
            }
            // no more of it
            Err(std::fmt::Error)
        }
    }
    let mut w = First([0; 24]);
    let _ = std::fmt::write(&mut w, format_args!("{d:?}"));
    w.0
}

/// The calls so far, begun and ended: odd while one is under way.
static CALLS: AtomicU64 = AtomicU64::new(0);
static PLACE: Mutex<Place> = Mutex::new(Place { call: "", passed: "", doing: "", of: Of::Nothing });
/// How long the game's thread has been at things ([`longest`]).
static SPENT: Mutex<Spent> = Mutex::new(Spent { since: None, most: None });
/// The game's thread, by the system's number (`stackof`); 0 before its first
/// call.
static THREAD: AtomicU32 = AtomicU32::new(0);
/// A frame of the world has been drawn.
static IN_WORLD: AtomicBool = AtomicBool::new(false);
/// The desktop's windows the game waits on now (`resting`).
static RESTING: AtomicU32 = AtomicU32::new(0);

fn place() -> std::sync::MutexGuard<'static, Place> {
    PLACE.lock().unwrap_or_else(|e| e.into_inner())
}

/// One thing the game's thread was at (`doing`), and for how long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub took: Duration,
    doing: &'static str,
    of: Of,
}

impl At {
    #[cfg(test)]
    pub fn test(took: Duration, doing: &'static str, of: Of) -> At {
        At { took, doing, of }
    }
}

impl std::fmt::Display for At {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}{} {} ms", self.doing, self.of, self.took.as_millis())
    }
}

struct Spent {
    /// when what it is at began
    since: Option<Instant>,
    /// the longest of those over
    most: Option<At>,
}

/// What `p` says the game's thread is at is over, and the next begins.
fn over(p: &Place) {
    let now = Instant::now();
    let mut s = SPENT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(took) = s.since.replace(now).map(|t| now.saturating_duration_since(t))
        && !p.doing.is_empty()
        && s.most.is_none_or(|m| took > m.took)
    {
        s.most = Some(At { took, doing: p.doing, of: p.of });
    }
}

/// The longest the game's thread was at one thing since this was last asked:
/// a frame asks as it begins and as it ends, and a stall's line says it
/// (`stall`). The stall names the part of the frame its time went in, and a
/// part is many things; a page has no thread to look at the game's from, so
/// there this is all that is known of a freeze (Live 7603: 13.8 s in a part
/// that lays the characters' shadows, their footprints and gives both to the
/// graphics card).
pub fn longest() -> Option<At> {
    SPENT.lock().unwrap_or_else(|e| e.into_inner()).most.take()
}

/// A call from the event loop begins.
pub fn enter(call: &'static str) {
    if THREAD.load(Ordering::Relaxed) == 0
        && let Some(t) = stackof::this()
    {
        THREAD.store(t.0, Ordering::Relaxed);
    }
    *place() = Place { call, ..Place::default() };
    // (the wait for this call was the loop's, not the last thing's)
    SPENT.lock().unwrap_or_else(|e| e.into_inner()).since = Some(Instant::now());
    CALLS.fetch_or(1, Ordering::Relaxed);
}

/// The call ends.
pub fn leave() {
    over(&place());
    let n = CALLS.load(Ordering::Relaxed);
    CALLS.store((n | 1) + 1, Ordering::Relaxed);
}

/// The frame under way finished `phase`.
pub fn passed(phase: &'static str) {
    let mut p = place();
    over(&p);
    *p = Place { call: p.call, passed: phase, ..Place::default() };
}

/// The game's thread goes into something that may not come back: what is
/// outside the game (the graphics driver's calls), and the parts of its frame
/// that call it. Until the next phase or `doing`.
pub fn doing(what: &'static str) {
    doing_one(what, Of::Nothing);
}

/// [`doing`], and which one of them.
pub fn doing_one(what: &'static str, of: Of) {
    let mut p = place();
    over(&p);
    (p.doing, p.of) = (what, of);
}

/// A frame of the world was drawn: from now a call that does not come back is
/// a freeze.
pub fn in_world() {
    if !IN_WORLD.load(Ordering::Relaxed) {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = since::WORLD.set(std::time::Instant::now());
        IN_WORLD.store(true, Ordering::Relaxed);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        stand_test();
        crate::lastwords::end_test();
    }
}

/// When the watch began, and the first frame of the world.
#[cfg(not(target_arch = "wasm32"))]
pub mod since {
    use std::sync::OnceLock;
    use std::time::Instant;

    pub(super) static START: OnceLock<Instant> = OnceLock::new();
    pub(super) static WORLD: OnceLock<Instant> = OnceLock::new();

    /// How long the game has run, and the world been up.
    pub fn line() -> String {
        let s = |at: &OnceLock<Instant>| at.get().map_or(0, |t| t.elapsed().as_secs());
        format!("{} s, the world up for {} s of them", s(&START), s(&WORLD))
    }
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
    /// the call has stood this many looks: write it (the first time, once
    /// more, and a last time)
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
            if [FROZEN, STILL, GONE].contains(&self.stood) {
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
    format!("the game stood still {looks} s in {}", within_call(p))
}

/// The call the game's thread is in, the phase before and what it is at.
fn within_call(p: &Place) -> String {
    let mut s = if p.call.is_empty() { "a call" } else { p.call }.to_string();
    if !p.passed.is_empty() {
        s += &format!(", after its frame's {:?}", p.passed);
    }
    if !p.doing.is_empty() {
        s += &format!(", at {}{}", p.doing, p.of);
    }
    s
}

/// Where the game's thread is now, for the report of a program that ends
/// (`lastwords`): "in a frame, after its frame's "flora"". None where it is
/// being written this moment.
#[cfg(not(target_arch = "wasm32"))]
pub fn place_now() -> Option<String> {
    Some(place_words(&*PLACE.try_lock().ok()?, CALLS.load(Ordering::Relaxed) & 1 == 1))
}

/// `under_way`: whether the call `p` names is, or the next is waited for.
#[cfg(not(target_arch = "wasm32"))]
fn place_words(p: &Place, under_way: bool) -> String {
    match (under_way, p.call) {
        (true, _) => format!("in {}", within_call(p)),
        (false, "") => "before the game's first call".to_string(),
        (false, last) => format!("between two calls, the last {last}"),
    }
}

/// Whether `t` is the game's thread.
#[cfg(not(target_arch = "wasm32"))]
pub fn is_the_games(t: stackof::Thread) -> bool {
    t.0 == THREAD.load(Ordering::Relaxed)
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

/// The game's thread as a report has it.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default)]
struct Stands {
    /// waits or runs, and in the same calls or not
    line: String,
    /// its calls, a line each
    stack: String,
    calls: Vec<stackof::Call>,
    /// it will not come back: it stands in the graphics driver, at both looks
    /// and at the report before, or waits in the calls it was in then
    for_good: bool,
}

/// The files Windows' graphics drivers and what calls them are loaded from,
/// by how their names begin: NVIDIA's, AMD's and Intel's, Vulkan's loader and
/// Direct3D's.
#[cfg(not(target_arch = "wasm32"))]
const GRAPHICS: [&str; 16] =
    ["nvoglv", "nvwgf2", "nvldumd", "nvd3dum", "nvapi", "amdvlk", "amdxc", "amdxx", "atidxx", "igvk", "igd1", "igxe", "igc64", "vulkan-1", "d3d12", "dxgi"];

#[cfg(not(target_arch = "wasm32"))]
fn graphics(module: &str) -> bool {
    let m = module.to_ascii_lowercase();
    GRAPHICS.iter().any(|g| m.starts_with(g))
}

/// A thread's calls as a report lists them, a line each.
#[cfg(not(target_arch = "wasm32"))]
pub fn calls_said(calls: &[stackof::Call]) -> String {
    let said = calls.iter().enumerate().filter(|(k, c)| c.sure || *k < LEFT_SAID || c.module == stackof::SELF);
    said.take(CALLS_SAID).map(|(k, c)| format!("{k:4}: {c}\n")).collect()
}

/// What two looks at the game's thread, [`BETWEEN`] apart, say of it, and
/// `before`, its calls in the report before this one. One that runs in the
/// same calls goes round in circles in them; one that waits waits for what
/// the innermost say.
#[cfg(not(target_arch = "wasm32"))]
fn stands(first: stackof::Seen, now: stackof::Seen, before: Option<&[stackof::Call]>) -> Stands {
    let mut line = match (first.cpu, now.cpu) {
        (Some(a), Some(b)) => {
            let spent = b.saturating_sub(a);
            format!("{}, {} ms on the processor in {}", if spent * 2 >= BETWEEN { "runs" } else { "waits" }, spent.as_millis(), BETWEEN.as_millis())
        }
        _ => "stands".to_string(),
    };
    if let Some(s) = &now.state {
        line += &format!(" (state {s})");
    }
    let mut stack = String::new();
    let mut for_good = false;
    if !now.calls.is_empty() {
        let same = first.calls == now.calls;
        let runs = matches!((first.cpu, now.cpu), (Some(a), Some(b)) if b.saturating_sub(a) * 2 >= BETWEEN);
        // one that was elsewhere at any of them is working through something: a
        // world being freed was in the driver at the last look alone, and was
        // ended for it (Live petition 8415)
        let driver = |calls: &[stackof::Call]| calls.iter().any(|c| c.sure && graphics(&c.module));
        let all_along = driver(&first.calls) && driver(&now.calls) && before.is_none_or(|b| b.is_empty() || driver(b));
        for_good = all_along || (same && !runs && before == Some(&now.calls[..]));
        line += if same { ", in the same calls both times" } else { ", in other calls the second time" };
        if let Some(b) = before.filter(|b| !b.is_empty()) {
            line += if b == now.calls { ", the first report's too" } else { ", not the first report's" };
        }
        if !same {
            stack += &format!("first:\n{}{} ms on:\n", calls_said(&first.calls), BETWEEN.as_millis());
        }
        stack += &calls_said(&now.calls);
    }
    Stands { line, stack, calls: now.calls, for_good }
}

/// The two looks. None where a thread cannot be looked at.
#[cfg(not(target_arch = "wasm32"))]
fn look_at_the_game(before: Option<&[stackof::Call]>) -> Option<Stands> {
    let t = stackof::Thread(Some(THREAD.load(Ordering::Relaxed)).filter(|&t| t != 0)?);
    let first = stackof::look(t)?;
    std::thread::sleep(BETWEEN);
    Some(stands(first, stackof::look(t)?, before))
}

/// What `f` finds on a thread of its own; None where it did not come back
/// within `most`.
#[cfg(not(target_arch = "wasm32"))]
pub fn within<T: Send + 'static>(most: Duration, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (to, from) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("freeze look".into()).spawn(move || drop(to.send(f()))).ok()?;
    from.recv_timeout(most).ok()
}

/// Whether a game that stands for good is started again here: Windows alone,
/// where both windows of Live 7589 stood. Not under Wine but for a test
/// (`EQOA_FREEZE_TEST`), nor on Linux: a hidden window's frame can wait there
/// for as long as it is hidden.
#[cfg(not(target_arch = "wasm32"))]
fn starts_again() -> bool {
    cfg!(windows) && crate::gpulost::settled() && (!crate::gpustart::under_wine() || std::env::var_os("EQOA_FREEZE_TEST").is_some())
}

/// The game started again in this one's place, and this program ended with
/// its thread where it stands. Comes back only where it did not start.
#[cfg(not(target_arch = "wasm32"))]
fn start_again(said: &str) {
    crate::logfile::last_lines(&[format!("[eqoa] freeze: {said}: the game starts again in its place")]);
    if crate::gpulost::relaunch() {
        // not `exit`: that has every library say goodbye first, the driver
        // that does not answer with them
        #[cfg(windows)]
        // SAFETY: this program's own handle
        unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
            TerminateProcess(GetCurrentProcess(), 1);
        }
    }
}

/// The watch, on a thread of its own from the game's start.
#[cfg(not(target_arch = "wasm32"))]
pub fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = since::START.set(std::time::Instant::now());
        let _ = std::thread::Builder::new().name("freeze".into()).spawn(watch);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn watch() {
    let mut looks = Looks::default();
    let mut file: Option<std::path::PathBuf> = None;
    let mut first = Sound::default();
    let mut said = String::new();
    // where it was and its calls at the report before, and what they said
    let mut before: Option<(Place, Vec<stackof::Call>)> = None;
    let mut stack = String::new();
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
                let reading = crate::stall::disc::going().is_some();
                let mut facts = vec![("ran", since::line()), ("sound", sound), ("disc", disc)];
                let lost = crate::gpulost::story();
                if !lost.is_empty() {
                    facts.push(("graphics", lost));
                }
                // the first is written before the game's thread is looked at:
                // whatever comes of that, this much is kept
                if file.is_none() {
                    file = crate::logfile::keep_stop("freeze", &said, &facts, "", None);
                    crate::logfile::say_stop("freeze", &said, &facts, "");
                }
                // the settings are read behind locks of their own, so they
                // are asked for where the game's thread is: not waited for
                if let Some(d) = within(LOOK_MOST, crate::bugnote::drawing_line) {
                    facts.push(("settings", d));
                }
                let calls = before.as_ref().map(|(_, c)| c.clone());
                let moved = before.as_ref().is_some_and(|(at, _)| *at != p);
                let mut for_good = false;
                match within(LOOK_MOST, move || look_at_the_game(calls.as_deref())) {
                    Some(Some(s)) => {
                        facts.push(("the game's thread", s.line));
                        for_good = s.for_good;
                        stack = s.stack;
                        before = Some((p, s.calls));
                    }
                    // a system that does not say
                    Some(None) => {}
                    None => {
                        facts.push(("the game's thread", format!("could not be looked at within {} s", LOOK_MOST.as_secs())));
                        for_good = true;
                        before = Some((p, before.take().map(|(_, c)| c).unwrap_or_default()));
                    }
                }
                let again = n == GONE && for_good && !moved && !reading && starts_again();
                if again {
                    facts.push(("after this", "the game started again by itself".into()));
                }
                file = crate::logfile::keep_stop("freeze", &said, &facts, &stack, file.as_deref());
                crate::logfile::say_stop("freeze", &said, &facts, &stack);
                if again {
                    start_again(&said);
                }
            }
            Seen::Back(n) => {
                (before, stack) = (None, String::new());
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

    /// A call that stands is written at its eighth look, once more at its
    /// thirtieth and a last time at its sixtieth, and its end is said with how
    /// long it stood. The controls:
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
        for k in 0..=70 {
            match l.look(201, true) {
                Seen::Write(n) => wrote.push((k, n)),
                s => assert_eq!(s, Seen::Nothing),
            }
        }
        assert_eq!(wrote, [(FROZEN, FROZEN), (STILL, STILL), (GONE, GONE)]);
        assert_eq!(l.look(202, true), Seen::Back(70));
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

    /// The tests that say where the game's thread is, one at a time.
    static ONE: Mutex<()> = Mutex::new(());

    /// The longest at one thing in a frame: of the things it was at, the one
    /// that took longest, with which one, until asked. The controls: the time
    /// between two calls is the loop's and no thing's, a phase's time past its
    /// last thing is none's, and it is asked once.
    #[test]
    fn the_longest_thing_of_a_frame_is_kept() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let nap = |ms| std::thread::sleep(Duration::from_millis(ms));
        // (another test's frame may say where it is at the same time: tried
        // again then)
        let tried = (0..20).any(|_| {
            longest();
            enter("a test");
            doing("the lamps lit");
            nap(5);
            doing_one("a zone built, zone", Of::Index(1530));
            nap(40);
            passed("zones");
            // the phase's own time, at nothing named
            nap(120);
            doing("the lamps lit");
            leave();
            // the loop's wait
            nap(120);
            enter("a test");
            let at = longest();
            leave();
            at.is_some_and(|a| {
                let ms = a.took.as_millis();
                (40..120).contains(&ms) && a.to_string() == format!("a zone built, zone 1530 {ms} ms") && longest().is_none()
            })
        });
        assert!(tried);
    }

    /// The count is odd inside a call and even outside, one call after another,
    /// and a call never entered (`leave` alone) leaves it even.
    #[test]
    fn calls_count_in_and_out() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let n = CALLS.load(Ordering::Relaxed);
        enter("a test");
        let inside = CALLS.load(Ordering::Relaxed);
        assert_eq!(inside & 1, 1, "{n} {inside}");
        passed("walk");
        doing("the picture shown");
        assert_eq!(*place(), Place { call: "a test", passed: "walk", doing: "the picture shown", of: Of::Nothing });
        doing_one("a creature made, model", Of::Number(7));
        assert_eq!(place().of, Of::Number(7));
        doing("the picture shown");
        assert_eq!(place().of, Of::Nothing, "which one goes with what");
        passed("play");
        assert_eq!(*place(), Place { call: "a test", passed: "play", ..Default::default() }, "the next phase is past it");
        leave();
        let out = CALLS.load(Ordering::Relaxed);
        assert!(out & 1 == 0 && out > inside, "{inside} {out}");
    }

    /// The report's line names the call, the phase before and what it was at.
    #[test]
    fn a_freeze_names_its_place() {
        let p = Place { call: "a frame", passed: "flora", doing: "the window's next picture", of: Of::Nothing };
        assert_eq!(words(&p, 8), "the game stood still 8 s in a frame, after its frame's \"flora\", at the window's next picture");
        let made = Place { call: "a frame", passed: "walk", doing: "a creature made, model", of: Of::Number(0x70D898C6) };
        assert_eq!(words(&made, 8), "the game stood still 8 s in a frame, after its frame's \"walk\", at a creature made, model 0x70d898c6");
        assert_eq!(words(&Place { call: "a key", ..Default::default() }, 30), "the game stood still 30 s in a key");
        // and as a program that ends says it
        assert_eq!(place_words(&p, true), "in a frame, after its frame's \"flora\", at the window's next picture");
        assert_eq!(place_words(&p, false), "between two calls, the last a frame");
        assert_eq!(place_words(&Place::default(), false), "before the game's first call");
    }

    /// A message is its opcode where it has one, else its name, with nothing
    /// of what it carries.
    #[test]
    fn a_message_is_named() {
        use net::session::Event;
        let said = |e: &Event| format!("a message{}", Of::message(e));
        assert_eq!(said(&Event::Opcode { op: 0x00B1, data: vec![1, 2, 3] }), "a message 0x00b1");
        assert_eq!(said(&Event::Speed(2.0)), "a message Speed");
        assert_eq!(said(&Event::Promoted), "a message Promoted");
        assert_eq!(said(&Event::ReplyName("a name".into())), "a message ReplyName");
        assert_eq!(said(&Event::MobInfo { id: 1, level: 2, name: "x".into(), extra: Default::default() }), "a message MobInfo");
    }

    /// Two looks at the game's thread in words: one that waits in the same
    /// calls, one that runs, in others the second time; and against the first
    /// report's.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn what_the_game_s_thread_does() {
        let call = |offset| stackof::Call { module: "a.dll".into(), offset, near: None, up: Some(8), sure: true };
        let seen = |ms, calls: &[u64]| stackof::Seen { calls: calls.iter().map(|&c| call(c)).collect(), cpu: Some(Duration::from_millis(ms)), state: None };
        let s = stands(seen(900, &[1, 2]), seen(901, &[1, 2]), None);
        assert_eq!(s.line, "waits, 1 ms on the processor in 500, in the same calls both times");
        assert_eq!(s.stack, "   0: a.dll+0x1 @0x8\n   1: a.dll+0x2 @0x8\n");
        let r = stands(seen(900, &[1, 2]), seen(1390, &[3, 2]), Some(&s.calls));
        assert_eq!(r.line, "runs, 490 ms on the processor in 500, in other calls the second time, not the first report's");
        assert_eq!(r.stack, "first:\n   0: a.dll+0x1 @0x8\n   1: a.dll+0x2 @0x8\n500 ms on:\n   0: a.dll+0x3 @0x8\n   1: a.dll+0x2 @0x8\n");
        let again = stands(seen(950, &[1, 2]), seen(950, &[1, 2]), Some(&s.calls));
        assert_eq!(again.line, "waits, 0 ms on the processor in 500, in the same calls both times, the first report's too");
        // for good: waiting in the calls of the report before, or anywhere in
        // the graphics driver at every look; not at the first report, nor moving
        // on, nor with the driver's name only left on the stack
        assert_eq!((s.for_good, r.for_good, again.for_good), (false, false, true));
        let driver = |sure| stackof::Seen { calls: vec![call(3), stackof::Call { module: "nvoglv64.dll".into(), sure, ..call(4) }], ..seen(0, &[]) };
        let busy = |sure| stands(driver(sure), stackof::Seen { cpu: Some(BETWEEN), ..driver(sure) }, None);
        assert_eq!((busy(true).for_good, busy(false).for_good), (true, false));
        // nor in the driver at one look and elsewhere at another, the report
        // before's among them (a report that could not look says nothing)
        let moved = |first, now, before: Option<&[stackof::Call]>| stands(first, stackof::Seen { cpu: Some(BETWEEN), ..now }, before).for_good;
        let (there, else_where) = (driver(true).calls, seen(0, &[1, 2]).calls);
        assert!(!moved(seen(0, &[1, 2]), driver(true), None) && !moved(driver(true), seen(0, &[1, 2]), None));
        assert!(!moved(driver(true), driver(true), Some(&else_where)));
        assert!(moved(driver(true), driver(true), Some(&there)) && moved(driver(true), driver(true), Some(&[])));
        assert!(["NVOGLV64.DLL", "amdvlk64.dll", "igvk64.dll", "vulkan-1.dll", "D3D12Core.dll", "dxgi.dll"].iter().all(|m| graphics(m)));
        assert!(["ntdll.dll", "win32u.dll", "self", "igoproxy64.dll"].iter().all(|m| !graphics(m)));
        // of what is left on the stack, not sure to be under way, the first
        // few and then only the game's own
        let mut many: Vec<stackof::Call> = (0..60).map(|k| stackof::Call { sure: false, ..call(k) }).collect();
        many.push(stackof::Call { module: stackof::SELF.into(), ..many[0].clone() });
        let left = stands(stackof::Seen { calls: many.clone(), ..Default::default() }, stackof::Seen { calls: many, ..Default::default() }, None);
        let lines: Vec<&str> = left.stack.lines().collect();
        assert_eq!((lines.len(), lines[39], lines[40]), (41, "  39: a.dll+0x27 @0x8 ?", "  60: self+0x0 @0x8 ?"));
        assert_eq!(left.line, "stands, in the same calls both times");
        // a system that says no calls says whether it runs, and no more
        let bare = stands(seen(0, &[]), seen(500, &[]), None);
        assert_eq!((bare.line.as_str(), bare.stack.as_str(), bare.for_good), ("runs, 500 ms on the processor in 500", "", false));
    }

    /// What does not answer is not waited for longer than it may take.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_look_that_does_not_come_back_is_left() {
        assert_eq!(within(Duration::from_secs(20), || 7), Some(7));
        let (to, held) = std::sync::mpsc::channel::<()>();
        let t = std::time::Instant::now();
        assert_eq!(within(Duration::from_millis(50), move || held.recv().is_ok()), None);
        assert!(t.elapsed() < Duration::from_secs(20));
        drop(to);
    }
}
