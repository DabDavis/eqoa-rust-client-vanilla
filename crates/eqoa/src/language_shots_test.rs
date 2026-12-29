//! The menus in a language, off the real disc and offline, to look at: which
//! labels fit, and that the letters are there. A process has one language, so
//! run it once for each: EQOA_LANG=<code>, with `offline_hud_test`'s variables.
use super::*;

#[test]
#[ignore = "manual real-disc offline GPU, the menus in $EQOA_LANG"]
fn offline_language_png() {
    use crate::pointer::key::{CROSS, DOWN};
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    crate::hudlayout::testing_reset();
    crate::settings::set_ui_mode(true).unwrap();
    let mut p = fixture_play();
    p.session.conn = None;
    let mut world = resized_hud_test::World::new(lib, &source, &mut p);
    let size = (640, 480);
    let code = lang::code();
    let mut shot = |p: &mut Play, name: &str| {
        for _ in 0..12 {
            world.frame(p, size);
        }
        crate::texpack::write_png(&out.join(format!("lang-{code}-{name}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
    };
    let press = |p: &mut Play, keys: &[i32]| {
        for &k in keys {
            p.panel_key(k, true);
            p.panel_key(k, false);
        }
    };
    shot(&mut p, "0-hud");
    // the client's own lines, and the same words from a player
    p.add_chat("Auto-cast is on.".into(), [1.0; 4]);
    p.add_chat("You have no focus target.".into(), [1.0; 4]);
    p.server_line("Bank: Auto-cast is on.".into(), [1.0; 4]);
    p.open_start_menu(true);
    shot(&mut p, "1-start");
    p.start_key(144, true);
    shot(&mut p, "2-chat");
    for (name, keys) in [
        ("3-options", &[][..]),
        ("4-game", &[CROSS][..]),
        ("5-interface", &[DOWN, CROSS]),
        ("6-extended", &[DOWN, DOWN, DOWN, CROSS]),
        ("7-graphics", &[DOWN, DOWN, DOWN, CROSS, CROSS]),
        ("8-controls", &[DOWN, DOWN, DOWN, DOWN, CROSS]),
    ] {
        p.mode = 0;
        shot(&mut p, "tmp");
        p.open_options();
        shot(&mut p, "tmp");
        press(&mut p, keys);
        shot(&mut p, name);
    }
    // the client's own lines are in the tab their English goes to, System's
    p.mode = 0;
    let system = crate::settings::client().chat_tabs[crate::chat::Kind::System.index()] as usize;
    assert!(p.wnd_chat.as_mut().unwrap().show_tab(system));
    shot(&mut p, "9-chat-system");
    let _ = std::fs::remove_file(out.join(format!("lang-{code}-tmp.png")));
}

/// What other players say in every language, and a line typed in one with an
/// input method's text in it, on the chat's own row and in the game's box:
/// letters drawn as they are met (`letters`), in English too.
#[test]
#[ignore = "manual real-disc offline GPU, other languages' letters in chat and an edit box"]
fn offline_letters_png() {
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    crate::hudlayout::testing_reset();
    crate::settings::set_ui_mode(true).unwrap();
    let mut p = fixture_play();
    p.session.conn = None;
    let mut world = resized_hud_test::World::new(lib, &source, &mut p);
    let size = (1280, 960);
    let code = lang::code();
    let mut shot = |p: &mut Play, name: &str, frames: usize| {
        for _ in 0..frames {
            world.frame(p, size);
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        crate::texpack::write_png(&out.join(format!("letters-{code}-{name}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
    };
    shot(&mut p, "0-before", 12);
    for line in [
        "Ania: Za\u{17c}\u{f3}\u{142}\u{107} g\u{119}\u{15b}l\u{105} ja\u{17a}\u{144}, kto idzie na smoka?",
        "Emre: \u{130}yi ak\u{15f}amlar, \u{131}\u{15f}\u{131}k da\u{11f}da m\u{131}?",
        "Ivan: \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{432}\u{441}\u{435}\u{43c}, \u{43a}\u{442}\u{43e} \u{438}\u{434}\u{451}\u{442} \u{43d}\u{430} \u{434}\u{440}\u{430}\u{43a}\u{43e}\u{43d}\u{430}?",
        "Kenji: \u{3053}\u{3093}\u{306b}\u{3061}\u{306f}\u{3001}\u{9a0e}\u{58eb}\u{3092}\u{63a2}\u{3057}\u{3066}\u{3044}\u{307e}\u{3059}\u{3002}",
        "Minsu: \u{c548}\u{b155}\u{d558}\u{c138}\u{c694}, \u{ac19}\u{c774} \u{c0ac}\u{b0e5}\u{d558}\u{c2e4} \u{bd84} \u{acc4}\u{c2e0}\u{ac00}\u{c694}?",
        "Wei: \u{4f60}\u{597d}\u{ff0c}\u{8c01}\u{60f3}\u{4e00}\u{8d77}\u{53bb}\u{6253}\u{9f99}\u{ff1f}\u{6211}\u{4eec}\u{8fd8}\u{7f3a}\u{4e00}\u{4e2a}\u{9a91}\u{58eb}\u{3002}",
    ] {
        p.server_line(line.into(), [1.0; 4]);
    }
    shot(&mut p, "1-said", 80);
    p.keyboard = true;
    p.keyboard_chat_key("");
    let line = "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{d55c}\u{ad6d} ";
    for k in crate::editbox::typed_keys(line) {
        p.edit_key(k, true);
    }
    crate::ime::compose("\u{306b}\u{307b}\u{3093}\u{3054}", Some((0, 9)));
    shot(&mut p, "2-typed", 80);
    assert_eq!(String::from_utf16_lossy(&p.edit.text), line, "what is being put together is not in the line");
    p.mode = 0;
    p.chat_key("", true);
    for k in crate::editbox::typed_keys(line) {
        p.edit_key(k, true);
    }
    shot(&mut p, "3-box", 40);
    crate::ime::compose("", None);
}

/// The rest of the windows, what a server would send filled in by hand:
/// Extended's every page (each row chosen in turn, for its note), then the
/// character's, the group's and the mail's.
#[test]
#[ignore = "manual real-disc offline GPU, the windows in $EQOA_LANG"]
fn offline_language_windows_png() {
    use crate::pointer::key::{CROSS, DOWN, RIGHT, SQUARE, TRIANGLE};
    let (lib, source, out) = offline_assets();
    let icons = bag_view_test::icons();
    crate::settings::testing::reset(false);
    crate::hudlayout::testing_reset();
    crate::settings::set_ui_mode(true).unwrap();
    let mut p = fixture_play();
    p.session.conn = None;
    p.dump.player.class = 0;
    bag_view_test::stock(&mut p, &icons);
    for i in 0..3 {
        let (name, _, icon, ..) = FIXTURE_SPELLS[i];
        p.session.buffs.push(net::buffs::Line { whose: net::buffs::ON_PLAYER, removable: true, id: 1 + i as u32, icon: icon as u32, left_ms: net::buffs::NO_END, name: name.into(), stacks: 0 });
    }
    p.quests.titles = ["The Orc Pawn", "Gnoll Fangs"].iter().map(|n| crate::ui::wide(n)).collect();
    p.session.quest_progress = ["The Orc Pawn", "Gnoll Fangs"].iter().map(|n| net::session::TrackedQuest { name: (*n).into(), goals: vec![net::session::QuestGoal { text: "Qeynos Guard".into(), have: 1, need: 3 }], ability: false }).collect();
    let mut world = resized_hud_test::World::new(lib, &source, &mut p);
    let size = (640, 480);
    let code = lang::code();
    let mut run = |p: &mut Play, frames: usize, name: Option<&str>| {
        for _ in 0..frames {
            world.frame(p, size);
        }
        if let Some(name) = name {
            crate::texpack::write_png(&out.join(format!("lang-{code}-{name}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
        }
    };
    let press = |p: &mut Play, k: i32| {
        p.window_key(k, true);
        p.window_key(k, false);
    };
    run(&mut p, 12, None);

    for (n, (name, rows, path)) in crate::options::testing_pages().into_iter().enumerate() {
        p.mode = 0;
        run(&mut p, 2, None);
        p.open_options();
        run(&mut p, 2, None);
        for k in [DOWN, DOWN, DOWN, CROSS] {
            press(&mut p, k);
        }
        for down in &path {
            for _ in 0..*down {
                press(&mut p, DOWN);
            }
            press(&mut p, CROSS);
        }
        let name: String = name.chars().filter(|c| c.is_alphanumeric()).collect();
        run(&mut p, 12, Some(&format!("x{n:02}-{name}")));
        for _ in 1..rows {
            press(&mut p, DOWN);
            run(&mut p, 1, None);
        }
    }
    // the Options menu's other pages
    for (name, down, rows) in [("y1-sound", 2, 11), ("y2-controls", 4, 110), ("y3-macros", 5, 4)] {
        p.mode = 0;
        run(&mut p, 2, None);
        p.open_options();
        run(&mut p, 2, None);
        for _ in 0..down {
            press(&mut p, DOWN);
        }
        press(&mut p, CROSS);
        run(&mut p, 12, None);
        for _ in 0..rows {
            press(&mut p, DOWN);
            run(&mut p, 1, None);
        }
        run(&mut p, 12, Some(name));
    }
    // the start menu's windows by their entries' messages
    for (name, msg, keys) in [
        ("z01-book", 0x0801_0000, &[CROSS][..]),
        ("z02-friends", 0x0B05_0000, &[]),
        ("z03-ignore", 0x0B05_3000, &[]),
        ("z04-mastery", 0x0208_0000, &[]),
        ("z05-factions", 0xAA00_0001, &[]),
        ("z06-quests", 0x0B0A_0000, &[SQUARE]),
        ("z07-compose", 0x0B0B_0000, &[]),
        ("z08-inbox", 0x0B0B_0002, &[]),
        ("z09-tell", 0x0B0D_0000, &[]),
        ("z10-support", 0x0B0B_1000, &[]),
        ("z11-answers", 0x0B0B_1001, &[]),
        ("z12-quit", 0x0A01_0000, &[]),
        ("z13-add-friend", 0x0B04_0000, &[]),
        ("z14-who", 0x0B03_0004, &[]),
    ] {
        p.mode = 0;
        run(&mut p, 3, None);
        p.start_actions(vec![(msg, 0)]);
        run(&mut p, 12, Some(name));
        for &k in keys {
            press(&mut p, k);
            run(&mut p, 12, Some(&format!("{name}-b")));
        }
        press(&mut p, TRIANGLE);
        run(&mut p, 3, None);
    }
    // every menu of the start menu, then the pack and an item's menu
    p.mode = 0;
    run(&mut p, 3, None);
    p.open_start_menu(true);
    run(&mut p, 3, None);
    let entries: Vec<u32> = {
        let s = p.start.as_ref().unwrap();
        s.menus.list[s.menu.main.menu].entries.iter().map(|e| e.msg).collect()
    };
    for (n, msg) in entries.iter().enumerate() {
        p.mode = 0;
        run(&mut p, 2, None);
        p.open_start_menu(true);
        run(&mut p, 2, None);
        for _ in 0..n {
            press(&mut p, DOWN);
            run(&mut p, 1, None);
        }
        press(&mut p, CROSS);
        run(&mut p, 12, Some(&format!("w{n}-menu")));
        if *msg == 0x0200_0000 {
            press(&mut p, CROSS);
            run(&mut p, 12, Some("w8-item"));
            press(&mut p, RIGHT);
            for k in 0..12 {
                press(&mut p, DOWN);
                run(&mut p, 2, (k == 4).then_some("w9-item"));
            }
        }
    }
    p.mode = 0;
    run(&mut p, 3, None);
    p.open_quick_chat();
    run(&mut p, 12, Some("v1-quickchat"));
    p.quick.testing_macro(Some("/assist\n/cast a1\n/autocast on"), false);
    run(&mut p, 12, Some("v2-macro"));
    p.quick.testing_macro(None, false);
    run(&mut p, 12, Some("v3-kind"));
    p.mode = 0;
    // the chat lines the commands answer with, and the windows they open
    for line in ["/dps", "/stats", "/tab", "/tabname", "/tab 1", "/tabname 1 Foes", "/autocast", "/autocast on", "/ac list", "/at", "/at on", "/alarm", "/alarm 5", "/alarm 5m tea", "/alarm off", "/track", "/track x", "/focus", "/macrogem", "/macrogem 1", "/macro", "/cast", "/cast a1", "/inspect", "/time", "/hud", "/camplevel", "/freecam", "/nosuch"] {
        p.chat_line(line);
        run(&mut p, 2, None);
    }
    run(&mut p, 12, Some("u1-hud-unlocked"));
    p.chat_line("/hud lock");
    p.session.merc_menu = true;
    p.open_native_mercenary();
    run(&mut p, 12, Some("u2-mercenary"));
    p.mode = 0;
    p.map.show();
    for _ in 0..8 {
        run(&mut p, 12, None);
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    run(&mut p, 2, Some("u3-map"));
    p.map.close();
    p.guild.in_guild = true;
    p.guild.name = "Bank".into();
    for (i, online) in [(1, true), (2, false)] {
        p.guild.members.insert(i, crate::guild::Member { id: i, name: format!("Ann{i}"), class: 1, race: 1, level: 20 + i, rank: i, online });
    }
    p.start_actions(vec![(0x0B05_1008, 0)]);
    run(&mut p, 12, Some("u4-guild-leave"));
    p.mode = 0;
    p.open_guild(21);
    run(&mut p, 12, Some("u5-guild"));
    // the guild list: the guilds, then (□'s first choice) who asks to join
    p.mode = 0;
    {
        use crate::guildfinder::{Head, tests};
        let head = Head { standing: 3, own: "Bank".into(), message: "Come".into(), closed: false };
        p.guild_list_data(&tests::part(1 | 2 | 4, &head, &[tests::guild(1, "Bank", true), tests::guild(2, "Old Guard", false)], &[tests::applicant(7, "Ann")]));
    }
    run(&mut p, 12, Some("u6-guilds"));
    p.guild_list_key(SQUARE, true);
    p.guild_list_key(SQUARE, false);
    run(&mut p, 12, Some("u7-guilds-menu"));
    p.guild_list_key(CROSS, true);
    p.guild_list_key(CROSS, false);
    run(&mut p, 12, Some("u8-applicants"));
}

/// The server's text in its windows: an NPC's words, its answers, the
/// journal and the spell book. The lines are a file's ($EQOA_LANG_SAMPLE,
/// "say|ask|pick|quest|spell<TAB>text", "%p" the player), $EQOA_LANG_PACK
/// their translations.
#[test]
#[ignore = "manual real-disc offline GPU, the server's text in $EQOA_LANG"]
fn offline_language_game_png() {
    let sample = std::fs::read_to_string(std::env::var("EQOA_LANG_SAMPLE").expect("EQOA_LANG_SAMPLE")).unwrap();
    let (lib, source, out) = offline_assets();
    crate::settings::testing::reset(false);
    crate::hudlayout::testing_reset();
    crate::settings::set_ui_mode(true).unwrap();
    let mut p = fixture_play();
    p.session.conn = None;
    p.dump.player.name = "Ann".into();
    let name = "Ann";
    let of = |kind: &str| -> Vec<String> { sample.lines().filter_map(|l| l.split_once('\t')).filter(|l| l.0 == kind).map(|l| l.1.replace("%p", name)).collect() };
    let wide = |s: &String| crate::ui::wide(s);
    p.quests.titles = of("quest").iter().map(wide).collect();
    for (a, s) in p.abilities.values_mut().zip(of("spell")) {
        let (name, desc) = s.split_once('\t').unwrap_or((&s, ""));
        (a.name, a.desc) = (name.into(), desc.into());
    }
    let mut world = resized_hud_test::World::new(lib, &source, &mut p);
    let size = (640, 480);
    let code = lang::code();
    let mut shot = |p: &mut Play, name: &str| {
        for _ in 0..12 {
            world.frame(p, size);
        }
        crate::texpack::write_png(&out.join(format!("game-{code}-{name}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
    };
    shot(&mut p, "0-hud");
    for (n, s) in of("say").iter().enumerate() {
        p.show_dialog(&wide(s));
        shot(&mut p, &format!("1-say{n}"));
        p.close_dialog();
        p.mode = 0;
    }
    p.show_dialog_box(crate::dialog::DialogBox { id: 1, text: wide(&of("ask").join("\n")), options: of("pick").iter().map(wide).collect() });
    shot(&mut p, "2-ask");
    p.mode = 0;
    shot(&mut p, "tmp");
    p.mode = 22;
    p.quest_open = true;
    shot(&mut p, "3-journal");
    p.mode = 0;
    shot(&mut p, "tmp");
    p.start_actions(vec![(0x0801_0000, 0)]);
    shot(&mut p, "4-book");
    p.window_key(crate::pointer::key::CROSS, true);
    p.window_key(crate::pointer::key::CROSS, false);
    shot(&mut p, "5-spell");
    let _ = std::fs::remove_file(out.join(format!("game-{code}-tmp.png")));
}

/// What a language costs at the start and as it plays, printed: its pack read
/// (time and memory), its letters all drawn at once as they were before
/// `letters` had the menus' alone, a layer made, and the longest a frame waits
/// for letters while menus are opened and text never seen is drawn.
/// $EQOA_LANG and $EQOA_LANG_PACK, a folder; $EQOA_LANG_ALL, a file with every
/// letter of the pack.
#[test]
#[ignore = "manual measurement of $EQOA_LANG, the real disc's fonts"]
fn offline_language_start() {
    let code = std::env::var("EQOA_LANG").unwrap();
    let memory = || {
        // the process's own, in KB
        let id = std::process::id();
        let ps = format!("$p = Get-Process -Id {id}; \"$($p.PrivateMemorySize64) $($p.WorkingSet64)\"");
        let o = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ps]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).split_whitespace().map(|n| n.parse::<f64>().unwrap() / 1048576.0).collect::<Vec<_>>()
    };
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
    let before = memory();
    let mut pack = None;
    if code != "en" {
        let t = std::time::Instant::now();
        let b = std::fs::read(std::path::Path::new(&std::env::var("EQOA_LANG_PACK").unwrap()).join(format!("{code}.eqlang"))).unwrap();
        pack = Some(lang::file::read(&b).map_err(|e| e.to_string()).unwrap().1);
        println!("{code}: pack read in {:.1} ms", ms(t));
    }
    let after = memory();
    println!("{code}: memory {:.1} MB private, {:.1} MB resident; the pack {:.1} and {:.1}", after[0], after[1], after[0] - before[0], after[1] - before[1]);
    drop(pack);
    crate::language::start();
    let mut disc = crate::disc(None).unwrap();
    let mut font = |f: &str| {
        let c = esf::Container::open(disc.read(f).unwrap()).unwrap();
        (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(&c, i)).unwrap()
    };
    let f = font("ARIALUI.CSF");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let new = || render::ui::Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
    if let Ok(all) = std::env::var("EQOA_LANG_ALL") {
        let all = std::fs::read_to_string(all).unwrap();
        for round in 0..2 {
            let (mut ui, mut own, t) = (new(), f.clone(), std::time::Instant::now());
            sysfont::fill(&mut own, all.chars(), &code);
            let drawn = ms(t);
            ui.add_font(&device, &queue, &own);
            println!("{code}: before, round {round}: all {} letters {drawn:.1} ms, with the layer {:.1} ms", own.glyphs.len() - f.glyphs.len(), ms(t));
        }
    }
    let mut ui = new();
    let t = std::time::Instant::now();
    let at = crate::language::add_font(&mut ui, &device, &queue, &f);
    println!("{code}: now: the layer {:.1} ms", ms(t));
    // a frame drawn: how long it took, and how many letters were not there
    let mut frame = |ui: &mut render::ui::Ui, text: &[String]| {
        let text: Vec<_> = text.iter().map(|s| crate::ui::wide(s)).collect();
        let t = std::time::Instant::now();
        crate::letters::pump(ui, at, &device, &queue);
        ui.begin((640, 480));
        for (y, s) in text.iter().enumerate() {
            ui.text(at, 0, y as i32 * 20, [1.0; 4], s);
        }
        let e = ms(t);
        let all: usize = text.iter().map(|s| lang::tr(s).map_or(s.len(), |t| t.len())).sum();
        let clear = all - ui.quads.len();
        std::thread::sleep(std::time::Duration::from_millis(16));
        (e, clear)
    };
    // the menus' letters, nothing drawn: how long until they are there
    let (t, mut most, mut n) = (std::time::Instant::now(), 0.0f64, 0);
    while !crate::letters::testing_ready(&ui) {
        most = most.max(frame(&mut ui, &[]).0);
        n += 1;
    }
    println!("{code}: the menus' letters are there after {:.0} ms ({n} frames), the longest frame {most:.2} ms", ms(t));
    // the client's own strings, a screen of new ones a frame
    let own: Vec<String> = crate::options::testing_pages().iter().map(|p| p.0.to_string()).chain((1..2000).map(|n| crate::livewords::text(n).unwrap_or("").to_string())).filter(|s| !s.is_empty()).collect();
    let (mut most, mut clear) = (0.0f64, 0);
    for s in own.chunks(20) {
        let (e, c) = frame(&mut ui, s);
        (most, clear) = (most.max(e), clear + c);
    }
    println!("{code}: {} of the client's strings, the longest frame {most:.2} ms, letters not there at the first drawing: {clear}", own.len());
    // the server's: lines never met, a screen of four held for 30 frames
    if let Ok(sample) = std::env::var("EQOA_LANG_SAMPLE") {
        let lines: Vec<String> = std::fs::read_to_string(sample).unwrap().lines().filter_map(|l| l.split_once('\t')).map(|l| l.1.replace("%p", "Ann")).collect();
        lang::player("Ann");
        let (mut most, mut waits) = (0.0f64, Vec::new());
        for s in lines.chunks(4) {
            let mut n = 0;
            for k in 0..30 {
                let (e, c) = frame(&mut ui, s);
                most = most.max(e);
                if c > 0 {
                    n = k + 1;
                }
            }
            waits.push(n);
        }
        println!("{code}: {} lines of the server's, the longest frame {most:.2} ms, frames until whole {waits:?}", lines.len());
    }
    let last = memory();
    println!("{code}: at the end {:.1} MB private, {:.1} MB resident", last[0], last[1]);
}

/// What the server names where the player sees it: creatures' plates over
/// their heads and the target's box, then the pack with an item's words, an
/// NPC's words and the spell book. The names are a file's ($EQOA_LANG_SAMPLE:
/// "npc|item|say|spell<TAB>text", an item's words after another tab). Plates
/// go to `plates/`, the rest to `items/`, in the output folder.
#[test]
#[ignore = "manual real-disc offline GPU, the server's names in $EQOA_LANG"]
fn offline_language_names_png() {
    use crate::pointer::key::{CROSS, DOWN, RIGHT};
    let sample = std::fs::read_to_string(std::env::var("EQOA_LANG_SAMPLE").expect("EQOA_LANG_SAMPLE")).unwrap();
    let of = |kind: &str| -> Vec<String> { sample.lines().filter_map(|l| l.split_once('\t')).filter(|l| l.0 == kind).map(|l| l.1.to_string()).collect() };
    let (mut lib, source, out) = offline_assets();
    let icons = bag_view_test::icons();
    crate::settings::testing::reset(false);
    crate::hudlayout::testing_reset();
    crate::settings::set_ui_mode(true).unwrap();
    crate::letters::sync_now();
    crate::language::start();
    let code = lang::code();
    for d in ["plates", "items"] {
        std::fs::create_dir_all(out.join(d)).unwrap();
    }
    let npcs = of("npc");
    // the world: the creatures in two rows before the player, and a player
    // called as one of them is
    for (n, size) in [(0, (1280, 720)), (1, (640, 480))] {
        let mut p = fixture_play();
        p.session.conn = None;
        p.session.drdp = drdp::Drdp::create_client(drdp::Addr { ip: [127, 0, 0, 1], port: 5000 }, p.session.now());
        let like = p.entities.slots[1].clone().unwrap();
        for (k, name) in npcs.iter().chain(["Raider".to_string()].iter()).enumerate() {
            let mut e = like.clone();
            e.id = 0x200 + k as u32;
            e.pos = [4954.5 + (k % 4) as f32 * 2.6, 57.7, 17042.0 - (k / 4) as f32 * 4.0];
            e.actor_pos = e.pos;
            (e.scale, e.model, e.drawn_model) = (1.0, crate::viewer::HUMAN as u32, crate::viewer::HUMAN as u32);
            let c = e.creature.as_mut().unwrap();
            (c.name, c.p256) = (name.clone(), if name == "Raider" { 2 } else { 1 });
            p.entities.slots[1 + k] = Some(e);
        }
        p.target = 0x200 + n as u32;
        p.target_info = Some(2);
        p.server_line(format!("{} hits you for 12.", npcs[0]), [1.0; 4]);
        p.server_line(format!("Raider: {} hits hard", npcs[0]), [1.0; 4]);
        p.server_line(of("say")[0].clone(), [1.0; 4]);
        let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
        let path = out.join(format!("plates/{code}-world-{}.png", size.0));
        crate::viewer::shot_with(&mut lib, &source, None, Some(script), size, path.to_str().unwrap(), Some(p)).expect("the world");
    }
    let mut p = fixture_play();
    p.session.conn = None;
    p.dump.player.class = 0;
    bag_view_test::stock(&mut p, &icons);
    let items = of("item");
    for (it, s) in p.dump.inventory.items.iter_mut().zip(items.iter().cycle()) {
        let (name, words) = s.split_once('\t').unwrap_or((s, ""));
        (it.item.name, it.item.desc) = (name.into(), words.into());
    }
    for (a, s) in p.abilities.values_mut().zip(of("spell")) {
        a.name = s;
    }
    let mut world = resized_hud_test::World::new(lib, &source, &mut p);
    let mut shot = |p: &mut Play, name: &str, size: (u32, u32)| {
        for _ in 0..14 {
            world.frame(p, size);
            // (a window opens by the clock)
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        if !name.is_empty() {
            crate::texpack::write_png(&out.join(format!("items/{code}-{name}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
        }
    };
    let press = |p: &mut Play, k: i32| {
        p.window_key(k, true);
        p.window_key(k, false);
    };
    let small = (640, 480);
    shot(&mut p, "0-hud", small);
    for (name, bags) in [("1-pack", false), ("2-bags", true)] {
        let mut o = crate::settings::client();
        o.inventory_bags = bags;
        o.compare_gear = crate::settings::CompareGear::Always;
        crate::settings::set_client(o);
        p.mode = 0;
        shot(&mut p, "", small);
        p.open_start_menu(true);
        shot(&mut p, "", small);
        let n = {
            let s = p.start.as_ref().unwrap();
            s.menus.list[s.menu.main.menu].entries.iter().position(|e| e.msg == 0x0200_0000).unwrap()
        };
        for _ in 0..n {
            press(&mut p, DOWN);
            shot(&mut p, "", small);
        }
        press(&mut p, CROSS);
        shot(&mut p, name, small);
        press(&mut p, RIGHT);
        for k in 0..5 {
            press(&mut p, if bags { RIGHT } else { DOWN });
            shot(&mut p, if k % 2 == 0 { format!("{name}-{k}") } else { String::new() }.as_str(), small);
        }
        press(&mut p, CROSS);
        shot(&mut p, &format!("{name}-menu"), small);
        // Inspect, the menu's second row
        press(&mut p, DOWN);
        shot(&mut p, "", small);
        press(&mut p, CROSS);
        shot(&mut p, &format!("{name}-inspect"), small);
        press(&mut p, CROSS);
        shot(&mut p, &format!("{name}-words"), small);
        p.set_mode_zero();
    }
    for (n, s) in of("say").iter().enumerate() {
        p.mode = 0;
        p.show_dialog(&crate::ui::wide(s));
        shot(&mut p, &format!("3-say{n}"), small);
        p.close_dialog();
    }
    p.mode = 0;
    shot(&mut p, "", small);
    p.start_actions(vec![(0x0801_0000, 0)]);
    shot(&mut p, "4-book", small);
    press(&mut p, CROSS);
    shot(&mut p, "5-spell", small);
}

/// The windows a server opens: the bank, a merchant, a corpse, a trade, the
/// auctions, the trainer, crafting, a duel, fishing, a raid with its rolls and
/// ready check, prompts and an NPC's boxes, and lines of the server's with
/// values in them. What a server would send is filled in by hand.
#[test]
#[ignore = "manual real-disc offline GPU, the windows a server opens in $EQOA_LANG"]
fn offline_language_server_windows_png() {
    use crate::pointer::key::{CROSS, DOWN, SQUARE};
    let (lib, source, out) = offline_assets();
    let icons = bag_view_test::icons();
    crate::settings::testing::reset(false);
    crate::hudlayout::testing_reset();
    crate::settings::set_ui_mode(true).unwrap();
    let mut p = fixture_play();
    p.session.conn = None;
    p.dump.player.class = 0;
    (p.dump.player.p34, p.dump.player.p38, p.dump.player.p40) = (1234, 5678, 12);
    bag_view_test::stock(&mut p, &icons);
    p.dump.bank.items = p.dump.inventory.clone();
    let mut world = resized_hud_test::World::new(lib, &source, &mut p);
    let size = (640, 480);
    let code = lang::code();
    let mut run = |p: &mut Play, name: &str| {
        for _ in 0..12 {
            world.frame(p, size);
        }
        crate::texpack::write_png(&out.join(format!("lang-{code}-{name}.png")), size.0, size.1, &world.pixels(p, size)).unwrap();
    };
    let press = |p: &mut Play, k: i32| {
        p.window_key(k, true);
        p.window_key(k, false);
    };
    run(&mut p, "s00-hud");
    // the bank: its menu, then each of its pages
    for (n, down) in (0..4).enumerate() {
        p.mode = 0;
        p.bank_opcode(0x124D, &[]);
        run(&mut p, &format!("s01-bank{n}"));
        for _ in 0..down {
            press(&mut p, DOWN);
        }
        press(&mut p, CROSS);
        run(&mut p, &format!("s01-bank{n}-b"));
        press(&mut p, CROSS);
        run(&mut p, &format!("s01-bank{n}-c"));
        p.bank_close();
        p.mode = 0;
        run(&mut p, "tmp");
    }
    // a merchant, his wares and what the player sells him
    p.npcw_opcode(0x00B7, &[0; 16]);
    p.npcw.shop = crate::merchant::Shop { id: Some(7), sell_rate: 100, buy_rate: 50, wares: p.dump.inventory.clone(), greeting: crate::ui::wide("Welcome, %p."), pending: false };
    run(&mut p, "s02-merchant");
    for (n, k) in [CROSS, CROSS, DOWN, SQUARE].into_iter().enumerate() {
        press(&mut p, k);
        run(&mut p, &format!("s02-merchant-{n}"));
    }
    p.npcw_respawn();
    p.mode = 0;
    // a corpse
    p.npcw_opcode(0x0018, &[0; 4]);
    p.npcw.corpse = Some(p.dump.inventory.clone());
    run(&mut p, "s03-loot");
    p.master_loot(Some(net::raid::MasterLoot { seconds: 60, members: vec![(1, "Ann".into()), (2, "Bank".into())] }));
    press(&mut p, CROSS);
    run(&mut p, "s03-loot-master");
    p.npcw_opcode(0x0016, &[]);
    p.mode = 0;
    // a trade: asked, then on
    p.npcw_opcode(0x0057, &[1, 0, 0, 0, 0, 2, 0, 0]);
    run(&mut p, "s04-trade-ask");
    p.npcw_opcode(0x0056, &[2, 1, 0, 0, 0]);
    run(&mut p, "s04-trade");
    press(&mut p, CROSS);
    run(&mut p, "s04-trade-b");
    p.npcw_opcode(0x0056, &[1, 1, 0, 0, 0]);
    p.mode = 0;
    // the auctions: the search, my sales, my bids
    for (n, msg) in [0xA801_0000, 0xA802_0000, 0xA803_0000].into_iter().enumerate() {
        p.open_auction_search(msg);
        run(&mut p, &format!("s05-auction{n}"));
        press(&mut p, CROSS);
        run(&mut p, &format!("s05-auction{n}-b"));
        p.mode = 0;
        run(&mut p, "tmp");
    }
    p.start_actions(vec![(0x0302_0000, 0)]);
    run(&mut p, "s06-trainer");
    for (n, msg) in [0xA701_0000, 0xA702_0000].into_iter().enumerate() {
        p.mode = 0;
        p.start_actions(vec![(msg, 1)]);
        run(&mut p, &format!("s07-craft{n}"));
        press(&mut p, CROSS);
        run(&mut p, &format!("s07-craft{n}-b"));
    }
    p.mode = 0;
    // a duel: asked, the wager
    let mut ask = vec![2, 9, 0, 0, 0, 1, 1, 30];
    ask.extend([3, 0, 0, 0]);
    ask.extend(b"Ann");
    ask.extend([0; 16]);
    p.duel_opcode(crate::duel::OP_FEATURES, &u32::MAX.to_le_bytes(), None);
    p.duel_opcode(crate::duel::OP_IN, &ask, None);
    run(&mut p, "s08-duel-ask");
    p.set_mode_zero();
    p.duel_opcode(crate::duel::OP_IN, &[13, 9, 0, 0, 0], None);
    run(&mut p, "s08-duel-wager");
    p.duel.wnd.close();
    p.set_mode_zero();
    p.fishing_opcode(crate::fishing::OP_IN, &[1]);
    run(&mut p, "s09-fishing");
    press(&mut p, CROSS);
    run(&mut p, "s09-fishing-b");
    for (n, sub) in [6, 8, 9, 10].into_iter().enumerate() {
        p.fishing_opcode(crate::fishing::OP_IN, &[sub]);
        run(&mut p, &format!("s09-fishing-c{n}"));
    }
    p.fishing_opcode(crate::fishing::OP_IN, &[2]);
    p.mode = 0;
    // a raid, a roll in it and a ready check
    p.group.in_group = true;
    p.group.raid = (1..9u32).map(|id| net::session::RaidMember { id, name: format!("Ann{id}"), ..Default::default() }).collect();
    p.raid_state(net::raid::State { leader: 1, helper: 2, assist: 3, rule: 1, flags: 2 });
    p.fake_roll(1);
    p.ready_check(net::readycheck::Check { id: 1, seconds: 30, asker: "Ann".into() });
    run(&mut p, "s10-raid");
    p.raid_roll(net::raid::Roll { id: 1, seconds: 0, may_need: true, item: None });
    p.ready_check(net::readycheck::Check { id: 1, seconds: 0, asker: String::new() });
    p.group.in_group = false;
    p.group.raid.clear();
    p.raid_state(Default::default());
    // prompts, an NPC's words and its box
    p.show_invite("Bank");
    run(&mut p, "s11-invite");
    for kind in 0..2 {
        p.mode = 0;
        p.summon_prompt("Bank", kind);
        run(&mut p, &format!("s11-summon{kind}"));
    }
    p.mode = 0;
    p.dialog_box(1, &crate::ui::wide("Bank has invited you to a group. Go?"), &["Yes", "No", "Bank"].map(crate::ui::wide));
    run(&mut p, "s12-box");
    p.mode = 0;
    // the server's lines
    for line in ["A gnoll hits you for 5 damage.", "You hit a gnoll for 12 damage.", "You have looted Rusty Sword.", "Bob: You have looted Rusty Sword."] {
        p.server_line(line.into(), [1.0; 4]);
    }
    p.start_key(144, true);
    run(&mut p, "s13-lines");
    let _ = std::fs::remove_file(out.join(format!("lang-{code}-tmp.png")));
}
