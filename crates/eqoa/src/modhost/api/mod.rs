//! The versioned native surface. Capability presence is independent of game state.
pub(crate) mod record;
pub(crate) mod names;
pub(crate) mod broker;
pub(crate) mod actions;
pub(crate) mod window_actions;
pub(crate) mod window_kinds;
pub(crate) mod window_takeover;
pub(crate) mod window_conflict;
pub(crate) mod raid;
pub(crate) mod change_events;
pub(crate) mod chat_out;
pub(crate) mod guides;
pub(crate) mod map_views;
pub(crate) mod map_terrain;
pub(crate) mod map_waypoint;
pub(crate) mod core;
pub(crate) mod events;
pub(crate) mod items;
pub(crate) mod media;
pub(crate) mod quests;
pub(crate) mod frames;
pub(crate) mod frame_actions;
pub(crate) mod windows;
pub(crate) mod start_chat;
pub(crate) mod craft;
pub(crate) mod trade;
pub(crate) mod merc_dye_fishing;
pub(crate) mod mail_auction;
pub(crate) mod world_overlays;
pub(crate) mod social;
pub(crate) mod character;
pub(crate) mod window_sessions;
pub(crate) mod dialog_sessions;
pub(crate) mod confirm;
pub(crate) mod settings;
pub(crate) mod base;
pub(crate) mod state;
pub(crate) mod weapon_sets;
use crate::modhost::vm::host::Host;
use mlua::{Function, Lua, MultiValue, Result, Table, Value};
use serde_json::{Value as Json, json};
use std::{cell::RefCell, collections::{BTreeMap, BTreeSet}, rc::Rc, time::Instant};

#[derive(Default)]
struct Diagnostic {
    count: u64,
    last_emit: f64,
    first_time: f64,
    last_time: f64,
    emitted: u64,
    reason: String,
}

pub(crate) struct Session {
    /// The names this host answers `supported` for; any other name is `unknown`.
    descriptors: BTreeSet<String>,
    /// The names that are only a manifest's capability (`describe_manifest`): a mod asks for them in `mod.json`, there is nothing to call.
    manifest: BTreeSet<String>,
    diagnostics: BTreeMap<(String, String), Diagnostic>,
    pending: Vec<String>,
    start: Instant,
    pub(crate) addon: String,
    pub(crate) capabilities: Option<Vec<String>>,
    pub(crate) replaces: Vec<String>,
    /// The mod is a native `eqoa/1` package (a `mod.json`), not a legacy import.
    pub(crate) native_manifest: bool,
    vm: u64,
    phase: String,
    tokens: f64,
    token_time: f64,
    /// Shared missing-field metatables and the read-only guard, so building a
    /// record allocates only its own tables (no per-record closures).
    guard_missing: std::collections::HashMap<u64, Table>,
    guard_readonly: Option<Function>,
    /// Last record built per call site: records are read-only, so an unchanged
    /// native value is handed back as the same table instead of being rebuilt.
    record_cache: std::collections::HashMap<String, (Json, Table)>,
    /// Last element records of each list call site, by element id (or position without one): a list
    /// that changed in a few elements rebuilds only those.
    list_cache: std::collections::HashMap<String, std::collections::HashMap<u64, (Json, Value)>>,
    /// The names the build's own `extra_api` described (`install_build_names`), for the tools that print the
    /// host's table apart from the build's. Nothing of Lua reads it.
    build_names: BTreeSet<String>,
    /// Set while the build's `extra_api` runs: every name described then is the build's.
    noting: bool,
}

impl Session {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            descriptors: BTreeSet::new(),
            manifest: BTreeSet::new(),
            diagnostics: BTreeMap::new(),
            pending: Vec::new(),
            start: Instant::now(),
            addon: String::new(),
            capabilities: None,
            replaces: Vec::new(),
            native_manifest: false,
            vm: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            phase: "lua".into(),
            tokens: 32.0,
            token_time: 0.0,
            guard_missing: std::collections::HashMap::new(),
            guard_readonly: None,
            record_cache: std::collections::HashMap::new(),
            list_cache: std::collections::HashMap::new(),
            build_names: BTreeSet::new(),
            noting: false,
        }
    }
    fn describe(&mut self, path: &str) {
        if self.noting {
            self.build_names.insert(path.into());
        }
        self.descriptors.insert(path.into());
    }

    fn children<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a str> {
        self.descriptors
            .range(prefix.to_owned()..)
            .take_while(move |path| path.starts_with(prefix))
            .filter_map(move |path| {
                (!path[prefix.len()..].contains('.')).then_some(path.as_str())
            })
    }

    fn status(&self, path: &str) -> Option<&'static str> {
        self.descriptors.contains(path).then_some("supported")
    }

    fn capability(&self, path: &str) -> Json {
        let status = self.status(path).unwrap_or("unknown");
        let prefix = format!("{path}.");
        json!({"path":path,"status":status,
            "children":self.children(&prefix).collect::<Vec<_>>()})
    }
    fn diagnostic(&mut self, symbol: &str, code: &str, reason: &str) {
        let time = self.start.elapsed().as_secs_f64();
        let key = (symbol.to_string(), code.to_string());
        self.tokens = (self.tokens + (time - self.token_time) * 16.0).min(32.0);
        self.token_time = time;
        let overflow = symbol == "eqoa.diagnostics.overflow";
        if !overflow
            && !self.diagnostics.contains_key(&key)
            && (self.tokens < 1.0 || self.diagnostics.len() >= 255)
        {
            self.diagnostic(
                "eqoa.diagnostics.overflow",
                "quota",
                "new diagnostic keys exceeded the per-VM rate/cache budget",
            );
            return;
        }
        if !overflow && !self.diagnostics.contains_key(&key) {
            self.tokens -= 1.0;
        }
        if !self.diagnostics.contains_key(&key) && self.diagnostics.len() >= 256 {
            if self.pending.len() < 64 {
                self.pending.push(
                    "eqoa/1 diagnostics overflow: 256 distinct keys; further keys suppressed"
                        .into(),
                );
            }
            return;
        }
        let d = self.diagnostics.entry(key).or_default();
        if d.count == 0 {
            d.first_time = time;
            d.reason = reason.chars().take(2048).collect();
        }
        d.last_time = time;
        d.count += 1;
        if (d.count == 1 || time - d.last_emit >= 60.0) && self.pending.len() < 64 {
            self.pending.push(json!({"api":"eqoa/1","addon":self.addon,"vm":self.vm,"symbol":symbol,"phase":self.phase,"code":code,"first_time":d.first_time,"last_time":time,"count":d.count,"message":d.reason}).to_string());
            d.last_emit = time;
            d.emitted = d.count;
        }
    }
}

pub(crate) type Shared = Rc<RefCell<Session>>;
pub(crate) fn session(lua: &Lua) -> Shared {
    lua.app_data_ref::<Shared>()
        .expect("native API installed")
        .clone()
}

pub(crate) fn diagnose(lua: &Lua, symbol: &str, code: &str, reason: &str) {
    if let Some(s) = lua.app_data_ref::<Shared>() {
        s.borrow_mut().diagnostic(symbol, code, reason);
    }
}
/// Records that this host has the manifest capability `path`: a name a mod lists in `mod.json`, with nothing to call.
pub(crate) fn describe_manifest(lua: &Lua, path: &str) {
    let session = session(lua);
    let mut session = session.borrow_mut();
    session.describe(path);
    session.manifest.insert(path.into());
}

/// The manifest capabilities this host has.
pub(crate) fn manifest_names(lua: &Lua) -> BTreeSet<String> {
    session(lua).borrow().manifest.clone()
}

/// Records that this host has the name `path`.
pub(crate) fn describe(lua: &Lua, path: &str) {
    // a name that has a real binding is no longer a refusal
    #[cfg(test)]
    DECLARED_REFUSALS.with(|d| d.borrow_mut().remove(path));
    session(lua).borrow_mut().describe(path);
}
pub(in crate::modhost) fn bind_compat(
    lua: &Lua,
    table: &Table,
    path: &str,
    function: Function,
) -> Result<()> {
    let (_, name) = path.rsplit_once('.').expect("qualified member path");
    table.raw_set(name, function)?;
    describe(lua, path);
    Ok(())
}

pub(crate) fn init_session(lua: &Lua) {
    lua.set_app_data(Rc::new(RefCell::new(Session::new())));
}

pub(crate) fn status(lua: &Lua, path: &str) -> Option<&'static str> {
    session(lua).borrow().status(path)
}

#[derive(Clone, Copy)]
pub(crate) enum RefusalShape {
    Native,
}

impl RefusalShape {
    #[cfg(test)]
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Native => "native",
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Each refusal's declared code and return shape by member path, for the refusal-contract test.
    static DECLARED_REFUSALS: RefCell<std::collections::HashMap<String, (&'static str, RefusalShape)>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Every path a refusal was declared for on this thread, sorted.
#[cfg(test)]
pub(crate) fn declared_refusal_paths() -> Vec<String> {
    let mut paths: Vec<String> = DECLARED_REFUSALS.with(|d| d.borrow().keys().cloned().collect());
    paths.sort();
    paths
}

/// The code and return shape `path`'s refusal was declared with on this thread.
#[cfg(test)]
pub(crate) fn declared_refusal(path: &str) -> Option<(&'static str, &'static str)> {
    DECLARED_REFUSALS.with(|d| d.borrow().get(path).map(|(code, shape)| (*code, shape.name())))
}

/// Installs a callable refusal for a name this host cannot serve (a platform without the backend, or before its
/// service binds): the name is not a capability, so `eqoa.capabilities` answers `unknown` for it. A service
/// installer can later replace the member and describe the real binding.
pub(crate) fn refuse_member(
    lua: &Lua,
    table: &Table,
    path: &str,
    code: &'static str,
    reason: &'static str,
    shape: RefusalShape,
) -> Result<()> {
    let _ = shape;
    let (_, name) = path.rsplit_once(['.', ':']).expect("qualified member path");
    let symbol = path.to_owned();
    table.raw_set(
        name,
        lua.create_function(move |lua, _: MultiValue| error(lua, &symbol, code, reason))?,
    )?;
    #[cfg(test)]
    DECLARED_REFUSALS.with(|d| d.borrow_mut().insert(path.to_owned(), (code, shape)));
    Ok(())
}

pub(crate) fn refuse_native(
    lua: &Lua,
    module: &str,
    name: &str,
    code: &'static str,
    reason: &'static str,
) -> Result<()> {
    let modules: Table = lua.named_registry_value("eqoa_modules")?;
    refuse_member(
        lua,
        &modules.get(module)?,
        &format!("eqoa.{module}.{name}"),
        code,
        reason,
        RefusalShape::Native,
    )
}
pub(crate) fn capability_grants(caps: &[String], cap: &str) -> bool {
    caps.iter()
        .any(|c| c == cap || (cap.starts_with("eqoa.actions.") && c == "eqoa.actions.*"))
}
pub(crate) fn require_capability(
    lua: &Lua,
    symbol: &str,
    cap: &str,
) -> std::result::Result<(), (&'static str, String)> {
    let s_ref = session(lua);
    let s = s_ref.borrow();
    let Some(caps) = s.capabilities.as_ref() else {
        return Err((
            "not_declared",
            format!("{symbol} requires a 'capabilities' list declaring '{cap}' in mod.json"),
        ));
    };
    if capability_grants(caps, cap) {
        return Ok(());
    }
    Err((
        "permission_denied",
        format!("{symbol} requires capability '{cap}' in mod.json"),
    ))
}
/// What a legacy import can make the game do on its own through the helpers it keeps (legacy chat sends and slash
/// commands). Legacy imports declare no capabilities, so these are not gated for them (compatibility first); Mods &
/// Addons labels every legacy import with them instead.
pub(crate) const LEGACY_IMPORT_ACTIONS: [&str; 2] = ["eqoa.actions.chat", "eqoa.actions.command"];

/// The gate for a legacy alias or legacy helper that acts: a native `eqoa/1` mod (or a test host given
/// capabilities) passes the same capability gate as the typed action `cap`; a legacy import keeps today's
/// behaviour and carries the label instead.
pub(crate) fn require_acting_capability(
    lua: &Lua,
    symbol: &str,
    cap: &str,
) -> std::result::Result<(), (&'static str, String)> {
    let gated = {
        let s = session(lua);
        let s = s.borrow();
        s.native_manifest || s.capabilities.is_some()
    };
    if gated {
        require_capability(lua, symbol, cap)
    } else {
        Ok(())
    }
}

/// The build's own names (`build_slots::extra_api`): run after the whole API is installed, with every name it
/// describes noted as the build's. Always leaves noting off, whatever the slot returns.
fn install_build_names(host: &Host) -> Result<()> {
    let shared = session(&host.lua);
    shared.borrow_mut().noting = true;
    let result = crate::modhost::build_slots::extra_api(host);
    shared.borrow_mut().noting = false;
    result
}

/// The paths the build's `extra_api` described in this Lua state (none for a build that sets no slot).
pub(crate) fn build_names(lua: &Lua) -> BTreeSet<String> {
    session(lua).borrow().build_names.clone()
}

pub(crate) fn drain(lua: &Lua) -> Vec<String> {
    lua.app_data_ref::<Shared>()
        .map(|s| std::mem::take(&mut s.borrow_mut().pending))
        .unwrap_or_default()
}
pub(crate) fn finish(lua: &Lua) -> Vec<String> {
    let shared = session(lua);
    let mut s = shared.borrow_mut();
    let addon = s.addon.clone();
    let vm = s.vm;
    let mut final_messages = Vec::new();
    for ((symbol, code), d) in &mut s.diagnostics {
        if d.count > d.emitted {
            final_messages.push(json!({"api":"eqoa/1","addon":addon,"vm":vm,"symbol":symbol,"phase":"disable","code":code,"first_time":d.first_time,"last_time":d.last_time,"count":d.count,"message":d.reason}).to_string());
            d.emitted = d.count;
        }
    }
    final_messages.extend(std::mem::take(&mut s.pending));
    final_messages
}

pub(crate) fn error(lua: &Lua, symbol: &str, code: &str, message: &str) -> Result<MultiValue> {
    if !matches!(
        code,
        "not_in_world" | "unavailable" | "not_found" | "busy" | "stale_handle"
    ) {
        diagnose(lua, symbol, code, message);
    }
    quiet_error(lua, symbol, code, message)
}

pub(in crate::modhost) fn quiet_error(
    lua: &Lua,
    symbol: &str,
    code: &str,
    message: &str,
) -> Result<MultiValue> {
    let e = record(
        lua,
        "eqoa.Error",
        &json!({"code":code,"message":message,"capability":symbol}),
    )?;
    lua.pack_multi((Value::Nil, e))
}

/// An `Id` argument (§1): an item-definition or ability id as the canonical decimal string the reads give
/// (`Item.id`, `Ability.id`, a row's `id`). A Lua number is not an `Id`: the reads never give one, and a 64-bit id
/// does not fit a Lua number exactly. None for anything else (the caller refuses it `invalid_argument`).
pub(crate) fn id_arg(v: &Value) -> Option<i64> {
    let Value::String(s) = v else { return None };
    let s = s.to_str().ok()?;
    let text: &str = &s;
    text.parse::<i64>().ok().filter(|n| n.to_string() == text)
}

pub(crate) fn record(lua: &Lua, path: &str, value: &Json) -> Result<Value> {
    if matches!(value, Json::Array(_)) || matches!(value, Json::Object(f) if !f.contains_key("$ref")) {
        if let Some(built) = crate::modhost::api::record::build(lua, path, value)? {
            return Ok(built);
        }
    }
    record_slow(lua, path, value)
}

/// `record` one Lua call at a time (the build `record_raw` does in a single protected call).
pub(in crate::modhost) fn record_slow(lua: &Lua, path: &str, value: &Json) -> Result<Value> {
    Ok(match value {
        Json::Null => Value::Nil,
        Json::Bool(v) => Value::Boolean(*v),
        Json::Number(v) => Value::Number(
            v.as_f64()
                .ok_or_else(|| mlua::Error::runtime("invalid number"))?,
        ),
        Json::String(v) => Value::String(lua.create_string(v)?),
        Json::Array(values) => {
            let table = lua.create_table()?;
            for (i, v) in values.iter().enumerate() {
                table.raw_set(i + 1, record_slow(lua, path, v)?)?;
            }
            Value::Table(table)
        }
        Json::Object(fields) if fields.contains_key("$ref") => {
            crate::modhost::api::state::make_ref(lua, value)?
        }
        Json::Object(fields) => {
            // Leaves go onto the stack as they are, with no Lua value made for them first
            // (a record is built per entity per frame and per `entity.*` event).
            let backing = lua.create_table_with_capacity(0, fields.len())?;
            for (k, v) in fields {
                match v {
                    Json::Null => {}
                    Json::Bool(b) => backing.raw_set(k.as_str(), *b)?,
                    Json::Number(n) => backing.raw_set(
                        k.as_str(),
                        n.as_f64()
                            .ok_or_else(|| mlua::Error::runtime("invalid number"))?,
                    )?,
                    Json::String(s) => backing.raw_set(k.as_str(), s.as_str())?,
                    _ => backing.raw_set(
                        k.as_str(),
                        record_slow(lua, nested_type(path, k).unwrap_or(path), v)?,
                    )?,
                }
            }
            Value::Table(guard_keyed(
                lua,
                backing,
                path,
                signature(path, true, fields.keys().map(String::as_str)),
                || Some(fields.keys().cloned().collect()),
            )?)
        }
    })
}

/// FNV-1a over the path and the keys (a record is shaped per object built, so this is hot).
pub(in crate::modhost) fn signature<'a>(path: &str, has_keys: bool, keys: impl Iterator<Item = &'a str>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        h = (h ^ 0xff).wrapping_mul(0x0100_0000_01b3);
    };
    feed(path.as_bytes());
    feed(&[has_keys as u8]);
    for k in keys {
        feed(k.as_bytes());
    }
    h
}

/// `record`, reusing the previous result of `slot` while the native value is unchanged.
///
/// Lists (the entity and ability records, map markers) are the expensive case: one full
/// record per element with its guarded tables. They are cached per element (`record_list_cached`),
/// so a caller that reads the list every frame (a minimap hover, a search) pays only the
/// comparison for the elements that did not change. A list is handed out as a fresh table each
/// call, as before, so a caller may insert, remove or reorder its own copy; its elements are the
/// shared read-only records.
pub(crate) fn record_cached(lua: &Lua, slot: &str, path: &str, value: &Json) -> Result<Value> {
    if let Json::Array(items) = value {
        return record_list_cached(lua, slot, path, items);
    }
    if !matches!(value, Json::Object(_)) {
        return record(lua, path, value);
    }
    let session_rc = session(lua);
    let compared = crate::modhost::perf::section("record.compare");
    if let Ok(s) = session_rc.try_borrow() {
        if let Some((json, table)) = s.record_cache.get(slot) {
            if json == value {
                drop(compared);
                return Ok(Value::Table(table.clone()));
            }
        }
    }
    drop(compared);
    let _built = crate::modhost::perf::section("record.build");
    let built = record(lua, path, value)?;
    let Value::Table(table) = &built else {
        return Ok(built);
    };
    if let Ok(mut s) = session_rc.try_borrow_mut() {
        s.record_cache
            .insert(slot.to_string(), (value.clone(), table.clone()));
    }
    Ok(Value::Table(table.clone()))
}

/// The key a list element is remembered by: its `id` when it has a whole-number one, else its position.
fn element_key(item: &Json, index: usize) -> u64 {
    item.get("id").and_then(Json::as_u64).unwrap_or((1 << 63) | index as u64)
}

/// `record_cached` for a list: a fresh top-level table of element records, an element unchanged since
/// the last call keeping the record it had (read-only and shared, as a whole cached list's were), the
/// changed and new ones built. A list in which a few creatures moved rebuilds a few records, not all.
fn record_list_cached(lua: &Lua, slot: &str, path: &str, items: &[Json]) -> Result<Value> {
    let _timed = crate::modhost::perf::section("record.list");
    let session_rc = session(lua);
    let mut previous = session_rc
        .try_borrow_mut()
        .ok()
        .and_then(|mut s| s.list_cache.remove(slot))
        .unwrap_or_default();
    let table = lua.create_table_with_capacity(items.len(), 0)?;
    let mut kept = std::collections::HashMap::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let key = element_key(item, i);
        let (json, record) = match previous.remove(&key) {
            Some((json, record)) if json == *item => (json, record),
            _ => (item.clone(), record(lua, path, item)?),
        };
        table.raw_set(i + 1, record.clone())?;
        kept.insert(key, (json, record));
    }
    if let Ok(mut s) = session_rc.try_borrow_mut() {
        s.list_cache.insert(slot.to_string(), kept);
    }
    Ok(Value::Table(table))
}

/// `guard` for a record whose known keys are a fixed list (no list is built unless a shape is new).
pub(in crate::modhost) fn guard_lazy(lua: &Lua, backing: Table, path: &str, keys: &[&str]) -> Result<Table> {
    let sig = signature(path, true, keys.iter().copied());
    guard_keyed(lua, backing, path, sig, || Some(keys.iter().map(|s| s.to_string()).collect()))
}

pub(crate) fn guard(
    lua: &Lua,
    backing: Table,
    path: &str,
    known: Option<Vec<String>>,
) -> Result<Table> {
    let sig = signature(
        path,
        known.is_some(),
        known.iter().flatten().map(String::as_str),
    );
    guard_keyed(lua, backing, path, sig, || known)
}

/// `sig` identifies (path, known keys); records of one shape share one
/// missing-field metatable, built the first time the shape is seen.
fn guard_keyed(
    lua: &Lua,
    backing: Table,
    path: &str,
    sig: u64,
    known: impl FnOnce() -> Option<Vec<String>>,
) -> Result<Table> {
    // A bare Lua (no session) or a session in use higher up the stack just
    // builds uncached: the cache is an optimisation, never a requirement.
    let session_rc = lua.app_data_ref::<Shared>().map(|s| s.clone());
    // The common case, a shape seen before: one borrow, the shared tables used by reference.
    if let Some(s) = session_rc.as_ref().and_then(|rc| rc.try_borrow().ok())
        && let (Some(missing), Some(readonly)) = (s.guard_missing.get(&sig), s.guard_readonly.as_ref())
    {
        return guard_proxy(lua, backing, missing, readonly);
    }
    let (missing, readonly) = guard_parts(lua, sig, path, known)?;
    guard_proxy(lua, backing, &missing, &readonly)
}

/// The shared pieces of a guarded record of shape `sig`: the missing-field metatable (made the
/// first time the shape is seen) and the read-only guard.
pub(in crate::modhost) fn guard_parts(
    lua: &Lua,
    sig: u64,
    path: &str,
    known: impl FnOnce() -> Option<Vec<String>>,
) -> Result<(Table, Function)> {
    let session_rc = lua.app_data_ref::<Shared>().map(|s| s.clone());
    let (cached_missing, cached_readonly) = session_rc
        .as_ref()
        .and_then(|rc| rc.try_borrow().ok())
        .map_or((None, None), |s| {
            (s.guard_missing.get(&sig).cloned(), s.guard_readonly.clone())
        });
    // Let Lua resolve present fields directly. Only a missing field crosses
    // into Rust, where unsupported/unknown fields retain their diagnostics.
    // The callback must not capture backing: a record can contain Lua cycles,
    // and an mlua Table captured by a Rust closure roots them in the registry.
    let missing = match cached_missing {
        Some(t) => t,
        None => {
            let known = known();
            let prefix = path.to_string();
            let missing = lua.create_table()?;
            missing.set(
                "__index",
                lua.create_function(move |lua, (_table, key): (Table, String)| {
                    let symbol = format!("{prefix}.{key}");
                    let s = session(lua);
                    let described = s.borrow().descriptors.contains(&symbol);
                    if !described && !known.as_ref().is_some_and(|keys| keys.contains(&key)) {
                        diagnose(
                            lua,
                            &symbol,
                            "unknown_symbol",
                            "unknown field; consult eqoa.capabilities",
                        );
                    }
                    Ok(Value::Nil)
                })?,
            )?;
            if let Some(mut s) = session_rc.as_ref().and_then(|rc| rc.try_borrow_mut().ok()) {
                s.guard_missing.insert(sig, missing.clone());
            }
            missing
        }
    };
    let readonly = match cached_readonly {
        Some(f) => f,
        None => {
            let f = lua.create_function(|_, _: MultiValue| -> Result<()> {
                Err(mlua::Error::runtime(
                    "eqoa records and modules are read-only",
                ))
            })?;
            if let Some(mut s) = session_rc.as_ref().and_then(|rc| rc.try_borrow_mut().ok()) {
                s.guard_readonly = Some(f.clone());
            }
            f
        }
    };
    Ok((missing, readonly))
}

/// The read-only proxy over `backing`: reads fall to the backing table, whose own metatable
/// reports a missing field; writes raise.
fn guard_proxy(lua: &Lua, backing: Table, missing: &Table, readonly: &Function) -> Result<Table> {
    let proxy = lua.create_table()?;
    let mt = lua.create_table_with_capacity(0, 3)?;
    backing.set_metatable(Some(missing.clone()))?;
    mt.raw_set("__index", backing)?;
    mt.raw_set("__newindex", readonly)?;
    mt.raw_set("__metatable", false)?;
    proxy.set_metatable(Some(mt))?;
    Ok(proxy)
}

fn call_error_code(error: &mlua::Error) -> &'static str {
    use mlua::Error;
    match error {
        Error::CallbackError { cause, .. } | Error::WithContext { cause, .. } => {
            call_error_code(cause)
        }
        Error::BadArgument { .. } | Error::FromLuaConversionError { .. } => "invalid_argument",
        Error::UserDataDestructed | Error::UserDataTypeMismatch => "stale_handle",
        Error::ExternalError(error) => {
            error
                .downcast_ref::<std::io::Error>()
                .map_or("failed", |error| match error.kind() {
                    std::io::ErrorKind::NotFound => "not_found",
                    std::io::ErrorKind::PermissionDenied => "permission_denied",
                    _ => "io_error",
                })
        }
        _ => "failed",
    }
}

/// An owned diagnostic route that native consumers can use without evaluating Lua.
#[derive(Clone)]
pub(crate) struct DiagnosticSink(std::rc::Weak<RefCell<Session>>);
impl DiagnosticSink {
    pub(crate) fn record(&self, symbol: &str, code: &str, reason: &str) {
        if let Some(session) = self.0.upgrade() {
            session.borrow_mut().diagnostic(symbol, code, reason);
        }
    }
}
pub(crate) fn diagnostic_sink(lua: &Lua) -> DiagnosticSink {
    DiagnosticSink(Rc::downgrade(&session(lua)))
}

pub(crate) fn bind(lua: &Lua, module: &str, name: &str, function: Function) -> Result<()> {
    let modules: Table = lua.named_registry_value("eqoa_modules")?;
    let table: Table = modules.get(module)?;
    let symbol = format!("eqoa.{module}.{name}");
    // Files, textures and fonts are served on every system (the rooted file operations of `sandbox.rs` work on Unix too).
    // Sound has a backend on Windows (MCI), Linux and macOS (`sound_mix.rs`); elsewhere the name is refused, visibly.
    if !cfg!(any(windows, target_os = "linux", target_os = "macos")) && module == "sound" {
        let reason = "no sound backend on this platform";
        return refuse_member(
            lua,
            &table,
            &symbol,
            "unsupported",
            reason,
            RefusalShape::Native,
        );
    }
    table.set(
        name,
        lua.create_function(move |lua, args: MultiValue| {
            let _probe = crate::modhost::probe::scope_of("eqoa call", &symbol);
            if matches!(
                symbol.as_str(),
                "eqoa.client.get"
                    | "eqoa.client.display"
                    | "eqoa.player.get"
                    | "eqoa.player.stats"
                    | "eqoa.actions.assist"
                    | "eqoa.target.get"
                    | "eqoa.group.get"
                    | "eqoa.entities.list"
                    | "eqoa.abilities.list"
                    | "eqoa.hotbar.list"
                    | "eqoa.effects.list"
                    | "eqoa.chat.channel"
                    | "eqoa.combat.counters"
                    | "eqoa.input.get"
                    | "eqoa.fonts.default"
                    | "eqoa.settings.load"
            ) && !args.is_empty()
            {
                return error(
                    lua,
                    &symbol,
                    "invalid_argument",
                    "this function takes no arguments",
                );
            }
            let _timed = crate::modhost::perf::api(&symbol);
            crate::modhost::api::core::flush_deferred();
            match function.call::<MultiValue>(args) {
                Ok(value) => Ok(value),
                Err(e) if fatal_memory(&e) => Err(e),
                Err(e) => error(lua, &symbol, call_error_code(&e), &e.to_string()),
            }
        })?,
    )?;
    register_descriptor(lua, module, name);
    Ok(())
}

/// `bind` for hot, never-blocked calls: the body runs inside the one Lua
/// callback instead of being called back through a second wrapped function.
pub(crate) fn bind_fn<A, F>(lua: &Lua, module: &str, name: &str, f: F) -> Result<()>
where
    A: mlua::FromLuaMulti,
    F: Fn(&Lua, A) -> Result<MultiValue> + 'static,
{
    let modules: Table = lua.named_registry_value("eqoa_modules")?;
    let table: Table = modules.get(module)?;
    let symbol = format!("eqoa.{module}.{name}");
    table.set(
        name,
        lua.create_function(move |lua, args: A| {
            let _probe = crate::modhost::probe::scope_of("eqoa call", &symbol);
            let _timed = crate::modhost::perf::api(&symbol);
            crate::modhost::api::core::flush_deferred();
            match f(lua, args) {
                Ok(value) => Ok(value),
                Err(e) if fatal_memory(&e) => Err(e),
                Err(e) => error(lua, &symbol, call_error_code(&e), &e.to_string()),
            }
        })?,
    )?;
    register_descriptor(lua, module, name);
    Ok(())
}

fn register_descriptor(lua: &Lua, module: &str, name: &str) {
    let path = format!("eqoa.{module}.{name}");
    describe(lua, &path);
}

/// The names of this host's API that are planned native entry points: module, names.
/// The table is what a manifest's capability is checked against (`registers`).
pub(crate) const NAMES: &[(&str, &str)] = &[
("abilities", "list get find in_range"),
("actions", "assist"),
(
    "actions",
    "status cancel batch stop_batch batch_status target cycle_target interact attack cast use_hotbar use_item equip swap_items quick_slot use_weapon_set save_weapon_set assign_ability unmemorize_ability unmemorize_all arrange_ability open_loot talk loot loot_all buy sell bank_move bank_money command autorun follow stop set_camera open_window close_window select_row activate_row dialog_answer input_text drop_quest mastery_share mastery_browse mastery_buy mastery_refund menu_command",
),
(
    "actions",
    "ready_check_answer loot_roll loot_assign loot_abandon",
),
("bank", "get"),
("binds", "get register"),
("camera", "get compass"),
("capabilities", "get list has"),
("chat", "history channel channel_name"),
("client", "get display"),
("combat", "counters"),
("cooldowns", "get"),
("effects", "list"),
("entities", "list get find named distance"),
("entities", "pick_dot dots"),
("events", "on off once after"),
("files", "read write remove"),
("files", "load_json save_json import export"),
("files", "list"),
("fonts", "load default release"),
("group", "get"),
("hotbar", "list"),
("weapon_sets", "get"),
("hud", "hide show hidden_by"),
("hud", "frame layout visible text gauge image panel"),
("icons", "resource ui info"),
("icons", "class disposition"),
("input", "get claim release capture_text rotate_dpad"),
("input", "bind"),
("input", "pointer claim_pointer"),
("inventory", "get"),
(
    "items",
    "get can_use stat slot_info attack_name stat_name",
),
("log", "write"),
("loot", "get"),
("map", "get open markers view set_guide clear_guide zoom_minimap"),
("map", "set_waypoint clear_waypoint"),
("map", "terrain"),
("mastery", "get skills selected"),
("mods", "send"),
(
    "math",
    "bearing degrees radians normalize signed_angle facing",
),
("merchant", "get price"),
("options", "toggle get set"),
("options", "button"),
("player", "get experience_for_level"),
("player", "stats"),
("quests", "list get"),
("raid", "get ready_check loot_rolls"),
("settings", "load save on_save on_load"),
("sound", "load play stop set_volume is_playing release"),
("target", "get"),
("text", "localized"),
("textures", "load rgba release"),
(
    "windows",
    "get find window format_hint parse_hint takeover release taken",
),
("casts", "list get"),
("actions", "group_invite pet_attack pet_back_off emote jump remove_effect"),
("effects", "buffs pet"),
("group", "raid_roles"),
("player", "training breath"),
("quests", "goals"),
("target", "info"),
// Crafting
("craft", "get"),
(
    "actions",
    "craft_list craft_inspect craft_tray_add craft_tray_remove craft_tray_clear craft_fill craft_combine craft_keep",
),
// Trade, duels and the blacksmith
("trade", "get"),
("duel", "get"),
("blacksmith", "get"),
(
    "actions",
    "trade_answer trade_add trade_remove trade_money trade_accept trade_unaccept trade_cancel duel_answer blacksmith_repair blacksmith_close",
),
// The mercenary windows, the dye picker and fishing
("merc", "get"),
("dye", "get"),
("fishing", "get"),
(
    "actions",
    "merc_give merc_equip merc_unequip merc_take merc_stock merc_spell_set merc_spells_clear merc_dismiss dye_pick dye_no_dye dye_cancel fishing_cast fishing_release fishing_reel fishing_keep fishing_pull fishing_cancel",
),
// Mail and the auction
("mail", "get"),
("auction", "get"),
(
    "actions",
    "mail_refresh mail_read mail_delete mail_take mail_send auction_search auction_page auction_my_lots auction_my_bids auction_bidders auction_bid auction_buyout auction_sell",
),
// Community (friends, ignore, guild, who, group search)
("social", "friends ignored friend_request"),
("guild", "get invite"),
("who", "get request"),
("lfg", "get search register unregister"),
(
    "actions",
    "friend_add friend_remove friend_accept friend_refuse ignore_add ignore_remove guild_invite guild_promote guild_demote guild_kick guild_set_motd guild_accept guild_refuse",
),
// the window API
("factions", "list"),
("combat", "record"),
("actions", "train_stats request_factions request_combat_record"),
// World overlays
("camera", "project project_entity"),
];

/// Whether `capability` (`eqoa.<module>.<name>`) is a name this host's API registers.
pub(crate) fn registers(capability: &str) -> bool {
    let Some((module, name)) = capability.strip_prefix("eqoa.").and_then(|rest| rest.split_once('.')) else {
        return false;
    };
    NAMES.iter().any(|&(m, names)| m == module && names.split_whitespace().any(|n| n == name))
}

pub(crate) fn install(host: &Host) -> Result<()> {
    let lua = &host.lua;
    let s_ref = session(lua);
    let mut s = s_ref.borrow_mut();
    s.addon = host.addon_id();
    s.capabilities = host.requested_capabilities().map(<[String]>::to_vec);
    s.replaces = host.replaced_windows().to_vec();
    s.native_manifest = host.native_manifest();
    drop(s);
    let root: Table = lua.globals().get("eqoa").unwrap_or(lua.create_table()?);
    lua.set_named_registry_value("eqoa_root", root.clone())?;
    root.set("api", "eqoa/1")?;
    root.set("revision", 1)?;
    let modules = lua.create_table()?;
    // Planned native entry points carry a callable refusal until their service binds them.
    for &(module, names) in NAMES {
        let module_path = format!("eqoa.{module}");
        let backing = match modules.get::<Value>(module)? {
            Value::Table(table) => table,
            _ => {
                let table = lua.create_table()?;
                modules.set(module, table.clone())?;
                root.set(module, guard(lua, table.clone(), &module_path, None)?)?;
                describe(lua, &module_path);
                table
            }
        };
        for name in names.split_whitespace() {
            refuse_member(
                lua,
                &backing,
                &format!("{module_path}.{name}"),
                "unsupported",
                "this function has no implementation on this host",
                RefusalShape::Native,
            )?;
        }
    }
    lua.set_named_registry_value("eqoa_modules", modules)?;
    describe(lua, "eqoa.api");
    describe(lua, "eqoa.revision");
    bind(
        lua,
        "capabilities",
        "get",
        lua.create_function(|lua, path: String| {
            record(
                lua,
                "eqoa.capabilities.Capability",
                &session(lua).borrow().capability(&path),
            )
        })?,
    )?;
    bind(
        lua,
        "capabilities",
        "has",
        lua.create_function(|lua, path: String| Ok(status(lua, &path) == Some("supported")))?,
    )?;
    bind(
        lua,
        "capabilities",
        "list",
        lua.create_function(|lua, prefix: Option<String>| {
            let s = session(lua);
            let s = s.borrow();
            let prefix = prefix.unwrap_or_default();
            let t = lua.create_table()?;
            for p in s.descriptors.iter().filter(|p| {
                prefix.is_empty()
                    || p.as_str() == prefix
                    || p.strip_prefix(&prefix)
                        .is_some_and(|tail| tail.starts_with('.'))
            }) {
                t.raw_push(record(
                    lua,
                    "eqoa.capabilities.Capability",
                    &s.capability(p),
                )?)?;
            }
            Ok(t)
        })?,
    )?;
    bind(lua,"client","get",lua.create_function(|lua,()| record(lua,"eqoa.client.Client",&json!({"in_world":false,"phase":"pregame","generation":0,"tick":0,"frame":0,"time":0})))?)?;
    refuse_native(
        lua,
        "player",
        "get",
        "not_in_world",
        "enter a loaded world first",
    )?;
    refuse_native(
        lua,
        "hud",
        "hide",
        "not_in_world",
        "enter a loaded world first",
    )?;
    refuse_native(
        lua,
        "hud",
        "hidden_by",
        "unavailable",
        "no visibility lease on this host",
    )?;
    refuse_native(
        lua,
        "input",
        "get",
        "unavailable",
        "the input service is not installed on this host",
    )?;
    let root = guard(lua, root, "eqoa", None)?;
    lua.globals().set("eqoa", root.clone())?;
    host.register_host_module("eqoa", Value::Table(root.clone()))?;
    for module in lua
        .named_registry_value::<Table>("eqoa_modules")?
        .pairs::<String, Table>()
    {
        let (name, _) = module?;
        host.register_host_module(format!("eqoa.{name}"), root.get(name)?)?;
    }
    crate::modhost::api::events::install(host)?;
    install_fields(lua);
    crate::modhost::api::state::install(host)?;
    crate::modhost::api::broker::install(host)?;
    crate::modhost::api::items::install(host)?;
    crate::modhost::api::quests::install(host)?;
    crate::modhost::api::frames::install(host)?;
    crate::modhost::api::windows::install(host)?;
    crate::modhost::api::start_chat::install(host)?;
    crate::modhost::api::craft::install(host)?;
    crate::modhost::api::trade::install(host)?;
    crate::modhost::api::merc_dye_fishing::install(host)?;
    crate::modhost::api::weapon_sets::install(host)?;
    crate::modhost::api::world_overlays::install(host)?;
    crate::modhost::api::mail_auction::install(host)?;
    crate::modhost::api::social::install(host)?;
    crate::modhost::api::character::install(host)?;
    crate::modhost::api::frame_actions::install(host)?;
    crate::modhost::api::raid::install(host)?;
    crate::modhost::api::map_views::install(host)?;
    crate::modhost::api::map_terrain::install(host)?;
    crate::modhost::api::guides::install(host)?;
    crate::modhost::ui::pointer::install(host)?;
    let modules: Table = lua.named_registry_value("eqoa_modules")?;
    let scope = lua.create_table()?;
    for (id, name) in ["self", "target", "group", "pet", "corpse", "unknown"]
        .into_iter()
        .enumerate()
    {
        scope.set(name, id)?;
        describe(
            lua,
            &format!("eqoa.abilities.scope.{name}"),
        );
    }
    modules
        .get::<Table>("abilities")?
        .set("scope", guard(lua, scope, "eqoa.abilities.scope", None)?)?;
    // the table itself, as `eqoa.items.slots` is
    describe(lua, "eqoa.abilities.scope");
    let status = lua.create_table()?;
    for (name, id) in [("nameplate_hidden", 1), ("poisoned", 4), ("diseased", 8)] {
        status.set(name, id)?;
        describe(
            lua,
            &format!("eqoa.entities.status.{name}"),
        );
    }
    modules
        .get::<Table>("entities")?
        .set("status", guard(lua, status, "eqoa.entities.status", None)?)?;
    describe(lua, "eqoa.entities.status");
    crate::modhost::vm::file_io::install_native(host)?;
    crate::modhost::vm::async_json::install(host)?;
    crate::modhost::vm::json_save::install(host)?;
    crate::modhost::vm::exchange::register(lua);
    crate::modhost::vm::exchange::install(host)?;
    crate::modhost::vm::player_files::install(host)?;
    crate::modhost::ui::option_buttons::install(host)?;
    crate::modhost::api::settings::install(host)?;
    bind(
        lua,
        "log",
        "write",
        lua.create_function(|lua, (level, message): (Value, Value)| {
            let Some(level) = level
                .as_string()
                .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
                .filter(|s| matches!(s.as_str(), "debug" | "info" | "warn" | "error"))
            else {
                return error(
                    lua,
                    "eqoa.log.write",
                    "invalid_argument",
                    "level must be debug, info, warn, or error",
                );
            };
            let Some(message) = message.as_string().and_then(|s| {
                s.to_str()
                    .ok()
                    .map(|s| s.chars().take(2048).collect::<String>())
            }) else {
                return error(
                    lua,
                    "eqoa.log.write",
                    "invalid_argument",
                    "message must be a string",
                );
            };
            let messages: Table = lua.named_registry_value("eqoa_log")?;
            if messages.raw_len() >= 64 {
                return error(lua, "eqoa.log.write", "quota", "local log queue full");
            }
            messages.raw_push(format!("eqoa/1 [{level}] {message}"))?;
            lua.pack_multi((true, Value::Nil))
        })?,
    )?;
    install_build_names(host)
}

pub(in crate::modhost) fn nested_type(path: &str, key: &str) -> Option<&'static str> {
    match (path, key) {
        ("eqoa.player.Player", "hp" | "power") => Some("eqoa.player.Vital"),
        ("eqoa.player.Player", "attributes") => Some("eqoa.player.Attributes"),
        ("eqoa.player.Attributes", "base" | "total") => Some("eqoa.player.BaseStats"),
        ("eqoa.player.Player", "resists") => Some("eqoa.player.Resists"),
        ("eqoa.player.Player", "location") => Some("eqoa.player.Location"),
        ("eqoa.player.Player", "mastery") => Some("eqoa.mastery.Mastery"),
        (_, "position" | "actor_position" | "velocity") => Some("eqoa.Vec3"),
        ("eqoa.map.MapState", "search_anchor") => Some("eqoa.hud.Rect"),
        ("eqoa.group.Group", "members") => Some("eqoa.group.Member"),
        ("eqoa.group.Group", "raid") => Some("eqoa.raid.RaidMember"),
        ("eqoa.group.Group", "invites") => Some("eqoa.group.Invite"),
        ("eqoa.quests.QuestGoals", "goals") => Some("eqoa.quests.QuestGoal"),
        ("eqoa.player.Training", "caps") => Some("eqoa.player.BaseStats"),
        ("eqoa.factions.FactionPage", "entries") => Some("eqoa.factions.Faction"),
        ("eqoa.combat.CombatRecord", "rows") => Some("eqoa.combat.CombatRow"),
        ("eqoa.target.TargetInfo", "consider") => Some("eqoa.target.Consider"),
        ("eqoa.target.Consider", "color") => Some("eqoa.Color"),
        ("eqoa.items.Container", "items") => Some("eqoa.items.Item"),
        ("eqoa.items.Container", "merchant") => Some("eqoa.items.MerchantState"),
        ("eqoa.items.Container", "source") => Some("eqoa.items.LootSource"),
        ("eqoa.items.Container", "master_loot") => Some("eqoa.items.MasterLoot"),
        ("eqoa.items.MasterLoot", "members") => Some("eqoa.items.MasterLootMember"),
        ("eqoa.items.Container", "view") => Some("eqoa.items.ContainerView"),
        ("eqoa.raid.RaidState", "members") => Some("eqoa.raid.RaidMember"),
        ("eqoa.raid.RaidState", "ready_check") => Some("eqoa.raid.ReadyCheckSession"),
        ("eqoa.raid.RaidState", "loot_rolls") => Some("eqoa.raid.LootRollSession"),
        ("eqoa.raid.ReadyCheckSession", "data") => Some("eqoa.raid.ReadyCheck"),
        ("eqoa.raid.LootRollSession", "data") => Some("eqoa.raid.LootRolls"),
        ("eqoa.raid.LootRolls", "rolls") => Some("eqoa.raid.LootRollItem"),
        ("eqoa.items.ContainerView", "tabs") => Some("eqoa.items.Tab"),
        ("eqoa.items.MerchantState", "options") => Some("eqoa.items.MerchantOption"),
        ("eqoa.items.Item", "stats") => Some("eqoa.items.ItemStat"),
        ("eqoa.hotbar.Hotbar", "slots") => Some("eqoa.hotbar.HotbarSlot"),
        ("eqoa.chat.ChatMessage", "color") => Some("eqoa.Color"),
        ("eqoa.chat.ChatMessage", "links") => Some("eqoa.chat.ChatLink"),
        ("eqoa.windows.Session", "data") => Some("eqoa.windows.SessionData"),
        ("eqoa.windows.SessionData", "entries") => Some("eqoa.windows.StartEntry"),
        ("eqoa.windows.StartEntry", "entries") => Some("eqoa.windows.StartEntry"),
        ("eqoa.windows.SessionData", "links") => Some("eqoa.windows.EntryLink"),
        ("eqoa.windows.SessionData", "offer") => Some("eqoa.windows.LinkOffer"),
        ("eqoa.windows.SessionData", "talked_to") => Some("eqoa.windows.TalkedTo"),
        ("eqoa.windows.SessionData", "inventory") => Some("eqoa.merc.Inventory"),
        ("eqoa.windows.SessionData", "spells") => Some("eqoa.merc.Spells"),
        ("eqoa.windows.SessionData", "catch") => Some("eqoa.fishing.Catch"),
        ("eqoa.windows.SessionData", "rolls") => Some("eqoa.raid.LootRollItem"),
        ("eqoa.chat.ChatTabs", "tabs") => Some("eqoa.chat.ChatTab"),
        ("eqoa.input.InputState", "pad") => Some("eqoa.input.Pad"),
        ("eqoa.input.Pad", "left" | "right") => Some("eqoa.Vec2"),
        ("eqoa.input.Pad", "raw_left" | "raw_right") => Some("eqoa.input.RawAxes"),
        ("eqoa.player.Stats", "rows" | "columns") => Some("eqoa.player.StatItem"),
        ("eqoa.player.Stats", "resists") => Some("eqoa.player.Stats"),
        ("eqoa.player.Stats", "figures") => Some("eqoa.player.StatFigures"),
        ("eqoa.player.StatFigures", "melee" | "ranged" | "defense") => Some("eqoa.player.StatRange"),
        (
            "eqoa.player.Stats",
            "strength" | "stamina" | "agility" | "dexterity" | "wisdom" | "intelligence"
            | "charisma" | "armor" | "max_hp" | "hp_max" | "max_power" | "power" | "fire" | "cold"
            | "lightning" | "arcane" | "poison" | "disease",
        ) => Some("eqoa.player.StatItem"),
        ("eqoa.hud.Layout", "player") => Some("eqoa.hud.PlayerLayout"),
        ("eqoa.hud.Layout", "group_members") => Some("eqoa.hud.GroupMemberLayout"),
        ("eqoa.hud.Layout", "target") => Some("eqoa.hud.TargetLayout"),
        ("eqoa.hud.Layout", "minimap") => Some("eqoa.hud.Rect"),
        ("eqoa.hud.Layout", "pieces") => Some("eqoa.hud.LayoutPieces"),
        (
            "eqoa.hud.LayoutPieces",
            "quest_tracker" | "dps_meter" | "effects" | "chat" | "chat1" | "chat2" | "chat3"
            | "settings" | "breath" | "quick_menus" | "spell_bars" | "utility_bars"
            | "equipment_bar" | "target_info" | "raid_prompts" | "stat_window" | "focus" | "map_tooltip" | "hit_row" | "taken_row",
        ) => Some("eqoa.hud.Rect"),
        ("eqoa.hud.Layout", "pet") => Some("eqoa.hud.SinglePanelLayout"),
        (
            "eqoa.hud.PlayerLayout"
            | "eqoa.hud.TargetLayout"
            | "eqoa.hud.GroupMemberLayout"
            | "eqoa.hud.SinglePanelLayout",
            "panel" | "health" | "power" | "exp",
        ) => Some("eqoa.hud.Rect"),
        ("eqoa.windows.Windows", "windows") => Some("eqoa.windows.Window"),
        ("eqoa.windows.Window", "rows") => Some("eqoa.windows.MenuRow"),
        ("eqoa.windows.Window", "hints") => Some("eqoa.windows.ButtonHint"),
        ("eqoa.windows.Window", "dialog") => Some("eqoa.windows.Dialog"),
        ("eqoa.craft.State", "skills") => Some("eqoa.craft.Skill"),
        ("eqoa.craft.State", "recipes") => Some("eqoa.craft.Recipe"),
        ("eqoa.craft.State", "detail") => Some("eqoa.craft.Detail"),
        ("eqoa.craft.State", "tray") => Some("eqoa.craft.TrayItem"),
        ("eqoa.craft.State", "items") => Some("eqoa.craft.Item"),
        ("eqoa.craft.State", "question") => Some("eqoa.craft.Question"),
        ("eqoa.craft.State", "notice") => Some("eqoa.craft.Notice"),
        ("eqoa.craft.Detail", "ingredients") => Some("eqoa.craft.Ingredient"),
        ("eqoa.trade.State", "partner") => Some("eqoa.trade.Partner"),
        ("eqoa.trade.State", "mine" | "theirs") => Some("eqoa.trade.Side"),
        ("eqoa.trade.State", "bags") => Some("eqoa.trade.Bag"),
        ("eqoa.trade.Side", "items") => Some("eqoa.trade.Item"),
        ("eqoa.duel.State", "invite") => Some("eqoa.duel.Invite"),
        ("eqoa.blacksmith.State", "items") => Some("eqoa.blacksmith.Item"),
        ("eqoa.craft.Detail", "tools") => Some("eqoa.craft.Tool"),
        ("eqoa.mail.State", "entries") => Some("eqoa.mail.Entry"),
        ("eqoa.mail.State", "message") => Some("eqoa.mail.Message"),
        ("eqoa.mail.State", "pack") => Some("eqoa.mail.PackItem"),
        ("eqoa.auction.State", "results") => Some("eqoa.auction.Lot"),
        ("eqoa.auction.State", "lots") => Some("eqoa.auction.Own"),
        ("eqoa.auction.State", "bids") => Some("eqoa.auction.Bid"),
        ("eqoa.auction.State", "bidders") => Some("eqoa.auction.Bidder"),
        ("eqoa.auction.State", "sellable") => Some("eqoa.auction.Sellable"),
        ("eqoa.guild.Guild", "members") => Some("eqoa.guild.GuildMember"),
        ("eqoa.who.WhoState", "entries") => Some("eqoa.who.WhoEntry"),
        ("eqoa.lfg.LfgState", "entries") => Some("eqoa.lfg.LfgEntry"),
        _ => crate::modhost::api::weapon_sets::nested_type(path, key)
            .or_else(|| crate::modhost::api::merc_dye_fishing::nested_type(path, key)),
    }
}
fn install_fields(lua: &Lua) {
    for (path, fields) in [
        ("eqoa.Error", "code message capability"),
        (
            "eqoa.map.Marker",
            "kind name x z level_min level_max label step",
        ),
        (
            "eqoa.map.MapState",
            "enabled open minimap markers_on world_id world_name zone bounds revision waypoint search_anchor",
        ),
        ("eqoa.map.Bounds", "x_min z_min x_max z_max"),
        ("eqoa.map.Waypoint", "world_id x z label owner"),
        ("eqoa.input.Pointer", "x y inside_window"),
        // what `eqoa.options.button` returns
        ("eqoa.options.Button", "id label item_id"),
        ("eqoa.Vec2", "x y"),
        ("eqoa.Vec3", "x y z"),
        ("eqoa.Color", "r g b a"),
        (
            "eqoa.capabilities.Capability",
            "path status children",
        ),
        (
            "eqoa.client.Client",
            "in_world phase generation tick frame time world_id",
        ),
        ("eqoa.client.DisplayMetrics", "width height render_scale"),
        (
            "eqoa.player.Player",
            "entity id name class_id class_name race_id race_name level experience experience_debt hp_fraction hp power attributes armor resists position velocity speed horizontal_speed heading target_id pet_id auto_attacking dead has_pet fighting location mastery",
        ),
        ("eqoa.player.Vital", "current maximum base"),
        ("eqoa.player.Attributes", "base total"),
        (
            "eqoa.player.BaseStats",
            "strength stamina agility dexterity wisdom intelligence charisma",
        ),
        (
            "eqoa.player.Resists",
            "base poison disease fire cold lightning arcane",
        ),
        (
            "eqoa.player.Location",
            "world_id place_id compass_id name cell_x cell_z",
        ),
        (
            "eqoa.player.Stats",
            "rows columns resists strength stamina agility dexterity wisdom intelligence charisma armor max_hp hp_max max_power power fire cold lightning arcane poison disease hot pot figures",
        ),
        ("eqoa.player.StatFigures", "melee ranged defense"),
        ("eqoa.player.StatRange", "low high text"),
        (
            "eqoa.player.StatItem",
            "name short word stat_id current base min max without_min without_max change effect_change shift",
        ),
        (
            "eqoa.entities.Entity",
            "ref id name level position actor_position hp_fraction power kind world_id entity_type is_creature corpse search_flags npc_flags class_code target_id status_flags poisoned diseased disposition disposition_name head_mark merc_tag",
        ),
        (
            "eqoa.group.Group",
            "in_group self_leader members raid invites",
        ),
        (
            "eqoa.group.Member",
            "entity id name active hp_fraction power position world_id",
        ),
        ("eqoa.group.Invite", "id name"),
        (
            "eqoa.abilities.Ability",
            "ref id name description display_key spellbook_slot usable learned level range cast_time power_cost icon_background icon_foreground scope cooldown equipment_mask lockout",
        ),
        ("eqoa.abilities.RangeResult", "in_range distance"),
        (
            "eqoa.hotbar.Hotbar",
            "index kind selected selected_slot slots",
        ),
        (
            "eqoa.hotbar.HotbarSlot",
            "index kind ability item weapon_set ui_icon",
        ),
        (
            "eqoa.cooldowns.Cooldown",
            "active lockout started_at estimated_remaining",
        ),
        ("eqoa.effects.Effect", "index icon name"),
        (
            "eqoa.chat.ChatMessage",
            "seq time text color channel sender kind links",
        ),
        (
            "eqoa.combat.CombatHit",
            "attacker_id defender_id amount kind color outgoing incoming from_pet to_pet by_player from_merc attribution hit_kind",
        ),
        ("eqoa.combat.Counters", "received dropped"),
        ("eqoa.input.InputState", "focused pad text_capture"),
        ("eqoa.input.Pad", "buttons left right raw_left raw_right"),
        ("eqoa.input.RawAxes", "x y"),
        (
            "eqoa.events.Event",
            "name seq time tick frame generation data",
        ),
        ("eqoa.textures.TextureInfo", "texture width height"),
        ("eqoa.fonts.FontInfo", "font status reason"),
        (
            "eqoa.hud.Frame",
            "width height offset_x offset_y scale_x scale_y side top window_width window_height",
        ),
        (
            "eqoa.hud.Rect",
            "frame_x frame_y frame_width frame_height x y width height",
        ),
        (
            "eqoa.hud.Layout",
            "player group_members target pet minimap hud_scale pc_mode hud_unlocked pieces",
        ),
        (
            "eqoa.hud.LayoutPieces",
            "quest_tracker dps_meter effects chat chat1 chat2 chat3 settings breath quick_menus spell_bars utility_bars equipment_bar target_info raid_prompts stat_window focus map_tooltip hit_row taken_row",
        ),
        ("eqoa.hud.PlayerLayout", "panel health power exp"),
        ("eqoa.hud.TargetLayout", "panel health power"),
        ("eqoa.hud.GroupMemberLayout", "index panel health power"),
        ("eqoa.hud.SinglePanelLayout", "panel"),
        ("eqoa.options.Toggle", "id label default value item_id"),
    ] {
        describe(lua, path);
        for field in fields.split_whitespace() {
            describe(
                lua,
                &format!("{path}.{field}"),
            );
        }
    }
}

pub(crate) fn fatal_memory(error: &mlua::Error) -> bool {
    match error {
        mlua::Error::MemoryError(_) => true,
        mlua::Error::CallbackError { cause, .. } => fatal_memory(cause),
        _ => false,
    }
}

pub(crate) struct Phase {
    session: Rc<RefCell<Session>>,
    old: String,
}
impl Drop for Phase {
    fn drop(&mut self) {
        self.session.borrow_mut().phase = self.old.clone();
    }
}
pub(crate) fn phase(lua: &Lua, name: &str) -> Phase {
    let session = session(lua);
    let old = std::mem::replace(&mut session.borrow_mut().phase, name.into());
    Phase { session, old }
}
