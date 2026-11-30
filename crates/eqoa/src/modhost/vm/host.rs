pub const INSTRUCTION_BUDGET: u32 = 4_000_000;

use crate::modhost::vm::discovery::DiscoveredAddon;
use mlua::chunk::ChunkMode;
use mlua::{Function, HookTriggers, Lua, Result, StdLib, Table, Value, VmState};
use std::collections::HashMap;
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};

#[derive(Clone, Copy, Default)]
pub(crate) struct Snapshot {
    pub capture_pending: bool,
    pub character: Option<crate::modhost::profiles::CharacterSnapshot>,
    pub in_game: bool,
    pub start_menu: bool,
    pub ui_mode: u32,
    pub ui_busy: bool,
    pub health: crate::modhost::ui::claims::HealthSnapshot,
}
impl Snapshot {
    pub fn managed(mut self) -> Self {
        if !self.in_game {
            self.health = crate::modhost::ui::claims::HealthSnapshot::unavailable();
        }
        self.in_game &= self.health.is_available();
        self
    }
}

pub(crate) struct Host {
    pub lua: Lua,
    pub snapshot: Rc<Cell<Snapshot>>,
    remaining: Rc<Cell<u32>>,
    fatal: Rc<Cell<bool>>,
    iteration_active: Cell<bool>,
    addon: Option<DiscoveredAddon>,
    host_registry: Rc<RefCell<HashMap<String, Value>>>,
}

impl Drop for Host {
    fn drop(&mut self) {
        crate::modhost::api::events::clear(self);
        for error in crate::modhost::vm::file_io::close_all(&self.lua) {
            eprintln!("{error}");
        }
    }
}

struct BaseHost {
    lua: Lua,
    snapshot: Rc<Cell<Snapshot>>,
    bit: Table,
    clean_os: Table,
    remaining: Rc<Cell<u32>>,
    fatal: Rc<Cell<bool>>,
}

fn create_base_host() -> Result<BaseHost> {
    let lua = Lua::new_with(
        StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::PACKAGE | StdLib::OS,
        Default::default(),
    )?;
    lua.set_memory_limit(8 * 1024 * 1024)?;
    crate::modhost::api::init_session(&lua);

    // Extract original pcall before modifying globals
    let orig_pcall: Function = lua.globals().get("pcall")?;

    // Deliberately constrained spike: strip dangerous functions and coroutine
    for key in [
        "dofile",
        "loadfile",
        "load",
        "loadstring",
        "xpcall",
        "collectgarbage",
        "coroutine",
    ] {
        lua.globals().set(key, Value::Nil)?;
    }
    let package: Table = lua.globals().get("package")?;
    package.set("loadlib", Value::Nil)?;
    package.set("loaders", lua.create_table()?)?;
    let package_loaded: Table = package.get("loaded")?;
    package_loaded.set("coroutine", Value::Nil)?;

    // Extract clean os whitelist (clock, date) and remove dangerous functions
    let os_orig: Table = lua.globals().get("os")?;
    let clock_fn = wall_clock(&lua, os_orig.get("clock")?)?;
    let date_fn: Function = os_orig.get("date")?;
    let clean_os = lua.create_table()?;
    clean_os.set("clock", clock_fn)?;
    clean_os.set("date", date_fn)?;
    lua.globals().set("os", clean_os.clone())?;
    package_loaded.set("os", clean_os.clone())?;

    // Native bit module table
    let bit_table = crate::modhost::vm::bit::create_module(&lua)?;
    package_loaded.set("bit", bit_table.clone())?;

    let snapshot = Rc::new(Cell::new(Snapshot::default()));
    lua.set_named_registry_value("eqoa_callbacks", lua.create_table()?)?;
    let legacy = crate::modhost::vm::services::create(&lua)?;
    lua.set_named_registry_value("eqoa_log", lua.create_table()?)?;
    legacy.set(
        crate::modhost::vm::services::LOG,
        lua.create_function(|lua, (level, message): (i32, String)| {
            let messages: Table = lua.named_registry_value("eqoa_log")?;
            if messages.raw_len() < 64 {
                let bounded: String = message.chars().take(4096).collect();
                messages.raw_push(format!("Lua log (level {level}): {bounded}"))?;
            }
            Ok(())
        })?,
    )?;
    let types = lua.create_table()?;
    for (i, name) in ["Settings", "DisableScript", "Save", "Load", "OnEject"]
        .iter()
        .enumerate()
    {
        types.set(*name, i)?;
    }
    legacy.set(crate::modhost::vm::services::CALLBACK_TYPE, types)?;
    legacy.set(
        crate::modhost::vm::services::REGISTER_CALLBACK,
        lua.create_function(|lua, (kind, callback): (i32, Function)| {
            if !(0..=4).contains(&kind) {
                return Err(mlua::Error::runtime("unknown callback type"));
            }
            lua.named_registry_value::<Table>("eqoa_callbacks")?
                .set(kind + 1, callback)
        })?,
    )?;

    let remaining = Rc::new(Cell::new(0u32));
    let fatal = Rc::new(Cell::new(false));
    let budget = remaining.clone();
    let fatal_hook = fatal.clone();
    lua.set_global_hook(
        HookTriggers::new().every_nth_instruction(1000),
        move |_, _| {
            let next = budget.get().checked_sub(1000).ok_or_else(|| {
                fatal_hook.set(true);
                mlua::Error::runtime(format!(
                    "script instruction budget exceeded: {} instructions (limit: {})",
                    INSTRUCTION_BUDGET, INSTRUCTION_BUDGET
                ))
            })?;
            budget.set(next);
            Ok(VmState::Continue)
        },
    )?;

    // Install protected pcall wrapper that rethrows if the instruction budget was exceeded
    let fatal_pcall = fatal.clone();
    let pcall_fn = lua.create_function(move |_, args: mlua::MultiValue| {
        let call_res = orig_pcall.call::<mlua::MultiValue>(args);
        if let Ok(values) = &call_res {
            if values.front() == Some(&Value::Boolean(false))
                && values.get(1).is_some_and(|v| match v {
                    Value::Error(e) => crate::modhost::api::fatal_memory(e),
                    Value::String(s) => s.to_str().is_ok_and(|s| s.as_ref() == "not enough memory"),
                    _ => false,
                })
            {
                return Err(mlua::Error::MemoryError("not enough memory".into()));
            }
        }

        if fatal_pcall.get() {
            return Err(mlua::Error::runtime(format!(
                "script instruction budget exceeded: {} instructions (limit: {})",
                INSTRUCTION_BUDGET, INSTRUCTION_BUDGET
            )));
        }
        call_res
    })?;
    lua.globals().set("pcall", pcall_fn)?;

    #[cfg(test)]
    {
        // test-only readers of the host's snapshot, for the tests that check what a callback sees
        let services = crate::modhost::vm::services::get(&lua)?;
        let state = snapshot.clone();
        services.set("test_in_game", lua.create_function(move |_, ()| Ok(i32::from(state.get().in_game)))?)?;
        let state = snapshot.clone();
        services.set("test_start_menu_open", lua.create_function(move |_, ()| Ok(i32::from(state.get().start_menu)))?)?;
        let state = snapshot.clone();
        services.set("test_max_hp", lua.create_function(move |_, ()| Ok(state.get().health.max_hp()))?)?;
    }
    #[cfg(test)]
    crate::modhost::vm::services::test_global(&lua)?;

    Ok(BaseHost {
        lua,
        snapshot,
        bit: bit_table,
        clean_os,
        remaining,
        fatal,
    })
}

impl Host {
    pub(crate) fn addon_id(&self) -> String {
        self.addon
            .as_ref()
            .map_or("test", |a| a.id.as_str())
            .to_string()
    }
    pub(crate) fn once_mode(&self) -> bool {
        self.addon
            .as_ref()
            .is_some_and(|a| a.entry_mode == crate::modhost::vm::discovery::EntryMode::Once)
    }
    pub(crate) fn requested_capabilities(&self) -> Option<&[String]> {
        self.addon
            .as_ref()
            .and_then(crate::modhost::vm::discovery::DiscoveredAddon::declared_capabilities)
    }

    /// A native `eqoa/1` package; legacy imports have no `mod.json` and so no `api`.
    pub(crate) fn native_manifest(&self) -> bool {
        self.addon.as_ref().is_some_and(|addon| addon.api.is_some())
    }

    pub(crate) fn replaced_windows(&self) -> &[String] {
        self.addon
            .as_ref()
            .map_or(&[], |addon| &addon.extensions.replaces)
    }

    #[cfg(test)]
    pub(crate) fn with_test_capabilities(caps: &[&str]) -> Result<Self> {
        let host = Self::new()?;
        crate::modhost::api::session(&host.lua).borrow_mut().capabilities =
            Some(caps.iter().map(|s| (*s).to_string()).collect());
        Ok(host)
    }
    pub fn drain_logs(&self) -> Result<Vec<String>> {
        let messages: Table = self.lua.named_registry_value("eqoa_log")?;
        let mut output = messages
            .sequence_values::<String>()
            .collect::<Result<Vec<_>>>()?;
        self.lua
            .set_named_registry_value("eqoa_log", self.lua.create_table()?)?;
        output.extend(crate::modhost::vm::file_io::drain_diagnostics(&self.lua));
        output.extend(crate::modhost::api::drain(&self.lua));
        Ok(output)
    }
    pub const INSTRUCTION_BUDGET: u32 = INSTRUCTION_BUDGET;

    #[cfg(test)]
    pub(crate) fn test_player_files(&self, pick: Option<PathBuf>, desktop: PathBuf) {
        self.lua
            .set_app_data(crate::modhost::vm::player_files::TestIo { pick, desktop });
    }
    #[cfg(test)]
    pub(crate) fn for_addon_with_files(addon: &DiscoveredAddon, data: PathBuf) -> Result<Self> {
        let host = Self::for_addon(addon)?;
        crate::modhost::vm::file_io::install(&host, addon, Some(data))?;
        Ok(host)
    }

    pub fn for_addon(addon: &DiscoveredAddon) -> Result<Self> {
        // Linux and macOS: the folders this mod's files are read from are rooted before anything is read.
        #[cfg(unix)]
        crate::modhost::vm::rooted::register_addon(addon);
        let base = create_base_host()?;
        let host_registry = Rc::new(RefCell::new(HashMap::new()));
        crate::modhost::vm::package::install_package_loader(
            &base.lua,
            addon,
            base.bit,
            base.clean_os,
            host_registry.clone(),
        )?;

        let host = Self {
            lua: base.lua,
            snapshot: base.snapshot,
            remaining: base.remaining,
            fatal: base.fatal,
            iteration_active: Cell::new(false),
            addon: Some(addon.clone()),
            host_registry,
        };
        let legacy = crate::modhost::vm::services::get(&host.lua)?;
        legacy.set(
            crate::modhost::vm::services::SCRIPTS_PATH,
            addon.script_root.to_string_lossy().replace("\\\\?\\", ""),
        )?;
        legacy.set(
            crate::modhost::vm::services::RESOURCES_PATH,
            addon
                .script_root
                .join("resources")
                .to_string_lossy()
                .replace("\\\\?\\", ""),
        )?;
        crate::modhost::vm::file_io::install(&host, addon, None)?;
        crate::modhost::api::install(&host)?;
        crate::modhost::vm::bit::install_native(&host.lua)?;
        Ok(host)
    }

    pub fn new() -> Result<Self> {
        let base = create_base_host()?;
        let host = Self {
            lua: base.lua,
            snapshot: base.snapshot,
            remaining: base.remaining,
            fatal: base.fatal,
            iteration_active: Cell::new(false),
            addon: None,
            host_registry: Rc::new(RefCell::new(HashMap::new())),
        };
        crate::modhost::api::install(&host)?;
        crate::modhost::vm::bit::install_native(&host.lua)?;
        Ok(host)
    }

    pub fn compile_addon_entry(&self, addon: &DiscoveredAddon) -> Result<Function> {
        let canon = addon.entry.canonicalize().map_err(|e| {
            mlua::Error::runtime(format!(
                "failed to canonicalize entry '{}': {e}",
                addon.entry.display()
            ))
        })?;
        if !canon.starts_with(&addon.script_root) {
            return Err(mlua::Error::runtime(format!(
                "addon entry '{}' escapes active script root",
                canon.display()
            )));
        }
        let source = crate::modhost::vm::package::read_bounded_source(&canon, 1024 * 1024)
            .map_err(mlua::Error::runtime)?;
        self.lua
            .load(&source)
            .set_name(canon.to_string_lossy().to_string())
            .set_mode(ChunkMode::Text)
            .into_function()
    }

    pub fn run_addon(&self, addon: &DiscoveredAddon) -> Result<()> {
        let func = self.compile_addon_entry(addon)?;
        self.run(&func)
    }

    pub fn register_host_module(&self, name: impl Into<String>, value: Value) -> Result<()> {
        let name = name.into();
        self.host_registry.borrow_mut().insert(name, value);
        Ok(())
    }

    pub fn has_host_module(&self, name: &str) -> bool {
        self.host_registry.borrow().contains_key(name)
    }
    pub(crate) fn registered_modules(&self) -> HashMap<String, Value> {
        self.host_registry.borrow().clone()
    }

    pub fn resolve_resource(
        &self,
        relative_path: &str,
    ) -> std::result::Result<PathBuf, crate::modhost::vm::package::ResourceError> {
        match &self.addon {
            Some(a) => crate::modhost::vm::package::resolve_resource(a, relative_path),
            None => Err(crate::modhost::vm::package::ResourceError::NotFound(
                "host was not initialized for an addon".to_string(),
            )),
        }
    }

    pub fn compile(&self, source: &str) -> Result<Function> {
        if source.len() > 1024 * 1024 {
            return Err(mlua::Error::runtime("spike source exceeds 1 MiB"));
        }
        self.lua
            .load(source)
            .set_name("spike")
            .set_mode(ChunkMode::Text)
            .into_function()
    }

    pub fn instructions_remaining(&self) -> u32 {
        self.remaining.get()
    }

    pub fn run(&self, function: &Function) -> Result<()> {
        self.run_with_budget(function, Self::INSTRUCTION_BUDGET)
    }
    pub(crate) fn begin_iteration(&self) {
        if !self.iteration_active.replace(true) {
            crate::modhost::api::events::start_iteration(&self.lua);
            self.remaining.set(Self::INSTRUCTION_BUDGET);
            self.fatal.set(false);
        }
    }
    pub(crate) fn iteration_in_progress(&self) -> bool {
        self.iteration_active.get()
    }
    pub(crate) fn end_iteration(&self) {
        self.iteration_active.set(false);
    }
    pub(crate) fn frame_entry(&self, function: &Function) -> Result<()> {
        crate::modhost::api::core::flush_deferred();
        self.begin_iteration();
        let bus = crate::modhost::api::events::bus(&self.lua);
        let initialized = bus.borrow().initialized;
        let once = bus.borrow().once_mode;
        if initialized {
            crate::modhost::api::events::dispatch(self)?;
        } else {
            crate::modhost::api::events::prime(self);
        }
        if !once || !initialized {
            let _phase = crate::modhost::api::phase(&self.lua, "entry");
            let _drawing = crate::modhost::ui::imgui::drawing(!once);
            let _gesture = (!once).then(|| {
                let vm = bus.borrow().vm;
                let addon = crate::modhost::api::session(&self.lua).borrow().addon.clone();
                crate::modhost::ui::gesture::enter_render_scope(vm, &addon)
            });
            function.call::<()>(())?;
        }
        bus.borrow_mut().initialized = true;
        Ok(())
    }
    pub(crate) fn finish_frame(&self, first: bool) -> Result<()> {
        if first {
            crate::modhost::api::events::lifecycle(self, "enabled")?;
            crate::modhost::api::events::initial(self)?;
        }
        crate::modhost::api::events::render(self)?;
        if self.fatal.get() {
            return Err(mlua::Error::runtime(
                "eqoa iteration instruction budget exceeded",
            ));
        }
        Ok(())
    }

    pub fn run_with_budget(&self, function: &Function, budget: u32) -> Result<()> {
        self.remaining.set(budget);
        self.fatal.set(false);
        let res = function.call(());
        if self.fatal.get() {
            return Err(mlua::Error::runtime(format!(
                "script instruction budget exceeded: {} instructions (limit: {})",
                budget, budget
            )));
        }
        self.recover_from_memory_error(res)
    }

    /// A call that ran into the memory limit leaves its half-built allocation as garbage that keeps the VM at the
    /// limit until the collector next runs. Collect it now, so the mod's next call (and the next mod) starts with
    /// room instead of failing on the leftovers of the call that failed.
    fn recover_from_memory_error<T>(&self, res: Result<T>) -> Result<T> {
        if res.as_ref().err().is_some_and(crate::modhost::api::fatal_memory) {
            let _ = self.lua.gc_collect();
        }
        res
    }

    #[cfg(test)]
    pub(crate) fn execute(&self, source: &str) -> Result<()> {
        self.run(&self.compile(source)?)
    }

    pub fn callback(&self, kind: i32, value: Value) -> Result<Value> {
        if !(0..=4).contains(&kind) {
            return Err(mlua::Error::runtime("unknown callback type"));
        }
        if !self.iteration_active.get() {
            self.remaining.set(Self::INSTRUCTION_BUDGET);
            self.fatal.set(false);
        }
        let _phase = crate::modhost::api::phase(&self.lua, &format!("callback.{kind}"));
        if let Some(result) = crate::modhost::api::settings::callback(&self.lua, kind, &value) {
            return result;
        }
        if kind == 0 {
            crate::modhost::api::events::settings_render(self)?;
        }
        let res = match self
            .lua
            .named_registry_value::<Table>("eqoa_callbacks")?
            .get::<Option<Function>>(kind + 1)?
        {
            Some(callback) => callback.call(value),
            None => Ok(Value::Nil),
        };
        if self.fatal.get() {
            return Err(mlua::Error::runtime(format!(
                "script instruction budget exceeded: {} instructions (limit: {})",
                Self::INSTRUCTION_BUDGET,
                Self::INSTRUCTION_BUDGET
            )));
        }
        self.recover_from_memory_error(res)
    }
}

/// `os.clock` as the Windows client has always had it: seconds since the program started, by the wall clock. The
/// system's own `clock()` on Linux and macOS is processor time, which does not move while the program waits, so a mod
/// that times a wait with it (Bag Viewer's merchant pass, legacy addons) would never see the wait end.
#[cfg(windows)]
fn wall_clock(_: &Lua, system: Function) -> Result<Function> {
    Ok(system)
}
#[cfg(not(windows))]
fn wall_clock(lua: &Lua, _: Function) -> Result<Function> {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let start = *START.get_or_init(std::time::Instant::now);
    lua.create_function(move |_, ()| Ok(start.elapsed().as_secs_f64()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_host_limits_memory_and_rejects_native_modules() {
        let host = Host::new().unwrap();
        // no collection of its own: only the host's recovery after the memory error can free the failed call's garbage
        host.lua.gc_stop();
        assert!(
            host.execute("x = string.rep('x', 32 * 1024 * 1024)")
                .is_err()
        );
        // The host collects the failed allocation's garbage itself: no manual gc_collect here. Allocate again to
        // show the room really came back.
        host.execute("y = string.rep('y', 1024 * 1024); y = nil").unwrap();
        host.execute("assert(package.loadlib == nil)").unwrap();
        // an unknown module is an error
        assert!(host.execute("require('retired.util')").is_err());
        assert!(host.execute("require('ffi')").is_err());
    }

    #[test]
    fn host_host_keeps_globals_and_replaces_callbacks() {
        let host = Host::new().unwrap();
        host.execute("count = (count or 0) + 1; SERVICES.register_callback(SERVICES.callback_type.Save, function() return 'old' end); SERVICES.register_callback(SERVICES.callback_type.Save, function() return count end)").unwrap();
        host.execute("count = count + 1").unwrap();
        assert_eq!(host.callback(2, Value::Nil).unwrap().as_integer(), Some(2));
        assert!(host.callback(99, Value::Nil).is_err());
    }

    #[test]
    fn host_host_stops_runaway_code_without_poisoning_next_call() {
        let host = Host::new().unwrap();
        let error = host.execute("while true do end").unwrap_err().to_string();
        assert!(error.contains("instruction budget"), "{error}");
        host.execute("answer = 42").unwrap();
        assert_eq!(host.lua.globals().get::<i32>("answer").unwrap(), 42);
    }

    #[test]
    fn host_host_pcall_catches_ordinary_errors_and_preserves_multireturns_and_identity() {
        let host = Host::new().unwrap();
        // 1. Success with arbitrary multiple returns including nil
        host.execute(
            r#"
            local ok, a, b, c, d = pcall(function()
                return 1, nil, "three", { x = 4 }
            end)
            assert(ok == true)
            assert(a == 1)
            assert(b == nil)
            assert(c == "three")
            assert(type(d) == "table" and d.x == 4)
            "#,
        )
        .unwrap();

        // 2. Failure with error table identity preserved
        host.execute(
            r#"
            local err_obj = { code = 404, message = "not found" }
            local ok, err = pcall(function()
                error(err_obj)
            end)
            assert(ok == false)
            assert(err == err_obj, "error object identity must be preserved")
            assert(err.code == 404)
            "#,
        )
        .unwrap();

        // 3. Nested pcall
        host.execute(
            r#"
            local ok_out, res_out = pcall(function()
                local ok_in, err_in = pcall(function()
                    error("inner failure")
                end)
                assert(ok_in == false)
                assert(string.find(err_in, "inner failure"))
                return "outer success"
            end)
            assert(ok_out == true)
            assert(res_out == "outer success")
            "#,
        )
        .unwrap();
    }

    #[test]
    fn host_host_pcall_cannot_swallow_budget_exhaustion_finite_control_and_recovers() {
        let host = Host::new().unwrap();
        // Finite negative control: 1,000,000 iterations exceeds 200,000 budget
        // Outer marker is placed AFTER pcall: if pcall swallowed error, outer_marker would become true.
        let source = r#"
            outer_marker = false
            inner_marker = false
            pcall(function()
                pcall(function()
                    for i = 1, 10000000 do
                    end
                    inner_marker = true
                end)
                outer_marker = true
            end)
        "#;
        let err = host.execute(source).unwrap_err().to_string();
        assert!(
            err.contains("instruction budget exceeded"),
            "expected budget error, got: {err}"
        );
        // Neither inner nor outer completion markers must ever be reached
        assert_eq!(
            host.lua
                .globals()
                .get::<Option<bool>>("inner_marker")
                .unwrap(),
            Some(false)
        );
        assert_eq!(
            host.lua
                .globals()
                .get::<Option<bool>>("outer_marker")
                .unwrap(),
            Some(false)
        );

        // Next independent host call must cleanly recover with replenished budget
        host.execute("recovered = 42").unwrap();
        assert_eq!(host.lua.globals().get::<i32>("recovered").unwrap(), 42);
    }

    #[test]
    fn host_host_os_clock_counts_elapsed_time_while_the_game_waits() {
        // Windows' clock() is time since the program started; Linux's and macOS' is processor time, which stands
        // still while the program sleeps: a mod that waits "3 seconds" by os.clock() would wait for ever. Control:
        // with the system's own clock on Linux or macOS this reads about 0.
        let host = Host::new().unwrap();
        host.execute("t0 = os.clock()").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        host.execute("assert(os.clock() - t0 >= 0.15, 'os.clock did not move while the program slept: ' .. (os.clock() - t0))")
            .unwrap();
    }

    #[test]
    fn host_host_clean_os_clock_date_and_blocks_unsafe_functions() {
        let host = Host::new().unwrap();
        // os.clock returns non-negative number
        host.execute(
            r#"
            local t = os.clock()
            assert(type(t) == "number" and t >= 0)
            "#,
        )
        .unwrap();

        // os.date format and UTC table
        host.execute(
            r#"
            local year_str = os.date("%Y")
            assert(type(year_str) == "string" and string.len(year_str) == 4)
            local utc = os.date("!*t")
            assert(type(utc) == "table")
            assert(type(utc.year) == "number" and utc.year >= 2024)
            assert(type(utc.month) == "number" and utc.month >= 1 and utc.month <= 12)
            assert(type(utc.day) == "number" and utc.day >= 1 and utc.day <= 31)
            "#,
        )
        .unwrap();

        // Dangerous os functions must be nil in both _G.os and require("os")
        host.execute(
            r#"
            assert(os.execute == nil)
            assert(os.exit == nil)
            assert(os.remove == nil)
            assert(os.rename == nil)
            assert(os.getenv == nil)
            assert(os.tmpname == nil)

            local req_os = require("os")
            assert(req_os.execute == nil)
            assert(req_os.exit == nil)
            assert(req_os.remove == nil)
            assert(req_os.rename == nil)
            assert(req_os.getenv == nil)
            "#,
        )
        .unwrap();
    }

    #[test]
    fn host_host_coroutine_and_dangerous_libraries_strictly_absent() {
        let host = Host::new().unwrap();
        // coroutine is nil in _G and cannot be required
        host.execute(
            r#"
            assert(coroutine == nil)
            assert(xpcall == nil)
            assert(loadfile == nil)
            assert(dofile == nil)
            assert(load == nil)
            assert(loadstring == nil)
            assert(collectgarbage == nil)
            assert(package.loadlib == nil)
            "#,
        )
        .unwrap();

        assert!(host.execute("require('coroutine')").is_err());
        assert!(host.execute("require('io')").is_err());
        assert!(host.execute("require('ffi')").is_err());
    }

    #[test]
    fn host_host_callback_top_boundary_fatal_reset_and_recovery() {
        let host = Host::new().unwrap();
        // Register a callback that trips the instruction budget
        host.execute(
            r#"
            SERVICES.register_callback(SERVICES.callback_type.Save, function()
                for i = 1, 10000000 do end
                return "finished"
            end)
        "#,
        )
        .unwrap();

        let err = host.callback(2, Value::Nil).unwrap_err().to_string();
        assert!(
            err.contains("instruction budget exceeded"),
            "expected budget error, got: {err}"
        );

        // Next callback or run call resets fatal flag and budget at fresh top-level boundary
        host.execute(
            r#"
            SERVICES.register_callback(SERVICES.callback_type.Save, function()
                return "recovered"
            end)
        "#,
        )
        .unwrap();
        let res = host.callback(2, Value::Nil).unwrap();
        assert!(matches!(res, Value::String(ref s) if s.to_str().unwrap() == "recovered"));
    }
}
