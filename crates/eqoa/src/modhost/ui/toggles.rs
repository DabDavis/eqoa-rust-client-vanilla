//! Mod option toggles for the build's HUD options and `eqoa.options.toggle`.
use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub(crate) use crate::modhost::ui::option_buttons::{activate_button, is_button};

pub const MOD_OPTION_BASE: i32 = 2000;

#[derive(Clone, Debug)]
pub struct ModToggle {
    pub item_id: i32,
    pub addon_id: String,
    pub id: String,
    pub label: String,
    pub default_value: bool,
    pub current_value: bool,
    pub enabled: bool,
    pub explicit_in_memory: bool,
}

fn default_toggles() -> Vec<ModToggle> {
    crate::modhost::build_slots::toggles()
        .iter()
        .map(|&(addon_id, id, label, item_id, default_value)| ModToggle {
            item_id,
            addon_id: addon_id.to_string(),
            id: id.to_string(),
            label: label.to_string(),
            default_value,
            current_value: default_value,
            enabled: true,
            explicit_in_memory: false,
        })
        .collect()
}

thread_local! {
    static TOGGLES: RefCell<Vec<ModToggle>> = RefCell::new(default_toggles());
    static DISABLED_ADDONS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static DIAGNOSTICS: RefCell<HashMap<String, crate::modhost::api::DiagnosticSink>> = RefCell::new(HashMap::new());
    static STORAGE_ROOT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub fn set_storage_root(root: Option<PathBuf>) {
    STORAGE_ROOT.with(|r| *r.borrow_mut() = root);
}

thread_local! {
    /// The manager's background writer of the mods' settings (weak: the manager owns it, and its drop writes what
    /// still waits).
    static SETTINGS_WRITES: RefCell<std::sync::Weak<crate::modhost::vm::write_queue::WriteQueue>> = RefCell::new(std::sync::Weak::new());
}

pub(in crate::modhost) fn set_settings_writes(queue: &std::sync::Arc<crate::modhost::vm::write_queue::WriteQueue>) {
    SETTINGS_WRITES.with(|w| *w.borrow_mut() = std::sync::Arc::downgrade(queue));
}

/// Waits for the mods' queued settings writes to reach the disk. `persist_toggle` reads a mod's file and writes it
/// whole: a save of that mod still queued would otherwise be read around (its keys lost from the file) or land
/// after the toggle and put the older file back. Blocks for as long as the queued writes take (each an atomic
/// replace with a sync: well over a second on a slow disk, normally milliseconds); nothing waits when none is queued.
fn finish_queued_settings_writes() {
    if let Some(q) = SETTINGS_WRITES.with(|w| w.borrow().upgrade()) {
        q.flush();
    }
}

pub fn reset_in_memory() {
    crate::modhost::ui::option_buttons::reset();
    TOGGLES.with(|t| *t.borrow_mut() = default_toggles());
    DISABLED_ADDONS.with(|d| d.borrow_mut().clear());
    DIAGNOSTICS.with(|d| d.borrow_mut().clear());
}

pub(crate) fn attach_diagnostics(addon_id: &str, sink: crate::modhost::api::DiagnosticSink) {
    DIAGNOSTICS.with(|d| {
        d.borrow_mut().insert(addon_id.to_string(), sink);
    });
}

fn save_error(addon_id: &str, id: &str, message: &str) {
    DIAGNOSTICS.with(|d| {
        if let Some(sink) = d.borrow().get(addon_id) {
            sink.record(
                "eqoa.options.set",
                "io_error",
                &format!("could not save {id}: {message}"),
            );
        }
    });
}

/// Whether an addon is active, independently of its saved switches.
pub fn is_addon_enabled(addon_id: &str) -> bool {
    DISABLED_ADDONS.with(|d| !d.borrow().contains(addon_id))
}

/// The switch requests behavior only while its owning addon is enabled.
pub fn effective_toggle(addon_id: &str, id: &str) -> bool {
    // Registration/migration loads persisted values before gameplay. Network and
    // frame consumers read only the cached value: no filesystem work in the loop.
    is_addon_enabled(addon_id)
        && TOGGLES.with(|toggles| {
            toggles
                .borrow()
                .iter()
                .find(|o| o.addon_id == addon_id && o.id == id)
                .is_some_and(|o| o.enabled && o.current_value)
        })
}

fn bundled_info(addon_id: &str, id: &str) -> Option<(i32, &'static str, bool)> {
    crate::modhost::build_slots::toggles()
        .iter()
        .find(|(a, i, _, _, _)| *a == addon_id && *i == id)
        .map(|(_, _, label, item, def)| (*item, *label, *def))
}

pub(crate) fn load_persisted_json(addon_id: &str) -> Option<Json> {
    let v2_key = crate::modhost::vm::storage::Storage::key_for_addon_id(addon_id);
    let rel_path = format!("addons/{v2_key}.json");
    if let Some(bytes) = crate::settings::read_config(&rel_path) {
        if let Ok(json) = serde_json::from_slice::<Json>(&bytes) {
            return Some(json);
        }
    }
    let root = STORAGE_ROOT.with(|r| r.borrow().clone()).or_else(|| {
        #[cfg(not(test))]
        {
            std::env::var_os("EQOA_CONFIG")
                .map(PathBuf::from)
                .or_else(crate::settings::config_dir)
        }
        #[cfg(test)]
        {
            None
        }
    });
    if let Some(root) = root {
        let path = root.join("addons").join(format!("{v2_key}.json"));
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(json) = serde_json::from_slice::<Json>(&bytes) {
                return Some(json);
            }
        }
    }
    None
}

pub fn load_persisted_toggle(addon_id: &str, id: &str) -> Option<bool> {
    let json = load_persisted_json(addon_id)?;
    let entries = json.get("table")?.as_array()?;
    for entry in entries {
        let pair = entry.as_array()?;
        if pair.len() == 2 && pair[0].as_str() == Some(id) {
            return pair[1].as_bool();
        }
    }
    None
}

/// Counts writes of a mod's `addons/<key>.json` by `persist_toggle`, so the manager knows a legacy-storage mod's
/// `eqoa.settings.load()` data is out of date (it caches what it read until something says the file changed).
static PERSIST_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(in crate::modhost) fn persist_generation() -> u64 {
    PERSIST_GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

fn persist_toggle(addon_id: &str, id: &str, value: bool) -> Result<(), String> {
    finish_queued_settings_writes();
    let v2_key = crate::modhost::vm::storage::Storage::key_for_addon_id(addon_id);
    let rel_path = format!("addons/{v2_key}.json");
    let mut entries: Vec<Json> = load_persisted_json(addon_id)
        .and_then(|j| j.get("table").and_then(Json::as_array).cloned())
        .unwrap_or_default();

    let mut found = false;
    for entry in &mut entries {
        if let Some(pair) = entry.as_array_mut() {
            if pair.len() == 2 && pair[0].as_str() == Some(id) {
                pair[1] = Json::Bool(value);
                found = true;
                break;
            }
        }
    }
    if !found {
        entries.push(json!([id, value]));
    }

    let new_json = json!({ "table": entries });
    let bytes = serde_json::to_vec(&new_json).map_err(|e| e.to_string())?;

    if let Some(root) = STORAGE_ROOT.with(|r| r.borrow().clone()) {
        crate::modhost::vm::storage::Storage::new(Some(root)).save_encoded_deferred_sync(&v2_key, &new_json, Some(addon_id))?;
    }
    #[cfg(test)]
    {
        crate::settings::write_config(&rel_path, &bytes)?;
    }
    #[cfg(not(test))]
    {
        let _ = (&rel_path, &bytes);
        if STORAGE_ROOT.with(|r| r.borrow().is_none()) {
            let dir = std::env::var_os("EQOA_CONFIG")
                .map(PathBuf::from)
                .or_else(crate::settings::config_dir)
                .ok_or_else(|| "configuration directory is unavailable".to_string())?;
            crate::modhost::vm::storage::Storage::new(Some(dir)).save_encoded_deferred_sync(&v2_key, &new_json, Some(addon_id))?;
        }
    }
    PERSIST_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

pub fn set_addon_enabled(addon_id: &str, enabled: bool) {
    DISABLED_ADDONS.with(|d| {
        let mut d = d.borrow_mut();
        if enabled {
            d.remove(addon_id);
        } else {
            d.insert(addon_id.to_string());
        }
    });
    TOGGLES.with(|t| {
        for o in t.borrow_mut().iter_mut() {
            if o.addon_id == addon_id {
                o.enabled = enabled;
            }
        }
    });
}

pub fn register_toggle(addon_id: &str, id: &str, label: &str, default_value: bool) -> (bool, i32) {
    let enabled = DISABLED_ADDONS.with(|d| !d.borrow().contains(addon_id));
    TOGGLES.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(pos) = t.iter().position(|o| o.addon_id == addon_id && o.id == id) {
            let item_id = t[pos].item_id;
            t[pos].label = label.to_string();
            t[pos].default_value = default_value;
            t[pos].enabled = enabled;
            if !t[pos].explicit_in_memory {
                if let Some(p) = load_persisted_toggle(addon_id, id) {
                    t[pos].current_value = p;
                } else {
                    t[pos].current_value = default_value;
                }
                t[pos].explicit_in_memory = true;
            }
            (t[pos].current_value, item_id)
        } else {
            let persisted = load_persisted_toggle(addon_id, id);
            let next_id = t
                .iter()
                .map(|o| o.item_id)
                .max()
                .unwrap_or(MOD_OPTION_BASE + crate::modhost::build_slots::toggles().len() as i32)
                + 1;
            let item_id = bundled_info(addon_id, id)
                .map(|(item, _, _)| item)
                .unwrap_or(next_id);
            let current_value = persisted.unwrap_or(default_value);
            t.push(ModToggle {
                item_id,
                addon_id: addon_id.to_string(),
                id: id.to_string(),
                label: label.to_string(),
                default_value,
                current_value,
                enabled,
                explicit_in_memory: true,
            });
            (current_value, item_id)
        }
    })
}

pub fn unregister_addon_toggles(addon_id: &str) {
    set_addon_enabled(addon_id, false);
}

pub fn get_toggle(addon_id: &str, id: &str) -> Option<bool> {
    TOGGLES.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(o) = t.iter_mut().find(|o| o.addon_id == addon_id && o.id == id) {
            if !o.explicit_in_memory {
                if let Some(p) = load_persisted_toggle(addon_id, id) {
                    o.current_value = p;
                }
                o.explicit_in_memory = true;
            }
            return Some(o.current_value);
        }
        let persisted = load_persisted_toggle(addon_id, id);
        if let Some((item_id, label, def)) = bundled_info(addon_id, id) {
            let val = persisted.unwrap_or(def);
            let enabled = DISABLED_ADDONS.with(|d| !d.borrow().contains(addon_id));
            t.push(ModToggle {
                item_id,
                addon_id: addon_id.to_string(),
                id: id.to_string(),
                label: label.to_string(),
                default_value: def,
                current_value: val,
                enabled,
                explicit_in_memory: true,
            });
            return Some(val);
        }
        if let Some(persisted) = persisted {
            return Some(persisted);
        }
        None
    })
}

pub fn set_toggle_persisted(addon_id: &str, id: &str, value: bool) -> Result<(), String> {
    persist_toggle(addon_id, id, value)?;
    let enabled = DISABLED_ADDONS.with(|d| !d.borrow().contains(addon_id));
    TOGGLES.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(o) = t.iter_mut().find(|o| o.addon_id == addon_id && o.id == id) {
            o.current_value = value;
            o.explicit_in_memory = true;
        } else {
            let next_id = t
                .iter()
                .map(|o| o.item_id)
                .max()
                .unwrap_or(MOD_OPTION_BASE + crate::modhost::build_slots::toggles().len() as i32)
                + 1;
            let (item_id, label, def) = bundled_info(addon_id, id)
                .map(|(i, l, d)| (i, l.to_string(), d))
                .unwrap_or_else(|| (next_id, id.to_string(), false));
            t.push(ModToggle {
                item_id,
                addon_id: addon_id.to_string(),
                id: id.to_string(),
                label,
                default_value: def,
                current_value: value,
                enabled,
                explicit_in_memory: true,
            });
        }
    });
    Ok(())
}

pub fn set_toggle(addon_id: &str, id: &str, value: bool) -> bool {
    match set_toggle_persisted(addon_id, id, value) {
        Ok(()) => true,
        Err(message) => {
            save_error(addon_id, id, &message);
            false
        }
    }
}

pub fn toggle_by_item(item_id: i32) -> bool {
    let owner = TOGGLES.with(|t| {
        t.borrow()
            .iter()
            .find(|o| o.item_id == item_id && o.enabled)
            .map(|o| (o.addon_id.clone(), o.id.clone()))
    });
    let Some((addon_id, id)) = owner else {
        return false;
    };
    let current = get_toggle(&addon_id, &id).unwrap_or(false);
    set_toggle(&addon_id, &id, !current)
}

pub fn value_by_item(item_id: i32) -> Option<bool> {
    TOGGLES.with(|t| {
        let mut t = t.borrow_mut();
        let o = t.iter_mut().find(|o| o.item_id == item_id && o.enabled)?;
        if !o.explicit_in_memory {
            if let Some(p) = load_persisted_toggle(&o.addon_id, &o.id) {
                o.current_value = p;
                o.explicit_in_memory = true;
            }
        }
        Some(o.current_value)
    })
}

pub fn active_mod_items() -> Vec<(i32, String)> {
    let mut rows = TOGGLES.with(|t| {
        t.borrow()
            .iter()
            .filter(|o| o.enabled)
            .map(|o| (o.item_id, o.label.clone()))
            .collect::<Vec<_>>()
    });
    rows.extend(crate::modhost::ui::option_buttons::items());
    rows
}

/// Every option row `addon_id` has registered (its fixed bundled rows and the ones `eqoa.options.toggle` made), on or off:
/// for the tests that must find a mod's own rows rather than assume their numbers.
#[cfg(test)]
pub(crate) fn item_ids_of(addon_id: &str) -> Vec<i32> {
    TOGGLES.with(|t| t.borrow().iter().filter(|o| o.addon_id == addon_id).map(|o| o.item_id).collect())
}

pub fn active_mod_item_ids() -> Vec<i32> {
    active_mod_items().into_iter().map(|(id,_)|id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modhost::build_slots::{NEUTRAL, Scoped};

    /// A host's rows of the options page are what its slots list: none by default, the build's otherwise, in the
    /// order and with the ids and defaults given.
    #[test]
    fn a_host_has_the_option_rows_its_slots_list_and_none_by_default() {
        use crate::modhost::build_slots::Slots;
        {
            let _empty = Scoped::new(NEUTRAL);
            assert!(default_toggles().is_empty(), "no slot, no rows");
            assert_eq!(bundled_info("demo_mod", "shown"), None);
        }
        let _listed = Scoped::new(Slots {
            toggles: &[("demo_mod", "shown", "Shown", 2001, true), ("demo_mod", "loud", "Loud", 2002, false)],
            ..NEUTRAL
        });
        let rows = default_toggles();
        assert_eq!(rows.iter().map(|r| (r.item_id, r.current_value)).collect::<Vec<_>>(), [(2001, true), (2002, false)]);
        assert_eq!(bundled_info("demo_mod", "loud"), Some((2002, "Loud", false)));
    }
}
