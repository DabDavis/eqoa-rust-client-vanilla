// Included in manager::tests: one small mod, run through the real manager, with what this client gives a mod and what

// it does not give yet.



/// The mod: it draws a window each frame, saves a setting, writes a file in its own folder and tries one outside it,

/// and asks what it may know of the game (this client has no game API yet: the answer is `unknown`).

const FIXTURE_MOD: &str = r#"

    frames = 0

    results = {}

    local before = eqoa.settings.load()

    results.previous_runs = before and before.runs or 0

    eqoa.settings.save({runs = results.previous_runs + 1})

    results.wrote_inside = eqoa.files.write('notes.txt', 'hello') ~= nil

    local ok, outside = pcall(eqoa.files.write, '../outside.txt', 'x')

    results.refused_outside = (not ok) or outside == nil

    results.read_back = eqoa.files.read('notes.txt')

    results.player_status = eqoa.capabilities.get('eqoa.player.get').status

    results.player_present = eqoa.capabilities.has('eqoa.player.get')

    eqoa.events.on('render', function()

        frames = frames + 1

        if ImGui.Begin('Fixture window') then

            ImGui.Text('hello from the fixture')

        end

        ImGui.End()

    end)

"#;



fn results(lua: &Lua) -> Table {

    lua.globals().get("results").unwrap()

}



/// The mod is found, enabled and run; its window is drawn every frame; a setting it saves is read back by a fresh VM (a new

/// manager on the same settings folder); a file in its own folder is written and one outside it is refused; the game API

/// is absent (`eqoa.player.get` is `unknown`); disabled, it draws no more. Skipped, loudly, without a graphics adapter.

#[test]

fn a_fixture_mod_runs_draws_saves_and_is_kept_to_its_own_folder() {

    let Some(mut gpu) = Gpu::new() else {

        return;

    };

    let scripts = Scratch::new();

    let config = Scratch::new();

    scripts.package("fixture_mod", true, FIXTURE_MOD);

    // the entry script runs once, not at every frame (`entryMode`)

    let manifest = scripts.0.join("fixture_mod").join("mod.json");

    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();

    json["entryMode"] = serde_json::json!("once");

    fs::write(&manifest, serde_json::to_vec(&json).unwrap()).unwrap();

    let mut manager = gpu.manager(&scripts.0, Some(config.0.clone()));

    gpu.frame(&mut manager);

    gpu.frame(&mut manager);

    let first = lua(&manager, "fixture_mod");

    let r = results(&first);

    assert_eq!(r.get::<i32>("previous_runs").unwrap(), 0, "a first run saved nothing before");

    assert!(r.get::<bool>("wrote_inside").unwrap(), "a file in the mod's own folder is written");

    assert_eq!(r.get::<String>("read_back").unwrap(), "hello");

    assert!(r.get::<bool>("refused_outside").unwrap(), "control: a path out of its folder is refused");

    assert_eq!(r.get::<String>("player_status").unwrap(), "unknown", "the game API is not in this client yet");

    assert!(!r.get::<bool>("player_present").unwrap());

    assert_eq!(first.globals().get::<i32>("frames").unwrap(), 2, "its window is drawn in each frame");

    // disabled, it draws no more

    manager.queue(Command::Enable("fixture_mod".into(), false));

    gpu.frame(&mut manager);

    gpu.frame(&mut manager);

    assert_eq!(first.globals().get::<i32>("frames").unwrap(), 2, "disabled: no more frames");

    drop(manager);

    // a fresh manager on the same settings folder: a fresh VM reads the saved setting back

    let mut again = gpu.manager(&scripts.0, Some(config.0.clone()));

    again.queue(Command::Enable("fixture_mod".into(), true));

    gpu.frame(&mut again);

    gpu.frame(&mut again);

    assert_eq!(results(&lua(&again, "fixture_mod")).get::<i32>("previous_runs").unwrap(), 1, "the saved setting is read back");

}



/// A manifest that asks for what this client cannot give is refused when it is found, with a line that says so; the control is

/// the plain mod beside them, which is found.

#[test]

fn a_mod_that_asks_for_a_replaced_window_or_an_action_is_refused_and_a_plain_one_is_found() {

    let scripts = Scratch::new();

    scripts.package("plain", true, "-- fixture");

    for (name, extra) in [

        ("replacer", serde_json::json!({"replaces": ["bank"]})),

        ("taker", serde_json::json!({"capabilities": ["eqoa.windows.takeover"]})),

        ("actor", serde_json::json!({"capabilities": ["eqoa.actions.chat"]})),

    ] {

        scripts.package(name, true, "-- fixture");

        let path = scripts.0.join(name).join("mod.json");

        let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

        for (k, v) in extra.as_object().unwrap() {

            manifest[k] = v.clone();

        }

        fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();

    }

    let found = crate::modhost::vm::discovery::discover(&scripts.0);

    let ids: Vec<_> = found.addons.iter().map(|a| a.id.as_str()).collect();

    assert_eq!(ids, ["plain"], "only the plain mod is found: {:?}", found.diagnostics);

    for name in ["replacer", "taker", "actor"] {

        assert!(

            found.diagnostics.iter().any(|d| d.path.to_string_lossy().contains(name)),

            "{name} is refused with a line of its own: {:?}",

            found.diagnostics

        );

    }

}

