// Included in manager::tests so this exercises the real VM/GPU lifecycle seam.
#[test]
fn mod_profiles_two_characters_restore_save_state_and_layout_on_fresh_vms() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package(
        "a",
        true,
        r#"
        value=value or 0
        frames=0
        SERVICES.register_callback(SERVICES.callback_type.Save,function() return {value=value} end)
        SERVICES.register_callback(SERVICES.callback_type.Load,function(s) value=s.value end)
        eqoa.events.on('render', function() frames=frames+1; eqoa.imgui.Begin('Orb');eqoa.imgui.End() end)
    "#,
    );
    let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
    let key = Storage::key(&addon).unwrap();
    let store = Store::new(Some(config.0.clone()));
    let lua = mlua::Lua::new();
    for (name, value, pos) in [("Healer", 11, "10,20"), ("Tank", 22, "110,120")] {
        let mut doc = Document::empty();
        doc.enabled.insert(key.clone(), true);
        doc.addons.insert(
            key.clone(),
            crate::modhost::vm::profile::encode(
                lua.load(format!("return {{value={value}}}"))
                    .eval()
                    .unwrap(),
            )
            .unwrap(),
        );
        doc.layout = format!("[Window][Orb]\nPos={pos}\nSize=80,80\nCollapsed=0\n\n");
        store.create(name, &doc).unwrap();
    }
    let a = CharacterSnapshot::new(true, "Ari", 3).unwrap();
    let b = CharacterSnapshot::new(true, "Bea", 1).unwrap();
    store
        .bind(
            &Character::new("server.example", a).unwrap(),
            "Healer",
            false,
        )
        .unwrap();
    store
        .bind(&Character::new("server.example", b).unwrap(), "Tank", false)
        .unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    let cleaned = std::rc::Rc::new(std::cell::Cell::new(0));
    for (character, profile, value, pos) in [
        (a, "Healer", 11, "10,20"),
        (b, "Tank", 22, "110,120"),
        (a, "Healer", 11, "10,20"),
    ] {
        manager.profile_boundary(&mut gpu.context, Some(character), "server.example");
        assert_eq!(manager.profile_name(), Some(profile));
        gpu.begin();
        manager.frame(Snapshot::default());
        gpu.render();
        manager.after_render();
        assert_eq!(
            manager.entries[0]
                .instance
                .as_ref()
                .unwrap()
                .host
                .lua
                .globals()
                .get::<i32>("value")
                .unwrap(),
            value
        );
        assert_eq!(
            manager.entries[0]
                .instance
                .as_ref()
                .unwrap()
                .host
                .lua
                .globals()
                .get::<i32>("frames")
                .unwrap(),
            1,
            "switch must initialize a fresh VM"
        );
        let mut ini = String::new();
        gpu.context.save_ini_settings(&mut ini);
        assert!(
            ini.contains(&format!("[Window][Orb]\nPos={pos}")),
            "layout was not applied before the first frame: {ini}"
        );
        let host = &manager.entries[0].instance.as_ref().unwrap().host;
        let count = cleaned.clone();
        host.lua
            .globals()
            .set(
                "record_cleanup",
                host.lua
                    .create_function(move |_, ()| {
                        count.set(count.get() + 1);
                        Ok(())
                    })
                    .unwrap(),
            )
            .unwrap();
        host.execute("SERVICES.register_callback(SERVICES.callback_type.DisableScript,record_cleanup);SERVICES.register_callback(SERVICES.callback_type.OnEject,record_cleanup)").unwrap();
    }
    assert_eq!(
        cleaned.get(),
        4,
        "each previous VM must DisableScript and OnEject once"
    );
}

#[test]
fn mod_profiles_manager_save_as_bind_class_switch_and_delete_actions() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    let a = CharacterSnapshot::new(true, "Ari", 3).unwrap();
    let b = CharacterSnapshot::new(true, "Bea", 3).unwrap();
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.queue_profile(ProfileAction::Load("Healer".into()));
    manager.queue_profile(ProfileAction::BindCharacter);
    manager.queue_profile(ProfileAction::BindClass);
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(manager.profile_name(), Some("Healer"));
    let store = Store::new(Some(config.0.clone()));
    assert_eq!(
        store
            .resolve(&Character::new("server.example", a).unwrap())
            .unwrap()
            .0,
        "Healer"
    );
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert_eq!(
        manager.profile_name(),
        Some("Healer"),
        "class default is preselected until the player chooses Use or Copy"
    );
    manager.queue_profile(ProfileAction::SaveAs("Temp".into()));
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert_eq!(manager.profile_name(), Some("Temp"));
    manager.queue_profile(ProfileAction::Load("Healer".into()));
    manager.queue_profile(ProfileAction::Delete("Temp".into()));
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert!(store.read("Temp").is_err());
    manager.queue_profile(ProfileAction::SaveAs("../bad".into()));
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert_eq!(manager.profile_name(), Some("Healer"));
    assert!(
        manager
            .diagnostics()
            .iter()
            .any(|d| d.phase == "profiles" && d.message.contains("profile name"))
    );
    gpu.context.io_mut().set_display_size([800., 600.]);
    gpu.context.io_mut().set_delta_time(1. / 60.);
    let ui = gpu.context.frame();
    ui.window("Addons").build(|| manager.profile_controls(ui));
    gpu.render();
    manager.after_render();
}

#[test]
fn mod_profiles_two_clients_save_only_their_own_active_bundle() {
    use crate::modhost::profiles::{Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package(
        "a",
        true,
        r#"value=value or 0
        SERVICES.register_callback(SERVICES.callback_type.Save,function() return {value=value} end)
        SERVICES.register_callback(SERVICES.callback_type.Load,function(s) value=s.value end)"#,
    );
    let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
    let key = Storage::key(&addon).unwrap();
    let store = Store::new(Some(config.0.clone()));
    for (name, value) in [("Healer", 11), ("Tank", 22)] {
        let mut doc = Document::empty();
        doc.enabled.insert(key.clone(), true);
        let lua = mlua::Lua::new();
        doc.addons.insert(
            key.clone(),
            crate::modhost::vm::profile::encode(
                lua.load(format!("return {{value={value}}}"))
                    .eval()
                    .unwrap(),
            )
            .unwrap(),
        );
        store.create(name, &doc).unwrap();
    }
    let mut a = gpu.manager(&root.0, Some(config.0.clone()));
    let mut b = gpu.manager(&root.0, Some(config.0.clone()));
    for (manager, name) in [(&mut a, "Healer"), (&mut b, "Tank")] {
        manager.enable_profiles(Some(config.0.clone()));
        manager.queue_profile(ProfileAction::Load(name.into()));
        manager.profile_boundary(&mut gpu.context, None, "server.example");
        gpu.begin();
        manager.frame(Snapshot::default());
        gpu.render();
        manager.after_render();
    }
    a.entries[0]
        .instance
        .as_ref()
        .unwrap()
        .host
        .execute("value=77")
        .unwrap();
    a.queue_profile(ProfileAction::Save);
    a.profile_boundary(&mut gpu.context, None, "server.example");
    b.queue_profile(ProfileAction::Save);
    b.profile_boundary(&mut gpu.context, None, "server.example");
    assert_eq!(a.profile_name(), Some("Healer"));
    assert_eq!(b.profile_name(), Some("Tank"));
    let lua = mlua::Lua::new();
    for (name, value) in [("Healer", 77), ("Tank", 22)] {
        let doc = store.read(name).unwrap();
        let saved = crate::modhost::vm::profile::decode(&lua, &doc.addons[&key]).unwrap();
        assert_eq!(
            saved.as_table().unwrap().get::<i32>("value").unwrap(),
            value
        );
    }
    assert!(!config.0.join("addons/imgui.ini").exists());
    assert!(
        !Storage::new(Some(config.0.clone()))
            .profile_path(&key)
            .unwrap()
            .exists(),
        "named clients must not write legacy per-mod Save files"
    );
    a.shutdown();
    a.flush_profile(&mut gpu.context, true);
    b.shutdown();
    b.flush_profile(&mut gpu.context, true);
}

#[test]
fn mod_profiles_failed_load_keeps_active_and_can_escape_damaged_default() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    store.create("Default", &Document::empty()).unwrap();
    store.create("Healer", &Document::empty()).unwrap();
    store.create("Tank", &Document::empty()).unwrap();
    let character = CharacterSnapshot::new(true, "Ari", 3).unwrap();
    store
        .bind(
            &Character::new("server.example", character).unwrap(),
            "Healer",
            false,
        )
        .unwrap();
    fs::write(store.path("Default").unwrap(), b"broken-default").unwrap();
    fs::write(store.path("Tank").unwrap(), b"broken-tank").unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    // Regression: settings operations must work outside a bound ImGui frame,
    // including an empty fallback layout after a damaged Default.
    unsafe {
        dear_imgui_rs::sys::igSetCurrentContext(std::ptr::null_mut());
    }
    manager.profile_boundary(&mut gpu.context, Some(character), "server.example");
    assert!(unsafe { dear_imgui_rs::sys::igGetCurrentContext() }.is_null());
    assert_eq!(manager.profile_name(), Some("Healer"));
    manager.queue_profile(ProfileAction::Load("Tank".into()));
    manager.profile_boundary(&mut gpu.context, Some(character), "server.example");
    assert_eq!(manager.profile_name(), Some("Healer"));
    assert!(
        manager
            .diagnostics()
            .iter()
            .any(|d| d.phase == "profiles" && d.message.contains("Profile action failed"))
    );
    assert_eq!(
        fs::read(store.path("Default").unwrap()).unwrap(),
        b"broken-default"
    );
    assert_eq!(
        fs::read(store.path("Tank").unwrap()).unwrap(),
        b"broken-tank"
    );
}

#[test]
fn mod_profiles_missing_window_layout_does_not_inherit_previous_geometry() {
    use crate::modhost::profiles::{Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package(
        "a",
        true,
        "eqoa.imgui.SetNextWindowPos(40,50,4);eqoa.imgui.Begin('Orb');x,y=eqoa.imgui.GetWindowPos();eqoa.imgui.End()",
    );
    let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
    let key = Storage::key(&addon).unwrap();
    let store = Store::new(Some(config.0.clone()));
    let mut doc = Document::empty();
    doc.enabled.insert(key, true);
    doc.layout = "[Window][Orb]\nPos=110,120\nSize=80,80\nCollapsed=0\n\n".into();
    store.create("Positioned", &doc).unwrap();
    doc.layout.clear();
    store.create("Fresh", &doc).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    for (name, x, y) in [("Positioned", 110., 120.), ("Fresh", 40., 50.)] {
        manager.queue_profile(ProfileAction::Load(name.into()));
        manager.profile_boundary(&mut gpu.context, None, "server.example");
        gpu.begin();
        manager.frame(Snapshot::default());
        gpu.render();
        manager.after_render();
        let h = &manager.entries[0].instance.as_ref().unwrap().host;
        assert_eq!(
            h.lua.globals().get::<f32>("x").unwrap(),
            x,
            "{name} position must follow its own layout/FirstUseEver condition"
        );
        assert_eq!(h.lua.globals().get::<f32>("y").unwrap(), y);
    }
}

#[test]
fn mod_profiles_disabled_windows_do_not_contaminate_saved_layout() {
    use crate::modhost::profiles::{Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package("a",true,"eqoa.imgui.SetNextWindowPos(40,50,4);eqoa.imgui.SetNextWindowSize(70,60,4);eqoa.imgui.Begin('Orb');x,y=eqoa.imgui.GetWindowPos();eqoa.imgui.End()");
    let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
    let key = Storage::key(&addon).unwrap();
    let store = Store::new(Some(config.0.clone()));
    let mut doc = Document::empty();
    doc.enabled.insert(key.clone(), true);
    doc.layout = "[Window][Orb]\nPos=110,120\nSize=180,160\nCollapsed=0\n\n".into();
    store.create("Positioned", &doc).unwrap();
    doc.enabled.insert(key, false);
    doc.layout.clear();
    store.create("Dormant", &doc).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.queue_profile(ProfileAction::Load("Positioned".into()));
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.queue_profile(ProfileAction::Load("Dormant".into()));
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.flush_profile(&mut gpu.context, true);
    assert!(
        !store
            .read("Dormant")
            .unwrap()
            .layout
            .contains("[Window][Orb]"),
        "a disabled window from the old profile must never be saved into the new profile"
    );
    manager.queue_profile(ProfileAction::Load("Dormant".into()));
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    manager.queue(Command::Enable("a".into(), true));
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    let h = &manager.entries[0].instance.as_ref().unwrap().host;
    assert_eq!(h.lua.globals().get::<f32>("x").unwrap(), 40.);
    assert_eq!(h.lua.globals().get::<f32>("y").unwrap(), 50.);
    assert_eq!(manager.entries[0].status, Status::Enabled);
    let mut ini = String::new();
    gpu.context.save_ini_settings(&mut ini);
    assert!(
        ini.contains("[Window][Orb]\nPos=40,50\nSize=70,60"),
        "new-profile defaults must set its own size: {ini}"
    );
}

#[test]
fn mod_profiles_failed_save_keeps_previous_bundle_on_later_autosave() {
    use crate::modhost::profiles::Store;
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package(
        "a",
        true,
        "SERVICES.register_callback(SERVICES.callback_type.Save,function() return {value=77} end)",
    );
    root.package("b",true,"SERVICES.register_callback(SERVICES.callback_type.Save,function() error('synthetic Save failure') end)");
    root.package("c", false, "");
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.queue_profile(ProfileAction::Load("Default".into()));
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.queue_profile(ProfileAction::Save);
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    assert!(
        manager
            .diagnostics()
            .iter()
            .any(|d| d.message.contains("Save callback failed"))
    );
    // A later enabled-state autosave must not publish part of the failed Save.
    manager.queue(Command::Enable("c".into(), true));
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.flush_profile(&mut gpu.context, false);
    // the profile file is written in the background: wait for it before reading it
    manager.writes.flush();
    assert!(
        Store::new(Some(config.0.clone()))
            .read("Default")
            .unwrap()
            .addons
            .is_empty()
    );
}

#[test]
fn mod_profiles_shutdown_save_failure_preserves_the_entire_previous_file() {
    use crate::modhost::profiles::Store;
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package("a", true, "SERVICES.register_callback(SERVICES.callback_type.Save,function() saves=(saves or 0)+1;return {value=77} end)");
    root.package("b", true, "SERVICES.register_callback(SERVICES.callback_type.Save,function() saves=(saves or 0)+1;error('synthetic shutdown Save failure') end)");
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.queue_profile(ProfileAction::Load("Default".into()));
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.flush_profile(&mut gpu.context, true);
    let store = Store::new(Some(config.0.clone()));
    let path = store.path("Default").unwrap();
    let previous = fs::read(&path).unwrap();
    manager.shutdown();
    manager.flush_profile(&mut gpu.context, true);
    assert_eq!(
        fs::read(&path).unwrap(),
        previous,
        "one failed shutdown Save must prevent publication of all new state and layout"
    );
    assert!(
        manager
            .diagnostics()
            .iter()
            .any(|d| d.message.contains("Save") && d.message.contains("not saved"))
    );
    for entry in &manager.entries {
        assert_eq!(
            entry
                .instance
                .as_ref()
                .unwrap()
                .host
                .lua
                .globals()
                .get::<i32>("saves")
                .unwrap(),
            1
        );
    }
}

#[test]
fn mod_profiles_active_load_preserves_unsaved_session_until_explicit_revert() {
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package("a", true, "value=value or 0; frames=0; SERVICES.register_callback(SERVICES.callback_type.Save,function() return {value=value} end); eqoa.events.on('render', function() frames=frames+1; eqoa.imgui.Begin('Orb');eqoa.imgui.End() end)");
    // the Default profile holds the saved layout (nothing older is imported)
    {
        use crate::modhost::profiles::Store;
        let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
        let store = Store::new(Some(config.0.clone()));
        let mut doc = store.ensure_default(&[]).unwrap();
        doc.enabled.insert(Storage::key(&addon).unwrap(), true);
        doc.layout = "[Window][Orb]
Pos=11,22
Size=80,80
Collapsed=0

".into();
        store.write("Default", &doc).unwrap();
    }
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.entries[0]
        .instance
        .as_ref()
        .unwrap()
        .host
        .execute("value=77")
        .unwrap();
    gpu.context
        .load_ini_settings("[Window][Orb]\nPos=110,120\nSize=180,180\nCollapsed=0\n\n");
    let mut changed_layout = String::new();
    gpu.context.save_ini_settings(&mut changed_layout);
    // Manual selection retains unsaved data. World entry is a separate fresh-load boundary.
    for identity in [None] {
        manager.queue_profile(ProfileAction::Load("Default".into()));
        manager.profile_boundary(&mut gpu.context, identity, "server.example");
        let host = &manager.entries[0]
            .instance
            .as_ref()
            .expect("active profile must keep its VM")
            .host;
        assert_eq!(host.lua.globals().get::<i32>("value").unwrap(), 77);
        assert_eq!(host.lua.globals().get::<i32>("frames").unwrap(), 1);
        let mut layout = String::new();
        gpu.context.save_ini_settings(&mut layout);
        assert_eq!(
            layout, changed_layout,
            "manual active load must preserve unsaved layout"
        );
    }
    manager.queue_profile(ProfileAction::Revert);
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    let host = &manager.entries[0].instance.as_ref().unwrap().host;
    assert_eq!(host.lua.globals().get::<i32>("value").unwrap(), 0);
    assert_eq!(host.lua.globals().get::<i32>("frames").unwrap(), 1);
    let mut reverted_layout = String::new();
    gpu.context.save_ini_settings(&mut reverted_layout);
    assert!(
        reverted_layout.contains("[Window][Orb]\nPos=11,22"),
        "explicit revert must restore saved layout: {reverted_layout}"
    );
}

#[test]
fn mod_profiles_failed_world_entry_retries_after_backoff_with_one_diagnostic() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    store.create("Healer", &Document::empty()).unwrap();
    let identity = CharacterSnapshot::new(true, "Ari", 3).unwrap();
    store
        .bind(
            &Character::new("server.example", identity).unwrap(),
            "Healer",
            false,
        )
        .unwrap();
    let path = store.path("Healer").unwrap();
    let healthy = fs::read(&path).unwrap();
    fs::write(&path, b"broken").unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, Some(identity), "server.example");
    assert_eq!(manager.profile_name(), Some("Default"));
    std::thread::sleep(std::time::Duration::from_millis(2100));
    manager.profile_boundary(&mut gpu.context, Some(identity), "server.example");
    assert_eq!(manager.profile_name(), Some("Default"));
    fs::write(&path, healthy).unwrap();
    for _ in 0..10 {
        manager.profile_boundary(&mut gpu.context, Some(identity), "server.example");
    }
    assert_eq!(
        manager.profile_name(),
        Some("Default"),
        "automatic failures must back off instead of retrying every frame"
    );
    std::thread::sleep(std::time::Duration::from_millis(2100));
    manager.profile_boundary(&mut gpu.context, Some(identity), "server.example");
    assert_eq!(
        manager.profile_name(),
        Some("Healer"),
        "a failed identity must remain retryable after its file is repaired"
    );
    assert_eq!(
        manager
            .diagnostics()
            .iter()
            .filter(|d| d.phase == "profiles" && d.message.contains("Could not switch profile"))
            .count(),
        1
    );
}

#[test]
fn test_profiles_ui_class_name_display_and_button_label() {
    use super::named::{class_default_button_label, class_display};
    use crate::modhost::profiles::{Character, CharacterSnapshot};

    // In-range classes display proper name
    assert_eq!(class_display(0), "Warrior");
    assert_eq!(class_display(11), "Necromancer");
    assert_eq!(class_display(14), "Alchemist");

    // Out-of-range classes show number
    assert_eq!(class_display(15), "class 15");
    assert_eq!(class_display(99), "class 99");

    // Button label uses class name if in range
    let necromancer = Character::new(
        "server.example",
        CharacterSnapshot::new(true, "zecron", 11).unwrap(),
    )
    .unwrap();
    assert_eq!(
        class_default_button_label(Some(&necromancer)),
        "Use as Necromancer default"
    );

    // Button label falls back to "Use as class default" if out of range or None
    let unknown_class = Character {
        server: "server.example".into(),
        name: "unknown".into(),
        class: 99,
    };
    assert_eq!(
        class_default_button_label(Some(&unknown_class)),
        "Use as class default"
    );
    assert_eq!(class_default_button_label(None), "Use as class default");
}

#[test]
fn mod_profiles_logout_then_unassigned_character_previews_saved_role() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package(
        "a",
        true,
        r#"
        value=value or 0; frames=0
        SERVICES.register_callback(SERVICES.callback_type.Save,function() return {value=value} end)
        SERVICES.register_callback(SERVICES.callback_type.Load,function(s) value=s.value end)
        eqoa.events.on('render', function() frames=frames+1; eqoa.imgui.Begin('Orb'); eqoa.imgui.End() end)
    "#,
    );
    root.package("extra", false, "");
    let addons = crate::modhost::vm::discovery::discover(&root.0).addons;
    let key = Storage::key(addons.iter().find(|a| a.id == "a").unwrap()).unwrap();
    let extra = Storage::key(addons.iter().find(|a| a.id == "extra").unwrap()).unwrap();
    let store = Store::new(Some(config.0.clone()));
    let lua = mlua::Lua::new();
    for (name, value, pos, enabled) in [
        ("Default", 11, "10,20", false),
        ("Test", 77, "110,120", true),
    ] {
        let mut doc = Document::empty();
        doc.enabled.insert(key.clone(), true);
        doc.enabled.insert(extra.clone(), enabled);
        doc.addons.insert(
            key.clone(),
            crate::modhost::vm::profile::encode(
                lua.load(format!("return {{value={value}}}"))
                    .eval()
                    .unwrap(),
            )
            .unwrap(),
        );
        doc.layout = format!("[Window][Orb]\nPos={pos}\nSize=80,80\nCollapsed=0\n\n");
        store.create(name, &doc).unwrap();
    }
    let a = CharacterSnapshot::new(true, "Ari", 3).unwrap();
    let b = CharacterSnapshot::new(true, "Bea", 1).unwrap();
    store
        .bind(&Character::new("server.example", a).unwrap(), "Test", false)
        .unwrap();
    let default_bytes = fs::read(store.path("Default").unwrap()).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    assert_eq!(manager.profile_name(), Some("Test"));
    assert!(
        manager
            .entries
            .iter()
            .find(|e| e.metadata.id == "extra")
            .unwrap()
            .enabled_intent
    );
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    assert_eq!(
        manager.profile_name(),
        Some("Test"),
        "character select keeps the selection, not a world HUD"
    );
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    assert_eq!(
        manager
            .entries
            .iter()
            .find(|e| e.metadata.id == "a")
            .unwrap()
            .instance
            .as_ref()
            .unwrap()
            .host
            .lua
            .globals()
            .get::<i32>("frames")
            .unwrap(),
        1,
        "old-character mod frames must pause at character select"
    );
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert_eq!(manager.profile_name(), Some("Melee"));
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    let entry = manager
        .entries
        .iter()
        .find(|e| e.metadata.id == "a")
        .unwrap();
    assert_eq!(
        entry
            .instance
            .as_ref()
            .unwrap()
            .host
            .lua
            .globals()
            .get::<i32>("value")
            .unwrap(),
        11
    );
    assert_eq!(
        entry
            .instance
            .as_ref()
            .unwrap()
            .host
            .lua
            .globals()
            .get::<i32>("frames")
            .unwrap(),
        1
    );
    assert!(
        !manager
            .entries
            .iter()
            .find(|e| e.metadata.id == "extra")
            .unwrap()
            .enabled_intent
    );
    let mut layout = String::new();
    gpu.context.save_ini_settings(&mut layout);
    assert!(
        layout.contains("[Window][Orb]\nPos=10,20"),
        "B must use Default's layout: {layout}"
    );
    assert_eq!(
        fs::read(store.path("Default").unwrap()).unwrap(),
        default_bytes,
        "Test must not overwrite Default"
    );
}

#[test]
fn mod_profiles_shared_profile_after_logout_starts_a_fresh_character_vm() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package(
        "a",
        true,
        r#"
        transient=(transient or 0)+1; value=value or 11
        SERVICES.register_callback(SERVICES.callback_type.Save,function() return {value=value} end)
        SERVICES.register_callback(SERVICES.callback_type.Load,function(s) value=s.value end)
    "#,
    );
    let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
    let store = Store::new(Some(config.0.clone()));
    let mut shared = Document::empty();
    shared.enabled.insert(Storage::key(&addon).unwrap(), true);
    store.create("Shared", &shared).unwrap();
    for name in ["Ari", "Bea"] {
        store
            .bind(
                &Character::new(
                    "server.example",
                    CharacterSnapshot::new(true, name, 3).unwrap(),
                )
                .unwrap(),
                "Shared",
                false,
            )
            .unwrap();
    }
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(
        &mut gpu.context,
        CharacterSnapshot::new(true, "Ari", 3),
        "server.example",
    );
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.entries[0]
        .instance
        .as_ref()
        .unwrap()
        .host
        .execute("transient=99")
        .unwrap();
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    manager.profile_boundary(
        &mut gpu.context,
        CharacterSnapshot::new(true, "Bea", 1),
        "server.example",
    );
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    assert_eq!(manager.profile_name(), Some("Shared"));
    let h = &manager.entries[0].instance.as_ref().unwrap().host;
    assert_eq!(
        h.lua.globals().get::<i32>("transient").unwrap(),
        1,
        "same profile name must not retain the previous character's runtime globals"
    );
    assert_eq!(h.lua.globals().get::<i32>("value").unwrap(), 11);
}

#[test]
fn mod_profiles_explicit_character_copies_isolate_enabled_state() {
    use crate::modhost::profiles::{CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package(
        "chat_ui",
        true,
        "SERVICES.register_callback(SERVICES.callback_type.Save,function() return {size=42} end)",
    );
    let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
    let key = Storage::key(&addon).unwrap();
    let store = Store::new(Some(config.0.clone()));
    let mut template = Document::empty();
    template.enabled.insert(key.clone(), true);
    template.layout = "[Window][Orb]\nPos=10,20\n\n".into();
    store.create("Default", &template).unwrap();
    let original = fs::read(store.path("Default").unwrap()).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    let a = CharacterSnapshot::new(true, "A", 3).unwrap();
    let b = CharacterSnapshot::new(true, "B", 1).unwrap();
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    if manager.profile_name() != Some("A") {
        manager.queue_profile(ProfileAction::CopyCharacter("Tank".into()));
        manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    }
    assert_eq!(manager.profile_name(), Some("A"));
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.queue(Command::Enable("chat_ui".into(), false));
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    manager.queue_profile(ProfileAction::CopyCharacter("Melee".into()));
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert_eq!(manager.profile_name(), Some("B"));
    assert!(manager.entries[0].enabled_intent);
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(manager.profile_name(), Some("A"));
    assert!(!manager.entries[0].enabled_intent);
    assert!(!store.read("A").unwrap().enabled[&key]);
    assert!(store.read("B").unwrap().enabled[&key]);
    assert_eq!(
        fs::read(store.path("Default").unwrap()).unwrap(),
        original,
        "world saves must never alter the template"
    );
}

#[test]
fn mod_profiles_legacy_default_assignment_stays_normal() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    let mut template = Document::empty();
    template.layout = "[Window][Legacy]\nPos=7,8\n\n".into();
    store.create("Default", &template).unwrap();
    let a = CharacterSnapshot::new(true, "A", 3).unwrap();
    let identity = Character::new("server.example", a).unwrap();
    store.bind(&identity, "Default", false).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(manager.profile_name(), Some("Default"));
    assert_eq!(store.read("Default").unwrap(), template);
    assert_eq!(store.resolve(&identity).unwrap().0, "Default");
}

#[test]
fn mod_profiles_class_default_preselection_can_be_copied() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    store.create("Default", &Document::empty()).unwrap();
    let mut seed = Document::empty();
    seed.layout = "[Window][Healer]\nPos=11,12\n\n".into();
    store.create("Healer", &seed).unwrap();
    let a = CharacterSnapshot::new(true, "A", 3).unwrap();
    store
        .bind(
            &Character::new("server.example", a).unwrap(),
            "Healer",
            true,
        )
        .unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(manager.profile_name(), Some("Healer"));
    manager.queue_profile(ProfileAction::CopyCharacter("Healer".into()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(manager.profile_name(), Some("A"));
    assert_eq!(store.read("A").unwrap(), seed);
    store.write("Healer", &Document::empty()).unwrap();
    assert_eq!(
        store.read("A").unwrap(),
        seed,
        "class defaults seed rather than share"
    );
}

#[test]
fn mod_profiles_active_character_copy_cannot_be_deleted() {
    use crate::modhost::profiles::CharacterSnapshot;
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(
        &mut gpu.context,
        CharacterSnapshot::new(true, "A", 3),
        "server.example",
    );
    manager.queue_profile(ProfileAction::CopyCharacter("Tank".into()));
    manager.profile_boundary(
        &mut gpu.context,
        CharacterSnapshot::new(true, "A", 3),
        "server.example",
    );
    assert_eq!(manager.profile_name(), Some("A"));
    manager.queue_profile(ProfileAction::Delete("A".into()));
    manager.profile_boundary(
        &mut gpu.context,
        CharacterSnapshot::new(true, "A", 3),
        "server.example",
    );
    assert_eq!(manager.profile_name(), Some("A"));
    assert!(
        manager
            .diagnostics()
            .iter()
            .any(|d| d.message.contains("cannot be deleted"))
    );
}

#[test]
fn mod_profiles_visible_list_contains_all_profiles_in_a_scrollable_region() {
    use crate::modhost::profiles::{Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    for name in ["Default", "A", "Healer", "Tank"] {
        store.create(name, &Document::empty()).unwrap();
    }
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    gpu.context.io_mut().set_display_size([800., 600.]);
    gpu.context.io_mut().set_delta_time(1. / 60.);
    let ui = gpu.context.frame();
    ui.window("Addons")
        .size([700., 550.], dear_imgui_rs::Condition::Always)
        .build(|| manager.profile_controls(ui));
    gpu.render();
    manager.after_render();
    let raw = gpu.context.as_raw();
    let mut visible_list = false;
    unsafe {
        for i in 0..(*raw).Windows.Size {
            let w = *(*raw).Windows.Data.add(i as usize);
            if std::ffi::CStr::from_ptr((*w).Name)
                .to_string_lossy()
                .contains("Profiles list")
            {
                visible_list = (*w).Active && (*w).Size.y > 40. && (*w).Size.y < 250.;
            }
        }
    }
    assert!(
        visible_list,
        "profiles must have a visible bounded list rather than off-screen action buttons"
    );
    assert_eq!(
        store.names().unwrap(),
        ["A", "Caster", "Default", "Healer", "Melee", "Tank"]
    );
}

#[test]
fn mod_profiles_explicit_sharing_catalog_and_reselect_assignment() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    let a = CharacterSnapshot::new(true, "A", 3).unwrap();
    let b = CharacterSnapshot::new(true, "B", 3).unwrap();
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.queue_profile(ProfileAction::Load("Healer".into()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    manager.queue_profile(ProfileAction::Load("Healer".into()));
    manager.queue_profile(ProfileAction::SetClassDefault("Healer".into()));
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    let identity = Character::new("server.example", b).unwrap();
    let rows = store.catalog("Healer", Some(&identity)).unwrap();
    assert_eq!(
        rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["Caster", "Default", "Healer", "Melee", "Tank"]
    );
    let shared = rows.iter().find(|r| r.name == "Healer").unwrap();
    assert!(shared.active && shared.assigned);
    assert_eq!(shared.characters, 2);
    assert_eq!(shared.class_defaults, [3]);
    store.bind(&identity, "Default", false).unwrap();
    manager.queue_profile(ProfileAction::Load("Healer".into()));
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert_eq!(
        store.resolve(&identity).unwrap().0,
        "Healer",
        "Load for this character must assign even if the profile is already active"
    );
}

#[test]
fn mod_profiles_default_revert_remains_writable_and_keeps_separate_copy() {
    use crate::modhost::profiles::{CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package("a", true, "");
    let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
    let key = Storage::key(&addon).unwrap();
    let store = Store::new(Some(config.0.clone()));
    let mut template = Document::empty();
    template.enabled.insert(key.clone(), true);
    store.create("Default", &template).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    let a = CharacterSnapshot::new(true, "A", 3).unwrap();
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.queue_profile(ProfileAction::CopyCharacter("Tank".into()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.queue_profile(ProfileAction::Load("Default".into()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.queue_profile(ProfileAction::Revert);
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.queue(Command::Enable("a".into(), false));
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.flush_profile(&mut gpu.context, true);
    assert!(
        !store.read("Default").unwrap().enabled[&key],
        "reverting the template must keep subsequent edits in template mode"
    );
    assert!(
        store.read("A").unwrap().enabled[&key],
        "template edits must never alter an existing character's bundle"
    );
}

#[test]
fn mod_profiles_default_failure_can_load_a_healthy_character_assignment() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    store.create("Default", &Document::empty()).unwrap();
    store.create("Recovery", &Document::empty()).unwrap();
    fs::write(store.path("Default").unwrap(), b"broken").unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    let a = CharacterSnapshot::new(true, "A", 3).unwrap();
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.queue_profile(ProfileAction::Load("Recovery".into()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(
        store
            .resolve(&Character::new("server.example", a).unwrap())
            .unwrap()
            .0,
        "Recovery"
    );
    assert!(!manager.profile_waiting_world());
    assert_eq!(fs::read(store.path("Default").unwrap()).unwrap(), b"broken");
}

#[test]
fn mod_profiles_role_setup_preselects_healer_before_assignment() {
    use crate::modhost::profiles::{CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    store.create("Default", &Document::empty()).unwrap();
    let mut healer = Document::empty();
    healer.layout = "[Window][Healer]
Pos=19,29

"
    .into();
    store.create("Healer", &healer).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(
        &mut gpu.context,
        CharacterSnapshot::new(true, "Dru", 7),
        "server.example",
    );
    assert_eq!(
        manager.profile_name(),
        Some("Healer"),
        "Druid must preview its role, not silently create a character profile"
    );
    let character = crate::modhost::profiles::Character::new(
        "server.example",
        CharacterSnapshot::new(true, "Dru", 7).unwrap(),
    )
    .unwrap();
    assert!(
        store.world_choice(&character).unwrap().1,
        "preview must not assign silently"
    );
    gpu.context.io_mut().set_display_size([800., 600.]);
    gpu.context.io_mut().set_delta_time(1. / 60.);
    let ui = gpu.context.frame();
    manager.profile_setup_controls(ui);
    gpu.render();
    manager.after_render();
    let raw = gpu.context.as_raw();
    let mut visible = false;
    unsafe {
        for i in 0..(*raw).Windows.Size {
            let w = *(*raw).Windows.Data.add(i as usize);
            if std::ffi::CStr::from_ptr((*w).Name)
                .to_string_lossy()
                .contains("Set up mods for Dru")
            {
                visible = (*w).Active;
            }
        }
    }
    assert!(
        visible,
        "setup prompt must be visible with the manager closed"
    );
    manager.queue_profile(ProfileAction::CopyCharacter("Healer".into()));
    manager.profile_boundary(
        &mut gpu.context,
        CharacterSnapshot::new(true, "Dru", 7),
        "server.example",
    );
    assert_eq!(manager.profile_name(), Some("Dru"));
    assert_eq!(store.resolve(&character).unwrap().0, "Dru");
    assert_eq!(store.read("Dru").unwrap(), healer);
}

#[test]
fn mod_profiles_role_setup_default_assignment_remains_shared() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    store.create("Default", &Document::empty()).unwrap();
    let a = CharacterSnapshot::new(true, "A", 7).unwrap();
    store
        .bind(
            &Character::new("server.example", a).unwrap(),
            "Default",
            false,
        )
        .unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(manager.profile_name(), Some("Default"));
    gpu.context
        .load_ini_settings("[Window][Editable Default]\nPos=71,72\nSize=80,80\n\n");
    manager.queue_profile(ProfileAction::Save);
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert!(
        store
            .read("Default")
            .unwrap()
            .layout
            .contains("Editable Default"),
        "Default must save without template mode"
    );
    let b = CharacterSnapshot::new(true, "B", 7).unwrap();
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    manager.queue_profile(ProfileAction::Load("Default".into()));
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert_eq!(
        store
            .resolve(&Character::new("server.example", b).unwrap())
            .unwrap()
            .0,
        "Default"
    );
    assert_eq!(
        store
            .catalog("Default", None)
            .unwrap()
            .iter()
            .find(|r| r.active)
            .unwrap()
            .characters,
        2
    );
    assert!(
        store.read("B").is_err(),
        "sharing Default must not force a copy"
    );
}

#[test]
fn mod_profiles_role_setup_seeds_missing_roles_without_overwriting() {
    use crate::modhost::profiles::{Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    let mut default = Document::empty();
    default.layout = "[Window][Seed]
Pos=1,2

"
    .into();
    store.create("Default", &default).unwrap();
    let custom = Document::empty();
    store.create("Tank", &custom).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    for name in ["Healer", "Melee", "Caster"] {
        assert_eq!(store.read(name).unwrap(), default);
    }
    assert_eq!(store.read("Tank").unwrap(), custom);
    let original = fs::read(store.path("Healer").unwrap()).unwrap();
    default.layout = "changed later".into();
    store.write("Default", &default).unwrap();
    store.delete("Melee", "Default").unwrap();
    manager.enable_profiles(Some(config.0.clone()));
    assert_eq!(fs::read(store.path("Healer").unwrap()).unwrap(), original);
    assert!(
        store.read("Melee").is_err(),
        "first-run seeding must not resurrect a deleted role"
    );
    assert_eq!(store.read("Tank").unwrap(), custom);
}

#[test]
fn mod_profiles_role_setup_close_uses_preselection() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    for name in ["Default", "Healer"] {
        store.create(name, &Document::empty()).unwrap();
    }
    let a = CharacterSnapshot::new(true, "Dru", 7).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    manager.queue_profile(ProfileAction::SetupClose);
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(
        store
            .resolve(&Character::new("server.example", a).unwrap())
            .unwrap()
            .0,
        "Healer"
    );
}

#[test]
fn mod_profiles_role_setup_share_propagates_to_another_character() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    root.package("a",true,"value=0; SERVICES.register_callback(SERVICES.callback_type.Save,function() return {value=value} end); SERVICES.register_callback(SERVICES.callback_type.Load,function(s) value=s.value end)");
    let addon = crate::modhost::vm::discovery::discover(&root.0).addons.remove(0);
    let key = Storage::key(&addon).unwrap();
    let mut doc = Document::empty();
    doc.enabled.insert(key.clone(), true);
    let lua = mlua::Lua::new();
    doc.addons.insert(
        key,
        crate::modhost::vm::profile::encode(lua.load("return {value=11}").eval().unwrap()).unwrap(),
    );
    for name in ["Default", "Healer"] {
        store.create(name, &doc).unwrap();
    }
    let a = CharacterSnapshot::new(true, "A", 7).unwrap();
    let b = CharacterSnapshot::new(true, "B", 9).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(manager.profile_name(), Some("Healer"));
    manager.queue_profile(ProfileAction::Load("Healer".into()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.entries[0]
        .instance
        .as_ref()
        .unwrap()
        .host
        .execute("value=77")
        .unwrap();
    manager.queue_profile(ProfileAction::Save);
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    store
        .bind(
            &Character::new("server.example", b).unwrap(),
            "Healer",
            false,
        )
        .unwrap();
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    assert_eq!(
        manager.entries[0]
            .instance
            .as_ref()
            .unwrap()
            .host
            .lua
            .globals()
            .get::<i32>("value")
            .unwrap(),
        77
    );
    let rows = store
        .catalog(
            "Healer",
            Some(&Character::new("server.example", b).unwrap()),
        )
        .unwrap();
    assert_eq!(rows.iter().find(|r| r.active).unwrap().characters, 2);
}

#[test]
fn mod_profiles_role_setup_new_character_never_inherits_previous_live_state() {
    use crate::modhost::profiles::{Character, CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    root.package("a",true,"value=0; transient=0; SERVICES.register_callback(SERVICES.callback_type.Save,function() return {value=value} end); SERVICES.register_callback(SERVICES.callback_type.Load,function(s) value=s.value end); eqoa.events.on('render', function() transient=transient+1; eqoa.imgui.Begin('Orb');eqoa.imgui.End() end)");
    root.package("extra", false, "");
    let addons = crate::modhost::vm::discovery::discover(&root.0).addons;
    let key = Storage::key(addons.iter().find(|a| a.id == "a").unwrap()).unwrap();
    let extra = Storage::key(addons.iter().find(|a| a.id == "extra").unwrap()).unwrap();
    let lua = mlua::Lua::new();
    for (name, value, pos, enabled) in [
        ("Default", 11, "10,20", false),
        ("Healer", 11, "10,20", false),
        ("Previous", 77, "110,120", true),
    ] {
        let mut doc = Document::empty();
        doc.enabled.insert(key.clone(), true);
        doc.enabled.insert(extra.clone(), enabled);
        doc.addons.insert(
            key.clone(),
            crate::modhost::vm::profile::encode(
                lua.load(format!("return {{value={value}}}"))
                    .eval()
                    .unwrap(),
            )
            .unwrap(),
        );
        doc.layout = format!("[Window][Orb]\nPos={pos}\nSize=80,80\nCollapsed=0\n\n");
        store.create(name, &doc).unwrap();
    }
    let a = CharacterSnapshot::new(true, "A", 0).unwrap();
    let b = CharacterSnapshot::new(true, "B", 7).unwrap();
    store
        .bind(
            &Character::new("server.example", a).unwrap(),
            "Previous",
            false,
        )
        .unwrap();
    let seed = fs::read(store.path("Healer").unwrap()).unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager
        .entries
        .iter()
        .find(|e| e.metadata.id == "a")
        .unwrap()
        .instance
        .as_ref()
        .unwrap()
        .host
        .execute("value=999; transient=99")
        .unwrap();
    // A click queued on the old world's final frame must not answer B's setup.
    manager.queue_profile(ProfileAction::SetupClose);
    manager.profile_boundary(&mut gpu.context, Some(b), "server.example");
    assert!(
        store
            .world_choice(&Character::new("server.example", b).unwrap())
            .unwrap()
            .1,
        "B must still get its setup prompt"
    );
    assert_eq!(manager.profile_name(), Some("Healer"));
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    let host = &manager
        .entries
        .iter()
        .find(|e| e.metadata.id == "a")
        .unwrap()
        .instance
        .as_ref()
        .unwrap()
        .host;
    assert_eq!(host.lua.globals().get::<i32>("value").unwrap(), 11);
    assert_eq!(host.lua.globals().get::<i32>("transient").unwrap(), 1);
    assert!(
        !manager
            .entries
            .iter()
            .find(|e| e.metadata.id == "extra")
            .unwrap()
            .enabled_intent
    );
    let mut layout = String::new();
    gpu.context.save_ini_settings(&mut layout);
    assert!(layout.contains("[Window][Orb]\nPos=10,20"), "{layout}");
    manager.flush_profile(&mut gpu.context, true);
    assert_eq!(
        fs::read(store.path("Healer").unwrap()).unwrap(),
        seed,
        "preview must not publish before Use or Copy"
    );
}

#[test]
fn mod_profiles_role_setup_waits_for_concurrent_role_seeding() {
    use crate::modhost::profiles::{CharacterSnapshot, Document, Store};
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    let store = Store::new(Some(config.0.clone()));
    store.create("Default", &Document::empty()).unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(
            store
                .path("Default")
                .unwrap()
                .parent()
                .unwrap()
                .join("profiles.lock"),
        )
        .unwrap();
    lock.try_lock().unwrap();
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    let a = CharacterSnapshot::new(true, "Dru", 7).unwrap();
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert!(
        manager.profile_waiting_world(),
        "a busy first-run seed must retry instead of previewing the wrong profile"
    );
    drop(lock);
    std::thread::sleep(std::time::Duration::from_millis(2100));
    manager.profile_boundary(&mut gpu.context, Some(a), "server.example");
    assert_eq!(manager.profile_name(), Some("Healer"));
    assert!(!manager.profile_waiting_world());
}


/// The Save profile button answers: "Saved to <profile>" beside the buttons for three seconds, then nothing.
#[test]
fn mod_profiles_save_says_where_it_saved_for_three_seconds() {
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package("a", true, "");
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.queue_profile(ProfileAction::Load("Default".into()));
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    let now = std::time::Instant::now();
    assert_eq!(manager.profile_feedback_for_test(now), None, "control: nothing is said before a save");
    manager.queue_profile(ProfileAction::Save);
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    let at = std::time::Instant::now();
    assert_eq!(manager.profile_feedback_for_test(at), Some(("Saved to Default".to_string(), false)));
    let later = at + std::time::Duration::from_millis(2900);
    assert!(manager.profile_feedback_for_test(later).is_some(), "still shown just under its time");
    let gone = at + std::time::Duration::from_millis(3100);
    assert_eq!(manager.profile_feedback_for_test(gone), None, "and gone after it");
}

/// A save that failed says so, as an error, in the same place: here a mod's Save callback raises.
#[test]
fn mod_profiles_a_failed_save_shows_its_error() {
    let Some(mut gpu) = Gpu::new() else {
        return;
    };
    let root = Scratch::new();
    let config = Scratch::new();
    root.package("b", true, "SERVICES.register_callback(SERVICES.callback_type.Save,function() error('synthetic Save failure') end)");
    let mut manager = gpu.manager(&root.0, Some(config.0.clone()));
    manager.enable_profiles(Some(config.0.clone()));
    manager.queue_profile(ProfileAction::Load("Default".into()));
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    gpu.begin();
    manager.frame(Snapshot::default());
    gpu.render();
    manager.after_render();
    manager.queue_profile(ProfileAction::Save);
    manager.profile_boundary(&mut gpu.context, None, "server.example");
    let (text, error) = manager.profile_feedback_for_test(std::time::Instant::now()).expect("the failed save said something");
    assert!(error, "it is an error: {text}");
    assert!(text.starts_with("Not saved: ") && text.contains("Save callback failed"), "{text}");
}
