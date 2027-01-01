//! The graphics device lost. Windows' drivers lose it across a sleep and
//! wake; a driver reset (a TDR), a GPU taken away, or the graphics memory run
//! out does too, and in a browser the GPU process restarting loses every
//! page's at once (Lonewulf's crash reports of 2026-11-11: three pages of one
//! browser, three characters, `DXGI_ERROR_DEVICE_REMOVED` together). wgpu draws
//! nothing on a lost device again and makes every buffer on it invalid.
//!
//! A loss is recovered from in place (`viewer`'s `App::recover`): a new
//! adapter and device, and every GPU object made again from what the client
//! keeps on the CPU (the renderer, the world's zones, the creatures, the HUD's
//! layer, the sky), the game session going on meanwhile, its frames drawing
//! nothing until the new device is in (a page's comes a frame or more later,
//! `web::remake`). The player's connection, the world and the windows are
//! never touched.
//!
//! When that cannot be done (no new device, or the new one lost again within
//! `REPEAT` of the last recovery, or the new one refusing what the client
//! made on it: a page's, while it is new, `refusal`), natively the window closes and the game starts again in its
//! place, at its boot, as the update's restart does
//! (`update::relaunch_if_requested`), but only once a run has lasted
//! `SETTLED`, or the run ends with its log saying why; a page remembers
//! WebGL2 for its next load on that machine and says to reload
//! (`web::give_up`). Where the driver takes the call that makes the new
//! device and never gives it back (Live 7589), the freeze watch does the
//! same from its own thread (`freeze`).
//!
//! `EQOA_GPU_LOST_TEST=<ms>[,frame][,again]` (a page's `?gpu_lost_test=`, and
//! `window.eqoaLoseDevice()`): the device destroyed and taken as lost at that
//! time on the client's clock; `frame` uploads a model after, in the same
//! frame, as the native crash of 20261024-001640 did; `again` loses the new
//! device too, 5 s after it came (the fallback).

use render::wgpu;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use web_time::{Duration, Instant};

static LOST: AtomicBool = AtomicBool::new(false);
static WHY: Mutex<String> = Mutex::new(String::new());
/// The device the client draws on now, counted from 1: a lost callback of a
/// device let go before (its `Destroyed` as it is dropped, or a late one) is
/// not this one's.
static DEVICE: AtomicU64 = AtomicU64::new(0);
/// The device the client draws on now, as `render::device_key` keys it: the
/// one `mark` takes as lost (`render::device_lost`).
static DEVICE_KEY: AtomicU64 = AtomicU64::new(0);
/// When the last recovery made its device, for `again_soon`.
static RECOVERED: Mutex<Option<Instant>> = Mutex::new(None);
/// Whether the loss last recovered from came within `REPEAT` of the recovery
/// before it (`again_soon`'s one free try on WebGL2).
static QUICK_BEFORE: AtomicBool = AtomicBool::new(false);
/// When the loss now being recovered from was taken (`mark`).
static LOST_AT: Mutex<Option<Instant>> = Mutex::new(None);
/// How many recoveries this run.
static RECOVERIES: AtomicU64 = AtomicU64::new(0);
/// The losses of this run but those made on purpose (`planned`): how many,
/// when the last was taken and why, for `story`.
static LOSSES: Mutex<(u64, Option<Instant>, String)> = Mutex::new((0, None, String::new()));
/// What a recovered device refused (the first), if it refused anything: an
/// object of the lost device's left in use, so its frames would draw
/// nothing; the recovery has failed.
static REFUSED: Mutex<Option<String>> = Mutex::new(None);
/// A recovery's new device having everything made on it again (`watch` until
/// `recovered`): the loss not over yet (`lost`), what the device will not make
/// then is left invalid, and a bundle that draws it panics.
static REBUILDING: AtomicBool = AtomicBool::new(false);

/// The device the client draws on now, counted from 1 (`watch`): what a
/// creature's model was built on is kept with it (`play`'s `Puppet`), and one
/// built on a device before this one is built again at once, never drawn
/// with the lost device's buffers (Live crash report 5821: since the texture
/// pack's rebuilds were spread across frames, one creature a frame was
/// rebuilt after a recovery and the next drawn panicked in wgpu-core,
/// "Cannot get non-existent resource BufferId").
pub fn device() -> u64 {
    DEVICE.load(Ordering::SeqCst)
}

/// A device lost again this soon after a recovery is not recovered from
/// again: the graphics card (or the browser's graphics process) would only
/// lose it again. On a page drawing with WebGL2 one such loss is recovered
/// from, a second in a row not (`again_soon`).
pub const REPEAT: Duration = Duration::from_secs(60);

/// The window's device, watched for a loss (`Destroyed` is the program's own
/// doing as it closes, or a device let go after a recovery). `recovered`: the
/// device is a recovery's, and anything it refuses is taken as the
/// recovery failed (`refused`) instead of the panic wgpu raises by default.
pub fn watch(device: &wgpu::Device, recovered: bool) {
    let me = DEVICE.fetch_add(1, Ordering::SeqCst) + 1;
    let since = Instant::now();
    DEVICE_KEY.store(render::device_key(device), Ordering::SeqCst);
    if recovered {
        REBUILDING.store(true, Ordering::SeqCst);
    }
    // a page's new device, on an instance of its own, can carry the lost
    // one's number: it was taken for the lost one until `recovered`, so every
    // bundle the recovery made was refused (`render::finish_bundle`) and the
    // world came back with nothing but its sky
    if recovered && render::device_lost(device) {
        render::set_lost_device(0);
    }
    #[cfg(not(target_arch = "wasm32"))]
    catch_lost_bundles();
    device.set_device_lost_callback(move |reason, message| {
        if !matches!(reason, wgpu::DeviceLostReason::Destroyed) && DEVICE.load(Ordering::SeqCst) == me {
            mark(&format!("{reason:?}: {message}"));
        }
    });
    device.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| {
        if DEVICE.load(Ordering::SeqCst) != me {
            return;
        }
        if lost() {
            // while the new device's things are made (`viewer`'s `reattach`)
            // the loss goes on: one it will not make is the recovery failed
            // (an Android page's panic of 2026-12-26, "the 'layer' pipeline
            // uses attachments with formats []": refused unheard, then drawn)
            if recovered && REBUILDING.load(Ordering::SeqCst) && not_made(&e) {
                refuse(&e.to_string());
            }
            return;
        }
        // a call refused because the device is lost ("Parent device is
        // lost", nested in a validation error: Yevkassim's crash report
        // 3042, a driver reset on Vulkan): the loss itself, recovered from,
        // never a panic (and on a recovery's device the loss, not a refusal)
        if is_device_lost_error(&e.to_string()) {
            mark("the device refused a call: it is lost");
            return;
        }
        // out of graphics memory (Hoofbite's Iris Xe in Freeport, three
        // crashes of 2026-11-17, `wgpu error: Out of Memory` in
        // `create_texture`): taken as the device lost, made again with a
        // texture pack's budget halved (`render::out_of_memory`), never
        // wgpu's default panic
        if let wgpu::Error::OutOfMemory { .. } = e {
            let n = render::out_of_memory();
            mark(&format!("out of graphics memory ({n} times this run; a texture pack's budget now {} MB)", render::pack_limits().budget >> 20));
            return;
        }
        // the window's surface refusing a call (Windows took it away or
        // changed it: a minimised window, a display gone to sleep): the
        // window's, not the device's, made again from the window by the
        // next frame (`surface`), never a panic (the crash reports of
        // 2026-11-19/21, "In Surface::configure  Invalid surface")
        // the window's own texture gone under a submission (Live crash
        // report 5605, Firefox's WebGPU after hours with the tab in the
        // back: "In Queue::submit In a pass parameter Texture with ''
        // label has been destroyed"): every texture the game makes carries
        // a label, so the unlabelled one is the canvas's, which the browser
        // destroys when it takes the frame back; the frame is lost, the
        // surface made again, never a panic
        if let wgpu::Error::Validation { description, .. } = &e
            && (is_surface_error(description) || is_window_texture_gone(description))
        {
            surface_failed(description);
            return;
        }
        match refusal(recovered, since.elapsed(), cfg!(target_arch = "wasm32")) {
            Refusal::Recovery => refuse(&e.to_string()),
            // in a browser, anything else taken as the device lost and made
            // again, never a panic that stops the page: the browser's WebGPU
            // names no cause, and a refusal there comes as the device goes
            // (Heirloom crash report 4514, an iPad's Chrome 40 minutes in,
            // window 2 of 2: "wgpu error: Validation failure." in the same
            // moment as "the device was lost (Unknown)"); a loss again within
            // `REPEAT` of a recovery is not recovered from, as any loss
            Refusal::Lost => {
                let text = e.to_string();
                crate::say(&format!("graphics: the browser refused a call: {}", one_line(&text, LOG_CHARS)));
                mark(&format!("the browser refused a call ({}): taken as the device lost", one_line(&text, WHY_CHARS)));
            }
            // as wgpu's default handler takes it
            Refusal::Panic => panic!("wgpu error: {e}\n"),
        }
    }));
}

/// Whether an error is of something the device did not make, left invalid.
fn not_made(e: &wgpu::Error) -> bool {
    matches!(e, wgpu::Error::OutOfMemory { .. }) || e.to_string().contains("In Device::create_")
}

/// The new device refused something: the recovery failed (`refused`), and no
/// bundle is made on it from now (`render::finish_bundle`), one that draws
/// what it refused panicking.
fn refuse(text: &str) {
    render::set_lost_device(DEVICE_KEY.load(Ordering::SeqCst));
    if let Ok(mut r) = REFUSED.lock()
        && r.is_none()
    {
        crate::say(&format!("graphics: the new device refused something: {}", one_line(text, LOG_CHARS)));
        *r = Some(one_line(text, WHY_CHARS));
    }
}

/// What a refused call nothing else takes is (`watch`'s handler).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// the recovery failed (`refused`)
    Recovery,
    /// a page's: the device taken as lost, made again
    Lost,
    /// wgpu's default: a panic
    Panic,
}

/// `recovered`: the device is a recovery's, watched `since`; `page`: the
/// browser's. Natively whatever a recovery's device refuses fails the
/// recovery (the game starts again). A page's fails it only within `REPEAT`
/// of it, while what was made again is first drawn: later it is an ordinary
/// refusal, as on the first device (crash reports of 2026-12: a page stopped
/// for good 43 minutes after a recovery it had gone on from).
pub fn refusal(recovered: bool, since: Duration, page: bool) -> Refusal {
    match (recovered, page) {
        (true, false) => Refusal::Recovery,
        (true, true) if since < REPEAT => Refusal::Recovery,
        (_, true) => Refusal::Lost,
        (false, false) => Refusal::Panic,
    }
}

/// The characters of an error kept as why the device was lost, which a
/// notice says, and those written in the log.
const WHY_CHARS: usize = 300;
const LOG_CHARS: usize = 2000;

/// An error's words on one line, cut at `most` characters. wgpu's words are
/// "Validation Error", a blank line, "Caused by:" and the cause under it:
/// its first three lines, all the log once kept, never reach the cause.
pub fn one_line(text: &str, most: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(most) {
        Some((at, _)) => format!("{}...", &line[..at]),
        None => line,
    }
}

/// Whether an error's words say the device is lost: wgpu-core's
/// `DeviceError::Lost` ("Parent device is lost"), anywhere in the error's
/// chain, which a call made on a lost device raises (wrapped as the call's
/// own validation error when it is nested: "In a bundle parameter").
pub fn is_device_lost_error(text: &str) -> bool {
    render::is_lost_panic(text)
}

/// `render::finish_bundle`'s way past wgpu's panic for a loss the game has
/// not heard of yet (Live crash report 5868): set once, at `begin`.
#[cfg(not(target_arch = "wasm32"))]
fn catch_lost_bundles() {
    render::set_lost_catch(render::LostCatch {
        caught: |f| crate::logfile::caught(|| f()),
        lost: mark,
    });
}

/// `device.poll`, which wgpu panics in (not through the device's error
/// handler) when the wait finds the device lost: skipped while it is taken
/// as lost, and natively a panic there for the loss (`is_device_lost_error`)
/// stepped over and taken as the loss; any other panic goes on as it was.
pub fn poll(device: &wgpu::Device, how: wgpu::PollType) {
    if lost() || render::device_lost(device) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    match crate::logfile::caught(|| device.poll(how)) {
        Ok(_) => {}
        Err(e) if is_device_lost_error(&e) => mark("a wait on the device found it lost"),
        Err(e) => panic!("{e}"),
    }
    #[cfg(target_arch = "wasm32")]
    let _ = device.poll(how);
}

/// A surface call's validation error that reached the device's handler (one
/// made outside the error scopes `viewer`'s `Gfx` puts round its own).
static SURFACE_FAILED: AtomicBool = AtomicBool::new(false);

/// Whether a validation error's words are a surface call's: wgpu names the
/// call it came from ("In Surface::configure", "In
/// Surface::get_current_texture_view", "In Surface::present").
pub fn is_surface_error(description: &str) -> bool {
    description.contains("In Surface::") || description.contains("Error in Surface::")
}

/// Whether a validation error is a submission's that drew on the window's
/// own texture after it was destroyed (`watch`): the one texture without a
/// label (wgpu's and the browser's surface textures; every one the game makes
/// is named).
pub fn is_window_texture_gone(description: &str) -> bool {
    description.contains("In Queue::submit") && description.contains("Texture with '' label has been destroyed")
}

/// The window's surface refused a call (`is_surface_error`): taken by the
/// next frame (`take_surface_failed`), said in the log once until then.
pub fn surface_failed(why: &str) {
    if !SURFACE_FAILED.swap(true, Ordering::SeqCst) {
        let line = why.split_whitespace().collect::<Vec<_>>().join(" ");
        crate::say(&format!("graphics: the window's surface refused a call ({line}): it is made again"));
    }
}

/// Whether the window's surface refused a call since the last frame asked
/// (`surface_failed`).
pub fn take_surface_failed() -> bool {
    SURFACE_FAILED.swap(false, Ordering::SeqCst)
}

/// A device made again on purpose (Ray Tracing turned on, which needs a
/// device that traces rays, `render::rt`): the same way as after a loss
/// (`recover`), but not counted as one: no `again_soon` after it, and never
/// a give-up for it.
static PLANNED: AtomicBool = AtomicBool::new(false);

/// Asks for a new device in place of this one, on purpose (`PLANNED`).
pub fn planned(why: &str) {
    PLANNED.store(true, Ordering::SeqCst);
    mark(why);
}

/// The device taken as lost, said in the log once a loss.
pub fn mark(why: &str) {
    if let Ok(mut w) = WHY.lock()
        && w.is_empty()
    {
        *w = why.to_string();
    }
    // nothing more made on it (`render::finish_bundle`), from now: wgpu's
    // lost callback runs inside the call that found the loss
    render::set_lost_device(DEVICE_KEY.load(Ordering::SeqCst));
    if !LOST.swap(true, Ordering::SeqCst) {
        if let Ok(mut t) = LOST_AT.lock() {
            *t = Some(Instant::now());
        }
        if !PLANNED.load(Ordering::SeqCst)
            && let Ok(mut l) = LOSSES.lock()
        {
            *l = (l.0 + 1, Some(Instant::now()), one_line(why, WHY_CHARS));
        }
        crate::say(&format!("graphics: the device was lost ({why}): a new one is made, the game going on"));
    }
}

/// Why the device is taken as lost when the browser threw from a WebGPU call
/// on it (`what`: the call and its error, web/gpuguard.js): Safari throws an
/// InvalidStateError from a lost device's calls (petitions 5074, 5076, 5105,
/// 5106) where the spec gives invalid objects.
pub fn threw_why(what: &str) -> String {
    let what: String = what.lines().next().unwrap_or("").chars().take(200).collect();
    format!("the browser refused the device's calls, its graphics process gone ({what})")
}

/// Whether the browser's throw (`what`, web/gpuguard.js's words: the call and
/// its error) was createBuffer's RangeError, a buffer mapped at its making
/// that the browser found no memory for (Chrome's "createBuffer failed, size
/// (204064) is too large for the implementation when mappedAtCreation ==
/// true": Threnody's and Dust's crash reports, 2026-11-16/17): the graphics
/// memory run out, not the graphics process gone.
pub fn threw_out_of_memory(what: &str) -> bool {
    what.contains("createBuffer") && what.contains("RangeError")
}

/// The browser threw from a WebGPU call (web/gpuguard.js, `what` its words):
/// the device taken as lost; out of memory (`threw_out_of_memory`) a texture
/// pack's budget halved too (`render::out_of_memory`), as wgpu's own
/// out-of-memory error is taken (`watch`).
pub fn browser_threw_call(what: &str) {
    if threw_out_of_memory(what) {
        let n = render::out_of_memory();
        let what: String = what.lines().next().unwrap_or("").chars().take(200).collect();
        mark(&format!("out of graphics memory, the browser refused a buffer ({what}; {n} times this run; a texture pack's budget now {} MB)", render::pack_limits().budget >> 20));
    } else {
        mark(&threw_why(what));
    }
}

/// Whether a panic's text is wgpu's WebGPU backend unwrapping a call the
/// browser threw from with an InvalidStateError: a lost device's
/// (`threw_why`), where web/gpuguard.js did not stand in for it.
pub fn browser_threw(panic: &str) -> bool {
    panic.contains("backend/webgpu.rs") && (panic.contains("InvalidStateError") || (panic.contains("RangeError") && panic.contains("createBuffer")))
}

/// The page's notice for such a panic: the browser's words (the notice says
/// to reload).
pub fn threw_detail(panic: &str) -> String {
    let at = panic.find("InvalidStateError").or_else(|| panic.find("RangeError")).unwrap_or(0);
    let words: String = panic[at..].lines().next().unwrap_or("").chars().take(160).collect();
    let words = words.split(" @").next().unwrap_or("").trim().to_string();
    format!("the browser's graphics stopped answering ({words}): its graphics process ended, as a browser's does when it runs short of memory")
}

/// Whether the device is lost (and not yet made again): nothing more is
/// drawn or uploaded on it.
pub fn lost() -> bool {
    LOST.load(Ordering::SeqCst)
}

/// Why, as the device said it.
pub fn why() -> String {
    WHY.lock().map(|w| w.clone()).unwrap_or_default()
}

/// The graphics lost this run: how often, how long ago the last was and why,
/// and whether they are made again yet. Empty where they never were. A freeze's
/// report says it (`freeze`), and a player's (`bugnote`): a driver that dropped
/// out names itself here, and the report that followed said only where the game
/// stood (Live petition 7681: three times in a quarter of an hour). It waits
/// for no lock: the freeze's thread asks while the game's stands.
pub fn story() -> String {
    let Ok(l) = LOSSES.try_lock() else { return String::new() };
    let (times, Some(at)) = (l.0, l.1) else { return String::new() };
    let now = if lost() { "not made again yet" } else { "made again" };
    format!("lost {times} time{} this run, the last {} s ago ({}), {now}", if times == 1 { "" } else { "s" }, at.elapsed().as_secs(), l.2)
}

/// Whether a loss now comes too soon after the last recovery to recover
/// from again (`REPEAT`). `webgl`: a page drawing with WebGL2, whose Intel
/// drivers on Windows lose the context now and then twice in a row and draw
/// on for hours after (reports of 2026-12: up to 14 recoveries in a run,
/// stopped by the first quick one): the first such is recovered from too.
pub fn again_soon(webgl: bool) -> bool {
    !PLANNED.load(Ordering::SeqCst)
        && RECOVERED.lock().ok().and_then(|r| *r).is_some_and(|t| t.elapsed() < REPEAT)
        && (!webgl || QUICK_BEFORE.load(Ordering::SeqCst))
}

/// A new device is in place of the lost one: the loss is over, its time kept
/// for `again_soon`. What it refused as it was made (`refused`) stays, and no
/// bundle is made on it: `viewer`'s `made_again` stops the game.
pub fn recovered() {
    REBUILDING.store(false, Ordering::SeqCst);
    let n = RECOVERIES.fetch_add(1, Ordering::SeqCst) + 1;
    // one made on purpose is not a loss to count the next one from
    if !PLANNED.swap(false, Ordering::SeqCst)
        && let Ok(mut r) = RECOVERED.lock()
    {
        let lost = LOST_AT.lock().ok().and_then(|t| *t).unwrap_or_else(Instant::now);
        QUICK_BEFORE.store(r.is_some_and(|t| lost.saturating_duration_since(t) < REPEAT), Ordering::SeqCst);
        *r = Some(Instant::now());
    }
    if refused().is_none() {
        crate::say(&format!("graphics: a new device in place of the lost one ({}), the game went on (recovery {n} this run)", why()));
        render::set_lost_device(0);
    }
    if let Ok(mut w) = WHY.lock() {
        w.clear();
    }
    LOST.store(false, Ordering::SeqCst);
}

/// How many times this run recovered from a lost device.
pub fn recoveries() -> u64 {
    RECOVERIES.load(Ordering::SeqCst)
}

/// What a recovered device refused, if it did: the recovery failed.
pub fn refused() -> Option<String> {
    REFUSED.lock().ok().and_then(|r| r.clone())
}

#[cfg(not(target_arch = "wasm32"))]
mod restart {
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// The run's start and the program's path as it started (an update
    /// renames the running program aside on Linux: `update`'s `Shared::exe`).
    static START: Mutex<Option<(Instant, PathBuf)>> = Mutex::new(None);
    /// The window closes for a start again (a recovery that could not be had).
    pub static GIVE_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    const SETTLED: Duration = Duration::from_secs(30);

    /// The run begins (main's `boot`, before the update may move the program).
    pub fn begin() {
        if let Ok(exe) = std::env::current_exe()
            && let Ok(mut s) = START.lock()
        {
            *s = Some((Instant::now(), exe));
        }
    }

    /// Whether this run has lasted long enough to start the game again.
    pub fn settled() -> bool {
        START.lock().ok().and_then(|s| s.as_ref().map(|(t, _)| t.elapsed() >= SETTLED)).unwrap_or(false)
    }

    /// The game started again in this one's place, with its arguments (on
    /// Linux and macOS the same process): after the window closed for it
    /// (main's `boot`), from the panic hook, or by the freeze watch
    /// (`freeze`). Whether it started: this process is then to end (on Linux
    /// and macOS it returns only when it did not).
    pub fn relaunch() -> bool {
        // an Android app is the system's process, started by its launcher:
        // the run ends there instead (`android`)
        if cfg!(target_os = "android") {
            return false;
        }
        let Some(exe) = START.lock().ok().and_then(|s| s.as_ref().map(|(_, e)| e.clone())) else { return false };
        crate::multibox::leave();
        let mut c = std::process::Command::new(&exe);
        c.args(std::env::args_os().skip(1)).env_remove("EQOA_GPU_LOST_TEST").env_remove("EQOA_FREEZE_TEST").env_remove("EQOA_END_TEST");
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let e = c.exec();
            crate::say(&format!("graphics: {} did not start again: {e}", exe.display()));
            false
        }
        #[cfg(not(unix))]
        match c.spawn() {
            Ok(_) => true,
            Err(e) => {
                crate::say(&format!("graphics: {} did not start again: {e}", exe.display()));
                false
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use restart::{begin, relaunch, settled};

/// Natively: the recovery could not be had (`why`), so the window closes for
/// the game to start again (main's `boot`).
#[cfg(not(target_arch = "wasm32"))]
pub fn give_up(why: &str) {
    crate::say(&format!("graphics: {why}: the window closes and the game starts again"));
    restart::GIVE_UP.store(true, Ordering::SeqCst);
}

/// Whether the window is closing for a start again (`give_up`).
#[cfg(not(target_arch = "wasm32"))]
pub fn gave_up() -> bool {
    restart::GIVE_UP.load(Ordering::SeqCst)
}

/// The test's spec (`EQOA_GPU_LOST_TEST`, a page's `?gpu_lost_test=`): when,
/// whether an upload follows in the same frame, whether the next device is
/// lost too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestSpec {
    pub at: i64,
    pub frame: bool,
    pub again: bool,
}

impl TestSpec {
    pub fn parse(s: &str) -> Option<TestSpec> {
        let mut parts = s.split(',');
        let at = parts.next()?.trim().parse().ok()?;
        let (mut frame, mut again) = (false, false);
        for p in parts {
            match p.trim() {
                "frame" => frame = true,
                "again" => again = true,
                _ => return None,
            }
        }
        Some(TestSpec { at, frame, again })
    }
}

fn test_spec() -> Option<TestSpec> {
    #[cfg(target_arch = "wasm32")]
    let s = crate::web::page_value("gpu_lost_test");
    #[cfg(not(target_arch = "wasm32"))]
    let s = std::env::var("EQOA_GPU_LOST_TEST").ok();
    s.as_deref().and_then(TestSpec::parse)
}

/// A loss asked for now (a page's `window.eqoaLoseDevice()`, `ask_loss`).
static ASKED: AtomicBool = AtomicBool::new(false);

/// The device lost at the next frame, as a test's (`window.eqoaLoseDevice`).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn ask_loss() {
    ASKED.store(true, Ordering::SeqCst);
}

/// The test's loss, once its time has come (`EQOA_GPU_LOST_TEST`, or
/// `ask_loss`): the device destroyed and taken as lost (a destroyed device
/// refuses buffers as a lost one does), and with `frame` a model's vertices
/// uploaded after it, as the crash's were. With `again`, the first recovered
/// device is lost too, 5 s after it came.
pub fn test(device: &wgpu::Device, now: i64) {
    use render::BufferInit;
    static DONE: AtomicBool = AtomicBool::new(false);
    static AGAIN: AtomicBool = AtomicBool::new(false);
    let asked = ASKED.swap(false, Ordering::SeqCst);
    let spec = test_spec();
    let due = match spec {
        _ if asked => true,
        Some(s) if now >= s.at && !DONE.load(Ordering::SeqCst) => {
            DONE.store(true, Ordering::SeqCst);
            true
        }
        Some(s) if s.again && recoveries() == 1 && !AGAIN.load(Ordering::SeqCst) && RECOVERED.lock().ok().and_then(|r| *r).is_some_and(|t| t.elapsed() >= Duration::from_secs(5)) => {
            AGAIN.store(true, Ordering::SeqCst);
            true
        }
        _ => false,
    };
    if !due || lost() {
        return;
    }
    device.destroy();
    mark("a test's");
    if spec.is_some_and(|s| s.frame) {
        device.buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vertices"),
            contents: &[0; 64],
            usage: wgpu::BufferUsages::VERTEX,
        });
    }
}

/// A page's way to a new device in place of a lost one (`web::remake`): the
/// backends it tries in order, each with the pauses before its tries. On
/// WebGPU first WebGPU again, for about 50 s (a Windows driver reset, a TDR,
/// can take longer than the 16 s this waited before: Roach's crash report of
/// 2026-11-13, `requestDevice` refused with `DXGI_ERROR_DEVICE_REMOVED` on
/// every try), each try a fresh adapter; then WebGL2, on a fresh canvas (one
/// that has had a "webgpu" context never gives a "webgl2" one), which a
/// Chrome whose GPU process keeps failing still draws on (in software if it
/// must); refused, WebGL2 on that canvas for 2 minutes more. On WebGL2
/// (chosen, or fallen back to: never back to WebGPU in that
/// page) WebGL2 again on its canvas, once the browser gives the context back
/// where it took it; not given back, or refused on it, on a fresh canvas as
/// after WebGPU (Intel's and Android's WebGL2 pages stopped there before,
/// 2026-12).
pub mod page {
    use render::wgpu::Backend;

    /// WebGPU's pauses: rising to 5 s, then 5 s apart, 50.85 s in all.
    pub const WEBGPU_PAUSES_MS: [i32; 15] = [100, 250, 500, 1000, 2000, 3000, 4000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000];
    /// WebGL2's on its own canvas, its context given back (as before: 15.85 s).
    pub const WEBGL_PAUSES_MS: [i32; 8] = [100, 250, 500, 1000, 2000, 3000, 4000, 5000];
    /// WebGL2's on a fresh canvas after WebGPU's 50 s: the browser has had
    /// its time; a few tries, 7.25 s.
    pub const FALLBACK_PAUSES_MS: [i32; 4] = [0, 250, 2000, 5000];
    /// Both refused (2026-11-21's crash report: Chrome after a
    /// `DXGI_ERROR_DEVICE_HUNG`, no WebGPU adapter for 50 s, then
    /// `getContext("webgl2")` null on the fresh canvas too: a browser blocks
    /// a page from the graphics card for a while after it hung): WebGL2 again
    /// on the fresh canvas, every 10 s for 2 minutes more, the game going on
    /// meanwhile, before the page stops. WebGL2 alone: `gfx_on` makes its
    /// surface before it asks for an adapter, so a WebGPU try would take the
    /// fresh canvas's "webgpu" context, and no "webgl2" one comes after it.
    pub const BLOCKED_PAUSES_MS: [i32; 12] = [10_000; 12];

    /// One leg of the way: the backends tried, in order, at each try, the
    /// pauses before each try, and whether it is on a fresh canvas in place
    /// of the lost device's (made by the first leg that wants it, kept by
    /// the legs after).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Leg {
        pub backends: &'static [Backend],
        pub pauses_ms: &'static [i32],
        pub fresh_canvas: bool,
    }

    /// The legs, in order, for a device lost on `drawn`.
    pub fn plan(drawn: Backend) -> Vec<Leg> {
        if drawn == Backend::Gl {
            return vec![
                Leg { backends: &[Backend::Gl], pauses_ms: &WEBGL_PAUSES_MS, fresh_canvas: false },
                Leg { backends: &[Backend::Gl], pauses_ms: &FALLBACK_PAUSES_MS, fresh_canvas: true },
                Leg { backends: &[Backend::Gl], pauses_ms: &BLOCKED_PAUSES_MS, fresh_canvas: true },
            ];
        }
        vec![
            Leg { backends: &[Backend::BrowserWebGpu], pauses_ms: &WEBGPU_PAUSES_MS, fresh_canvas: false },
            Leg { backends: &[Backend::Gl], pauses_ms: &FALLBACK_PAUSES_MS, fresh_canvas: true },
            Leg { backends: &[Backend::Gl], pauses_ms: &BLOCKED_PAUSES_MS, fresh_canvas: true },
        ]
    }

    /// A leg's whole wait, in ms.
    pub fn total_ms(pauses: &[i32]) -> i32 {
        pauses.iter().sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use render::wgpu::Backend;

    /// The tests that watch devices or touch the statics, one at a time.
    static STATICS: Mutex<()> = Mutex::new(());

    fn reset() {
        *RECOVERED.lock().unwrap() = None;
        *LOST_AT.lock().unwrap() = None;
        *REFUSED.lock().unwrap() = None;
        WHY.lock().unwrap().clear();
        RECOVERIES.store(0, Ordering::SeqCst);
        *LOSSES.lock().unwrap() = (0, None, String::new());
        for flag in [&LOST, &QUICK_BEFORE, &PLANNED, &REBUILDING] {
            flag.store(false, Ordering::SeqCst);
        }
        render::set_lost_device(0);
    }

    /// A pipeline the new device will not make while everything is made again
    /// on it (an Android page's of 2026-12-26) fails the recovery and no bundle
    /// is made on it. The controls: the refusal stands after `recovered`, and
    /// wgpu's own finish of such a bundle panics in the crash's words.
    #[test]
    fn a_pipeline_refused_while_made_again_fails_the_recovery() {
        let _one = STATICS.lock().unwrap_or_else(|e| e.into_inner());
        let gpu = || {
            let instance = render::wgpu::Instance::new(render::wgpu::InstanceDescriptor::new_without_display_handle());
            let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
            pollster::block_on(adapter.request_device(&Default::default())).ok().map(|d| d.0)
        };
        let (Some(old), Some(new)) = (gpu(), gpu()) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        reset();
        watch(&old, false);
        mark("a test's loss");
        watch(&new, true);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let module = new.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl("@vertex fn vs() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0); }".into()),
        });
        let pipeline = new.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("layer"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("missing"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        assert!(refused().is_some_and(|r| r.contains("In Device::create_render_pipeline")), "{:?}", refused());
        let bundle = || {
            let mut e = new.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                label: Some("test"),
                color_formats: &[Some(format)],
                depth_stencil: None,
                sample_count: 1,
                multiview: None,
            });
            e.set_pipeline(&pipeline);
            e
        };
        assert!(render::finish_bundle(&new, bundle(), "test").is_none());
        let said = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = bundle().finish(&Default::default());
        }))
        .err()
        .and_then(|e| e.downcast_ref::<String>().cloned())
        .unwrap_or_default();
        assert!(said.contains("uses attachments with formats []"), "the control: {said}");
        recovered();
        assert!(refused().is_some() && render::device_lost(&new), "kept for `recover`");
        reset();
    }

    /// A page's new device is on an instance of its own and can carry the
    /// lost one's number: it is not the lost one once it is watched, so the
    /// recovery's bundles (the world) are made on it.
    #[test]
    fn a_new_device_with_the_lost_ones_number_draws() {
        let _one = STATICS.lock().unwrap_or_else(|e| e.into_inner());
        let gpu = || {
            let instance = render::wgpu::Instance::new(render::wgpu::InstanceDescriptor::new_without_display_handle());
            let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
            pollster::block_on(adapter.request_device(&Default::default())).ok().map(|d| d.0)
        };
        let (Some(lost), Some(new)) = (gpu(), gpu()) else { return };
        render::set_lost_device(render::device_key(&lost));
        if render::device_key(&lost) == render::device_key(&new) {
            assert!(render::device_lost(&new), "the control: taken for the lost one");
        }
        watch(&new, true);
        assert!(!render::device_lost(&new));
        render::set_lost_device(0);
    }

    /// A lost device's refusal (crash report 3042's words, and the nested
    /// form a create call's validation error takes) is the loss; the
    /// controls: a surface's refusal, a destroyed window texture and an
    /// ordinary validation error are not.
    #[test]
    fn a_lost_devices_error_is_the_loss() {
        let crash = "Error in RenderBundleEncoder::finish: Validation Error\n\nCaused by:\n  In a bundle parameter\n    Parent device is lost\n";
        assert!(is_device_lost_error(crash));
        assert!(is_device_lost_error("Validation Error\n\nCaused by:\n  In Device::create_bind_group, label = 'layer'\n    Parent device is lost\n"));
        assert!(is_device_lost_error("Validation Error\n\nCaused by:\n  In Device::create_render_pipeline, label = 'layer'\n    Internal error in ShaderStages(VERTEX | FRAGMENT) shader: The GPU device instance has been suspended. Use GetDeviceRemovedReason to determine the appropriate action. (0x887A0005)\n"));
        assert!(!is_device_lost_error("Internal error in ShaderStages(VERTEX) shader: The parameter is incorrect. (0x80070057)"));
        assert!(!is_device_lost_error("Validation Error\n\nCaused by:\n  In Surface::configure\n    Invalid surface\n"));
        assert!(!is_device_lost_error("In Queue::submit In a pass parameter Texture with '' label has been destroyed"));
        assert!(!is_device_lost_error("Validation Error\n\nCaused by:\n  In Device::create_texture\n    Dimension X is zero\n"));
    }

    /// WebGPU is tried again for 45-60 s, no pause over 5 s and none
    /// shorter than the one before; then WebGL2 on a fresh canvas; then,
    /// refused, WebGL2 on that canvas for 2 minutes more (never WebGPU there:
    /// its surface would take the canvas from WebGL2). Only the first leg
    /// is on the lost device's canvas, and it asks for WebGPU alone (that
    /// canvas gives no "webgl2" context). On WebGL2 only WebGL2, on its own
    /// canvas, then on a fresh one: a page fallen back never goes back to
    /// WebGPU (the backend it draws on is WebGL2's from then). The control:
    /// the old schedule's 16 s, too short for Roach's driver reset.
    #[test]
    fn page_remake_plan() {
        let p = page::plan(Backend::BrowserWebGpu);
        assert_eq!(
            p.iter().map(|l| (l.backends, l.fresh_canvas)).collect::<Vec<_>>(),
            [(&[Backend::BrowserWebGpu][..], false), (&[Backend::Gl][..], true), (&[Backend::Gl][..], true)]
        );
        assert!(p.iter().all(|l| l.fresh_canvas || !l.backends.contains(&Backend::Gl)), "no WebGL2 asked of WebGPU's canvas");
        assert!((100_000..=180_000).contains(&page::total_ms(p[2].pauses_ms)), "both refused: 2 minutes more");
        let w = p[0].pauses_ms;
        let total = page::total_ms(w);
        assert!((45_000..=60_000).contains(&total), "WebGPU waits {total} ms");
        assert!(w.iter().all(|&ms| (0..=5000).contains(&ms)), "no pause over 5 s");
        assert!(w.windows(2).all(|d| d[0] <= d[1]), "the pauses never shorten");
        assert!(w[0] <= 250, "the first try comes at once, as a lone GPU-process restart wants");
        let g = page::plan(Backend::Gl);
        assert_eq!(
            g.iter().map(|l| (l.backends, l.fresh_canvas)).collect::<Vec<_>>(),
            [(&[Backend::Gl][..], false), (&[Backend::Gl][..], true), (&[Backend::Gl][..], true)],
            "no flip back to WebGPU; a fresh canvas where its own gives nothing"
        );
        assert!(g[0].pauses_ms.iter().all(|&ms| ms <= 5000));
        assert_eq!(&g[1..], &p[1..], "the fresh canvas's legs as after WebGPU");
        assert!(p[1].pauses_ms.iter().all(|&ms| ms <= 5000) && page::total_ms(p[1].pauses_ms) < 15_000, "the fallback is quick once WebGPU had its 50 s");
        assert!(page::total_ms(&page::WEBGL_PAUSES_MS) < 45_000, "the control: the old 16 s schedule is short of a TDR");
    }

    /// A loss is taken, recovered from, and a loss soon after is too soon
    /// (`again_soon`, the fallback); before any recovery none is too soon (the
    /// control). The only test that touches the statics.
    #[test]
    fn a_loss_soon_after_a_recovery_falls_back() {
        let _one = STATICS.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        assert!(!lost() && !again_soon(false), "nothing lost, nothing recovered yet");
        mark("one");
        assert!(lost() && why() == "one");
        mark("two");
        assert_eq!(why(), "one", "the first reason is kept");
        assert!(!again_soon(false), "the control: the first loss is recovered from");
        recovered();
        assert!(!lost() && why().is_empty() && recoveries() == 1);
        mark("three");
        assert!(lost() && again_soon(false), "lost again within REPEAT: no second recovery");
        assert!(!again_soon(true), "but one on WebGL2");
        recovered();
        mark("four");
        assert!(again_soon(true), "a second quick one in a row on WebGL2: no");
        *RECOVERED.lock().unwrap() = Instant::now().checked_sub(REPEAT + Duration::from_secs(1));
        assert!(!again_soon(false) && !again_soon(true), "past REPEAT, recovered from again");
        recovered();
        mark("five");
        assert!(!again_soon(true), "the run of quick ones ended: one free again");
    }

    /// What a report says of the losses: each once with the first cause it was
    /// taken for, on one line, whether the graphics are back; none, and one
    /// made on purpose, say nothing.
    #[test]
    fn a_report_says_the_losses() {
        let _one = STATICS.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        assert_eq!(story(), "", "the control: none");
        planned("Ray Tracing turned on");
        assert_eq!(story(), "", "one on purpose is none");
        recovered();
        mark("Unknown: the driver\nstopped answering");
        mark("a call refused after it");
        assert_eq!(story(), "lost 1 time this run, the last 0 s ago (Unknown: the driver stopped answering), not made again yet");
        recovered();
        assert_eq!(story(), "lost 1 time this run, the last 0 s ago (Unknown: the driver stopped answering), made again");
        mark("out of graphics memory");
        assert_eq!(story(), "lost 2 times this run, the last 0 s ago (out of graphics memory), not made again yet");
        LOSSES.lock().unwrap().1 = Instant::now().checked_sub(Duration::from_secs(90));
        recovered();
        assert_eq!(story(), "lost 2 times this run, the last 90 s ago (out of graphics memory), made again");
        // the lock held by a game that stands: nothing said, and nothing waited for
        let held = LOSSES.lock().unwrap();
        assert_eq!(story(), "");
        drop(held);
        reset();
    }

    /// wgpu's words reach the cause in one line (crash reports' "(Validation
    /// Error Caused by:)" said nothing), and a page's recovered device fails
    /// the recovery by a refusal only while it is new; natively as before.
    #[test]
    fn a_refusal_says_its_cause() {
        let e = "Validation Error\n\nCaused by:\n  In Device::create_bind_group, label = 'layer'\n    Buffer with 'vertices' label is invalid\n";
        assert_eq!(one_line(e, 300), "Validation Error Caused by: In Device::create_bind_group, label = 'layer' Buffer with 'vertices' label is invalid");
        assert_eq!(one_line("abc\ndef", 3), "abc...");
        assert_eq!(one_line("abc", 3), "abc", "the control: not cut");
        let soon = Duration::from_secs(1);
        assert_eq!(refusal(true, soon, true), Refusal::Recovery);
        assert_eq!(refusal(true, REPEAT, true), Refusal::Lost, "a page's, later: an ordinary refusal");
        assert_eq!(refusal(false, soon, true), Refusal::Lost);
        assert_eq!(refusal(true, Duration::from_secs(3600), false), Refusal::Recovery, "natively as before");
        assert_eq!(refusal(false, soon, false), Refusal::Panic);
    }

    /// The crash reports' panics (petitions 5076 and 5105, Safari's words)
    /// are the browser refusing a lost device's calls; the control: another
    /// wgpu panic, and an InvalidStateError not wgpu's, are not.
    #[test]
    fn a_browser_refusal_is_the_graphics_stopping() {
        let pass = "panicked at src/index.crates.io-1949cf8c6b5b557f/wgpu-30.0.1/src/backend/webgpu.rs:3334:70:\ncalled `Result::unwrap()` on an `Err` value: JsValue(InvalidStateError: GPUCommandEncoder.beginRenderPass: Unable to begin render pass. beginRenderPass@[native code] @https://eqoaclassic.com/eqoa/play/v/76e02bcff137/eqoa.js:524:45";
        let buffer = "panicked at src/index.crates.io-1949cf8c6b5b557f/wgpu-30.0.1/src/backend/webgpu.rs:2461:63:\ncalled `Result::unwrap()` on an `Err` value: JsValue(InvalidStateError: GPUDevice.createBuffer: Unable to create buffer. createBuffer@[native code]";
        assert!(browser_threw(pass) && browser_threw(buffer));
        let d = threw_detail(pass);
        assert!(d.starts_with("the browser's graphics stopped answering (InvalidStateError: GPUCommandEncoder.beginRenderPass: Unable to begin render pass. beginRenderPass@[native code])"), "{d}");
        assert!(d.ends_with("runs short of memory"));
        assert!(!browser_threw("panicked at src/backend/webgpu.rs:2015:90: called `Result::unwrap()` on an `Err` value: wgsl"), "the control: wgpu's own panic");
        assert!(!browser_threw("panicked at crates/eqoa/src/web/mod.rs:1:1: InvalidStateError"), "the control: not wgpu's");
        let w = threw_why("GPUDevice.createBuffer: Unable to create buffer.\nmore");
        assert_eq!(w, "the browser refused the device's calls, its graphics process gone (GPUDevice.createBuffer: Unable to create buffer.)");
        // Threnody's and Dust's (2026-11-16/17): Chrome's RangeError from a
        // buffer mapped at its making, short of memory: the same notice; and
        // gpuguard.js's words for it are out of memory, Safari's not
        let range = "panicked at src/index.crates.io-1949cf8c6b5b557f/wgpu-30.0.1/src/backend/webgpu.rs:2461:63:\ncalled `Result::unwrap()` on an `Err` value: JsValue(RangeError: createBuffer failed, size (204064) is too large for the implementation when mappedAtCreation == true\nRangeError: createBuffer failed";
        assert!(browser_threw(range));
        assert!(threw_detail(range).starts_with("the browser's graphics stopped answering (RangeError: createBuffer failed, size (204064)"), "{}", threw_detail(range));
        assert!(threw_out_of_memory("GPUDevice.createBuffer: RangeError: createBuffer failed, size (204064) is too large for the implementation when mappedAtCreation == true"));
        assert!(threw_out_of_memory("GPUDevice.createBuffer: RangeError: Failed to execute 'createBuffer' on 'GPUDevice': createBuffer failed, size (1099511627776) is too large for the implementation when mappedAtCreation == true"), "Chrome's words in the page test");
        assert!(!threw_out_of_memory("GPUDevice.createBuffer: Unable to create buffer."), "the control: Safari's lost device");
        assert!(!threw_out_of_memory("GPUQueue.writeTexture: RangeError: offset"), "the control: not createBuffer's");
    }

    /// The NVIDIA crash report's words (2026-11-21, "In Surface::configure
    /// Invalid surface") are the window's surface's, as an acquire's are;
    /// the controls: a buffer's or a pipeline's validation error is not.
    #[test]
    fn surface_errors_are_the_windows() {
        assert!(is_surface_error("Validation Error\n\nCaused by:\n  In Surface::configure\n    Invalid surface\n"));
        assert!(is_surface_error("Validation Error\n\nCaused by:\n  In Surface::get_current_texture_view\n    Surface is not configured for presentation\n"));
        assert!(!is_surface_error("Validation Error\n\nCaused by:\n  In Device::create_buffer, label = 'vertices'\n    Buffer size 0 is invalid\n"), "the control");
        assert!(!is_surface_error("In a render pass\n  Surface texture used after present"), "the control: a pass's words, not a surface call's");
    }

    /// Live crash report 5605's words are the window's texture gone; the
    /// controls: a named texture destroyed under a pass is the game's own
    /// (a fault to see, still wgpu's panic), and a submit's other errors.
    #[test]
    fn the_window_texture_gone_is_the_surfaces() {
        let report = "Validation Error\n\nCaused by:\n  In Queue::submit\n    Validation Error\n\nCaused by:\n  In Queue::submit\n    In a pass parameter\n      Texture with '' label has been destroyed\n";
        assert!(is_window_texture_gone(report));
        assert!(!is_window_texture_gone(&report.replace("''", "'map tile'")), "the control: a texture of the game's");
        assert!(!is_window_texture_gone("Validation Error\n\nCaused by:\n  In Queue::submit\n    Buffer with 'vertices' label has been destroyed\n"), "the control: a buffer");
    }

    #[test]
    fn test_specs() {
        assert_eq!(TestSpec::parse("4000"), Some(TestSpec { at: 4000, frame: false, again: false }));
        assert_eq!(TestSpec::parse("4000,frame"), Some(TestSpec { at: 4000, frame: true, again: false }));
        assert_eq!(TestSpec::parse("4000,again,frame"), Some(TestSpec { at: 4000, frame: true, again: true }));
        // the control: what is not a spec is none
        assert_eq!(TestSpec::parse("soon"), None);
        assert_eq!(TestSpec::parse("4000,twice"), None);
    }
}
