// Included in manager::tests: exercise the real lifecycle, Lua and GPU bridge.
#[test]
fn host_recovery_caught_error_keeps_addon_running_and_warns_once() {
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    root.package(
        "caught",
        true,
        r#"
        ticks=(ticks or 0)+1
        if real_error then error('uncaught real error') end
        assert(not pcall(function()
            eqoa.imgui.Begin('caught window')
            eqoa.imgui.PushStyleColor(eqoa.imgui.Col.Text,1,0,0,1)
            error('caught before End')
        end))
    "#,
    );
    let mut manager = gpu.manager(&root.0, None);
    for _ in 0..5 {
        gpu.begin();
        let raw = gpu.context.as_raw();
        let before = unsafe { ((*raw).CurrentWindowStack.Size, (*raw).ColorStack.Size) };
        manager.frame(Snapshot::default());
        assert_eq!(
            unsafe { ((*raw).CurrentWindowStack.Size, (*raw).ColorStack.Size) },
            before
        );
        gpu.render();
        manager.after_render();
        assert_eq!(
            manager.entries[0].status,
            Status::Enabled,
            "{:?}",
            manager.diagnostics()
        );
    }
    assert_eq!(
        lua(&manager, "caught")
            .globals()
            .get::<i32>("ticks")
            .unwrap(),
        5
    );
    assert_eq!(
        manager
            .diagnostics()
            .iter()
            .filter(|d| d.phase == "imgui")
            .count(),
        1
    );
    let log = fs::read_to_string(root.0.join("mods_error.log")).unwrap();
    assert_eq!(log.matches("unbalanced ImGui stacks recovered").count(), 1);
    lua(&manager, "caught")
        .globals()
        .set("real_error", true)
        .unwrap();
    gpu.frame(&mut manager);
    assert_eq!(
        manager.entries[0].status,
        Status::Failed,
        "an escaping Lua error must remain fatal"
    );
}

#[test]
fn an_error_that_escapes_a_mods_entry_is_fatal() {
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    root.package("entry_fault", true, "eqoa.events.on('render', function() end)
error('entry fault')");
    root.package("steady", true, "eqoa.events.on('render', function() end)");
    let mut manager = gpu.manager(&root.0, None);
    gpu.frame(&mut manager);
    let failed = |id: &str| manager.entries.iter().find(|e| e.metadata.id == id).unwrap().status == Status::Failed;
    assert!(failed("entry_fault"), "an escaping Lua error in the entry is fatal");
    assert!(!failed("steady"), "control: the other mod is not touched");
}

#[test]
fn host_recovery_distinct_leaks_have_distinct_bounded_diagnostics() {
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    root.package(
        "caught",
        true,
        r#"
        ticks=(ticks or 0)+1
        assert(not pcall(function()
            eqoa.imgui.Begin('caught window')
            if ticks>2 then eqoa.imgui.BeginGroup() end
            error('caught')
        end))
    "#,
    );
    let mut manager = gpu.manager(&root.0, None);
    for _ in 0..6 {
        gpu.frame(&mut manager);
        assert_eq!(manager.entries[0].status, Status::Enabled);
    }
    let warnings: Vec<_> = manager
        .diagnostics()
        .iter()
        .filter(|d| d.phase == "imgui")
        .collect();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings.iter().any(|d| d.message.contains("Group")));
}


#[test]
fn failed_option_saves_reach_manager_and_error_log_without_changing_switch() {
    crate::settings::testing::reset(false);
    crate::modhost::ui::toggles::reset_in_memory();
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package(
        "save_failure",
        true,
        r#"
        eqoa.options.toggle({id='switch',label='Save Test',default=false})
        if attempt then
            local ok,err=eqoa.options.set('switch',true)
            assert(ok==nil and err.code=='io_error')
            assert(eqoa.options.get('switch')==false)
        end
    "#,
    );
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    gpu.frame(&mut manager);
    let key = crate::modhost::vm::storage::Storage::key_for_addon_id("save_failure");
    let blocked = config.0.join("addons").join(format!("{key}.json"));
    fs::create_dir_all(&blocked).unwrap();
    let (_, item) =
        crate::modhost::ui::toggles::register_toggle("save_failure", "switch", "Save Test", false);
    assert!(!crate::modhost::ui::toggles::toggle_by_item(item));
    // Drain the Controls failure alone, before Lua can generate its own error.
    gpu.frame(&mut manager);
    assert_eq!(crate::modhost::ui::toggles::value_by_item(item), Some(false));
    assert!(
        manager
            .diagnostics()
            .iter()
            .any(|d| d.id.as_deref() == Some("save_failure")
                && d.message.contains("eqoa.options.set")
                && d.message.contains("io_error"))
    );
    let log = fs::read_to_string(root.0.join("mods_error.log")).unwrap();
    assert!(
        log.contains("save_failure")
            && log.contains("eqoa.options.set")
            && log.contains("io_error")
    );
    assert_eq!(
        manager.entries[0].status,
        Status::Enabled,
        "a reported save failure must not kill the mod"
    );
    lua(&manager, "save_failure")
        .globals()
        .set("attempt", true)
        .unwrap();
    gpu.frame(&mut manager);
    assert_eq!(crate::modhost::ui::toggles::value_by_item(item), Some(false));
    assert_eq!(manager.entries[0].status, Status::Enabled);
    // Positive control uses the same registered UI row and persisted file.
    fs::remove_dir(&blocked).unwrap();
    lua(&manager, "save_failure")
        .globals()
        .set("attempt", false)
        .unwrap();
    assert!(crate::modhost::ui::toggles::toggle_by_item(item));
    lua(&manager, "save_failure")
        .load("assert(eqoa.options.get('switch')==true)")
        .exec()
        .unwrap();
    assert!(blocked.is_file());
    manager.shutdown();
    crate::modhost::ui::toggles::set_storage_root(None);
    crate::settings::testing::reset(false);
}

/// A mod hides the game's health bar and then throws in its render handler: it fails, and the game's bar is the game's
/// again (every claim the mod held goes with it). Control: while the mod runs without a fault the bar stays hidden.
#[test]
fn a_mod_whose_render_handler_throws_gives_the_games_health_bar_back() {
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    root.package("hider", true, "eqoa.events.on('render', function() if not held then held = true; SERVICES.test_hold_health('hider') end; if boom then error('render fault') end end)");
    let mut manager = gpu.manager(&root.0, None);
    let ready = Snapshot {
        in_game: true,
        health: crate::modhost::ui::claims::HealthSnapshot::new(true, 0, 100),
        ..Default::default()
    };
    let mut frame = |manager: &mut Manager| {
        gpu.begin();
        manager.frame(ready);
        gpu.render();
        manager.after_render();
    };
    for _ in 0..3 {
        frame(&mut manager);
    }
    assert_eq!(manager.entries[0].status, Status::Enabled, "{:?}", manager.diagnostics());
    assert!(manager.health_hidden(), "control: the running mod holds the health bar hidden: {:?}", manager.diagnostics());
    lua(&manager, "hider").globals().set("boom", true).unwrap();
    frame(&mut manager);
    assert_eq!(manager.entries[0].status, Status::Failed);
    assert!(!manager.health_hidden(), "the failed mod's claim is gone: the game's health bar is back");
}
