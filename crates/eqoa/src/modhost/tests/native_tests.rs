//! The Controls rows' tests need a mod's `Host`: `option_test_host` makes one from a scratch folder with a one-line script.
use crate::modhost::vm::host::Host;

pub(crate) const PLAY_EVENTS: &[&str] = &[
    "world.entered",
    "world.leaving",
    "state.reset",
    "player.changed",
    "player.stats_changed",
    "target.changed",
    "entity.added",
    "entity.changed",
    "entity.removed",
    "group.changed",
    "map.changed",
    "inventory.changed",
    "bank.changed",
    "quests.changed",
    "camera.changed",
    "windows.changed",
    "mastery.changed",
    "abilities.changed",
    "hotbar.changed",
    "effects.changed",
    "cooldown.started",
    "cooldown.updated",
    "cooldown.ended",
    "guide.lost",
    "chat.message",
    "chat.history_scroll",
    "combat.hit",
    "input.key",
    "input.pad",
];

/// Events (frame data), driven in `frames_tests::a3_every_frame_event_reaches_lua_with_its_declared_fields`.
pub(crate) const FRAME_EVENTS: &[&str] = &["buffs.changed", "cast.started", "cast.ended", "quests.goals_changed"];

/// Events, driven in `a11_play_tests::the_reads_say_what_the_windows_hold`.
pub(crate) const A11_EVENTS: &[&str] = &["merc.changed", "dye.changed", "fishing.changed"];

/// The change events of the systems that were poll-only (`change_events`), driven in `change_events_tests`.
pub(crate) const CHANGE_EVENTS: &[&str] = &["craft.changed", "mail.changed", "auction.changed", "raid.changed", "factions.changed"];

/// Events (window sessions, the pad focus, the question), driven in
/// `window_session_tests::every_new_event_reaches_lua_with_its_declared_fields_and_the_records_match`.
pub(crate) const A1_EVENTS: &[&str] = &["windows.session", "windows.key", "confirm.closed"];

/// Events (friends, ignore, guild, who, group search), driven in
/// `social_tests::every_new_event_reaches_lua_with_its_declared_fields_and_the_records_match_again`.
pub(crate) const A7_EVENTS: &[&str] = &[
    "friends.changed",
    "ignored.changed",
    "guild.changed",
    "who.result",
    "lfg.result",
    "lfg.changed",
];

/// Events (trade, duel, blacksmith), driven in `a9_play_tests`.
pub(crate) const A9_EVENTS: &[&str] = &[
    "trade.request",
    "trade.changed",
    "trade.accepted",
    "trade.closed",
    "duel.changed",
    "blacksmith.changed",
];

/// Events the host's own services emit, driven in `host_service_events_reach_lua_from_their_producers`.
const SERVICE_EVENTS: &[&str] = &[
    "timer",
    "pointer.pressed",
    "pointer.wheel",
    "action.result",
    "batch.progress",
    "batch.result",
    "events.dropped",
];

/// Events the mod manager's lifecycle, frames, settings page, resource loads and mod exchange emit, driven
/// through the manager in `manager::tests::manager_events_come_from_their_production_callers`.
pub(crate) const MANAGER_EVENTS: &[&str] = &[
    "enabled",
    "disabling",
    "render",
    "settings.render",
    "resource.ready",
    "resource.failed",
    "shared.changed",
    "mod.command",
];


const RECORD_FIELD_CHECK: &str = r#"
-- Every way a record (or an event's data) differs from its declared fields, as one list. `extra` lists keys
-- the native value carried that a lazily built record has not made yet. `payload_free`: an event's data,
-- which may be nil when the event declares no fields; every other record must be a table.
function field_issues(name, record, optional, extra, present, payload_free)
    local path = 'eqoa.' .. name
    local declared = {}
    local described = eqoa.capabilities.get(path)
    for _, field in ipairs(described and described.children or {}) do
        declared[field:sub(#path + 2)] = eqoa.capabilities.get(field).status
    end
    local issues = {}
    if payload_free and record == nil and next(declared) == nil then
        return issues
    end
    if type(record) ~= 'table' then
        return {path .. ' did not produce a record'}
    end
    local may_be_nil = {}
    for field in (optional or ''):gmatch('%S+') do
        if not declared[field] then
            issues[#issues + 1] = path .. '.' .. field .. ' is no longer declared'
        end
        may_be_nil[field] = true
    end
    -- a lazily built record makes a field when it is first read
    for key, status in pairs(declared) do
        if status == 'supported' then local _ = record[key] end
    end
    local keys, listed = {}, {}
    for _, key in ipairs(record_keys_of(record)) do keys[#keys + 1] = key; listed[key] = true end
    for _, key in ipairs(extra or {}) do
        if not listed[key] then keys[#keys + 1] = key; listed[key] = true end
    end
    local actual = {}
    for _, key in ipairs(keys) do
        if not declared[key] then
            issues[#issues + 1] = path .. '.' .. key .. ' is undeclared'
        elseif declared[key] ~= 'supported' then
            issues[#issues + 1] = path .. '.' .. key .. ' is projected but marked ' .. declared[key]
        else
            actual[key] = record[key]
        end
    end
    for key, status in pairs(declared) do
        if status == 'supported' and not may_be_nil[key] and actual[key] == nil
                and not (present and present[key]) then
            issues[#issues + 1] = path .. '.' .. key .. ' is missing'
        end
    end
    table.sort(issues)
    return issues
end
function fields(name, record, optional)
    local issues = field_issues(name, record, optional)
    assert(#issues == 0, table.concat(issues, '\n'))
end
-- Fields an event's data may lack in every delivery of the fixtures, each with the reason it may be nil.
EVENT_OPTIONAL = {
    -- by_player/from_merc: nil when the server sends no tag and the attacker is the player's id (attribution 'unknown'); hit_kind: nil without a tag
    ['combat.hit'] = 'by_player from_merc hit_kind',
    -- code/reason: only a refusal or failure; detail: only an action that reports what it did
    ['action.result'] = 'code reason detail',
    -- a running batch has no outcome yet: no ok, code, reason, completed_tick or failed_step
    ['batch.progress'] = 'ok code reason completed_tick failed_step',
    -- code/reason: only a batch that stopped or failed; failed_step: only when a step failed
    ['batch.result'] = 'code reason failed_step',
    -- sender: only a line a player speaks (nil for a creature's, a system line, your own)
    ['chat.message'] = 'sender',
    -- text: only a key that types a character
    ['input.key'] = 'text',
    -- closed_by: only a change that reports a corpse window going
    ['loot.changed'] = 'closed_by',
    -- handle: a texture, font or sound (or a decoded JSON value); request: a file or JSON request; value: only
    -- json; path: only import and export
    ['resource.ready'] = 'handle request value path',
    -- handle: only a font that fell back to the default; request: only a file or JSON request
    ['resource.failed'] = 'handle request',
}
-- The declared fields any delivery of each event filled (`note_event` records them as they arrive).
present_fields = {}
function note_event(name, event)
    local path = 'eqoa.events.' .. name .. '.data'
    local described = eqoa.capabilities.get(path)
    if not described or event.data == nil then return end
    local present = present_fields[name] or {}
    present_fields[name] = present
    for _, field in ipairs(described.children) do
        local key = field:sub(#path + 2)
        if eqoa.capabilities.get(field).status == 'supported' and event.data[key] ~= nil then
            present[key] = true
        end
    end
end
-- The data of every event in `names` (each seen in `seen`) against its declared fields.
function event_fields(seen, names)
    local issues = {}
    for _, name in ipairs(names) do
        local event = seen[name]
        if event == nil then
            issues[#issues + 1] = name .. ' was not seen'
        else
            local issues_here = field_issues('events.' .. name .. '.data', event.data, EVENT_OPTIONAL[name],
                event_keys_of(name), present_fields[name], true)
            for _, issue in ipairs(issues_here) do
                issues[#issues + 1] = issue
            end
        end
    end
    assert(#issues == 0, #issues .. ' event field issues:\n' .. table.concat(issues, '\n'))
end
"#;

/// The Lua-facing proxies expose properties through their backing table.
/// Inspect its keys without changing the public read-only table behavior.
pub(crate) fn install_field_check(host: &Host) -> mlua::Result<()> {
    install_field_check_lua(&host.lua)
}

/// `install_field_check` for a mod's Lua state the manager runs.
pub(crate) fn install_field_check_lua(lua: &mlua::Lua) -> mlua::Result<()> {
    use mlua::{Table, Value};

    lua.globals().set(
        "record_keys_of",
        lua.create_function(|lua, record: Table| {
            let backing = record
                .metatable()
                .and_then(|mt| mt.raw_get::<Table>("__index").ok())
                .unwrap_or(record);
            let keys = backing
                .pairs::<String, Value>()
                .map(|entry| entry.map(|(key, _)| key))
                .collect::<mlua::Result<Vec<_>>>()?;
            lua.create_sequence_from(keys)
        })?,
    )?;
    lua.globals().set(
        "event_keys_of",
        lua.create_function(|lua, name: String| {
            lua.create_sequence_from(crate::modhost::api::events::data_keys_for_test(&name))
        })?,
    )?;
    lua.load(RECORD_FIELD_CHECK).exec()
}

#[test]
fn supported_event_inventory_has_fixture_coverage() {
    use std::collections::BTreeSet;

    let host = Host::new().unwrap();
    let fixtures = PLAY_EVENTS
        .iter()
        .chain(SERVICE_EVENTS)
        .chain(MANAGER_EVENTS)
        .chain(FRAME_EVENTS)
        .chain(A1_EVENTS)
        .chain(A7_EVENTS)
        .chain(A9_EVENTS)
        .chain(A11_EVENTS)
        .chain(CHANGE_EVENTS)
        .copied()
        .chain(["loot.changed", "merchant.changed"])
        .collect::<BTreeSet<_>>();
    let rows: mlua::Table = host.lua.load("return eqoa.capabilities.list('eqoa.events')").eval().unwrap();
    let events = rows.sequence_values::<mlua::Table>().map(|row| row.unwrap())
        .filter(|row| row.get::<String>("status").unwrap() == "supported")
        .filter_map(|row| row.get::<String>("path").unwrap().strip_prefix("eqoa.events.").map(str::to_owned))
        .filter(|name| !name.contains(".data.") && !name.starts_with("Event")
            && !matches!(name.as_str(), "on" | "off" | "once" | "after"))
        .collect::<BTreeSet<_>>();
    assert_eq!(events.iter().map(String::as_str).collect::<BTreeSet<_>>(), fixtures);
}


#[test]
fn all_scope_refuses_an_undeclared_window_without_claiming_it() {
    let host = Host::with_test_capabilities(&["eqoa.windows.takeover"]).unwrap();
    host.execute(
        r#"
        local ok, err = eqoa.windows.takeover('bank', {scope='all'})
        assert(ok == nil and err.code == 'not_declared')
        assert(eqoa.windows.taken('bank') == false)
        assert(eqoa.windows.takeover('bank', {scope='own'}))
        assert(eqoa.windows.release('bank'))
        "#,
    )
    .unwrap();
}

#[test]
fn native_switch_releases_every_holder_and_prevents_reclaims() {
    use crate::modhost::api::window_takeover::{
        TakeoverKind, is_taken, reset_all_for_test, set_use_game_windows, try_accept_open,
    };
    // The switch governs full replacements only: the `all` claims go and cannot
    // be made again while it is on; a helper claim (`own`) stays and can still be made.
    let replacing = |caps: &[&str]| {
        use crate::modhost::vm::discovery::{DiscoveredAddon, Extensions};
        let root = std::env::temp_dir();
        Host::for_addon(&DiscoveredAddon {
            id: "switch_test".into(),
            name: "switch_test".into(),
            entry: root.join("main.lua"),
            script_root: root.clone(),
            package_root: root.clone(),
            module_dirs: vec![],
            resource_dirs: vec![],
            api: Some("eqoa/1".into()),
            capabilities_declared: true,
            requested_capabilities: caps.iter().map(|c| (*c).to_string()).collect(),
            extensions: Extensions {
                replaces: vec!["loot".into(), "merchant".into(), "bank".into()],
                ..Default::default()
            },
            initially_enabled: true,
            mods_root: None,
        })
        .unwrap()
    };

    reset_all_for_test();
    let loot = replacing(&["eqoa.windows.takeover"]);
    let other = replacing(&["eqoa.windows.takeover"]);
    loot.execute("assert(eqoa.windows.takeover('loot', {scope = 'all'}))")
        .unwrap();
    other
        .execute("assert(eqoa.windows.takeover('merchant', {scope = 'all'})); assert(eqoa.windows.takeover('bank'))")
        .unwrap();
    assert!(TakeoverKind::ALL.into_iter().all(is_taken));
    set_use_game_windows(true);
    assert!(!is_taken(TakeoverKind::Loot) && !is_taken(TakeoverKind::Merchant), "the full replacements are released");
    assert!(is_taken(TakeoverKind::Bank), "the helper claim stays");
    assert!(!try_accept_open(
        TakeoverKind::Loot,
        Some(17),
        Some(17),
        None
    ));
    loot.execute(
        "local ok,e=eqoa.windows.takeover('loot', {scope = 'all'}); assert(ok==nil and e.code=='unavailable')",
    )
    .unwrap();
    loot.execute("assert(eqoa.windows.takeover('loot'), 'a helper claim while the switch is on')")
        .unwrap();
    set_use_game_windows(false);
    loot.execute("assert(eqoa.windows.takeover('loot', {scope = 'all'}))")
        .unwrap();
    reset_all_for_test();
}

#[test]
fn host_service_events_reach_lua_from_their_producers() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::core as native_core;
    use crate::modhost::api::events as native_events;
    use crate::modhost::ui::pointer as pointer_api;
    use winit::event::{
        DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
    };

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    native_core::CORE.with(|core| {
        let mut core = core.borrow_mut();
        *core = native_core::Core::default();
        core.view.in_world = true;
    });
    host.lua.globals().set("service_events", host.lua.create_sequence_from(SERVICE_EVENTS.iter().copied()).unwrap()).unwrap();
    install_field_check(&host).unwrap();
    host.execute(
        r#"
        seen = {}
        for _, name in ipairs(service_events) do
            assert(eqoa.capabilities.has('eqoa.events.' .. name), name)
            assert(eqoa.events.on(name, function(e) seen[name] = e; note_event(name, e) end))
        end
        assert(eqoa.events.after(0, function(e) seen.timer = e end))
        assert(eqoa.events.on('chat.message', function() end))
    "#,
    )
    .unwrap();
    pointer_api::position([10., 20.], true, (100, 100));
    let device_id = DeviceId::dummy();
    pointer_api::observe(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        },
        (100, 100),
    );
    pointer_api::observe(
        &WindowEvent::MouseWheel {
            device_id,
            delta: MouseScrollDelta::LineDelta(0., 1.),
            phase: TouchPhase::Moved,
        },
        (100, 100),
    );

    host.execute(
        r#"
        assert(eqoa.actions.assist())
        assert(eqoa.actions.batch({{kind='assist'}, {kind='assist'}}))
    "#,
    )
    .unwrap();
    for _ in 0..6 {
        native_core::iteration(true);
        action_broker::dispatch_all_for_test();
        native_events::dispatch(&host).unwrap();
    }
    for _ in 0..1050 {
        native_core::observe_text("overflow fixture", [1.; 4]);
    }
    native_events::dispatch(&host).unwrap();
    host.execute(
        r#"
        local missing = {}
        for _, name in ipairs(service_events) do
            if not seen[name] then missing[#missing + 1] = name end
        end
        assert(#missing == 0, 'Host did not emit: ' .. table.concat(missing, ', '))
        assert(seen['pointer.pressed'].data.x == 10)
        assert(seen['batch.result'].data.completed == 2)
        -- code/reason: only a refusal or failure; detail: only an action that reports what it did
        fields('actions.ActionResult', seen['action.result'].data, 'code reason detail')
        -- code/reason: only a batch that stopped or failed; failed_step: only when a step failed
        fields('actions.BatchResult', seen['batch.result'].data, 'code reason failed_step')
        assert(seen['events.dropped'].data.count > 0)
        event_fields(seen, service_events)
    "#,
    )
    .unwrap();
}

#[test]
fn native_capabilities_are_probeable_and_stubs_diagnose_even_when_caught() {
    let h = Host::new().unwrap();
    h.execute(
        r#"
        assert(eqoa.api == 'eqoa/1')
        assert(eqoa.capabilities.has('eqoa.capabilities.get'))
        assert(eqoa.capabilities.get('eqoa.camera.get').status == 'supported')
        assert(eqoa.capabilities.get('eqoa.actions.move').status == 'unknown')
        assert(eqoa.capabilities.get('eqoa.no_such_symbol').status == 'unknown')
        assert(eqoa.actions.move == nil) -- not a name of the API: nil, with a diagnostic naming it
        local ok = pcall(function() return eqoa.player.misspelled end)
        assert(ok)
    "#,
    )
    .unwrap();
    let logs = h.drain_logs().unwrap();
    assert!(logs.iter().any(|s| s.contains("eqoa.actions.move")));
    assert!(logs.iter().any(|s| s.contains("eqoa.player.misspelled")));
}

#[test]
fn native_pregame_getters_do_not_fabricate_world_or_hud_claims() {
    let h = Host::new().unwrap();
    h.execute(
        r#"
        assert(eqoa.client.get().in_world == false)
        local p,e = eqoa.player.get()
        assert(p == nil and e.code == 'not_in_world')
        local claim,e = eqoa.hud.hide('health')
        assert(claim == nil and e.code == 'not_in_world')
        local owners,e = eqoa.hud.hidden_by('all')
        assert(owners == nil and e.code == 'unavailable')
        assert(eqoa.input.get().pad == nil)
        local ok = pcall(function() eqoa.api = 'changed' end)
        assert(not ok)
    "#,
    )
    .unwrap();
}

#[test]
fn native_events_allow_removal_during_dispatch_and_report_real_overflow() {
    use crate::modhost::api::core::{CORE, Core};
    use crate::modhost::api::events as native_events;
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let h = Host::new().unwrap();
    h.execute("calls={};eqoa.events.on('chat.message',function(e) calls[#calls+1]='first';eqoa.events.off(second) end);second=eqoa.events.on('chat.message',function() calls[#calls+1]='second' end);eqoa.events.once('chat.message',function() calls[#calls+1]='once' end);eqoa.events.on('events.dropped',function(e) dropped=e.data.count end);eqoa.events.after(0,function() timer_called=true end)").unwrap();
    crate::modhost::api::core::observe_text("one", [1.0; 4]);
    native_events::dispatch(&h).unwrap();
    h.execute("assert(table.concat(calls,',')=='first,once');assert(timer_called)")
        .unwrap();
    for _ in 0..300 {
        crate::modhost::api::core::observe_text("burst", [1.0; 4]);
    }
    native_events::dispatch(&h).unwrap();
    h.execute("assert(dropped==nil);assert(#calls==257) -- one of the 256 retained slots is the render event's")
        .unwrap();
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#calls==302 and dropped==nil)").unwrap();
    for _ in 0..1300 {
        crate::modhost::api::core::observe_text("overflow", [1.0; 4]);
    }
    native_events::dispatch(&h).unwrap();
    h.execute("assert(dropped==276 and #calls==555)").unwrap();
}

#[test]
fn native_input_claims_conflict_across_vms_and_release_on_vm_exit() {
    crate::modhost::ui::input::reset_input_state();
    let a = Host::new().unwrap();
    let b = Host::new().unwrap();
    a.execute("claim=assert(eqoa.input.claim('Enter',true));assert(eqoa.input.capture_text(true))")
        .unwrap();
    b.execute("local v,e=eqoa.input.claim('Enter');assert(v==nil and e.code=='busy')")
        .unwrap();
    drop(a);
    b.execute("claim=assert(eqoa.input.claim('Enter'));assert(eqoa.input.release(claim)==true);assert(eqoa.input.release(claim)==false)").unwrap();
}

#[test]
fn native_settings_reject_nonplain_data_and_wait_for_a_real_writer() {
    let h = Host::new().unwrap();
    h.execute("for _,v in ipairs({{[1]=true,[3]=true},{[1]=true,a=true},setmetatable({},{}),{fn=function()end}}) do local ok,e=eqoa.settings.save(v);assert(ok==nil and e.code=='invalid_argument') end;local ok,e=eqoa.settings.save({size=20});assert(ok==nil and e.code=='unavailable')").unwrap();
}

#[test]
fn native_iteration_shares_instruction_budget_across_entry_and_callbacks() {
    let h = Host::new().unwrap();
    h.execute("SERVICES.register_callback(SERVICES.callback_type.Save,function() for i=1,2500000 do end;return 1 end)").unwrap();
    let entry = h.compile("for i=1,2500000 do end").unwrap();
    h.frame_entry(&entry).unwrap();
    assert!(
        h.callback(2, mlua::Value::Nil).is_err(),
        "entry and Save must share one 4M instruction budget"
    );
    h.end_iteration();
    assert!(
        h.callback(2, mlua::Value::Nil).is_ok(),
        "new top-level boundary replenishes the budget"
    );
}
#[test]
fn native_subscriber_heap_exhaustion_is_terminal() {
    let h = Host::new().unwrap();
    h.execute("eqoa.events.on('chat.message',function() local x=string.rep('x',32*1024*1024) end)")
        .unwrap();
    crate::modhost::api::core::observe_text("heap test", [1.0; 4]);
    assert!(crate::modhost::api::events::dispatch(&h).is_err());
}

#[test]
fn native_storage_quota_combines_private_files_default_settings_and_named_profiles() {
    use crate::modhost::profiles::{Document, Store};
    use crate::modhost::vm::storage::Storage;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let config = std::env::temp_dir().join(format!(
        "eqoa-native-quota-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let key = "a".repeat(64);
    let storage = Storage::new(Some(config.clone()));
    storage
        .save_encoded(&key, &serde_json::json!("old"))
        .unwrap();
    let data = storage.files_dir(&key).unwrap();
    std::fs::create_dir_all(data.join("files")).unwrap();
    let file = std::fs::File::create(data.join("files/large.bin")).unwrap();
    file.set_len(16 * 1024 * 1024 - 8).unwrap();
    drop(file);
    assert!(
        storage
            .save_encoded(&key, &serde_json::json!("too large"))
            .is_err(),
        "settings must share the file quota"
    );
    assert_eq!(
        std::fs::read_to_string(storage.profile_path(&key).unwrap()).unwrap(),
        "\"old\""
    );
    let store = Store::new(Some(config.clone()));
    let mut doc = Document::empty();
    doc.addons.insert(key.clone(), serde_json::json!("x"));
    store.write("First", &doc).unwrap();
    assert!(
        store.write("Second", &doc).is_err(),
        "saved profiles must share the mod aggregate quota"
    );
    assert!(
        crate::modhost::vm::sandbox::check_quota(&data, &data.join("new.bin"), 1).is_err(),
        "file writes must include existing settings"
    );
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn native_events_share_one_retention_limit_for_sources_and_resource_completions() {
    use crate::modhost::api::core::{CORE, Core};
    use crate::modhost::api::events as native_events;
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let h = Host::new().unwrap();
    h.execute("seen=0;resources=0;dropped=0;eqoa.events.on('chat.message',function() seen=seen+1 end);eqoa.events.on('resource.ready',function() seen=seen+1;resources=resources+1 end);eqoa.events.on('events.dropped',function(e) dropped=dropped+e.data.count end)").unwrap();
    for _ in 0..200 {
        crate::modhost::api::core::observe_text("queued", [1.0; 4]);
    }
    for _ in 0..100 {
        native_events::resource(&h.lua, "texture", mlua::Value::Nil, None).unwrap();
    }
    native_events::dispatch(&h).unwrap();
    h.execute("assert(seen==255 and resources==55 and dropped==0)")
        .unwrap();
    native_events::dispatch(&h).unwrap();
    h.execute("assert(seen==300 and resources==100 and dropped==0)")
        .unwrap();
    h.execute("seen=0;resources=0;dropped=0").unwrap();
    for _ in 0..1300 {
        native_events::resource(&h.lua, "texture", mlua::Value::Nil, None).unwrap();
    }
    native_events::dispatch(&h).unwrap();
    h.execute("assert(seen==253 and resources==253 and dropped==276)")
        .unwrap();
    for _ in 0..4 {
        native_events::dispatch(&h).unwrap();
    }
    h.execute("assert(seen==1024 and resources==1024 and dropped==276)")
        .unwrap();
}

#[test]
fn native_memory_exhaustion_cannot_be_swallowed_by_nested_pcall() {
    let h = Host::new().unwrap();
    let result = h.execute(
        "pcall(function() pcall(function() local x=string.rep('x',32*1024*1024) end) end)",
    );
    assert!(
        result.is_err(),
        "heap exhaustion must escape every protected call and fail this VM boundary"
    );
}

#[test]
fn native_events_enforce_two_mebibyte_payload_retention_without_losing_dispatch_backlog() {
    use crate::modhost::api::core::{CORE, Core};
    use crate::modhost::api::events as native_events;
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let h = Host::new().unwrap();
    h.execute("count=0;lost=0;eqoa.events.on('chat.message',function() count=count+1 end);eqoa.events.on('events.dropped',function(e) lost=e.data.count end)").unwrap();
    for _ in 0..1000 {
        crate::modhost::api::core::observe_text(&"x".repeat(8192), [1.0; 4]);
    }
    native_events::dispatch(&h).unwrap();
    h.execute("assert(count>200 and count<256);assert(lost+count==1000)")
        .unwrap();
}


#[test]
fn review_fix_m4_native_binding_preserves_runtime_io_and_argument_error_taxonomy() {
    let h = Host::new().unwrap();
    crate::modhost::api::bind(
        &h.lua,
        "text",
        "localized",
        h.lua
            .create_function(|_, (): ()| -> mlua::Result<()> {
                Err(mlua::Error::runtime("backend upload failed"))
            })
            .unwrap(),
    )
    .unwrap();
    h.execute("local v,e=eqoa.text.localized();assert(v==nil and e.code=='failed')")
        .unwrap();
    for (kind, expected) in [
        (std::io::ErrorKind::PermissionDenied, "permission_denied"),
        (std::io::ErrorKind::NotFound, "not_found"),
        (std::io::ErrorKind::Other, "io_error"),
    ] {
        crate::modhost::api::bind(
            &h.lua,
            "text",
            "localized",
            h.lua
                .create_function(move |_, (): ()| -> mlua::Result<()> {
                    Err(mlua::Error::external(std::io::Error::new(
                        kind,
                        "backend IO failure",
                    )))
                })
                .unwrap(),
        )
        .unwrap();
        h.execute(&format!(
            "local v,e=eqoa.text.localized();assert(v==nil and e.code=='{expected}')"
        ))
        .unwrap();
    }
    crate::modhost::api::bind(
        &h.lua,
        "text",
        "localized",
        h.lua.create_function(|_, _: mlua::Table| Ok(())).unwrap(),
    )
    .unwrap();
    h.execute("local v,e=eqoa.text.localized(false);assert(v==nil and e.code=='invalid_argument')")
        .unwrap();
    assert!(
        h.drain_logs()
            .unwrap()
            .iter()
            .any(|line| line.contains("backend upload failed") && line.contains("failed"))
    );
}

#[test]
fn review_fix_l2_experience_threshold_is_for_the_requested_level() {
    let h = Host::new().unwrap();
    for level in [1, 2, 50, 51, 59] {
        h.execute(&format!(
            "assert(eqoa.player.experience_for_level({level})=={})",
            crate::hud::exp_for_level(level)
        ))
        .unwrap();
    }
    h.execute("assert(eqoa.player.experience_for_level(0)==nil);assert(eqoa.player.experience_for_level(60)==nil);local v,e=eqoa.player.experience_for_level('2');assert(v==nil and e.code=='invalid_argument')").unwrap();
}

#[test]
fn review_fix_l3_capability_prefixes_match_complete_dotted_segments() {
    let h = Host::new().unwrap();
    h.execute(r#"
        assert(#eqoa.capabilities.list('eqoa.play')==0)
        local subtree=eqoa.capabilities.list('eqoa.player')
        assert(#subtree>=3)
        for _,descriptor in ipairs(subtree) do assert(descriptor.path=='eqoa.player' or descriptor.path:sub(1,12)=='eqoa.player.') end
        assert(#eqoa.capabilities.list('eqoa.player.get')==1)
        assert(#eqoa.capabilities.list()==#eqoa.capabilities.list(''))
    "#).unwrap();
}

#[test]
fn perf_review_m4_overflow_diagnostic_survives_discard() {
    use crate::modhost::api::core as native_core;
    use crate::modhost::api::events as native_events;
    native_core::CORE.with(|c| *c.borrow_mut() = native_core::Core::default());
    native_core::discard_deferred();
    let h = Host::new().unwrap();
    for _ in 0..8193 {
        native_core::defer(1, |_| {});
    }
    native_events::clear(&h);
    native_core::discard_deferred();
    let logs = h.drain_logs().unwrap();
    assert!(
        logs.iter()
            .any(|l| l.contains("source.capture") && l.contains("overflow")),
        "overflow loss vanished: {logs:?}"
    );
}
#[test]
fn perf_review_m5_generation_drop_is_diagnosed_and_marked() {
    use crate::modhost::api::core as native_core;
    native_core::CORE.with(|c| *c.borrow_mut() = native_core::Core::default());
    native_core::discard_deferred();
    let h = Host::new().unwrap();
    native_core::observe_text("old-world secret", [1.; 4]);
    native_core::CORE.with(|c| c.borrow_mut().reset("zone"));
    native_core::flush_deferred();
    let logs = h.drain_logs().unwrap();
    assert!(
        logs.iter().any(|l| l.contains("source.generation")),
        "generation loss vanished: {logs:?}"
    );
    native_core::CORE.with(|c| {
        let c = c.borrow();
        assert!(c.events.iter().any(|e| e.name == "events.dropped"
            && e.data["streams"][0] == "source.generation"
            && e.data["count"] == 1));
        assert!(!c.events.iter().any(|e| e.name == "chat.message"));
    });
    assert!(!logs.iter().any(|l| l.contains("old-world secret")));
}
#[test]
fn perf_review_l1_chat_scroll_preserves_source_order() {
    use crate::modhost::api::core as native_core;
    native_core::CORE.with(|c| *c.borrow_mut() = native_core::Core::default());
    native_core::discard_deferred();
    let _h = Host::new().unwrap();
    native_core::observe_text("preceding line", [1.; 4]);
    crate::modhost::chat_history::key(19, true);
    native_core::flush_deferred();
    native_core::CORE.with(|c| {
        let c = c.borrow();
        let names = c.events.iter().map(|e| e.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names, ["chat.message", "chat.history_scroll"]);
    });
    crate::modhost::chat_history::key(19, false);
}

#[test]
fn perf_review_m5_generation_drop_is_visible_when_discarded_without_flush() {
    use crate::modhost::api::core as native_core;
    use crate::modhost::api::events as native_events;
    native_core::CORE.with(|c| *c.borrow_mut() = native_core::Core::default());
    native_core::discard_deferred();
    let h = Host::new().unwrap();
    native_core::observe_text("old-world secret", [1.; 4]);
    native_core::CORE.with(|c| c.borrow_mut().reset("zone"));
    native_events::clear(&h);
    let logs = h.drain_logs().unwrap();
    assert!(logs.iter().any(|l| l.contains("source.generation")));
    assert!(!logs.iter().any(|l| l.contains("old-world secret")));
}

#[test]
fn player_stats_api() {
    use crate::modhost::api::core::{CORE, Core};
    use serde_json::json;

    // Negative control: pregame / not in world
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let h = Host::new().unwrap();
    h.execute(
        r#"
        local s, err = eqoa.player.stats()
        assert(s == nil and err.code == 'not_in_world', "must fail when not in world")
    "#,
    )
    .unwrap();

    // In world with populated player_stats
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.view.in_world = true;
        c.view.phase = "world";
        c.view.player_stats = Some(json!({
            "rows": [
                { "name": "strength", "word": 226, "stat_id": 0, "current": 120, "base": 100, "min": 100, "max": 100, "change": 20, "shift": "raised" },
                { "name": "armor", "word": 242, "stat_id": 14, "current": 45, "base": 45, "min": 45, "max": 45, "change": 0, "shift": "same" },
            ],
            "strength": { "name": "strength", "word": 226, "stat_id": 0, "current": 120, "base": 100, "min": 100, "max": 100, "change": 20, "shift": "raised" },
            "armor": { "name": "armor", "word": 242, "stat_id": 14, "current": 45, "base": 45, "min": 45, "max": 45, "change": 0, "shift": "same" },
        }));
    });

    h.execute(
        r#"
        local s, err = eqoa.player.stats()
        assert(err == nil, "must succeed in world")
        assert(s ~= nil, "stats table must exist")
        assert(s.strength.current == 120, "current strength")
        assert(s.strength.base == 100, "base strength")
        assert(s.strength.shift == "raised", "shift raised")
        assert(s.strength.change == 20, "change 20")
        assert(s.armor.current == 45, "current armor")
        assert(s.armor.shift == "same", "shift same")
        assert(#s.rows == 2, "rows count")
        assert(s.rows[1].name == "strength", "first row name")
    "#,
    )
    .unwrap();
}

#[test]
fn actions_assist_and_summary_api() {
    use crate::modhost::api::core::{CORE, Core};

    crate::modhost::api::broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let h = Host::for_addon(&crate::modhost::vm::discovery::DiscoveredAddon {
        id: "test_r3_actions".into(),
        name: "test_r3_actions".into(),
        entry: std::env::temp_dir().join("main.lua"),
        script_root: std::env::temp_dir(),
        package_root: std::env::temp_dir(),
        module_dirs: vec![std::env::temp_dir()],
        resource_dirs: vec![std::env::temp_dir()],
        api: Some("eqoa/1".into()),
        capabilities_declared: true,
        requested_capabilities: vec!["eqoa.actions.assist".into(), "eqoa.actions.open_window".into()],
        extensions: Default::default(),
        initially_enabled: true,
        mods_root: None,
    })
    .unwrap();
    // Without eqoa.actions.assist capability: refused with permission_denied.
    let denied = Host::for_addon(&crate::modhost::vm::discovery::DiscoveredAddon {
        id: "test_r3_no_cap".into(),
        name: "test_r3_no_cap".into(),
        entry: std::env::temp_dir().join("main.lua"),
        script_root: std::env::temp_dir(),
        package_root: std::env::temp_dir(),
        module_dirs: vec![std::env::temp_dir()],
        resource_dirs: vec![std::env::temp_dir()],
        api: Some("eqoa/1".into()),
        capabilities_declared: true,
        requested_capabilities: Vec::new(),
        extensions: Default::default(),
        initially_enabled: true,
        mods_root: None,
    })
    .unwrap();
    denied
        .execute(
            r#"
        local ok, err = eqoa.actions.assist()
        assert(ok == nil and err.code == 'permission_denied', "assist requires capability")
    "#,
        )
        .unwrap();

    // Outside a gesture (with Host::new() capability bypass / declared cap): reaches in-world gate directly.
    h.execute(
        r#"
        local ok, err = eqoa.actions.assist()
        assert(ok == nil and err.code == 'not_in_world', "assist not in world without gesture")
        local ok2, err2 = eqoa.actions.open_window("summary")
        assert(ok2 == nil and err2.code == 'not_in_world', "summary not in world")
        local ok3, err3 = eqoa.actions.open_window("unsupported_window")
        assert(ok3 == nil and err3.code == 'invalid_argument', "unsupported window")
        eqoa.input.bind({ id = "assist_go", label = "Assist Go", default_key = "9" }, function()
            last_req, last_err = eqoa.actions.assist()
        end)
    "#,
    )
    .unwrap();
    let press_k = || {
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        crate::modhost::api::events::dispatch(&h).unwrap();
    };
    press_k();
    h.execute("assert(last_req == nil and last_err.code == 'not_in_world', 'assist not in world')")
        .unwrap();

    // In world: queue assist inside bound key gesture
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.view.in_world = true;
    });

    crate::modhost::api::actions::take_action_requests(); // drain any leftover
    press_k();
    h.execute("assert(last_req ~= nil and last_err == nil, 'assist queued with RequestId')")
        .unwrap();
    assert_eq!(crate::modhost::api::broker::queued_kinds_for_test(), vec!["assist"]);
    assert_eq!(
        crate::modhost::api::broker::dispatch_all_for_test(),
        vec!["assist"],
        "accepted assist must reach broker dispatch"
    );
    crate::modhost::api::broker::reset_all_for_test();

    h.execute(
        r#"
        local ok, err = eqoa.actions.open_window("summary")
        assert(ok ~= nil and err == nil, "summary queued")
    "#,
    )
    .unwrap();
    assert_eq!(crate::modhost::api::broker::queued_kinds_for_test(), vec!["open_window"]);
    crate::modhost::api::broker::reset_all_for_test();
    let reqs2 = crate::modhost::api::actions::take_action_requests();
    assert!(!reqs2.assist, "assist must not be requested");
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn hud_frame_and_layout_and_visible() {
    use crate::modhost::api::core::{CORE, Core};

    // Negative control: not in world -> visible is false
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let h = Host::new().unwrap();
    h.execute(
        r#"
        assert(eqoa.hud.visible("health") == false, "not in world visible is false")
        assert(eqoa.hud.visible() == false, "not in world visible is false")
    "#,
    )
    .unwrap();

    // In world
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.view.in_world = true;
    });

    h.execute(
        r#"
        assert(eqoa.hud.visible("health") == true, "health visible in world")
        assert(eqoa.hud.visible("target") == true, "target visible in world")
        local f = eqoa.hud.frame()
        assert(f.width == 640 and f.height == 448, "default 640x448 frame")
        local custom_f = eqoa.hud.frame({ width = 1280, height = 720 })
        assert(custom_f.window_width == 1280 and custom_f.window_height == 720, "custom resolution")

        local l = eqoa.hud.layout()
        assert(l.player.health ~= nil, "player health rect")
        assert(l.target.health ~= nil, "target health rect")
        assert(l.target_of_target == nil, "tot removed from layout API")
        assert(#l.group_members == 4, "4 group members")
        assert(l.group_members[1].health ~= nil, "member 1 health")
        assert(l.pet.panel ~= nil, "pet panel")
    "#,
    )
    .unwrap();
}

#[test]
fn options_toggle_and_get() {
    let h = option_test_host("my_custom_mod");
    install_field_check(&h).unwrap();

    // Negative control: invalid argument
    h.execute(
        r#"
        local ok, err = eqoa.options.toggle("invalid")
        assert(ok == nil and err.code == 'invalid_argument', "toggle invalid arg")
        local ok2, err2 = eqoa.options.toggle({})
        assert(ok2 == nil and err2.code == 'invalid_argument', "toggle missing id")
    "#,
    )
    .unwrap();

    // Valid registration under the caller's real addon ID
    h.execute(
        r#"
        local t, err = eqoa.options.toggle({ id = "test_opt", label = "Test Option", default = true })
        assert(err == nil, "toggle registered")
        fields('options.Toggle', t)
        assert(t.id == "test_opt")
        assert(t.value == true)
        local val = eqoa.options.get("test_opt")
        assert(val == true, "get toggle matches")
    "#,
    )
    .unwrap();

    // Change setting via real addon ID
    let item_val = crate::modhost::ui::toggles::get_toggle("my_custom_mod", "test_opt");
    assert_eq!(item_val, Some(true));
    crate::modhost::ui::toggles::set_toggle("my_custom_mod", "test_opt", false);

    h.execute(
        r#"
        local val = eqoa.options.get("test_opt")
        assert(val == false, "updated toggle value")
    "#,
    )
    .unwrap();

    // Second mod with the same toggle id ("test_opt") does not collide with my_custom_mod
    let h2 = option_test_host("other_custom_mod");
    h2.execute(
        r#"
        local t, err = eqoa.options.toggle({ id = "test_opt", label = "Other Option", default = true })
        assert(err == nil and t.value == true, "second mod gets its own toggle state")
        assert(eqoa.options.get("test_opt") == true)
    "#,
    )
    .unwrap();
    assert_eq!(
        crate::modhost::ui::toggles::get_toggle("my_custom_mod", "test_opt"),
        Some(false),
        "first mod toggle state preserved"
    );

    // Disabling a mod hides its option rows and key rows
    crate::modhost::controls::register("my_custom_mod", "act", "7", "Custom Act");
    assert!(
        crate::modhost::ui::toggles::active_mod_items()
            .iter()
            .any(|(_, label)| label == "Test Option")
    );
    assert_eq!(
        crate::modhost::controls::dispatch_keypress("7"),
        Some(("my_custom_mod".into(), "act".into())),
        "the key fires while the mod is on"
    );
    let rows_before = crate::modhost::controls::extra_rows();
    crate::modhost::ui::toggles::set_addon_enabled("my_custom_mod", false);
    crate::modhost::controls::set_addon_enabled("my_custom_mod", false);
    assert!(
        !crate::modhost::ui::toggles::active_mod_items()
            .iter()
            .any(|(_, label)| label == "Test Option"),
        "disabled mod option row disappears"
    );
    assert_eq!(
        crate::modhost::controls::extra_rows(),
        rows_before - 1,
        "disabled mod bind row disappears"
    );
    assert_eq!(
        crate::modhost::controls::dispatch_keypress("7"),
        None,
        "disabled mod keybind does not fire"
    );
    crate::modhost::ui::toggles::reset_in_memory();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn input_bind_and_fonts_game() {
    let h = Host::new().unwrap();

    // Negative control: invalid argument
    h.execute(
        r#"
        local ok, err = eqoa.input.bind("not_table")
        assert(ok == nil and err.code == 'invalid_argument', "bind invalid arg")
        local ok2, err2 = eqoa.input.bind({})
        assert(ok2 == nil and err2.code == 'invalid_argument', "bind missing id")
    "#,
    )
    .unwrap();

    // Valid bind registration and HUD layer negative controls outside world
    h.execute(
        r#"
        local ok, err = eqoa.binds.register("toggle_stats", "b", "Stats")
        assert(ok == true and err == nil, "bind registered via eqoa.binds.register")

        -- Negative controls: outside world returns not_in_world
        local res, err_text = eqoa.hud.text({ x = 10, y = 20, text = "Test" })
        assert(res == nil and err_text.code == "not_in_world", "hud.text outside world returns not_in_world")

        local res_g, err_g = eqoa.hud.gauge({ x = 10, y = 20, art = 9, fill = 0.5 })
        assert(res_g == nil and err_g.code == "not_in_world", "hud.gauge outside world returns not_in_world")

        local res_i, err_i = eqoa.hud.image({ ui_id = 25, x = 10, y = 20, w = 100 })
        assert(res_i == nil and err_i.code == "not_in_world", "hud.image outside world returns not_in_world")
    "#,
    )
    .unwrap();
}

#[test]
fn controls_page_rebind_and_negative_control() {
    let entries_before = crate::bindpage::defaults();
    let _ = crate::modhost::controls::register("mod_test", "custom_key", "y", "Custom Action");
    let entries_after = crate::bindpage::defaults();
    assert_eq!(
        entries_after,
        entries_before + 1,
        "ControlsPage defaults entry shifted down by 1 extra row"
    );

    // Negative control: old key does not fire after rebind
    assert!(crate::modhost::controls::set_key(
        "mod_test",
        "custom_key",
        "9"
    ));
    assert_eq!(
        crate::modhost::controls::get_key("mod_test", "custom_key"),
        Some("9".into())
    );
    assert_eq!(
        crate::modhost::controls::dispatch_keypress("y"),
        None,
        "old key does not fire"
    );
    assert_eq!(
        crate::modhost::controls::dispatch_keypress("9"),
        Some(("mod_test".into(), "custom_key".into())),
        "new key fires"
    );
}

#[test]
fn entity_and_group_power_fractions() {
    use crate::modhost::api::core::CORE;
    use serde_json::json;

    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.view.in_world = true;
        c.view.phase = "world";
        c.view.player = json!({ "id": 1, "target_id": 2 });
        c.view.entities = vec![
            json!({
                "id": 1,
                "name": "Self",
                "hp_fraction": 1.0,
                "power": 0.85,
                "kind": "player",
                "class_code": 2,
            }),
            json!({
                "id": 2,
                "name": "Target",
                "hp_fraction": 0.5,
                "power": null, // negative control: server sent no power
                "kind": "npc",
                "class_code": 0,
            }),
        ];
        c.view.group = json!({
            "in_group": true,
            "self_leader": true,
            "members": [
                { "id": 1, "name": "Self", "active": true, "hp_fraction": 1.0, "power": 0.85 },
                { "id": 3, "name": "Cleric", "active": true, "hp_fraction": 0.9, "power": 0.4 },
            ],
            "raid": [],
            "invites": [],
        });
    });

    let h = Host::new().unwrap();
    h.execute(
        r#"
        local entities = eqoa.entities.list()
        assert(#entities == 2, "2 entities")
        assert(entities[1].power == 0.85, "self power fraction 0.85")
        assert(entities[2].power == nil, "negative control: target power nil when not sent")

        local grp = eqoa.group.get()
        assert(grp.in_group == true, "in group")
        assert(#grp.members == 2, "2 members")
        assert(grp.members[1].power == 0.85, "member 1 power")
        assert(grp.members[2].power == 0.4, "member 2 power")
    "#,
    )
    .unwrap();
}

#[test]
fn hud_layer_draw_calls_and_queue() {
    use crate::modhost::ui::hud_layer;
    use crate::modhost::api::session;
    use crate::modhost::api::core::CORE;

    CORE.with(|c| {
        c.borrow_mut().view.in_world = true;
    });

    let h = Host::new().unwrap();
    session(&h.lua).borrow_mut().addon = "hud_layer_test".to_string();
    hud_layer::clear_all();

    h.execute(
        r#"
        local ok1, err1 = eqoa.hud.text({ x = 99, y = 35, text = "100%", scale = 0.6, align = "center", outline = true })
        assert(ok1 == true and err1 == nil, "hud.text succeeds in world")

        local ok2, err2 = eqoa.hud.gauge({ x = 30, y = 335, art = 9, fill = 0.75, lit = true })
        assert(ok2 == true and err2 == nil, "hud.gauge succeeds in world")

        local ok3, err3 = eqoa.hud.image({ ui_id = 25, x = 20, y = 300, w = 174 })
        assert(ok3 == true and err3 == nil, "hud.image succeeds in world")

        local ok4, err4 = eqoa.hud.panel({ x = 200, y = 54, w = 148, h = 132 })
        assert(ok4 == true and err4 == nil, "hud.panel succeeds in world")
    "#,
    )
    .unwrap();

    let mut count = 0;
    hud_layer::MOD_QUEUES.with(|q| {
        let map = q.borrow();
        if let Some(queue) = map.get("hud_layer_test") {
            count = queue.len();
        }
    });
    assert_eq!(count, 4, "all 4 commands queued");

    hud_layer::clear_all();
}

// Package metadata supplies identity exactly as discovery does in production.
fn option_test_host(id: &str) -> Host {
    use crate::modhost::vm::discovery::DiscoveredAddon;
    let root = std::env::temp_dir().join(format!("eqoa-option-test-mod-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.lua"), "-- fixture").unwrap();
    Host::for_addon(&DiscoveredAddon {
        id: id.into(),
        name: id.into(),
        entry: root.join("main.lua"),
        script_root: root.clone(),
        package_root: root.clone(),
        module_dirs: vec![root.clone()],
        resource_dirs: vec![root],
        api: Some("eqoa/1".into()),
        capabilities_declared: true,
        requested_capabilities: Vec::new(),
        extensions: Default::default(),
        initially_enabled: true,
        mods_root: None,
    })
    .unwrap()
}

#[path = "key_routing_tests.rs"]
mod key_routing_tests;


#[test]
fn option_and_bind_names_never_redirect_caller_identity() {
    crate::settings::testing::reset(false);
    crate::modhost::ui::toggles::set_storage_root(None);
    crate::modhost::ui::toggles::reset_in_memory();
    crate::modhost::controls::reset_in_memory();
    // each has its own key: a default never takes a key another mod has
    for (id, key) in [("test", "b"), ("mod", "9"), ("third_party", "y")] {
        let host = option_test_host(id);
        host.execute(
            &r#"
            assert(eqoa.options.get('example_option') == nil)
            local toggle = eqoa.options.toggle({id='example_option',default=true})
            assert(toggle.value == true)
            assert(eqoa.options.get('example_option') == true)
            assert(eqoa.options.set('example_option',false))
            assert(eqoa.options.get('example_option') == false)
            assert(eqoa.input.bind({id='toggle',label='Toggle Stats',default_key='@K@'}, function() end))
            assert(eqoa.binds.get('toggle') == '@K@')
            assert(eqoa.binds.register('toggle','@K@','Toggle Stats'))
        "#
            .replace("@K@", key),
        )
        .unwrap();
        assert_eq!(crate::modhost::ui::toggles::get_toggle(id, "example_option"), Some(false));
        assert!(crate::modhost::controls::get_key(id, "toggle").is_some());
        // nothing was redirected to another mod: it has no option and no key (it is not running, and it
        // has no built-in row either)
        assert_eq!(
            crate::modhost::ui::toggles::get_toggle("example_other", "example_option"),
            None
        );
        assert_eq!(
            crate::modhost::controls::get_key("example_other", "toggle"),
            None
        );
    }
    assert_eq!(
        crate::modhost::ui::toggles::get_toggle("unregistered", "example_option"),
        None
    );
    crate::modhost::ui::toggles::reset_in_memory();
    crate::modhost::controls::reset_in_memory();
    crate::settings::testing::reset(false);
}


#[test]
fn guarded_records_keep_cached_reads_missing_diagnostics_and_read_only_semantics() {
    let host = Host::new().unwrap();
    let record = crate::modhost::api::record(
        &host.lua,
        "eqoa.guard_fixture",
        &serde_json::json!({
            "name":"cached", "optional":null, "nested":{"value":7}
        }),
    )
    .unwrap();
    host.lua.globals().set("cached_record", record).unwrap();
    host.execute(
        r#"
        for i=1,1000 do
            assert(cached_record.name=='cached')
            assert(cached_record.nested.value==7)
            assert(cached_record.optional==nil)
        end
        assert(not pcall(function() cached_record.name='changed' end))
        assert(not pcall(function() cached_record.new_field=true end))
        assert(not pcall(function() cached_record.nested.value=8 end))
    "#,
    )
    .unwrap();
    assert!(
        host.drain_logs().unwrap().is_empty(),
        "known nullable fields stay silent"
    );
    host.execute("assert(cached_record.missing_field==nil)")
        .unwrap();
    let logs = host.drain_logs().unwrap();
    assert!(
        logs.iter()
            .any(|line| line.contains("eqoa.guard_fixture.missing_field")
                && line.contains("unknown_symbol"))
    );
    host.lua.gc_collect().unwrap();
    host.execute("assert(cached_record.name=='cached' and cached_record.nested.value==7)")
        .unwrap();
}

#[test]
fn guarded_record_lua_cycles_are_collectible_without_rust_registry_roots() {
    let lua = mlua::Lua::new();
    let cycle = || {
        let backing = lua.create_table().unwrap();
        backing.raw_set("value", 7).unwrap();
        let proxy = crate::modhost::api::guard(
            &lua,
            backing.clone(),
            "eqoa.gc_fixture",
            Some(vec!["value".into(), "self".into()]),
        )
        .unwrap();
        backing.raw_set("self", proxy.clone()).unwrap();
        assert_eq!(proxy.get::<u32>("value").unwrap(), 7);
    };
    // Warm callback/table allocator caches before measuring retained memory.
    for _ in 0..128 {
        cycle();
    }
    lua.gc_collect().unwrap();
    lua.gc_collect().unwrap();
    let baseline = lua.used_memory();
    for _ in 0..1024 {
        cycle();
    }
    lua.gc_collect().unwrap();
    lua.gc_collect().unwrap();
    assert!(
        lua.used_memory() <= baseline + 32 * 1024,
        "unreachable guarded Lua cycles retained memory: baseline={baseline}, after={}",
        lua.used_memory()
    );
}

#[test]
fn record_reuse_returns_fresh_values_after_a_change_and_the_same_table_when_unchanged() {
    use crate::modhost::api::core::CORE;
    let h = Host::new().unwrap();
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.view.in_world = true;
        c.view.player = serde_json::json!({"id": 1, "level": 10});
    });
    h.execute(
        r#"
        local a = eqoa.player.get()
        local b = eqoa.player.get()
        assert(rawequal(a, b), 'unchanged value is reused')
        assert(a.level == 10)
        assert(not pcall(function() a.level = 11 end), 'reused record stays read-only')
        f1 = eqoa.hud.frame()
        assert(rawequal(f1, eqoa.hud.frame()))
    "#,
    )
    .unwrap();
    CORE.with(|c| c.borrow_mut().view.player = serde_json::json!({"id": 1, "level": 11}));
    h.execute(
        r#"
        local c = eqoa.player.get()
        assert(c.level == 11, 'a changed value is never served stale')
        local d = eqoa.hud.frame({width = 320, height = 224})
        assert(not rawequal(d, f1), 'a different frame request is not served from the cache')
    "#,
    )
    .unwrap();
}

#[test]
fn record_reuse_caches_lists_with_fresh_tables_and_this_frames_records() {
    use crate::modhost::api::core::CORE;
    let h = Host::new().unwrap();
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.view.in_world = true;
        c.view.entities = serde_json::json!([
            {"id": 7, "name": "Rat", "kind": "npc", "position": {"x": 1.0, "y": 0.0, "z": 2.0}},
            {"id": 8, "name": "Bat", "kind": "npc", "position": {"x": 3.0, "y": 0.0, "z": 4.0}}
        ])
        .as_array()
        .unwrap()
        .clone();
    });
    h.execute(
        r#"
        local a = eqoa.entities.list()
        assert(#a == 2 and a[1].name == 'Rat' and a[2].name == 'Bat')
        local b = eqoa.entities.list()
        -- a list is the caller's own table (as before), its records are this frame's read-only ones
        assert(not rawequal(a, b), 'a list is a fresh table each call')
        assert(rawequal(a[1], b[1]), 'an unchanged record is reused instead of rebuilt')
        assert(not pcall(function() b[1].name = 'changed' end), 'reused records stay read-only')
        a[1] = false
        table.insert(a, 'extra')
        local c = eqoa.entities.list()
        assert(#c == 2 and c[1].name == 'Rat' and c[2].name == 'Bat', 'a caller edits only its own list')
    "#,
    )
    .unwrap();
    // One creature moves and the other despawns: the very next read has the new place, not a cache.
    CORE.with(|c| {
        c.borrow_mut().view.entities = serde_json::json!([
            {"id": 7, "name": "Rat", "kind": "npc", "position": {"x": 9.0, "y": 0.0, "z": 2.0}}
        ])
        .as_array()
        .unwrap()
        .clone();
    });
    h.execute(
        r#"
        local a = eqoa.entities.list()
        assert(#a == 1, 'a despawned creature is gone')
        assert(a[1].position.x == 9.0, 'a moved creature is read where it is now, not cached')
    "#,
    )
    .unwrap();
}

#[test]
fn hud_specs_with_metatable_defaults_and_plain_specs_both_read_their_fields() {
    use crate::modhost::ui::hud_layer;
    use crate::modhost::api::core::CORE;
    let h = Host::new().unwrap();
    CORE.with(|c| c.borrow_mut().view.in_world = true);
    hud_layer::clear_all();
    h.execute(
        r#"
        local defaults = setmetatable({}, {__index = {x = 7, y = 9, text = 'from defaults'}})
        assert(eqoa.hud.text(defaults))
        assert(eqoa.hud.text({x = 1, y = 2, text = 'plain', scale = 2}))
        local ok, e = eqoa.hud.text({y = 2, text = 'no x'})
        assert(ok == nil and e.code == 'invalid_argument')
    "#,
    )
    .unwrap();
    let queued =
        hud_layer::MOD_QUEUES.with(|q| q.borrow().values().flatten().cloned().collect::<Vec<_>>());
    let texts = queued
        .iter()
        .filter_map(|c| match c {
            hud_layer::HudCommand::Text {
                x, y, text, scale, ..
            } => Some((*x, *y, text.clone(), *scale)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(
        texts.contains(&(7.0, 9.0, "from defaults".to_string(), 1.0)),
        "{texts:?}"
    );
    assert!(
        texts.contains(&(1.0, 2.0, "plain".to_string(), 2.0)),
        "{texts:?}"
    );
    hud_layer::clear_all();
}

/// What a Lua value reads back as, driven by the JSON it was built from (a record's own fields are
/// hidden behind its proxy, so it is read key by key, as an addon reads it).
fn read_back(value: &mlua::Value, shape: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value as J;
    match (value, shape) {
        (mlua::Value::Table(t), J::Object(fields)) => {
            let mut out = serde_json::Map::new();
            for (k, v) in fields {
                let got: mlua::Value = t.get(k.as_str()).unwrap();
                if !matches!(got, mlua::Value::Nil) {
                    out.insert(k.clone(), read_back(&got, v));
                }
            }
            J::Object(out)
        }
        (mlua::Value::Table(t), J::Array(items)) => J::Array(
            items
                .iter()
                .enumerate()
                .map(|(i, v)| match t.raw_get::<mlua::Value>(i + 1).unwrap() {
                    mlua::Value::Nil => J::Null,
                    got => read_back(&got, v),
                })
                .collect(),
        ),
        (mlua::Value::Boolean(b), _) => J::Bool(*b),
        (mlua::Value::Number(n), _) => serde_json::json!(*n),
        (mlua::Value::Integer(n), _) => serde_json::json!(*n as f64),
        (mlua::Value::String(s), _) => J::String(s.to_str().unwrap().to_string()),
        (mlua::Value::UserData(_), _) => J::String("<userdata>".into()),
        other => panic!("unexpected {other:?}"),
    }
}

/// The one-call record build gives what the call-by-call one gives: the same fields, nested records,
/// arrays with a hole, `$ref` userdata and empty objects; read-only all through; a missing field
/// diagnosed. A record deeper than the build takes is left to the slow path (the control), and the
/// build is the one that ran for the rest (a counter, not an assumption).
#[test]
fn raw_record_build_matches_the_call_by_call_build() {
    use crate::modhost::api as native;
    use crate::modhost::api::record as record_raw;
    use serde_json::json;
    let h = Host::new().unwrap();
    let lua = &h.lua;
    let sample = json!({
        "id": 4294967295u64, "name": "Zu\u{f1}iga \u{1F409} Dragon", "level": 51, "hp_fraction": 0.5, "dead": false, "gone": null,
        "position": {"x": 1.5, "y": -2.0, "z": 1e9}, "empty": {}, "tags": ["a", null, "c"],
        "ref": {"$ref": "entity", "key": "7", "generation": 3, "incarnation": 9},
        "nested": [{"deep": {"x": 1}}, {"deep": {"x": 2}}],
    });
    let before = record_raw::builds();
    let fast = native::record(lua, "eqoa.entities.Entity", &sample).unwrap();
    assert_eq!(record_raw::builds(), before + 1, "the one-call build made it");
    let slow = native::record_slow(lua, "eqoa.entities.Entity", &sample).unwrap();
    let (a, b) = (read_back(&fast, &sample), read_back(&slow, &sample));
    assert_eq!(a, b);
    assert_eq!(a["name"], "Zu\u{f1}iga \u{1F409} Dragon");
    assert_eq!(a["position"]["z"], 1e9);
    assert_eq!(a["tags"], json!(["a", null, "c"]));
    assert_eq!(a["nested"][1]["deep"]["x"], 2.0);
    assert!(a.get("gone").is_none(), "a null field is absent");
    lua.globals().set("rec", fast.clone()).unwrap();
    h.execute(
        r#"
        assert(getmetatable(rec) == false, 'the metatable is hidden')
        assert(type(rec.ref) == 'userdata')
        assert(not pcall(function() rec.id = 1 end), 'a record is read-only')
        assert(not pcall(function() rec.position.x = 1 end), 'so is a nested one')
        assert(not pcall(function() rec.nested[1].deep.x = 5 end))
        assert(rec.tags[3] == 'c' and #rec.tags >= 1)
        local ok = pcall(function() return rec.misspelled end)
        assert(ok and rec.misspelled == nil)
        assert(rec.position.misspelled == nil)
    "#,
    )
    .unwrap();
    let logs = h.drain_logs().unwrap();
    assert!(logs.iter().any(|s| s.contains("eqoa.entities.Entity.misspelled")), "a missing field is diagnosed: {logs:?}");
    // control: past the depth the build takes, the call-by-call build makes it and the counter stays
    let mut deep = json!({"x": 1.0});
    for _ in 0..16 {
        deep = json!({ "in": deep });
    }
    let before = record_raw::builds();
    let value = native::record(lua, "eqoa.Deep", &deep).unwrap();
    assert_eq!(record_raw::builds(), before, "too deep for the one-call build");
    assert_eq!(read_back(&value, &deep), deep, "and still built");
    // arrays of plain values
    let numbers = json!([1, 2.5, "x", true]);
    let before = record_raw::builds();
    let value = native::record(lua, "eqoa.List", &numbers).unwrap();
    assert_eq!(record_raw::builds(), before + 1);
    assert_eq!(read_back(&value, &numbers), json!([1.0, 2.5, "x", true]));
}

/// A change event's `before` and `after` records are built when a handler reads them, not on delivery:
/// a handler reading only `after` leaves `before` unbuilt (the build counter, the control), and a
/// later read gives the same values as an eager build, the same table each time, read-only, an
/// absent record (`entity.added`) nil, a missing field still diagnosed.
#[test]
fn change_event_before_and_after_are_built_only_when_read() {
    use crate::modhost::api::core::{CORE, Core};
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::record as record_raw;
    use serde_json::json;
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let h = Host::new().unwrap();
    h.execute("seen = {}; eqoa.events.on('entity.changed', function(e) seen[#seen+1] = e; read_id = e.data.after.id end); eqoa.events.on('entity.added', function(e) added = e end)").unwrap();
    let rec = |name: &str, x: f64| json!({"id": 7, "name": name, "position": {"x": x, "y": 0.0, "z": 2.0}, "ref": {"$ref": "entity", "key": "7", "generation": 1, "incarnation": 1}});
    let emit = |name: &str, before: serde_json::Value, after: serde_json::Value| {
        CORE.with(|c| c.borrow_mut().emit(name, json!({"ref": after["ref"], "before": before, "after": after, "changed": ["position"]})))
    };
    emit("entity.changed", rec("Rat", 1.0), rec("Rat", 5.0));
    let before = record_raw::builds();
    native_events::dispatch(&h).unwrap();
    let delivered = record_raw::builds() - before;
    h.execute("assert(read_id == 7)").unwrap();
    // read-only handler of `after`: the data's other fields and `after` are built, `before` is not
    let read_before = record_raw::builds();
    h.execute("assert(seen[1].data.before.name == 'Rat' and seen[1].data.before.position.x == 1)").unwrap();
    assert_eq!(record_raw::builds() - read_before, 1, "reading `before` built it then (control: it was {delivered} builds to deliver)");
    // `ref`, `changed` and the nested records of `after` are built on first read too (a field at a
    // time): read them once before counting
    h.execute("local d = seen[1].data; assert(type(d.ref) == 'userdata' and d.changed[1] == 'position' and d.after.position.x == 5)").unwrap();
    let again = record_raw::builds();
    h.execute(
        r#"
        local d = seen[1].data
        assert(rawequal(d.before, d.before) and rawequal(d.after, d.after), 'the same table each time')
        assert(d.after.position.x == 5 and d.changed[1] == 'position' and type(d.ref) == 'userdata')
        assert(not pcall(function() d.before = 1 end), 'read-only')
        assert(not pcall(function() d.before.name = 'x' end), 'and its record too')
        assert(d.nope == nil)
    "#,
    )
    .unwrap();
    assert_eq!(record_raw::builds(), again, "no further builds for what was built");
    assert!(h.drain_logs().unwrap().iter().any(|s| s.contains("data.nope")), "a missing field is still diagnosed");
    // an entity.added has no `before`: nil, and no diagnostic for it
    emit("entity.added", json!(null), rec("Fox", 3.0));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(added.data.before == nil and added.data.after.name == 'Fox')").unwrap();
    assert!(!h.drain_logs().unwrap().iter().any(|s| s.contains("data.before")), "an absent `before` is not a missing field");
}

#[test]
fn only_payload_free_events_can_have_a_nil_record() {
    let host = Host::new().unwrap();
    install_field_check(&host).unwrap();
    host.execute(
        r#"
        local issues = field_issues('TestFixture.EmptyRecord', nil)
        assert(#issues == 1 and issues[1]:find('did not produce a record', 1, true),
            'an ordinary record must be a table even without declared fields')
        event_fields({enabled={}}, {'enabled'})
        "#,
    ).unwrap();
}

#[test]
fn a_capability_is_supported_or_unknown_and_has_only_path_status_children() {
    let host = Host::new().unwrap();
    host.execute(
        r#"
        local caps = eqoa.capabilities
        assert(caps.get('eqoa.capabilities').status == 'supported')
        -- a Capability has the fields path, status and children: no `round`, no `revision` (that is `eqoa.revision`), no `reason`
        for _, path in ipairs({'eqoa.capabilities.get', 'eqoa.client.get', 'eqoa.Error', 'eqoa.events.on', 'eqoa.actions', 'no.such.name'}) do
            local c = caps.get(path)
            assert(c.path == path and type(c.status) == 'string' and type(c.children) == 'table', path)
            assert(c.round == nil and c.revision == nil and c.reason == nil, path .. ' has a field of the old shape')
        end
        assert(caps.get('eqoa.actions').status == 'supported')
        assert(caps.get('no.such.name').status == 'unknown' and not caps.has('no.such.name'))
        assert(type(eqoa.revision) == 'number')
        for _, row in ipairs(caps.list('')) do assert(row.status == 'supported', row.path) end
        assert(caps.get('eqoa.chat.ChatMessage.sender').status == 'supported')
        assert(caps.get('eqoa.events.chat.message.data.sender').status == 'supported')
        -- names that were once listed only to say they are absent are gone: unknown, not "unsupported"
        for _, path in ipairs({
            'eqoa.chat.ChatMessage.channel_code', 'eqoa.chat.ChatMessage.outgoing', 'eqoa.events.chat.message.data.outgoing',
            'eqoa.hotbar.HotbarSlot.command', 'eqoa.hotbar.HotbarSlot.icon', 'eqoa.icons.SurfaceInfo.source_format',
            'eqoa.Error.retry_after', 'eqoa.actions.BatchResult.detail', 'eqoa.events.batch.result.data.detail',
            'eqoa.actions.move', 'eqoa.actions.look', 'eqoa.actions.buttons', 'eqoa.map.images', 'eqoa.map.load_image',
            'eqoa.fonts.game', 'eqoa.textures.formats.jpeg', 'eqoa.textures.formats.png', 'ffi',
        }) do
            assert(caps.get(path).status == 'unknown', path)
        end
        "#,
    )
    .unwrap();
}
