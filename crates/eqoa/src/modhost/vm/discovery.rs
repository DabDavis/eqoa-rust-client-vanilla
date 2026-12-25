//! Native-only addon discovery engine.
//! Discovers legacy loose and packaged Lua addons, imported child script trees,
//! and package manifests (`mod.json`) with `schema_version` 1.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiscoveredAddon {
    pub id: String,
    pub name: String,
    pub entry: PathBuf,
    pub script_root: PathBuf,
    pub package_root: PathBuf,
    pub module_dirs: Vec<PathBuf>,
    pub resource_dirs: Vec<PathBuf>,
    pub api: Option<String>,
    pub capabilities_declared: bool,
    pub requested_capabilities: Vec<String>,
    pub extensions: Extensions,
    pub initially_enabled: bool,
    pub mods_root: Option<PathBuf>,
}

/// What the API layers of this build can honour in a manifest. A layer that brings windows to replace, or names
/// and actions to act with, adds its own predicate to these lists (the host alone has none), and a manifest that
/// asks for what no predicate answers is refused when it is discovered, instead of enabling and failing later.
/// The game's windows a manifest may replace (asking for it needs the `eqoa.windows.takeover` capability):
const WINDOW_KINDS: &[fn(&str) -> bool] = &[crate::modhost::api::window_kinds::is_window];
/// The pieces of the HUD a manifest may replace:
const HUD_KINDS: &[fn(&str) -> bool] = &[crate::modhost::ui::hud_claims::is_hud_disclosure];
/// The capabilities a layer brings, beside the names the host's API registers (`api::registers`):
const ACTORS: &[fn(&str) -> bool] = &[
    crate::modhost::api::broker::honours,
    crate::modhost::api::window_takeover::honours,
    crate::modhost::api::map_views::honours,
    crate::modhost::api::windows::honours,
    crate::modhost::api::media::honours,
    crate::modhost::build_slots::honours,
];

/// Whether `capability` is one this build brings: not a name of the API's namespace (`eqoa.`), a name the API
/// registers, or one a layer in `actors` brings. The set follows what the layers register, so it cannot drift.
fn capability_honoured(capability: &str, actors: &[fn(&str) -> bool], registers: &dyn Fn(&str) -> bool) -> bool {
    !capability.starts_with("eqoa.") || registers(capability) || actors.iter().any(|honours| honours(capability))
}

fn replace_honoured(kind: &str, replacers: &[&[fn(&str) -> bool]]) -> bool {
    replacers.iter().any(|list| list.iter().any(|honours| honours(kind)))
}

/// The first capability the manifest asks for that no name of the API and no predicate of `actors` brings.
fn unhonoured_capability<'a>(
    capabilities: &'a [String],
    actors: &[fn(&str) -> bool],
    registers: &dyn Fn(&str) -> bool,
) -> Option<&'a str> {
    capabilities
        .iter()
        .map(String::as_str)
        .find(|c| !capability_honoured(c, actors, registers))
}

/// Startup-only declarations; no host path or ambient filesystem authority.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Extensions {
    pub shares: Vec<String>,
    pub commands: Vec<String>,
    pub permissions: Vec<String>,
    pub replaces: Vec<String>,
    /// The windows and keys the mod adds, as it names them ("Bags (B)"): shown in Mods & Addons before the mod is
    /// enabled (`runtime::disclosure_lines`). Names only: it grants nothing.
    pub provides: Vec<String>,
}
fn extension_list(raw: &serde_json::Value, field: &str) -> Result<Vec<String>, String> {
    let Some(value) = raw.get(field) else {
        return Ok(Vec::new());
    };
    let values = value
        .as_array()
        .filter(|a| a.len() <= 32)
        .ok_or_else(|| format!("Manifest '{field}' must be an array of at most 32 strings"))?;
    let mut result = Vec::new();
    for value in values {
        let value = value
            .as_str()
            .filter(|s| s.len() <= 256)
            .ok_or_else(|| format!("Invalid manifest '{field}' string"))?;
        let valid = match field {
            "shares" => {
                value.starts_with("data/")
                    && value.split('/').count() <= 8
                    && value.split('/').all(|s| {
                        !s.is_empty()
                            && s != "."
                            && s != ".."
                            && !s.chars().any(|c| c.is_control() || "\\:*?<>|".contains(c))
                    })
                    && !value.ends_with(['.', ' '])
            }
            "commands" => is_valid_id(value),
            "replaces" => {
                if !replace_honoured(value, &[WINDOW_KINDS, HUD_KINDS]) {
                    return Err(format!(
                        "Invalid manifest 'replaces': {value:?} is not a game window kind \
                         or an eqoa.hud piece token"
                    ));
                }
                true
            }
            "permissions" => matches!(value, "import" | "export"),
            // a short plain label: it is shown to the player as it is
            "provides" => {
                !value.trim().is_empty()
                    && value.chars().count() <= 48
                    && value.chars().all(|c| !c.is_control() && c != '\u{202e}')
            }
            _ => false,
        };
        if !valid {
            return Err(format!("Invalid manifest '{field}': {value:?}"));
        }
        if !result.iter().any(|s| s == value) {
            result.push(value.to_string());
        }
    }
    Ok(result)
}
fn extensions(raw: &serde_json::Value) -> Result<Extensions, String> {
    Ok(Extensions {
        shares: extension_list(raw, "shares")?,
        commands: extension_list(raw, "commands")?,
        permissions: extension_list(raw, "permissions")?,
        replaces: extension_list(raw, "replaces")?,
        provides: extension_list(raw, "provides")?,
    })
}

impl DiscoveredAddon {
    pub(crate) fn declared_capabilities(&self) -> Option<&[String]> {
        self.capabilities_declared
            .then_some(self.requested_capabilities.as_slice())
    }

    pub fn mods_root(&self) -> PathBuf {
        if let Some(r) = &self.mods_root {
            return r.clone();
        }
        if self.entry.parent() == Some(&self.package_root) && self.package_root.is_dir() {
            if let Some(parent) = self.package_root.parent() {
                return parent.to_path_buf();
            }
        }
        self.package_root
            .parent()
            .unwrap_or(&self.package_root)
            .to_path_buf()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiscoveryDiagnostic {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Discovery {
    pub addons: Vec<DiscoveredAddon>,
    pub diagnostics: Vec<DiscoveryDiagnostic>,
}

/// What the player is told about a script or folder that is not a mod (no `mod.json`): shown beside the mods.
pub(crate) const LEGACY_STYLE_REASON: &str =
    "Not a mod: it has no mod.json. This client runs eqoa/1 mods only.";

fn is_support_or_hidden(name: &str) -> bool {
    name.starts_with('.')
        || name.eq_ignore_ascii_case("modules")
        || name.eq_ignore_ascii_case("resources")
        || name.eq_ignore_ascii_case("profiles")
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

fn deduplicate_dirs(dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for dir in dirs {
        if seen.insert(dir.clone()) {
            out.push(dir);
        }
    }
    out
}

struct DiscoveryCtx {
    candidates: Vec<DiscoveredAddon>,
    diagnostics: Vec<DiscoveryDiagnostic>,
}

impl DiscoveryCtx {
    fn add_diagnostic(&mut self, path: PathBuf, message: impl Into<String>) {
        self.diagnostics.push(DiscoveryDiagnostic {
            path,
            message: message.into(),
        });
    }
}

fn resolve_support_dir(
    dir: &Path,
    canonical_root: &Path,
    label: &str,
    ctx: &mut DiscoveryCtx,
) -> Option<PathBuf> {
    if !dir.exists() && !dir.is_symlink() {
        return None;
    }

    match dir.canonicalize() {
        Ok(canon) => {
            if !canon.starts_with(canonical_root) {
                ctx.add_diagnostic(
                    dir.to_path_buf(),
                    format!(
                        "{label} directory escapes canonical root via symlink: {}",
                        canon.display()
                    ),
                );
                None
            } else if !canon.is_dir() {
                ctx.add_diagnostic(
                    dir.to_path_buf(),
                    format!("{label} path is not a directory: {}", canon.display()),
                );
                None
            } else {
                Some(canon)
            }
        }
        Err(e) => {
            ctx.add_diagnostic(
                dir.to_path_buf(),
                format!("Failed to resolve {label} directory: {e}"),
            );
            None
        }
    }
}

pub(crate) fn discover(root: &Path) -> Discovery {
    let mut ctx = DiscoveryCtx {
        candidates: Vec::new(),
        diagnostics: Vec::new(),
    };

    let canonical_root = match root.canonicalize() {
        Ok(p) => p,
        Err(_) => {
            ctx.add_diagnostic(
                root.to_path_buf(),
                format!(
                    "Mod root directory does not exist or is unreadable: {}",
                    root.display()
                ),
            );
            return Discovery {
                addons: Vec::new(),
                diagnostics: ctx.diagnostics,
            };
        }
    };

    if !canonical_root.is_dir() {
        ctx.add_diagnostic(
            canonical_root,
            format!("Mod root path is not a directory: {}", root.display()),
        );
        return Discovery {
            addons: Vec::new(),
            diagnostics: ctx.diagnostics,
        };
    }

    // Discover directly within the root
    discover_script_root(&canonical_root, &canonical_root, &mut ctx);

    // A folder laid out the way legacy keeps its add-ons (`<folder>/scripts/...`) is not read any more:
    // it is listed with its reason, not left to vanish.
    if let Ok(entries) = fs::read_dir(&canonical_root) {
        let mut folders: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        folders.sort();
        for folder in folders {
            let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if !is_support_or_hidden(&name)
                && folder.join("scripts").is_dir()
                && !folder.join("mod.json").is_file()
            {
                ctx.add_diagnostic(folder, LEGACY_STYLE_REASON);
            }
        }
    }

    // Process duplicates: duplicate IDs compare case-insensitively across ALL roots.
    // Exclude ALL colliding candidates and report each.
    let mut id_map: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, addon) in ctx.candidates.iter().enumerate() {
        let key = addon.id.to_ascii_lowercase();
        id_map.entry(key).or_default().push(idx);
    }

    let mut valid_addons = Vec::new();
    for (key, indices) in id_map {
        if indices.len() > 1 {
            for &idx in &indices {
                let addon = &ctx.candidates[idx];
                ctx.diagnostics.push(DiscoveryDiagnostic {
                    path: addon.entry.clone(),
                    message: format!(
                        "Duplicate mod ID '{}' (case-insensitive collision for '{}')",
                        addon.id, key
                    ),
                });
            }
        } else {
            valid_addons.push(ctx.candidates[indices[0]].clone());
        }
    }

    // Deterministic sort: addons by id (case-insensitive, then exact), then entry path
    valid_addons.sort_by(|a, b| {
        a.id.to_ascii_lowercase()
            .cmp(&b.id.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
            .then_with(|| a.entry.cmp(&b.entry))
    });

    // Deterministic sort: diagnostics by path, then message
    ctx.diagnostics
        .sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.message.cmp(&b.message)));

    Discovery {
        addons: valid_addons,
        diagnostics: ctx.diagnostics,
    }
}

fn discover_script_root(script_root: &Path, canonical_root: &Path, ctx: &mut DiscoveryCtx) {
    let entries = match fs::read_dir(script_root) {
        Ok(e) => e,
        Err(err) => {
            ctx.add_diagnostic(
                script_root.to_path_buf(),
                format!(
                    "Failed to read script directory {}: {err}",
                    script_root.display()
                ),
            );
            return;
        }
    };

    let mut subdirs = Vec::new();
    let mut files = Vec::new();

    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                ctx.add_diagnostic(
                    script_root.to_path_buf(),
                    format!(
                        "Failed to read directory entry in {}: {err}",
                        script_root.display()
                    ),
                );
                continue;
            }
        };
        let p = entry.path();
        if p.is_dir() {
            subdirs.push(p);
        } else if p.is_file() {
            files.push(p);
        }
    }

    // Sort entries to process deterministically
    subdirs.sort();
    files.sort();

    // 1. Loose root/*.lua
    for file in files {
        if let Some(ext) = file.extension() {
            if ext == "lua" {
                let stem = file.file_stem().unwrap_or_default().to_string_lossy();
                if is_support_or_hidden(&stem) {
                    continue;
                }
                ctx.add_diagnostic(file, LEGACY_STYLE_REASON);
            }
        }
    }

    // 2. Subdirectories: A package with a `mod.json` or one without
    for subdir in subdirs {
        let dir_name = subdir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if is_support_or_hidden(&dir_name) {
            continue;
        }

        // Layout 3 check: if this subdir itself contains scripts/, skip treating it as a package here.
        // It is handled by the outer child scripts/ loop.
        let scripts_sub = subdir.join("scripts");
        if scripts_sub.exists() || scripts_sub.is_symlink() {
            continue;
        }

        let canonical_pkg = match subdir.canonicalize() {
            Ok(p) => p,
            Err(e) => {
                ctx.add_diagnostic(
                    subdir,
                    format!("Failed to canonicalize package directory: {e}"),
                );
                continue;
            }
        };

        if !canonical_pkg.starts_with(canonical_root) {
            ctx.add_diagnostic(
                subdir,
                "Package directory escapes canonical root via symlink",
            );
            continue;
        }

        let manifest_path = canonical_pkg.join("mod.json");
        if manifest_path.is_file() {
            // Layout 4: Native package manifest
            parse_native_manifest(
                &manifest_path,
                &canonical_pkg,
                script_root,
                canonical_root,
                ctx,
            );
        } else {
            // Layout 2: a package directory with no `mod.json` (precedence: <package>.lua, main.lua, init.lua)
            parse_legacy_package(&canonical_pkg, &dir_name, ctx);
        }
    }
}

fn parse_native_manifest(
    manifest_path: &Path,
    package_root: &Path,
    script_root: &Path,
    canonical_root: &Path,
    ctx: &mut DiscoveryCtx,
) {
    let content = match fs::read_to_string(manifest_path) {
        Ok(c) => c,
        Err(e) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Failed to read manifest mod.json: {e}"),
            );
            return;
        }
    };

    let raw: serde_json::Value = match serde_json::from_str(&content) {
        Ok(serde_json::Value::Object(m)) => serde_json::Value::Object(m),
        Ok(_) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                "Manifest mod.json must be a JSON object",
            );
            return;
        }
        Err(e) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Malformed manifest mod.json: {e}"),
            );
            return;
        }
    };

    // Another tool's manifest (a `command` and no `entry`): skip cleanly without error.
    if raw.get("command").is_some() && raw.get("entry").is_none() {
        return;
    }

    // Keys an earlier manifest used: refused with what to do, not read as if they were still there.
    for (old, advice) in [
        ("schemaVersion", "it is now 'schema_version'"),
        ("runtime", "remove it: every mod is Lua"),
        ("entryMode", "remove it: a mod's entry runs once, and the mod draws and listens through events"),
    ] {
        if raw.get(old).is_some() {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Manifest key '{old}' is no longer used; {advice}"),
            );
            return;
        }
    }

    // Check schema_version: must be integer 1
    match raw.get("schema_version") {
        Some(serde_json::Value::Number(n)) if n.as_u64() == Some(1) => {}
        Some(v) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Unsupported schema_version: {v}; expected 1"),
            );
            return;
        }
        None => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                "Manifest missing required 'schema_version' (expected 1)",
            );
            return;
        }
    }

    // Check api: must be "eqoa/1"
    match raw.get("api") {
        Some(serde_json::Value::String(a)) if a == "eqoa/1" => {}
        Some(a) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Unsupported manifest API: {a}; expected 'eqoa/1'"),
            );
            return;
        }
        None => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                "Manifest missing required 'api' field (expected 'eqoa/1')",
            );
            return;
        }
    }

    // Check id: nonempty ASCII letters, digits, _, ., -
    let id = match raw.get("id") {
        Some(serde_json::Value::String(s)) if is_valid_id(s) => s.clone(),
        Some(s) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Invalid manifest 'id': {s:?}; must be non-empty ASCII letters, digits, _, ., or -"),
            );
            return;
        }
        None => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                "Manifest missing required 'id' field",
            );
            return;
        }
    };

    // Check name: optional string, defaults to id
    let name = match raw.get("name") {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(v) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Invalid manifest 'name': {v:?}; expected string"),
            );
            return;
        }
        None => id.clone(),
    };

    // Check entry: nonempty relative contained path
    let entry_str = match raw.get("entry") {
        Some(serde_json::Value::String(s)) if !s.is_empty() => s,
        Some(_) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                "Invalid manifest 'entry': must be a non-empty relative string path",
            );
            return;
        }
        None => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                "Manifest missing required 'entry' field",
            );
            return;
        }
    };

    let entry_path = Path::new(entry_str);
    if entry_path.is_absolute()
        || entry_str.starts_with('/')
        || entry_str.starts_with('\\')
        || entry_str.contains(':')
    {
        ctx.add_diagnostic(
            manifest_path.to_path_buf(),
            format!("Manifest entry '{entry_str}' must be a relative path"),
        );
        return;
    }

    // Reject parent directory traversal
    for comp in entry_path.components() {
        if matches!(comp, std::path::Component::ParentDir) {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Manifest entry '{entry_str}' contains parent directory traversal ('..')"),
            );
            return;
        }
    }

    let full_entry = package_root.join(entry_path);
    let canonical_entry = match full_entry.canonicalize() {
        Ok(p) => p,
        Err(e) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Manifest entry file '{entry_str}' could not be resolved: {e}"),
            );
            return;
        }
    };

    if !canonical_entry.starts_with(package_root) || !canonical_entry.starts_with(canonical_root) {
        ctx.add_diagnostic(
            manifest_path.to_path_buf(),
            format!("Manifest entry file '{entry_str}' escapes package root"),
        );
        return;
    }

    if !canonical_entry.is_file() {
        ctx.add_diagnostic(
            manifest_path.to_path_buf(),
            format!("Manifest entry '{entry_str}' is not a file"),
        );
        return;
    }

    // Capabilities
    let capabilities_declared = raw.get("capabilities").is_some();
    let mut requested_capabilities = Vec::new();
    if let Some(caps) = raw.get("capabilities") {
        match caps {
            serde_json::Value::Array(arr) => {
                for item in arr {
                    if let serde_json::Value::String(s) = item {
                        requested_capabilities.push(s.clone());
                    } else {
                        ctx.add_diagnostic(
                            manifest_path.to_path_buf(),
                            "Manifest 'capabilities' must be an array of strings",
                        );
                        return;
                    }
                }
            }
            _ => {
                ctx.add_diagnostic(
                    manifest_path.to_path_buf(),
                    "Manifest 'capabilities' must be an array",
                );
                return;
            }
        }
    }

    let extensions = match extensions(&raw) {
        Ok(value) => value,
        Err(message) => {
            ctx.add_diagnostic(manifest_path.to_path_buf(), message);
            return;
        }
    };
    if extensions.replaces.iter().any(|kind| replace_honoured(kind, &[WINDOW_KINDS]))
        && !crate::modhost::api::capability_grants(&requested_capabilities, "eqoa.windows.takeover")
    {
        ctx.add_diagnostic(
            manifest_path.to_path_buf(),
            "Manifest 'replaces' lists game windows without the eqoa.windows.takeover capability",
        );
    }

    if let Some(capability) = unhonoured_capability(&requested_capabilities, ACTORS, &crate::modhost::api::registers) {
        ctx.add_diagnostic(
            manifest_path.to_path_buf(),
            format!("Manifest 'capabilities' lists {capability}, which this client does not have"),
        );
        return;
    }

    // Enabled
    let initially_enabled = match raw.get("enabled") {
        Some(serde_json::Value::Bool(b)) => *b,
        Some(v) => {
            ctx.add_diagnostic(
                manifest_path.to_path_buf(),
                format!("Invalid manifest 'enabled': {v:?}; expected boolean"),
            );
            return;
        }
        None => false,
    };

    // Module / Resource directories: private first, then shared script-root
    let mut module_dirs = Vec::new();
    let mut resource_dirs = Vec::new();

    if let Some(m) = resolve_support_dir(
        &package_root.join("modules"),
        canonical_root,
        "Package modules",
        ctx,
    ) {
        module_dirs.push(m);
    }
    if let Some(m) = resolve_support_dir(
        &script_root.join("modules"),
        canonical_root,
        "Shared modules",
        ctx,
    ) {
        module_dirs.push(m);
    }

    if let Some(r) = resolve_support_dir(
        &package_root.join("resources"),
        canonical_root,
        "Package resources",
        ctx,
    ) {
        resource_dirs.push(r);
    }
    if let Some(r) = resolve_support_dir(
        &script_root.join("resources"),
        canonical_root,
        "Shared resources",
        ctx,
    ) {
        resource_dirs.push(r);
    }

    ctx.candidates.push(DiscoveredAddon {
        id,
        name,
        entry: canonical_entry,
        script_root: script_root.to_path_buf(),
        package_root: package_root.to_path_buf(),
        module_dirs: deduplicate_dirs(module_dirs),
        resource_dirs: deduplicate_dirs(resource_dirs),
        api: Some("eqoa/1".to_string()),
        capabilities_declared,
        requested_capabilities,
        extensions,
        initially_enabled,
        mods_root: Some(canonical_root.to_path_buf()),
    });
}

/// A folder with a `<name>.lua`, `main.lua` or `init.lua` and no `mod.json` is a legacy add-on. It is listed
/// with its reason, not run.
fn parse_legacy_package(package_root: &Path, dir_name: &str, ctx: &mut DiscoveryCtx) {
    let has_entry = [format!("{dir_name}.lua"), "main.lua".to_string(), "init.lua".to_string()]
        .iter()
        .any(|name| package_root.join(name).is_file());
    if has_entry {
        ctx.add_diagnostic(package_root.to_path_buf(), LEGACY_STYLE_REASON);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("eqoa_test_{}_{}", name, std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A script or folder that is not a mod (no `mod.json`: a loose `.lua`, a folder with `<name>.lua`, `main.lua`
    /// or `init.lua`, or the old `<folder>/scripts/` layout) is not loaded, and each is listed with the same reason, so
    /// it does not vanish from the mods window. Control: a `mod.json` mod beside them loads with no diagnostic, and a
    /// folder with no script in it says nothing.
    #[test]
    fn host_style_scripts_and_folders_are_listed_with_their_reason_and_not_loaded() {
        let temp = TempDir::new("host_style_reason");
        let root = temp.path();
        fs::write(root.join("loose.lua"), "-- loose").unwrap();
        for (dir, file) in [("named", "named.lua"), ("mainy", "main.lua"), ("inity", "init.lua")] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join(file), "-- bare").unwrap();
        }
        fs::create_dir_all(root.join("Tree").join("scripts").join("pack")).unwrap();
        fs::write(root.join("Tree").join("scripts").join("pack").join("pack.lua"), "-- old layout").unwrap();
        fs::create_dir_all(root.join("empty")).unwrap();
        fs::create_dir_all(root.join("real")).unwrap();
        fs::write(root.join("real").join("main.lua"), "-- native").unwrap();
        fs::write(
            root.join("real").join("mod.json"),
            r#"{"schema_version":1,"api":"eqoa/1","id":"real","entry":"main.lua"}"#,
        )
        .unwrap();

        let disc = discover(root);
        let ids: Vec<&str> = disc.addons.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["real"], "only the mod.json mod loads");
        let mut listed: Vec<String> = disc
            .diagnostics
            .iter()
            .filter(|d| d.message == LEGACY_STYLE_REASON)
            .map(|d| d.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        listed.sort();
        assert_eq!(listed, ["Tree", "inity", "loose.lua", "mainy", "named"]);
        assert_eq!(
            LEGACY_STYLE_REASON,
            "Not a mod: it has no mod.json. This client runs eqoa/1 mods only."
        );
        assert!(
            !disc.diagnostics.iter().any(|d| {
                let name = d.path.file_name().unwrap().to_string_lossy();
                name == "real" || name == "empty"
            }),
            "the mod and the empty folder carry no diagnostic: {:?}",
            disc.diagnostics
        );
    }

    /// A manifest asks for what a build's layers may not bring: a window to replace, an action, the window
    /// takeover, the waypoint. With no layer behind them each is refused; with this build's lists the same asks
    /// are honoured (the control), and a name no layer knows stays refused either way.
    #[test]
    fn a_manifest_that_asks_for_what_the_build_cannot_honour_is_refused() {
        let caps = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let none: &[fn(&str) -> bool] = &[];
        let nothing_registered = |_: &str| false;
        let all_registered = crate::modhost::api::registers;
        for ask in ["eqoa.actions.chat", "eqoa.actions.*", "eqoa.windows.takeover", "eqoa.map.waypoint", "eqoa.windows.session", "eqoa.windows.focus", "eqoa.imgui"] {
            assert_eq!(unhonoured_capability(&caps(&[ask]), none, &nothing_registered), Some(ask), "{ask}: no layer, refused");
            assert_eq!(unhonoured_capability(&caps(&[ask]), ACTORS, &all_registered), None, "control: {ask} is honoured by this build");
        }
        // a name of the API with no layer behind it is refused too (the cut's case: the table has no such row), and
        // honoured where the API registers it
        for ask in ["eqoa.hud.hide", "eqoa.map.view", "eqoa.windows.get", "eqoa.player.get"] {
            assert_eq!(unhonoured_capability(&caps(&[ask]), ACTORS, &nothing_registered), Some(ask), "{ask}: not registered, refused");
            assert_eq!(unhonoured_capability(&caps(&[ask]), ACTORS, &all_registered), None, "control: {ask} is registered");
        }
        assert!(crate::modhost::api::registers("eqoa.player.get") && !crate::modhost::api::registers("eqoa.player.nope"));
        // a capability outside the API's namespace is never refused
        assert_eq!(unhonoured_capability(&caps(&["hud", "combat", "large_data"]), none, &nothing_registered), None);
        assert!(!replace_honoured("bank", &[none]) && !replace_honoured("hud.target", &[none]));
        assert!(replace_honoured("bank", &[WINDOW_KINDS, HUD_KINDS]) && replace_honoured("hud.target", &[WINDOW_KINDS, HUD_KINDS]), "control");
        assert!(!replace_honoured("no_such_window", &[WINDOW_KINDS, HUD_KINDS]), "an unknown window is refused with the layers too");
        // the real discovery: a mod that asks for an action is listed (this build brings the actions)
        let temp = TempDir::new("honoured_caps");
        let pkg = temp.path().join("acts");
        fs::create_dir(&pkg).unwrap();
        fs::write(pkg.join("main.lua"), "-- fixture").unwrap();
        let manifest = serde_json::json!({
            "schema_version": 1, "api": "eqoa/1", "id": "acts", "entry": "main.lua",
            "capabilities": ["eqoa.actions.chat"]
        });
        fs::write(pkg.join("mod.json"), manifest.to_string()).unwrap();
        let found = discover(temp.path());
        assert_eq!(found.addons.len(), 1, "{:?}", found.diagnostics);
    }

    #[test]
    fn manifest_declares_full_takeover_for_the_named_window_only() {
        let temp = TempDir::new("r7c_replaces");
        let pkg = temp.path().join("replacement");
        fs::create_dir(&pkg).unwrap();
        fs::write(pkg.join("main.lua"), "-- fixture").unwrap();
        let manifest = serde_json::json!({
            "schema_version": 1, "api": "eqoa/1",
            "id": "replacement", "entry": "main.lua",
            "capabilities": ["eqoa.windows.takeover"],
            "replaces": ["bank", "bank", "hud.target"]
        });
        fs::write(pkg.join("mod.json"), manifest.to_string()).unwrap();
        crate::modhost::fixture::eqoa1(&temp.path());
        let discovered = discover(temp.path());
        assert!(discovered.diagnostics.is_empty());
        let addon = &discovered.addons[0];
        assert_eq!(addon.extensions.replaces, ["bank", "hud.target"]);
        let host = crate::modhost::vm::host::Host::for_addon(addon).unwrap();
        host.execute(
            r#"
            assert(eqoa.windows.takeover('bank', {scope='all'}))
            local ok, err = eqoa.windows.takeover('merchant', {scope='all'})
            assert(ok == nil and err.code == 'not_declared' and not eqoa.windows.taken('merchant'))
            assert(eqoa.windows.release('bank'))
        "#,
        )
        .unwrap();
        for invalid in [serde_json::json!("bank"), serde_json::json!(["../bank"])] {
            let mut bad = manifest.clone();
            bad["replaces"] = invalid;
            fs::write(pkg.join("mod.json"), bad.to_string()).unwrap();
            crate::modhost::fixture::eqoa1(&temp.path());
            let discovered = discover(temp.path());
            assert!(discovered.addons.is_empty());
            assert!(discovered.diagnostics[0].message.contains("replaces"));
        }
    }

    #[test]
    fn manifest_rejects_invalid_shares_commands_and_permissions() {
        let temp = TempDir::new("r4b_manifest");
        let pkg = temp.path().join("journal");
        fs::create_dir_all(&pkg).unwrap();
        fs::write(pkg.join("main.lua"), "-- fixture").unwrap();
        let base = serde_json::json!({"schema_version":1,"api":"eqoa/1",
            "id":"journal","entry":"main.lua","shares":["data/journal.json"],
            "commands":["import_journal"],"permissions":["import","export"]});
        fs::write(pkg.join("mod.json"), base.to_string()).unwrap();
        assert_eq!(discover(temp.path()).addons.len(), 1);
        for (field, value) in [
            ("shares", serde_json::json!(["../secret.json"])),
            ("shares", serde_json::json!(["resources/private.json"])),
            ("shares", serde_json::json!(["data/a:stream"])),
            ("commands", serde_json::json!([""])),
            ("permissions", serde_json::json!(["filesystem"])),
            ("permissions", serde_json::json!("import")),
        ] {
            let mut bad = base.clone();
            bad[field] = value;
            fs::write(pkg.join("mod.json"), bad.to_string()).unwrap();
            let result = discover(temp.path());
            assert!(result.addons.is_empty(), "accepted invalid {field}");
            assert!(result.diagnostics.iter().any(|d| d.message.contains(field)));
        }
    }

    #[test]
    fn addon_discovery_missing_root_returns_diagnostic() {
        let temp = TempDir::new("missing_root");
        let non_existent = temp.path().join("does_not_exist");
        let discovery = discover(&non_existent);
        assert!(discovery.addons.is_empty());
        assert_eq!(discovery.diagnostics.len(), 1);
        assert!(
            discovery.diagnostics[0].message.contains("not exist")
                || discovery.diagnostics[0].message.contains("missing")
        );
    }



    #[test]
    fn addon_discovery_native_manifest_success_and_companion_skip() {
        let temp = TempDir::new("manifests");
        let root = temp.path();

        // Valid native manifest
        let native_dir = root.join("native_mod");
        fs::create_dir_all(&native_dir).unwrap();
        fs::write(native_dir.join("entry.lua"), "-- entry").unwrap();
        fs::write(
            native_dir.join("mod.json"),
            r#"{
                "schema_version": 1,
                "api": "eqoa/1",
                "id": "native_one",
                "name": "Native One Mod",
                "entry": "entry.lua",
                "capabilities": ["hud", "combat"],
                "enabled": true
            }"#,
        )
        .unwrap();

        // Another tool's manifest (a command, no entry) -> skipped cleanly
        let companion_dir = root.join("eqoa_parser");
        fs::create_dir_all(&companion_dir).unwrap();
        fs::write(
            companion_dir.join("mod.json"),
            r#"{
                "id": "eqoa_parser",
                "name": "EQOA Combat Parser",
                "command": "python",
                "args": ["-m", "eqoa_parser"]
            }"#,
        )
        .unwrap();

        let disc = discover(root);
        assert!(
            disc.diagnostics.is_empty(),
            "diagnostics: {:?}",
            disc.diagnostics
        );
        assert_eq!(disc.addons.len(), 1);
        let addon = &disc.addons[0];
        assert_eq!(addon.id, "native_one");
        assert_eq!(addon.name, "Native One Mod");
        assert_eq!(addon.api.as_deref(), Some("eqoa/1"));
        assert_eq!(addon.requested_capabilities, vec!["hud", "combat"]);
        assert!(addon.initially_enabled);
    }

    #[test]
    fn addon_discovery_manifest_diagnostics_and_path_traversal() {
        let temp = TempDir::new("manifest_errors");
        let root = temp.path();

        // 1. Malformed JSON
        let bad_json = root.join("bad_json");
        fs::create_dir_all(&bad_json).unwrap();
        fs::write(bad_json.join("mod.json"), "{ invalid json").unwrap();

        // 2. Unsupported schema_version
        let bad_schema = root.join("bad_schema");
        fs::create_dir_all(&bad_schema).unwrap();
        fs::write(
            bad_schema.join("mod.json"),
            r#"{"schema_version": 2, "api": "eqoa/1", "id": "bad2", "entry": "e.lua"}"#,
        )
        .unwrap();

        // 3. Path traversal entry
        let bad_path = root.join("bad_path");
        fs::create_dir_all(&bad_path).unwrap();
        fs::write(
            bad_path.join("mod.json"),
            r#"{"schema_version": 1, "api": "eqoa/1", "id": "bad3", "entry": "../outside.lua"}"#,
        )
        .unwrap();

        // 4. Valid neighbor
        fs::write(root.join("good_neighbor.lua"), "-- good").unwrap();

        crate::modhost::fixture::eqoa1(&root);
        let disc = discover(root);
        assert_eq!(disc.addons.len(), 1);
        assert_eq!(disc.addons[0].id, "good_neighbor");
        assert_eq!(disc.diagnostics.len(), 3);
    }

    #[test]
    fn addon_discovery_duplicate_ids_excluded() {
        let temp = TempDir::new("duplicates");
        let root = temp.path();

        // Duplicate case-insensitive IDs in two folders
        for (folder, id) in [("one", "test_mod"), ("two", "Test_Mod"), ("unique_mod", "unique_mod")] {
            let pkg = root.join(folder);
            fs::create_dir_all(&pkg).unwrap();
            fs::write(pkg.join("main.lua"), "-- mod").unwrap();
            fs::write(
                pkg.join("mod.json"),
                serde_json::json!({"schema_version": 1, "api": "eqoa/1", "id": id, "name": id, "entry": "main.lua"})
                    .to_string(),
            )
            .unwrap();
        }

        let disc = discover(root);
        assert_eq!(disc.addons.len(), 1);
        assert_eq!(disc.addons[0].id, "unique_mod");
        // Both colliding candidates reported as diagnostics
        assert_eq!(disc.diagnostics.len(), 2);
        assert!(
            disc.diagnostics
                .iter()
                .all(|d| d.message.contains("Duplicate") || d.message.contains("collision"))
        );
    }

    fn create_dir_symlink(src: &Path, dst: &Path) -> std::io::Result<()> {
        #[cfg(windows)]
        {
            std::os::windows::fs::symlink_dir(src, dst)
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(src, dst)
        }
        #[cfg(not(any(windows, unix)))]
        {
            Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "unsupported",
            ))
        }
    }

    fn is_privilege_error(err: &std::io::Error) -> bool {
        err.kind() == std::io::ErrorKind::PermissionDenied || err.raw_os_error() == Some(1314)
    }

    #[test]
    fn addon_discovery_dangling_and_escaping_support_dirs_emit_diagnostics() {
        let temp = TempDir::new("dangling_support");
        let root = temp.path();

        // Target directory outside root
        let outside = TempDir::new("outside_target");
        let outside_dir = outside.path().join("outside_modules");
        fs::create_dir_all(&outside_dir).unwrap();

        let pkg = root.join("escaping_pkg");
        fs::create_dir_all(&pkg).unwrap();
        fs::write(pkg.join("escaping_pkg.lua"), "-- script").unwrap();

        // 1. Symlinked modules escaping root
        if let Err(e) = create_dir_symlink(&outside_dir, &pkg.join("modules")) {
            if is_privilege_error(&e) {
                eprintln!("SKIP symlink test: privilege not held ({e})");
                return;
            }
            panic!("symlink_dir failed: {e}");
        }

        // 2. Dangling symlink for resources
        let nonexistent = root.join("nonexistent_target");
        if let Err(e) = create_dir_symlink(&nonexistent, &pkg.join("resources")) {
            if is_privilege_error(&e) {
                eprintln!("SKIP symlink test: privilege not held ({e})");
                return;
            }
            panic!("symlink_dir failed: {e}");
        }

        // 3. Valid neighbor
        fs::write(root.join("valid_neighbor.lua"), "-- valid").unwrap();

        crate::modhost::fixture::eqoa1(&root);
        let disc = discover(root);
        assert_eq!(disc.addons.len(), 2); // Both addons discovered, but escaping/dangling dirs omitted from dirs list
        let escaping_addon = disc.addons.iter().find(|a| a.id == "escaping_pkg").unwrap();
        assert!(
            escaping_addon.module_dirs.is_empty(),
            "escaping module dir must not be accepted"
        );
        assert!(
            escaping_addon.resource_dirs.is_empty(),
            "dangling resource dir must not be accepted"
        );

        // Diagnostics emitted for escaping modules and dangling resources
        assert!(
            disc.diagnostics.len() >= 2,
            "expected diagnostics for escaping and dangling symlinks, got: {:?}",
            disc.diagnostics
        );
        assert!(
            disc.diagnostics
                .iter()
                .any(|d| d.message.contains("escapes") || d.message.contains("symlink"))
        );
        assert!(
            disc.diagnostics
                .iter()
                .any(|d| d.message.contains("Failed to resolve")
                    || d.message.contains("canonicalize")
                    || d.message.contains("dangling")
                    || d.message.contains("unreadable"))
        );
    }




    #[test]

    fn addon_discovery_manifest_schema_type_and_absolute_path_failures() {
        let temp = TempDir::new("schema_type_failures");
        let root = temp.path();

        // 1. Invalid schema_version string
        let p1 = root.join("bad_schema_str");
        fs::create_dir_all(&p1).unwrap();
        fs::write(p1.join("mod.json"), r#"{"schema_version": "1", "api": "eqoa/1", "id": "p1", "entry": "e.lua"}"#).unwrap();

        // 2. The old key for the schema version
        let p2 = root.join("old_schema_key");
        fs::create_dir_all(&p2).unwrap();
        fs::write(p2.join("mod.json"), r#"{"schemaVersion": 1, "api": "eqoa/1", "id": "p2", "entry": "e.lua"}"#).unwrap();

        // 3. The old `runtime` key
        let p3 = root.join("old_runtime_key");
        fs::create_dir_all(&p3).unwrap();
        fs::write(p3.join("mod.json"), r#"{"schema_version": 1, "runtime": "lua", "api": "eqoa/1", "id": "p3", "entry": "e.lua"}"#).unwrap();

        // 4. Invalid API string
        let p4 = root.join("bad_api");
        fs::create_dir_all(&p4).unwrap();
        fs::write(p4.join("mod.json"), r#"{"schema_version": 1, "api": "eqoa/2", "id": "p4", "entry": "e.lua"}"#).unwrap();

        // 5. Invalid capabilities (non-string element)
        let p5 = root.join("bad_caps");
        fs::create_dir_all(&p5).unwrap();
        fs::write(p5.join("entry.lua"), "-- e").unwrap();
        fs::write(p5.join("mod.json"), r#"{"schema_version": 1, "api": "eqoa/1", "id": "p5", "entry": "entry.lua", "capabilities": [123]}"#).unwrap();

        // 6. Invalid native ID characters (spaces not allowed in native manifest ID)
        let p6 = root.join("bad_id");
        fs::create_dir_all(&p6).unwrap();
        fs::write(p6.join("entry.lua"), "-- e").unwrap();
        fs::write(p6.join("mod.json"), r#"{"schema_version": 1, "api": "eqoa/1", "id": "bad id with spaces", "entry": "entry.lua"}"#).unwrap();

        // 7. Windows drive path entry
        let p7 = root.join("bad_drive_path");
        fs::create_dir_all(&p7).unwrap();
        fs::write(p7.join("mod.json"), r#"{"schema_version": 1, "api": "eqoa/1", "id": "p7", "entry": "C:\\bad.lua"}"#).unwrap();

        // 8. UNC path entry
        let p8 = root.join("bad_unc_path");
        fs::create_dir_all(&p8).unwrap();
        fs::write(p8.join("mod.json"), r#"{"schema_version": 1, "api": "eqoa/1", "id": "p8", "entry": "\\\\server\\bad.lua"}"#).unwrap();

        // Valid neighbor survives
        fs::write(root.join("survivor.lua"), "-- survivor").unwrap();

        crate::modhost::fixture::eqoa1(&root);
        let disc = discover(root);
        assert_eq!(disc.addons.len(), 1);
        assert_eq!(disc.addons[0].id, "survivor");
        assert_eq!(disc.diagnostics.len(), 8);
    }

    #[test]
    fn addon_discovery_hidden_and_support_dirs_skipped() {
        let temp = TempDir::new("hidden_dirs");
        let root = temp.path();

        // Dot-prefixed hidden directories
        let dot_git = root.join(".git");
        fs::create_dir_all(&dot_git).unwrap();
        fs::write(dot_git.join(".git.lua"), "-- git").unwrap();

        let dot_hidden = root.join(".hidden_addon");
        fs::create_dir_all(&dot_hidden).unwrap();
        fs::write(dot_hidden.join("main.lua"), "-- hidden").unwrap();

        // Support dirs
        let mods_dir = root.join("modules");
        fs::create_dir_all(&mods_dir).unwrap();
        fs::write(mods_dir.join("helper.lua"), "-- helper").unwrap();

        let res_dir = root.join("resources");
        fs::create_dir_all(&res_dir).unwrap();
        fs::write(res_dir.join("main.lua"), "-- res").unwrap();

        let prof_dir = root.join("profiles");
        fs::create_dir_all(&prof_dir).unwrap();
        fs::write(prof_dir.join("init.lua"), "-- profile").unwrap();

        let disc = discover(root);
        assert!(disc.addons.is_empty());
        assert!(disc.diagnostics.is_empty());
    }
    /// A manifest that uses a key an earlier client read is refused with a diagnostic that names the key and what to do,
    /// not read as if the key were still there: `schemaVersion`, `runtime` and `entryMode`. The control: the same manifest
    /// without those keys (with `schema_version`) loads. A `manifest.json` is not a manifest at all: the folder is a
    /// script folder with no `mod.json`, listed as not a mod.
    #[test]
    fn a_manifest_with_an_old_key_is_refused_saying_what_to_do_and_manifest_json_is_not_read() {
        let temp = TempDir::new("old_manifest_keys");
        let pkg = temp.path().join("example");
        fs::create_dir_all(&pkg).unwrap();
        fs::write(pkg.join("main.lua"), "-- entry").unwrap();
        let base = serde_json::json!({"schema_version":1,"api":"eqoa/1","id":"example","entry":"main.lua"});
        for (key, value, says) in [
            ("schemaVersion", serde_json::json!(1), "it is now 'schema_version'"),
            ("runtime", serde_json::json!("lua"), "every mod is Lua"),
            ("entryMode", serde_json::json!("once"), "a mod's entry runs once"),
            ("entryMode", serde_json::json!("frame"), "a mod's entry runs once"),
        ] {
            let mut manifest = base.clone();
            manifest[key] = value;
            if key == "schemaVersion" {
                manifest.as_object_mut().unwrap().remove("schema_version");
            }
            fs::write(pkg.join("mod.json"), manifest.to_string()).unwrap();
            crate::modhost::fixture::eqoa1(&temp.path());
            let found = discover(temp.path());
            assert!(found.addons.is_empty(), "{key}: an old key rejects the package");
            assert!(
                found.diagnostics.iter().any(|d| d.message.contains(&format!("'{key}'")) && d.message.contains(says)),
                "{key}: the diagnostic names the key and what to do: {:?}",
                found.diagnostics
            );
        }
        // control: the manifest in its present shape loads, with no diagnostic
        fs::write(pkg.join("mod.json"), base.to_string()).unwrap();
        crate::modhost::fixture::eqoa1(&temp.path());
        let found = discover(temp.path());
        assert_eq!(found.addons.len(), 1);
        assert!(found.diagnostics.is_empty(), "{:?}", found.diagnostics);
        // a `manifest.json` is no manifest: the folder is listed as not a mod
        fs::remove_file(pkg.join("mod.json")).unwrap();
        fs::write(pkg.join("manifest.json"), base.to_string()).unwrap();
        let found = discover(temp.path());
        assert!(found.addons.is_empty(), "manifest.json is not read");
        assert!(found.diagnostics.iter().any(|d| d.message == LEGACY_STYLE_REASON), "{:?}", found.diagnostics);
    }
}
