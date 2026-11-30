//! What a build can set beside the host. Each slot starts neutral: a build that sets nothing ships no mod,
//! draws no search toolbar, and names its update notes `UPDATE-NOTES.md`. A build sets them once, before the
//! host starts (`set`); the host only reads them.
use crate::modhost::vm::discovery::DiscoveredAddon;
use std::path::Path;
use std::sync::RwLock;

pub(crate) struct Slots {
    /// Whether the package at `root` is exactly as this build installed it: its id, its root, the folder the
    /// build installs into, and the entry discovery chose.
    pub shipped: fn(&str, &Path, &Path, &Path) -> bool,
    /// Whether a discovered package is one this build ships.
    pub bundled: fn(&DiscoveredAddon) -> bool,
    /// The map's search toolbar, where the last frame put it: x, y, width, height.
    pub search_anchor: fn() -> Option<[f32; 4]>,
    /// What the build moves out of an older settings folder into the mods' own, once, where the host starts (a
    /// folder the build looks after): an error is said and the start goes on.
    pub migrate_config: fn(&Path) -> Result<(), String>,
    /// What the build does once, as the game starts and before the host does (`overlay`): the mods folder and the
    /// mods it ships. Not run for the command-line tools.
    pub before_start: fn(),
    /// The build's version for the support table.
    pub client_version: fn() -> String,
    /// The file the build's player notes are kept in, beside `Cargo.toml`'s workspace.
    #[cfg(test)]
    pub update_notes: &'static str,
}

fn none_shipped(_: &str, _: &Path, _: &Path, _: &Path) -> bool {
    false
}

fn none_bundled(_: &DiscoveredAddon) -> bool {
    false
}

fn no_anchor() -> Option<[f32; 4]> {
    None
}

fn nothing() {}

fn no_migration(_: &Path) -> Result<(), String> {
    Ok(())
}

fn package_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

pub(crate) const NEUTRAL: Slots = Slots {
    shipped: none_shipped,
    bundled: none_bundled,
    search_anchor: no_anchor,
    before_start: nothing,
    migrate_config: no_migration,
    client_version: package_version,
    #[cfg(test)]
    update_notes: "UPDATE-NOTES.md",
};

/// The slots of this build: the build writes them once, before the host starts (`*SLOTS.write()`); the host reads.
pub(crate) static SLOTS: RwLock<Slots> = RwLock::new(NEUTRAL);

/// For one test's thread, the slots are `slots` until the guard drops: no other thread sees them.
#[cfg(test)]
pub(crate) struct Scoped(());

#[cfg(test)]
thread_local! { static OVERRIDE: std::cell::RefCell<Option<Slots>> = const { std::cell::RefCell::new(None) }; }

#[cfg(test)]
impl Scoped {
    pub(crate) fn new(slots: Slots) -> Self {
        OVERRIDE.with(|o| *o.borrow_mut() = Some(slots));
        Scoped(())
    }
}

#[cfg(test)]
impl Drop for Scoped {
    fn drop(&mut self) {
        OVERRIDE.with(|o| *o.borrow_mut() = None);
    }
}

/// The slot `pick` reads: this thread's scoped one in a test, else the build's.
fn read<T>(pick: impl Fn(&Slots) -> T) -> T {
    #[cfg(test)]
    if let Some(v) = OVERRIDE.with(|o| o.borrow().as_ref().map(&pick)) {
        return v;
    }
    pick(&SLOTS.read().unwrap_or_else(|e| e.into_inner()))
}

pub(crate) fn is_shipped(id: &str, root: &Path, install_root: &Path, entry: &Path) -> bool {
    read(|s| (s.shipped)(id, root, install_root, entry))
}

pub(crate) fn is_bundled(addon: &DiscoveredAddon) -> bool {
    read(|s| (s.bundled)(addon))
}

pub(crate) fn search_anchor() -> Option<[f32; 4]> {
    read(|s| (s.search_anchor)())
}

/// The build's move of older settings into the mods' own, for the settings folder `config`.
pub(crate) fn migrate_config(config: &Path) -> Result<(), String> {
    read(|s| (s.migrate_config)(config))
}

/// The build's one-time preparation as the game starts; runs once however often it is asked.
pub(crate) fn before_start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let run = read(|s| s.before_start);
    ONCE.call_once(run);
}

pub(crate) fn client_version() -> String {
    read(|s| (s.client_version)())
}

#[cfg(test)]
pub(crate) fn update_notes() -> &'static str {
    read(|s| s.update_notes)
}
