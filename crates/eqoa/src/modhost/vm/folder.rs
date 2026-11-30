//! The player's mods folder: beside the executable, made on first use with a short note of its own. A build
//! that ships mods installs them (and a fuller note) before the host starts.
use std::fs;
use std::path::{Path, PathBuf};

const README: &str = "Put each mod in its own folder here, with a mod.json beside its main.lua.\nMods run only when you enable them in the mod manager.\n";

/// Native mods always live beside the executable, even before the folder exists.
pub(crate) fn mods_dir() -> PathBuf {
    match std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| native_mods_dir(&exe)) {
        Ok(path) => path,
        Err(error) => {
            crate::say(&format!("Cannot locate the client mods folder: {error}"));
            // An exceptional executable lookup failure must not select cwd assets. Use an explicit private
            // fallback and show the error.
            std::env::temp_dir().join("eqoa-mods-unavailable")
        }
    }
}

pub(crate) fn native_mods_dir(executable: &Path) -> Result<PathBuf, String> {
    if !executable.is_absolute() {
        return Err("executable path must be absolute".into());
    }
    let beside = executable.parent().ok_or("executable has no parent")?.join("mods");
    Ok(beside)
}

/// Makes the folder when it is missing, with a note inside only when it was just made. Once a run; a
/// failure is said and ignored.
pub(crate) fn create() {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    create_at(&mods_dir());
}

pub(crate) fn create_at(dir: &Path) {
    if dir.exists() {
        return;
    }
    match fs::create_dir_all(dir) {
        Ok(()) => {
            let readme = dir.join("README.txt");
            if !readme.exists() {
                if let Err(e) = fs::write(&readme, README) {
                    crate::say(&format!("Could not write mods/README.txt: {e}"));
                }
            }
        }
        Err(e) => crate::say(&format!("Could not create mods directory {}: {e}", dir.display())),
    }
}
