//! The mod host: what runs mods, what they may call, and what draws their windows.
//!
//! This part has the runtime, the manager and the window, the settings, files, sound and drawing; the game API that mods
//! read and act through is added by the pull requests that follow, and some items here are only used by them.
#![allow(dead_code)]
#[cfg(desktop)]
pub(crate) mod build_slots;
#[cfg(desktop)]
pub(crate) mod desktop_dir;
#[cfg(desktop)]
pub(crate) mod overlay;
#[cfg(desktop)]
pub(crate) mod perf;
#[cfg(desktop)]
pub(crate) mod manager;
#[cfg(desktop)]
pub(crate) mod profiles;
#[cfg(desktop)]
pub(crate) mod api;
#[cfg(desktop)]
pub(crate) mod probe;
#[cfg(desktop)]
pub(crate) mod vm;
#[cfg(desktop)]
pub(crate) mod ui;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/sandbox_tests.rs"]
pub(crate) mod sandbox_tests;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/deferred_sync_tests.rs"]
pub(crate) mod deferred_sync_tests;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/settings_write_tests.rs"]
pub(crate) mod settings_write_tests;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/settings_write_manager_tests.rs"]
pub(crate) mod settings_write_manager_tests;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/bridge_drawlist_tests.rs"]
pub(crate) mod bridge_drawlist_tests;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/bridge_next_tests.rs"]
pub(crate) mod bridge_next_tests;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/manager_scope_recovery_tests.rs"]
pub(crate) mod manager_scope_recovery_tests;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/manager_profiles_tests.rs"]
pub(crate) mod manager_profiles_tests;
#[cfg(desktop)]
#[cfg(test)]
#[path = "tests/native_tests.rs"]
pub(crate) mod native_tests;
#[cfg(desktop)]
#[cfg(test)]
pub(crate) mod gpu_test;
#[cfg(desktop)]
#[cfg(test)]
pub(crate) mod fixture;
/// What `audio.rs` calls on the frames it has mixed: mod sound on Linux and macOS (`ui::sound_mix`); nothing on the web.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) use ui::sound_mix::mix_into_stream as mix_mod_sound;
/// Windows plays mod sound through its own path (MCI), the web has none: nothing to mix there.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn mix_mod_sound(_: &mut [i16]) {}
pub(crate) mod option_rows;
pub(crate) mod controls;
/// The layer the host puts over the game's frame (`App::overlay`): the mods'.
pub fn overlay() -> Option<Box<dyn crate::hooks::Overlay>> {
    #[cfg(desktop)]
    {
        build_slots::before_start();
        return Some(Box::new(ui::layer::Layer::from_env()));
    }
    #[cfg(not(desktop))]
    None
}
/// Whether the client is in plain gameplay (mode 0 or manual camera 38 with no dialog, menu, map, editor, or search
/// claiming keyboard input).
pub fn is_plain_play(play: Option<&mut crate::play::Play>) -> bool {
    match play {
        #[cfg(desktop)]
        Some(p) => p.addon_input_available(),
        #[cfg(not(desktop))]
        Some(p) => matches!(p.mode, 0 | 38) && !p.wants_ui(),
        None => false,
    }
}
// The names the host's lines in the game's own files use (`crate::modhost` is this module).
pub(crate) use controls as keys;
#[cfg(desktop)]
pub(crate) use overlay::Runtime;
static OPEN_REQUEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CLOSE_OPTIONS_ON_OPEN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub(crate) fn request_open() {
    OPEN_REQUEST.store(true, std::sync::atomic::Ordering::Release);
    CLOSE_OPTIONS_ON_OPEN.store(true, std::sync::atomic::Ordering::Release);
}
static TOGGLE_REQUEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The manager key was pressed in the world: the window opens, or closes if it is open. (Unlike
/// `request_open`, which Options' Addon Manager row uses and which closes Options, nothing else
/// is touched: the world is already showing.)
pub(crate) fn request_toggle() {
    TOGGLE_REQUEST.store(true, std::sync::atomic::Ordering::Release);
}
pub(crate) fn take_toggle_request() -> bool {
    TOGGLE_REQUEST.swap(false, std::sync::atomic::Ordering::AcqRel)
}
pub(crate) fn take_open_request() -> bool {
    OPEN_REQUEST.swap(false, std::sync::atomic::Ordering::AcqRel)
}
pub(crate) fn take_close_options_on_open() -> bool {
    CLOSE_OPTIONS_ON_OPEN.swap(false, std::sync::atomic::Ordering::AcqRel)
}

/// Runs a test's body on its own thread with a 16 MiB stack. The GPU addon harnesses hold a `Play`
/// (about 110 KB), a `Manager` and more by value (`Bv` about 170 KB, `Rm` about 190 KB), and a debug
/// build copies them several times while building one, so these tests sit near the 2 MiB default
/// test-thread stack; CI's build went over it (2026-11-19, STATUS_STACK_OVERFLOW, which aborts the
/// whole test binary). A panic in the body fails the test as before.
#[cfg(test)]
pub(crate) fn big_stack(body: fn()) {
    let joined = std::thread::Builder::new()
        .name(std::thread::current().name().unwrap_or("big-stack test").to_owned())
        .stack_size(16 << 20)
        .spawn(body)
        .expect("spawn the test's thread")
        .join();
    if let Err(panic) = joined {
        std::panic::resume_unwind(panic);
    }
}
