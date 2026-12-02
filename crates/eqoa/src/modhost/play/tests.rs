    /// The host finds its observer in a `Play`'s list by upcasting it to `Any`, whichever place it has in the list
    /// and with other observers beside it. Controls: a list without it finds none (so the cast is a real question),
    /// and the cast of the `Box` instead of what it holds answers for the `Box`, never for the observer: the form
    /// that is easy to get wrong.
    #[test]
    #[cfg(desktop)]
    fn the_host_finds_its_observer_by_upcasting_in_either_order_and_not_by_the_box() {
        use std::any::{Any, TypeId};
        struct Recorder;
        impl crate::hooks::Observer for Recorder {}
        let recorder = || -> Box<dyn crate::hooks::Observer> { Box::new(Recorder) };
        for list in [vec![recorder(), observer()], vec![observer(), recorder()], vec![observer()]] {
            assert!(super::find_host_observer(&list).is_some(), "the host's observer is found, a recorder beside it or not");
        }
        assert!(super::find_host_observer(&[recorder(), recorder()]).is_none(), "control: a list without it finds none");
        assert!(super::find_host_observer(&[]).is_none(), "control: an empty list finds none");
        // the one it finds is the one in the list, not a new one
        let list = vec![recorder(), observer()];
        let found = super::find_host_observer(&list).unwrap() as *const super::HostObserver as *const ();
        assert_eq!(found, &*list[1] as *const dyn crate::hooks::Observer as *const (), "it is the listed observer itself");
        // control: asking the `Box` (`o.type_id()` on `&Box<dyn Observer>` is the Box's) says it is not a HostObserver
        assert_ne!((&list[1] as &dyn Any).type_id(), TypeId::of::<super::HostObserver>());
        assert_eq!((&*list[1] as &dyn Any).type_id(), TypeId::of::<super::HostObserver>());
    }

    use super::*;
    /// A play made takes what its observers hold, not what the last play left held: a part held for a
    /// play that is gone is shown again in the next. Control: the line in `Play::new` removed fails this.
    #[test]
    #[cfg(desktop)]
    fn a_new_play_does_not_inherit_the_parts_held_before_it() {
        use crate::hideui::{Part, Parts, hold, shows};
        use crate::modhost::ui::hud_claims::{HudClaimsRegistry, publish_claims};
        publish_claims(&HudClaimsRegistry::new());
        hold(Parts::NONE.with(Part::Chat).with(Part::Pet));
        assert!(!shows(Part::Chat), "the control: held before the play is made");
        let _p = play();
        assert!(shows(Part::Chat) && shows(Part::Pet), "the new play starts with what its observers hold");
    }
    /// The host's observer answers each frame with the parts a mod holds, and the Stat Window is given
    /// back by the "Use the game's windows" switch. Control: with nothing held it holds nothing.
    #[test]
    #[cfg(desktop)]
    fn the_hosts_observer_holds_what_is_published() {
        use crate::hideui::Part;
        use crate::hooks::Observer;
        use crate::modhost::ui::hud_claims::{HudClaimsRegistry, publish_claims};
        let p = play();
        let host = HostObserver::default();
        publish_claims(&HudClaimsRegistry::new());
        assert_eq!(host.held(&p), crate::hideui::Parts::NONE, "the control: nothing held");
        let mut reg = HudClaimsRegistry::new();
        let token = crate::modhost::ui::claims::InstanceToken::next().unwrap();
        reg.disable("chat_window", token, "test");
        reg.disable("hotbar_draw_compact", token, "test");
        publish_claims(&reg);
        let held = host.held(&p);
        assert!(held.has(Part::Chat) && held.has(Part::AbilityBar) && !held.has(Part::Pet), "{held:?}");
        publish_claims(&HudClaimsRegistry::new());
    }
    /// Hide UI (`hideui`): a click on the compass opens the map only while
    /// the HUD is shown; hidden, no HUD button is there and the click is the
    /// world's. The control: shown, the same click opens the map.
    #[test]
    fn a_hidden_hud_does_not_open_the_map_from_the_compass() {
        let mut p = super::super::commands::play();
        p.hud = Some((
            crate::ui::Vui::new(Default::default(), Default::default(), Vec::new()),
            crate::ui::UiAssets::default(),
            crate::hud::Hud::new(),
        ));
        let compass = crate::mouse::Click::Target(39.0, 54.0);
        crate::hideui::toggle();
        assert!(crate::hideui::hidden());
        assert!(!p.point(compass, (640, 448), false), "hidden: the world's click");
        assert!(!p.map.open);
        crate::hideui::toggle();
        assert!(p.point(compass, (640, 448), false), "the control: shown, the HUD's");
        assert!(p.map.open, "and the compass opens the map");
    }

    pub(super) fn play() -> Play {
        play_as("test")
    }
    #[cfg(desktop)]
    fn play_as(account: &str) -> Play {
        crate::modhost::api::core::fixture_demand(true);
        struct Nowhere;
        impl net::session::Datagrams for Nowhere {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let mut session = net::session::Session::connect_with(
            Box::new(Nowhere),
            ([127, 0, 0, 1], 5000),
            ([127, 0, 0, 1], 10070),
            account,
            [0; 32],
        )
        .unwrap();
        session.self_id = Some(0x100);
        Play::new(session, net::session::Player::default(), Box::default())
    }
    #[test]
    #[cfg(desktop)]
    fn mod_profiles_world_entry_uses_character_not_account_and_survives_loading() {
        use crate::modhost::profiles::{Character, Document, Store};
        let account = "ACCOUNT_CANARY_NOT_A_CHARACTER";
        let mut p = play_as(account);
        p.player.name = "Ari".into();
        p.dump.player.class = 3;
        // The game has a connected character before HUD/HP/loading are ready.
        let snapshot = p.host_snapshot(None);
        assert!(!snapshot.in_game);
        let identity = Character::new("server.example", snapshot.character.unwrap()).unwrap();
        assert_eq!(identity.name, "ari");
        assert_eq!(identity.class, 3);
        let root =
            std::env::temp_dir().join(format!("eqoa-profile-identity-{}", std::process::id()));
        let store = Store::new(Some(root.clone()));
        // Test reruns may reuse the process id, so a valid existing fixture is fine.
        if store.read("Healer").is_err() {
            store.create("Healer", &Document::empty()).unwrap();
        }
        store.bind(&identity, "Healer", false).unwrap();
        let bytes = std::fs::read_to_string(root.join("addons/profiles/characters.json")).unwrap();
        assert!(!bytes.contains(account));
        assert!(bytes.contains("ari"));
        p.session.self_id = None;
        assert!(p.host_snapshot(None).character.is_none());
        let _ = std::fs::remove_dir_all(root);
    }
    #[test]
    #[cfg(desktop)]
    fn host_health_play_snapshot_and_actual_hud_cache_predicate_follow_publication() {
        use crate::modhost::ui::hud_claims::{publish, published_health_hidden};
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                publish(false);
            }
        }
        let _reset = Reset;
        publish(false);
        let mut p = play();
        let initial_loading = p.loading.wait.take(); // explicit entered-world fixture
        p.hud = Some((
            crate::ui::Vui::new(Default::default(), Default::default(), vec![]),
            Default::default(),
            crate::hud::Hud::new(),
        ));
        let mut bytes = vec![0; 233];
        bytes[28..32].copy_from_slice(&0_i32.to_le_bytes());
        bytes[32..36].copy_from_slice(&100_i32.to_le_bytes());
        assert!(!p.host_snapshot(None).managed().in_game);
        p.host_health_mut().receive(&bytes);
        assert!(
            p.host_snapshot(None).managed().in_game,
            "zero HP remains an in-game death"
        );
        assert!(!health_redraw(&mut p, false, false));
        publish(true);
        assert!(published_health_hidden());
        assert!(health_hidden(&p));
        assert!(
            health_redraw(&mut p, false, false),
            "claim transition must invalidate cached quads without game step"
        );
        assert!(
            !health_redraw(&mut p, false, false),
            "unchanged claim can replay cache"
        );
        p.session.self_id = None;
        assert!(!p.host_snapshot(None).managed().in_game);
        assert!(
            health_redraw(&mut p, false, false),
            "connect gap restores health despite previously published claim"
        );
        p.session.self_id = Some(0x100);
        p.host_health_mut().reset();
        assert!(
            !p.host_snapshot(None).managed().in_game,
            "same id with reset has no fresh receipt"
        );
        p.host_health_mut().receive(&bytes);
        assert!(health_redraw(&mut p, false, false));
        publish(false);
        assert!(health_redraw(&mut p, false, false));
        let mut reg = crate::modhost::ui::hud_claims::HudClaimsRegistry::new();
        let tok = crate::modhost::ui::claims::InstanceToken::next().unwrap();
        reg.disable("compass_face", tok, "test");
        crate::modhost::ui::hud_claims::publish_claims(&reg);
        assert!(
            health_redraw(&mut p, false, false),
            "non-health PublishedVisibility change must invalidate cached HUD quads"
        );
        assert!(
            !health_redraw(&mut p, false, false),
            "unchanged non-health visibility can replay cache"
        );
        publish(false);
        assert!(
            health_redraw(&mut p, false, false),
            "releasing non-health visibility claim invalidates cached HUD quads"
        );
        assert!(health_redraw(&mut p, true, false));
        assert!(health_redraw(&mut p, false, true));
        p.disconnected = Some(0);
        assert!(!p.host_snapshot(None).managed().in_game);
        p.disconnected = None;
        p.quit = true;
        assert!(!p.host_snapshot(None).managed().in_game);
        p.quit = false;
        p.loading.wait = initial_loading;
        assert!(
            !p.host_snapshot(None).managed().in_game,
            "loading must not display health overlay"
        );
    }

    #[test]
    #[cfg(desktop)]
    fn host_play_click_gates_hidden_compass_ability_bar_and_chat_while_keys_and_typing_work() {
        use crate::modhost::ui::claims::InstanceToken;
        use crate::modhost::ui::hud_claims::{HudClaimsRegistry, publish, publish_claims};
        use crate::mouse::Click;
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                publish(false);
            }
        }
        let _reset = Reset;
        publish(false);

        let mut p = play();
        let _ = p.loading.wait.take();
        let make_vui = || {
            let atlas = (0..252)
                .map(|_| vi::ui::UiTexEntry {
                    uv1: [16, 16],
                    ..Default::default()
                })
                .collect();
            crate::ui::Vui::new(Default::default(), Default::default(), atlas)
        };
        let vui = make_vui();
        p.hud = Some((make_vui(), Default::default(), crate::hud::Hud::new()));
        p.hud_menus.build(
            &Default::default(),
            &Default::default(),
            &Default::default(),
            Default::default(),
        );
        p.hud_menus.sel = 0;

        let mut wnd = crate::chat::WndChat::new();
        wnd.mode = 1;
        wnd.text
            .add_text(&crate::ui::wide("hello"), [1.0; 4], 0, |_| 0);
        struct DummyRaster;
        impl vi::ui::Raster for DummyRaster {
            fn blit(
                &mut self,
                _: u32,
                _: u32,
                _: [i32; 2],
                _: [i32; 2],
                _: [i32; 2],
                _: i32,
                _: f32,
            ) {
            }
            fn stretch_blit(
                &mut self,
                _: u32,
                _: u32,
                _: [i32; 2],
                _: [i32; 2],
                _: [i32; 2],
                _: [i32; 2],
                _: i32,
                _: f32,
            ) {
            }
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
            fn string_width(&self, _: &[u16]) -> i32 {
                0
            }
            fn point_size(&self) -> i32 {
                12
            }
            fn viewport(&self) -> [i32; 4] {
                [0, 0, 639, 447]
            }
            fn set_viewport(&mut self, _: [i32; 4]) {}
        }
        impl crate::ui::Layout for DummyRaster {}
        wnd.draw(&vui, &mut DummyRaster, 0, 0.0);
        assert!(wnd.contains([422.0, 420.0]));
        p.wnd_chat = Some(wnd);

        let size = (1280, 720);
        let (side, up) = (render::ui::side(size), render::ui::top(size));
        let compass_win = render::ui::window_from_frame(size, [39.0 - side, 54.0 - up]);
        let menu_at = [430, 25];
        let ability_win = render::ui::window_from_frame(
            size,
            [
                menu_at[0] as f32 + 10.0 + side,
                menu_at[1] as f32 + 10.0 - up,
            ],
        );
        let chat_win = render::ui::window_from_frame(size, [422.0 + side, 420.0 + up]);

        let mut reg = HudClaimsRegistry::new();
        let tok = InstanceToken::next().unwrap();
        for el in [
            "compass_face",
            "compass_back",
            "hotbar_draw_compact",
            "hotbar_draw_expanded",
            "chat_window",
        ] {
            reg.disable(el, tok, "test");
        }
        publish_claims(&reg);

        // Clicks on hidden compass, ability bar, and chat window do nothing
        assert!(
            !p.point(
                Click::Target(compass_win[0] as f64, compass_win[1] as f64),
                size,
                false
            ),
            "click on hidden compass must do nothing"
        );
        assert!(!p.map.open);

        assert!(
            !p.point(
                Click::Target(ability_win[0] as f64, ability_win[1] as f64),
                size,
                false
            ),
            "click on hidden ability bar must do nothing"
        );
        assert_eq!(p.hud_menus.sel, 0);

        assert!(
            !p.point(
                Click::Target(chat_win[0] as f64, chat_win[1] as f64),
                size,
                false
            ),
            "click on hidden chat window must do nothing"
        );
        assert_eq!(p.mode, 0);

        // Keyboard/pad hotbar keys and chat typing still work while hidden
        p.hud_key(crate::hudmenu::Key::Right);
        assert_ne!(
            p.hud_menus.sel, 0,
            "pad/keyboard hotbar keys still work while hidden"
        );
        p.hud_menus.sel = 0;

        p.open_edit(0xB0F0000, 128, -1, false);
        assert_eq!(
            p.mode, 2,
            "chat typing still opens while chat window is hidden"
        );
        p.mode = 0;

        // Unhidden: clicks on compass, ability bar, and chat window work
        publish(false);

        assert!(
            p.point(
                Click::Target(compass_win[0] as f64, compass_win[1] as f64),
                size,
                false
            ),
            "click on unhidden compass opens map"
        );
        assert!(p.map.open);
        p.map.open = false;

        assert!(
            p.point(
                Click::Target(ability_win[0] as f64, ability_win[1] as f64),
                size,
                false
            ),
            "click on unhidden ability bar switches menu"
        );
        assert_ne!(p.hud_menus.sel, 0);
        p.hud_menus.sel = 0;

        assert!(
            p.point(
                Click::Target(chat_win[0] as f64, chat_win[1] as f64),
                size,
                false
            ),
            "click on unhidden chat window opens chat line"
        );
        assert_eq!(p.mode, 2);
    }

    #[test]
    #[cfg(desktop)]
    fn host_addon_manager_open_from_options_exits_mode_34_and_restores_all_hud_elements_and_connect_gap_cache()
     {
        use crate::modhost::ui::claims::InstanceToken;
        use crate::modhost::ui::hud_claims::{HudClaimsRegistry, publish, publish_claims};
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                let _ = crate::modhost::take_open_request();
                publish(false);
            }
        }
        let _reset = Reset;
        let _ = crate::modhost::take_open_request();
        publish(false);

        let mut p = play();
        let _ = p.loading.wait.take();
        p.hud = Some((
            crate::ui::Vui::new(Default::default(), Default::default(), vec![]),
            Default::default(),
            crate::hud::Hud::new(),
        ));
        let mut bytes = vec![0; 233];
        bytes[28..32].copy_from_slice(&100_i32.to_le_bytes());
        bytes[32..36].copy_from_slice(&100_i32.to_le_bytes());
        p.host_health_mut().receive(&bytes);
        assert!(!health_redraw(&mut p, false, false));

        // Simulate opening Start Menu -> Options -> Extended -> the build's page (Play.mode == 34),
        // where ability bars and active effects are suppressed by Play::draw_hud's mode checks.
        p.mode = 34;
        p.apply_camera = false;
        p.sound_ops.clear();
        assert!(!crate::influence::shown(p.mode));
        assert!(!((p.mode == 0 || p.mode == 30 || p.mode == 38) && !p.search.open));

        // Activating "Addon Manager" (option item 1053 -> request_open) must request the overlay
        // AND exit mode 34 on the next HUD redraw check so ability bars and active effects are no longer stuck hidden.
        crate::modhost::request_open();
        assert!(
            health_redraw(&mut p, false, false),
            "opening Addon Manager from mode 34 must invalidate HUD cache and exit VIWndOptions"
        );
        assert_eq!(
            p.mode, 0,
            "Addon Manager activation must exit mode 34 to mode 0"
        );
        assert!(p.apply_camera, "exiting mode 34 must restore camera");
        assert!(
            p.sound_ops
                .iter()
                .any(|op| matches!(op, crate::options::OptionsUp::PreviewEnd)),
            "exiting mode 34 must end options sound preview"
        );
        assert!(crate::influence::shown(p.mode));
        assert!((p.mode == 0 || p.mode == 30 || p.mode == 38) && !p.search.open);
        assert!(crate::modhost::take_open_request());

        // Now verify that when all non-health HUD elements have published claims and Play hits a
        // connect gap / unready frame before Runtime::draw runs, modhud visibility predicates
        // agree with health_redraw and report visible so ui.keep() never caches stale hidden quads.
        let mut reg = HudClaimsRegistry::new();
        let tok = InstanceToken::next().unwrap();
        for el in [
            "health_bar",
            "power_bar",
            "main_exp_bar",
            "secondary_exp_bar",
            "compass_face",
            "compass_back",
            "target_nameplate",
            "group_member_panel",
            "group_compass_marks",
            "pet_panel",
            "chat_window",
            "hotbar_draw_compact",
            "hotbar_draw_expanded",
            "active_effects",
        ] {
            reg.disable(el, tok, "test");
        }
        publish_claims(&reg);
        assert!(health_redraw(&mut p, false, false));

        let hud_state = crate::hud::HudState::default();
        assert!(!crate::hud::modhud::compass_visible(&hud_state));
        assert!(!crate::hud::modhud::group_compass_marks_visible(
            &hud_state
        ));
        assert!(!crate::hud::modhud::target_visible(&hud_state));
        assert!(!crate::hud::modhud::group_visible(&hud_state));
        assert!(!crate::hud::modhud::pet_visible(&hud_state));
        assert!(!crate::hud::modhud::power_bar_visible(&hud_state));
        assert!(!crate::hud::modhud::main_exp_bar_visible(&hud_state));
        assert!(!crate::hud::modhud::secondary_exp_bar_visible(&hud_state));
        assert!(!crate::hud::modhud::exp_bar_visible(&hud_state));
        assert!(!crate::hideui::shows(crate::hideui::Part::Chat));
        assert!(!crate::hud::modhud::ability_bar_visible());
        assert!(!crate::hud::modhud::active_effects_visible());

        // Connect gap occurs while PUBLISHED_VIS still holds claims:
        p.session.self_id = None;
        assert!(
            health_redraw(&mut p, false, false),
            "connect gap must invalidate HUD cache for all elements"
        );
        assert!(crate::hud::modhud::compass_visible(&hud_state));
        assert!(crate::hud::modhud::group_compass_marks_visible(
            &hud_state
        ));
        assert!(crate::hud::modhud::target_visible(&hud_state));
        assert!(crate::hud::modhud::group_visible(&hud_state));
        assert!(crate::hud::modhud::pet_visible(&hud_state));
        assert!(crate::hud::modhud::power_bar_visible(&hud_state));
        assert!(crate::hud::modhud::main_exp_bar_visible(&hud_state));
        assert!(crate::hud::modhud::secondary_exp_bar_visible(&hud_state));
        assert!(crate::hud::modhud::exp_bar_visible(&hud_state));
        assert!(crate::hideui::shows(crate::hideui::Part::Chat));
        assert!(crate::hud::modhud::ability_bar_visible());
        assert!(crate::hud::modhud::active_effects_visible());

        // Reconnect restores readiness and reapplies active claims:
        p.session.self_id = Some(0x100);
        p.host_health_mut().receive(&bytes);
        assert!(health_redraw(&mut p, false, false));
        assert!(!crate::hud::modhud::compass_visible(&hud_state));
        assert!(!crate::hud::modhud::ability_bar_visible());
        assert!(!crate::hud::modhud::active_effects_visible());
        assert!(!crate::hideui::shows(crate::hideui::Part::Chat));
    }

    #[test]
    #[cfg(desktop)]
    fn host_play_steady_frame_does_not_rebuild_atlas() {
        let mut p = play();
        let vui = crate::ui::Vui::new(
            Default::default(),
            Default::default(),
            vec![vi::ui::UiTexEntry::default(); 252],
        );
        p.hud = Some((vui, Default::default(), crate::hud::Hud::new()));

        let lib = esf::Library::new();

        frame_library(&p, &lib, None);
        let count1 = atlas_rebuild_count();

        for _ in 0..10 {
            frame_library(&p, &lib, None);
        }
        let count2 = atlas_rebuild_count();

        assert_eq!(
            count1, count2,
            "steady frames must not rebuild the HUD atlas or clone TEXTURES.TXT"
        );
    }

    #[test]
    #[cfg(desktop)]
    fn host_snapshot_menu_mode_semantics_match_reference() {
        let mut p = play();
        let _ = p.loading.wait.take();
        p.hud = Some((
            crate::ui::Vui::new(Default::default(), Default::default(), vec![]),
            Default::default(),
            crate::hud::Hud::new(),
        ));
        let mut bytes = vec![0; 233];
        bytes[28..32].copy_from_slice(&100_i32.to_le_bytes());
        bytes[32..36].copy_from_slice(&100_i32.to_le_bytes());
        p.host_health_mut().receive(&bytes);
        assert!(p.host_snapshot(None).in_game);

        // 1. Mode 0: Normal gameplay (nothing open)
        p.mode = 0;
        let snap = p.host_snapshot(None);
        assert!(!snap.start_menu);
        assert_eq!(snap.ui_mode, 0); // normal
        assert!(!snap.ui_busy);

        // 1b. Busy states in normal mode (matching play.rs:3950: map, map search, search, typing)
        p.map.open = true;
        assert!(
            p.host_snapshot(None).ui_busy,
            "map.open must report ui_busy == true"
        );
        assert!(
            p.host_snapshot(None).start_menu,
            "the full-screen map must pause mods like a menu"
        );
        p.map.open = false;

        crate::modhost::ui::input::testing_text_capture(true);
        assert!(
            p.host_snapshot(None).ui_busy,
            "mod text capture must report ui_busy == true"
        );
        crate::modhost::ui::input::reset_input_state();

        p.search.open = true;
        assert!(
            p.host_snapshot(None).ui_busy,
            "search.open must report ui_busy == true"
        );
        p.search.open = false;

        p.typing = Some(String::from("test input"));
        assert!(
            p.host_snapshot(None).ui_busy,
            "typing.is_some() must report ui_busy == true"
        );
        p.typing = None;

        // 2. Start menu and all sub-screen modes (spellbook, auctions, trainer, quests, options, etc.)
        let menu_modes = [
            (1, 1, "loot"),
            (4, 4, "gm_goto"),
            (5, 5, "spellbook"),
            (6, 6, "recipes"),
            (10, 10, "merchant"),
            (11, 11, "bank"),
            (12, 12, "trainer"),
            (13, 13, "start_menu"),
            (14, 14, "confirm"),
            (15, 15, "trade"),
            (16, 16, "trade_ask"),
            (17, 17, "buddy_request"),
            (18, 18, "buddy_list"),
            (19, 19, "blacksmith"),
            (20, 20, "guild_invite"),
            (21, 21, "guild_roster"),
            (22, 22, "quest_log"),
            (23, 23, "mail_compose"),
            (24, 24, "mail_inbox"),
            (26, 26, "ignore_list"),
            (27, 27, "gm_buff_pc"),
            (28, 28, "mail_tell"),
            (29, 29, "mail_reply"),
            (31, 31, "cs_request"),
            (32, 32, "cs_inbox"),
            (34, 34, "options"),
            (35, 35, "who_list"),
            (37, 37, "experiment"),
            (39, 39, "auction_search"),
            (40, 40, "class_mastery"),
            (41, 41, "factions"),
            (42, 42, "group_search"),
            (43, 43, "duel_invite"),
            (44, 44, "duel_window"),
        ];

        for (mode, expected_ui_mode, name) in menu_modes {
            p.mode = mode;
            let snap = p.host_snapshot(None);
            assert!(
                snap.start_menu,
                "mode {mode} ({name}) must report start_menu == true so mods pause"
            );
            assert_eq!(
                snap.ui_mode, expected_ui_mode,
                "mode {mode} ({name}) must report exact ui_mode"
            );
            assert!(
                snap.ui_busy,
                "mode {mode} ({name}) must report ui_busy == true"
            );
        }

        // 4. Non-menu modes: input, dialog answers (7), text dialog (9), context menu, r2 chat, fishing, manual camera
        let non_menu_modes = [
            (2, 2, "input"),
            (7, 7, "dialog_answers"),
            (9, 9, "text_dialog"),
            (30, 30, "context_menu"),
            (33, 33, "r2_chat"),
            (36, 36, "fishing"),
            (38, 38, "manual_camera"),
        ];

        for (mode, expected_ui_mode, name) in non_menu_modes {
            p.mode = mode;
            let snap = p.host_snapshot(None);
            assert!(
                !snap.start_menu,
                "non-menu mode {mode} ({name}) must not report start_menu == true"
            );
            assert_eq!(
                snap.ui_mode, expected_ui_mode,
                "non-menu mode {mode} ({name}) must report exact ui_mode"
            );
            assert!(
                snap.ui_busy,
                "non-menu mode {mode} ({name}) owns input, must report ui_busy == true"
            );
        }

        // 5. Independent validation: scan client source files for all mode assignments
        // and assert that every assigned mode is classified either as a menu mode or as one of the
        // known non-menu modes (2, 30, 33, 36, 38, or 0 normal). Any newly added mode will fail here.
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let src_dir = manifest_dir.join("src");
        let mut discovered_modes = std::collections::BTreeSet::new();

        for entry in std::fs::read_dir(&src_dir).expect("src dir must be readable") {
            let entry = entry.expect("valid dir entry");
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|e| e == "rs") {
                let content = std::fs::read_to_string(&path).expect("file readable");
                if content.contains("impl Play") || content.contains("impl super::Play") {
                    for line in content.lines() {
                        if let Some(pos) = line.find("self.mode = ") {
                            let rest = &line[pos + "self.mode = ".len()..];
                            let num_str: String =
                                rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                            if let Ok(m) = num_str.parse::<i32>() {
                                discovered_modes.insert(m);
                            }
                        }
                        for prefix in &["open_panel(", "open_guild(", "open_support(", "open_mail("]
                        {
                            let mut cur = line;
                            while let Some(pos) = cur.find(prefix) {
                                let rest = &cur[pos + prefix.len()..];
                                let num_str: String =
                                    rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                                if let Ok(m) = num_str.parse::<i32>() {
                                    discovered_modes.insert(m);
                                }
                                cur = rest;
                            }
                        }
                    }
                }
            }
        }

        let known_non_menu: std::collections::BTreeSet<i32> =
            [0, 2, 7, 9, 30, 33, 36, 38].into_iter().collect();
        for mode in discovered_modes {
            let is_non_menu = known_non_menu.contains(&mode);
            let is_menu = is_menu_mode(mode);
            assert!(
                is_menu || is_non_menu,
                "Mode {mode} assigned in client is not classified as menu or non-menu mode!"
            );
        }

        // 6. Out of game: everything defaults to inactive
        p.session.self_id = None;
        let snap = p.host_snapshot(None);
        assert!(!snap.in_game);
        assert!(!snap.start_menu);
        assert_eq!(snap.ui_mode, 0);
        assert!(!snap.ui_busy);
    }


    #[test]
    fn mgr2_the_manager_key_is_blocked_while_loading_and_while_the_map_is_up() {
        let mut p = play();
        // a fresh play is on the loading screen
        assert!(p.loading.up());
        assert!(p.manager_key_blocked(), "no manager window over the loading screen");
        let _ = p.loading.wait.take();
        assert!(!p.manager_key_blocked(), "in the world it is usable");
        p.map.show();
        assert!(p.manager_key_blocked(), "the full map owns the screen: the window would open unseen");
        // an ordinary mod key's rule is not changed by this
        let ordinary = p.addon_input_available();
        assert!(ordinary, "the map does not stop ordinary mod keys (unchanged)");
        p.mode = 34;
        assert!(!p.addon_input_available(), "a game window still does (unchanged)");
    }
