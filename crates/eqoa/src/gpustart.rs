//! A start that dies inside the graphics driver, natively (F3 crash
//! 20261025-180337: Windows, an Intel HD Graphics 630 on Vulkan, "attempting
//! to launch client and it closes itself"; the log's last line the window's
//! place, its next would have been the present mode): no panic is caught
//! there, the driver takes the program down. So a start writes a marker
//! (`gpu-start.txt` in the config directory, `gpu-start-<n>.txt` for window
//! n beside it) naming the graphics APIs it tries before it makes the
//! instance, and takes it away once the window's pipelines are made
//! (`viewer`'s `attach`); a marker found at a start is a start that never got
//! that far, and this one tries the platform's other API (Windows: DirectX 12
//! after Vulkan; Linux: OpenGL). An API that started where the first died is
//! kept (`gpu.opt`), so the player is not left with every other start dying.
//! One that gives no adapter for the window is passed over for the usual
//! ones (`candidates`). Under Wine (Steam's Proton) DirectX 12 is never
//! asked for (`under_wine`). `WGPU_BACKEND` set by hand wins over all of it.
//! Each step goes in the log, which says where a start stopped.
//!
//! A Windows start whose adapter draws without the graphics card asks OpenGL
//! for the card (`Start::wants_card`), under a marker of its own word: what
//! OpenGL cannot give leaves the start as it was, and a death there is not
//! tried again.
//!
//! A DirectX 12 kept so never traces rays here (wgpu's DirectX 12 compiles
//! with FXC: no ray queries), so Ray Tracing turned on looks at the
//! machine's Vulkan in play and, where its adapter traces, the device is
//! made again on Vulkan under the same marker (`Retry`): kept in `gpu.opt`
//! once it gets through, the next starts' fallback as before if it dies
//! (2026-12-07, an RTX 5070 Laptop kept on DirectX 12 by a start that
//! stopped once: every ray tracing option on, nothing traced, the menu
//! saying the card could not).

use render::wgpu::{Backend, Backends};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The word a marker carries when the try it stands for put the game on
/// Vulkan for Ray Tracing (`Retry`): a death there is that try's.
const FOR_TRACING: &str = "for-ray-tracing";
/// The word `gpu.opt` keeps once such a try stopped the game here, or
/// failed: Ray Tracing tries Vulkan by itself no more, only when the player
/// turns it on again (`turned_on`).
const DIED_TRACING: &str = "vulkan-died-tracing";
/// The word a marker carries while OpenGL is asked for the graphics card
/// (`Start::for_card`): a death there is OpenGL's, on a machine the game
/// runs on without it.
const FOR_CARD: &str = "for-the-card";
/// The word `gpu.opt` keeps once OpenGL stopped a start so: it is asked for
/// the card here no more.
const DIED_CARD: &str = "opengl-died-for-the-card";

/// Whether this run's start chose its API (`Start::begin`; not under
/// `WGPU_BACKEND`, nor offscreen): only then does Ray Tracing try another.
static CHOSE: AtomicBool = AtomicBool::new(false);
/// Whether a try of Vulkan for Ray Tracing died or failed here (`DIED_TRACING`).
static DIED: AtomicBool = AtomicBool::new(false);
/// Whether the player turned Ray Tracing on since (`turned_on`).
static ASKED: AtomicBool = AtomicBool::new(false);
/// Whether this run looked at Vulkan for Ray Tracing (`try_now`).
static LOOKED: AtomicBool = AtomicBool::new(false);
/// What that look found: its adapter traces, and gives a ray's hit back.
static FOUND: Mutex<Option<(bool, bool)>> = Mutex::new(None);

/// What a start tries, and its marker.
pub struct Start {
    marker: Option<PathBuf>,
    /// `gpu.opt`
    kept_path: Option<PathBuf>,
    /// the APIs this start tries; None: wgpu's own choice (`WGPU_BACKEND`,
    /// else every primary one)
    pub backends: Option<Backends>,
    /// kept as the one that works once this start gets through
    keep: bool,
    /// the start that died was Ray Tracing's try of Vulkan: kept with
    /// `DIED_TRACING`
    died_tracing: bool,
    /// OpenGL is not asked for the graphics card: it stopped a start here
    /// (`DIED_CARD`), or `WGPU_BACKEND` chooses
    no_opengl: bool,
}

/// This window's marker and `gpu.opt`, in the config directory: a window's
/// own marker, named as its log is (`report`: window 1's plain).
fn files() -> (Option<PathBuf>, Option<PathBuf>) {
    let dir = crate::settings::config_dir();
    let n = crate::multibox::place() + 1;
    let name = if n == 1 { "gpu-start.txt".to_string() } else { format!("gpu-start-{n}.txt") };
    (dir.as_ref().map(|d| d.join(name)), dir.as_ref().map(|d| d.join("gpu.opt")))
}

/// Whether a marker's or `gpu.opt`'s words hold `word`.
fn has(text: &str, word: &str) -> bool {
    text.split_whitespace().any(|w| w == word)
}

/// What `gpu.opt` keeps of `b`, with the deaths of Ray Tracing's try
/// (`tracing`) and of OpenGL's for the card (`card`); empty where there is
/// nothing to keep.
fn kept_text(b: Backends, tracing: bool, card: bool) -> String {
    let mut v = vec![names(b)];
    if tracing {
        v.push(DIED_TRACING.to_string());
    }
    if card {
        v.push(DIED_CARD.to_string());
    }
    v.retain(|w| !w.is_empty());
    v.join(" ")
}

/// `gpu.opt` (`k`) without the API it keeps. OpenGL's word stays
/// (`DIED_CARD`), Ray Tracing's where `tracing`; no file where none is left.
fn forget(k: &std::path::Path, tracing: bool) {
    let Ok(text) = std::fs::read_to_string(k) else { return };
    let words = kept_text(Backends::empty(), tracing && has(&text, DIED_TRACING), has(&text, DIED_CARD));
    let _ = if words.is_empty() { std::fs::remove_file(k) } else { std::fs::write(k, words) };
}

/// The APIs named as the marker and `gpu.opt` keep them.
fn names(b: Backends) -> String {
    let mut v = Vec::new();
    for (f, n) in [(Backends::VULKAN, "vulkan"), (Backends::DX12, "dx12"), (Backends::METAL, "metal"), (Backends::GL, "gl")] {
        if b.contains(f) {
            v.push(n);
        }
    }
    v.join(" ")
}

fn parse(s: &str) -> Backends {
    let mut b = Backends::empty();
    for w in s.split_whitespace() {
        b |= match w {
            "vulkan" => Backends::VULKAN,
            "dx12" => Backends::DX12,
            "metal" => Backends::METAL,
            "gl" => Backends::GL,
            _ => Backends::empty(),
        };
    }
    b
}

/// Whether the program runs under Wine (Steam's Proton): Wine's ntdll exports
/// `wine_get_version`, Windows' does not. Its DirectX 12 compiles a shader
/// with Wine's own D3DCompile, which cannot compile the sampler arrays wgpu's
/// DirectX 12 shaders declare ("Shader model 5.1+ resource array"), so no
/// pipeline with a texture can be made there: a Steam Deck kept on DirectX 12
/// after one stopped start then crashed at every start (2026-12-25).
pub fn under_wine() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        let name: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
        // SAFETY: a module every process has loaded, asked for one export
        unsafe {
            let m = GetModuleHandleW(name.as_ptr());
            !m.is_null() && GetProcAddress(m, c"wine_get_version".as_ptr().cast()).is_some()
        }
    }
    #[cfg(not(windows))]
    false
}

/// The platform's other API after `died`: the one to try next, if any.
/// Under Wine (`wine`) never DirectX 12: OpenGL, as on Linux.
fn fallback(died: Backends, wine: bool) -> Option<Backends> {
    if cfg!(windows) && !wine && died.contains(Backends::VULKAN) {
        Some(Backends::DX12)
    } else if (cfg!(target_os = "linux") || wine) && died.contains(Backends::VULKAN) {
        Some(Backends::GL)
    } else {
        None
    }
}

/// What to try, given the marker a start before left (`died`) and the API a
/// start like this kept (`kept`): a death falls back once, a fallback that
/// died too goes back to wgpu's own choice. Under Wine a kept DirectX 12 is
/// passed over.
fn choose(died: Option<Backends>, kept: Option<Backends>, wine: bool) -> (Option<Backends>, bool) {
    let usable = |k: Backends| if wine { k - Backends::DX12 } else { k };
    match died {
        Some(d) => match fallback(d, wine) {
            Some(f) => (Some(f), true),
            None => (None, false),
        },
        None => (kept.map(usable).filter(|k| !k.is_empty()), false),
    }
}

/// What a Windows start asks of the instance when nothing chose (no
/// `WGPU_BACKEND`, no marker, nothing kept): the primary APIs, Vulkan and
/// DirectX 12, never OpenGL. wgpu's own choice there holds OpenGL too, and its
/// Windows OpenGL (WGL) setup can die while the instance is made, before any
/// adapter is asked for, on a machine that draws with Vulkan (Heirloom
/// petition 3308 and F3 20261126-014252: an AMD Radeon Vega 8 on Vulkan,
/// "wgpu-hal-30.0.1/src/gles/wgl.rs:173:46: called `Result::unwrap()` on an
/// `Err` value ... The operation completed successfully", twice in a day).
/// Under Wine, the primary ones without DirectX 12 (`under_wine`).
/// Elsewhere, and whenever something chose, the choice as it was.
fn instance_backends(chosen: Option<Backends>, windows: bool, wine: bool) -> Option<Backends> {
    match chosen {
        None if wine => Some(Backends::PRIMARY - Backends::DX12),
        None if windows => Some(Backends::PRIMARY),
        other => other,
    }
}

/// The APIs a start asks for an adapter, in order, until one gives one: what
/// it chose (None: wgpu's own choice); then, where it chose, the usual ones
/// again (a fallback's OpenGL can have no adapter for the window: a Linux
/// crash of 2026-12-24, "NotFound ... incompatible surface"); then OpenGL,
/// which the usual ones leave out on Windows.
pub fn candidates(chosen: Option<Backends>, windows: bool, wine: bool) -> Vec<Option<Backends>> {
    let usual = instance_backends(None, windows, wine);
    let mut v = vec![chosen];
    if chosen.is_some() && chosen != usual {
        v.push(usual);
    }
    if usual.is_some_and(|u| !u.contains(Backends::GL)) && !chosen.is_some_and(|c| c.contains(Backends::GL)) {
        v.push(Some(Backends::GL));
    }
    v
}

impl Start {
    /// Before the instance is made: the marker read, the choice made and
    /// logged, the marker written.
    pub fn begin() -> Start {
        if std::env::var_os("WGPU_BACKEND").is_some() {
            eprintln!("graphics: WGPU_BACKEND chooses");
            return Start { marker: None, kept_path: None, backends: None, keep: false, died_tracing: false, no_opengl: true };
        }
        CHOSE.store(true, Ordering::Relaxed);
        let (marker, kept_path) = files();
        Start::from_files(marker, kept_path)
    }

    /// `begin` with its files named.
    fn from_files(marker: Option<PathBuf>, kept_path: Option<PathBuf>) -> Start {
        let died_text = marker.as_ref().and_then(|m| std::fs::read_to_string(m).ok());
        let kept_words = kept_path.as_ref().and_then(|k| std::fs::read_to_string(k).ok());
        let kept = kept_words.as_deref().map(parse);
        // OpenGL, asked for the card, stopped the last start: the APIs the
        // game runs on did not, and OpenGL is not asked so again
        let card_died = died_text.as_deref().is_some_and(|t| has(t, FOR_CARD));
        let died = died_text.as_deref().filter(|_| !card_died).map(parse);
        let no_opengl = card_died || kept_words.as_deref().is_some_and(|t| has(t, DIED_CARD));
        if card_died {
            eprintln!("graphics: OpenGL stopped the last start as it was asked for the graphics card: not asked again (gpu.opt)");
            if let Some(k) = &kept_path {
                let tracing = kept_words.as_deref().is_some_and(|t| has(t, DIED_TRACING));
                let _ = std::fs::write(k, kept_text(kept.unwrap_or(Backends::empty()), tracing, true));
            }
        }
        // Ray Tracing's try of Vulkan died (its marker's word), or one did
        // before (`gpu.opt`'s): not tried by itself again
        let died_tracing = died_text.as_deref().is_some_and(|t| has(t, FOR_TRACING));
        DIED.store(died_tracing || kept_words.as_deref().is_some_and(|t| has(t, DIED_TRACING)), Ordering::Relaxed);
        if died_tracing {
            eprintln!("graphics: the last try of Vulkan for Ray Tracing stopped the game: Ray Tracing tries it again only when turned on again");
        }
        let wine = under_wine();
        if wine && kept.is_some_and(|k| k.contains(Backends::DX12)) {
            eprintln!("graphics: DirectX 12 is not used under Wine (Proton)");
        }
        let (backends, keep) = choose(died, kept, wine);
        match (died, backends) {
            (Some(d), Some(b)) => eprintln!("graphics: the last start stopped while starting {}: trying {}", names(d), names(b)),
            (Some(d), None) => eprintln!("graphics: the last start stopped while starting {}: trying the usual way again", names(d)),
            // Vulkan is kept by Ray Tracing's try alone (`Retry::done`)
            (None, Some(b)) => eprintln!("graphics: {} (kept in gpu.opt: {})", names(b), if b == Backends::VULKAN { "it traces rays here" } else { "another API died here before" }),
            (None, None) => {}
        }
        if died.is_some() && backends.is_none() {
            // what was kept died too: forget it
            if let Some(k) = &kept_path {
                forget(k, false);
            }
        }
        let backends = instance_backends(backends, cfg!(windows), wine);
        let trying = backends.unwrap_or(Backends::PRIMARY);
        if let Some(m) = &marker {
            let _ = std::fs::write(m, names(trying));
        }
        Start { marker, kept_path, backends, keep, died_tracing, no_opengl }
    }

    /// What the start chose gave the window no adapter, and `now` is tried
    /// (`candidates`): what was kept is forgotten (but for its words), and
    /// the marker names what is tried now.
    pub fn no_adapter(&mut self, now: Option<Backends>) {
        if let Some(k) = &self.kept_path {
            forget(k, true);
        }
        self.keep = false;
        self.backends = now;
        if let Some(m) = &self.marker {
            let _ = std::fs::write(m, names(now.unwrap_or(Backends::PRIMARY)));
        }
    }

    /// Whether OpenGL is asked for the graphics card: the adapter the start
    /// got draws without it (`soft`: `software`), OpenGL comes after the try
    /// that gave it (`got`, of `tries`: `candidates`), and it stopped no
    /// start here when it was asked before.
    ///
    /// Windows 10 and 11 always have such an adapter (DirectX 12's "Microsoft
    /// Basic Render Driver"), so a start that left OpenGL for when no adapter
    /// came (`instance_backends`, since 2026-11-26) never got to it there: a
    /// card with neither Vulkan nor the DirectX 12 wgpu asks for (resource
    /// binding tier 2) played without the card, very slowly (GitHub issue 195:
    /// a GeForce GTX 560 Ti; Intel's HD Graphics up to the 4600 are such too).
    pub fn wants_card(&self, soft: bool, got: usize, tries: &[Option<Backends>]) -> bool {
        soft && !self.no_opengl && tries.iter().skip(got + 1).any(|t| *t == Some(Backends::GL))
    }

    /// Before OpenGL is asked for the card: the marker says so.
    pub fn for_card(&self) {
        if let Some(m) = &self.marker {
            let _ = std::fs::write(m, format!("{} {FOR_CARD}", names(Backends::GL)));
        }
    }

    /// OpenGL gave the card: the start goes on with it, the marker standing
    /// until the pipelines are made (`done`).
    pub fn card(&mut self) {
        self.backends = Some(Backends::GL);
    }

    /// OpenGL gave no card: the start goes on with the adapter it had, and
    /// the marker names that one's APIs again.
    pub fn no_card(&self) {
        if let Some(m) = &self.marker {
            let _ = std::fs::write(m, names(self.backends.unwrap_or(Backends::PRIMARY)));
        }
    }

    /// The window's pipelines are made: the marker gone, and an API that
    /// started where another died kept.
    pub fn done(&self) {
        if let Some(m) = &self.marker {
            let _ = std::fs::remove_file(m);
        }
        if self.keep
            && let (Some(b), Some(k)) = (self.backends, &self.kept_path)
        {
            let _ = std::fs::write(k, kept_text(b, self.died_tracing, self.no_opengl));
            eprintln!("graphics: {} works here: kept for the next starts (gpu.opt)", names(b));
        }
    }
}

/// What Vulkan is to Ray Tracing where the game's adapter cannot trace (the
/// options' notes, `try_now`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vulkan {
    /// none to try: the game is on Vulkan already, or on nothing yet, or on
    /// a platform without it (a Mac)
    None,
    /// the game is on another API chosen by hand (`WGPU_BACKEND`, or the
    /// shot and test tools' offscreen window): needed, never tried
    Needed,
    /// the game is on another API this start chose (`gpu.opt`'s fallback,
    /// or wgpu's own pick): Ray Tracing on tries Vulkan's adapter (not looked
    /// at yet, or it traces)
    Tries,
    /// that try stopped the game or failed here before (`DIED_TRACING`), and
    /// the player has not turned Ray Tracing on since (`turned_on`)
    Failed,
    /// looked at this run: Vulkan's adapter cannot trace (with `gi`: or
    /// cannot give a ray's hit back, which Traced Light and Traced
    /// Reflections need)
    Cannot,
}

/// `vulkan` of its facts: whether the platform has Vulkan beside its other
/// API (`platform`), whether the start chose (`chose`), the game's API
/// (`api`), a try's death here (`died`), the player's turning Ray Tracing on
/// since (`asked`), and what this run's look found (`found`: traces, gives
/// a hit back).
fn vulkan_of(platform: bool, chose: bool, api: Option<Backend>, died: bool, asked: bool, found: Option<(bool, bool)>, gi: bool) -> Vulkan {
    if !platform || !matches!(api, Some(Backend::Dx12 | Backend::Gl)) {
        return Vulkan::None;
    }
    if !chose {
        return Vulkan::Needed;
    }
    match found {
        Some((false, _)) => Vulkan::Cannot,
        Some((true, false)) if gi => Vulkan::Cannot,
        _ if died && !asked => Vulkan::Failed,
        _ => Vulkan::Tries,
    }
}

/// What Vulkan is to Ray Tracing here, the game's adapter being on `api`
/// (`render::rt::adapter_api`); `gi`: for Traced Light or Traced
/// Reflections (a ray's hit given back).
pub fn vulkan(api: Option<Backend>, gi: bool) -> Vulkan {
    let found = FOUND.lock().ok().and_then(|f| *f);
    vulkan_of(cfg!(any(windows, target_os = "linux")), CHOSE.load(Ordering::Relaxed), api, DIED.load(Ordering::Relaxed), ASKED.load(Ordering::Relaxed), found, gi)
}

/// Whether Ray Tracing, on where the game's adapter (on `api`) cannot
/// trace, looks at Vulkan now (`Retry`): where `vulkan` says it tries, the
/// first time this run (the machine's cards do not change), or again once
/// the player turned Ray Tracing on since (`turned_on`).
///
/// A start does not choose Vulkan for Ray Tracing by itself: only a look at
/// the machine's Vulkan tells whether its adapter traces at all, and a start
/// that guessed would put a machine whose Vulkan died (often one that cannot
/// trace, F3's Intel HD 630) back on it for nothing. The look is made in
/// play, under the marker, and a device that gets through on Vulkan is kept
/// in `gpu.opt`, so the starts after it are on Vulkan from the first frame.
/// A try that dies is not made by itself again (it would stop every other
/// start), only when the player turns Ray Tracing on again.
pub fn try_now(api: Option<Backend>) -> bool {
    if vulkan(api, false) != Vulkan::Tries {
        return false;
    }
    let asked = ASKED.swap(false, Ordering::Relaxed);
    tries(!LOOKED.swap(true, Ordering::Relaxed), asked)
}

/// `try_now`'s once a run, or again when asked.
fn tries(first: bool, asked: bool) -> bool {
    first || asked
}

/// The player turned Ray Tracing on (the options): a try of Vulkan that
/// failed here before is made again.
pub fn turned_on() {
    ASKED.store(true, Ordering::Relaxed);
}

/// What the look at Vulkan found (`Retry`): its adapter traces, and gives a
/// ray's hit back.
pub fn found(traces: bool, returns: bool) {
    if let Ok(mut f) = FOUND.lock() {
        *f = Some((traces, traces && returns));
    }
}

/// Ray Tracing's try of Vulkan in play (`try_now`): the window's marker
/// names Vulkan for Ray Tracing from before Vulkan's instance is made until
/// its device is on the window, so a try that dies in the driver is the next
/// start's fallback (`Start::begin`), and then not made by itself again.
pub struct Retry {
    marker: Option<PathBuf>,
    kept_path: Option<PathBuf>,
}

impl Retry {
    /// Before Vulkan's instance is made: the marker written.
    pub fn begin() -> Retry {
        let (marker, kept_path) = files();
        Retry::at(marker, kept_path)
    }

    fn at(marker: Option<PathBuf>, kept_path: Option<PathBuf>) -> Retry {
        if let Some(m) = &marker {
            let _ = std::fs::write(m, format!("{} {FOR_TRACING}", names(Backends::VULKAN)));
        }
        Retry { marker, kept_path }
    }

    /// Vulkan's device is on the window: the marker gone, Vulkan kept for the
    /// next starts (a try's death before forgotten).
    pub fn done(self) {
        if let Some(m) = &self.marker {
            let _ = std::fs::remove_file(m);
        }
        if let Some(k) = &self.kept_path {
            let _ = std::fs::write(k, names(Backends::VULKAN));
        }
        DIED.store(false, Ordering::Relaxed);
        eprintln!("graphics: vulkan works here for Ray Tracing: kept for the next starts (gpu.opt)");
    }

    /// Vulkan's adapter cannot trace: nothing tried, the marker gone.
    pub fn abandon(self) {
        if let Some(m) = &self.marker {
            let _ = std::fs::remove_file(m);
        }
    }

    /// Vulkan's device could not be made on the window (an error, not a
    /// death): the marker gone, and `gpu.opt` says so beside what it keeps,
    /// as a death would (`DIED_TRACING`).
    pub fn failed(self) {
        if let Some(m) = &self.marker {
            let _ = std::fs::remove_file(m);
        }
        if let Some(k) = &self.kept_path {
            let text = std::fs::read_to_string(k).unwrap_or_default();
            if !has(&text, DIED_TRACING) {
                let _ = std::fs::write(k, format!("{} {DIED_TRACING}", text.trim()).trim_start());
            }
        }
        DIED.store(true, Ordering::Relaxed);
    }
}

/// What `gpu.opt` keeps after Vulkan's swap chain took the game down in
/// play (`after_swapchain_crash`), or None where nothing changes: on
/// Windows only, DirectX 12 kept and Ray Tracing's own try of Vulkan marked
/// as died (`DIED_TRACING`: it tries Vulkan again only when the player turns
/// Ray Tracing on again).
fn swapchain_crash_text(windows: bool) -> Option<String> {
    windows.then(|| kept_text(Backends::DX12, true, false))
}

/// Live 6094-6095 (Sable, an RX 6700 XT on Windows, two crashes in 80
/// seconds, the second 13 s into a login; 23 reports of the family since
/// 11-24 on Intel, NVIDIA and AMD): wgpu-hal's "Trying to destroy a
/// SwapchainAcquireSemaphore that is still in use by a SurfaceTexture"
/// still takes the game down outside the three places `viewer`'s `Gfx`
/// catches it (Heirloom 4150), and only on Vulkan on Windows. A crash of it
/// keeps DirectX 12 for the next starts, as a start that died on Vulkan
/// does (`fallback`), so the player is not crashed again and again.
/// `WGPU_BACKEND` set by hand still wins.
pub fn after_swapchain_crash() {
    if let (Some(text), (_, Some(k))) = (swapchain_crash_text(cfg!(windows) && !under_wine()), files()) {
        let _ = std::fs::write(k, text);
    }
}

/// A step of a start, in the log.
pub fn step(what: &str) {
    eprintln!("graphics: {what}");
}

/// Whether the adapter named `name` draws without the graphics card: a CPU
/// device by the driver's word (`cpu`), or one named as a software renderer
/// (Mesa's llvmpipe, lavapipe and softpipe, SwiftShader, a "Software
/// Renderer", Windows' WARP: "Microsoft Basic Render Driver"). The page's
/// list is the same (`web/main.js`'s SOFTWARE, F3 20261027-003944).
pub fn software(name: &str, cpu: bool) -> bool {
    let n = name.to_ascii_lowercase();
    cpu || ["llvmpipe", "lavapipe", "softpipe", "swiftshader", "software", "basic render driver"].iter().any(|s| n.contains(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_that_died_on_vulkan_tries_the_other_api() {
        let both = Backends::VULKAN | Backends::DX12;
        if cfg!(windows) {
            assert_eq!(choose(Some(both), None, false), (Some(Backends::DX12), true));
            // DirectX 12 died too: wgpu's own choice again
            assert_eq!(choose(Some(Backends::DX12), Some(Backends::DX12), false), (None, false));
        } else if cfg!(target_os = "linux") {
            assert_eq!(choose(Some(Backends::VULKAN), None, false), (Some(Backends::GL), true));
            assert_eq!(choose(Some(Backends::GL), Some(Backends::GL), false), (None, false));
        }
        // kept from a start before: used, not kept again
        assert_eq!(choose(None, Some(Backends::DX12), false), (Some(Backends::DX12), false));
        // the control: nothing died and nothing kept, wgpu chooses
        assert_eq!(choose(None, None, false), (None, false));
        // a Mac has no other API
        assert_eq!(fallback(Backends::METAL, false), None);
    }

    /// The software renderers are told by name or by the driver's device
    /// type; the control: graphics cards are not.
    #[test]
    fn a_swap_chain_crash_keeps_directx_12_on_windows() {
        let t = swapchain_crash_text(true).unwrap();
        assert_eq!(parse(&t), Backends::DX12, "{t}");
        assert!(has(&t, DIED_TRACING), "Ray Tracing does not try Vulkan by itself again: {t}");
        assert_eq!(choose(None, Some(parse(&t)), false), (Some(Backends::DX12), false), "the next start takes it");
        assert_eq!(swapchain_crash_text(false), None, "the control: elsewhere nothing changes");
    }

    #[test]
    fn a_software_adapter_is_told_apart() {
        for n in ["llvmpipe (LLVM 15.0.7, 256 bits)", "Microsoft Basic Render Driver", "SwiftShader Device (Subzero)", "Apple Software Renderer"] {
            assert!(software(n, false), "{n}");
        }
        assert!(software("Some Adapter", true), "a CPU device by its type");
        for n in ["AMD Radeon RX 6600 (RADV NAVI23)", "NVIDIA GeForce RTX 3060", "Intel(R) UHD Graphics 630", "Apple M1"] {
            assert!(!software(n, false), "the control: {n}");
        }
    }

    /// A Windows start that nothing chose asks for the primary APIs, never
    /// OpenGL, whose Windows setup can die while the instance is made
    /// (petition 3308). The controls: a choice (a fallback, something kept)
    /// stands as it was, and elsewhere nothing chosen is still wgpu's own.
    #[test]
    fn windows_asks_no_opengl_unless_chosen() {
        let b = instance_backends(None, true, false).expect("a choice on Windows");
        assert!(!b.contains(Backends::GL), "no OpenGL: {b:?}");
        assert!(b.contains(Backends::VULKAN) && b.contains(Backends::DX12), "Vulkan and DirectX 12: {b:?}");
        assert_eq!(instance_backends(Some(Backends::DX12), true, false), Some(Backends::DX12), "the control: a fallback stands");
        assert_eq!(instance_backends(Some(Backends::GL), true, false), Some(Backends::GL), "the control: a kept OpenGL stands");
        assert_eq!(instance_backends(None, false, false), None, "the control: elsewhere wgpu chooses");
    }

    /// Under Wine DirectX 12 is never asked for: not by the usual choice, not
    /// after Vulkan died, not from `gpu.opt` (a Steam Deck's, 2026-12-25,
    /// crashed at every start on it). The controls: Windows itself as before.
    #[test]
    fn wine_asks_no_directx_12() {
        let b = instance_backends(None, true, true).expect("a choice under Wine");
        assert!(b.contains(Backends::VULKAN) && !b.contains(Backends::DX12), "{b:?}");
        assert_eq!(fallback(Backends::VULKAN, true), Some(Backends::GL));
        assert_eq!(choose(None, Some(Backends::DX12), true), (None, false), "a kept DirectX 12 passed over");
        assert_eq!(choose(None, Some(Backends::GL), true), (Some(Backends::GL), false), "the control: a kept OpenGL stands");
        assert_eq!(choose(Some(Backends::DX12), None, true), (None, false));
        assert_eq!(choose(None, Some(Backends::DX12), false), (Some(Backends::DX12), false), "the control: on Windows it stands");
    }

    /// An adapter asked of the choice first, then the usual APIs, then OpenGL.
    #[test]
    fn a_start_with_no_adapter_asks_the_others() {
        let primary = Some(Backends::PRIMARY);
        let gl = Some(Backends::GL);
        // Windows: nothing chosen is the primary ones, then OpenGL
        assert_eq!(candidates(primary, true, false), vec![primary, gl]);
        assert_eq!(candidates(Some(Backends::DX12), true, false), vec![Some(Backends::DX12), primary, gl]);
        // Linux: a fallback's OpenGL, then wgpu's own choice; nothing chosen
        // is wgpu's own, every API, asked once
        assert_eq!(candidates(gl, false, false), vec![gl, None]);
        assert_eq!(candidates(None, false, false), vec![None], "the control");
        // Wine: Vulkan, then OpenGL, never DirectX 12
        let wine = instance_backends(None, true, true);
        assert_eq!(candidates(wine, true, true), vec![wine, gl]);
        assert!(candidates(gl, true, true).iter().flatten().all(|b| !b.contains(Backends::DX12)));
    }

    /// A fallback kept that gives no adapter is forgotten (Ray Tracing's word
    /// kept), and the marker names what is tried instead. The control: a
    /// start that got through keeps it.
    #[test]
    fn a_fallback_with_no_adapter_is_forgotten() {
        let dir = std::env::temp_dir().join(format!("eqoa-gpustart-noadapter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (marker, kept) = (dir.join("gpu-start.txt"), dir.join("gpu.opt"));
        for (before, after) in [("gl", None), ("gl vulkan-died-tracing", Some(DIED_TRACING))] {
            std::fs::write(&kept, before).unwrap();
            let mut s = Start { marker: Some(marker.clone()), kept_path: Some(kept.clone()), backends: Some(Backends::GL), keep: true, died_tracing: false, no_opengl: false };
            s.no_adapter(None);
            assert_eq!((s.backends, s.keep), (None, false));
            assert_eq!(std::fs::read_to_string(&marker).unwrap(), names(Backends::PRIMARY));
            s.done();
            assert_eq!(std::fs::read_to_string(&kept).ok().as_deref(), after, "from {before}");
            assert!(!marker.exists(), "got through");
        }
        let s = Start { marker: Some(marker.clone()), kept_path: Some(kept.clone()), backends: Some(Backends::GL), keep: true, died_tracing: false, no_opengl: false };
        s.done();
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "gl", "the control: kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// OpenGL is asked for the card where a Windows start got only an adapter
    /// that draws without it, Windows' own that is always there. The
    /// controls: a card at once; OpenGL asked already, or not among the
    /// platform's tries (Linux: wgpu's own choice holds it); and where it
    /// stopped a start before.
    #[test]
    fn opengl_is_asked_for_the_card() {
        let start = |no_opengl| Start { marker: None, kept_path: None, backends: None, keep: false, died_tracing: false, no_opengl };
        let windows = candidates(instance_backends(None, true, false), true, false);
        assert!(start(false).wants_card(software("Microsoft Basic Render Driver", true), 0, &windows), "a GTX 560 Ti's Windows");
        assert!(!start(false).wants_card(software("NVIDIA GeForce RTX 3060", false), 0, &windows), "the control: a card");
        assert!(!start(false).wants_card(true, 1, &windows), "the control: the software adapter is OpenGL's");
        assert!(!start(true).wants_card(true, 0, &windows), "the control: it stopped a start");
        // DirectX 12 kept after a death on Vulkan, and Wine's Vulkan
        assert!(start(false).wants_card(true, 0, &candidates(Some(Backends::DX12), true, false)));
        assert!(start(false).wants_card(true, 0, &candidates(instance_backends(None, true, true), true, true)));
        for linux in [None, Some(Backends::GL)] {
            assert!(!start(false).wants_card(true, 0, &candidates(linux, false, false)), "the control: Linux ({linux:?})");
        }
    }

    /// The files as OpenGL is asked for the card: the marker names it with its
    /// word, and names the adapter's own APIs again where it gave none. A
    /// start that died there leaves the start after it as it was, the API it
    /// keeps too, but for OpenGL, which that one and those after it ask no
    /// more. The control: OpenGL's death as the start's own API is a death.
    #[test]
    fn opengl_asked_for_the_card_leaves_its_files() {
        let dir = std::env::temp_dir().join(format!("eqoa-gpustart-card-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (marker, kept) = (dir.join("gpu-start.txt"), dir.join("gpu.opt"));
        let read = |p: &PathBuf| std::fs::read_to_string(p).ok();
        let begin = || Start::from_files(Some(marker.clone()), Some(kept.clone()));
        for before in [None, Some("dx12"), Some("dx12 vulkan-died-tracing")] {
            let _ = std::fs::remove_file(&kept);
            if let Some(b) = before {
                std::fs::write(&kept, b).unwrap();
            }
            let s = begin();
            let (own, asked) = (s.backends, read(&marker));
            assert!(!s.no_opengl);
            s.for_card();
            assert_eq!(read(&marker).as_deref(), Some("gl for-the-card"));
            s.no_card();
            assert_eq!(read(&marker), asked, "it gave none: the start's own again");
            // it dies there
            s.for_card();
            for _ in 0..2 {
                let s = begin();
                assert_eq!((s.backends, s.keep, s.no_opengl), (own, false, true), "after {before:?}");
                assert_eq!(read(&kept), Some(format!("{} {DIED_CARD}", before.unwrap_or_default()).trim_start().to_string()));
                s.done();
                assert!(read(&marker).is_none(), "got through");
            }
            // an adapter it kept that is there no more: its words stay
            let mut s = begin();
            s.no_adapter(None);
            let words = if before.is_some_and(|b| has(b, DIED_TRACING)) { format!("{DIED_TRACING} {DIED_CARD}") } else { DIED_CARD.to_string() };
            assert_eq!(read(&kept), Some(words));
            s.done();
        }
        // it gave the card: OpenGL's until the pipelines are made, and nothing kept
        std::fs::remove_file(&kept).unwrap();
        let mut s = begin();
        s.for_card();
        s.card();
        assert_eq!((s.backends, read(&marker).as_deref()), (Some(Backends::GL), Some("gl for-the-card")));
        s.done();
        assert_eq!((read(&marker), read(&kept)), (None, None));
        // the control
        std::fs::write(&marker, "gl").unwrap();
        std::fs::write(&kept, "gl").unwrap();
        assert!(!begin().no_opengl);
        assert!(read(&kept).is_none(), "forgotten as before");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ray Tracing tries Vulkan where the game's adapter cannot trace and is
    /// on DirectX 12 (or OpenGL) that the start chose: a fallback kept in
    /// `gpu.opt`, or wgpu's own pick. The controls: on Vulkan already, a Mac,
    /// an API chosen by hand (needed, never tried), a try that died here
    /// (failed until the player turns Ray Tracing on again), and a look that
    /// found Vulkan's adapter unable.
    #[test]
    fn ray_tracing_tries_vulkan_where_the_start_chose_another_api() {
        let dx12 = Some(Backend::Dx12);
        assert_eq!(vulkan_of(true, true, dx12, false, false, None, false), Vulkan::Tries, "kept DirectX 12, not looked yet");
        assert_eq!(vulkan_of(true, true, Some(Backend::Gl), false, false, None, true), Vulkan::Tries, "Linux's kept OpenGL");
        assert_eq!(vulkan_of(true, true, dx12, false, false, Some((true, true)), true), Vulkan::Tries, "looked: it traces and gives the hit back");
        assert_eq!(vulkan_of(true, true, Some(Backend::Vulkan), false, false, None, false), Vulkan::None, "the control: on Vulkan already");
        assert_eq!(vulkan_of(true, true, None, false, false, None, false), Vulkan::None, "the control: no adapter yet");
        assert_eq!(vulkan_of(false, true, Some(Backend::Metal), false, false, None, false), Vulkan::None, "the control: a Mac");
        assert_eq!(vulkan_of(true, false, dx12, false, false, None, false), Vulkan::Needed, "WGPU_BACKEND chose: needed, never tried");
        assert_eq!(vulkan_of(true, true, dx12, true, false, None, false), Vulkan::Failed, "a try died here");
        assert_eq!(vulkan_of(true, true, dx12, true, true, None, false), Vulkan::Tries, "and the player turned it on again");
        assert_eq!(vulkan_of(true, true, dx12, false, false, Some((false, false)), false), Vulkan::Cannot, "looked: Vulkan's adapter cannot trace");
        assert_eq!(vulkan_of(true, true, dx12, false, false, Some((true, false)), true), Vulkan::Cannot, "Traced Light: it traces but gives no hit back");
        assert_eq!(vulkan_of(true, true, dx12, false, false, Some((true, false)), false), Vulkan::Tries, "the control: Ray Tracing alone needs no hit back");
        assert_eq!(vulkan_of(true, true, dx12, true, true, Some((false, false)), false), Vulkan::Cannot, "asked again, but the look found it unable");
        // once a run, or again when the player turns it on
        assert!(tries(true, false), "the run's first look");
        assert!(!tries(false, false), "not every frame");
        assert!(tries(false, true), "turned on again by the player");
    }

    /// The files through a try (in a folder of the test's own): a try writes
    /// the marker naming Vulkan for Ray Tracing; one that dies is the next
    /// start's fallback, kept with the death's word, which the starts after
    /// it read; one that gets through keeps Vulkan and forgets the death; one
    /// that failed adds the word to what `gpu.opt` keeps; one abandoned
    /// leaves `gpu.opt` as it was. The control: an ordinary start's death
    /// keeps its fallback without the word.
    #[test]
    fn a_try_of_vulkan_for_ray_tracing_leaves_its_files() {
        let dir = std::env::temp_dir().join(format!("eqoa-gpustart-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (marker, kept) = (dir.join("gpu-start.txt"), dir.join("gpu.opt"));
        let read = |p: &PathBuf| std::fs::read_to_string(p).ok();
        // under Wine OpenGL, never DirectX 12 (`wine_asks_no_directx_12`)
        let other = if cfg!(windows) && !under_wine() { Some(Backends::DX12) } else if cfg!(any(windows, target_os = "linux")) { Some(Backends::GL) } else { None };
        std::fs::write(&kept, "dx12").unwrap();
        // the try: the marker names Vulkan for Ray Tracing
        let r = Retry::at(Some(marker.clone()), Some(kept.clone()));
        assert_eq!(read(&marker).as_deref(), Some("vulkan for-ray-tracing"));
        drop(r);
        // it died: the next start falls back and keeps the death's word
        let s = Start::from_files(Some(marker.clone()), Some(kept.clone()));
        if let Some(o) = other {
            assert_eq!((s.backends, s.keep, s.died_tracing), (Some(o), true, true), "the fallback, the death Ray Tracing's");
            s.done();
            assert_eq!(read(&kept), Some(format!("{} {DIED_TRACING}", names(o))));
            assert!(read(&marker).is_none(), "the start got through");
            // the start after it: the fallback kept, the death read
            let s = Start::from_files(Some(marker.clone()), Some(kept.clone()));
            assert_eq!((s.backends, s.keep, s.died_tracing), (Some(o), false, false));
            assert!(DIED.load(Ordering::Relaxed), "a try died here");
            s.done();
            // the player's own try gets through: Vulkan kept, the death forgotten
            Retry::at(Some(marker.clone()), Some(kept.clone())).done();
            assert_eq!(read(&kept).as_deref(), Some("vulkan"));
            assert!(read(&marker).is_none());
            assert!(!DIED.load(Ordering::Relaxed));
            let s = Start::from_files(Some(marker.clone()), Some(kept.clone()));
            assert_eq!(s.backends, Some(Backends::VULKAN), "the next starts on Vulkan");
            s.done();
        }
        // a try that failed: the word beside what is kept, or alone
        std::fs::write(&kept, "dx12").unwrap();
        Retry::at(Some(marker.clone()), Some(kept.clone())).failed();
        assert_eq!(read(&kept), Some(format!("dx12 {DIED_TRACING}")));
        assert!(read(&marker).is_none());
        std::fs::remove_file(&kept).unwrap();
        Retry::at(Some(marker.clone()), Some(kept.clone())).failed();
        assert_eq!(read(&kept).as_deref(), Some(DIED_TRACING), "nothing kept: the word alone");
        let s = Start::from_files(Some(marker.clone()), Some(kept.clone()));
        assert_eq!(s.backends, instance_backends(None, cfg!(windows), under_wine()), "the word alone chooses no API");
        s.done();
        // abandoned (Vulkan's adapter cannot trace): gpu.opt as it was
        std::fs::write(&kept, "dx12").unwrap();
        Retry::at(Some(marker.clone()), Some(kept.clone())).abandon();
        assert_eq!((read(&kept).as_deref(), read(&marker)), (Some("dx12"), None));
        // the control: an ordinary Vulkan start's death keeps no word
        if let Some(o) = other {
            std::fs::remove_file(&kept).unwrap();
            std::fs::write(&marker, "vulkan dx12").unwrap();
            let s = Start::from_files(Some(marker.clone()), Some(kept.clone()));
            assert_eq!((s.backends, s.died_tracing), (Some(o), false));
            s.done();
            assert_eq!(read(&kept), Some(names(o)));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_names_read_back() {
        for b in [Backends::VULKAN, Backends::DX12, Backends::GL, Backends::VULKAN | Backends::DX12, Backends::PRIMARY] {
            assert_eq!(parse(&names(b)) & (Backends::VULKAN | Backends::DX12 | Backends::METAL | Backends::GL), b & (Backends::VULKAN | Backends::DX12 | Backends::METAL | Backends::GL));
        }
        assert_eq!(parse("nonsense"), Backends::empty());
    }
}
