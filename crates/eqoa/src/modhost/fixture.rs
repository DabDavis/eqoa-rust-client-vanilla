//! The one test helper that makes a folder of Lua files a mod this client runs: it writes the `mod.json` next to the
//! entry script (`<name>.lua`, `main.lua` or `init.lua`, in that order), id and name the folder's name. Host tests used
//! to put bare script folders in a mods folder (the legacy layout, which is not read any more); they call
//! `eqoa1(root)` after writing their files and before `discover(root)`.
use std::{fs, path::Path};

fn entry_of(dir: &Path, name: &str) -> Option<String> {
    [format!("{name}.lua"), "main.lua".to_string(), "init.lua".to_string()]
        .into_iter()
        .find(|file| dir.join(file).is_file())
}

/// Writes `mod.json` in `dir` (id and name: the folder's name; api `eqoa/1`; entry: the script found); false when
/// the folder has no entry script or already has a manifest.
pub(crate) fn write_mod_json(dir: &Path) -> bool {
    let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let manifest = dir.join("mod.json");
    if manifest.exists() {
        return false;
    }
    let Some(entry) = entry_of(dir, &name) else {
        return false;
    };
    let json = serde_json::json!({
        "schema_version": 1, "api": "eqoa/1", "id": name, "name": name, "entry": entry,
    });
    fs::write(manifest, serde_json::to_vec(&json).unwrap()).unwrap();
    true
}

/// Makes every script folder directly under `root` a mod (see `write_mod_json`), and every loose `<name>.lua` there a
/// mod in a folder of its own (`<name>/<name>.lua`: a loose script is not a mod). Support folders
/// (`modules`, `resources`, `profiles`, and names starting with a dot) are left alone.
pub(crate) fn eqoa1(root: &Path) {
    let Ok(read) = fs::read_dir(root) else { return };
    let entries: Vec<_> = read.flatten().collect();
    for entry in &entries {
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|e| e == "lua") {
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            let dir = root.join(&stem);
            fs::create_dir_all(&dir).unwrap();
            fs::rename(&path, dir.join(format!("{stem}.lua"))).unwrap();
        }
    }
    let Ok(read) = fs::read_dir(root) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if path.is_dir() && !name.starts_with('.') && !["modules", "resources", "profiles"].contains(&name.as_str()) {
            write_mod_json(&path);
        }
    }
}

/// A fixture mod's `main.lua` for a script written to run once per frame (a mod's entry runs once now): its body runs in each
/// render. A body that registers a callback (`SERVICES.register_callback`, `eqoa.settings.on_save`) also runs at the entry,
/// where the manager delivers the load, and that run replaces the first render's. A script that registers its own handlers
/// (`eqoa.events.on(`) is a mod of the once-only kind already and is left as it is. The manifest needs the `eqoa.events.on`
/// capability.
pub(crate) fn per_frame_main(source: &str) -> String {
    if source.contains("eqoa.events.on(") {
        source.to_string()
    } else if source.contains("register_callback") || source.contains("settings.on_") {
        format!("local function body()\n{source}\nend\nbody()\nlocal first = true\neqoa.events.on('render', function() if first then first = false return end body() end)")
    } else {
        format!("eqoa.events.on('render', function()\n{source}\nend)")
    }
}
