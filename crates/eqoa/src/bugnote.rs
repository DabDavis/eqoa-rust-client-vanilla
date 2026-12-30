//! The client's note with a bug report (go-eqoa-server's 0x7E0F,
//! `net::session::OP_BUG_NOTE`), sent just before a petition goes to a server
//! that offered bug reports (`Session::bug_reports`): what the server cannot
//! know of this client. Its build, the platform, the graphics adapter, the
//! frame rate it draws at, its last stalls (frames a second or more late,
//! `stall::lately`: where their time went, in short; the owner, 2026-12-02,
//! of Freeport's freezes while the Turkey King is up: "we've had many
//! tickets of this"), the controllers connected and how each is read
//! (`input::note`: its layout and where its d-pad comes from), and what it
//! shows of the player and its target (`Play::bug_note`). The GMs read it
//! beside the petition; the player never does, and nothing goes to a server
//! that did not ask. No account name, no address, no file path is in it.

use std::sync::Mutex;

/// The graphics adapter and its backend, as the window's device was made
/// (`set_graphics`).
static GRAPHICS: Mutex<String> = Mutex::new(String::new());
/// A page's browser (`navigator.userAgent`), `set_browser`.
static BROWSER: Mutex<String> = Mutex::new(String::new());
/// The frames drawn: the last one's time (ms) and the interval's running
/// average (ms), `frame_drawn`.
static FRAMES: Mutex<(f64, f64)> = Mutex::new((-1.0, 0.0));

/// The adapter the game draws with.
pub fn set_graphics(info: &render::wgpu::AdapterInfo) {
    *GRAPHICS.lock().unwrap() = graphics_line(&info.name, &format!("{:?}", info.backend), &info.driver, &info.driver_info);
}

/// The adapter, its backend, and its driver where it says one: a freeze or a
/// crash inside the driver goes with its version.
fn graphics_line(name: &str, backend: &str, driver: &str, version: &str) -> String {
    let driver = [driver.trim(), version.trim()].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join(" ");
    let driver = if driver.is_empty() { driver } else { format!(", {driver}") };
    format!("{} ({backend}{driver})", name.trim())
}

/// The page's browser.
#[allow(dead_code)] // natively there is none
pub fn set_browser(user_agent: &str) {
    *BROWSER.lock().unwrap() = user_agent.trim().to_string();
}

/// A frame drawn at `now` (ms): the frame rate's running average moves a
/// twentieth of the way to it, a pause past a second not counted.
pub fn frame_drawn(now: f64) {
    let mut f = FRAMES.lock().unwrap();
    let (last, avg) = *f;
    let dt = now - last;
    if last >= 0.0 && dt > 0.0 && dt < 1000.0 {
        f.1 = if avg == 0.0 { dt } else { avg + (dt - avg) / 20.0 };
    }
    f.0 = now;
}

/// The frames drawn a second, lately; None before any were.
pub fn frame_rate() -> Option<f64> {
    let avg = FRAMES.lock().unwrap().1;
    (avg > 0.0).then(|| 1000.0 / avg)
}

/// The build this client is: CI's commit, a page's build (main.js's
/// `window.eqoaBuild`, the `v/<build>/` it was loaded from: a page is built by
/// `web/build.sh`, not CI, so it carries no commit), else a build of one's own.
pub fn build() -> String {
    match crate::update::COMMIT {
        Some(c) => format!("dev-{}", &c[..c.len().min(7)]),
        None => page_build().map_or_else(|| "local".into(), |b| format!("page {b}")),
    }
}

/// A page's build (`window.eqoaBuild`), None natively or in a page that is
/// not a built one.
fn page_build() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsValue;
        let w = web_sys::window()?;
        js_sys::Reflect::get(&w, &JsValue::from_str("eqoaBuild")).ok()?.as_string().filter(|b| !b.is_empty())
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Where a page keeps its last crash (web/notices.js writes it as the client
/// stops: when, the page's build, the title and the panic's place and words),
/// for the next session's note: the page sends no crash reports, so a crash a
/// player can only describe comes with its words the next time they report.
#[cfg(target_arch = "wasm32")]
const LAST_CRASH: &str = "eqoa.lastCrash";

/// The page's last crash, not yet in a note; None natively.
pub fn last_crash() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let s = web_sys::window()?.local_storage().ok().flatten()?;
        s.get_item(LAST_CRASH).ok().flatten().map(|t| crash_line(&t)).filter(|t| !t.is_empty())
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// The last crash has gone with a note: it is not said again.
pub fn crash_sent() {
    #[cfg(target_arch = "wasm32")]
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.remove_item(LAST_CRASH);
    }
}

/// A kept crash as the note says it: one line, no control characters, at
/// most 600 characters (what the page wrote, should it have written more).
pub fn crash_line(kept: &str) -> String {
    kept.chars().map(|c| if c.is_control() { ' ' } else { c }).take(600).collect::<String>().trim().to_string()
}

/// The platform: the operating system and machine natively, the browser in
/// a page.
pub fn platform() -> String {
    let browser = BROWSER.lock().unwrap().clone();
    if !browser.is_empty() {
        return format!("web page, {browser}");
    }
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

/// The graphics line, None before a device was made.
pub fn graphics() -> Option<String> {
    let g = GRAPHICS.lock().unwrap().clone();
    (!g.is_empty()).then_some(g)
}

/// The graphics line as a panic reads it (`crashfile`): never waiting on
/// the lock, which the panicking thread may hold.
pub fn graphics_now() -> Option<String> {
    let g = GRAPHICS.try_lock().ok()?.clone();
    (!g.is_empty()).then_some(g)
}

/// The note's line of the stalls lately (`stall::lately`, newest first), or
/// that there were none.
pub fn stalls_line(stalls: &[String]) -> String {
    if stalls.is_empty() {
        format!("stalls: none in the last {} minutes", crate::stall::KEPT_FOR.as_secs() / 60)
    } else {
        format!("stalls: {}", stalls.join("; "))
    }
}

/// The keys and buttons the player moved (`Binds::describe`), 300 characters
/// of them at most: a button that does nothing may be on another row (Live
/// petition 7663). None with all of them the game's.
fn controls_line(b: &crate::binds::Binds) -> Option<String> {
    (!b.is_default()).then(|| format!("controls moved: {}", b.describe()).chars().take(300).collect())
}

/// The texture pack: how it is set, and the card's memory it takes.
#[cfg(not(target_arch = "wasm32"))]
fn pack_line(options: &crate::settings::ClientOptions) -> String {
    if !options.texture_packs {
        return "texture pack: off".to_owned();
    }
    let memory = render::pack_memory();
    let precache = if options.pack_precache { "on" } else { "off" };
    let compression = match options.pack_compress { 1 => "off", 2 => "on", _ => "auto" };
    let dump = if options.dump_textures { ", dumping" } else { "" };
    format!("texture pack: on, precache {precache}, compression {compression}{dump}, {}/{} MiB GPU, {} evicted", memory.used >> 20, memory.budget >> 20, memory.evicted)
}

/// The 2002 disc's art, where it is the art drawn (F9): its bodies are others,
/// so what a player sees of one is not what Frontiers' shows (Live petition
/// 8110). None in Frontiers' art, which most play in.
fn art_line(art: esf::Era) -> Option<String> {
    (art == esf::Era::Y2002).then(|| "art: the 2002 disc's (F9)".to_owned())
}

/// What the player has the graphics card at, for a freeze's report: the
/// preset their rows are, ray tracing, the texture pack, and how many of the
/// game's windows share the card.
#[cfg(not(target_arch = "wasm32"))]
pub fn drawing_line() -> String {
    let o = crate::settings::client();
    let preset = crate::presets::Preset::of(&o).map_or("Custom", |p| p.name());
    let windows = render::pack_sharers();
    format!("{preset}, ray tracing {}, {}, {windows} window{}", if o.ray_tracing { "on" } else { "off" }, pack_line(&o), if windows == 1 { "" } else { "s" })
}

/// The note's lines, the client's facts first, then what play adds.
pub fn compose(play: &[(&str, String)]) -> String {
    let mut lines = vec![format!("build: {}", build()), format!("platform: {}", platform())];
    if let Some(g) = graphics() {
        lines.push(format!("graphics: {g}"));
    }
    if let Some(r) = frame_rate() {
        lines.push(format!("frame rate: {r:.0} a second"));
    }
    // the frames a second or more late lately (`stall`), before the long
    // lines, so a thousand bytes keep them: a freeze reported is the client's
    // (where its time went) or, with none, its frames' never were
    lines.push(stalls_line(&crate::stall::lately(web_time::Instant::now())));
    let lost = crate::gpulost::story();
    if !lost.is_empty() {
        lines.push(format!("graphics: {lost}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    lines.push(pack_line(&crate::settings::client()));
    lines.extend(art_line(crate::era::current()));
    lines.extend(crate::era::items().map(|e| format!("item art: {}", if e == esf::Era::Y2002 { "the 2002 disc's" } else { "Frontiers'" })));
    // the controllers and how each is read (its layout, where its d-pad
    // comes from): what a player's controller sends
    let pads = crate::input::note();
    if !pads.is_empty() {
        lines.push(format!("controllers: {pads}"));
    }
    if let Some(moved) = controls_line(&crate::settings::binds()) {
        lines.push(moved);
    }
    // Android's: every controller connected and what each last sent, read as
    // a controller or not
    #[cfg(target_os = "android")]
    lines.extend(crate::android::input_note());
    for (k, v) in play {
        lines.push(format!("{k}: {v}"));
    }
    if let Some(c) = last_crash() {
        lines.push(format!("last crash: {c}"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page's kept crash (web/notices.js) as the note says it: on one line,
    /// trimmed, at most 600 characters. The control: a plain line is taken as
    /// it is.
    #[test]
    fn a_kept_crash_is_one_line_in_the_note() {
        let kept = "2026-11-09T05:00:00Z, page 54bb79225fde: The client stopped: panicked at crates/drdp/src/list.rs:110:23:\ndangling handle\t";
        assert_eq!(crash_line(kept), "2026-11-09T05:00:00Z, page 54bb79225fde: The client stopped: panicked at crates/drdp/src/list.rs:110:23: dangling handle");
        assert_eq!(crash_line(&"x".repeat(900)).len(), 600);
        let plain = "2026-11-09T05:00:00Z, page abc: The graphics stopped: the graphics device was lost";
        assert_eq!(crash_line(plain), plain, "the control: a plain line as it is");
        // natively there is no page: no crash to say, and the build is local
        assert_eq!(last_crash(), None);
        assert!(!compose(&[]).contains("last crash"));
    }

    // The running average takes the frames' interval and leaves out a pause;
    // the note starts with the client's own facts, then play's lines.
    #[test]
    fn a_note_says_the_client_and_what_play_adds() {
        let mut t = 0.0;
        for _ in 0..200 {
            frame_drawn(t);
            t += 1000.0 / 60.0;
        }
        frame_drawn(t + 5000.0); // a pause: not a frame's interval
        let r = frame_rate().unwrap();
        assert!((r - 60.0).abs() < 1.0, "{r}");
        *GRAPHICS.lock().unwrap() = graphics_line("Test GPU ", "Vulkan", "", "");
        let note = compose(&[("place", "world 0 (1.0, 2.0, 3.0)".into())]);
        let lines: Vec<&str> = note.lines().collect();
        assert!(lines[0].starts_with("build: "), "{note}");
        assert!(lines[1].starts_with("platform: "), "{note}");
        assert!(lines.contains(&"graphics: Test GPU (Vulkan)"), "{note}");
        assert!(lines.contains(&"frame rate: 60 a second"), "{note}");
        assert_eq!(lines.last(), Some(&"place: world 0 (1.0, 2.0, 3.0)"));
        // the stalls' line right after the frame rate, before the long lines
        let at = lines.iter().position(|l| l.starts_with("stalls: ")).expect("a stalls line");
        assert_eq!(lines[at - 1], "frame rate: 60 a second", "{note}");
    }

    // The graphics line carries the driver's version where the system says
    // one: a freeze in the driver is that version's.
    #[test]
    fn the_graphics_line_names_the_driver() {
        assert_eq!(graphics_line("NVIDIA GeForce RTX 3070", "Vulkan", "NVIDIA", "566.36"), "NVIDIA GeForce RTX 3070 (Vulkan, NVIDIA 566.36)");
        assert_eq!(graphics_line("Intel(R) Graphics", "Dx12", "32.0.101.6078", ""), "Intel(R) Graphics (Dx12, 32.0.101.6078)");
        assert_eq!(graphics_line("", "BrowserWebGpu", "", ""), " (BrowserWebGpu)", "a page's, as it was");
    }

    // The controls' line: what the player moved, cut where a macro's list
    // runs on; none with nothing moved.
    #[test]
    fn the_controls_line_says_what_was_moved() {
        let mut b = crate::binds::Binds::default();
        assert_eq!(controls_line(&b), None, "the control");
        b.bind_key_profile(crate::binds::row_named("autorun").unwrap(), "y", true);
        assert_eq!(controls_line(&b).unwrap(), "controls moved: autorun on y in the PC interface");
        b = crate::binds::Binds::default();
        b.bind_row_button(crate::binds::row_named("hide_ui").unwrap(), 9);
        let line = controls_line(&b).unwrap();
        assert!(line.starts_with("controls moved: hide_ui on button "), "{line}");
        for m in &mut b.macros {
            m.frequency = 4;
        }
        assert_eq!(controls_line(&b).unwrap().chars().count(), 300);
    }

    // The 2002 disc's art is said where it is drawn; Frontiers' is not.
    #[test]
    fn a_note_says_the_2002_art() {
        assert_eq!(art_line(esf::Era::Y2002).as_deref(), Some("art: the 2002 disc's (F9)"));
        assert_eq!(art_line(esf::Era::Frontiers), None, "the control");
        assert!(!compose(&[]).contains("art: "), "a test plays in Frontiers' art");
    }

    // The stalls' line: the last ones, newest first, or none said so.
    #[test]
    fn the_stalls_line_names_them_or_says_none() {
        assert_eq!(stalls_line(&[]), "stalls: none in the last 30 minutes");
        let two = ["1840 ms at 03:12:05 UTC: frame 1820 ms (play 1700 ms)".to_string(), "1100 ms at 03:01:00 UTC: frame 10 ms".to_string()];
        assert_eq!(stalls_line(&two), "stalls: 1840 ms at 03:12:05 UTC: frame 1820 ms (play 1700 ms); 1100 ms at 03:01:00 UTC: frame 10 ms");
    }
}
