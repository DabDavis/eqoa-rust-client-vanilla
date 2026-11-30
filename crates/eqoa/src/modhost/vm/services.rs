//! The host's services table: the functions the host installs into a mod's Lua state for its own use (texture, font and
//! sound loading, the callbacks `eqoa.settings` and the manager call, the log, the mod's two paths). It is a registry
//! table of the Lua state, not a global: a mod's Lua cannot see it, and `eqoa.textures`, `eqoa.fonts`, `eqoa.sound` and
//! `eqoa.settings` fetch their functions back from it by the keys below. (It was the global `legacy UI` of the
//! Legacy compatibility layer until that layer left, 2026-11-29.)
use mlua::{Lua, Result, Table};

const REGISTRY_KEY: &str = "eqoa_services";

pub(crate) const LOG: &str = "log";
pub(crate) const CALLBACK_TYPE: &str = "callback_type";
pub(crate) const REGISTER_CALLBACK: &str = "register_callback";
pub(crate) const LOAD_FONT: &str = "load_font";
pub(crate) const LOAD_TEXTURE: &str = "load_texture";
pub(crate) const RELEASE_TEXTURE: &str = "release_texture";
pub(crate) const CREATE_TEXTURE_FROM_MEMORY: &str = "create_texture_from_memory";
pub(crate) const GRAPHICS: &str = "graphics";
pub(crate) const CREATE_TEXTURE_FROM_FILE: &str = "create_texture_from_file";
pub(crate) const LOAD_SOUND: &str = "load_sound";
pub(crate) const PLAY_SOUND: &str = "play_sound";
pub(crate) const STOP_SOUND: &str = "stop_sound";
pub(crate) const IS_SOUND_PLAYING: &str = "is_sound_playing";
pub(crate) const SET_SOUND_VOLUME: &str = "set_sound_volume";
pub(crate) const RELEASE_SOUND: &str = "release_sound";
pub(crate) const SCRIPTS_PATH: &str = "scripts_path";
pub(crate) const RESOURCES_PATH: &str = "resources_path";

/// Makes the table for `lua` and keeps it in the state's registry.
pub(crate) fn create(lua: &Lua) -> Result<Table> {
    let table = lua.create_table()?;
    lua.set_named_registry_value(REGISTRY_KEY, table.clone())?;
    Ok(table)
}

/// The state's services table.
pub(crate) fn get(lua: &Lua) -> Result<Table> {
    lua.named_registry_value(REGISTRY_KEY)
}

#[cfg(test)]
thread_local! {
    /// Whether a test state also gets the test-only global `SERVICES` (the services table itself), so the host tests
    /// written in Lua can reach the functions the host installs. A mod's Lua never has it: `TestGlobal::off` turns it off
    /// for a test (and puts it back when dropped).
    static TEST_GLOBAL: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Turns the test-only global off for the thread until dropped.
#[cfg(test)]
pub(crate) struct TestGlobalOff;
#[cfg(test)]
impl TestGlobalOff {
    pub(crate) fn new() -> Self {
        TEST_GLOBAL.with(|c| c.set(false));
        Self
    }
}
#[cfg(test)]
impl Drop for TestGlobalOff {
    fn drop(&mut self) {
        TEST_GLOBAL.with(|c| c.set(true));
    }
}

/// Test states only: the global `SERVICES`, the services table.
#[cfg(test)]
pub(crate) fn test_global(lua: &Lua) -> Result<()> {
    if TEST_GLOBAL.with(std::cell::Cell::get) {
        lua.globals().set("SERVICES", get(lua)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modhost::vm::discovery::discover;
    use crate::modhost::vm::host::Host;

    fn mod_host(name: &str) -> Host {
        let root = std::env::temp_dir().join(format!("eqoa_services_{name}_{}", std::process::id()));
        let dir = root.join("fixture");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.lua"), "-- fixture").unwrap();
        std::fs::write(
            dir.join("mod.json"),
            r#"{"schemaVersion":1,"runtime":"lua","api":"eqoa/1","id":"fixture","entry":"main.lua"}"#,
        )
        .unwrap();
        Host::for_addon(&discover(&root).addons[0]).unwrap()
    }

    /// A mod's Lua state has no global `legacy UI` and no global at all that holds the services (the probe looks for any
    /// global table that has `register_callback` or `load_texture`): the table is a registry table the host reads
    /// back from. Control: with the test-only global on, the same probe finds it (so the probe can see a global).
    #[test]
    fn no_global_services_table_in_a_mods_lua_state() {
        const PROBE: &str = r#"
            local found = {}
            for k, v in pairs(_G) do
                if k == 'legacy UI' then found[#found + 1] = k end
                if type(v) == 'table' and (rawget(v, 'register_callback') ~= nil or rawget(v, 'load_texture') ~= nil) then
                    found[#found + 1] = tostring(k)
                end
            end
            table.sort(found)
            return table.concat(found, ',')
        "#;
        {
            let _off = TestGlobalOff::new();
            let host = mod_host("none");
            let found: String = host.lua.load(PROBE).eval().unwrap();
            assert_eq!(found, "", "no global legacy UI, and no global holding the services");
            let services = get(&host.lua).unwrap();
            for key in [LOG, CALLBACK_TYPE, REGISTER_CALLBACK, SCRIPTS_PATH, RESOURCES_PATH] {
                assert!(!services.get::<mlua::Value>(key).unwrap().is_nil(), "{key} is in the registry table");
            }
            assert!(services.get::<mlua::Value>("RegisterCallback").unwrap().is_nil(), "no legacy-style key");
        }
        let host = mod_host("control");
        let found: String = host.lua.load(PROBE).eval().unwrap();
        assert_eq!(found, "SERVICES", "control: the probe finds the test-only global");
    }
}
