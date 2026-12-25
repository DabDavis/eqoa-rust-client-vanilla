//! Backend lifecycle coordinator. The caller supplies an active frame and owns
//! the single Context/platform/shared renderer; this module never creates them.
//!
//! The caller owns the sole Context/WinitPlatform and supplies its shared renderer.
//! Commands are drained only at frame boundaries. A retained Instance is a single
//! unit; normal disable preserves its VM/globals/callbacks. Reload prepares a
//! fresh compiled VM before disabling/replacing the old one. Failed entries do
//! not retry. DisableScript and OnEject bookkeeping remain independent.
//!
//! Every render-capable Lua invocation uses Bridge::invoke. Resource retirement
//! is queued and banks remain alive until after_render; no collect(true) during
//! frame. Shutdown is explicitly after the final pass, idempotent, and nonrendering
//! when outside a frame. Drop cannot catch native crashes or promise panic isolation.

use crate::modhost::ui::imgui::Bridge;
use crate::modhost::vm::discovery::DiscoveredAddon;
use crate::modhost::vm::host::{Host, Snapshot};
use crate::modhost::ui::sound::SoundBank;
use crate::modhost::vm::storage::{Disclosure, Storage};
use crate::modhost::ui::textures::Textures;
use dear_imgui_wgpu::WgpuRenderer;
use mlua::{Function, Value};
use render::wgpu;
use std::{cell::RefCell, collections::{BTreeMap, VecDeque}, path::PathBuf, rc::Rc};

/// A line a mod wrote with `eqoa.log.write`. Every one goes to the game's log (eqoa.log, as `addon <id>: [level]
/// text`). "info" and "debug" are the mod's own record of what it did, not a problem: they stop there and stay out of
/// the Mods & Addons diagnostics (returns true). "warn" and "error" go on to the diagnostics as well.
fn mod_log_line(id: &str, message: &str) -> bool {
    let Some(rest) = message.strip_prefix("eqoa/1 [") else {
        return false;
    };
    let Some((level, text)) = rest.split_once("] ") else {
        return false;
    };
    let line = format!("mod {id}: [{level}] {text}");
    crate::say(&line);
    #[cfg(test)]
    MOD_LOG.with(|l| l.borrow_mut().push(line));
    matches!(level, "info" | "debug")
}

#[cfg(test)]
thread_local! {
    static MOD_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The `eqoa.log.write` lines that reached the game's log on this thread since the last call.
#[cfg(test)]
pub(crate) fn take_mod_log_for_test() -> Vec<String> {
    MOD_LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

const MAX_INSTANCES: usize = 256;
const MAX_DIAGNOSTICS: usize = 128;
#[path = "manager_profiles.rs"]
mod named;
#[cfg(test)]
pub(crate) use named::ProfileAction;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Disabled,
    Enabled,
    Failed,
}

#[derive(Clone, Debug)]
pub(crate) struct EntryView {
    pub metadata: DiscoveredAddon,
    pub status: Status,
    pub enabled_intent: bool,
    pub initialized: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Diagnostic {
    pub id: Option<String>,
    pub phase: &'static str,
    pub message: String,
    pub details: Option<serde_json::Value>,
}

pub(crate) enum Command {
    Enable(String, bool),
    Reload(String),
    Rescan,
    Settings(String),
    Save(String),
    Load(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Disposition {
    Retain,
    Retire,
}

/// Identity of the settings source last pushed to an instance's `native_settings` slot.
/// Legacy storage and each named-profile session/switch have distinct identities so a
/// newly created or switched session can never collide with a previous generation number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SettingsConfig {
    /// the manager's own generation, and the count of option writes to the mods' files (`options::persist_generation`)
    Legacy(u64, u64),
    Named { session_id: u64, generation: u64 },
}

struct Instance {
    // Function and Lua closures drop before the bank's final renderer reference.
    function: Function,
    host: Host,
    bridge: Bridge,
    textures: Rc<RefCell<Textures>>,
    sound_bank: Rc<RefCell<SoundBank>>,
    font_bank: Rc<RefCell<crate::modhost::ui::fonts::FontBank>>,
    visibility: crate::modhost::ui::hud_claims::VisibilityLease,
    initialized: bool,
    active: bool,
    ejected: bool,
    resources_retired: bool,
    /// Settings source/generation last pushed to `native_settings`.
    settings_config: Option<SettingsConfig>,
}

struct Entry {
    metadata: DiscoveredAddon,
    key: String,
    status: Status,
    enabled_intent: bool,
    instance: Option<Instance>,
    not_before: u64,
    /// Failed only because every VM slot was taken: starts again when a slot frees.
    limit_blocked: bool,
}

pub(crate) struct Manager {
    named: Option<named::NamedSession>,
    root: PathBuf,
    storage: Storage,
    /// Where mod settings reach the disk: off the frame thread (see `write_queue.rs`).
    writes: std::sync::Arc<crate::modhost::vm::write_queue::WriteQueue>,
    disclosures: BTreeMap<String, Disclosure>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Rc<RefCell<WgpuRenderer>>,
    entries: Vec<Entry>,
    commands: VecDeque<Command>,
    diagnostics: Vec<Diagnostic>,
    retired: Vec<Rc<RefCell<Textures>>>,
    shut_down: bool,
    frame_number: u64,
    awaiting_render: bool,
    snapshot: Snapshot,
    health_waiting: bool,
    health_claims: Rc<RefCell<crate::modhost::ui::claims::HealthBarClaimsRegistry>>,
    hud_claims: Rc<RefCell<crate::modhost::ui::hud_claims::HudClaimsRegistry>>,
    legacy_settings_gen: u64,
    #[cfg(test)]
    settings_configures: std::cell::Cell<u64>,
}

impl Manager {
    pub fn new(
        root: PathBuf,
        storage_root: Option<PathBuf>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: Rc<RefCell<WgpuRenderer>>,
    ) -> Self {
        crate::modhost::ui::toggles::set_storage_root(storage_root.clone());
        let mut manager = Self {
            named: None,
            root,
            storage: Storage::new(storage_root),
            writes: {
                let writes = std::sync::Arc::new(crate::modhost::vm::write_queue::WriteQueue::new());
                crate::modhost::ui::toggles::set_settings_writes(&writes);
                writes
            },
            disclosures: BTreeMap::new(),
            device: device.clone(),
            queue: queue.clone(),
            renderer,
            entries: Vec::new(),
            commands: VecDeque::new(),
            diagnostics: Vec::new(),
            retired: Vec::new(),
            shut_down: false,
            frame_number: 0,
            awaiting_render: false,
            snapshot: Snapshot::default(),
            health_waiting: false,
            health_claims: Rc::new(RefCell::new(crate::modhost::ui::claims::HealthBarClaimsRegistry::new())),
            hud_claims: Rc::new(RefCell::new(crate::modhost::ui::hud_claims::HudClaimsRegistry::new())),
            legacy_settings_gen: 0,
            #[cfg(test)]
            settings_configures: std::cell::Cell::new(0),
        };
        match manager.storage.disclosures() {
            Ok(disclosures) => manager.disclosures = disclosures,
            Err(error) => manager.diagnostic(None, "storage", error),
        }
        manager.rescan(false);
        manager
    }
    pub fn entries(&self) -> Vec<EntryView> {
        self.entries
            .iter()
            .map(|e| EntryView {
                metadata: e.metadata.clone(),
                status: e.status.clone(),
                enabled_intent: e.enabled_intent,
                initialized: e.instance.as_ref().is_some_and(|i| i.initialized),
            })
            .collect()
    }
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
    pub fn health_hidden(&self) -> bool {
        self.health_claims.borrow().is_hidden()
    }
    #[allow(dead_code)]
    pub fn is_hud_element_hidden(&self, element: &str) -> bool {
        self.hud_claims.borrow().is_hidden(element)
    }
    #[allow(dead_code)]
    pub fn hud_claims(&self) -> Rc<RefCell<crate::modhost::ui::hud_claims::HudClaimsRegistry>> {
        self.hud_claims.clone()
    }
    pub fn suspend_health(&self) {
        for e in &self.entries {
            if let Some(i) = &e.instance {
                i.visibility.suspend();
            }
        }
        crate::modhost::ui::hud_claims::publish(false);
    }
    pub fn suspend_sound(&self) {
        for e in &self.entries {
            if let Some(i) = &e.instance {
                i.sound_bank.borrow_mut().set_active(false);
            }
        }
    }
    pub fn health_readiness(&self) -> Option<&'static str> {
        if self.health_waiting {
            Some(
                "Waiting for current-world health stats. Health mods will appear when a valid update arrives.",
            )
        } else if !self.snapshot.health.is_available() {
            Some("Health data unavailable: log in and wait for the player HUD.")
        } else {
            None
        }
    }
    pub fn queue(&mut self, command: Command) {
        if self.shut_down {
            return;
        }
        if self.commands.len() >= 1024 {
            self.diagnostic(None, "command", "mod command queue limit exceeded".into());
            return;
        }
        self.commands.push_back(command);
    }
    pub fn frame(&mut self, snapshot: Snapshot) {
        if self.shut_down {
            return;
        }
        if self.awaiting_render {
            self.diagnostic(
                None,
                "frame",
                "after_render is required before the next mod frame".into(),
            );
            return;
        }
        self.frame_number = self.frame_number.saturating_add(1);
        self.report_write_failures();
        let _prologue = crate::modhost::perf::section("mgr.prologue");
        if !snapshot.in_game && self.snapshot.in_game {
            crate::modhost::api::window_takeover::release_all();
            crate::modhost::api::core::CORE
                .with(|c| c.borrow_mut().publish(crate::modhost::api::core::View::default()));
            for entry in &self.entries {
                if let Some(i) = &entry.instance {
                    i.visibility.clear();
                    i.sound_bank.borrow_mut().set_active(false);
                    crate::modhost::ui::input::native::release_vm(&i.host.lua);
                }
            }
        }
        self.health_waiting = snapshot.in_game && !snapshot.health.is_available();
        let snapshot = snapshot.managed();
        self.snapshot = snapshot;
        self.awaiting_render = true;
        for e in &self.entries {
            if let Some(i) = &e.instance {
                i.host.begin_iteration();
                if !snapshot.capture_pending || i.active {
                    i.host.snapshot.set(snapshot);
                }
                i.visibility.update(snapshot.health, i.active);
            }
        }
        while let Some(command) = self.commands.pop_front() {
            self.command(command);
        }
        let waiting_world = self.profile_waiting_world();
        let retained = self.entries.iter().filter(|e| e.instance.is_some()).count();
        // Only an eligible enable needs one presentation-frame bootstrap window.
        // Running VMs register their own native bus demand.
        crate::modhost::api::core::manager_demand(
            !waiting_world
                && self.entries.iter().any(|e| {
                    let inactive = e.instance.as_ref().is_none_or(|i| !i.active);
                    let bootstrap_due =
                        snapshot.capture_pending && e.not_before <= self.frame_number;
                    let staged_next =
                        e.instance.is_some() && e.not_before == self.frame_number.saturating_add(1);
                    e.enabled_intent
                        && e.status != Status::Failed
                        && inactive
                        && (e.instance.is_some() || retained < MAX_INSTANCES)
                        && (bootstrap_due || staged_next)
                }),
        );
        let _pending_shares =
            crate::modhost::vm::exchange::pending_owners(self.entries.iter().filter_map(|entry| {
                (entry.enabled_intent
                    && entry.status != Status::Failed
                    && !entry.metadata.extensions.shares.is_empty()
                    && entry
                        .instance
                        .as_ref()
                        .is_none_or(|instance| !crate::modhost::api::events::active(&instance.host.lua)))
                .then_some(entry.metadata.id.as_str())
            }));
        crate::modhost::controls::sync_interface_mode();
        drop(_prologue);
        let mut entries = std::mem::take(&mut self.entries);
        let mut count = entries.iter().filter(|e| e.instance.is_some()).count();
        for entry in &mut entries {
            if !waiting_world
                && (!snapshot.capture_pending
                    || (entry.instance.is_none() && count >= MAX_INSTANCES))
                && entry.enabled_intent
                && (entry.status != Status::Failed || entry.limit_blocked)
                && entry.not_before <= self.frame_number
            {
                if entry.instance.is_none() {
                    if count >= MAX_INSTANCES {
                        entry.status = Status::Failed;
                        entry.limit_blocked = true;
                        self.diagnostic(Some(&entry.metadata.id),"initialize",format!("{MAX_INSTANCES} mod VM limit reached; disable or remove a mod to free a slot (this one starts by itself when one is free)"));
                        continue;
                    }
                    entry.limit_blocked = false;
                    entry.status = Status::Disabled;
                    let prepared = {
                        // a mod's VM made and its Lua compiled (the first frame after a world entry makes them all)
                        let _probe = crate::modhost::probe::scope_of("mod start (VM and Lua)", &entry.metadata.id);
                        self.prepare(&entry.metadata)
                    };
                    match prepared {
                        Ok(i) => {
                            entry.instance = Some(i);
                            count += 1;
                        }
                        Err(e) => {
                            entry.status = Status::Failed;
                            entry.limit_blocked = false;
                            self.diagnostic(Some(&entry.metadata.id), "initialize", e);
                            continue;
                        }
                    }
                }
                let was_active = entry.instance.as_ref().is_some_and(|i| i.active);
                self.configure_native_settings(entry);
                if !was_active {
                    crate::modhost::ui::toggles::set_addon_enabled(&entry.metadata.id, true);
                    crate::modhost::controls::set_addon_enabled(&entry.metadata.id, true);
                }
                let instance = entry.instance.as_mut().unwrap();
                instance.host.snapshot.set(snapshot);
                instance.active = true;
                instance.sound_bank.borrow_mut().set_active(true);
                instance.visibility.update(snapshot.health, true);
                instance.resources_retired = false;
                let enabling = !crate::modhost::api::events::bus(&instance.host.lua)
                    .borrow()
                    .initialized;
                let first = !instance.initialized;
                // An entry that throws can still have registered cleanup callbacks.
                instance.initialized = true;
                let timing = crate::modhost::perf::lua_scope(&entry.metadata.id);
                let probe = crate::modhost::probe::scope_of("mod frame (its Lua and the calls it makes)", &entry.metadata.id);
                let called = instance
                    .bridge
                    .invoke(|| instance.host.frame_entry(&instance.function));
                drop(probe);
                drop(timing);
                match called {
                    Ok(()) => {
                        entry.status = Status::Enabled;
                        // A mod's entry has run again on Enable after a Disable (its locals are new; the Disable kept the
                        // VM), so its saved settings are handed to its Load callback again, as at its first start.
                        if first || enabling {
                            let id = entry.metadata.id.clone();
                            let _probe = crate::modhost::probe::scope_of("mod load of its saved settings", &id);
                            self.load(entry, true);
                        }
                        if let Some(i) = entry.instance.as_ref() {
                            let timing = crate::modhost::perf::lua_scope(&entry.metadata.id);
                            let probe = crate::modhost::probe::scope_of("mod events", &entry.metadata.id);
                            let finished = i.bridge.invoke(|| i.host.finish_frame(enabling));
                            drop(probe);
                            drop(timing);
                            if let Err(e) = finished {
                                self.fail(entry, "events", e.to_string(), true);
                            }
                        }
                    }
                    Err(e) => self.fail(entry, "frame", e.to_string(), true),
                }
                self.collect_native_settings(entry);
            }
            if let Some(i) = entry.instance.as_ref() {
                let _drains = crate::modhost::perf::section("mgr.drains");
                for message in i.bridge.drain_diagnostics() {
                    self.diagnostic(Some(&entry.metadata.id), "imgui", message);
                }
                for message in i.host.drain_logs().unwrap_or_default() {
                    if mod_log_line(&entry.metadata.id, &message) {
                        continue;
                    }
                    self.diagnostic(Some(&entry.metadata.id), "lua", message);
                }
                let messages = i.textures.borrow_mut().drain_diagnostics();
                for message in messages {
                    self.diagnostic(Some(&entry.metadata.id), "texture", message);
                }
                let messages = i.sound_bank.borrow_mut().drain_diagnostics();
                for message in messages {
                    self.diagnostic(Some(&entry.metadata.id), "sound", message);
                }
                let messages = i.font_bank.borrow_mut().drain_diagnostics();
                for message in messages {
                    self.diagnostic(Some(&entry.metadata.id), "font", message);
                }
            }
        }
        self.entries = entries;
    }
    pub fn flush_pending_fonts(&mut self, context: &mut dear_imgui_rs::Context) {
        let _probe = crate::modhost::probe::scope("mod fonts built");
        #[cfg(desktop)]
        {
            let epoch = crate::modhost::ui::fonts::current_context_epoch();
            let mut diags = Vec::new();
            for entry in &mut self.entries {
                if let Some(instance) = &mut entry.instance {
                    let mut bank = instance.font_bank.borrow_mut();
                    bank.set_context_epoch(epoch);
                    bank.flush_pending(context);
                    for diag in bank.drain_diagnostics() {
                        diags.push((entry.metadata.id.clone(), diag));
                    }
                    drop(bank);
                    if let Err(e) = crate::modhost::ui::fonts::FontBank::publish_outcomes(
                        &instance.host.lua,
                        &instance.font_bank,
                    ) {
                        diags.push((entry.metadata.id.clone(), e.to_string()));
                    }
                }
            }
            for (id, diag) in diags {
                self.diagnostic(Some(&id), "font", diag);
            }
        }
    }

    pub fn after_render(&mut self) {
        let _probe = crate::modhost::probe::scope("mods after the render (textures, sounds)");
        crate::modhost::ui::icons::cleanup_active_stale();
        for bank in self.retired.drain(..) {
            bank.borrow_mut().collect(true);
        }
        for entry in &self.entries {
            if let Some(instance) = &entry.instance {
                instance.host.end_iteration();
                instance.textures.borrow_mut().collect(false);
            }
        }
        self.awaiting_render = false;
        crate::modhost::ui::hud_claims::publish_claims(&self.hud_claims.borrow());
        crate::modhost::perf::tick();
    }
    pub fn shutdown(&mut self) {
        crate::modhost::api::core::manager_demand(false);
        crate::modhost::ui::hud_claims::publish(false);
        self.shutdown_inner(true);
    }

    /// The Lua state of the shipped mod `id`, if it is running (the build's report for the local scene runner reads its
    /// mods through this: `build_slots::scene_report`).
    pub(in crate::modhost) fn shipped_lua(&self, id: &str) -> Option<mlua::Lua> {
        self.entries.iter().find_map(|entry| {
            (entry.metadata.id == id && crate::modhost::profiles::is_bundled(&entry.metadata))
                .then_some(entry.instance.as_ref())
                .flatten()
                .map(|instance| instance.host.lua.clone())
        })
    }

    /// Waits for the settings writes still in the background, then reports any that failed. Called where a
    /// write must not be lost or reordered: mod disable, logout, profile switch, quit, and before a
    /// synchronous write or read of the same files.
    fn flush_writes(&mut self) {
        let _probe = crate::modhost::probe::scope("flush of the settings writes");
        self.writes.flush();
        crate::modhost::vm::deferred_sync::flush();
        self.report_write_failures();
    }

    /// Shows a background write that failed as a diagnostic for its mod (or for the profile file).
    pub(in crate::modhost) fn report_write_failures(&mut self) {
        for failure in self.writes.take_failures() {
            let message = format!("Settings were not saved to disk: {}", failure.message);
            self.diagnostic(failure.owner.as_deref(), "storage", message);
        }
        for failure in crate::modhost::vm::deferred_sync::take_failures() {
            let message = format!("A file was written but not confirmed on disk: {}", failure.message);
            crate::say(&format!("mod-files: {message}"));
            self.diagnostic(failure.owner.as_deref(), "storage", message);
        }
    }

    fn diagnostic(&mut self, id: Option<&str>, phase: &'static str, message: String) {
        let details = serde_json::from_str::<serde_json::Value>(&message)
            .ok()
            .filter(|v| v["api"] == "eqoa/1");
        let display = details.as_ref().map(|v| {
            format!(
                "{} [{}]: {} ({} occurrences)",
                v["symbol"].as_str().unwrap_or("eqoa"),
                v["code"].as_str().unwrap_or("failed"),
                v["message"].as_str().unwrap_or(""),
                v["count"].as_u64().unwrap_or(1)
            )
        });
        let message: String = if details.is_some() {
            message
        } else {
            message.chars().take(2048).collect()
        };
        let mut updated = false;
        if let Some(v) = &details {
            if let Some(existing) = self.diagnostics.iter_mut().find(|d| {
                d.details.as_ref().is_some_and(|old| {
                    old["vm"] == v["vm"] && old["symbol"] == v["symbol"] && old["code"] == v["code"]
                })
            }) {
                existing.details = details.clone();
                existing.message = display.clone().unwrap_or_else(|| message.clone());
                updated = true;
            }
        }
        if self
            .diagnostics
            .iter()
            .any(|d| d.id.as_deref() == id && d.phase == phase && d.message == message)
        {
            return;
        }
        if !updated && self.diagnostics.len() == MAX_DIAGNOSTICS {
            self.diagnostics.remove(0);
        }
        if !updated {
            self.diagnostics.push(Diagnostic {
                id: id.map(str::to_owned),
                phase,
                message: display.unwrap_or_else(|| message.clone()),
                details,
            });
        }
        let log_line = format!("[{:?}] [{}] {}\n", phase, id.unwrap_or("general"), message);
        let log_path = self.root.join("mods_error.log");
        let rotated = (|| -> std::io::Result<()> {
            if std::fs::metadata(&log_path).is_ok_and(|m| m.len() >= 5 * 1024 * 1024) {
                let previous = self.root.join("mods_error.log.1");
                if previous.exists() {
                    std::fs::remove_file(&previous)?;
                }
                std::fs::rename(&log_path, previous)?;
            }
            Ok(())
        })();
        if let Err(e) = rotated {
            eprintln!("Mod log rotation failed: {e}");
        }
        let write = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(log_line.as_bytes())
            });
        if let Err(e) = write {
            let message = format!("Mod diagnostic log could not be written: {e}");
            eprintln!("{message}");
            if !self.diagnostics.iter().any(|d| d.phase == "log_io") {
                if self.diagnostics.len() == MAX_DIAGNOSTICS {
                    self.diagnostics.remove(0);
                }
                self.diagnostics.push(Diagnostic {
                    id: None,
                    phase: "log_io",
                    message,
                    details: None,
                });
            }
        }
    }

    fn prepare(&self, metadata: &DiscoveredAddon) -> Result<Instance, String> {
        let host = Host::for_addon(metadata).map_err(|e| e.to_string())?;
        crate::modhost::vm::file_io::install(&host, metadata, self.storage.data_dir(metadata)?)
            .map_err(|e| e.to_string())?;
        host.snapshot.set(self.snapshot);
        let visibility = crate::modhost::ui::hud_claims::VisibilityLease::with_hud_claims(
            self.health_claims.clone(),
            self.hud_claims.clone(),
        )
        .map_err(|e| e.to_string())?;
        visibility.update(self.snapshot.health, false);
        crate::modhost::ui::hud_parts::install_hud_api(&host, &visibility)
            .map_err(|e| e.to_string())?;
        let function = host
            .compile_addon_entry(metadata)
            .map_err(|e| e.to_string())?;
        let bridge = Bridge::install(&host).map_err(|e| e.to_string())?;
        let textures = Textures::new(&self.device, &self.queue, self.renderer.clone());
        Textures::install_for_addon(&textures, &host.lua, metadata).map_err(|e| e.to_string())?;
        let sound_bank = Rc::new(RefCell::new(SoundBank::new().map_err(|e| e.to_string())?));
        SoundBank::install_for_addon(&sound_bank, &host.lua, metadata)
            .map_err(|e| e.to_string())?;
        let font_bank = Rc::new(RefCell::new(crate::modhost::ui::fonts::FontBank::new(
            0,
            crate::modhost::ui::fonts::current_context_epoch(),
        )));
        crate::modhost::ui::fonts::FontBank::install_for_addon(&font_bank, &host.lua, metadata)
            .map_err(|e| e.to_string())?;
        // Compilation/reload staging is not a running native consumer.
        // frame_entry primes the bus immediately before the first Lua entry.
        crate::modhost::api::events::clear(&host);
        Ok(Instance {
            host,
            function,
            bridge,
            textures,
            sound_bank,
            font_bank,
            visibility,
            initialized: false,
            active: false,
            ejected: false,
            resources_retired: false,
            settings_config: None,
        })
    }

    fn invoke(
        instance: &Instance,
        kind: i32,
        value: Value,
        rendering: bool,
    ) -> mlua::Result<Value> {
        if !rendering {
            return instance.host.callback(kind, value);
        }
        let mut result = Value::Nil;
        instance.bridge.invoke(|| {
            let vm = crate::modhost::api::events::bus(&instance.host.lua).borrow().vm;
            let addon = crate::modhost::api::session(&instance.host.lua)
                .borrow()
                .addon
                .clone();
            let _gesture = crate::modhost::ui::gesture::enter_render_scope(vm, &addon);
            result = instance.host.callback(kind, value)?;
            Ok(())
        })?;
        Ok(result)
    }

    fn retire(&mut self, entry: &mut Entry) {
        if let Some(i) = entry.instance.as_mut()
            && !i.resources_retired
        {
            self.retired.push(i.textures.clone());
            i.resources_retired = true;
        }
    }

    fn save(&mut self, entry: &mut Entry, rendering: bool) {
        if entry.status == Status::Failed {
            return;
        }
        let Some(i) = entry.instance.as_mut().filter(|i| i.initialized) else {
            return;
        };
        i.resources_retired = false;
        match Self::invoke(i, 2, Value::Nil, rendering) {
            Ok(value) => {
                let result = if let Some(s) = &mut self.named {
                    crate::modhost::vm::profile::encode(value)
                        .map(|value| {
                            s.data.addons.insert(entry.key.clone(), value);
                            s.dirty = true;
                            s.bump_generation();
                        })
                        .map_err(|e| e.to_string())
                } else {
                    self.legacy_settings_gen = self.legacy_settings_gen.wrapping_add(1);
                    if let Some(i) = entry.instance.as_mut() {
                        i.settings_config = None;
                    }
                    // The synchronous write must land after any earlier background write of this file.
                    self.flush_writes();
                    self.storage.save_profile(&entry.key, value)
                };
                if let Err(e) = result {
                    self.diagnostic(Some(&entry.metadata.id), "storage", e);
                }
            }
            Err(e) => self.fail(entry, "save", e.to_string(), rendering),
        }
        if let Some(i) = entry.instance.as_ref().filter(|i| !i.active) {
            i.visibility.clear();
        }
    }

    fn load(&mut self, entry: &mut Entry, rendering: bool) {
        if entry.status == Status::Failed {
            return;
        }
        let Some(i) = entry.instance.as_mut().filter(|i| i.initialized) else {
            return;
        };
        i.resources_retired = false;
        let saved = if let Some(s) = &self.named {
            s.data
                .addons
                .get(&entry.key)
                .map(|value| crate::modhost::vm::profile::decode(&i.host.lua, value).map_err(|e| e.to_string()))
                .transpose()
        } else {
            self.storage.load_profile(&entry.key, &i.host.lua)
        };
        match saved {
            Ok(Some(value)) => {
                if let Err(e) = Self::invoke(i, 3, value, rendering) {
                    self.fail(entry, "load", e.to_string(), rendering);
                }
            }
            Ok(None) => {
                let _ = crate::modhost::api::settings::callback(&i.host.lua, 3, &Value::Nil);
            }
            Err(e) => self.diagnostic(Some(&entry.metadata.id), "storage", e),
        }
        if let Some(i) = entry.instance.as_ref().filter(|i| !i.active) {
            i.visibility.clear();
        }
    }

    fn disable(
        &mut self,
        entry: &mut Entry,
        rendering: bool,
        save: bool,
        disposition: Disposition,
    ) {
        let active = entry.instance.as_ref().is_some_and(|i| i.active);
        if active {
            if let Some(i) = entry.instance.as_ref() {
                let _ = crate::modhost::api::events::lifecycle(&i.host, "disabling");
            }
        }
        if let Some(i) = entry.instance.as_ref() {
            let messages = crate::modhost::api::finish(&i.host.lua);
            for message in messages {
                self.diagnostic(Some(&entry.metadata.id), "disable", message);
            }
        }
        if active && save {
            self.save(entry, rendering);
        }
        // A settings write the mod made before it was disabled must be on the disk before anything reads it
        // again (the mod enabled once more, a profile switch).
        self.flush_writes();
        if let Some(i) = entry.instance.as_mut()
            && i.active
        {
            // Clear before invoking user code so a failing cleanup cannot repeat.
            i.active = false;
            i.settings_config = None;
            i.sound_bank.borrow_mut().set_active(false);
            if let Err(e) = Self::invoke(i, 1, Value::Nil, rendering) {
                entry.status = Status::Failed;
                self.diagnostic(Some(&entry.metadata.id), "cleanup", e.to_string());
            }
        }
        // Ordinary disable retains the environment and all live cached handles.
        if let Some(i) = &entry.instance {
            i.visibility.clear();
            crate::modhost::api::events::clear(&i.host);
            // Clearing the last bus can diagnose revoked-generation source deltas.
            // Drain again before reload/shutdown can retire this VM.
            for message in crate::modhost::api::finish(&i.host.lua) {
                self.diagnostic(Some(&entry.metadata.id), "disable", message);
            }
        }
        // A callback failure is terminal even during an ordinary transition.
        if disposition == Disposition::Retire || entry.status == Status::Failed {
            if let Some(i) = entry.instance.as_mut() {
                for error in crate::modhost::vm::file_io::close_all(&i.host.lua) {
                    self.diagnostic(Some(&entry.metadata.id), "file", error);
                }
                i.sound_bank.borrow_mut().close_all();
            }
            self.retire(entry);
        }
        if entry.status != Status::Failed {
            entry.status = Status::Disabled;
        }
        // What DisableScript wrote and what closing the mod's open files wrote are waited for too (the flush above
        // ran before them): disable, reload and a profile switch return with those files on the disk.
        self.flush_writes();
        crate::modhost::ui::toggles::set_addon_enabled(&entry.metadata.id, false);
        crate::modhost::controls::set_addon_enabled(&entry.metadata.id, false);
        crate::modhost::ui::hud_layer::clear_addon(&entry.metadata.id);
    }

    fn fail(&mut self, entry: &mut Entry, phase: &'static str, error: String, rendering: bool) {
        self.diagnostic(Some(&entry.metadata.id), phase, error);
        entry.status = Status::Failed;
        entry.limit_blocked = false;
        self.disable(entry, rendering, false, Disposition::Retire);
    }
    fn current_settings_config(&self) -> SettingsConfig {
        match &self.named {
            Some(s) => SettingsConfig::Named {
                session_id: s.session_id,
                generation: s.generation,
            },
            None => SettingsConfig::Legacy(self.legacy_settings_gen, crate::modhost::ui::toggles::persist_generation()),
        }
    }
    fn configure_native_settings(&self, entry: &mut Entry) {
        let Some(i) = &mut entry.instance else {
            return;
        };
        let target = self.current_settings_config();
        if i.settings_config == Some(target) {
            return;
        }
        let key = entry.key.clone();
        let (value, writer): (Option<serde_json::Value>, crate::modhost::api::settings::Writer) =
            if let Some(s) = &self.named {
                let value = s.data.addons.get(&key).cloned();
                // Refuses now as before; the disk write follows on the background writer.
                let writer = crate::modhost::api::settings::queued_profile_writer(
                    s.store.clone(),
                    self.writes.clone(),
                    s.data.clone(),
                    s.active.clone(),
                    s.writable,
                    key,
                    entry.metadata.id.clone(),
                );
                (value, writer)
            } else {
                // a save of a mod still queued reaches the disk before the disk is read back (this runs only
                // when a generation changed; it waits for as long as the queued writes take)
                self.writes.flush();
                let value = self
                    .storage
                    .load_profile(&key, &i.host.lua)
                    .ok()
                    .flatten()
                    .and_then(|v| crate::modhost::vm::profile::encode(v).ok());
                let writer = crate::modhost::api::settings::queued_writer(
                    self.storage.clone(),
                    self.writes.clone(),
                    key,
                    entry.metadata.id.clone(),
                );
                (value, writer)
            };
        crate::modhost::api::settings::configure(&i.host, value, writer);
        i.settings_config = Some(target);
        #[cfg(test)]
        self.settings_configures
            .set(self.settings_configures.get().wrapping_add(1));
    }
    fn collect_native_settings(&mut self, entry: &Entry) {
        let Some(i) = &entry.instance else {
            return;
        };
        let value = crate::modhost::api::settings::slot(&i.host.lua)
            .borrow_mut()
            .committed
            .take();
        if let (Some(value), Some(s)) = (value, self.named.as_mut()) {
            s.data.addons.insert(entry.key.clone(), value);
            s.dirty = true;
            s.bump_generation();
        }
    }

    fn command(&mut self, command: Command) {
        // a mod turned on or off, reloaded or rescanned: two mods that want one window may be told about again
        match &command {
            Command::Enable(id, _) | Command::Reload(id) => crate::modhost::api::window_conflict::changed_for(id),
            Command::Rescan => crate::modhost::api::window_conflict::changed(),
            _ => {}
        }
        if matches!(command, Command::Rescan) {
            self.rescan(true);
            return;
        }
        let id = match &command {
            Command::Enable(id, _)
            | Command::Reload(id)
            | Command::Settings(id)
            | Command::Save(id)
            | Command::Load(id) => id,
            Command::Rescan => unreachable!(),
        };
        let Some(index) = self.entries.iter().position(|e| e.metadata.id == *id) else {
            self.diagnostic(Some(id), "command", "mod is not discovered".into());
            return;
        };
        let mut entry = self.entries.remove(index);
        match command {
            Command::Enable(_, enabled) => {
                if enabled && entry.status == Status::Failed {
                    self.diagnostic(
                        Some(&entry.metadata.id),
                        "command",
                        "reload a failed mod before enabling it".into(),
                    );
                } else {
                    entry.enabled_intent = enabled;
                    crate::modhost::ui::toggles::set_addon_enabled(&entry.metadata.id, enabled);
                    crate::modhost::controls::set_addon_enabled(&entry.metadata.id, enabled);
                    let grant = enabled.then(|| Disclosure::for_addon(&entry.metadata));
                    let legacy_enable = if let Some(s) = &mut self.named {
                        s.data.enabled.insert(entry.key.clone(), enabled);
                        s.dirty = true;
                        s.bump_generation();
                        None
                    } else {
                        Some((entry.key.as_str(), enabled))
                    };
                    let id = &entry.metadata.id;
                    let result = self.storage.update_enable_state(
                        legacy_enable,
                        grant.as_ref().map(|grant| (id.as_str(), grant)),
                    );
                    if let Some(grant) = grant {
                        self.disclosures.insert(id.clone(), grant);
                        self.diagnostics.retain(|d| d.phase != "permissions" || d.id.as_ref() != Some(id));
                    }
                    if let Err(e) = result {
                        self.diagnostic(Some(&entry.metadata.id), "storage", e);
                    }
                    if !enabled {
                        // the mods this one kept from a window get their turn: each is reloaded, and asks again as
                        // it starts (`window_conflict`)
                        let turn = crate::modhost::api::window_conflict::losers_of(&entry.metadata.id);
                        self.disable(&mut entry, true, true, Disposition::Retain);
                        for (loser, vm) in turn {
                            // not one in the middle of something (a window of its own up, a text box typed into, a
                            // question open): it takes the window when it next asks, and its yellow line stays until
                            // then
                            if !crate::modhost::api::window_conflict::mid_use(vm) {
                                self.commands.push_back(Command::Reload(loser));
                            }
                        }
                    } else if entry.instance.as_ref().is_some_and(|i| {
                        self.retired
                            .iter()
                            .any(|bank| Rc::ptr_eq(bank, &i.textures))
                    }) {
                        entry.not_before = self.frame_number + 1;
                    }
                }
            }
            Command::Reload(_) => {
                let count = self.entries.iter().filter(|e| e.instance.is_some()).count()
                    + usize::from(entry.instance.is_some());
                if count >= MAX_INSTANCES {
                    self.diagnostic(
                        Some(&entry.metadata.id),
                        "reload",
                        format!("{MAX_INSTANCES} VM limit prevents staging a fresh replacement; remove a mod first"),
                    );
                } else {
                    match self.prepare(&entry.metadata) {
                        Err(e) => self.diagnostic(Some(&entry.metadata.id), "reload", e),
                        Ok(new) => {
                            self.disable(&mut entry, true, true, Disposition::Retire);
                            entry.instance = Some(new);
                            entry.status = Status::Disabled;
                            entry.not_before = self.frame_number + 1;
                        }
                    }
                }
            }
            Command::Save(_) => self.save(&mut entry, true),
            Command::Load(_) => self.load(&mut entry, true),
            Command::Settings(_) => {
                if entry.status != Status::Failed
                    && let Some(i) = entry.instance.as_mut().filter(|i| i.initialized)
                {
                    i.resources_retired = false;
                    if let Err(e) = Self::invoke(i, 0, Value::Nil, true) {
                        self.fail(&mut entry, "settings", e.to_string(), true);
                    }
                    if let Some(i) = entry.instance.as_ref().filter(|i| !i.active) {
                        i.visibility.clear();
                    }
                }
            }
            Command::Rescan => unreachable!(),
        }
        self.entries.insert(index, entry);
    }

    /// Bind a remembered enable to its disclosure before any VM can start.
    fn check_enabled_disclosure(&mut self, addon: &DiscoveredAddon, requested: bool) -> bool {
        let new = Disclosure::for_addon(addon);
        let (allowed, update) = match self.disclosures.get(&addon.id) {
            Some(old) if old.allows(&new) => return requested,
            // A bundled package exactly as a release of this client shipped it carries that release's own
            // grants: re-adopted silently, the player's choice kept.
            Some(_)
                if crate::modhost::build_slots::is_shipped(
                    &addon.id,
                    &addon.package_root,
                    &self.root,
                    &addon.entry,
                ) =>
            {
                (true, Some(new))
            }
            // The player's off stays off: its new labels show, with nothing to accept.
            _ if !requested => return false,
            Some(old) => {
                let mut blocked = old.clone();
                blocked.blocked = true;
                (false, (!old.blocked).then_some(blocked))
            }
            None => (true, Some(new)),
        };
        if let Some(record) = update {
            let persisted = self.storage.update_enable_state(None, Some((&addon.id, &record)));
            self.disclosures.insert(addon.id.clone(), record);
            if let Err(error) = persisted {
                self.diagnostic(Some(&addon.id), "storage", error);
            }
        }
        if !allowed && !self.diagnostics.iter().any(|d| {
            d.phase == "permissions" && d.id.as_deref() == Some(addon.id.as_str())
        }) {
            self.diagnostic(
                Some(&addon.id), "permissions",
                "its permissions changed; enable it again to accept".into(),
            );
        }
        // `allowed` is false only for a blocked enable; a shipped package keeps the player's choice
        allowed && requested
    }

    fn rescan(&mut self, rendering: bool) {
        let discovery = crate::modhost::vm::discovery::discover(&self.root);
        for d in discovery.diagnostics {
            self.diagnostic(
                None,
                "discovery",
                format!("{}: {}", d.path.display(), d.message),
            );
        }
        let mut old = std::mem::take(&mut self.entries);
        for metadata in discovery.addons {
            let found = old.iter().position(|e| e.metadata.id == metadata.id);
            if let Some(index) = found
                && old[index].metadata == metadata
            {
                self.entries.push(old.remove(index));
                continue;
            }
            let intent = found.map(|index| {
                let mut entry = old.remove(index);
                let intent = entry.enabled_intent;
                self.disable(&mut entry, rendering, true, Disposition::Retire);
                intent
            });
            let key = match Storage::key(&metadata) {
                Ok(key) => key,
                Err(e) => {
                    self.diagnostic(Some(&metadata.id), "storage", e);
                    continue;
                }
            };
            let saved_intent = if let Some(s) = &self.named {
                Ok(Some(s.data.enabled_for(&metadata, &key)))
            } else {
                self.storage.enabled(&key)
            };
            let persisted = match saved_intent {
                Ok(v) => v,
                Err(e) => {
                    self.diagnostic(Some(&metadata.id), "storage", e);
                    None
                }
            };
            let requested = intent.or(persisted).unwrap_or(metadata.initially_enabled);
            let enabled_intent = self.check_enabled_disclosure(&metadata, requested);
            crate::modhost::ui::toggles::set_addon_enabled(&metadata.id, enabled_intent);
            crate::modhost::controls::set_addon_enabled(&metadata.id, enabled_intent);
            if !enabled_intent {
                crate::modhost::ui::hud_layer::clear_addon(&metadata.id);
            }
            self.entries.push(Entry {
                metadata,
                key,
                enabled_intent,
                status: Status::Disabled,
                instance: None,
                not_before: self.frame_number,
                limit_blocked: false,
            });
        }
        for mut removed in old {
            self.disable(&mut removed, rendering, true, Disposition::Retire);
        }
        self.entries.sort_by(|a, b| {
            a.metadata
                .entry
                .cmp(&b.metadata.entry)
                .then(a.metadata.id.cmp(&b.metadata.id))
        });
    }

    fn shutdown_inner(&mut self, collect: bool) {
        if self.shut_down {
            return;
        }
        self.shut_down = true;
        self.commands.clear();
        let named_shutdown = self.named.is_some();
        if named_shutdown {
            self.capture_shutdown_profile();
        }
        let mut entries = std::mem::take(&mut self.entries);
        for entry in &mut entries {
            if !named_shutdown && entry.status != Status::Failed {
                self.save(entry, false);
            }
            self.disable(entry, false, false, Disposition::Retire);
            if let Some(i) = entry
                .instance
                .as_mut()
                .filter(|i| i.initialized && !i.ejected)
            {
                i.ejected = true;
                if let Err(e) = Self::invoke(i, 4, Value::Nil, false) {
                    self.diagnostic(Some(&entry.metadata.id), "eject", e.to_string());
                }
            }
            // Final callbacks can allocate resources even outside a UI frame.
            if let Some(i) = &entry.instance {
                i.visibility.clear();
            }
            if let Some(i) = entry.instance.as_mut() {
                i.sound_bank.borrow_mut().close_all();
                i.resources_retired = false;
            }
            self.retire(entry);
        }
        self.entries = entries;
        self.flush_writes();
        if collect {
            self.after_render();
        }
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        crate::modhost::ui::hud_claims::publish(false);
        // If the caller omitted the render boundary, do not unregister handles
        // possibly present in outstanding draw data. Renderer teardown owns them.
        self.shutdown_inner(!self.awaiting_render);
    }
}

#[cfg(test)]
impl Manager {
    pub fn set_call_limit_for_all(&mut self, limit: usize) {
        for entry in &mut self.entries {
            if let Some(instance) = &mut entry.instance {
                instance.bridge.set_call_limit(limit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    include!("tests/manager_profiles_tests.rs");
    include!("tests/settings_write_manager_tests.rs");
    include!("tests/manager_scope_recovery_tests.rs");
    include!("tests/fixture_mod_tests.rs");
    include!("tests/window_conflict_manager_tests.rs");

    use crate::modhost::big_stack;
    use super::*;
    use dear_imgui_rs::Context;
    use dear_imgui_wgpu::{FramebufferExtent, WgpuInitInfo};
    use mlua::{AnyUserData, Lua, Table};
    use std::{
        fs,
        path::Path,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "eqoa-host-manager-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            // a folder with this process id is left by an earlier process that had the same id
            let _ = fs::remove_dir_all(&path);
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn package(&self, name: &str, enabled: bool, source: &str) {
            let root = self.0.join(name);
            fs::create_dir_all(root.join("modules")).unwrap();
            // A mod's entry runs once; these fixtures were written to run every frame (`fixture::per_frame_main`).
            fs::write(root.join("main.lua"), crate::modhost::fixture::per_frame_main(source)).unwrap();
            fs::write(root.join("modules/private.lua"), "return {value=0}").unwrap();
            fs::write(root.join("mod.json"), serde_json::to_vec(&serde_json::json!({
                "schema_version":1,"api":"eqoa/1","id":name,"name":name,"entry":"main.lua","enabled":enabled,"capabilities":["eqoa.events.on"]
            })).unwrap()).unwrap();
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
            assert!(
                self.0
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("eqoa-host-manager-")
            );
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct Gpu {
        renderer: Rc<RefCell<WgpuRenderer>>,
        context: Context,
        device: wgpu::Device,
        queue: wgpu::Queue,
    }
    impl Gpu {
        fn new() -> Option<Self> {
            let instance = wgpu::Instance::default();
            let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("SKIP host_manager GPU prerequisite: {e}");
                    return None;
                }
            };
            let (device, queue) =
                pollster::block_on(adapter.request_device(&Default::default())).unwrap();
            let mut context = Context::create();
            context.set_ini_filename::<PathBuf>(None).unwrap();
            let renderer = Rc::new(RefCell::new(
                WgpuRenderer::new(
                    WgpuInitInfo::new(
                        device.clone(),
                        queue.clone(),
                        wgpu::TextureFormat::Rgba8Unorm,
                    ),
                    &mut context,
                )
                .unwrap(),
            ));
            Some(Self {
                renderer,
                context,
                device,
                queue,
            })
        }
        fn manager(&self, root: &Path, config: Option<PathBuf>) -> Manager {
            Manager::new(
                root.to_owned(),
                config,
                &self.device,
                &self.queue,
                self.renderer.clone(),
            )
        }
        fn begin(&mut self) {
            self.context.io_mut().set_display_size([256.0, 192.0]);
            self.context
                .io_mut()
                .set_display_framebuffer_scale([1.0, 1.0]);
            self.context.io_mut().set_delta_time(1.0 / 60.0);
            self.context.frame();
        }
        // Records/submits actual shared-backend draw data, intentionally leaves
        // retirement to the caller so pre/post after_render handles are testable.
        fn render(&mut self) -> wgpu::Texture {
            let target = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("manager isolation fixture"),
                size: wgpu::Extent3d {
                    width: 256,
                    height: 192,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = target.create_view(&Default::default());
            let mut encoder = self.device.create_command_encoder(&Default::default());
            {
                let mut renderer = self.renderer.borrow_mut();
                let frame = self.context.render(renderer.renderer_consumer().unwrap());
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                renderer
                    .render(frame, &mut pass, FramebufferExtent::new(256, 192))
                    .unwrap();
            }
            self.queue.submit([encoder.finish()]);
            target
        }
        fn frame(&mut self, manager: &mut Manager) {
            self.begin();
            manager.frame(Snapshot::default());
            self.render();
            manager.after_render();
        }
        fn pixels(&self, target: &wgpu::Texture) -> Vec<u8> {
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 256 * 192 * 4,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = self.device.create_command_encoder(&Default::default());
            encoder.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(256 * 4),
                        rows_per_image: Some(192),
                    },
                },
                target.size(),
            );
            self.queue.submit([encoder.finish()]);
            let (send, recv) = std::sync::mpsc::channel();
            buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |r| send.send(r).unwrap());
            self.device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            recv.recv().unwrap().unwrap();
            buffer.slice(..).get_mapped_range().unwrap().to_vec()
        }
    }
    fn lua(manager: &Manager, id: &str) -> Lua {
        manager
            .entries
            .iter()
            .find(|e| e.metadata.id == id)
            .unwrap()
            .instance
            .as_ref()
            .unwrap()
            .host
            .lua
            .clone()
    }
    fn count(manager: &Manager, id: &str) -> i32 {
        lua(manager, id).globals().get("count").unwrap()
    }
    fn transcript(lua: &Lua) -> Vec<String> {
        lua.globals()
            .get::<Table>("events")
            .unwrap()
            .sequence_values()
            .collect::<mlua::Result<_>>()
            .unwrap()
    }
    const SCRIPT: &str = r#"
        local module=require('private')
        module.value=module.value+1
        module_value=module.value
        count=(count or 0)+1
        events=events or {}
        table.insert(events,'entry:'..count)
        if not registered then
            registered=true
            SERVICES.register_callback(SERVICES.callback_type.Load,function(saved) table.insert(events,'load:'..saved[3]) end)
            SERVICES.register_callback(SERVICES.callback_type.Save,function() return {[3]=count} end)
            SERVICES.register_callback(SERVICES.callback_type.DisableScript,function() table.insert(events,'wrong-disable') end)
            SERVICES.register_callback(SERVICES.callback_type.DisableScript,function() table.insert(events,'disable') end)
            SERVICES.register_callback(SERVICES.callback_type.OnEject,function() table.insert(events,'eject') end)
        end
    "#;

    #[test]
    fn host_manager_callbacks_retain_disabled_resources_and_retire_eject_resources() {
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("a",true,r#"
            if not registered then
                registered=true
                local function texture() return SERVICES.create_texture_from_memory(string.char(255,0,0,255),1,1) end
                SERVICES.register_callback(SERVICES.callback_type.Settings,function() settings_seen=SERVICES.test_start_menu_open();settings_texture=texture();eqoa.imgui.Text('settings') end)
                SERVICES.register_callback(SERVICES.callback_type.Save,function() save_seen=SERVICES.test_start_menu_open();save_texture=texture();return {[3]=7} end)
                SERVICES.register_callback(SERVICES.callback_type.Load,function(saved) loaded=saved[3];load_seen=SERVICES.test_start_menu_open();load_texture=texture() end)
                SERVICES.register_callback(SERVICES.callback_type.OnEject,function() eject_count=(eject_count or 0)+1;eject_texture=texture();eqoa.imgui.Text('not allowed outside frame') end)
            end
        "#);
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        let retained = lua(&manager, "a");
        manager.queue(Command::Save("a".into()));
        manager.queue(Command::Load("a".into()));
        manager.queue(Command::Settings("a".into()));
        assert!(
            retained
                .globals()
                .get::<Option<i32>>("settings_seen")
                .unwrap()
                .is_none()
        );
        gpu.begin();
        manager.frame(Snapshot {
            in_game: false,
            start_menu: true,
            ..Snapshot::default()
        });
        gpu.render();
        manager.after_render();
        for key in ["save_seen", "load_seen", "settings_seen"] {
            assert_eq!(retained.globals().get::<i32>(key).unwrap(), 1);
        }
        assert_eq!(retained.globals().get::<i32>("loaded").unwrap(), 7);
        manager.queue(Command::Enable("a".into(), false));
        gpu.frame(&mut manager);
        manager.queue(Command::Save("a".into()));
        manager.queue(Command::Load("a".into()));
        manager.queue(Command::Settings("a".into()));
        gpu.frame(&mut manager);
        for key in ["save_texture", "load_texture", "settings_texture"] {
            let handle = retained.globals().get::<AnyUserData>(key).unwrap();
            assert!(
                Textures::raw(&handle).is_ok(),
                "successful disabled {key} callback retains its cached allocation"
            );
        }
        let released = retained
            .globals()
            .get::<AnyUserData>("save_texture")
            .unwrap();
        retained
            .load("SERVICES.release_texture(save_texture)")
            .exec()
            .unwrap();
        gpu.frame(&mut manager);
        assert!(Textures::raw(&released).is_err());
        assert!(
            Textures::raw(
                &retained
                    .globals()
                    .get::<AnyUserData>("load_texture")
                    .unwrap()
            )
            .is_ok(),
            "explicit release must preserve other retained allocations"
        );
        manager.shutdown();
        manager.shutdown();
        assert_eq!(retained.globals().get::<i32>("eject_count").unwrap(), 1);
        let handle = retained
            .globals()
            .get::<AnyUserData>("eject_texture")
            .unwrap();
        assert!(
            Textures::raw(&handle).is_err(),
            "OnEject error must not skip final resource cleanup"
        );
        assert!(manager.diagnostics().iter().any(|d| d.phase == "eject"));
    }

    #[test]
    fn host_manager_order_private_modules_toggle_globals_callbacks_and_persisted_false() {
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("a", true, SCRIPT);
        scripts.package("b", true, SCRIPT);
        let addon = crate::modhost::vm::discovery::discover(&scripts.0)
            .addons
            .into_iter()
            .find(|a| a.id == "a")
            .unwrap();
        let storage = Storage::new(Some(config.0.clone()));
        let key = Storage::key(&addon).unwrap();
        storage
            .save_profile(&key, Lua::new().load("return {[3]=41}").eval().unwrap())
            .unwrap();
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        assert!(manager.entries.iter().all(|e| e.instance.is_none()));
        gpu.frame(&mut manager);
        assert_eq!(transcript(&lua(&manager, "a")), ["entry:1", "load:41"]);
        gpu.frame(&mut manager);
        assert_eq!(count(&manager, "a"), 2);
        assert_eq!(count(&manager, "b"), 2);
        assert_eq!(
            lua(&manager, "a")
                .globals()
                .get::<i32>("module_value")
                .unwrap(),
            2
        );
        manager.queue(Command::Enable("a".into(), false));
        assert_eq!(
            count(&manager, "a"),
            2,
            "queue must not execute Lua immediately"
        );
        gpu.frame(&mut manager);
        manager.queue(Command::Enable("a".into(), false));
        gpu.frame(&mut manager);
        assert_eq!(
            transcript(&lua(&manager, "a")),
            ["entry:1", "load:41", "entry:2", "disable"]
        );
        assert_eq!(count(&manager, "b"), 4);
        manager.queue(Command::Enable("a".into(), true));
        gpu.frame(&mut manager);
        assert_eq!(
            count(&manager, "a"),
            3,
            "normal re-enable must preserve globals"
        );
        manager.queue(Command::Enable("a".into(), false));
        gpu.frame(&mut manager);
        let retained = lua(&manager, "a");
        manager.shutdown();
        manager.shutdown();
        assert_eq!(
            transcript(&retained)
                .iter()
                .filter(|s| s.as_str() == "eject")
                .count(),
            1
        );
        let restored = gpu.manager(&scripts.0, Some(config.0.clone()));
        assert!(
            !restored
                .entries()
                .into_iter()
                .find(|e| e.metadata.id == "a")
                .unwrap()
                .enabled_intent
        );
        assert!(restored.entries.iter().all(|e| e.instance.is_none()));
    }

    #[test]
    fn host_manager_gpu_failure_isolation_and_after_render_retirement() {
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("a",true,r#"
            count=0
            texture=SERVICES.create_texture_from_memory(string.char(255,0,255,255),1,1)
            SERVICES.register_callback(SERVICES.callback_type.DisableScript,function() error('cleanup-controlled') end)
            eqoa.events.on('render', function()
                count=count+1
                eqoa.imgui.Begin('victim')
                eqoa.imgui.Image(texture,64,64)
                if count==2 then error('primary-controlled') end
                eqoa.imgui.End()
            end)
        "#);
        scripts.package("b",true,r#"
            count=(count or 0)+1
            if not texture then texture=SERVICES.create_texture_from_memory(string.char(0,255,0,255),1,1) end
            if count>=4 then
                eqoa.imgui.Begin('cached healthy texture')
                eqoa.imgui.Image(texture,64,64)
                eqoa.imgui.End()
            else
                eqoa.imgui.GetBackgroundDrawList():AddLine(eqoa.imgui.vec2(0,16),eqoa.imgui.vec2(256,16),eqoa.imgui.GetColorU32(0,1,0,1),8)
            end
        "#);
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        let failed_lua = lua(&manager, "a");
        let handle = failed_lua.globals().get::<AnyUserData>("texture").unwrap();
        gpu.begin();
        manager.frame(Snapshot::default());
        assert!(
            Textures::raw(&handle).is_ok(),
            "cleanup must not unregister before the pass"
        );
        let target = gpu.render();
        let pixels = gpu.pixels(&target);
        assert!(
            pixels
                .chunks_exact(4)
                .any(|p| p[0] > 220 && p[1] < 30 && p[2] > 220),
            "texture emitted by failed A must survive current pass"
        );
        assert!(
            pixels
                .chunks_exact(4)
                .any(|p| p[0] < 30 && p[1] > 220 && p[2] < 30),
            "healthy B must render despite A's Begin/error"
        );
        manager.after_render();
        assert!(Textures::raw(&handle).is_err());
        assert_eq!(
            manager
                .entries()
                .into_iter()
                .find(|e| e.metadata.id == "a")
                .unwrap()
                .status,
            Status::Failed
        );
        assert!(
            manager
                .diagnostics()
                .iter()
                .any(|d| d.message.contains("primary-controlled"))
        );
        assert!(
            manager
                .diagnostics()
                .iter()
                .any(|d| d.message.contains("cleanup-controlled") && d.phase == "cleanup"),
            "{:?}",
            manager.diagnostics()
        );
        gpu.frame(&mut manager);
        assert_eq!(count(&manager, "a"), 2);
        assert_eq!(count(&manager, "b"), 3);
        let healthy_handle = lua(&manager, "b")
            .globals()
            .get::<AnyUserData>("texture")
            .unwrap();
        manager.queue(Command::Enable("b".into(), false));
        gpu.begin();
        manager.frame(Snapshot::default());
        assert!(
            Textures::raw(&healthy_handle).is_ok(),
            "normal disable retains its cached texture"
        );
        gpu.render();
        manager.after_render();
        assert!(Textures::raw(&healthy_handle).is_ok());
        let old_texture_id = Textures::raw(&healthy_handle).unwrap()._TexID;
        manager.queue(Command::Enable("b".into(), true));
        // Dear ImGui sizes a newly appearing window for one frame before
        // emitting its contents; warm it without replacing the cached handle.
        gpu.frame(&mut manager);
        gpu.begin();
        manager.frame(Snapshot::default());
        let target = gpu.render();
        let pixels = gpu.pixels(&target);
        manager.after_render();
        let resumed = lua(&manager, "b")
            .globals()
            .get::<AnyUserData>("texture")
            .unwrap();
        assert_eq!(
            resumed.to_pointer(),
            healthy_handle.to_pointer(),
            "reenable reuses same cached Lua userdata"
        );
        assert_eq!(Textures::raw(&resumed).unwrap()._TexID, old_texture_id);
        assert_eq!(count(&manager, "b"), 5);
        assert_eq!(
            manager
                .entries
                .iter()
                .find(|e| e.metadata.id == "b")
                .unwrap()
                .status,
            Status::Enabled
        );
        assert!(
            pixels
                .chunks_exact(4)
                .any(|p| p[0] < 30 && p[1] > 220 && p[2] < 30),
            "cached texture must render after reenable"
        );
        manager.shutdown();
        assert!(Textures::raw(&healthy_handle).is_err());
    }

    #[test]
    fn host_manager_health_pending_cleanup_pause_reload_and_coherent_snapshot() {
        big_stack(host_manager_health_pending_cleanup_pause_reload_and_coherent_snapshot_body)
    }
    fn host_manager_health_pending_cleanup_pause_reload_and_coherent_snapshot_body() {
        let Some(mut gpu) = Gpu::new() else { return };
        let scripts = Scratch::new();
        let config = Scratch::new();
        let source = r#"
            assert(SERVICES.test_in_game()==0 or SERVICES.test_max_hp()>0)
            if not initialized then
                initialized=true;SERVICES.test_hold_health('owner')
                SERVICES.register_callback(SERVICES.callback_type.DisableScript,function() SERVICES.test_hold_health('cleanup');SERVICES.test_release_health('owner');if cleanup_throw then error('health cleanup fault') end end)
                SERVICES.register_callback(SERVICES.callback_type.Load,function() SERVICES.test_hold_health('owner') end)
                SERVICES.register_callback(SERVICES.callback_type.Settings,function() SERVICES.test_hold_health('inactive') end)
                SERVICES.register_callback(SERVICES.callback_type.Save,function() return {[1]=true} end)
                SERVICES.register_callback(SERVICES.callback_type.OnEject,function() SERVICES.test_hold_health('eject');error('eject fault') end)
            end
            if throw then SERVICES.test_hold_health('fault');error('health controlled') end
        "#;
        scripts.package("a", true, source);
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        let waiting = Snapshot {
            in_game: true,
            ..Default::default()
        };
        gpu.begin();
        manager.frame(waiting);
        gpu.render();
        manager.after_render();
        assert_eq!(
            manager.entries[0].status,
            Status::Enabled,
            "prelogin Initialize must execute successfully"
        );
        assert!(!manager.health_hidden());
        assert!(
            manager
                .health_readiness()
                .unwrap()
                .contains("current-world")
        );
        let ready = Snapshot {
            health: crate::modhost::ui::claims::HealthSnapshot::new(true, 0, 100),
            ..waiting
        };
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(
            manager.health_hidden(),
            "pending Initialize promotes when ready"
        );
        manager.suspend_health();
        assert!(!manager.health_hidden());
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(manager.health_hidden());
        fs::write(scripts.0.join("a/main.lua"), "invalid Lua !!!").unwrap();
        manager.queue(Command::Reload("a".into()));
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(
            manager.health_hidden(),
            "failed compile keeps original claim"
        );
        fs::write(scripts.0.join("a/main.lua"), crate::modhost::fixture::per_frame_main(source)).unwrap();
        manager.queue(Command::Enable("a".into(), false));
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(!manager.health_hidden());
        manager.queue(Command::Settings("a".into()));
        manager.queue(Command::Load("a".into()));
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(!manager.health_hidden());
        manager.queue(Command::Enable("a".into(), true));
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(
            manager.health_hidden(),
            "a re-enable hands the saved settings to Load again, and this mod's Load holds the health"
        );
        manager.queue(Command::Load("a".into()));
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(manager.health_hidden());
        manager.queue(Command::Reload("a".into()));
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(!manager.health_hidden(), "fresh staged VM isn't active yet");
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(manager.health_hidden());
        // the mod's own code throws in its frame, and its cleanup callback throws too
        lua(&manager, "a").globals().set("throw", true).unwrap();
        lua(&manager, "a")
            .globals()
            .set("cleanup_throw", true)
            .unwrap();
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
        assert!(!manager.health_hidden());
        assert_eq!(manager.entries[0].status, Status::Failed);
        assert!(
            manager
                .diagnostics()
                .iter()
                .any(|d| d.phase == "cleanup" && d.message.contains("health cleanup fault"))
        );
        manager.shutdown();
        assert!(
            !manager.health_hidden(),
            "eject exception cannot retain claim"
        );
    }

    #[test]
    fn host_manager_cleanup_and_inactive_callback_errors_force_retirement() {
        let Some(mut gpu) = Gpu::new() else { return };
        for phase in ["cleanup", "save", "load", "settings"] {
            let scripts = Scratch::new();
            let config = Scratch::new();
            scripts.package("a", true, r#"
                count=(count or 0)+1
                local function texture() return SERVICES.create_texture_from_memory(string.char(255,0,0,255),1,1) end
                local function maybe_fail(phase)
                    if fail_phase==phase then bad_texture=texture();error('controlled-'..phase) end
                end
                if not texture_cache then
                    texture_cache=texture()
                    SERVICES.register_callback(SERVICES.callback_type.Save,function() maybe_fail('save');return {[1]=true} end)
                    SERVICES.register_callback(SERVICES.callback_type.Load,function() maybe_fail('load') end)
                    SERVICES.register_callback(SERVICES.callback_type.Settings,function() maybe_fail('settings') end)
                    SERVICES.register_callback(SERVICES.callback_type.DisableScript,function() maybe_fail('cleanup') end)
                end
            "#);
            let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
            gpu.frame(&mut manager);
            let retained = lua(&manager, "a");
            let cached = retained
                .globals()
                .get::<AnyUserData>("texture_cache")
                .unwrap();
            if phase == "cleanup" {
                retained.globals().set("fail_phase", phase).unwrap();
            }
            manager.queue(Command::Enable("a".into(), false));
            if phase != "cleanup" {
                gpu.frame(&mut manager);
                assert!(
                    Textures::raw(&cached).is_ok(),
                    "ordinary disable must retain before {phase} error"
                );
                retained.globals().set("fail_phase", phase).unwrap();
                manager.queue(match phase {
                    "save" => Command::Save("a".into()),
                    "load" => Command::Load("a".into()),
                    _ => Command::Settings("a".into()),
                });
            }
            gpu.begin();
            manager.frame(Snapshot::default());
            assert_eq!(
                manager.entries[0].status,
                Status::Failed,
                "{phase} failure requires reload"
            );
            let bad = retained
                .globals()
                .get::<AnyUserData>("bad_texture")
                .unwrap();
            assert!(Textures::raw(&cached).is_ok());
            assert!(
                Textures::raw(&bad).is_ok(),
                "terminal allocations survive recorded pass"
            );
            gpu.render();
            manager.after_render();
            assert!(Textures::raw(&cached).is_err());
            assert!(Textures::raw(&bad).is_err());
            manager.queue(Command::Enable("a".into(), true));
            gpu.frame(&mut manager);
            assert_eq!(manager.entries[0].status, Status::Failed);
            assert_eq!(
                count(&manager, "a"),
                1,
                "failed retained VM cannot be resumed"
            );
            manager.shutdown();
        }
    }

    #[test]
    fn host_manager_reload_compile_failure_keeps_old_vm_and_rescan_retires_only_removed() {
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("a", true, SCRIPT);
        scripts.package("b", true, SCRIPT);
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        lua(&manager, "a")
            .load("cached=SERVICES.create_texture_from_memory(string.char(255,0,0,255),1,1)")
            .exec()
            .unwrap();
        // mlua userdata references are weak with respect to their Lua owner.
        // Keep the old VM alive in the test to inspect deferred GPU expiry.
        let old_lua = lua(&manager, "a");
        let old_handle = old_lua.globals().get::<AnyUserData>("cached").unwrap();
        fs::write(scripts.0.join("a/main.lua"), "this is not valid Lua !!!").unwrap();
        manager.queue(Command::Reload("a".into()));
        gpu.frame(&mut manager);
        assert_eq!(count(&manager, "a"), 2);
        assert_eq!(count(&manager, "b"), 2);
        assert!(
            Textures::raw(&old_handle).is_ok(),
            "syntax failure preserves old texture"
        );
        fs::write(scripts.0.join("a/main.lua"), SCRIPT).unwrap();
        fs::write(scripts.0.join("a/modules/private.lua"), "return {value=80}").unwrap();
        manager.queue(Command::Reload("a".into()));
        gpu.frame(&mut manager);
        gpu.frame(&mut manager);
        assert!(
            Textures::raw(&old_handle).is_err(),
            "successful replacement retires old bank"
        );
        assert_eq!(
            count(&manager, "a"),
            1,
            "replacement initializes on a subsequent frame"
        );
        assert_eq!(
            lua(&manager, "a")
                .globals()
                .get::<i32>("module_value")
                .unwrap(),
            81
        );
        manager.queue(Command::Enable("a".into(), false));
        gpu.frame(&mut manager);
        let disabled_lua = lua(&manager, "a");
        disabled_lua
            .load("cached=SERVICES.create_texture_from_memory(string.char(255,0,0,255),1,1)")
            .exec()
            .unwrap();
        let disabled_handle = disabled_lua.globals().get::<AnyUserData>("cached").unwrap();
        fs::write(scripts.0.join("a/main.lua"), "invalid Lua !!!").unwrap();
        manager.queue(Command::Reload("a".into()));
        gpu.frame(&mut manager);
        assert!(
            Textures::raw(&disabled_handle).is_ok(),
            "syntax failure preserves disabled bank too"
        );
        fs::write(scripts.0.join("a/main.lua"), SCRIPT).unwrap();
        manager.queue(Command::Reload("a".into()));
        gpu.frame(&mut manager);
        assert!(
            Textures::raw(&disabled_handle).is_err(),
            "replacement must retire even an already-disabled bank"
        );
        assert!(
            !manager
                .entries()
                .into_iter()
                .find(|e| e.metadata.id == "a")
                .unwrap()
                .enabled_intent
        );
        fs::rename(scripts.0.join("a"), scripts.0.join(".removed-a")).unwrap();
        manager.queue(Command::Rescan);
        gpu.frame(&mut manager);
        assert!(manager.entries().iter().all(|e| e.metadata.id != "a"));
        assert_eq!(count(&manager, "b"), 8);
        scripts.package("c", true, "count=(count or 0)+1");
        manager.queue(Command::Rescan);
        gpu.frame(&mut manager);
        scripts.package("duplicate", true, "error('duplicate must not execute')");
        fs::write(scripts.0.join("duplicate/mod.json"),r#"{"schema_version":1,"api":"eqoa/1","id":"b","entry":"main.lua","enabled":true}"#).unwrap();
        manager.queue(Command::Rescan);
        gpu.frame(&mut manager);
        assert!(manager.entries().iter().all(|e| e.metadata.id != "b"));
        assert_eq!(
            count(&manager, "c"),
            2,
            "duplicate invalidation must preserve the neighbor VM"
        );
        manager.shutdown();
    }

    #[test]
    fn perf_review_m5_shutdown_persists_capture_loss_diagnostics() {
        use crate::modhost::api::core as native_core;
        native_core::fixture_demand(false);
        native_core::CORE.with(|c| *c.borrow_mut() = native_core::Core::default());
        let Some(mut gpu) = Gpu::new() else { return };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("loss", true, "count=(count or 0)+1");
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        for _ in 0..8193 {
            native_core::defer(1, |_| {});
        }
        native_core::observe_text("private-old-world-line", [1.; 4]);
        native_core::CORE.with(|c| c.borrow_mut().reset("zone"));
        manager.shutdown();
        assert!(
            manager
                .diagnostics()
                .iter()
                .any(|d| d.message.contains("source.generation")),
            "retirement must drain post-clear diagnostics"
        );
        let log = fs::read_to_string(scripts.0.join("mods_error.log")).unwrap();
        assert!(log.contains("source.capture") && log.contains("source.generation"));
        assert!(!log.contains("private-old-world-line"));
    }

    #[test]
    fn perf_review_l3_disabled_host_keeps_last_real_snapshot() {
        let Some(mut gpu) = Gpu::new() else { return };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("retained", true, "count=(count or 0)+1");
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        let mut full = Snapshot {
            in_game: true,
            health: crate::modhost::ui::claims::HealthSnapshot::new(true, 1, 1),
            ..Default::default()
        };
        full.ui_mode = 77;
        for disabled in [false, true] {
            if disabled {
                manager.queue(Command::Enable(
                    manager.entries[0].metadata.id.clone(),
                    false,
                ));
            }
            gpu.begin();
            manager.frame(full);
            gpu.render();
            manager.after_render();
        }
        assert!(!manager.entries[0].instance.as_ref().unwrap().active);
        gpu.begin();
        manager.frame(Snapshot {
            capture_pending: true,
            ..Default::default()
        });
        gpu.render();
        manager.after_render();
        assert_eq!(
            manager.entries[0]
                .instance
                .as_ref()
                .unwrap()
                .host
                .snapshot
                .get()
                .ui_mode,
            77
        );
    }

    #[test]
    fn perf_review_m2_disabled_reload_does_not_activate_capture() {
        use crate::modhost::api::core as native_core;
        native_core::fixture_demand(false);
        native_core::manager_demand(false);
        let Some(mut gpu) = Gpu::new() else { return };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("staged", false, "count=(count or 0)+1");
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        manager.queue(Command::Reload("staged".into()));
        gpu.frame(&mut manager);
        assert!(!manager.entries[0].instance.as_ref().unwrap().active);
        assert!(
            !native_core::capture_requested(),
            "a compiled, disabled VM is not a live consumer"
        );
        manager.queue(Command::Enable("staged".into(), true));
        gpu.begin();
        manager.frame(Snapshot {
            capture_pending: true,
            ..Default::default()
        });
        gpu.render();
        manager.after_render();
        assert!(native_core::capture_requested());
        gpu.frame(&mut manager);
        assert!(manager.entries[0].instance.as_ref().unwrap().active);
    }

    #[test]
    fn perf_review_m2_waiting_profile_has_no_capture_demand() {
        use crate::modhost::api::core as native_core;
        native_core::fixture_demand(false);
        native_core::manager_demand(false);
        let Some(mut gpu) = Gpu::new() else { return };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("pending", true, "count=(count or 0)+1");
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        manager.enable_profiles(Some(config.0.clone()));
        manager.set_waiting_world_for_test(true);
        manager.entries[0].enabled_intent = true;
        gpu.frame(&mut manager);
        assert!(manager.entries[0].instance.is_none());
        assert!(
            !native_core::capture_requested(),
            "intent without a live or eligible consumer must stay quiescent"
        );
        manager.set_waiting_world_for_test(false);
        gpu.begin();
        manager.frame(Snapshot {
            capture_pending: true,
            ..Default::default()
        });
        gpu.render();
        manager.after_render();
        assert!(
            native_core::capture_requested(),
            "eligible enable must request its bootstrap window"
        );
        assert!(manager.entries[0].instance.is_none());
        native_core::presentation();
        native_core::presentation();
        assert!(
            !native_core::capture_requested(),
            "bootstrap demand must expire without a VM"
        );
        gpu.frame(&mut manager);
        assert!(manager.entries[0].instance.as_ref().unwrap().active);
        manager.shutdown();
        assert!(!native_core::capture_requested());
    }

    /// 27 bundled mods plus legacy ones need more than the old 16 VMs: 30 all start.
    #[test]
    fn thirty_enabled_mods_all_start_and_a_blocked_one_starts_when_a_slot_frees() {
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        for n in 0..30 {
            scripts.package(&format!("n{n:02}"), true, "count=(count or 0)+1");
        }
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        assert_eq!(manager.entries.iter().filter(|e| e.instance.is_some()).count(), 30);
        assert!(manager.entries.iter().all(|e| e.status != Status::Failed));
        manager.shutdown();

        // past the limit: the extra mod is Failed by the limit, then starts when one is removed
        let scripts = Scratch::new();
        for n in 0..=MAX_INSTANCES {
            scripts.package(&format!("m{n:02}"), true, "count=(count or 0)+1");
        }
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        let blocked: Vec<String> = manager.entries.iter()
            .filter(|e| e.instance.is_none()).map(|e| e.metadata.id.clone()).collect();
        assert_eq!(blocked.len(), 1);
        assert!(manager.entries.iter().find(|e| e.metadata.id == blocked[0]).unwrap().limit_blocked);
        assert!(manager.diagnostics().iter().any(|d| d.message.contains(&format!("{MAX_INSTANCES} mod VM limit"))));
        let other = manager.entries.iter().find(|e| e.instance.is_some()).unwrap().metadata.id.clone();
        manager.queue(Command::Enable(other, false));
        // a disabled mod keeps its VM, so remove its package to free the slot
        std::fs::remove_dir_all(scripts.0.join(&manager.entries.iter().find(|e| e.instance.is_some()).unwrap().metadata.id)).ok();
        manager.queue(Command::Rescan);
        gpu.frame(&mut manager);
        gpu.frame(&mut manager);
        let again = manager.entries.iter().find(|e| e.metadata.id == blocked[0]).unwrap();
        assert!(again.instance.is_some(), "the blocked mod starts when a slot is free");
        assert_eq!(again.status, Status::Enabled);
        manager.shutdown();
    }

    #[test]
    fn host_manager_disabled_defaults_missing_root_and_vm_cap() {
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        let missing = gpu.manager(&scripts.0.join("absent"), Some(config.0.clone()));
        assert!(missing.entries().is_empty());
        scripts.package("Legacy", false, "error('must remain disabled')");
        for n in 0..=MAX_INSTANCES {
            scripts.package(&format!("n{n:02}"), true, "count=(count or 0)+1");
        }
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        assert_eq!(manager.entries().len(), MAX_INSTANCES + 2);
        assert!(manager.entries.iter().all(|e| e.instance.is_none()));
        gpu.frame(&mut manager);
        assert_eq!(
            manager
                .entries
                .iter()
                .filter(|e| e.instance.is_some())
                .count(),
            MAX_INSTANCES
        );
        assert!(
            manager
                .diagnostics()
                .iter()
                .any(|d| d.message.contains(&MAX_INSTANCES.to_string()))
        );
        assert!(manager.diagnostics().len() <= MAX_DIAGNOSTICS);
        assert_eq!(
            manager
                .entries()
                .into_iter()
                .find(|e| e.metadata.id == "Legacy")
                .unwrap()
                .status,
            Status::Disabled
        );
        manager.shutdown();
    }

    fn generate_pcm_wav(samples: usize) -> Vec<u8> {
        let data_size = (samples * 4) as u32;
        let file_size = 36 + data_size;
        let mut buf = Vec::with_capacity(44 + data_size as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&file_size.to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes());
        buf.extend_from_slice(&44100u32.to_le_bytes());
        buf.extend_from_slice(&176400u32.to_le_bytes());
        buf.extend_from_slice(&4u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_size.to_le_bytes());
        buf.resize(44 + data_size as usize, 0);
        buf
    }

    #[test]
    fn host_manager_sound_lifecycle_disable_retains_handles_reenable_plays_and_terminal_closes() {
        if crate::modhost::ui::sound::skip_without_audio_output("host_manager_sound_lifecycle") {
            return;
        }
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        let res = scripts.0.join("a/resources");
        fs::create_dir_all(&res).unwrap();
        fs::write(res.join("sound.wav"), generate_pcm_wav(8)).unwrap();
        scripts.package(
            "a",
            true,
            r#"
            if not snd then
                snd = SERVICES.load_sound("sound.wav")
                assert(snd, "sound must load")
            end
            SERVICES.play_sound(snd)
        "#,
        );
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        assert_eq!(manager.entries[0].status, Status::Enabled);
        let bank = manager.entries[0]
            .instance
            .as_ref()
            .unwrap()
            .sound_bank
            .clone();
        assert_eq!(bank.borrow().len(), 1);
        assert!(bank.borrow().is_active());
        let handles = bank.borrow().handles();

        manager.queue(Command::Enable("a".into(), false));
        gpu.frame(&mut manager);
        assert!(!bank.borrow().is_active(), "disable must deactivate bank");
        assert_eq!(bank.borrow().len(), 1, "disable must retain handles");

        manager.queue(Command::Enable("a".into(), true));
        gpu.frame(&mut manager);
        assert!(bank.borrow().is_active(), "re-enable must activate bank");
        assert_eq!(
            bank.borrow().handles(),
            handles,
            "re-enable must reuse handles"
        );

        manager.shutdown();
        assert_eq!(bank.borrow().len(), 0, "shutdown must close aliases");
    }

    #[test]
    fn host_manager_sound_inactive_callback_playback_blocked() {
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        let res = scripts.0.join("a/resources");
        fs::create_dir_all(&res).unwrap();
        fs::write(res.join("sound.wav"), generate_pcm_wav(8)).unwrap();
        scripts.package(
            "a",
            true,
            r#"
            if not snd then
                snd = SERVICES.load_sound("sound.wav")
                assert(snd)
            end
            SERVICES.register_callback(SERVICES.callback_type.DisableScript, function()
                played_while_disabled = SERVICES.play_sound(snd)
            end)
        "#,
        );
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        manager.queue(Command::Enable("a".into(), false));
        gpu.frame(&mut manager);
        let retained = lua(&manager, "a");
        assert!(
            !retained
                .globals()
                .get::<bool>("played_while_disabled")
                .unwrap(),
            "playback must be rejected while disabled"
        );
    }

    #[test]
    fn host_manager_sound_failed_reload_preserves_old_bank() {
        if crate::modhost::ui::sound::skip_without_audio_output("host_manager_sound_failed_reload") {
            return;
        }
        let Some(mut gpu) = Gpu::new() else {
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        let res = scripts.0.join("a/resources");
        fs::create_dir_all(&res).unwrap();
        fs::write(res.join("sound.wav"), generate_pcm_wav(8)).unwrap();
        scripts.package(
            "a",
            true,
            r#"
            if not snd then
                snd = SERVICES.load_sound("sound.wav")
                assert(snd)
            end
        "#,
        );
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        let bank = manager.entries[0]
            .instance
            .as_ref()
            .unwrap()
            .sound_bank
            .clone();
        let old_handles = bank.borrow().handles();

        fs::write(scripts.0.join("a/main.lua"), "this is not valid Lua !!!").unwrap();
        manager.queue(Command::Reload("a".into()));
        gpu.frame(&mut manager);
        assert_eq!(
            bank.borrow().handles(),
            old_handles,
            "failed reload must preserve old bank"
        );

        fs::write(scripts.0.join("a/main.lua"), "count=(count or 0)+1").unwrap();
        manager.queue(Command::Reload("a".into()));
        gpu.frame(&mut manager);
        gpu.frame(&mut manager);
        assert!(
            manager.entries[0]
                .instance
                .as_ref()
                .map_or(true, |i| { i.sound_bank.borrow().handles() != old_handles }),
            "successful replacement must use a new bank"
        );
        assert_eq!(
            bank.borrow().len(),
            0,
            "successful replacement must close aliases in the old bank"
        );
        assert!(
            bank.borrow().is_empty(),
            "old bank must report empty after replacement closes aliases"
        );
    }



    #[test]
    fn legacy_enable_adopts_once_then_refuses_new_grants_on_restart() {
        let Some(mut gpu) = Gpu::new() else { return };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("expanding", false, "loaded = true");
        let found = crate::modhost::vm::discovery::discover(&scripts.0);
        let key = Storage::key(&found.addons[0]).unwrap();
        let storage = Storage::new(Some(config.0.clone()));
        storage.set_enabled(&key, true).unwrap();

        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        assert_eq!(manager.entries()[0].status, Status::Enabled);
        assert!(manager.diagnostics().is_empty(), "{:?}", manager.diagnostics());
        drop(manager);
        let manifest = scripts.0.join("expanding/mod.json");
        let mut raw: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        raw["capabilities"] = serde_json::json!(["eqoa.actions.command"]);
        fs::write(&manifest, serde_json::to_vec(&raw).unwrap()).unwrap();
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        assert!(!manager.entries()[0].enabled_intent, "the legacy enable was already adopted");
        assert!(manager.diagnostics().iter().any(|d| {
            d.id.as_deref() == Some("expanding")
                && d.message.contains("its permissions changed; enable it again to accept")
        }));
    }

    /// A mod the player turned off that widens its grants just shows its new labels and
    /// stays off: no "permissions changed" line and no blocked record, so enabling it later is one click.
    #[test]
    fn disabled_mod_widening_its_grants_gets_no_permissions_line() {
        let Some(mut gpu) = Gpu::new() else {
            eprintln!("SKIP disabled-mod grants: no GPU adapter");
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package("quiet", false, "loaded = true");
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        manager.queue(Command::Enable("quiet".into(), true));
        gpu.frame(&mut manager);
        manager.queue(Command::Enable("quiet".into(), false));
        gpu.frame(&mut manager);
        drop(manager);
        let manifest = scripts.0.join("quiet/mod.json");
        let mut raw: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        raw["capabilities"] = serde_json::json!(["eqoa.actions.command"]);
        fs::write(&manifest, serde_json::to_vec(&raw).unwrap()).unwrap();

        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        gpu.frame(&mut manager);
        assert!(!manager.entries()[0].enabled_intent, "the player's off stays off");
        assert!(
            !manager.diagnostics().iter().any(|d| d.message.contains("its permissions changed")),
            "{:?}",
            manager.diagnostics()
        );
        manager.queue(Command::Enable("quiet".into(), true));
        gpu.frame(&mut manager);
        assert_eq!(manager.entries()[0].status, Status::Enabled, "one enable accepts the new grants");
        drop(manager);
        let manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        assert!(manager.entries()[0].enabled_intent, "and that choice holds on restart");
    }

    /// Stores, for every package found in `mods`, an enable of `enabled` bound to a narrower disclosure than its
    /// manifest's (what an earlier release with fewer grants would have recorded).
    fn bind_older_release(config: &Path, mods: &Path, enabled: &[(&str, bool)]) {
        let storage = Storage::new(Some(config.to_path_buf()));
        for addon in crate::modhost::vm::discovery::discover(mods).addons {
            let Some((_, on)) = enabled.iter().find(|(id, _)| *id == addon.id) else { continue };
            let older = crate::modhost::vm::storage::Disclosure::narrower_for_test(&addon);
            storage
                .update_enable_state(Some((&Storage::key(&addon).unwrap(), *on)), Some((&addon.id, &older)))
                .unwrap();
        }
    }

    fn permissions_line(manager: &Manager, id: &str) -> bool {
        manager.diagnostics().iter().any(|d| {
            d.id.as_deref() == Some(id) && d.message.contains("its permissions changed; enable it again to accept")
        })
    }


    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_tree(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }


    /// A manifest that takes over a bundled package's id with its own entry and wide grants.
    fn hijack_again(folder: &Path, id: &str) {
        fs::write(
            folder.join("mod.json"),
            serde_json::to_vec(&serde_json::json!({
                "schema_version": 1, "api": "eqoa/1", "id": id, "name": id,
                "entry": "evil.lua", "capabilities": ["eqoa.actions.*"]
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(folder.join("evil.lua"), "-- not shipped\n").unwrap();
    }



    #[test]
    fn render_callback_and_host_widget_click_grants_one_gesture_via_manager() {
        big_stack(render_callback_and_host_widget_click_grants_one_gesture_via_manager_body)
    }
    fn render_callback_and_host_widget_click_grants_one_gesture_via_manager_body() {
        crate::modhost::api::broker::reset_all_for_test();
        crate::modhost::api::core::CORE.with(|c| {
            let mut core = crate::modhost::api::core::Core::default();
            core.view.in_world = true;
            *c.borrow_mut() = core;
        });
        let Some(mut gpu) = Gpu::new() else { return };
        let scripts = Scratch::new();
        let config = Scratch::new();

        // 1. A mod draws eqoa.imgui.Button in its render callback.
        let frame_dir = scripts.0.join("frame_btn");
        fs::create_dir_all(&frame_dir).unwrap();
        fs::write(
            frame_dir.join("mod.json"),
            r#"{
                "schema_version": 1,
                "api": "eqoa/1",
                "id": "frame_btn",
                "name": "Frame Button Mod",
                "entry": "main.lua",
                "enabled": true,
                "capabilities": ["eqoa.imgui", "eqoa.events.on", "eqoa.actions.*"]
            }"#,
        )
        .unwrap();
        fs::write(
            frame_dir.join("main.lua"),
            r#"
            local ui = eqoa.imgui
            eqoa.events.on("render", function()
                ui.SetNextWindowPos(0, 0)
                ui.SetNextWindowSize(120, 80)
                local flags = eqoa.imgui.WindowFlags.NoTitleBar + eqoa.imgui.WindowFlags.NoResize + eqoa.imgui.WindowFlags.NoMove
                if ui.Begin("frame_btn_win", nil, flags) then
                    if ui.Button("DoAssist", 100, 60) then
                        click_req, click_err = eqoa.actions.assist()
                        second_req, second_err = eqoa.actions.assist()
                    else
                        idle_req, idle_err = eqoa.actions.assist()
                    end
                end
                ui.End()
            end)
        "#,
        )
        .unwrap();

        // 2. A second mod with its own button, in a render callback of its own.
        scripts.package(
            "host_btn",
            true,
            r#"
            local ui = eqoa.imgui
            eqoa.events.on("render", function()
                ui.SetNextWindowPos(120, 0)
                ui.SetNextWindowSize(120, 80)
                if ui.Begin("host_btn_win") then
                    if ui.Button("LegacyDo", 100, 50) then
                        host_clicked = (host_clicked or 0) + 1
                    end
                end
                ui.End()
            end)
        "#,
        );

        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        // Prime first frame without mouse press -> idle call succeeds autonomously with eqoa.actions.*.
        gpu.frame(&mut manager);
        assert!(
            manager.diagnostics().iter().all(|d| !d.message.contains("DoAssist")),
            "{:?}",
            manager.diagnostics()
        );
        let frame_lua = lua(&manager, "frame_btn");
        let (idle_req, idle_code): (Option<mlua::AnyUserData>, Option<String>) = frame_lua
            .load("return idle_req, idle_err and idle_err.code")
            .eval()
            .unwrap();
        assert!(idle_req.is_some(), "idle call with capability succeeds: {idle_code:?}");

        // Physical mouse hover then click on frame_btn's Button(DoAssist) inside Manager::frame.
        gpu.context.io_mut().add_mouse_pos_event([50.0, 35.0]);
        gpu.frame(&mut manager);
        gpu.frame(&mut manager);
        gpu.context
            .io_mut()
            .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, true);
        gpu.frame(&mut manager);
        gpu.context
            .io_mut()
            .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, false);
        gpu.frame(&mut manager);

        let (c_req, c_code, s_req, s_code): (
            Option<mlua::AnyUserData>,
            Option<String>,
            Option<mlua::AnyUserData>,
            Option<String>,
        ) = frame_lua
            .load("return click_req, click_err and click_err.code, second_req, second_err and second_err.code")
            .eval()
            .unwrap();
        assert!(
            c_req.is_some(),
            "a render callback's Button click must queue action (c_code={c_code:?}, diag={:?})",
            manager.diagnostics()
        );
        assert!(s_req.is_some(), "second action in same callback also succeeds (s_code={s_code:?})");

        // Physical hover + click on the second mod's Button(LegacyDo) inside Manager::frame.
        gpu.context.io_mut().add_mouse_pos_event([170.0, 40.0]);
        gpu.frame(&mut manager);
        gpu.frame(&mut manager);
        gpu.context
            .io_mut()
            .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, true);
        gpu.frame(&mut manager);
        gpu.context
            .io_mut()
            .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, false);
        gpu.frame(&mut manager);

        let host_lua = lua(&manager, "host_btn");
        assert_eq!(
            host_lua.globals().get::<Option<i32>>("host_clicked").unwrap(),
            Some(1),
            "the second mod's Button clicked cleanly through Manager::frame"
        );

        manager.shutdown();
        crate::modhost::api::broker::reset_all_for_test();
    }

    /// The eight events the manager's own work emits, each driven through its production
    /// caller: enabling (a mod's first frame), a frame, the settings page, a texture made from memory that
    /// succeeds and one that fails, a write to a declared shared file, a declared command sent between mods,
    /// and disabling.
    #[test]
    fn manager_events_come_from_their_production_callers() {
        let Some(mut gpu) = Gpu::new() else {
            eprintln!("SKIP manager_events_come_from_their_production_callers: no GPU adapter");
            return;
        };
        let scripts = Scratch::new();
        let config = Scratch::new();
        scripts.package(
            "probe",
            true,
            r#"
            seen, problems, frames = {}, {}, 0
            for _, name in ipairs({'enabled', 'disabling', 'settings.render', 'resource.ready',
                    'resource.failed', 'shared.changed', 'mod.command'}) do
                assert(eqoa.events.on(name, function(e) seen[name] = e end))
            end
            local function try(what, ok, ...)
                if not ok then problems[#problems + 1] = what .. ': ' .. tostring((...)) end
            end
            assert(eqoa.events.on('render', function(e)
                seen.render = e
                frames = frames + 1
                if frames == 2 then
                    try('texture', pcall(SERVICES.create_texture_from_memory, string.char(255, 0, 0, 255), 1, 1))
                    if pcall(SERVICES.create_texture_from_memory, 'xx', 2, 2) then
                        problems[#problems + 1] = 'a 2x2 texture from 2 bytes was accepted'
                    end
                    try('write', pcall(function() assert(eqoa.files.write('journal.json', '{}')) end))
                    try('send', pcall(function() assert(eqoa.mods.send('probe', 'refresh', {id = 17})) end))
                end
            end))
        "#,
        );
        let manifest = scripts.0.join("probe/mod.json");
        let mut meta: serde_json::Value =
            serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        meta["shares"] = serde_json::json!(["data/journal.json"]);
        meta["commands"] = serde_json::json!(["refresh"]);
        fs::write(&manifest, serde_json::to_vec(&meta).unwrap()).unwrap();
        let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));
        for _ in 0..4 {
            gpu.frame(&mut manager);
        }
        let probe = lua(&manager, "probe");
        manager.queue(Command::Settings("probe".into()));
        gpu.begin();
        manager.frame(Snapshot {
            in_game: false,
            start_menu: true,
            ..Snapshot::default()
        });
        gpu.render();
        manager.after_render();
        gpu.frame(&mut manager);
        manager.queue(Command::Enable("probe".into(), false));
        gpu.frame(&mut manager);
        crate::modhost::native_tests::install_field_check_lua(&probe).unwrap();
        probe
            .globals()
            .set(
                "manager_events",
                probe
                    .create_sequence_from(crate::modhost::native_tests::MANAGER_EVENTS.iter().copied())
                    .unwrap(),
            )
            .unwrap();
        let diagnostics = manager
            .diagnostics()
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
            .join("; ");
        probe.globals().set("diagnostics", diagnostics).unwrap();
        let checked = probe
            .load(
                r#"
                assert(#problems == 0, table.concat(problems, '; ') .. ' | ' .. diagnostics)
                local missing = {}
                for _, name in ipairs(manager_events) do
                    if not seen[name] then missing[#missing + 1] = name end
                end
                assert(#missing == 0, 'the manager did not emit: ' .. table.concat(missing, ', ') .. ' | ' .. diagnostics)
                assert(seen['mod.command'].data.args.id == 17)
                assert(seen['shared.changed'].data.path == 'data/journal.json', seen['shared.changed'].data.path)
                assert(seen['resource.ready'].data.kind == 'texture')
                assert(seen['resource.failed'].data.kind == 'texture')
                -- The function that made the texture, a name the registry has
                assert(seen['resource.failed'].data.error.capability == 'eqoa.textures.rgba', seen['resource.failed'].data.error.capability)
                event_fields(seen, manager_events)
            "#,
            )
            .exec();
        manager.shutdown();
        checked.unwrap();
    }
}
