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
    /// Names of the build's own that it adds to the mods' API, called at the end of `api::install` with the host
    /// whose Lua state has the whole API in place. Every name it describes is noted as the build's (`api::build_names`):
    /// the support table and the frozen record the host publishes leave them out.
    pub extra_api: fn(&crate::modhost::vm::host::Host) -> mlua::Result<()>,
    /// Whether a manifest's capability is one of the names `extra_api` adds (`eqoa.<module>.<name>`).
    pub honours: fn(&str) -> bool,
    /// The rows the build's options page has for the mods it ships: (mod, setting, label, row id, default). Rows
    /// run from `MOD_OPTION_BASE` up; none of the host's own mods has one.
    pub toggles: &'static [BundledToggle],
    /// The build's report of its mods for the local scene runner, told how to find a shipped mod's Lua state by its id.
    pub scene_report: fn(&dyn Fn(&str) -> Option<mlua::Lua>),
    /// Other names the build answers to for the HUD's right-hand side being up (`hud.visible`), besides the host's `plain_play`.
    pub hud_right_side_names: &'static [&'static str],
    /// The file the build's player notes are kept in, beside `Cargo.toml`'s workspace.
    #[cfg(test)]
    pub update_notes: &'static str,
}

/// A row of the build's options page for one of its mods: (mod, setting, label, row id, default).
pub(crate) type BundledToggle = (&'static str, &'static str, &'static str, i32, bool);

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

fn no_extra_api(_: &crate::modhost::vm::host::Host) -> mlua::Result<()> {
    Ok(())
}

fn honours_nothing(_: &str) -> bool {
    false
}

fn no_scene_report(_: &dyn Fn(&str) -> Option<mlua::Lua>) {}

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
    extra_api: no_extra_api,
    honours: honours_nothing,
    toggles: &[],
    scene_report: no_scene_report,
    hud_right_side_names: &[],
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

/// The build's own API names, installed on `host` (see `Slots::extra_api`).
pub(crate) fn extra_api(host: &crate::modhost::vm::host::Host) -> mlua::Result<()> {
    read(|s| s.extra_api)(host)
}

/// Whether the build's `extra_api` adds the capability `capability`.
pub(crate) fn honours(capability: &str) -> bool {
    read(|s| (s.honours)(capability))
}

/// The build's rows of the options page for its mods (none by default).
pub(crate) fn toggles() -> &'static [BundledToggle] {
    read(|s| s.toggles)
}

/// The build's report of its mods for the scene runner; `lua_of` finds a shipped mod's Lua state by its id.
pub(crate) fn scene_report(lua_of: &dyn Fn(&str) -> Option<mlua::Lua>) {
    read(|s| s.scene_report)(lua_of)
}

/// The build's other names for the HUD's right-hand side (none by default).
pub(crate) fn hud_right_side_names() -> &'static [&'static str] {
    read(|s| s.hud_right_side_names)
}

pub(crate) fn client_version() -> String {
    read(|s| (s.client_version)())
}

#[cfg(test)]
pub(crate) fn update_notes() -> &'static str {
    read(|s| s.update_notes)
}
