//! The Controls rows' tests need a mod's `Host`: `option_test_host` makes one from a scratch folder with a one-line script.

use crate::modhost::vm::host::Host;



// Package metadata supplies identity exactly as discovery does in production.

fn option_test_host(id: &str) -> Host {

    use crate::modhost::vm::discovery::{DiscoveredAddon, EntryMode};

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

        entry_mode: EntryMode::Once,

        capabilities_declared: true,

        requested_capabilities: Vec::new(),

        extensions: Default::default(),

        initially_enabled: true,

        mods_root: None,

    })

    .unwrap()

}



#[path = "round7e_key_tests.rs"]

mod round7e_key_tests;

