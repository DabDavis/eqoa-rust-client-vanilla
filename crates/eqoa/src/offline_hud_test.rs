//! Manual, offline-only visual fixture. Uses the player's disc read-only and a
//! session whose transport never sends or receives a datagram. Run this ignored
//! test alone with EQOA_ISO, EQOA_OFFLINE_HUD_OUT and an isolated EQOA_CACHE.

use super::*;

// Read-only 2026-11-17 server-spell snapshot: real names and their paired
// UI.CSF back/front DictIDs. These mixed-class examples repeat across the
// synthetic 40-slot fixture; they are not a real player's spell loadout.
// Fields: name, back, front, level, cast, recast, power, scope.
const FIXTURE_SPELLS: [(&str, i64, i64, i64, i64, i64, i64, i64); 8] = [
    ("Unstable Mixture", -1809115846, -466420384, 1, 1, 2, 5, 0),
    ("Nimble Strike", 486870879, -1265863830, 1, 0, 30, 8, 1),
    ("Chant of Battle", 593297002, -2143509564, 3, 1, 1, 36, 2),
    ("Clashing Verses", 486870879, 1589074753, 4, 2, 1, 25, 1),
    ("Minor Healing", 486870879, -2105187409, 1, 2, 1, 15, 1),
    ("Root", 486870879, -610493769, 8, 3, 6, 20, 1),
    ("Excite", 439871130, -630227479, 1, 2, 1, 15, 3),
    ("Fire Bolt", 486870879, 829958967, 4, 1, 1, 17, 1),
];

#[path = "pc_window_test.rs"]
mod pc_window_test;
#[path = "resized_hud_test.rs"]
mod resized_hud_test;
#[path = "language_shots_test.rs"]
mod language_shots_test;
#[path = "bag_view_test.rs"]
mod bag_view_test;

struct Nowhere;
impl net::session::Datagrams for Nowhere {
    fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
    fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> { None }
}

pub(super) fn fixture_play() -> Play {
    let mut session = net::session::Session::connect_with(Box::new(Nowhere), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "offline-fixture", [0; 32]).unwrap();
    session.self_id = Some(0x100);
    session.expansion = 2;
    let mut p = Play::new(session, net::session::Player::default(), Box::default());
    p.dump.player.level = 35;
    p.stats.stat[7] = 750;
    p.stats.stat[8] = 1000;
    p.stats.stat[9] = 460;
    p.stats.stat[10] = 700;
    let actor = |id, name: &str, hp| net::entity::Entity {
        id, kind: net::entity::TYPE_CREATURE, p19: hp,
        creature: Some(net::entity::Creature { name: name.into(), ..Default::default() }),
        ..Default::default()
    };
    let mut me = actor(0x100, "Adventurer", 75);
    me.model = crate::viewer::HUMAN as u32;
    me.drawn_model = crate::viewer::HUMAN as u32;
    me.scale = 1.0;
    p.entities.slots[0] = Some(me);
    p.entities.slots[1] = Some(actor(0x200, "Training Dummy", 85));
    p.target = 0x200;
    // Exercise every real slot with repeated, mixed-class named examples.
    for slot in 0..40i64 {
        let id = slot + 1;
        let i = slot as usize % FIXTURE_SPELLS.len();
        let (name, icon_back, icon_front, level, cast_time, cooldown, power_cost, scope) = FIXTURE_SPELLS[i];
        p.abilities.insert(id, net::dump::Ability { id, display_index: slot, valid: 1, slot, p14: 1, name: name.into(), icon_back, icon_front, level, cast_time, cooldown, power_cost, scope, ..Default::default() });
    }
    for (index, name, wear, attack) in [(0, "Sword", 12, 1), (1, "Bow", 14, 7), (2, "Wand", 18, 1), (3, "Pole", 20, 1)] {
        let id = 100 + index;
        p.dump.inventory.items.push(net::dump::NetItem { equip_slot: -1, quick_slot: -1, item: net::dump::Item { id: id as i64, wear_slot: wear, attack_type: attack, ..Default::default() }, ..Default::default() });
        p.gear.set(index as u8, name.into(), id, u32::MAX);
    }
    crate::play_tables(&mut p).expect("disc UI text tables");
    p.add_chat("A friend tells you, 'Welcome to the offline fixture.'".into(), [1.0, 0.5, 1.0, 1.0]);
    p.add_chat("You hit a training dummy for 24 damage.".into(), [1.0; 4]);
    p.add_chat("Welcome to EverQuest Online Adventures.".into(), [1.0; 4]);
    p.add_chat("Offline fixture: mixed-class spell examples, not a player loadout.".into(), [1.0; 4]);
    p.add_chat("Friend: Ready for adventure?".into(), [1.0; 4]);
    p
}

/// Whether the disc `fixture_play`'s tables come from is here: a build
/// machine has none, and a test that is not its own shot then skips.
pub(super) fn has_disc() -> bool {
    let here = crate::disc(None).is_ok();
    if !here {
        eprintln!("SKIP: no disc (EQOA_ISO)");
    }
    here
}

pub(super) fn offline_assets() -> (esf::Library, crate::viewer::Source, std::path::PathBuf) {
    let iso = std::env::var("EQOA_ISO").expect("absolute EQOA_ISO is required");
    let output = std::path::PathBuf::from(std::env::var_os("EQOA_OFFLINE_HUD_OUT").expect("EQOA_OFFLINE_HUD_OUT is required"));
    assert!(std::path::Path::new(&iso).is_absolute() && output.is_absolute());
    assert!(output.is_dir());
    assert!(std::env::var_os("EQOA_CACHE").is_some(), "use an isolated cache");
    for module in [crate::modules::Module::Client, crate::modules::Module::Support] {
        crate::modules::load_now(module, std::path::Path::new(&iso)).expect("real disc module");
    }
    let (probe, _) = crate::source("TUNARIA.ESF", &["walk".into(), "84".into()]).expect("offline world");
    let zone = vi::world::World::<vi::fpu::Ee>::zone_at(probe.file(0), 4829.0, 17154.0).expect("Qeynos zone");
    drop(probe);
    let (mut lib, src) = crate::source("TUNARIA.ESF", &["walk".into(), zone.to_string()]).expect("Qeynos world");
    let mut disc = crate::disc(None).unwrap();
    let ui = esf::Container::open(disc.read("UI.CSF").unwrap()).unwrap();
    for &(name, back, front, ..) in &FIXTURE_SPELLS {
        for (id, dimension, crop) in [(back, 64, [46usize, 34usize]), (front, 32, [22, 22])] {
            let surface = ui.surfaces.iter().find(|s| s.dict_id as u32 == id as u32 && s.width == dimension && s.height == dimension)
                .unwrap_or_else(|| panic!("{name} surface {id} is absent or has the wrong dimensions"));
            let image = surface.decode(&ui.data).unwrap_or_else(|| panic!("{name} surface {id} does not decode"));
            let mut transparent = 0;
            let mut visible = 0;
            for y in 0..crop[1] {
                for x in 0..crop[0] {
                    if image.rgba[(y * image.width as usize + x) * 4 + 3] == 0 { transparent += 1; } else { visible += 1; }
                }
            }
            assert!(visible > 0, "{name} crop {id} must contain visible pixels");
            eprintln!("fixture {name}: surface={:#010x}, source={}x{}, crop={}x{}, transparent={}, visible={}", id as u32, dimension, dimension, crop[0], crop[1], transparent, visible);
        }
    }
    lib.add("UI.CSF", ui);
    for file in ["ITEM.ESF", "ARIAL.CSF", "ARIALUI.CSF", "ITEMICON.ESF", "SPELLFX.CSF", "FX.CSF", "ADDART.CSF"] {
        lib.add(file, esf::Container::open(disc.read(file).unwrap()).unwrap());
    }
    (lib, src, output)
}

#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_sacrifice_target_png() {
    let (mut lib, src, output) = offline_assets();
    let ui = &lib.files[lib.file_named("UI.CSF").unwrap()].1;
    let icon = ui.surfaces.iter().find(|s| s.dict_id as u32 == crate::hud::SACRIFICE_ICON).expect("Sacrifice icon");
    assert!(icon.decode(&ui.data).unwrap().rgba.chunks_exact(4).any(|px| px[3] != 0));
    crate::settings::testing::reset(false);
    for (pc, count) in [(true, 15), (false, 1)] {
        crate::settings::set_ui_mode(pc).unwrap();
        let mut p = fixture_play();
        // The mock transport has no peer. Drop its pending login before the
        // offline render or its timeout correctly clears all dungeon HUD state.
        p.session.conn = None;
        p.session.drdp = drdp::Drdp::create_client(drdp::Addr { ip: [127, 0, 0, 1], port: 5000 }, p.session.now());
        p.entities.slots[1].as_mut().unwrap().creature.as_mut().unwrap().name = "The Named King".into();
        p.target_info = Some(2);
        let mut msg = vec![11, 1, 0, 0, 0];
        msg.extend_from_slice(&p.target.to_le_bytes());
        msg.extend_from_slice(&[p.player.world as u8, count]);
        p.cutscene.message(&msg, 0);
        assert_eq!(p.cutscene.sacrifice_stacks(p.player.world, p.target), count);
        let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
        let path = output.join(format!("sacrifice-{count}.png"));
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), (1280, 720), path.to_str().unwrap(), Some(p)).expect("offline target HUD");
    }
}

#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_pc_and_controller_hud_png() {
    let (mut lib, src, output) = offline_assets();
    let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
    crate::settings::testing::reset(false);
    let narrow = std::env::var_os("EQOA_HUD_NARROW").is_some();
    for pc in [false, true] {
        if narrow && !pc { continue; }
        crate::settings::set_ui_mode(pc).unwrap();
        if pc {
            crate::settings::set_chat_detached(1, true).unwrap();
            crate::settings::keep_chat_pane_size(1, 70, 5);
        }
        let name = if pc { "offline-pc-hud.png" } else { "offline-controller-hud.png" };
        let path = output.join(name);
        let size = if narrow { (640, 480) } else { (960, 540) };
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), size, path.to_str().unwrap(), Some(fixture_play())).expect("offline HUD capture");
        eprintln!("{} HUD screen {:?}, pieces {:?}", if pc { "PC" } else { "Controller" },
            crate::hudlayout::Beyond::of(size).screen(), crate::hudlayout::drawn_all());
    }
}

/// The chat box with LFG's tab beside Main, unread and shown, and detached, in
/// both interfaces.
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_lfg_tab_png() {
    let (mut lib, src, output) = offline_assets();
    let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
    for (pc, shown, detached, name) in [(false, 0, false, "lfg-controller-main"), (false, 4, false, "lfg-controller"), (true, 0, false, "lfg-pc-main"), (true, 4, false, "lfg-pc"), (true, 0, true, "lfg-pc-detached"), (true, 4, false, "lfg-pc-narrow"), (true, 0, true, "lfg-pc-detached-narrow")] {
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(pc).unwrap();
        crate::settings::set_client(crate::settings::ClientOptions { chat_always: true, ..crate::settings::client() });
        if detached { crate::settings::set_chat_detached(4, true).unwrap(); }
        if name.ends_with("narrow") {
            for t in [0, 4] { crate::settings::keep_chat_pane_size(t, 50, 5); }
            crate::settings::set_chat_tab_name(4, "Grouping").unwrap();
        }
        let mut p = fixture_play();
        // a box with its tab chosen, which the first frame keeps
        let opts = crate::settings::client();
        let mut chat = crate::chat::WndChat::new();
        chat.set_tabs(opts.chat_tabs, opts.chat_tab_names);
        chat.show_tab(shown);
        p.wnd_chat = Some(chat);
        p.add_chat("Friend tells LFG: Cleric and tank for Guk, level 30".into(), crate::chat::LFG_COLOR);
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), (960, 720), output.join(format!("{name}.png")).to_str().unwrap(), Some(p)).expect("LFG tab capture");
    }
    crate::settings::testing::reset(false);
}

/// Each setup a new character may choose (`playstyle`), on a computer's screen
/// and a phone's.
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_play_styles_png() {
    use crate::playstyle::Style;
    let (mut lib, src, output) = offline_assets();
    let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
    for (style, phone, size) in [
        (Style::Pc, false, (1280, 720)), (Style::Controller, false, (1280, 720)), (Style::Original, false, (1280, 720)),
        (Style::Pc, false, (1024, 768)), (Style::Controller, false, (1024, 768)),
        (Style::Controller, true, (844, 390)), (Style::Controller, true, (390, 844)),
    ] {
        crate::settings::testing::reset(false);
        crate::settings::set_client(style.apply(crate::settings::client(), phone, phone));
        assert!(crate::settings::save_hud_layout(style.hud(phone).unwrap_or_default()));
        crate::hudlayout::testing_reset();
        let mut p = fixture_play();
        p.touched = phone;
        let name = format!("style-{}-{}x{}.png", style.key(), size.0, size.1);
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), size, output.join(name).to_str().unwrap(), Some(p)).expect("play style capture");
    }
    crate::settings::testing::reset(false);
}

#[test]
#[ignore = "offline touch editor visual check with a local disc and output directory"]
fn offline_touch_layout_editor_png() {
    let (mut lib, src, output) = offline_assets();
    crate::settings::testing::reset(false);
    for (size, name) in [((844, 390), "touch-landscape.png"), ((390, 844), "touch-portrait.png")] {
        crate::touch::set_editing(true);
        let script = crate::viewer::Script { ms: 512, controls: Default::default() };
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), size, output.join(name).to_str().unwrap(), Some(fixture_play())).expect("touch editor capture");
        crate::touch::set_editing(false);
    }
    // the arrows and the left stick placed on an upright phone: sideways, one
    // layout for both (as an older client.opt's is), then one of its own
    let old = crate::settings::ClientOptions::from_text("touch_pos.left_stick=1150,9550\ntouch_pos.up=1940,6610\ntouch_pos.down=1940,7740\ntouch_pos.left=790,7175\ntouch_pos.right=3100,7175\n");
    let own = old.with_touch_opts(false, &crate::touch::reset_opts(old.touch_opts(false)));
    for (c, size, name) in [(old, (844, 390), "one-layout-sideways.png"), (own, (844, 390), "own-layout-sideways.png"), (own, (390, 844), "own-layout-upright.png")] {
        crate::settings::set_client(c);
        crate::touch::set_editing(true);
        let script = crate::viewer::Script { ms: 512, controls: Default::default() };
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), size, output.join(name).to_str().unwrap(), Some(fixture_play())).expect("touch layout capture");
        crate::touch::set_editing(false);
    }
    crate::settings::testing::reset(false);
}

/// The focus's power bar over a target box, and the Mercenary menu's overview
/// and Stats page (Heirloom petitions 4661 and 4694).
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_focus_power_and_merc_stats_png() {
    let (mut lib, src, output) = offline_assets();
    let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
    crate::settings::testing::reset(false);
    let mut fields = vec![
        net::mercmenu::Field { id: 1, label: "Stance".into(), value: "Assist".into(), options: vec!["Assist".into()], ..Default::default() },
        net::mercmenu::Field { id: 2, label: "Movement".into(), value: "Follow".into(), options: vec!["Follow".into()], ..Default::default() },
        net::mercmenu::Field { id: 3, label: "Mode".into(), value: "Area of effect".into(), options: vec!["Area of effect".into()], ..Default::default() },
    ];
    for (i, (label, value)) in [("Health", "13281 / 13281"), ("Power", "6992 / 6992"), ("Armor", "1893"), ("Strength", "400"), ("Stamina", "400"),
        ("Agility", "311"), ("Dexterity", "288"), ("Wisdom", "250"), ("Intelligence", "400"), ("Charisma", "120"), ("Poison resist", "140"),
        ("Disease resist", "140"), ("Fire resist", "165"), ("Cold resist", "140"), ("Lightning resist", "140"), ("Arcane resist", "245")].into_iter().enumerate()
    {
        fields.push(net::mercmenu::Field { id: 20 + i as u8, page: 2, label: label.into(), value: value.into(), ..Default::default() });
    }
    let menu = net::mercmenu::Menu { slot: 1, present: true, name: "Kardi".into(), class: "Cleric".into(), race: "Human".into(), status: "Active".into(), level: 60, fields, ..Default::default() };
    for (name, page) in [("offline-focus-power.png", None), ("offline-merc-menu.png", Some(0)), ("offline-merc-stats.png", Some(2))] {
        let mut p = fixture_play();
        p.session.power_bars.push((0x200, 178));
        p.focus = Some(crate::focus::Focus { id: 0x200, name: "Training Dummy".into(), con: None });
        if let Some(page) = page {
            p.session.merc_menu = true;
            p.open_native_mercenary();
            p.merc.native.page = page;
            p.merc.native_data = Some(menu.clone());
        }
        let path = output.join(name);
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), (1280, 960), path.to_str().unwrap(), Some(p)).expect("offline HUD capture");
    }
}

/// The quick chat's macro window (`macrolines`), a good macro, one with a bad
/// line and an empty one, and the kind window its row is on.
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_macro_window_png() {
    let (mut lib, src, output) = offline_assets();
    let script = crate::viewer::Script { ms: 1500, controls: Default::default() };
    for (name, pc, text) in [
        ("macro-window.png", true, Some("/icon 2\n/assist\n/cast a1\n/wait 2\n/cast b3\n/g Nuking %4!")),
        ("macro-edit-controller.png", false, Some("/assist\n/cast a1")),
        ("macro-edit-keyboard.png", true, Some("/assist\n/cast a1")),
        ("macro-bar-controller.png", false, None),
        ("macro-bar-pc.png", true, None),
        ("macro-window-bad.png", false, Some("/target a very long name that goes past the end of the window's own row\n/autocast on")),
        ("macro-window-empty.png", true, Some("")),
        ("macro-kind.png", true, None),
        ("command-lfg.png", true, None),
    ] {
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(pc).unwrap();
        let mut p = fixture_play();
        p.loading = Default::default();
        if name.contains("bar") {
            // on the second gem, its spell let go
            for a in p.abilities.values_mut().filter(|a| (0..14).contains(&a.slot)) {
                a.slot = -1;
            }
            p.macro_gems.character(p.player.server_id, &p.dump.player.name);
            for n in 0..crate::macroicon::COUNT {
                let gem = crate::macrogems::Gem { name: crate::ui::wide("Nuke"), line: crate::ui::wide(&format!("/icon {n}\n/assist\n/cast a1")) };
                p.macro_gems.on.insert(n as i64, gem);
            }
            p.hud_menus.menus[0].sel = 1;
        } else {
            p.mode = 30;
            p.keyboard = pc;
            crate::editbox::keyboard_pressed();
            if !name.contains("command") { p.quick.testing_macro(text, name.contains("edit")); }
            if name.contains("command") {
                p.quick.testing_command(34);
            }
        }
        let path = output.join(name);
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), (1280, 960), path.to_str().unwrap(), Some(p)).expect("offline HUD capture");
    }
}

/// A vampire's blood beside the buffs (Heirloom petition 4730), on both UIs:
/// 12 with two buffs, 0 alone, and no icon without Feed (the control).
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_blood_count_png() {
    let (mut lib, src, output) = offline_assets();
    let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
    for (name, pc, feed, blood, buffs) in [("offline-blood-12.png", true, true, 12, 2), ("offline-blood-0.png", false, true, 0, 0), ("offline-blood-none.png", true, false, 12, 2)] {
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(pc).unwrap();
        let mut p = fixture_play();
        p.session.buffs_offer = true;
        p.session.agree_buffs(true);
        for i in 0..buffs {
            let (name, _, icon, ..) = FIXTURE_SPELLS[i];
            p.session.buffs.push(net::buffs::Line { whose: net::buffs::ON_PLAYER, removable: true, id: 1 + i as u32, icon: icon as u32, left_ms: net::buffs::NO_END, name: name.into(), stacks: 0 });
        }
        if feed {
            p.abilities.insert(900, net::dump::Ability { id: 900, display_index: 90, valid: 1, slot: -1, name: "Feed".into(), ..Default::default() });
        }
        if blood > 0 {
            p.dump.inventory.items.push(net::dump::NetItem { quantity: blood, equip_slot: -1, quick_slot: -1, item: net::dump::Item { name: "Unit of Blood".into(), ..Default::default() }, ..Default::default() });
        }
        let path = output.join(name);
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), (1280, 960), path.to_str().unwrap(), Some(p)).expect("offline HUD capture");
    }
}

/// The faction tracker (Heirloom petition 3216) in the Controller's HUD: a
/// standing below zero (red, the bar to the left) and one above (blue, to the
/// right), each in Both; Number and Bar alone once each.
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_faction_tracker_png() {
    let (mut lib, src, output) = offline_assets();
    let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
    for (name, standing, style) in [
        ("offline-faction-both-red.png", -480, crate::factiontrack::Style::Both),
        ("offline-faction-both-blue.png", 820, crate::factiontrack::Style::Both),
        ("offline-faction-number.png", -49, crate::factiontrack::Style::Number),
        ("offline-faction-bar.png", 1500, crate::factiontrack::Style::Bar),
    ] {
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions { faction_track_style: style, ..crate::settings::client() });
        let mut p = fixture_play();
        p.session.faction_track_offer = true;
        p.follow_faction("The Freeport Militia", true);
        p.faction_track_heard(true, "The Freeport Militia".into(), standing);
        let path = output.join(name);
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), (960, 540), path.to_str().unwrap(), Some(p)).expect("offline HUD capture");
        eprintln!("{name}: pieces {:?}", crate::hudlayout::drawn_all());
    }
}

/// Uses actual HUD quads and Move HUD controls, but an in-memory account and a
/// transport that cannot contact a server. Run alone (`--test-threads=1`).
#[test]
#[ignore = "manual offline GPU interaction test: requires local disc"]
fn offline_chat_move_resize_pin_reopen_and_hit_test() {
    use crate::hudlayout::{self, Beyond, Piece};
    let (mut lib, src, output) = offline_assets();
    let size = (960, 540);
    let beyond = Beyond::of(size);
    let path = output.join("offline-chat-interaction.png");
    let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
    crate::settings::testing::reset(false);
    hudlayout::testing_reset();
    crate::settings::set_ui_mode(true).unwrap();
    crate::settings::set_chat_detached(1, true).unwrap();
    hudlayout::set_unlocked(true);
    let mut pointer = fixture_play();
    pointer.loading.wait = None;
    let render = |lib: &mut esf::Library| {
        crate::viewer::shot_with(lib, &src, None, Some(script), size, path.to_str().unwrap(), Some(fixture_play())).unwrap();
    };
    let rect = |piece| hudlayout::drawn_all().into_iter().find(|(p, _)| *p == piece).expect("piece drawn").1;
    let px = |p| render::ui::window_from_frame(size, p);
    let drag = |p: &mut Play, from: [f32; 2], to: [f32; 2]| {
        assert!(p.hud_press(px(from), size), "press {from:?}");
        assert!(p.hud_drag(px(to), size), "drag {to:?}");
        assert!(p.hud_release());
    };
    render(&mut lib);
    let main_before = hudlayout::layout().get(Piece::Chat);
    let pane_before = hudlayout::layout().get(Piece::Chat1);
    let r = rect(Piece::Chat);
    let mid = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
    drag(&mut pointer, mid, [mid[0] + 25.0, mid[1]]);
    assert_ne!(hudlayout::layout().get(Piece::Chat), main_before);
    assert_eq!(hudlayout::layout().get(Piece::Chat1), pane_before);
    render(&mut lib);
    let main_moved = hudlayout::layout().get(Piece::Chat);
    let r = rect(Piece::Chat1);
    let mid = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
    drag(&mut pointer, mid, [mid[0] + 20.0, mid[1] - 15.0]);
    assert_ne!(hudlayout::layout().get(Piece::Chat1), pane_before);
    assert_eq!(hudlayout::layout().get(Piece::Chat), main_moved);
    render(&mut lib);
    let main_size = crate::settings::chat_pane_size(0);
    let pane_size = crate::settings::chat_pane_size(1);
    let r = rect(Piece::Chat);
    let grip = [r[0] + 4.0, r[1] + 5.0];
    drag(&mut pointer, grip, [grip[0] - 40.0, grip[1]]);
    let resized_main = crate::settings::chat_pane_size(0);
    assert!(resized_main.0 > main_size.0 && resized_main.1 == main_size.1, "width only");
    assert_eq!(crate::settings::chat_pane_size(1), pane_size);
    render(&mut lib);
    let r = rect(Piece::Chat1);
    let grip = [r[0] + 4.0, r[1] + 5.0];
    drag(&mut pointer, grip, [grip[0], grip[1] - 20.0]);
    let resized_pane = crate::settings::chat_pane_size(1);
    assert!(resized_pane.0 == pane_size.0 && resized_pane.1 > pane_size.1, "height only");
    assert_eq!(crate::settings::chat_pane_size(0), resized_main);
    render(&mut lib);
    let r = rect(Piece::Chat1);
    let pin = [r[2] - 5.0, r[1] + 5.0];
    assert!(pointer.hud_press(px(pin), size));
    assert!(pointer.hud_release());
    assert!(hudlayout::layout().to_text().contains("pin chat1\n"));
    let pane_pinned = hudlayout::layout().get(Piece::Chat1);
    let mid = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
    assert!(pointer.hud_press(px(mid), size));
    assert!(!pointer.hud_drag(px([mid[0] - 20.0, mid[1]]), size));
    assert!(pointer.hud_release());
    assert_eq!(hudlayout::layout().get(Piece::Chat1), pane_pinned);
    // Force the HUD to reload persisted placement, and switch away and back to
    // exercise the saved interface profile as when reopening the client.
    hudlayout::testing_reset();
    assert_eq!(hudlayout::layout().get(Piece::Chat1), pane_pinned);
    assert!(hudlayout::layout().to_text().contains("pin chat1\n"));
    crate::settings::set_ui_mode(false).unwrap();
    crate::settings::set_ui_mode(true).unwrap();
    assert_eq!(crate::settings::chat_pane_size(0), resized_main);
    assert_eq!(crate::settings::chat_pane_size(1), resized_pane);
    assert!(crate::settings::client().chat_detached[0]);
    assert_eq!(hudlayout::layout().get(Piece::Chat1), pane_pinned);
    hudlayout::set_unlocked(true);
    render(&mut lib);
    let main_rect = rect(Piece::Chat);
    let pane_rect = rect(Piece::Chat1);
    assert!(main_rect[2] <= pane_rect[0] || pane_rect[2] <= main_rect[0] || main_rect[3] <= pane_rect[1] || pane_rect[3] <= main_rect[1], "the independently moved panes remain separate: {main_rect:?}, {pane_rect:?}");
    let r = rect(Piece::Chat1);
    assert!(pointer.hud_press(px([r[2] - 5.0, r[1] + 5.0]), size));
    assert!(pointer.hud_release());
    assert!(!hudlayout::layout().to_text().contains("pin chat1\n"));
    hudlayout::set_unlocked(false);
    // Exercise the ordinary pointer and inline-input paths using each pane's
    // saved move and scale. The hit coordinates come from the chat windows
    // themselves; the screen conversion is the same one used by the viewer.
    let vui = crate::pointer::testing::vui();
    let mut raster = crate::pointer::testing::NullRaster;
    let measure = |s: &[u16]| s.len() as i32 * 8;
    let opts = crate::settings::client();
    let screen_width = render::ui::SCREEN_W + 2.0 * beyond.side;
    let mut chat = crate::chat::WndChat::new();
    chat.always = true;
    chat.set_tabs(opts.chat_tabs, opts.chat_tab_names);
    chat.resize(crate::chat::ChatSize::from_dimensions(&opts, screen_width, resized_main), measure);
    for i in 0..15 {
        chat.add_line(&format!("Someone: main line {i}"), [1.0; 4], 0, measure, &[]);
        chat.add_line(&format!("Someone tells you, 'line {i}'"), [1.0; 4], 0, measure, &[]);
    }
    assert!(chat.set_detached(1, true));
    chat.draw(&vui, &mut raster, 0, 0.1);
    let main_input = chat.input_rect(&vui, &raster);
    let main_hit = [(main_input[0] + 8) as f32, (main_input[1] - 10) as f32];
    assert!(chat.contains(main_hit));
    let pane = chat.pane_mut(1).unwrap();
    pane.resize(crate::chat::ChatSize::from_dimensions(&opts, screen_width, resized_pane), measure);
    pane.draw(&vui, &mut raster, 0, 0.1);
    let pane_input = pane.input_rect(&vui, &raster);
    let pane_hit = [(pane_input[0] + 8) as f32, (pane_input[1] - 10) as f32];
    assert!(pane.contains(pane_hit));
    pointer.wnd_chat = Some(chat);
    for (tab, local) in [(0, main_hit), (1, pane_hit)] {
        let frame = hudlayout::frame_point(Play::chat_piece(tab), local, beyond);
        let window = px(frame);
        let at = (window[0] as f64, window[1] as f64);
        let back = Play::chat_pane_point(at, size, tab);
        assert!((back[0] - local[0]).abs() < 0.01 && (back[1] - local[1]).abs() < 0.01);
        assert!(pointer.chat_wheel(at, size, 1.0), "pane {tab} takes wheel after its transform");
        assert!(pointer.chat_press(at, size, true), "pane {tab} takes pointer after its transform");
        assert!(pointer.chat_dragging(), "pane {tab} hit a drawn row");
        let _ = pointer.chat_release();
    }
    pointer.keyboard_chat_key("");
    assert!(pointer.inline_editing(), "PC keyboard uses inline chat after moves");
    let frame = hudlayout::frame_point(Piece::Chat, [(main_input[0] + 4) as f32, (main_input[1] + 4) as f32], beyond);
    let window = px(frame);
    let local = Play::chat_point((window[0] as f64, window[1] as f64), size);
    assert!((local[0] - (main_input[0] + 4) as f32).abs() < 0.01 && (local[1] - (main_input[1] + 4) as f32).abs() < 0.01, "inline row follows the moved Main pane");
    // Dock through the pane's actual control, then detach through Main's
    // actual control. A first detach freezes its inherited dimensions.
    pointer.mode = 0;
    let control = |chat: &crate::chat::WndChat| {
        (0..448).flat_map(|y| (0..640).map(move |x| [x as f32, y as f32]))
            .find(|&p| chat.control_at([p[0] + 2.0, p[1] + 2.0])).map(|p| [p[0] + 2.0, p[1] + 2.0]).expect("drawn chat control")
    };
    let chat = pointer.wnd_chat.as_mut().unwrap();
    let pane = chat.pane_mut(1).unwrap();
    pane.draw_pane_control(&vui, &mut raster, true);
    let at = px(hudlayout::frame_point(Piece::Chat1, control(pane), beyond));
    assert!(pointer.chat_press((at[0] as f64, at[1] as f64), size, true));
    assert!(pointer.wnd_chat.as_ref().unwrap().pane(1).is_none());
    assert!(!crate::settings::client().chat_detached[0]);
    let mut opts = crate::settings::client();
    opts.chat_pane_sizes[0] = None;
    crate::settings::set_client(opts);
    let chat = pointer.wnd_chat.as_mut().unwrap();
    assert!(chat.show_tab(1));
    chat.draw(&vui, &mut raster, 0, 0.1);
    chat.draw_pane_control(&vui, &mut raster, true);
    let at = px(hudlayout::frame_point(Piece::Chat, control(chat), beyond));
    assert!(pointer.chat_press((at[0] as f64, at[1] as f64), size, true));
    assert!(pointer.wnd_chat.as_ref().unwrap().pane(1).is_some());
    assert!(crate::settings::client().chat_detached[0]);
    assert_eq!(crate::settings::client().chat_pane_sizes[0], Some([resized_main.0, resized_main.1]));
    eprintln!("independent chat moves, width/height grips, pin and profile reload verified; main {resized_main:?}, pane {resized_pane:?}; screen {:?}", beyond.screen());
}

/// The Quest Journal with one quest off the tracker (Heirloom petition 3064:
/// an untracked quest must stay listed, only greyed): a PNG to look at.
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_quest_journal_png() {
    let (mut lib, src, output) = offline_assets();
    crate::settings::testing::reset(false);
    let mut p = fixture_play();
    let names = ["The Orc Pawn", "Gnoll Fangs for the Guard", "A Letter to Freeport"];
    p.quests.titles = names.iter().map(|n| crate::ui::wide(&format!("{n}: speak to the guard"))).collect();
    p.session.quest_progress = names.iter().map(|n| net::session::TrackedQuest { name: (*n).into(), goals: Vec::new(), ability: false }).collect();
    p.quests.untracked.character(p.player.server_id, &p.dump.player.name);
    assert!(!p.quests.untracked.toggle(names[1]));
    p.mode = 22;
    p.quest_open = true;
    let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
    let path = output.join("offline-quest-journal.png");
    crate::viewer::shot_with(&mut lib, &src, None, Some(script), (960, 540), path.to_str().unwrap(), Some(p)).expect("journal capture");
}

/// Support's form as F3 opens it, its AI notice under Submit.
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_support_form_png() {
    let (lib, source, out) = offline_assets();
    let mut p = fixture_play();
    p.session.conn = None;
    p.session.bug_reports = true;
    let mut world = resized_hud_test::World::new(lib, &source, &mut p);
    let size = (1280, 960);
    for (name, reports) in [("support-form", true), ("support-form-other-server", false)] {
        p.mode = 0;
        p.session.bug_reports = true;
        assert!(p.open_bug_report());
        p.session.bug_reports = reports;
        for _ in 0..20 {
            world.frame(&mut p, size);
        }
        // the lists never come here: the form alone, not the wait's window
        p.support.cs.state = 0;
        for _ in 0..20 {
            world.frame(&mut p, size);
        }
        crate::texpack::write_png(&out.join(format!("{name}.png")), size.0, size.1, &world.pixels(&mut p, size)).unwrap();
    }
}

/// Spell merchants under their titles, each title the server's second body (its
/// NPC's at 1.25 of its size, unseen, not selectable); then the same with the
/// titles left plates, as they were drawn before `take_titles`.
#[test]
#[ignore = "manual offline GPU fixture: requires local disc and output directory"]
fn offline_npc_titles_png() {
    let (mut lib, src, output) = offline_assets();
    crate::settings::testing::reset(false);
    crate::settings::set_ui_mode(true).unwrap();
    let row = [
        ("Chemist Falen", "Alchemist Spells 1-20", [4955.0, 17042.0]), ("Chemist Christoph", "Alchemist Spells 24-34", [4957.2, 17042.4]),
        ("Merchant Coridon", "Enchanter Spells 1-20", [4959.6, 17040.0]), ("Keeper Ithia", "SK Spells 24-49", [4962.6, 17037.0]),
        ("Merchant Morian", "Rogue Spells 24-49", [4953.0, 17032.0]),
    ];
    for (name, small) in [("titles-before", false), ("titles-after", true)] {
        let mut p = fixture_play();
        p.session.conn = None;
        p.session.drdp = drdp::Drdp::create_client(drdp::Addr { ip: [127, 0, 0, 1], port: 5000 }, p.session.now());
        let like = p.entities.slots[1].clone().unwrap();
        for (k, (npc, title, at)) in row.iter().enumerate() {
            for (n, (words, scale)) in [(npc, 1.0), (title, 1.25)].into_iter().enumerate() {
                let mut e = like.clone();
                e.id = 0x200 + (2 * k + n) as u32;
                e.pos = [at[0], 57.7, at[1]];
                e.actor_pos = e.pos;
                (e.scale, e.model, e.drawn_model) = (scale, crate::viewer::HUMAN as u32, crate::viewer::HUMAN as u32);
                e.p18 = u8::from(n == 0 || !small);
                let c = e.creature.as_mut().unwrap();
                (c.name, c.p256, c.flags262) = (words.to_string(), 1, n as u8);
                p.entities.slots[1 + 2 * k + n] = Some(e);
            }
        }
        let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
        crate::viewer::shot_with(&mut lib, &src, None, Some(script), (1280, 720), output.join(format!("{name}.png")).to_str().unwrap(), Some(p)).expect("the titles");
    }
}
