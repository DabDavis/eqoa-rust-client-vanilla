//! The last words of a program that ends where no panic is: a fault, in the
//! graphics driver's code as a rule, or memory the system refused. Until
//! 2026-12-30 such a window was simply gone, with nothing in the log and no
//! crash report (Live petition 8318: two of a player's four windows, a quarter
//! of an hour apart, after a driver that reset all four at once).
//!
//! `stackof::on_end` tells it as it happens, on a thread kept ready for it,
//! while the thread it happened to waits. What it was, which thread's and the
//! calls that one was in, where the game's thread was, the disc's read under
//! way, the graphics lost before it (`gpulost::story`) and the memory of that
//! moment are written as a crash report (`crashfile`), which goes where a
//! panic's does at the next start and login. An end the program goes on from
//! after all (a library that tries a page and expects the fault) has its
//! report taken back. Windows on x86-64; elsewhere nothing is told.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The longest the thread it happened to waits for its report: the window
/// stands still for as long.
const MOST: Duration = Duration::from_secs(5);
/// The settings are read behind locks of their own, which that thread may
/// hold: waited for no longer than this.
const SETTINGS_MOST: Duration = Duration::from_secs(1);

/// The report written last, until the program is seen to go on.
static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The window is closed and its parts are being taken down.
static CLOSING: AtomicBool = AtomicBool::new(false);

/// From the game's start.
pub fn start() {
    stackof::on_end(stackof::Teller { told, goes_on }, MOST);
}

/// The window closed: a driver that faults as it is taken down takes nothing
/// from the player any more, so no report is made of it, only the log's line.
pub fn closing() {
    CLOSING.store(true, Ordering::Relaxed);
}

/// The report's words after "panic: ": what a player and a GM read first.
/// `place`: where the game's thread was, if the end was that one's.
fn words(end: &stackof::End, place: Option<&str>) -> String {
    match place {
        Some(p) => format!("the program ended: {end}, {p}"),
        None => format!("the program ended: {end}"),
    }
}

fn told(end: &stackof::End) {
    let games = crate::freeze::is_the_games(end.thread);
    let place = crate::freeze::place_now();
    let said = words(end, place.as_deref().filter(|_| games));
    if CLOSING.load(Ordering::Relaxed) {
        crate::logfile::say_stop("end", &format!("{said}, as the window closed"), &[], "");
        return;
    }
    let mut facts = vec![("ran", crate::freeze::since::line())];
    if !games {
        facts.push(("thread", end.thread.name().unwrap_or_else(|| "one with no name".into())));
        if let Some(p) = place {
            facts.push(("the game's thread", p));
        }
    }
    if let Some((what, d)) = crate::stall::disc::going() {
        facts.push(("disc", format!("{} read for {} ms, still under way", what.name(), d.as_millis())));
    }
    let lost = crate::gpulost::story();
    if !lost.is_empty() {
        facts.push(("graphics", lost));
    }
    facts.push(("memory", crate::mem::now_line()));
    let stack = crate::freeze::calls_said(&end.calls);
    // written before the settings are asked for: whatever comes of that, this
    // much is kept
    let mut file = crate::logfile::keep_stop("end", &said, &facts, &stack, None);
    if let Some(d) = crate::freeze::within(SETTINGS_MOST, crate::bugnote::drawing_line) {
        facts.push(("settings", d));
        file = crate::logfile::keep_stop("end", &said, &facts, &stack, file.as_deref());
    }
    crate::logfile::say_stop("end", &said, &facts, &stack);
    *FILE.lock().unwrap_or_else(|e| e.into_inner()) = file;
}

fn goes_on() {
    if let Some(f) = FILE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        crate::crashfile::let_go(&f);
        crate::say("end: the program goes on after all: its report is taken back");
    }
}

/// `EQOA_END_TEST=<at>,<what>`: the game's thread ends the program at the end
/// of a frame, `<at>` ms after the first frame of the world: `read`, a read of
/// nothing; `memory`, more memory asked for than there is.
pub fn end_test() {
    static AT: std::sync::OnceLock<Option<(std::time::Instant, String)>> = std::sync::OnceLock::new();
    let at = AT.get_or_init(|| {
        let spec = std::env::var("EQOA_END_TEST").ok()?;
        let (at, what) = spec.split_once(',')?;
        Some((std::time::Instant::now() + Duration::from_millis(at.parse().ok()?), what.to_string()))
    });
    let Some((at, what)) = at else { return };
    if std::time::Instant::now() < *at {
        return;
    }
    crate::freeze::doing("EQOA_END_TEST");
    match what.as_str() {
        "read" => {
            // SAFETY: none: the read is what the test is for
            let v = unsafe { std::ptr::read_volatile(std::hint::black_box(8usize) as *const u32) };
            crate::say(&format!("EQOA_END_TEST read {v}"));
        }
        // (more than any system looks for: refused at once)
        "memory" => drop(std::hint::black_box(Vec::<u8>::with_capacity(isize::MAX as usize))),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The report's first line says what it was and where the game was in its
    /// frame; one of another thread's says no place of the game's.
    #[test]
    fn an_end_names_its_place() {
        let end = stackof::End { what: stackof::What::Refused(229376), thread: stackof::Thread(7), calls: vec![] };
        assert_eq!(
            words(&end, Some("in a frame, after its frame's \"flora\", at the window's next picture")),
            "the program ended: 229376 bytes of memory refused, in a frame, after its frame's \"flora\", at the window's next picture"
        );
        assert_eq!(words(&end, None), "the program ended: 229376 bytes of memory refused");
    }
}
