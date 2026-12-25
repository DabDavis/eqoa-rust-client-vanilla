//! Each takeover case that once went wrong, reproduced by a test.
use crate::modhost::vm::discovery::{DiscoveredAddon, discover};
use crate::modhost::vm::host::{Host, Snapshot};
use serde_json::json;
use std::path::{Path, PathBuf};

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "eqoa-r7c-fix-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A native `eqoa/1` package `id` under `root` with `extra` manifest fields.
fn package(root: &Path, id: &str, extra: serde_json::Value) {
    let pkg = root.join(id);
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(pkg.join("main.lua"), "-- fixture").unwrap();
    let mut manifest = json!({
        "schema_version": 1, "api": "eqoa/1", "id": id, "entry": "main.lua"
    });
    for (key, value) in extra.as_object().unwrap() {
        manifest[key] = value.clone();
    }
    std::fs::write(pkg.join("mod.json"), manifest.to_string()).unwrap();
}

fn one(root: &Path) -> DiscoveredAddon {
    let found = discover(root);
    assert!(found.diagnostics.is_empty(), "{:?}", found.diagnostics);
    assert_eq!(found.addons.len(), 1);
    found.addons.into_iter().next().unwrap()
}

fn lines(addon: &DiscoveredAddon) -> Vec<String> {
    crate::modhost::overlay::disclosure_lines(addon)
}


/// A snapshot in play with weapon set 2 ("Bow") ready, as the weapon-set fixture builds it.
fn weapon_set_snapshot() -> Snapshot {
    use crate::modhost::api::weapon_sets::WeaponSetsSnapshot;
    let mut gear = crate::gear::Gear::default();
    gear.set(2, "Bow".into(), 7, u32::MAX);
    let inv = net::dump::ItemList {
        items: vec![net::dump::NetItem {
            item: net::dump::Item {
                id: 7,
                attack_type: 7,
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    let menus = crate::hudmenu::HudMenus::default();
    Snapshot {
        in_game: true,
        weapon_sets: WeaponSetsSnapshot::from_native(&gear, &inv, &menus, true, &Default::default(), 0),
        ..Default::default()
    }
}

// ---- H1 ----------------------------------------------------------------------------------------

#[test]
fn takeover_answers_unsupported_for_a_game_window_it_cannot_take_yet() {
    crate::modhost::api::window_takeover::reset_all_for_test();
    let host = Host::with_test_capabilities(&["eqoa.windows.takeover"]).unwrap();
    host.execute(
        r#"
        for _, kind in ipairs({'inventory', 'spellbook', 'quest_log', 'support_inbox'}) do
            local ok, err = eqoa.windows.takeover(kind, {scope='all'})
            assert(ok == nil and err.code == 'unsupported', kind .. ': ' .. tostring(err and err.code))
            assert(err.message:find('window-replacement', 1, true), err.message)
            assert(eqoa.windows.taken(kind) ~= true)
        end
        for _, kind in ipairs({'hud.target', 'bags', 'journal', 'Loot', ''}) do
            local ok, err = eqoa.windows.takeover(kind)
            assert(ok == nil and err.code == 'invalid_argument', kind .. ': ' .. tostring(err and err.code))
        end
        assert(eqoa.windows.takeover('loot'))
        assert(eqoa.windows.release('loot'))
        "#,
    )
    .unwrap();
    crate::modhost::api::window_takeover::reset_all_for_test();
}

#[test]
fn takeover_checks_view_scope_before_build_support() {
    crate::modhost::api::window_takeover::reset_all_for_test();
    let host = Host::with_test_capabilities(&["eqoa.windows.takeover"]).unwrap();
    host.execute(
        r#"
        for _, opts in ipairs({{}, {scope='own'}}) do
            local ok, err = eqoa.windows.takeover('inventory', opts)
            assert(ok == nil and err.code == 'invalid_argument', 'own inventory: ' .. tostring(err and err.code))
        end
        local ok, err = eqoa.windows.takeover('inventory')
        assert(ok == nil and err.code == 'invalid_argument', 'default scope: ' .. tostring(err and err.code))
        ok, err = eqoa.windows.takeover('inventory', {scope='all'})
        assert(ok == nil and err.code == 'unsupported')
        ok, err = eqoa.windows.takeover('bogus', {scope='all'})
        assert(ok == nil and err.code == 'invalid_argument')
        ok, err = eqoa.windows.takeover('support_inbox')
        assert(ok == nil and err.code == 'unsupported', 'future server session')
        "#,
    )
    .unwrap();
}

#[test]
fn window_design_manifest_loads_and_discloses_hud_target() {
    let temp = TempDir::new("design-replaces");
    package(
        &temp.0,
        "design_example",
        json!({
            "capabilities": ["eqoa.windows.takeover"],
            "replaces": ["inventory", "spellbook", "hud.target"]
        }),
    );
    let disclosure = lines(&one(&temp.0));
    assert_eq!(disclosure, [
        "Replaces game windows: Target frame",
        "Not replaceable in this version: Inventory, Abilities",
    ]);
}

#[test]
fn replacement_disclosure_requires_the_takeover_grant() {
    let temp = TempDir::new("missing-takeover-grant");
    package(&temp.0, "ungated_bank", json!({"replaces": ["bank"]}));
    let found = discover(&temp.0);
    assert_eq!(found.addons.len(), 1);
    let disclosure = lines(&found.addons[0]);
    assert!(!disclosure.iter().any(|line| line.starts_with("Replaces game windows")), "{disclosure:?}");
    assert!(found.diagnostics.iter().any(|row| row.message.contains("eqoa.windows.takeover")));
}

#[test]
fn replaces_accepts_game_windows_and_reports_any_other_name() {
    let temp = TempDir::new("replaces");
    package(
        &temp.0,
        "later_build",
        json!({"capabilities": ["eqoa.windows.takeover"], "replaces": ["bank", "inventory", "spellbook", "loot"]}),
    );
    // a kind this build cannot replace still loads (a mod written for a later build), but is not promised
    assert_eq!(
        lines(&one(&temp.0)),
        [
            "Replaces game windows: Bank, Loot",
            "Not replaceable in this version: Inventory, Abilities",
        ]
    );
    std::fs::remove_dir_all(temp.0.join("later_build")).unwrap();
    package(&temp.0, "views_only", json!({
        "capabilities": ["eqoa.windows.takeover"], "replaces": ["inventory"]
    }));
    assert_eq!(
        lines(&one(&temp.0)),
        ["Not replaceable in this version: Inventory"]
    );
    std::fs::remove_dir_all(temp.0.join("views_only")).unwrap();
    for unknown in ["hud.bogus", "bags", "journal"] {
        package(
            &temp.0,
            "typo",
            json!({"capabilities": ["eqoa.windows.takeover"], "replaces": ["bank", unknown]}),
        );
        let found = discover(&temp.0);
        assert!(found.addons.is_empty(), "{unknown} accepted");
        assert_eq!(found.diagnostics.len(), 1);
        let message = &found.diagnostics[0].message;
        assert!(
            message.contains("replaces") && message.contains(unknown) && message.contains("not a game window"),
            "{message}"
        );
        std::fs::remove_dir_all(temp.0.join("typo")).unwrap();
    }
}

// ---- H2 ----------------------------------------------------------------------------------------

#[test]
fn the_weapon_set_action_passes_the_weapon_set_gate() {
    let temp = TempDir::new("weapon_gate");
    package(&temp.0, "no_list", json!({}));
    let no_list = one(&temp.0);
    for (caps, expected) in [
        (Some(&["eqoa.actions.use_weapon_set"][..]), "ok"),
        (Some(&["eqoa.actions.*"][..]), "ok"),
        (Some(&["eqoa.actions.chat"][..]), "permission_denied"),
        (None, "not_declared"),
    ] {
        crate::modhost::api::broker::reset_all_for_test();
        crate::modhost::api::core::CORE.with(|c| c.borrow_mut().view.in_world = true);
        // `None`: a native package whose mod.json has no capabilities list
        let host = match caps {
            Some(caps) => Host::with_test_capabilities(caps).unwrap(),
            None => Host::for_addon(&no_list).unwrap(),
        };
        host.snapshot.set(weapon_set_snapshot());
        host.execute(
            "local req, err = eqoa.actions.use_weapon_set(2); result = req and 'ok' or (err and err.code) or tostring(req)",
        )
        .unwrap();
        let result: String = host.lua.globals().get("result").unwrap();
        assert_eq!(result, expected, "{caps:?}");
    }
    crate::modhost::api::core::CORE.with(|c| c.borrow_mut().view.in_world = false);
}

#[test]



// ---- M3 ----------------------------------------------------------------------------------------

#[test]
fn dialog_label_follows_every_action_that_can_answer_a_dialog() {
    let temp = TempDir::new("dialog_label");
    for (caps, labelled) in [
        (json!(["eqoa.actions.activate_row"]), true),
        (json!(["eqoa.actions.dialog_answer"]), true),
        (json!(["eqoa.actions.*"]), true),
        (json!(["eqoa.actions.select_row", "eqoa.actions.menu_command"]), false),
        (json!(["eqoa.actions.talk"]), false),
    ] {
        let _ = std::fs::remove_dir_all(temp.0.join("answers"));
        package(&temp.0, "answers", json!({"capabilities": caps}));
        let lines = lines(&one(&temp.0));
        assert_eq!(
            lines.iter().any(|l| l == "Can answer NPC dialogs"),
            labelled,
            "{caps}: {lines:?}"
        );
    }
}

// ---- M5 and L5 ---------------------------------------------------------------------------------

/// A native mod's host with the ImGui bridge installed, so every refusal the client registers is listed.
fn reference_host(body: impl FnOnce(&Host)) {
    let temp = TempDir::new("reference");
    package(&temp.0, "reference", json!({"capabilities": []}));
    let addon = one(&temp.0);
    let mut context = dear_imgui_rs::Context::create();
    context.set_ini_filename::<PathBuf>(None).unwrap();
    let host = Host::for_addon(&addon).unwrap();
    let _bridge = crate::modhost::ui::imgui::Bridge::install(&host).unwrap();
    body(&host);
}

const INSPECT_REFUSALS: &str = r#"
                local function member(path)
                    -- eqoa's modules are reached through its own lookup; ImGui and the rest are plain tables
                    local get = path:find('^eqoa%.') and function(t, k) return t[k] end or rawget
                    local v = _G
                    for part in path:gmatch('[^.]+') do
                        if type(v) ~= 'table' then return nil end
                        local ok, next_v = pcall(get, v, part)
                        if not ok then return nil end
                        v = next_v
                    end
                    return v
                end
                local function pack(...) return {n = select('#', ...), ...} end
                -- Every refusing callable's return against the exact shape it was declared with: `native` is
                -- nil plus an Error whose code is the declared code and whose message is the described reason.
                function inspect_refusals(invoke)
                local issues, checked, names = {}, 0, {}
                for _, path in ipairs(declared_refusal_paths()) do
                    local row = {path = path}
                    local fn = not path:find(':', 1, true) and member(path)
                    if type(fn) == 'function' then
                        checked = checked + 1
                        names[#names + 1] = row.path
                        local code, shape = declared_refusal(row.path)
                        local r = pack(invoke(row.path, fn))
                        local n, value, second, third = r.n - 1, r[2], r[3], r[4]
                        local function bad(what) issues[#issues + 1] = row.path .. ': ' .. what end
                        if not r[1] then
                            bad('raised ' .. tostring(value))
                        elseif not code then
                            bad('has no declared refusal')
                        elseif shape == 'native' then
                            if n ~= 2 or value ~= nil or type(second) ~= 'table' then
                                bad(n .. ' values, ' .. type(value) .. ', ' .. type(second) .. '; want nil and an Error')
                            elseif second.code ~= code then
                                bad('code ' .. tostring(second.code) .. ' but declared ' .. code)
                            elseif type(second.message) ~= 'string' or second.message == '' then
                                bad('no message')
                            end
                        else
                            bad('unknown shape ' .. tostring(shape))
                        end
                    end
                end
                return issues, checked, names
                end
"#;

/// Every callable that refuses on the reference host, by name: a refusal added, removed or turned into a real
/// binding changes this list on purpose.
const EXPECTED_REFUSING_CALLABLES: &str = "eqoa.fonts.default eqoa.fonts.load eqoa.fonts.release \neqoa.hud.hidden_by eqoa.hud.hide eqoa.hud.show eqoa.icons.class eqoa.icons.disposition eqoa.icons.info \neqoa.icons.resource eqoa.icons.ui eqoa.sound.is_playing eqoa.sound.load eqoa.sound.play eqoa.sound.release \neqoa.sound.set_volume eqoa.sound.stop eqoa.textures.load eqoa.textures.release eqoa.textures.rgba";

fn install_refusal_inspector(host: &Host) {
    let declared = host
        .lua
        .create_function(|_, path: String| {
            let declared = crate::modhost::api::declared_refusal(&path);
            Ok((declared.map(|d| d.0), declared.map(|d| d.1)))
        })
        .unwrap();
    host.lua.globals().set("declared_refusal", declared).unwrap();
    let all = host
        .lua
        .create_function(|lua, ()| lua.create_sequence_from(crate::modhost::api::declared_refusal_paths()))
        .unwrap();
    host.lua.globals().set("declared_refusal_paths", all).unwrap();
    host.execute(INSPECT_REFUSALS).unwrap();
}

#[test]
fn every_refusing_member_reports_its_status_through_its_call() {
    crate::modhost::big_stack(|| {
        reference_host(|host| {
            install_refusal_inspector(host);
            host.execute(
                r#"
                local issues, checked, names = inspect_refusals(function(_, fn) return pcall(fn) end)
                table.sort(names)
                refusing_paths = table.concat(names, ' ')
                assert(#issues == 0, #issues .. ' refusal shape issues:\n' .. table.concat(issues, '\n'))
                checked_rows = checked
                "#,
            ).unwrap();
            let checked: u32 = host.lua.globals().get("checked_rows").unwrap();
            let paths: String = host.lua.globals().get("refusing_paths").unwrap();
            eprintln!("refusing members checked through their call: {checked}");
            let expected: Vec<&str> = EXPECTED_REFUSING_CALLABLES.split_whitespace().collect();
            assert_eq!(expected.len(), 20, "the pinned list holds every refusing callable");
            assert_eq!(paths.split_whitespace().collect::<Vec<_>>(), expected, "refusing callables by name");
            assert_eq!(checked as usize, expected.len(), "refusing callables by count");
        });
    });
}

#[test]
fn refusal_checker_detects_wrong_codes_and_missing_values() {
    crate::modhost::big_stack(|| {
        reference_host(|host| {
            install_refusal_inspector(host);
            host.execute(
                r#"
                local issues = inspect_refusals(function(path, fn)
                    if path == 'eqoa.sound.play' then
                        local _, second = fn()
                        return true, nil, {code='permission_denied', message=second.message}
                    end
                    if path == 'eqoa.textures.load' then return true, nil end
                    return pcall(fn)
                end)
                assert(#issues == 2, 'expected two malformed returns to be caught; found ' .. #issues)
                "#,
            ).unwrap();
        });
    });
}

/// `eqoa.actions.input_text` is disclosed as what it is, on its own line.
#[test]
fn text_boxes_label_says_what_input_text_grants() {
    let temp = TempDir::new("text-boxes");
    package(&temp.0, "typist", json!({"capabilities": ["eqoa.actions.input_text", "eqoa.actions.chat"]}));
    assert_eq!(
        lines(&one(&temp.0)),
        [
            "Actions: can act on its own (chat (ordinary lines))",
            "Text boxes: can type into and submit the game's open text boxes",
        ]
    );
}
