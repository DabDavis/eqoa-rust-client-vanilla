//! Bounded plain-data profiles and versioned enabled state for native addons.
//!
//! Contract: caller config/addons; schema-1 enabled registry; bounded plain JSON
//! profiles via profile::{encode,decode}. Identity uses SHA-256 over a folder-independent
//! domain (v2) hashing length-delimited relative entry/package paths (relative to mods root)
//! and opaque ID.
//! Raw IDs never become filenames.
//! Reads use take(1 MiB + 1). Replacement uses create_new same-directory temps,
//! flush/sync then rename, never deleting the destination first. A failed rename
//! preserves the old target and removes only this write's temporary file.

use crate::modhost::vm::discovery::DiscoveredAddon;
use mlua::{Lua, Value};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_JSON_BYTES: usize = 1024 * 1024;

/// The authority the player saw when enabling a package.
#[derive(Clone, Debug)]
pub(in crate::modhost) struct Disclosure {
    native: bool,
    capabilities: Vec<String>,
    replaces: Vec<String>,
    permissions: Vec<String>,
    pub(in crate::modhost) blocked: bool,
    /// The package's enabled-flag key in `state.json`, so staleness is judged per package (fix
    /// item 2); none in records an earlier build of this branch wrote.
    key: Option<String>,
}

impl Disclosure {
    pub(in crate::modhost) fn for_addon(addon: &DiscoveredAddon) -> Self {
        let native = addon.api.is_some();
        let capabilities = if native {
            addon.declared_capabilities().unwrap_or(&[]).to_vec()
        } else {
            crate::modhost::api::LEGACY_IMPORT_ACTIONS.map(str::to_owned).to_vec()
        };
        let can_takeover = crate::modhost::api::capability_grants(&capabilities, "eqoa.windows.takeover");
        let replaces = addon.extensions.replaces.iter()
            .filter(|kind| can_takeover || crate::modhost::ui::hud_claims::is_hud_disclosure(kind))
            .cloned().collect();
        Self {
            native,
            capabilities,
            replaces,
            permissions: addon.extensions.permissions.clone(),
            blocked: false,
            key: Storage::key(addon).ok(),
        }
    }

    /// What an earlier release with no grants would have recorded for `addon`, for the update tests.
    #[cfg(test)]
    pub(in crate::modhost) fn narrower_for_test(addon: &DiscoveredAddon) -> Self {
        Self { capabilities: Vec::new(), replaces: Vec::new(), permissions: Vec::new(), ..Self::for_addon(addon) }
    }

    pub(in crate::modhost) fn allows(&self, new: &Self) -> bool {
        !self.blocked
            && self.native == new.native
            && new.capabilities.iter().all(|cap| crate::modhost::api::capability_grants(&self.capabilities, cap))
            && new.replaces.iter().all(|kind| self.replaces.contains(kind))
            && new.permissions.iter().all(|permission| self.permissions.contains(permission))
    }

    fn to_json(&self) -> Json {
        let mut value = json!({
            "native": self.native,
            "capabilities": self.capabilities,
            "replaces": self.replaces,
            "permissions": self.permissions,
            "blocked": self.blocked,
        });
        if let Some(key) = &self.key {
            value["key"] = json!(key);
        }
        value
    }

    fn from_json(value: &Json) -> Option<Self> {
        let strings = |key: &str| -> Option<Vec<String>> {
            value[key].as_array()?.iter().map(|value| value.as_str().map(str::to_owned)).collect()
        };
        Some(Self {
            native: value["native"].as_bool()?,
            capabilities: strings("capabilities")?,
            replaces: strings("replaces")?,
            permissions: strings("permissions")?,
            blocked: value["blocked"].as_bool()?,
            key: value["key"].as_str().map(str::to_owned),
        })
    }
}

#[derive(Default)]
struct Registry {
    enabled: serde_json::Map<String, Json>,
    disclosures: BTreeMap<String, Disclosure>,
}

#[derive(Clone)]
pub(crate) struct Storage {
    root: Option<PathBuf>,
}

impl Storage {
    pub fn new(config: Option<PathBuf>) -> Self {
        Self {
            root: config.map(|root| root.join("addons")),
        }
    }

    /// Computes the folder-independent v2 storage key for an addon.
    pub fn key(addon: &DiscoveredAddon) -> Result<String, String> {
        let mods_root = addon.mods_root();
        identity_relative(&addon.entry, &addon.package_root, &mods_root, &addon.id)
    }

    /// Computes the folder-independent v2 storage key for a standard `<id>/main.lua` addon.
    pub(crate) fn key_for_addon_id(id: &str) -> String {
        let entry = format!("{id}/main.lua");
        digest_fields_v2(entry.as_bytes(), id.as_bytes(), id.as_bytes())
    }

    pub fn data_dir(&self, addon: &DiscoveredAddon) -> Result<Option<PathBuf>, String> {
        let key = Self::key(addon)?;
        Ok(self
            .root
            .as_ref()
            .map(|root| root.join(format!("{key}-files"))))
    }

    pub fn enabled(&self, key: &str) -> Result<Option<bool>, String> {
        validate_key(key)?;
        Ok(self.registry()?.enabled.get(key).and_then(Json::as_bool))
    }

    #[cfg(test)]
    pub fn set_enabled(&self, key: &str, enabled: bool) -> Result<(), String> {
        self.update_enable_state(Some((key, enabled)), None)
    }

    /// The authority each enable was given under; none (adopt once) when unavailable or stale.
    pub(in crate::modhost) fn disclosures(&self) -> Result<BTreeMap<String, Disclosure>, String> {
        if self.root.is_none() {
            return Ok(BTreeMap::new());
        }
        Ok(self.registry()?.disclosures)
    }

    pub(in crate::modhost) fn update_enable_state(
        &self,
        enabled: Option<(&str, bool)>,
        disclosure: Option<(&str, &Disclosure)>,
    ) -> Result<(), String> {
        if enabled.is_none() && (disclosure.is_none() || self.root.is_none()) {
            return Ok(());
        }
        let mut registry = self.registry()?;
        if let Some((key, value)) = enabled {
            validate_key(key)?;
            registry.enabled.insert(key.to_owned(), Json::Bool(value));
        }
        if let Some((id, record)) = disclosure {
            registry.disclosures.insert(id.to_owned(), record.clone());
        }
        self.write_registry(&registry)
    }

    pub fn save_profile(&self, key: &str, value: Value) -> Result<(), String> {
        let data = crate::modhost::vm::profile::encode(value).map_err(|e| e.to_string())?;
        self.save_encoded(key, &data)
    }
    pub(crate) fn save_encoded(&self, key: &str, value: &Json) -> Result<(), String> {
        self.prepare_encoded(key, value)?.commit()
    }
    /// `save_encoded` with the sync on the background thread (same refusals, same file in place at return).
    pub(crate) fn save_encoded_deferred_sync(&self, key: &str, value: &Json, owner: Option<&str>) -> Result<(), String> {
        self.prepare_encoded(key, value)?.commit_deferred_sync(owner)
    }
    /// Everything `save_encoded` does except the disk write: the quota check and the encoding, so the same
    /// refusals come back at once. The caller commits the result itself or hands it to the background writer.
    pub(crate) fn prepare_encoded(&self, key: &str, value: &Json) -> Result<PreparedWrite, String> {
        let _probe = crate::modhost::probe::scope_of("settings checks (quota)", key);
        let path = self.profile_path(key)?;
        crate::modhost::vm::sandbox::check_settings_quota(&self.files_dir(key)?, &path, value)?;
        let bytes = encode_json(value)?;
        Ok(PreparedWrite { path, bytes })
    }

    pub fn load_profile(&self, key: &str, lua: &Lua) -> Result<Option<Value>, String> {
        read_json(&self.profile_path(key)?)?
            .map(|json| crate::modhost::vm::profile::decode(lua, &json).map_err(|e| e.to_string()))
            .transpose()
    }

    pub fn profile_path(&self, key: &str) -> Result<PathBuf, String> {
        validate_key(key)?;
        Ok(self
            .root
            .as_ref()
            .ok_or("mod configuration directory unavailable")?
            .join(format!("{key}.json")))
    }

    pub fn files_dir(&self, key: &str) -> Result<PathBuf, String> {
        validate_key(key)?;
        Ok(self
            .root
            .as_ref()
            .ok_or("mod configuration directory unavailable")?
            .join(format!("{key}-files")))
    }

    fn registry_path(&self) -> Result<PathBuf, String> {
        Ok(self.root.as_ref()
            .ok_or("mod configuration directory unavailable")?
            .join("state.json"))
    }

    /// `state.json`: the enable flags and, beside them, the authority each enable was given under.
    fn write_registry(&self, registry: &Registry) -> Result<(), String> {
        write_json(
            &self.registry_path()?,
            &json!({
                "schema_version": 1,
                "enabled": registry.enabled,
                "disclosures": Json::Object(registry.disclosures.iter()
                    .map(|(id, disclosure)| (id.clone(), disclosure.to_json())).collect()),
            }),
        )
    }

    fn registry(&self) -> Result<Registry, String> {
        let Some(value) = read_json(&self.registry_path()?)? else {
            return Ok(Default::default());
        };
        // a file an earlier client wrote (its version key was `schemaVersion`) starts fresh; the next save replaces it
        if value.get("schemaVersion").is_some() && value.get("schema_version").is_none() {
            return Ok(Default::default());
        }
        let object = value
            .as_object()
            .filter(|o| o.keys().all(|k| matches!(k.as_str(), "schema_version" | "enabled" | "disclosures")))
            .ok_or("invalid mod state registry")?;
        if object.get("schema_version").and_then(Json::as_u64) != Some(1) {
            return Err("unsupported mod state schema_version".into());
        }
        let enabled = object
            .get("enabled")
            .and_then(Json::as_object)
            .ok_or("invalid mod enabled registry")?;
        for (key, value) in enabled {
            validate_key(key)?;
            if !value.is_boolean() {
                return Err("mod enabled state must be boolean".into());
            }
        }
        let disclosures = match object.get("disclosures") {
            Some(value) => parse_disclosures(value).unwrap_or_default(),
            None => BTreeMap::new(),
        };
        Ok(Registry { enabled: enabled.clone(), disclosures })
    }
}

fn parse_disclosures(value: &Json) -> Result<BTreeMap<String, Disclosure>, String> {
    value.as_object().ok_or("invalid mod disclosure registry")?.iter()
        .map(|(id, value)| {
            Disclosure::from_json(value).map(|record| (id.clone(), record))
                .ok_or_else(|| format!("invalid mod disclosure for {id}"))
        })
        .collect()
}

fn relative_to_root(path: &Path, root: &Path) -> PathBuf {
    if let Ok(rel) = path.strip_prefix(root) {
        return rel.to_path_buf();
    }
    if let (Ok(c_path), Ok(c_root)) = (path.canonicalize(), root.canonicalize()) {
        if let Ok(rel) = c_path.strip_prefix(&c_root) {
            return rel.to_path_buf();
        }
    }
    path.file_name()
        .map(PathBuf::from)
        .unwrap_or_else(|| path.to_path_buf())
}

fn normalize_components(path: &Path) -> Vec<u8> {
    let mut normalized = String::new();
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(c) => {
                if !normalized.is_empty() {
                    normalized.push('/');
                }
                normalized.push_str(&c.to_string_lossy());
            }
            _ => {}
        }
    }
    normalized.into_bytes()
}

fn identity_relative(
    entry: &Path,
    package: &Path,
    mods_root: &Path,
    id: &str,
) -> Result<String, String> {
    let rel_entry = relative_to_root(entry, mods_root);
    let rel_package = relative_to_root(package, mods_root);
    let entry_bytes = normalize_components(&rel_entry);
    let package_bytes = normalize_components(&rel_package);
    Ok(digest_fields_v2(
        &entry_bytes,
        &package_bytes,
        id.as_bytes(),
    ))
}

fn digest_fields_v2(entry: &[u8], package: &[u8], id: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"eqoa-native-addons/storage/v2\0");
    for bytes in [entry, package, id] {
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    format!("{:x}", hash.finalize())
}

fn validate_key(key: &str) -> Result<(), String> {
    if key.len() == 64
        && key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Ok(())
    } else {
        Err("invalid mod storage digest".into())
    }
}

fn read_json(path: &Path) -> Result<Option<Json>, String> {
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_JSON_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_JSON_BYTES {
        return Err("mod JSON exceeds 1 MiB".into());
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| format!("invalid mod JSON: {e}"))
}

fn encode_json(value: &Json) -> Result<Vec<u8>, String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_JSON_BYTES {
        return Err("mod JSON exceeds 1 MiB".into());
    }
    Ok(bytes)
}

fn write_json(path: &Path, value: &Json) -> Result<(), String> {
    let bytes = encode_json(value)?;
    atomic_replace(path, &bytes).map_err(|e| e.to_string())
}

/// A mod settings file that passed validation and is encoded, waiting for its disk write.
pub(crate) struct PreparedWrite {
    pub(crate) path: PathBuf,
    bytes: Vec<u8>,
}

impl PreparedWrite {
    /// The write with the file's sync left to the background thread (`deferred_sync.rs`): the file is in place
    /// when this returns, so a read right after sees it.
    pub(crate) fn commit_deferred_sync(self, owner: Option<&str>) -> Result<(), String> {
        crate::modhost::vm::deferred_sync::atomic_replace_deferred_internal(&self.path, &self.bytes, owner).map_err(|e| e.to_string())
    }
    /// The atomic replace (temporary file, write, `sync_all`, rename). This is the slow part.
    pub(crate) fn commit(self) -> Result<(), String> {
        atomic_replace(&self.path, &self.bytes).map_err(|e| e.to_string())
    }
}

pub(crate) fn atomic_replace(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Linux and macOS: made and renamed relative to the held folder, synced before the rename (`rooted.rs`).
    #[cfg(unix)]
    return crate::modhost::vm::rooted::write_replace_internal(target, bytes, true).map(|_| ());
    #[cfg(not(unix))]
    atomic_replace_with(target, bytes, |from, to| fs::rename(from, to))
}

// Private fault seam: production passes std::fs::rename. No public IO framework.
pub(in crate::modhost) fn atomic_replace_with(
    target: &Path,
    bytes: &[u8],
    rename: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = target
        .parent()
        .ok_or_else(|| std::io::Error::other("storage target has no parent"))?;
    fs::create_dir_all(parent)?;
    let (temporary, mut file) = loop {
        let temporary = parent.join(format!(
            ".addon-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (temporary, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let written = file
        .write_all(bytes)
        .and_then(|_| file.flush())
        .and_then(|_| file.sync_all());
    drop(file);
    let result = written.and_then(|_| rename(&temporary, target));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "eqoa-host-storage-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn addon(&self) -> DiscoveredAddon {
            let entry = self.0.join("entry.lua");
            fs::write(&entry, "").unwrap();
            DiscoveredAddon {
                id: "same.opaque.id".to_string(),
                name: "same.opaque.id".to_string(),
                entry: entry.clone(),
                script_root: self.0.clone(),
                package_root: self.0.clone(),
                module_dirs: vec![],
                resource_dirs: vec![],
                api: None,
                capabilities_declared: true,
                requested_capabilities: vec![],
                extensions: Default::default(),
                initially_enabled: true,
                mods_root: Some(self.0.clone()),
            }
        }
        fn key(&self) -> String {
            Storage::key(&self.addon()).unwrap()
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
                    .starts_with("eqoa-host-storage-")
            );
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// `state.json` keeps the enables and their disclosures together and reads them back. A file an earlier client
    /// wrote (the key `schemaVersion`) starts fresh instead of failing every start; the control: a file with the right key
    /// and a wrong version is still refused, and so is one with an unknown key.
    #[test]
    fn state_json_keeps_enables_and_disclosures_together_and_an_older_file_starts_fresh() {
        let s = Scratch::new();
        let addon = s.addon();
        let key = s.key();
        let storage = Storage::new(Some(s.0.clone()));
        let record = Disclosure::for_addon(&addon);
        storage.update_enable_state(Some((&key, true)), Some((&addon.id, &record))).unwrap();
        let state = s.0.join("addons/state.json");
        let written: Json = serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
        assert_eq!(written["schema_version"], 1);
        assert_eq!(written["enabled"][&key], true);
        assert!(written["disclosures"].get(&addon.id).is_some());
        assert_eq!(storage.enabled(&key).unwrap(), Some(true));
        assert!(storage.disclosures().unwrap().contains_key(&addon.id));
        // an older client's file starts fresh
        fs::write(&state, serde_json::to_vec(&json!({"schemaVersion": 1, "enabled": {key.clone(): true}})).unwrap()).unwrap();
        assert_eq!(storage.enabled(&key).unwrap(), None, "the older file is not read");
        assert!(storage.disclosures().unwrap().is_empty());
        // controls: a wrong version and an unknown key are errors, not a fresh start
        fs::write(&state, serde_json::to_vec(&json!({"schema_version": 2, "enabled": {}})).unwrap()).unwrap();
        assert!(storage.enabled(&key).is_err());
        fs::write(&state, serde_json::to_vec(&json!({"schema_version": 1, "enabled": {}, "extra": 1})).unwrap()).unwrap();
        assert!(storage.enabled(&key).is_err());
    }

    // The inputs are a neutral package id; the algorithm is the v1 one that stored players' files under their packages' older ids
    // (the digest of the earlier id, `d1a2fc6a...`, is the same function of other bytes: nothing of the algorithm changed).
    #[test]
    fn host_storage_same_package_in_different_absolute_folders_gets_same_key() {
        let scratch1 = Scratch::new();
        let scratch2 = Scratch::new();

        let addon1 = DiscoveredAddon {
            id: "chat_ui".to_string(),
            name: "Chat UI".to_string(),
            entry: scratch1.0.join("chat_ui/chat_ui.lua"),
            script_root: scratch1.0.join("chat_ui"),
            package_root: scratch1.0.join("chat_ui"),
            module_dirs: vec![],
            resource_dirs: vec![],
            api: None,
            capabilities_declared: true,
            requested_capabilities: vec![],
            extensions: Default::default(),
            initially_enabled: true,
            mods_root: Some(scratch1.0.clone()),
        };

        let addon2 = DiscoveredAddon {
            id: "chat_ui".to_string(),
            name: "Chat UI".to_string(),
            entry: scratch2.0.join("chat_ui/chat_ui.lua"),
            script_root: scratch2.0.join("chat_ui"),
            package_root: scratch2.0.join("chat_ui"),
            module_dirs: vec![],
            resource_dirs: vec![],
            api: None,
            capabilities_declared: true,
            requested_capabilities: vec![],
            extensions: Default::default(),
            initially_enabled: true,
            mods_root: Some(scratch2.0.clone()),
        };

        let key1 = Storage::key(&addon1).unwrap();
        let key2 = Storage::key(&addon2).unwrap();
        assert_eq!(
            key1, key2,
            "same mod package in two different absolute folders must produce identical storage key"
        );
    }

    #[test]
    fn host_storage_two_different_addons_never_collide() {
        let scratch = Scratch::new();
        let addon_a = DiscoveredAddon {
            id: "addon_alpha".to_string(),
            name: "Mod Alpha".to_string(),
            entry: scratch.0.join("addon_alpha/main.lua"),
            script_root: scratch.0.join("addon_alpha"),
            package_root: scratch.0.join("addon_alpha"),
            module_dirs: vec![],
            resource_dirs: vec![],
            api: None,
            capabilities_declared: true,
            requested_capabilities: vec![],
            extensions: Default::default(),
            initially_enabled: true,
            mods_root: Some(scratch.0.clone()),
        };

        let addon_b = DiscoveredAddon {
            id: "addon_beta".to_string(),
            name: "Mod Beta".to_string(),
            entry: scratch.0.join("addon_beta/main.lua"),
            script_root: scratch.0.join("addon_beta"),
            package_root: scratch.0.join("addon_beta"),
            module_dirs: vec![],
            resource_dirs: vec![],
            api: None,
            capabilities_declared: true,
            requested_capabilities: vec![],
            extensions: Default::default(),
            initially_enabled: true,
            mods_root: Some(scratch.0.clone()),
        };

        let key_a = Storage::key(&addon_a).unwrap();
        let key_b = Storage::key(&addon_b).unwrap();
        assert_ne!(
            key_a, key_b,
            "two different mods must never produce colliding storage keys"
        );
    }

    #[test]
    fn host_storage_numeric_profile_repeated_replace_and_scratch_isolation() {
        let a = Scratch::new();
        let b = Scratch::new();
        let key = a.key();
        let store = Storage::new(Some(a.0.clone()));
        let other = Storage::new(Some(b.0.clone()));
        let lua = Lua::new();
        for n in [17, 29] {
            let value = lua
                .load(format!("return {{[3]={n}, colors={{1,0.5,0,1}}}}"))
                .eval()
                .unwrap();
            store.save_profile(&key, value).unwrap();
            let loaded = store.load_profile(&key, &lua).unwrap().unwrap();
            assert_eq!(loaded.as_table().unwrap().get::<i32>(3).unwrap(), n);
            assert_eq!(
                loaded
                    .as_table()
                    .unwrap()
                    .get::<mlua::Table>("colors")
                    .unwrap()
                    .get::<f32>(2)
                    .unwrap(),
                0.5
            );
        }
        assert!(other.load_profile(&key, &lua).unwrap().is_none());
        store.set_enabled(&key, false).unwrap();
        assert_eq!(
            Storage::new(Some(a.0.clone())).enabled(&key).unwrap(),
            Some(false)
        );
        assert_eq!(other.enabled(&key).unwrap(), None);
    }

    #[test]
    fn host_storage_invalid_save_and_failed_replace_preserve_last_good_target() {
        let scratch = Scratch::new();
        let key = scratch.key();
        let store = Storage::new(Some(scratch.0.clone()));
        let lua = Lua::new();
        store
            .save_profile(&key, lua.load("return {[4]=123}").eval().unwrap())
            .unwrap();
        let target = store.profile_path(&key).unwrap();
        let before = fs::read(&target).unwrap();
        let bad = lua.load("return {bad=function() end}").eval().unwrap();
        assert!(store.save_profile(&key, bad).is_err());
        assert_eq!(fs::read(&target).unwrap(), before);
        let siblings = fs::read_dir(target.parent().unwrap()).unwrap().count();
        assert!(
            atomic_replace_with(&target, b"replacement", |_, _| {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "controlled rename failure",
                ))
            })
            .is_err()
        );
        assert_eq!(fs::read(&target).unwrap(), before);
        assert_eq!(
            fs::read_dir(target.parent().unwrap()).unwrap().count(),
            siblings
        );
    }

    #[test]
    fn host_storage_windows_rename_replaces_existing_without_destination_delete() {
        let scratch = Scratch::new();
        let target = scratch.0.join("replace.json");
        atomic_replace(&target, b"first").unwrap();
        atomic_replace(&target, b"second").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second");
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
    }

    #[test]
    fn host_storage_rejects_corrupt_oversized_schema_and_unavailable_config() {
        let scratch = Scratch::new();
        let key = scratch.key();
        let store = Storage::new(Some(scratch.0.clone()));
        let lua = Lua::new();
        store.save_profile(&key, Value::Nil).unwrap();
        let target = store.profile_path(&key).unwrap();
        for bytes in [b"{broken".to_vec(), vec![b' '; MAX_JSON_BYTES + 1]] {
            fs::write(&target, bytes).unwrap();
            assert!(store.load_profile(&key, &lua).is_err());
        }
        fs::write(
            store.root.as_ref().unwrap().join("state.json"),
            r#"{"schema_version":999,"enabled":{}}"#,
        )
        .unwrap();
        assert!(store.enabled(&key).is_err());
        assert!(Storage::new(None).save_profile(&key, Value::Nil).is_err());
        assert!(Storage::new(None).set_enabled(&key, true).is_err());
    }

    #[test]
    fn host_storage_identity_is_safe_path_sensitive_and_length_delimited() {
        let scratch = Scratch::new();
        let one = digest_fields_v2(b"a", b"bc", b"d");
        let two = digest_fields_v2(b"ab", b"c", b"d");
        assert_ne!(one, two, "the fields are length-delimited");
        assert_eq!(one.len(), 64);
        assert!(one.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(
            Storage::new(Some(scratch.0.clone()))
                .profile_path("../../unsafe")
                .is_err()
        );
    }
}
