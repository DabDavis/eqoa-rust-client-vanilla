use super::*;
use crate::modhost::native_tests::{PLAY_EVENTS, install_field_check};
use crate::modhost::vm::host::Host;
use crate::modhost::api::core::{CORE, Core};
use crate::modhost::api::events as native_events;
fn ready() -> Play {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let mut p = super::tests::play();
    let _ = p.loading.wait.take();
    p.hud = Some((
        crate::ui::Vui::new(Default::default(), Default::default(), vec![]),
        Default::default(),
        crate::hud::Hud::new(),
    ));
    p
}

#[test]
fn play_records_match_declared_fields() {
    crate::modhost::big_stack(|| {
        let mut p = Play::ui_fixture();
        let mut walker = Play::ui_walker();
        walker.scene.grid = Some(vi::world::Grid {
            bbox: Default::default(),
            rows: 3,
            cols: 3,
            subdiv: 1,
            cell_size: vi::fpu::F::new(1000.),
            origin: Default::default(),
            regions: Vec::new(),
        });
        p.map = crate::map::testing::up((640, 448));
        p.map.open = true;
        assert!(p.map.click([320., 224.], false));
        p.map.open = false;
        p.pet_id = 2002;
        let me = p.self_id32().unwrap();
        p.entities.slots[0] = Some(net::entity::Entity {
            id: me,
            kind: net::entity::TYPE_CREATURE,
            p19: 192,
            creature: Some(net::entity::Creature {
                name: "Wereoxx".into(),
                level: 50,
                target: 2002,
                ..Default::default()
            }),
            ..Default::default()
        });
        p.group.raid.push(net::session::RaidMember::default());
        p.group.invites.push(crate::group::Invite {
            id: 3001,
            name: "Invite".into(),
        });
        CORE.with(|c| {
            let mut c = c.borrow_mut();
            c.effects_received = true;
            c.mastery_flags.from_dump();
        });
        let host = Host::new().unwrap();
        p.host_snapshot(Some(&walker));
        p.add_chat("Field audit".into(), [1.; 4]);
        crate::modhost::ui::input::observe_report(
            &mut crate::input::Report {
                buttons: 0,
                sticks: [0.25; 4],
                triggers: [0.; 2],
            },
            true,
            true,
        );
        install_field_check(&host).unwrap();
        host.execute(
            r#"
            local p = eqoa.player.get()
            fields('player.Player', p)
            -- name: the place's name comes from the disc's word table (nil without the disc)
            fields('player.Location', p.location, 'name')
            fields('player.Vital', p.hp)
            fields('player.Vital', p.power)
            fields('player.Attributes', p.attributes)
            fields('player.BaseStats', p.attributes.base)
            fields('player.BaseStats', p.attributes.total)
            fields('player.Resists', p.resists)
            local stats = eqoa.player.stats()
            -- figures: only once the server has sent the Stat Window's figures
            fields('player.Stats', stats, 'figures')
            -- min/max/without_*: only a stat with a native range carries them
            fields('player.StatItem', stats.strength, 'min max without_min without_max')
            fields('Vec3', p.position)
            fields('Vec3', p.velocity)
            fields('mastery.Mastery', p.mastery)
            -- disposition*: only a creature the server sent a con colour for
            -- head_mark/merc_tag (A12): only a creature with a quest mark, or a mercenary with a named hirer
            fields('entities.Entity', eqoa.entities.list()[1], 'disposition disposition_name head_mark merc_tag')
        "#,
        )
        .unwrap();
        host.execute(r#"
            local g = eqoa.group.get()
            fields('group.Group', g)
            -- entity: only a member in view; power: only after the server sent that member's power
            fields('group.Member', g.members[1], 'entity power')
            -- group, merc, leader, helper, assist: only a member of `eqoa.raid.get().members` carries the raid's own roles
            fields('raid.RaidMember', g.raid[1], 'group merc leader helper assist')
            fields('group.Invite', g.invites[1])
            local ability = eqoa.abilities.list()[1]
            -- spellbook_slot: only an ability placed in the spellbook
            fields('abilities.Ability', ability, 'spellbook_slot')
            fields('abilities.RangeResult', eqoa.abilities.in_range(ability.ref,
                {x=0,y=0,z=0}, {x=1,y=2,z=3}))
            -- started_at/estimated_remaining: only while a cooldown runs
            fields('cooldowns.Cooldown', eqoa.cooldowns.get(ability.ref), 'started_at estimated_remaining')
            local bar = eqoa.hotbar.list()[1]
            -- selected_slot: only when the bar's cursor is on a slot
            fields('hotbar.Hotbar', bar, 'selected_slot')
            -- item/weapon_set: only a slot of that kind; ui_icon: only a slot the game gives a UI icon
            fields('hotbar.HotbarSlot', bar.slots[1], 'item weapon_set ui_icon')
            fields('effects.Effect', eqoa.effects.list()[1])
            local chat = eqoa.chat.history()
            -- sender: only a line a player speaks
            fields('chat.ChatMessage', chat[#chat], 'sender')
            fields('Color', chat[#chat].color)
            local inp = eqoa.input.get()
            fields('input.InputState', inp)
            fields('input.Pad', inp.pad)
            fields('input.RawAxes', inp.pad.raw_left)
            fields('Vec2', inp.pad.left)
            fields('input.Pointer', eqoa.input.pointer())
            fields('client.Client', eqoa.client.get())
            fields('camera.Camera', eqoa.camera.get())
            fields('quests.Quest', eqoa.quests.list()[1])
            -- active: only while a window is focused
            fields('windows.Windows', eqoa.windows.get(), 'active')
            fields('combat.Counters', eqoa.combat.counters())
            fields('hud.Frame', eqoa.hud.frame())
            local layout = eqoa.hud.layout()
            -- the other pieces: each only while the game draws it
            fields('hud.Layout', layout)
            fields('hud.LayoutPieces', layout.pieces, 'quest_tracker dps_meter effects chat chat1 chat2 chat3 settings breath quick_menus spell_bars utility_bars equipment_bar target_info raid_prompts stat_window focus map_tooltip hit_row taken_row')
            fields('hud.PlayerLayout', layout.player)
            fields('hud.TargetLayout', layout.target)
            fields('hud.GroupMemberLayout', layout.group_members[1])
            fields('hud.SinglePanelLayout', layout.pet)
            fields('hud.Rect', layout.player.panel)
            local map = eqoa.map.get()
            -- world_name: needs the disc's word table or a cached world; search_anchor: only while the map's search shows
            fields('map.MapState', map, 'world_name search_anchor')
            fields('map.Bounds', map.bounds)
            -- label/owner: only a waypoint a mod placed; nil for the player's own
            fields('map.Waypoint', map.waypoint, 'label owner')
            -- level_min/level_max: only a camp; label: only a community or waypoint mark; step: only a quest mark
            fields('map.Marker', eqoa.map.markers(map.world_id)[1], 'level_min level_max label step')
            local _, err = eqoa.actions.status(1)
            fields('Error', err)
            fields('capabilities.Capability', eqoa.capabilities.get('eqoa.api'))
        "#).unwrap();
    });
}


#[test]
fn world_events_come_from_play_changes() {
    crate::modhost::big_stack(|| {
        use super::capture::updates::{Kind, capture};
        use crate::modhost::ui::input;
        use crate::modhost::api::core as native_core;

        let mut p = Play::ui_fixture();
        let mut walker = Play::ui_walker();
        native_core::fixture_demand(true);
        let host = Host::new().unwrap();
        host.lua.globals().set("world_events", host.lua.create_sequence_from(PLAY_EVENTS.iter().copied()).unwrap()).unwrap();
        install_field_check(&host).unwrap();
        host.execute(
            r#"
            seen = {}
            for _, name in ipairs(world_events) do
                assert(eqoa.capabilities.has('eqoa.events.' .. name), name)
                assert(eqoa.events.on(name, function(e) seen[name] = e; note_event(name, e) end))
            end
            "#,
        )
        .unwrap();
        CORE.with(|c| c.borrow_mut().mastery_flags.from_dump());
        p.host_snapshot(Some(&walker));
        host.execute("assert(eqoa.map.set_guide{world_id=0, entity_id=2002, label='Moss Snake'})")
            .unwrap();

        p.entities.slots[2] = p.entities.slots[1].clone();
        p.entities.slots[2].as_mut().unwrap().id = 2003;
        capture(&p, &Kind::Entity(2), None);
        p.entities.slots[2].as_mut().unwrap().p19 = 100;
        capture(&p, &Kind::Entity(2), None);
        // the target moves while the old one is still in view: target.changed carries both
        p.target = 2003;
        capture(&p, &Kind::Player, None);
        p.entities.slots[1] = None;
        capture(&p, &Kind::Entity(1), None);
        p.group.members[0].hp = 128;
        capture(&p, &Kind::Group, None);
        p.stats.stat[8] += 10;
        capture(&p, &Kind::Player, None);
        p.quests.add("A new quest".encode_utf16().collect());
        capture(&p, &Kind::Quests, None);
        p.effects.name[0] = "A different effect".encode_utf16().collect();
        capture(&p, &Kind::Effects, None);
        p.effects.name[0] = "Another effect".encode_utf16().collect();
        capture(&p, &Kind::Effects, None);
        p.hud_menus.defs[0].entries[0].id = 2;
        for (old, new) in [(0., 5000), (5., 2500), (2.5, 0)] {
            p.abilities.get_mut(&1).unwrap().lockout = new;
            capture(&p, &Kind::Ability(1), Some((1, old)));
        }
        p.cm.m.x0c += 1;
        p.mode = 13;
        p.map.open = true;
        walker.eye.position.x = vi::fpu::F::new(10.);
        p.host_snapshot(Some(&walker));
        p.add_chat("Event audit".into(), [1.; 4]);
        crate::modhost::chat_history::key(19, true);
        native_core::observe_hit(0x100, 2003, -7, Some([255; 3]));
        input::emit_named_key_event("f2", true);
        input::observe_report(
            &mut crate::input::Report {
                buttons: 1 << 4,
                sticks: [0.; 4],
                triggers: [0.; 2],
            },
            true,
            true,
        );
        native_events::dispatch(&host).unwrap();
        input::observe_report(
            &mut crate::input::Report {
                buttons: 0,
                sticks: [0.; 4],
                triggers: [0.; 2],
            },
            true,
            true,
        );
        native_events::dispatch(&host).unwrap();
        p.session.self_id = None;
        p.host_snapshot(None);
        native_events::dispatch(&host).unwrap();

        host.execute(
            r#"
            local missing = {}
            for _, name in ipairs(world_events) do
                if not seen[name] then missing[#missing + 1] = name end
            end
            assert(#missing == 0, 'Play did not emit: ' .. table.concat(missing, ', '))
            event_fields(seen, world_events)
            fields('events.Event', seen['combat.hit'])
            fields('combat.CombatHit', seen['combat.hit'].data, 'by_player from_merc hit_kind')
        "#,
        )
        .unwrap();
    });
}
/// `eqoa.map.set_waypoint`/`clear_waypoint` move the player's own waypoint through the
/// map's own waypoint path, read back through `eqoa.map.get().waypoint`.
#[test]
fn mod_moves_and_clears_the_players_own_waypoint() {
    crate::modhost::big_stack(|| {
        use crate::modhost::api::broker as action_broker;
        use crate::modhost::api::map_waypoint;
        action_broker::reset_all_for_test();
        map_waypoint::reset_for_test();
        let mut p = Play::ui_fixture();
        let world = p.world_id();
        p.map = crate::map::testing::up((640, 448));
        p.map.waypoint_again(world, None);
        p.host_snapshot(None);
        let host = Host::with_test_capabilities(&["eqoa.map.waypoint"]).unwrap();
        let tick = |p: &mut Play, host: &Host| {
            p.bags_broker_tick();
            native_events::dispatch(host).unwrap();
            p.host_snapshot(None);
            native_events::dispatch(host).unwrap();
        };
        host.execute(
            r#"
            ares = {}
            eqoa.events.on('action.result', function(e) ares[#ares + 1] = e.data end)
            world = eqoa.map.get().world_id
            local req, err = eqoa.map.set_waypoint{world_id = world, x = 12000, z = 3400, label = 'Camp'}
            assert(req, err and (err.code .. ': ' .. err.message))
            "#,
        )
        .unwrap();
        tick(&mut p, &host);
        assert_eq!(p.map.waypoint(world), Some([12000.0, 3400.0]), "the game's own waypoint moved");
        host.execute(
            r#"
            local r = ares[#ares]
            assert(r and r.kind == 'set_waypoint' and r.state == 'completed', r and (r.kind .. ' ' .. r.state))
            local w = assert(eqoa.map.get().waypoint, 'waypoint read back')
            assert(w.world_id == world and w.x == 12000 and w.z == 3400, 'position')
            assert(w.label == 'Camp' and w.owner == 'test', tostring(w.label) .. ' ' .. tostring(w.owner))
            assert(eqoa.map.clear_waypoint())
            "#,
        )
        .unwrap();
        tick(&mut p, &host);
        assert_eq!(p.map.waypoint(world), None, "the mod's waypoint cleared");
        host.execute(
            r#"
            local r = ares[#ares]
            assert(r.kind == 'clear_waypoint' and r.state == 'completed', r.kind .. ' ' .. r.state)
            assert(eqoa.map.get().waypoint == nil)
            assert(eqoa.map.set_waypoint{world_id = world, x = 5000, z = 6000})
            "#,
        )
        .unwrap();
        tick(&mut p, &host);
        // the player puts their own waypoint elsewhere: it is theirs, and the mod cannot clear it
        p.map.waypoint_again(world, Some([10000.0, 20000.0]));
        tick(&mut p, &host);
        host.execute(
            r#"
            local w = assert(eqoa.map.get().waypoint)
            assert(w.x == 10000 and w.z == 20000 and w.owner == nil and w.label == nil, tostring(w.owner))
            assert(eqoa.map.clear_waypoint())
            "#,
        )
        .unwrap();
        tick(&mut p, &host);
        assert_eq!(p.map.waypoint(world), Some([10000.0, 20000.0]), "the player's waypoint stays");
        host.execute(
            r#"
            local r = ares[#ares]
            assert(r.kind == 'clear_waypoint' and r.state == 'refused' and r.code == 'busy', r.state .. ' ' .. tostring(r.code))
            local ok, err = eqoa.map.set_waypoint{world_id = world, x = 0/0, z = 1}
            assert(ok == nil and err.code == 'invalid_argument', 'NaN')
            ok, err = eqoa.map.set_waypoint{world_id = world, x = 1, z = 1, label = string.rep('x', 129)}
            assert(ok == nil and err.code == 'invalid_argument', 'label length')
            "#,
        )
        .unwrap();
        let before = crate::settings::client();
        let mut off = before.clone();
        off.map = false;
        crate::settings::set_client(off);
        let refused = host.execute(
            r#"
            local ok, err = eqoa.map.set_waypoint{world_id = world, x = 1, z = 1}
            assert(ok == nil and err.code == 'unavailable', 'set with the map off')
            ok, err = eqoa.map.clear_waypoint()
            assert(ok == nil and err.code == 'unavailable', 'clear with the map off')
            "#,
        );
        crate::settings::set_client(before);
        refused.unwrap();
        p.map.waypoint_again(world, None);
        map_waypoint::reset_for_test();
        action_broker::reset_all_for_test();
    });
}

// Shared bundled-UI fixture: populate the native client structures, then use
// exactly the cached projection that Play supplies to the addon manager.
impl Play {
    pub(crate) fn replay_ui_fixture() -> Self {
        let mut p = ready();
        super::capture::updates::inactive();
        p.session.drdp = drdp::Drdp::create_client(
            drdp::Addr {
                ip: [127, 0, 0, 1],
                port: 5000,
            },
            p.session.now(),
        );
        p.session.conn = None;
        p.session.state = net::session::State::World;
        p.words = std::env::var_os("EQOA_ISO")
            .and_then(|path| iso::Iso::open(std::path::Path::new(&path)).ok())
            .and_then(|mut disc| disc.read("WORDS.TXT").ok())
            .and_then(|bytes| crate::spelling::words(&bytes));
        p
    }


    pub(crate) fn replay_ui_target(&mut self, id: u32) {
        if self.target != id {
            self.target_id(id);
        }
    }

    pub(crate) fn prepare_replay_ui_frame(&mut self) {
        self.loading.wait = None;
    }

    /// Tells the API that entity slot `slot` changed, as the session's packet handling does.
    pub(crate) fn entity_slot_changed(&self, slot: usize) {
        capture::updates::capture(self, &capture::updates::Kind::Entity(slot), None);
    }
    pub(crate) fn ui_walker() -> crate::walker::Walker {
        perf_review_walker()
    }
    pub(crate) fn fill_ui_combat_panels(&mut self) {
        let mut id = 6;
        for def in &mut self.hud_menus.defs[1..3] {
            for entry in &mut def.entries {
                let mut ability = self.abilities[&1].clone();
                ability.id = id;
                ability.display_index = id - 1;
                ability.name = format!("Ability {id}");
                self.abilities.insert(id, ability);
                entry.msg = 0x8060000;
                entry.id = id as _;
                id += 1;
            }
            def.count = def.entries.len() as _;
        }
        for index in 2..8 {
            self.effects.icon[index] = 0x4001 + index as u32;
            self.effects.name[index] = format!("Effect {index}").encode_utf16().collect();
        }
        self.effects.count = 8;
        for index in 2..5 {
            let mut member = self.group.members[0].clone();
            member.id += index;
            member.name = format!("Group Member {index}");
            self.group.members.push(member);
        }
    }
    pub(crate) fn ui_fixture() -> Self {
        let mut p = ready();
        super::capture::updates::inactive();
        crate::modhost::api::core::fixture_demand(false);
        crate::modhost::api::core::manager_demand(true);
        p.player.name = "Wereoxx".into();
        p.dump.player.level = 50;
        p.dump.player.class = 0;
        p.stats.stat[7] = 2500;
        p.stats.stat[8] = 3000;
        p.stats.stat[9] = 100;
        p.stats.stat[10] = 100;
        let mut hp = vec![0; 233];
        hp[28..32].copy_from_slice(&2500_i32.to_le_bytes());
        hp[32..36].copy_from_slice(&3000_i32.to_le_bytes());
        p.host_health_mut().receive(&hp);
        p.self_at = Some(([100., 50., 200.], None));
        p.target = 2002;
        p.target_info = Some(1);
        p.entities.slots = vec![None; 24];
        p.entities.slots[1] = Some(net::entity::Entity {
            id: 2002,
            p19: 180,
            creature: Some(net::entity::Creature {
                name: "Moss Snake".into(),
                level: 15,
                ..Default::default()
            }),
            ..Default::default()
        });
        p.group.in_group = true;
        p.group.members = [
            (100, "Healer", 240, [105., 50., 202.]),
            (101, "Nuker", 255, [98., 50., 195.]),
        ]
        .into_iter()
        .map(|(id, name, hp, pos)| crate::group::Member {
            id,
            name: name.into(),
            hp,
            pos,
            hp_known: 1,
            active: true,
            ..Default::default()
        })
        .collect();
        p.effects.count = 2;
        for (i, name) in ["Spirit of Wolf", "Shield of Thorns"]
            .into_iter()
            .enumerate()
        {
            p.effects.icon[i] = 0x4001 + i as u32;
            p.effects.name[i] = name.encode_utf16().collect();
        }
        for i in 0..5 {
            let id = i as i64 + 1;
            p.abilities.insert(
                id,
                net::dump::Ability {
                    id,
                    name: format!("Slash {i}"),
                    valid: 1,
                    icon_back: 10,
                    icon_front: 11,
                    cast_time: 1500,
                    cooldown: 5,
                    power_cost: 20,
                    scope: 1,
                    display_index: i as i64,
                    ..Default::default()
                },
            );
            p.hud_menus.defs[0].entries[i].msg = 0x8060000;
            p.hud_menus.defs[0].entries[i].id = id as _;
        }
        p.hud_menus.defs[0].count = 5;
        for title in ["Bat Eyes", "The Militia"] {
            p.quests.add(title.encode_utf16().collect());
        }
        p.add_chat("Welcome to EQOA: Frontiers Native!".into(), [1.; 4]);
        p.add_chat(
            "Wereoxx slashes a moss snake for 42 points of damage.".into(),
            [1.; 4],
        );
        p
    }
}


#[test]
fn native_state_preserves_signed_stats_full_strings_ids_and_unbounded_lists() {
    let mut p = ready();
    p.player.name = "A full native character name beyond twenty four bytes".into();
    p.target = 0xfeed_beef;
    p.entities.slots = vec![None; 40];
    for i in 0..40 {
        p.entities.slots[i] = Some(net::entity::Entity {
            id: if i == 39 { p.target } else { 0x100 + i as u32 },
            p19: if i == 0 { 0 } else { 255 },
            creature: Some(net::entity::Creature {
                name: format!("Creature {i}"),
                level: 4,
                target: p.target,
                ..Default::default()
            }),
            ..Default::default()
        });
    }
    p.stats.stat[7] = -8;
    p.stats.stat[8] = 200;
    CORE.with(|c| c.borrow_mut().stats_received = true);
    p.host_snapshot(None);
    let host = Host::new().unwrap();
    host.execute(r#"local p=assert(eqoa.player.get());assert(p.name=='A full native character name beyond twenty four bytes');assert(p.hp.current==-8);assert(p.target_id==0xfeedbeef);assert(#eqoa.entities.list()==40);assert(eqoa.entities.list()[1].hp_fraction==nil);assert(eqoa.target.get().id==0xfeedbeef);old=eqoa.target.get();assert(eqoa.entities.get(old.ref).ref==old.ref)"#).unwrap();
    CORE.with(|c| c.borrow_mut().reset("zone"));
    p.host_snapshot(None);
    host.execute("local v,e=eqoa.entities.get(old.ref);assert(v==nil and e.code=='stale_handle');assert(old.name=='Creature 39')").unwrap();
}
#[test]
fn native_effects_and_group_use_actual_channels_and_current_roster() {
    let mut p = ready();
    let host = Host::new().unwrap();
    p.host_snapshot(None);
    host.execute("local v,e=eqoa.effects.list();assert(v==nil and e.code=='unavailable')")
        .unwrap();
    let event = net::session::Event::State {
        channel: 0x43,
        data: 0u32.to_le_bytes().to_vec(),
    };
    let capture = begin_game_event(&p, &event);
    net::dump::read_effects(&mut p.effects, &0u32.to_le_bytes());
    end_game_event(&p, capture);
    host.execute("assert(#eqoa.effects.list()==0)").unwrap();
    p.effects.count = 1;
    p.effects.icon[0] = 123;
    p.effects.name[0] = "An actual native effect".encode_utf16().collect();
    p.group.in_group = true;
    p.group.leader = true;
    p.group.members = vec![
        crate::group::Member {
            id: 0x200,
            name: "New leader".into(),
            active: true,
            ..Default::default()
        },
        crate::group::Member {
            id: 0x100,
            name: "Self".into(),
            ..Default::default()
        },
    ];
    p.host_snapshot(None);
    host.execute("local e=eqoa.effects.list()[1];assert(e.index==1 and e.icon==123 and e.name=='An actual native effect');local g=eqoa.group.get();assert(g.self_leader==false and #g.members==1 and g.members[1].name=='New leader' and g.members[1].hp_fraction==nil)").unwrap();
}
#[test]
fn native_logical_chat_burst_keeps_source_order_and_full_text() {
    let mut p = ready();
    p.host_snapshot(None);
    let host = Host::new().unwrap();
    host.execute("messages={};eqoa.events.on('chat.message',function(e) messages[#messages+1]=e.data.text end)").unwrap();
    for i in 0..25 {
        p.add_chat(format!("logical line {i}"), [1.0; 4]);
    }
    native_events::dispatch(&host).unwrap();
    host.execute("assert(#messages==25);assert(messages[1]=='logical line 0' and messages[25]=='logical line 24');local history=eqoa.chat.history();assert(#history==25 and history[1].text==messages[1]);local e=eqoa.chat.history(2);assert(e[1].seq<e[2].seq)").unwrap();
    assert_eq!(
        p.chat.len(),
        8,
        "negative control: the old presentation ring loses 17 lines"
    );
}
#[test]
fn native_controller_snapshot_uses_live_report_bytes_and_rotation_is_consumed() {
    crate::modhost::ui::input::reset_input_state();
    let mut report = crate::input::Report {
        buttons: 1 << 4,
        sticks: [0.25, -0.5, 0.75, 0.0],
        triggers: [0.0; 2],
    };
    crate::modhost::prepare_controls(&mut report, true, true);
    let host = Host::new().unwrap();
    host.execute("local p=eqoa.input.get().pad;assert(p.buttons[1]=='up' and p.right.x==0.25 and p.right.y==-0.5 and p.left.x==0.75 and p.raw_left.y==128)").unwrap();
    crate::modhost::prepare_controls(&mut report, false, false);
    host.execute("assert(eqoa.input.get().pad==nil)").unwrap();
}

#[test]
fn native_legacy_chat_dispatch_waits_for_game_tick_and_world_readiness() {
    let mut p = ready();
    p.host_snapshot(None);
    crate::modhost::api::chat_out::take_outgoing_chat();
    crate::modhost::api::chat_out::queue_outgoing_chat("queued".into());
    begin_iteration(&mut p, false);
    assert_eq!(
        crate::modhost::api::chat_out::take_outgoing_chat(),
        vec!["queued"]
    );
    crate::modhost::api::chat_out::queue_outgoing_chat("discard on world gap".into());
    p.session.self_id = None;
    begin_iteration(&mut p, true);
    assert!(crate::modhost::api::chat_out::take_outgoing_chat().is_empty());
}

#[test]
fn native_cooldowns_capture_whole_record_and_lockout_edges_with_stable_ids() {
    let mut p = ready();
    p.host_snapshot(None);
    let h = Host::new().unwrap();
    h.snapshot.set(p.host_snapshot(None));
    h.execute("edges={};for _,name in ipairs({'cooldown.started','cooldown.updated','cooldown.ended'}) do eqoa.events.on(name,function(e) edges[#edges+1]={name=e.name,id=e.data.ability_id,key=e.data.display_key,lockout=e.data.lockout,ref=e.data.ability} end) end").unwrap();
    let a = net::dump::Ability {
        id: i64::MAX,
        display_index: 17,
        valid: 1,
        lockout: 5000,
        ..Default::default()
    };
    let event = net::session::Event::AbilityAdd {
        token: 1,
        flag: 0,
        ability: Box::new(a.clone()),
    };
    let capture = begin_game_event(&p, &event);
    p.abilities.insert(a.id, a);
    end_game_event(&p, capture);
    for raw in [2500, 0] {
        let e = net::session::Event::AbilityLockout {
            index: 17,
            token: 1,
            lockout: raw,
        };
        let capture = begin_game_event(&p, &e);
        p.abilities.get_mut(&i64::MAX).unwrap().lockout = raw as i64;
        end_game_event(&p, capture);
    }
    // Reindex after receipt must not change the captured edge identity/key.
    p.abilities.get_mut(&i64::MAX).unwrap().display_index = 22;
    p.host_snapshot(None);
    h.snapshot.set(p.host_snapshot(None));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#edges==3);assert(edges[1].name=='cooldown.started' and edges[1].id=='9223372036854775807' and edges[1].key==17 and edges[1].lockout==5);assert(edges[2].name=='cooldown.updated' and edges[2].lockout==2.5);assert(edges[3].name=='cooldown.ended' and edges[3].lockout==0);assert(eqoa.abilities.get(edges[1].ref).display_key==22)").unwrap();
}


#[test]
fn native_chat_context_uses_group_opcode_and_restores_after_capture_is_revoked() {
    let mut p = ready();
    p.host_snapshot(None);
    let h = Host::new().unwrap();
    let event = net::session::Event::GroupChat {
        from: 0x200,
        text: "group line".into(),
    };
    let capture = begin_game_event(&p, &event);
    p.add_chat("group line".into(), [1.0; 4]);
    drop(capture); // Models an early native exit before end_game_event.
    p.add_chat("local line".into(), [1.0; 4]);
    h.execute("local history=eqoa.chat.history();assert(history[1].channel=='group');assert(history[2].channel=='system');assert(history[1].sender==nil and history[1].outgoing==nil)").unwrap();
}

#[test]
fn native_presentation_counter_includes_pregame_without_counting_extra_game_steps() {
    let mut p = ready();
    let mut report = crate::input::Report::default();
    crate::modhost::prepare_controls(&mut report, false, false);
    CORE.with(|c| {
        let c = c.borrow();
        assert_eq!(c.frame, 1);
        assert_eq!(c.tick, 0);
    });
    begin_iteration(&mut p, false);
    begin_iteration(&mut p, true);
    CORE.with(|c| {
        let c = c.borrow();
        assert_eq!(c.frame, 1);
        assert_eq!(c.tick, 1);
    });
    crate::modhost::prepare_controls(&mut report, true, true);
    CORE.with(|c| {
        let c = c.borrow();
        assert_eq!(c.frame, 2);
        assert_eq!(c.tick, 1);
    });
}


#[test]
fn review_fix_h2_host_target_is_low_byte_while_native_target_is_full_u32() {
    let mut p = ready();
    p.entities.slots = vec![
        None,
        Some(net::entity::Entity {
            id: 0x1234,
            creature: Some(net::entity::Creature {
                level: 8,
                target: 0xfeed_beef,
                ..Default::default()
            }),
            ..Default::default()
        }),
    ];
    p.host_snapshot(None);
    let host = Host::new().unwrap();
    host.execute("assert(eqoa.entities.find(0x1234).target_id==0xfeedbeef)")
        .unwrap();
}

#[test]
fn review_fix_h3_entity_names_match_case_insensitive_literal_utf8_and_optional_substrings() {
    let mut p = ready();
    p.entities.slots = ["Assistant Recruiter", "?LITE Wolf", "Wolf.*"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            Some(net::entity::Entity {
                id: 0x100 + i as u32,
                creature: Some(net::entity::Creature {
                    name: name.into(),
                    level: 1,
                    ..Default::default()
                }),
                ..Default::default()
            })
        })
        .collect();
    p.host_snapshot(None);
    let h = Host::new().unwrap();
    h.execute(
        r#"
        assert(#eqoa.entities.named('assistant recruiter')==1)
        assert(#eqoa.entities.named('?Lite wolf',true)==1)
        assert(#eqoa.entities.named('wolf')==0)
        assert(#eqoa.entities.named('wOlF',false)==2)
        assert(#eqoa.entities.named('.*',false)==1)
        local value,err=eqoa.entities.named('wolf',1)
        assert(value==nil and err.code=='invalid_argument')
    "#,
    )
    .unwrap();
}


#[test]
fn review_fix_m6_iteration_readiness_does_not_build_a_native_view() {
    let mut p = ready();
    super::capture::take_view_builds();
    begin_iteration(&mut p, true);
    assert_eq!(
        super::capture::take_view_builds(),
        0,
        "readiness must not serialize state"
    );
    p.session.self_id = None;
    begin_iteration(&mut p, true);
    assert_eq!(super::capture::take_view_builds(), 0);
}

#[test]
fn performance_busy_world_zero_addons_frame_and_packet_allocation_bound() {
    use crate::modhost::ui::input;
    use crate::modhost::perf_alloc::measure;
    let mut p = ready();
    crate::modhost::api::core::fixture_demand(false);
    p.entities.slots = (0..200)
        .map(|i| {
            Some(net::entity::Entity {
                id: 0x100 + i,
                pos: [i as f32, 0., 1.],
                p19: 255,
                creature: Some(net::entity::Creature {
                    name: format!("Busy creature {i}"),
                    level: 20,
                    target: 0x1234,
                    ..Default::default()
                }),
                ..Default::default()
            })
        })
        .collect();
    p.group.in_group = true;
    p.group.members = (0..6)
        .map(|i| crate::group::Member {
            id: 0x100 + i,
            name: format!("Group {i}"),
            active: true,
            ..Default::default()
        })
        .collect();
    p.abilities = (0..200)
        .map(|i| {
            (
                i,
                net::dump::Ability {
                    id: i,
                    name: format!("Ability {i}"),
                    desc: "Long description. ".repeat(100),
                    display_index: i,
                    slot: -1,
                    ..Default::default()
                },
            )
        })
        .collect();
    p.host_snapshot(None);
    let mut report = crate::input::Report::default();
    // Initialize thread-local input/health/iteration services before measuring
    // the steady-state frame. Snapshot-only warmup misses their first use.
    begin_iteration(&mut p, true);
    health_redraw(&mut p, true, false);
    std::hint::black_box(health_hidden(&p));
    std::hint::black_box(p.host_snapshot(None));
    input::observe_report(&mut report, true, true);
    super::capture::take_view_builds();
    let (_, frame_time, frame_allocs, frame_bytes) = measure(|| {
        for _ in 0..300 {
            begin_iteration(&mut p, true);
            health_redraw(&mut p, true, false);
            std::hint::black_box(health_hidden(&p));
            std::hint::black_box(p.host_snapshot(None));
            input::observe_report(&mut report, true, true);
                }
    });
    p.mode = 13;
    let (_, menu_time, menu_allocs, menu_bytes) = measure(|| {
        for _ in 0..300 {
            begin_iteration(&mut p, true);
            health_redraw(&mut p, true, false);
            std::hint::black_box(health_hidden(&p));
            std::hint::black_box(p.host_snapshot(None));
            input::observe_report(&mut report, true, true);
        }
    });
    // the game's own friend request and guild invitation boxes up, no mod loaded: nothing is copied or built for them
    p.buddies.request = 5;
    p.buddies.request_name = "Vex".into();
    p.guild_cmds.inviter = 6;
    p.guild_cmds.name = "Garr".into();
    p.guild_cmds.guild = "Silver Hand".into();
    let mut box_allocs = 0;
    for mode in [17, 20] {
        p.mode = mode;
        let (_, _, a, _) = measure(|| {
            for _ in 0..300 {
                begin_iteration(&mut p, true);
                std::hint::black_box(health_hidden(&p));
            }
        });
        box_allocs += a;
    }
    p.mode = 13;
    eprintln!(
        "PERF zero-mods menu_frame_us={:.3} allocs/menu_frame={:.1} bytes/menu_frame={:.1}",
        menu_time.as_secs_f64() * 1e6 / 300.,
        menu_allocs as f64 / 300.,
        menu_bytes as f64 / 300.
    );
    let event = net::session::Event::State {
        channel: 1,
        data: vec![],
    };
    let (_, event_time, event_allocs, event_bytes) = measure(|| {
        for i in 0..600 {
            let change = begin_game_event(&p, &event);
            p.entities.slots[1].as_mut().unwrap().pos[0] = i as f32;
            end_game_event(&p, change);
        }
    });
    let (_, chat_time, chat_allocs, chat_bytes) = measure(|| {
        for _ in 0..600 {
            observe_text("busy server line", [1.; 4], None);
        }
    });
    eprintln!(
        "PERF zero-mods frame_us={:.3} allocs/frame={:.1} bytes/frame={:.1}; event_us={:.3} allocs/event={:.1} bytes/event={:.1}; chat_us={:.3} allocs/chat={:.1} bytes/chat={:.1}",
        frame_time.as_secs_f64() * 1e6 / 300.,
        frame_allocs as f64 / 300.,
        frame_bytes as f64 / 300.,
        event_time.as_secs_f64() * 1e6 / 600.,
        event_allocs as f64 / 600.,
        event_bytes as f64 / 600.,
        chat_time.as_secs_f64() * 1e6 / 600.,
        chat_allocs as f64 / 600.,
        chat_bytes as f64 / 600.
    );
    // a key with modifiers held, press and release, with nothing listening; the Mods & Addons
    // row is there (default F10) as it is with no mod enabled, and its key test costs nothing
    crate::modhost::controls::register_manager_row();
    let key = winit::keyboard::Key::Character("9".into());
    input::set_modifiers((true, false, true));
    let (_, key_time, key_allocs, key_bytes) = measure(|| {
        for _ in 0..600 {
            input::route_mod_key_based(&key, Some("9"), true, false, false, true, false);
            input::route_mod_key_based(&key, Some("9"), false, false, false, true, false);
            input::manager_key_pressed(&key, Some("9"), true, false, false, true, false);
        }
    });
    crate::modhost::controls::reset_in_memory();
    input::set_modifiers((false, false, false));
    eprintln!(
        "PERF zero-mods key_us={:.3} allocs/key={:.1} bytes/key={:.1}",
        key_time.as_secs_f64() * 1e6 / 1200.,
        key_allocs as f64 / 1200.,
        key_bytes as f64 / 1200.
    );
    assert_eq!(key_allocs, 0, "zero-mod key allocations");
    assert_eq!(menu_allocs, 0, "zero-mod menu allocations");
    assert_eq!(box_allocs, 0, "zero-mod request box allocations");
    assert_eq!(frame_allocs, 0, "zero-mod frame allocations");
    assert_eq!(event_allocs, 0, "zero-mod entity packet allocations");
    assert_eq!(chat_allocs, 0, "zero-mod chat allocations");
    assert_eq!(
        super::capture::take_view_builds(),
        0,
        "no full native view"
    );

    // Negative control: the meter must see a deliberately allocated view-sized value.
    let (_, _, control_allocs, control_bytes) = measure(|| std::hint::black_box(vec![0u8; 4096]));
    assert!(control_allocs > 0 && control_bytes >= 4096);
}

#[test]
fn performance_busy_world_enabled_uses_incremental_typed_packet_updates() {
    use crate::modhost::api::core as native_core;
    use crate::modhost::perf_alloc::measure;
    let mut p = ready();
    native_core::fixture_demand(false);
    p.entities.slots = (0..200)
        .map(|i| {
            Some(net::entity::Entity {
                id: 0x100 + i,
                pos: [i as f32, 0., 1.],
                p19: 255,
                creature: Some(net::entity::Creature {
                    name: format!("Busy creature {i}"),
                    level: 20,
                    ..Default::default()
                }),
                ..Default::default()
            })
        })
        .collect();
    p.abilities = (0..200)
        .map(|i| {
            (
                i,
                net::dump::Ability {
                    id: i,
                    name: format!("Ability {i}"),
                    desc: "Long description. ".repeat(100),
                    display_index: i,
                    slot: -1,
                    ..Default::default()
                },
            )
        })
        .collect();
    p.group.in_group = true;
    p.group.members = (0..6)
        .map(|i| crate::group::Member {
            id: 0x100 + i,
            name: format!("Group {i}"),
            active: true,
            ..Default::default()
        })
        .collect();
    let h = Host::new().unwrap();
    p.host_snapshot(None);
    h.execute("seen=0;last=-1;eqoa.events.on('entity.changed',function(e) seen=seen+1;last=e.data.after.position.x end)").unwrap();
    super::capture::take_view_builds();
    let (_, frames, allocs, bytes) = measure(|| {
        for _ in 0..300 {
            std::hint::black_box(p.host_snapshot(None));
        }
    });
    let event = net::session::Event::State {
        channel: 1,
        data: vec![],
    };
    let (_, events, event_allocs, event_bytes) = measure(|| {
        for i in 0..600 {
            let change = begin_game_event(&p, &event);
            p.entities.slots[1].as_mut().unwrap().pos[0] = i as f32 + 1000.;
            end_game_event(&p, change);
        }
    });
    assert_eq!(
        super::capture::take_view_builds(),
        0,
        "unchanged frames and packet updates must never rebuild a complete view"
    );
    assert!(allocs <= 300, "unchanged enabled frames allocated {allocs}");
    assert!(
        event_allocs <= 600 * 10,
        "typed source deltas must stay bounded: {event_allocs}"
    );
    for _ in 0..3 {
        native_events::dispatch(&h).unwrap();
    }
    h.execute(
        "assert(seen==600 and last==1599);assert(eqoa.entities.find(0x101).position.x==1599)",
    )
    .unwrap();
    let (_, duplicates, duplicate_allocs, _) = measure(|| {
        for _ in 0..600 {
            let change = begin_game_event(&p, &event);
            end_game_event(&p, change);
        }
    });
    assert_eq!(
        duplicate_allocs, 0,
        "unchanged packet data must not be copied"
    );
    eprintln!(
        "PERF enabled frame_us={:.3} allocations/frame={:.3} bytes/frame={:.1}; changed_event_us={:.3} allocations/event={:.3} bytes/event={:.1}; duplicate_event_us={:.3} duplicate_allocations={}",
        frames.as_secs_f64() * 1e6 / 300.,
        allocs as f64 / 300.,
        bytes as f64 / 300.,
        events.as_secs_f64() * 1e6 / 600.,
        event_allocs as f64 / 600.,
        event_bytes as f64 / 600.,
        duplicates.as_secs_f64() * 1e6 / 600.,
        duplicate_allocs
    );
}

#[test]
fn performance_busy_world_disabled_vms_leave_packet_and_frame_capture_quiescent() {
    use crate::modhost::api::core as native_core;
    use crate::modhost::perf_alloc::measure;
    let mut p = ready();
    native_core::fixture_demand(false);
    native_core::manager_demand(false);
    p.entities.slots = (0..200)
        .map(|i| {
            Some(net::entity::Entity {
                id: 0x100 + i,
                ..Default::default()
            })
        })
        .collect();
    let hosts = (0..16).map(|_| Host::new().unwrap()).collect::<Vec<_>>();
    for host in &hosts {
        native_events::clear(host);
    }
    assert!(!native_core::capture_requested());
    p.host_snapshot(None);
    let event = net::session::Event::State {
        channel: 1,
        data: vec![],
    };
    let mut report = crate::input::Report::default();
    crate::modhost::prepare_controls(&mut report, true, true);
    // First read of the cached option state initialises its thread-locals; measure steady state.
    begin_iteration(&mut p, true);
    let (_, elapsed, allocs, bytes) = measure(|| {
        for frame in 0..300 {
            p.mode = if frame % 2 == 0 { 0 } else { 13 };
            begin_iteration(&mut p, true);
            health_redraw(&mut p, true, false);
            std::hint::black_box(p.host_snapshot(None));
            report.buttons = frame as u16;
            crate::modhost::prepare_controls(&mut report, true, true);
            for _ in 0..2 {
                let capture = begin_game_event(&p, &event);
                end_game_event(&p, capture);
            }
            observe_text("ignored while disabled", [1.; 4], None);
        }
    });
    assert_eq!(
        allocs, 0,
        "retained disabled VMs must not allocate producer work"
    );
    eprintln!(
        "PERF 16-disabled-VMs combined_frame_us={:.3} allocations={} bytes={}",
        elapsed.as_secs_f64() * 1e6 / 300.,
        allocs,
        bytes
    );
}

#[test]
fn native_incremental_packets_preserve_group_target_and_hotbar_records() {
    use crate::modhost::api::core as native_core;
    let mut p = ready();
    native_core::fixture_demand(false);
    p.entities.slots = vec![Some(net::entity::Entity {
        id: 0x101,
        pos: [10., 20., 30.],
        creature: Some(net::entity::Creature {
            name: "Recruiter".into(),
            level: 20,
            ..Default::default()
        }),
        ..Default::default()
    })];
    let h = Host::new().unwrap();
    p.host_snapshot(None);
    h.execute("groups=0;eqoa.events.on('group.changed',function() groups=groups+1 end)")
        .unwrap();
    let event = net::session::Event::GroupRoster {
        ids: vec![0x101],
        names: vec!["Recruiter".into()],
    };
    let capture = begin_game_event(&p, &event);
    p.group.in_group = true;
    p.group
        .roster(&[0x101], &["Recruiter".into()], p.self_id32());
    end_game_event(&p, capture);
    h.execute(
        "local g=eqoa.group.get();assert(g.members[1].position.x==10 and g.members[1].world_id==0)",
    )
    .unwrap();
    let event = net::session::Event::State {
        channel: 0,
        data: vec![],
    };
    let capture = begin_game_event(&p, &event);
    p.entities.slots[0].as_mut().unwrap().pos[0] = 55.;
    end_game_event(&p, capture);
    h.execute("assert(eqoa.group.get().members[1].position.x==55)")
        .unwrap();
    p.target = 0x101;
    let event = net::session::Event::TargetInfo {
        disposition: 4,
        b: 0,
        c: 0,
        title: String::new(),
        guild: String::new(),
    };
    let capture = begin_game_event(&p, &event);
    p.target_info = Some(4);
    end_game_event(&p, capture);
    p.host_snapshot(None);
    h.execute("assert(eqoa.target.get().disposition==4)")
        .unwrap();
    let a = net::dump::Ability {
        id: 0x1234,
        display_index: 12,
        slot: 0,
        valid: 1,
        name: "A real ability".into(),
        ..Default::default()
    };
    let event = net::session::Event::AbilityAdd {
        token: 0,
        flag: 0,
        ability: Box::new(a.clone()),
    };
    let capture = begin_game_event(&p, &event);
    p.abilities.insert(a.id, a);
    p.hud_menus
        .build(&p.abilities, &p.dump.inventory, &p.gear, p.hud_bars());
    end_game_event(&p, capture);
    h.execute("ability=eqoa.abilities.find('4660');assert(eqoa.hotbar.list()[1].slots[1].ability==ability.ref)").unwrap();
    let event = net::session::Event::AbilitySlot {
        token: 0,
        index: 12,
        slot: 1,
    };
    let capture = begin_game_event(&p, &event);
    p.abilities.get_mut(&0x1234).unwrap().slot = 1;
    p.hud_menus
        .build(&p.abilities, &p.dump.inventory, &p.gear, p.hud_bars());
    end_game_event(&p, capture);
    h.execute("assert(eqoa.abilities.find('4660').ref==ability.ref);assert(eqoa.hotbar.list()[1].slots[2].ability==ability.ref)").unwrap();
    native_core::fixture_demand(true);
    p.host_snapshot(None);
    native_core::fixture_demand(false);
    h.execute("assert(eqoa.hotbar.list()[1].slots[2].ability==ability.ref)")
        .unwrap();
    native_events::dispatch(&h).unwrap();
    h.execute("assert(groups==2)").unwrap();
    p.entities.slots.push(Some(net::entity::Entity {
        id: p.self_id32().unwrap(),
        creature: Some(net::entity::Creature::default()),
        ..Default::default()
    }));
    p.host_snapshot(None);
    let event = net::session::Event::State {
        channel: 1,
        data: vec![],
    };
    let capture = begin_game_event(&p, &event);
    p.entities.slots[1]
        .as_mut()
        .unwrap()
        .creature
        .as_mut()
        .unwrap()
        .p263 = 1;
    end_game_event(&p, capture);
    h.execute("assert(eqoa.player.get().fighting==true)")
        .unwrap();
    let event = net::session::Event::State {
        channel: 0,
        data: vec![],
    };
    let capture = begin_game_event(&p, &event);
    p.entities.slots[0] = None;
    end_game_event(&p, capture);
    h.execute("local m=eqoa.group.get().members[1];assert(m.entity==nil and m.position==nil and m.world_id==nil)")
        .unwrap();
    let event = net::session::Event::State {
        channel: 1,
        data: vec![],
    };
    let capture = begin_game_event(&p, &event);
    p.entities.slots[1] = None;
    end_game_event(&p, capture);
    h.execute("assert(eqoa.player.get().fighting==nil)")
        .unwrap();
}

#[test]
fn native_quiescent_metadata_matches_requested_snapshots_in_all_menu_modes() {
    use crate::modhost::api::core as native_core;
    let mut p = ready();
    native_core::manager_demand(false);
    for mode in [0, 1, 7, 13, 30, 33, 34, 36, 60] {
        p.mode = mode;
        native_core::fixture_demand(true);
        let full = p.host_snapshot(None);
        native_core::fixture_demand(false);
        let minimal = p.host_snapshot(None);
        assert_eq!(
            (
                minimal.in_game,
                minimal.start_menu,
                minimal.ui_mode,
                minimal.ui_busy
            ),
            (full.in_game, full.start_menu, full.ui_mode, full.ui_busy),
            "mode {mode}"
        );
    }
}

fn perf_review_walker() -> crate::walker::Walker {
    fn record(kind: u16, children: u32, body: Vec<u8>) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(kind.to_le_bytes());
        out.extend(1i16.to_le_bytes());
        out.extend((body.len() as i32).to_le_bytes());
        out.extend(children.to_le_bytes());
        out.extend(body);
        out
    }
    let tree = record(0x8230, 0, vec![0; 8]);
    let base = record(0x8200, 1, tree);
    let root = record(0x8000, 1, base);
    let mut lib = esf::Library::new();
    let file = lib.add("synthetic-perf-world", esf::Container::parse_records(root));
    let mut world = vi::world::World::load(&lib, file).unwrap();
    world.leaves.push(0);
    world.zones.push(Default::default());
    crate::walker::Walker::arrive(
        world,
        crate::walker::Spawn {
            pos: [0.; 3],
            heading: 0.,
            placing: crate::walker::Placing::AsGiven,
        },
    )
}

#[test]
fn perf_review_m1_motion_tick_and_non_motion_delivery() {
    use crate::modhost::api::core as native_core;
    let mut p = ready();
    native_core::fixture_demand(false);
    let h = Host::new().unwrap();
    let mut w = perf_review_walker();
    p.host_snapshot(Some(&w));
    h.execute("moves=0;eqoa.events.on('player.changed',function() moves=moves+1 end)")
        .unwrap();
    CORE.with(|c| c.borrow_mut().events.clear());
    for i in 1..=120 {
        w.cam.walk.phys.position.x = vi::fpu::F::new(i as f32);
        p.host_snapshot(Some(&w));
    }
    let count = || {
        CORE.with(|c| {
            c.borrow()
                .events
                .iter()
                .filter(|e| e.name == "player.changed")
                .count()
        })
    };
    assert_eq!(count(), 1, "motion must not emit at rendered-frame rate");
    h.execute("assert(eqoa.player.get().position.x==120)")
        .unwrap();
    p.auto_attack = true;
    p.host_snapshot(Some(&w));
    assert_eq!(
        count(),
        2,
        "non-motion changes must not wait for the next tick"
    );
    native_core::iteration(true);
    w.cam.walk.phys.position.x = vi::fpu::F::new(121.);
    p.host_snapshot(Some(&w));
    assert_eq!(count(), 3);
    w.cam.walk.phys.position.x = vi::fpu::F::new(122.);
    p.host_snapshot(Some(&w));
    native_core::iteration(true);
    p.host_snapshot(Some(&w));
    assert_eq!(
        count(),
        4,
        "a stopped player's coalesced final position must flush"
    );
}


#[test]
fn performance_busy_world_perf_review_m3_moving_player_bound() {
    use crate::modhost::api::core as native_core;
    use crate::modhost::perf_alloc::measure;
    let mut p = ready();
    native_core::fixture_demand(false);
    p.entities.slots = (0..200)
        .map(|i| {
            Some(net::entity::Entity {
                id: 0x100 + i,
                creature: Some(net::entity::Creature {
                    name: format!("Creature {i}"),
                    level: 20,
                    ..Default::default()
                }),
                ..Default::default()
            })
        })
        .collect();
    p.group.in_group = true;
    p.group.members = (0..6)
        .map(|i| crate::group::Member {
            id: 0x100 + i,
            name: format!("Group {i}"),
            active: true,
            ..Default::default()
        })
        .collect();
    p.abilities = (0..200)
        .map(|i| {
            (
                i,
                net::dump::Ability {
                    id: i,
                    desc: "Long description. ".repeat(100),
                    ..Default::default()
                },
            )
        })
        .collect();
    let h = Host::new().unwrap();
    let mut w = perf_review_walker();
    p.host_snapshot(Some(&w));
    h.execute("eqoa.events.on('player.changed',function() end)")
        .unwrap();
    super::capture::take_view_builds();
    let (_, elapsed, allocs, bytes) = measure(|| {
        for frame in 1..=300 {
            native_core::iteration(frame % 4 == 0);
            w.cam.walk.phys.position.x = vi::fpu::F::new(ee::mul(frame as f32, 0.5));
            w.cam.walk.committed.position = w.cam.walk.phys.position;
            let snap = p.host_snapshot(Some(&w));
            h.snapshot.set(snap);
        }
    });
    eprintln!(
        "PERF moving subscribed frame_us={:.3} allocations/frame={:.3} bytes/frame={:.1}",
        elapsed.as_secs_f64() * 1e6 / 300.,
        allocs as f64 / 300.,
        bytes as f64 / 300.
    );
    assert_eq!(super::capture::take_view_builds(), 0);
    assert!(allocs <= 300 * 256, "moving path allocated {allocs}");
    assert!(
        bytes <= 300 * 32 * 1024,
        "moving path allocated {bytes} bytes"
    );
    h.execute(
        "assert(eqoa.player.get().position.x==150)",
    )
    .unwrap();
}

#[test]
fn perf_review_l5_target_knowledge_survives_a_missing_roster_record() {
    use crate::modhost::api::core as native_core;
    let mut p = ready();
    native_core::fixture_demand(false);
    let h = Host::new().unwrap();
    h.snapshot.set(p.host_snapshot(None));
    h.execute("seen=0;eqoa.events.on('cooldown.started',function(e) assert(e.data.ability==nil and e.data.ability_id==nil and e.data.display_key==17);seen=seen+1 end)").unwrap();
    let event = net::session::Event::AbilityLockout {
        index: 17,
        token: 0,
        lockout: 1000,
    };
    let capture = begin_game_event(&p, &event);
    end_game_event(&p, capture);
    h.execute("assert(#eqoa.abilities.list()==0)").unwrap();
    CORE.with(|c| {
        let c = c.borrow();
        let edge = c
            .events
            .iter()
            .find(|e| e.name == "cooldown.started")
            .expect("unknown ability retains the observed key");
        assert_eq!(edge.data["display_key"], 17);
        assert_eq!(edge.data["lockout"], 1.);
        assert!(edge.data["ability"].is_null() && edge.data["ability_id"].is_null());
    });

    for lockout in [1000, 2500, 0, 0] {
        let event = net::session::Event::AbilityLockout {
            index: 17,
            token: 0,
            lockout,
        };
        let capture = begin_game_event(&p, &event);
        end_game_event(&p, capture);
    }
    h.snapshot.set(p.host_snapshot(None));
    CORE.with(|c| {
        assert_eq!(
            c.borrow()
                .events
                .iter()
                .filter(|e| e.name.starts_with("cooldown."))
                .count(),
            3
        )
    });
    let event = net::session::Event::AbilityLockout {
        index: 17,
        token: 0,
        lockout: 5000,
    };
    let capture = begin_game_event(&p, &event);
    end_game_event(&p, capture);
    let ability = net::dump::Ability {
        id: 987,
        display_index: 17,
        lockout: 5000,
        valid: 1,
        ..Default::default()
    };
    let event = net::session::Event::AbilityAdd {
        token: 0,
        flag: 0,
        ability: Box::new(ability.clone()),
    };
    let capture = begin_game_event(&p, &event);
    p.abilities.insert(987, ability);
    end_game_event(&p, capture);
    h.execute("assert(eqoa.abilities.find('987')~=nil)")
        .unwrap();
    CORE.with(|c| {
        assert_eq!(
            c.borrow()
                .events
                .iter()
                .filter(|e| e.name.starts_with("cooldown."))
                .count(),
            4,
            "resolving the ability must not duplicate its key-only edge"
        )
    });
    let event = net::session::Event::AbilityLockout {
        index: 17,
        token: 0,
        lockout: 0,
    };
    let capture = begin_game_event(&p, &event);
    p.abilities.get_mut(&987).unwrap().lockout = 0;
    end_game_event(&p, capture);
    h.snapshot.set(p.host_snapshot(None));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(seen==2)").unwrap();
    p.target = 0x7777;
    let event = net::session::Event::TargetInfo {
        disposition: 4,
        b: 0,
        c: 0,
        title: String::new(),
        guild: String::new(),
    };
    let capture = begin_game_event(&p, &event);
    p.target_info = Some(4);
    end_game_event(&p, capture);
    p.host_snapshot(None);
    h.execute("assert(eqoa.target.get()==nil)").unwrap();
    let event = net::session::Event::State {
        channel: 0,
        data: vec![],
    };
    let capture = begin_game_event(&p, &event);
    p.entities.slots = vec![Some(net::entity::Entity {
        id: 0x7777,
        creature: Some(net::entity::Creature {
            level: 20,
            ..Default::default()
        }),
        ..Default::default()
    })];
    end_game_event(&p, capture);
    h.execute("assert(eqoa.target.get().disposition==4)")
        .unwrap();
}

#[test]
fn live_regression_signed_icon_hashes_keep_modern_slots_separate() {
    let mut p = ready();
    let host = Host::new().unwrap();
    for i in 0..5 {
        p.abilities.insert(
            400 + i,
            net::dump::Ability {
                id: 400 + i,
                display_index: i,
                slot: i,
                valid: 1,
                icon_back: 10,
                icon_front: (0x8000_1000u32 + i as u32) as i32 as i64,
                lockout: 480_000,
                name: format!("Signed icon {i}"),
                ..Default::default()
            },
        );
    }
    p.dump.inventory.items.push(net::dump::NetItem {
        quantity: 480,
        charges: 480,
        quick_slot: 0,
        item: net::dump::Item {
            name: "Stackable potion".into(),
            ..Default::default()
        },
        ..Default::default()
    });
    p.hud_menus
        .build(&p.abilities, &p.dump.inventory, &p.gear, p.hud_bars());
    let current = p.host_snapshot(None);
    let mut ability = p.abilities[&400].clone();
    ability.icon_front = (0xfedc_ba98u32 as i32) as i64;
    let event = net::session::Event::AbilityAdd {
        token: 1,
        flag: 0,
        ability: Box::new(ability.clone()),
    };
    let capture = begin_game_event(&p, &event);
    p.abilities.insert(400, ability);
    end_game_event(&p, capture);
    host.snapshot.set(p.host_snapshot(None));
    host.execute("assert(eqoa.abilities.find('400').icon_foreground==0xfedcba98)")
        .unwrap();
}

#[test]
fn gate_group_excludes_player_and_keeps_inactive_members_unpositioned() {
    let mut p = ready();
    p.session.self_id = Some(0x100);
    p.group.in_group = true;
    p.group.members = vec![
        crate::group::Member {
            id: 0x100,
            name: "Self".into(),
            active: true,
            ..Default::default()
        },
        crate::group::Member {
            id: 0x200,
            name: "Other".into(),
            active: true,
            pos: [1., 2., 3.],
            ..Default::default()
        },
        crate::group::Member {
            id: 0x300,
            name: "Inactive".into(),
            active: false,
            ..Default::default()
        },
    ];
    p.host_snapshot(None);
    let host = Host::new().unwrap();
    host.execute("local m=eqoa.group.get().members;assert(#m==2 and m[1].id==0x200 and m[2].id==0x300);assert(m[1].position.x==1);assert(m[2].position==nil and not m[2].active);assert(eqoa.player.get().position==nil)").unwrap();
    p.group.in_group = false;
    super::capture::updates::inactive();
    p.host_snapshot(None);
    host.execute("assert(#eqoa.group.get().members==0)")
        .unwrap();
}
#[test]
fn mod_hud_visibility_tracks_live_menu_map_loading_and_hide_ui() {
    use crate::modhost::ui::hud_layout::hud_element_visible as visible;
    let mut p = ready();
    crate::hideui::show();
    p.mode = 0;
    begin_iteration(&mut p, false);
    assert!(visible("target") && visible("plain_play"));
    p.mode = 13;
    begin_iteration(&mut p, false);
    assert!(
        !visible("target") && !visible("group") && !visible("health"),
        "menu hides mod HUD"
    );
    p.mode = 0;
    p.map.open = true;
    begin_iteration(&mut p, false);
    assert!(
        !visible("target") && !visible("plain_play"),
        "full map hides mod HUD"
    );
    p.map.open = false;
    begin_iteration(&mut p, false);
    assert!(visible("target"), "plain play control");
    crate::hideui::toggle();
    assert!(!visible("target") && !visible("plain_play"));
    crate::hideui::show();
    p.hud = None;
    begin_iteration(&mut p, false);
    assert!(!visible("target"), "no HUD during loading");
}
#[test]
fn live_pet_layout_follows_group_raid_and_native_effect_strip() {
    use crate::modhost::ui::hud_layout::get_hud_state;
    let mut p = ready();
    p.mode = 0;
    p.pet_id = 42;
    p.group.in_group = true;
    for members in [1, 2, 4] {
        p.group.members = vec![crate::group::Member::default(); members];
        begin_iteration(&mut p, false);
        let state = get_hud_state();
        assert_eq!(state.pet_y, 93 + (members as i32 - 1) * 48);
        assert_eq!(state.pet_h, 46, "native panel without effects");
    }
    assert!(crate::settings::pet_effects());
    p.session.pet_effects_at = p.session.now();
    p.session.pet_effects = vec![net::session::PetEffect {
        icon: 1,
        left_ms: 60_000,
        name: "Pet buff".into(),
    }];
    begin_iteration(&mut p, false);
    assert_eq!(
        get_hud_state().pet_h,
        68,
        "48px native offset plus 20px effects row"
    );
    for members in [1, 12, 50] {
        p.group.raid = vec![net::session::RaidMember::default(); members];
        begin_iteration(&mut p, false);
        let native = crate::raidlist::Fit::under(members, crate::raidlist::PET_H + 20);
        assert_eq!(get_hud_state().pet_y, native.bounds([20, 93])[3] + 2);
        assert_eq!(get_hud_state().pet_h, 68);
    }
    p.pet_id = u32::MAX;
    begin_iteration(&mut p, false);
    assert_eq!(get_hud_state().pet_h, 0, "no phantom pet rectangle");
    let native = crate::raidlist::Fit::under(50, 0);
    assert_eq!(get_hud_state().pet_y, native.bounds([20, 93])[3] + 2);
}
#[test]
fn addon_actions_use_live_camera_assist_and_summary_overlay_gates() {
    use crate::modhost::api::actions;
    let mut p = ready();
    actions::clear_actions();
    // The native transport counts attempts on a deliberately lost scratch
    // connection; this observes the real Assist -> DoAction -> send path.
    p.session.conn = Some(usize::MAX);
    assert!(p.session.game_conn().is_none());
    for (mode, sends) in [(38, 1), (13, 0), (0, 1)] {
        p.mode = mode;
        let before = p.session.sends_lost;
        assert!(actions::queue_assist());
        begin_iteration(&mut p, true);
        assert_eq!(
            p.session.sends_lost - before,
            sends,
            "assist dispatch in mode {mode}"
        );
    }
    for case in 0..7 {
        p.mode = 0;
        p.map.open = false;
        crate::modhost::ui::input::reset_input_state();
        p.search.open = false;
        p.typing = None;
        p.death = None;
        match case {
            0 => p.mode = 13,
            1 => p.map.open = true,
            2 => crate::modhost::ui::input::testing_text_capture(true),
            3 => p.search.open = true,
            4 => p.typing = Some(String::new()),
            5 => p.death = Some(crate::death::DeathCam::new([0.; 3], [0., 0., 1.], [0.; 3])),
            _ => {}
        }
        let mode = p.mode;
        assert!(actions::queue_open_summary());
        begin_iteration(&mut p, true);
        assert_eq!(
            p.mode,
            if case == 6 { 12 } else { mode },
            "Summary overlay case {case}"
        );
    }
    actions::clear_actions();
    crate::modhost::api::broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    CORE.with(|c| c.borrow_mut().view.in_world = true);
    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        local auto_id, e_g = eqoa.actions.assist()
        assert(auto_id ~= nil and e_g == nil)
        queued = { auto_id }
        eqoa.input.bind({ id = 'a', label = 'A', default_key = "9" }, function()
            local id, e = eqoa.actions.assist()
            last_id, last_err = id, e
            if id then queued[#queued + 1] = id end
        end)
    "#,
    )
    .unwrap();
    for _ in 0..31 {
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        crate::modhost::api::events::dispatch(&host).unwrap();
        host.execute("assert(last_id ~= nil and last_err == nil)").unwrap();
    }
    CORE.with(|c| {
        c.borrow_mut().emit(
            "input.key",
            serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
        )
    });
    crate::modhost::api::events::dispatch(&host).unwrap();
    host.execute("assert(last_id == nil and last_err.code == 'busy' and #queued == 32)")
        .unwrap();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    let before = p.session.sends_lost;
    begin_iteration(&mut p, true);
    assert_eq!(
        p.session.sends_lost - before,
        8,
        "broker burst dispatches at most 8 actions on the first 30 Hz tick"
    );
    for tick in 1..25 {
        let prev = p.session.sends_lost;
        begin_iteration(&mut p, true);
        assert_eq!(
            p.session.sends_lost - prev,
            1,
            "tick {tick} refills and dispatches 1 assist"
        );
    }
    assert_eq!(
        p.session.sends_lost - before,
        32,
        "all 32 queued assists dispatch exactly once over the following ticks"
    );
    begin_iteration(&mut p, true);
    assert_eq!(
        p.session.sends_lost - before,
        32,
        "no 33rd send after all 32 queued assists drained"
    );
    crate::modhost::api::broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn assist_emits_dispatch_and_server_phases_via_play() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::core::CORE;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    CORE.with(|c| c.borrow_mut().view.in_world = true);

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e)
            results[#results + 1] = {
                match_req = (e.data.request_id == req),
                kind = e.data.kind,
                phase = e.data.phase,
                state = e.data.state,
                ok = e.data.ok,
                code = e.data.code,
            }
        end)
        eqoa.input.bind({ id = "a", label = "Assist", default_key = "9" }, function()
            req, req_err = eqoa.actions.assist()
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
        native_events::dispatch(&host).unwrap();
    };
    press_k();
    host.execute("assert(req ~= nil and req_err == nil)").unwrap();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    // Non-game frame does NOT advance broker
    begin_iteration(&mut p, false);
    native_events::dispatch(&host).unwrap();
    host.execute("assert(#results == 0)").unwrap();

    // 30 Hz game_step dispatches Assist and emits `dispatch` phase
    begin_iteration(&mut p, true);
    native_events::dispatch(&host).unwrap();
    host.execute(
        r#"
        assert(#results == 1 and results[1].match_req)
        assert(results[1].phase == "dispatch" and results[1].state == "dispatched" and results[1].ok == nil) -- No ok before the outcome
        local st = assert(eqoa.actions.status(req))
        assert(st.request_id == req and st.state == "dispatched")
    "#,
    )
    .unwrap();

    // Server reply Event::Assist(42) resolves `server` phase -> completed
    let ev = net::session::Event::Assist(42);
    let cap = begin_game_event(&p, &ev);
    end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    host.execute(
        r#"
        assert(#results == 2 and results[2].match_req)
        assert(results[2].phase == "server" and results[2].state == "completed" and results[2].ok == true)
        local st = assert(eqoa.actions.status(req))
        assert(st.state == "completed" and st.ok == true)
    "#,
    )
    .unwrap();

    // Second assist refused by server (u32::MAX)
    press_k();
    begin_iteration(&mut p, true);
    let refuse = net::session::Event::Assist(u32::MAX);
    let cap2 = begin_game_event(&p, &refuse);
    end_game_event(&p, cap2);
    native_events::dispatch(&host).unwrap();
    host.execute(
        r#"
        assert(#results == 4 and results[4].phase == "server" and results[4].state == "refused" and results[4].ok == false)
    "#,
    )
    .unwrap();

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn non_item_target_cycle_interact_attack_cast_hotbar_move() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::core::CORE;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();

    let mut p = ready();
    CORE.with(|c| c.borrow_mut().view.in_world = true);
    p.session.conn = Some(usize::MAX);
    p.stats.stat[9] = 100;
    p.stats.stat[10] = 100;
    p.self_at = Some(([0.0, 0.0, 0.0], None));
    let world = p.player.world as i8;
    let self_id = p.self_id32().unwrap_or(1);

    // Self player in slot 0, attackable hostile creature in slot 1, corpse in slot 2
    p.entities.slots[0] = Some(net::entity::Entity {
        id: self_id,
        world,
        kind: net::entity::TYPE_CREATURE,
        pos: [0.0, 0.0, 0.0],
        actor_pos: [0.0, 0.0, 0.0],
        p18: 1,
        p19: 255,
        creature: Some(net::entity::Creature {
            name: "PlayerOne".into(),
            p256: 2,
            ..Default::default()
        }),
        ..Default::default()
    });
    p.entities.slots[1] = Some(net::entity::Entity {
        id: 200,
        world,
        kind: net::entity::TYPE_CREATURE,
        pos: [0.0, 0.0, -5.0],
        actor_pos: [0.0, 0.0, -5.0],
        p18: 1,
        p19: 255,
        creature: Some(net::entity::Creature {
            name: "Gnoll Pup".into(),
            p256: 1,
            ..Default::default()
        }),
        ..Default::default()
    });
    p.entities.slots[2] = Some(net::entity::Entity {
        id: 300,
        world,
        kind: net::entity::TYPE_CREATURE,
        pos: [0.0, 0.0, -6.0],
        actor_pos: [0.0, 0.0, -6.0],
        p18: 3, // selectable + corpse
        p19: 0,
        creature: Some(net::entity::Creature {
            name: "Gnoll Corpse".into(),
            p256: 1,
            ..Default::default()
        }),
        ..Default::default()
    });

    p.abilities.insert(
        501,
        net::dump::Ability {
            id: 501,
            display_index: 1,
            valid: 1,
            slot: 0,
            lockout: 0,
            range: 20.0,
            power_cost: 25,
            scope: 1,
            name: "Frost Bolt".into(),
            ..Default::default()
        },
    );
    p.abilities.insert(
        502,
        net::dump::Ability {
            id: 502,
            display_index: 2,
            valid: 1,
            slot: 1,
            lockout: 5000, // on cooldown
            range: 20.0,
            power_cost: 10,
            scope: 1,
            name: "Fire Bolt".into(),
            ..Default::default()
        },
    );
    p.hud_menus.defs[0].count = 5;
    p.hud_menus.defs[0].entries[0] = crate::hudmenu::Entry {
        icon_back: -1, art: -1, icon2: 10,
        x08: 0,
        msg: 0x0806_0000,
        id: 501,
        count: -1,
    };

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e)
            results[#results + 1] = e.data
        end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_req, last_err = next_fn()
        end)
    "#,
    )
    .unwrap();

    let run_lua = |p: &mut Play, code: &str| {
        host.execute(code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
        begin_iteration(p, true);
        native_events::dispatch(&host).unwrap();
    };

    // target(200) -> sets p.target == 200
    run_lua(&mut p, "next_fn = function() return eqoa.actions.target(200) end");
    assert_eq!(p.target, 200);
    // cycle_target("corpse") -> cycles to corpse 300
    run_lua(&mut p, "next_fn = function() return eqoa.actions.cycle_target('corpse') end");
    assert_eq!(p.target, 300);
    // target(200) + interact() + attack(true)
    run_lua(&mut p, "next_fn = function() return eqoa.actions.target(200) end");
    run_lua(&mut p, "next_fn = function() return eqoa.actions.interact() end");
    p.options.auto_attack = 1;
    run_lua(&mut p, "next_fn = function() return eqoa.actions.attack(true) end");
    assert!(p.auto_attack, "attack(true) enables auto_attack");

    // cast ready ability 501 -> succeeds; cast locked ability 502 -> refused busy
    let sends_before_cast = p.session.sends_lost;
    run_lua(&mut p, "next_fn = function() return eqoa.actions.cast(501) end");
    assert!(
        p.session.sends_lost > sends_before_cast,
        "cast 501 must dispatch 0x0032"
    );
    host.execute("assert(results[#results].ok == true and results[#results].kind == 'cast')")
        .unwrap();

    run_lua(&mut p, "next_fn = function() return eqoa.actions.cast(502) end");
    host.execute(
        "assert(results[#results].ok == false and results[#results].code == 'busy')",
    )
    .unwrap();

    // Out-of-range check via ee::* distance math
    p.entities.slots[1].as_mut().unwrap().actor_pos = [100.0, 0.0, 0.0];
    run_lua(&mut p, "next_fn = function() return eqoa.actions.cast('Frost Bolt') end");
    host.execute(
        "assert(results[#results].ok == false and results[#results].reason == 'target is out of range')",
    )
    .unwrap();
    p.entities.slots[1].as_mut().unwrap().actor_pos = [0.0, 0.0, -5.0];

    // use_hotbar(1) dispatches slot 1; use_hotbar(4) refuses empty slot
    let sends_before_hb = p.session.sends_lost;
    run_lua(&mut p, "next_fn = function() return eqoa.actions.use_hotbar(1) end");
    assert!(p.session.sends_lost > sends_before_hb);
    run_lua(&mut p, "next_fn = function() return eqoa.actions.use_hotbar(4) end");
    host.execute(
        "assert(results[#results].ok == false and results[#results].code == 'not_found')",
    )
    .unwrap();

    // autorun, follow self refused, follow creature refused, stop clears all
    run_lua(&mut p, "next_fn = function() return eqoa.actions.autorun(true) end");
    assert!(p.autorun);
    run_lua(&mut p, &format!("next_fn = function() return eqoa.actions.follow({self_id}) end"));
    host.execute("assert(results[#results].ok == false and results[#results].code == 'invalid_argument')").unwrap();
    run_lua(&mut p, "next_fn = function() return eqoa.actions.stop() end");
    assert!(!p.autorun && !p.auto_attack && !p.following);

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn non_item_chat_command_windows_weapon_sets_and_spellbook() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::core::CORE;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();

    let mut p = ready();
    CORE.with(|c| c.borrow_mut().view.in_world = true);
    p.session.conn = Some(usize::MAX);
    p.gear.set(0, "Main".into(), 77, u32::MAX);
    p.abilities.insert(
        601,
        net::dump::Ability {
            id: 601,
            display_index: 3,
            valid: 1,
            slot: -1,
            name: "Heal".into(),
            ..Default::default()
        },
    );
    p.abilities.insert(
        602,
        net::dump::Ability {
            id: 602,
            display_index: 5,
            valid: 1,
            slot: 2,
            name: "Bolt".into(),
            ..Default::default()
        },
    );

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        -- Verify capabilities & non-yet reasons
        local cam = eqoa.capabilities.get("eqoa.actions.set_camera")
        assert(cam and cam.status == "supported")
        local drop_q = eqoa.capabilities.get("eqoa.actions.drop_quest")
        assert(drop_q and drop_q.status == "supported") -- it asks the player first
        local dest = eqoa.capabilities.get("eqoa.actions.destroy")
        assert(dest and dest.status == "supported") -- it asks the player first

        results = {}
        eqoa.events.on("action.result", function(e)
            results[#results + 1] = e.data
        end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_req, last_err = next_fn()
        end)
    "#,
    )
    .unwrap();

    let run_lua = |p: &mut Play, code: &str| {
        host.execute(code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
        begin_iteration(p, true);
        native_events::dispatch(&host).unwrap();
    };

    // Synthetic report guard via chat and command -> refused permission_denied
    run_lua(&mut p, "next_fn = function() return eqoa.actions.batch({{kind='chat', text='/bug fake'}}) end");
    host.execute("assert(last_req == nil and last_err.code == 'permission_denied')").unwrap();
    run_lua(&mut p, "next_fn = function() return eqoa.actions.batch({{kind='chat', text='/tell Alice #bug'}}) end");
    host.execute("assert(last_req == nil and last_err.code == 'permission_denied')").unwrap();
    run_lua(&mut p, "next_fn = function() return eqoa.actions.command('bug') end");
    host.execute("assert(last_req == nil and last_err.code == 'permission_denied')").unwrap();
    let sends_before = p.session.sends_lost;
    run_lua(&mut p, "next_fn = function() return eqoa.actions.batch({{kind='chat', text='/say hello world'}}) end");
    assert!(p.session.sends_lost > sends_before);

    // open_window("summary") opens mode 12, then refuses second window while mode != 0
    run_lua(&mut p, "next_fn = function() return eqoa.actions.open_window('summary') end");
    assert_eq!(p.mode, 12);
    run_lua(&mut p, "next_fn = function() return eqoa.actions.open_window('spellbook') end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'not_ready')").unwrap();
    p.mode = 0;
    run_lua(&mut p, "next_fn = function() return eqoa.actions.open_window('spellbook') end");
    assert_eq!(p.mode, 5);
    p.mode = 0;

    // use_weapon_set(1) selects set 0; save_weapon_set without equipped weapon refuses
    run_lua(&mut p, "next_fn = function() return eqoa.actions.use_weapon_set(1) end");
    assert_eq!(p.hud_menus.menus[3].sel, 0);
    run_lua(&mut p, "next_fn = function() return eqoa.actions.save_weapon_set(1, 'Main') end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'not_ready')").unwrap();

    // assign_ability, unmemorize_ability, unmemorize_all, arrange_ability -> server replies
    run_lua(&mut p, "next_fn = function() return eqoa.actions.assign_ability(1, 601) end");
    host.execute("assert(results[#results].phase == 'dispatch' and results[#results].state == 'dispatched')").unwrap();
    let ev_slot = net::session::Event::AbilitySlot { token: 1, index: 3, slot: 0 };
    let cap = begin_game_event(&p, &ev_slot);
    end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed' and results[#results].ok == true)").unwrap();

    run_lua(&mut p, "next_fn = function() return eqoa.actions.unmemorize_ability(3) end");
    let ev_unmem = net::session::Event::AbilitySlot { token: 2, index: 5, slot: 2 };
    let cap = begin_game_event(&p, &ev_unmem);
    end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed')").unwrap();

    run_lua(&mut p, "next_fn = function() return eqoa.actions.arrange_ability(601, 602) end");
    let ev_move = net::session::Event::AbilityMoveIndex { token: 3, from: 3, to: 5 };
    let cap = begin_game_event(&p, &ev_move);
    end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed')").unwrap();

    run_lua(&mut p, "next_fn = function() return eqoa.actions.unmemorize_all() end");
    let ev_clear = net::session::Event::AbilityClearBar { token: 4 };
    let cap = begin_game_event(&p, &ev_clear);
    end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed')").unwrap();

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}


#[test]
fn map_state_comes_from_play_and_changed_event_has_negative_control() {
    let mut p = ready();
    p.map = crate::map::testing::up((640, 448));
    let h = Host::new().unwrap();
    h.execute("maps=0;eqoa.events.on('map.changed',function(e) maps=maps+1;last=e.data.after end)")
        .unwrap();
    let view = p.native_view(None);
    CORE.with(|c| c.borrow_mut().publish(view));
    native_events::dispatch(&h).unwrap();
    h.execute("local m=assert(eqoa.map.get());assert(m.world_id==0 and m.revision>0);assert(m.bounds.x_min==2000 and m.bounds.z_max==34000);assert(m.waypoint==nil);assert(maps==1)").unwrap();
    let view = p.native_view(None);
    CORE.with(|c| c.borrow_mut().publish(view));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(maps==1)").unwrap();
    p.map = crate::map::Map::default();
    let view = p.native_view(None);
    CORE.with(|c| c.borrow_mut().publish(view));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(maps==2 and last.bounds==nil)").unwrap();
    CORE.with(|c| c.borrow_mut().reset("test"));
    h.execute("local m,e=eqoa.map.get();assert(m==nil and e.code=='not_in_world')")
        .unwrap();
}

#[test]
fn map_markers_use_native_quest_cache_and_filter_other_worlds() {
    let mut p = ready();
    p.map.quests.set(&[
        net::session::QuestMark {
            kind: 1,
            world: 0,
            x: 123.0,
            z: 456.0,
            npc: "Quest giver".into(),
            quests: vec![],
        },
        net::session::QuestMark {
            kind: 2,
            world: 1,
            x: 10.0,
            z: 20.0,
            npc: "Other world".into(),
            quests: vec![],
        },
    ]);
    p.map = crate::map::testing::up((640, 448));
    // Restoring native quests after replacing the map with its calibrated fixture.
    p.map.quests.set(&[
        net::session::QuestMark {
            kind: 1,
            world: 0,
            x: 123.0,
            z: 456.0,
            npc: "Quest giver".into(),
            quests: vec![],
        },
        net::session::QuestMark {
            kind: 2,
            world: 1,
            x: 10.0,
            z: 20.0,
            npc: "Other world".into(),
            quests: vec![],
        },
    ]);
    p.map.community.marks.push(crate::map::community::Mark {
        id: 5,
        world: 0,
        at: [71.0, 72.0],
        name: "Community camp".into(),
        note: "Native cache".into(),
        kind: crate::map::community::Kind::Camp,
    });
    p.map
        .set_group_waypoint(crate::map::group_waypoint::GroupMark {
            world: 0,
            at: [81.0, 82.0],
            from: "Group leader".into(),
        });
    assert!(p.map.click([320.0, 224.0], false));
    let h = Host::new().unwrap();
    let view = p.native_view(None);
    CORE.with(|c| c.borrow_mut().publish(view));
    h.execute(r#"
        local marks=assert(eqoa.map.markers(0));local quest=false;local camp=false;local town=false;local coach=false;local community=false;local waypoint=false;local group=false
        for _,m in ipairs(marks) do
            assert(m.name~='Other world')
            if m.kind=='quest' then quest=m.name=='Quest giver' and m.x==123 and m.z==456 end
            if m.kind=='camp' then camp=m.level_min~=nil and m.level_max~=nil end
            town=town or m.kind=='town';coach=coach or m.kind=='coach'
            community=community or m.kind=='community' and m.name=='Community camp' and m.label=='Native cache'
            waypoint=waypoint or m.kind=='waypoint'
            group=group or m.kind=='group_waypoint' and m.name=='Group leader' and m.x==81
            assert(not pcall(function() m.x=0 end))
        end
        assert(quest and camp and town and coach and community and waypoint and group)
        for _,m in ipairs(eqoa.map.markers(1)) do assert(m.name~='Quest giver') end
        local m,e=eqoa.map.markers('bad');assert(m==nil and e.code=='invalid_argument')
    "#).unwrap();
}

#[test]
fn map_view_projects_native_player_scale_and_rejects_pregame() {
    let mut p = Play::ui_fixture();
    p.map.mini.up = true;
    p.map.mini.scale = 6.0;
    p.map.mini.frame_px = [474.0, 50.0, 586.0, 162.0];
    let mut walker = perf_review_walker();
    walker.cam.walk.phys.position.x.0 = 100.0;
    walker.cam.walk.phys.position.y.0 = 50.0;
    walker.cam.walk.phys.position.z.0 = 200.0;
    let h = Host::new().unwrap();
    p.host_snapshot(Some(&walker));
    h.execute("v=assert(eqoa.map.view{size=200});local x,y,inside=v.project(268,200);assert(math.abs(x-150)<0.01 and math.abs(y-100)<0.01 and inside);local x,z=v.unproject(100,100);assert(math.abs(x-100)<0.01 and math.abs(z-200)<0.01);local _,_,inside=v.project(99999,200);assert(not inside);local bad,e=eqoa.map.view{center={x=0,z=0}};assert(bad==nil and e.code=='invalid_argument')").unwrap();
    h.execute("local x,z=v.unproject(180,180);local _,_,inside=v.project(x,z);assert(not inside,'square corner is outside the visible circle')").unwrap();
    CORE.with(|c| c.borrow_mut().reset("test"));
    h.execute("local v,e=eqoa.map.view{};assert(v==nil and e.code=='not_in_world')")
        .unwrap();
}

#[test]
fn live_map_refreshes_waypoints_markers_projection_and_window() {
    let mut p = Play::ui_fixture();
    p.map = crate::map::testing::up((640, 448));
    p.map.open = false;
    p.map.mini.up = true;
    p.map.mini.scale = 6.0;
    let mut w = perf_review_walker();
    w.cam.walk.phys.position.x.0 = 100.0;
    w.cam.walk.phys.position.z.0 = 200.0;
    let h = Host::new().unwrap();
    h.execute("changes=0;eqoa.events.on('map.changed',function() changes=changes+1 end)")
        .unwrap();
    capture::updates::refresh(&p, Some(&w));
    native_events::dispatch(&h).unwrap();
    h.execute(
        "v=assert(eqoa.map.view{size=200});revision=eqoa.map.get().revision;assert(changes==1)",
    )
    .unwrap();
    p.map
        .set_group_waypoint(crate::map::group_waypoint::GroupMark {
            world: 0,
            at: [81., 82.],
            from: "Leader".into(),
        });
    p.map.quests.set(&[net::session::QuestMark {
        kind: 1,
        world: 0,
        x: 12.,
        z: 34.,
        npc: "Live quest".into(),
        quests: vec![],
    }]);
    p.map.mini.scale = 12.0;
    w.cam.walk.phys.position.x.0 = 500.0;
    crate::modhost::ui::hud_layout::set_window_size(1920, 1080);
    capture::updates::refresh(&p, Some(&w));
    native_events::dispatch(&h).unwrap();
    h.execute("local x,z=v.unproject(100,100);assert(math.abs(x-500)<0.01 and math.abs(z-200)<0.01);local found=false;for _,m in ipairs(eqoa.map.markers(0)) do found=found or m.name=='Live quest' end;assert(found)").unwrap();
    h.execute("local x,y=v.project(836,200);assert(math.abs(x-150)<0.01 and math.abs(y-100)<0.01,'live zoom uses the new scale')").unwrap();
    let before = CORE.with(|c| c.borrow().view.minimap.unwrap());
    assert_eq!(before.window, (1920, 1080));
    crate::settings::save_hud_layout("minimap r -30 t 20\n");
    crate::hudlayout::testing_reset();
    capture::updates::refresh(&p, Some(&w));
    let after = CORE.with(|c| c.borrow().view.minimap.unwrap());
    assert_ne!(
        before.outer, after.outer,
        "Move HUD updates the live capture UV rectangle"
    );
    crate::settings::save_hud_layout("");
    crate::hudlayout::testing_reset();
    p.map.open = true;
    assert!(p.map.click([320., 224.], false));
    p.map.open = false;
    capture::updates::refresh(&p, Some(&w));
    native_events::dispatch(&h).unwrap();
    h.execute(
        "assert(eqoa.map.get().waypoint~=nil and eqoa.map.get().revision>revision);before=changes",
    )
    .unwrap();
    capture::updates::refresh(&p, Some(&w));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(changes==before)").unwrap();
    crate::modhost::ui::hud_layout::set_window_size(640, 448);
}

#[test]
fn guide_follows_live_entity_and_lost_is_owner_scoped() {
    let mut p = Play::ui_fixture();
    let h = Host::new().unwrap();
    let other = Host::new().unwrap();
    capture::updates::refresh(&p, None);
    h.execute("lost=0;eqoa.events.on('guide.lost',function(e) lost=lost+1;assert(e.data.entity_id==2002) end);assert(eqoa.map.set_guide{world_id=0,entity_id=2002,dots={{x=10,z=20}},label='snake'})").unwrap();
    other
        .execute("lost=0;eqoa.events.on('guide.lost',function() lost=lost+1 end)")
        .unwrap();
    p.entities.slots[1].as_mut().unwrap().pos = [300.0, 0.0, 400.0];
    capture::updates::capture(&p, &capture::updates::Kind::Entity(1), None);
    capture::updates::refresh(&p, None);
    assert_eq!(
        crate::modhost::api::guides::target_for(
            crate::modhost::api::events::bus(&h.lua)
                .borrow()
                .vm
        ),
        Some([300.0, 400.0])
    );
    native_events::dispatch(&h).unwrap();
    h.execute("assert(lost==0)").unwrap();
    p.entities.slots[1] = None;
    capture::updates::capture(&p, &capture::updates::Kind::Entity(1), None);
    capture::updates::refresh(&p, None);
    native_events::dispatch(&h).unwrap();
    native_events::dispatch(&other).unwrap();
    h.execute("assert(lost==1);assert(eqoa.map.clear_guide())")
        .unwrap();
    other.execute("assert(lost==0)").unwrap();
}

#[test]
fn point_guide_rejects_bad_coordinates_and_ends_on_world_loss() {
    let mut p = Play::ui_fixture();
    let h = Host::new().unwrap();
    p.host_snapshot(None);
    h.execute("lost=false;eqoa.events.on('guide.lost',function(e) assert(e.data.reason=='world_left');lost=true end);local v,e=eqoa.map.set_guide{world_id=0,x=0/0,z=0};assert(v==nil and e.code=='invalid_argument');assert(eqoa.map.set_guide{world_id=0,x=1,z=2})").unwrap();
    p.quit = true;
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute("assert(lost)").unwrap();
    assert_eq!(crate::modhost::api::guides::guide_count(), 0);
}

#[test]
fn addon_input_and_render_continue_over_map_but_not_chat_or_search() {
    let mut p = ready();
    p.map.open = true;
    assert!(
        crate::modhost::is_plain_play(Some(&mut p)),
        "open map permits mod key/text route"
    );
    assert!(p.map.open, "eligibility must not close native map");
    p.search.open = true;
    assert!(!crate::modhost::is_plain_play(Some(&mut p)));
    p.search.open = false;
    p.mode = 2;
    assert!(
        !crate::modhost::is_plain_play(Some(&mut p)),
        "chat mode blocks mod input"
    );
    p.mode = 0;
    let h = Host::new().unwrap();
    let view = p.native_view(None);
    CORE.with(|c| c.borrow_mut().publish(view));
    h.execute("rendered=0;assert(eqoa.events.on('render',function() rendered=rendered+1 end));assert(eqoa.input.capture_text(true))").unwrap();
    native_events::render(&h).unwrap();
    h.execute("assert(rendered==1);assert(eqoa.input.capture_text(false))")
        .unwrap();
}
#[test]
fn entity_journal_flags_are_protocol_values_and_corpse_delta_is_not_hp() {
    let mut p = Play::ui_fixture();
    let e = p.entities.slots[1].as_mut().unwrap();
    e.kind = net::entity::TYPE_CREATURE;
    e.p19 = 0;
    e.world = 0;
    e.p18 = 0;
    e.creature.as_mut().unwrap().p255 = 0;
    p.entities.slots[2] = Some(net::entity::Entity {
        id: 3003,
        world: 1,
        ..Default::default()
    });
    let h = Host::new().unwrap();
    let view = p.native_view(None);
    CORE.with(|c| c.borrow_mut().publish(view));
    h.execute("local e=eqoa.entities.find(2002);assert(e.world_id==0 and e.is_creature and not e.corpse and e.search_flags==0 and e.name=='Moss Snake' and e.level==15);local e=eqoa.entities.find(3003);assert(e.world_id==1 and not e.is_creature and not e.corpse and e.search_flags==nil);changed=false;eqoa.events.on('entity.changed',function(e) if e.data.after.id==2002 then changed=e.data.after.corpse and e.data.after.search_flags==7 end end)").unwrap();
    let event = net::session::Event::State {
        channel: 1,
        data: vec![],
    };
    let change = begin_game_event(&p, &event);
    let e = p.entities.slots[1].as_mut().unwrap();
    e.p18 |= 2;
    e.creature.as_mut().unwrap().p255 = 7;
    end_game_event(&p, change);
    native_events::dispatch(&h).unwrap();
    h.execute("assert(changed);changed=false;assert(eqoa.entities.find(2002).corpse)")
        .unwrap();
    let change = begin_game_event(&p, &event);
    end_game_event(&p, change);
    native_events::dispatch(&h).unwrap();
    h.execute("assert(not changed)").unwrap();
}

#[test]
fn entity_dots_are_plain_columns_of_the_creatures_the_native_minimap_draws() {
    use crate::modhost::api::core::{CORE, Core};
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let h = Host::new().unwrap();
    h.execute("local d,e=eqoa.entities.dots();assert(d==nil and e.code=='not_in_world','dots need a loaded world')")
        .unwrap();
    let mut p = Play::ui_fixture();
    let creature = |id: u32, name: &str, p19: u8, at: [f32; 3]| net::entity::Entity {
        id,
        kind: net::entity::TYPE_CREATURE,
        p19,
        pos: at,
        creature: Some(net::entity::Creature {
            name: name.into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut live = creature(2002, "Moss Snake", 180, [10.0, 0.0, 20.0]);
    live.actor_pos = [11.0, 0.0, 21.0];
    p.entities.slots[1] = Some(live);
    let mut corpse = creature(3003, "Someone", 180, [1.0, 0.0, 1.0]);
    corpse.p18 = 2;
    p.entities.slots[2] = Some(corpse);
    p.entities.slots[3] = Some(creature(3004, "Inactive", 0, [2.0, 0.0, 2.0]));
    p.entities.slots[4] = Some(creature(3005, "   ", 180, [3.0, 0.0, 3.0]));
    p.entities.slots[5] = Some(net::entity::Entity {
        id: 3006,
        p19: 180,
        pos: [4.0, 0.0, 4.0],
        creature: Some(net::entity::Creature {
            name: "Rock".into(),
            ..Default::default()
        }),
        ..Default::default()
    });
    p.entities.slots[6] = Some(creature(3007, "Bat", 90, [30.0, 0.0, 40.0]));
    let mut view = p.native_view(None);
    view.minimap = Some(crate::modhost::api::map_views::Projection {
        center: [0.0, 0.0],
        scale: 1.0,
        outer: [0.0, 0.0, 100.0, 100.0],
        inner: [0.0, 0.0, 100.0, 100.0],
        window: (100, 100),
    });
    CORE.with(|c| c.borrow_mut().publish(view));
    h.execute(
        r#"
        local d = eqoa.entities.dots()
        assert(#d.ids == 2, 'a dot per drawn creature only: live ones, not corpses, unnamed or scenery')
        assert(d.ids[1] == 2002 and d.xs[1] == 11.0 and d.zs[1] == 21.0, 'the place its dot is drawn')
        local q = {x=68.32,y=79.52,scale_x=1,scale_y=1,center_x=56,center_y=56,radius=50,reach=4}
        local picked = eqoa.entities.pick_dot(q)
        assert(picked.id == 2002 and picked.world_x == 11 and picked.world_z == 21, 'pick current dot with native projection')
        q.exclude = {2002}
        assert(eqoa.entities.pick_dot(q) == nil, 'excluded dots cannot be picked')
        q.exclude = {}; q.x = 0; q.y = 0
        assert(eqoa.entities.pick_dot(q) == nil, 'nothing outside hit radius')
        q.scale_x = 0
        local bad, err = eqoa.entities.pick_dot(q)
        assert(bad == nil and err.code == 'invalid_argument')
        assert(d.ids[2] == 3007 and d.xs[2] == 30.0 and d.zs[2] == 40.0, 'the place it stands when it has no actor place')
        assert(getmetatable(d) == nil and getmetatable(d.ids) == nil, 'bare values, not guarded records')
        d.ids[1] = 1
        assert(eqoa.entities.dots().ids[1] == 2002, 'a caller edits only its own columns')
    "#,
    )
    .unwrap();
    // The target shows its dot even at no health; a move is read where it is now, a despawn is gone.
    p.target = 3004;
    let view = p.native_view(None);
    CORE.with(|c| c.borrow_mut().publish(view));
    let e = p.entities.slots[1].as_mut().unwrap();
    e.actor_pos = [0.0; 3];
    e.pos = [50.0, 0.0, 60.0];
    p.entities.slots[6] = None;
    // Motion can advance without rebuilding the frozen entity snapshot. The per-frame
    // refresh must update the compact dots even while that snapshot is reused.
    capture::updates::refresh(&p, None);
    h.execute(
        r#"
        local d = eqoa.entities.dots()
        assert(#d.ids == 2 and d.ids[2] == 3004, 'the target has a dot even at zero health')
        assert(d.xs[1] == 50.0 and d.zs[1] == 60.0, 'the very next frame is where it is now')
    "#,
    )
    .unwrap();
}

/// With no addon enabled the build's per-frame hooks in the play phase stay lazy: nothing is captured,
/// queued or built (the work counters stay at zero), whatever the scene. Under `R4P_PLAY_SAMPLES` (a
/// small count by default; the timing batch raises it) each hook's mean cost is printed.
#[test]
fn play_phase_hooks_do_nothing_when_no_addon_is_enabled() {
    use crate::modhost::api::core::{CORE};
    let mut p = Play::ui_fixture();
    let walker = Play::ui_walker();
    crate::modhost::api::core::manager_demand(false);
    crate::modhost::api::core::fixture_demand(false);
    assert!(!crate::modhost::api::core::capture_requested(), "no mod wants the capture");
    let me = walker.cam.walk.phys.position;
    for i in 0..200u32 {
        let a = i as f32 * 2.4;
        let at = [me.x.0 + a.cos() * 40.0, me.y.0, me.z.0 + a.sin() * 40.0];
        p.entities.slots.push(Some(net::entity::Entity {
            id: 9000 + i,
            kind: net::entity::TYPE_CREATURE,
            p19: 255,
            pos: at,
            actor_pos: at,
            creature: Some(net::entity::Creature { name: format!("Busy {i}"), level: 5, ..Default::default() }),
            ..Default::default()
        }));
    }
    let lib = esf::Library::new();
    let n: usize = std::env::var("R4P_PLAY_SAMPLES").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    let time = |label: &str, f: &mut dyn FnMut()| {
        f(); // the first call builds what later ones reuse (an atlas, a library)
        let t = std::time::Instant::now();
        for _ in 0..n {
            f();
        }
        eprintln!("R4P play hook (mods off) {label}: {:.4} ms/frame", t.elapsed().as_secs_f64() * 1e3 / n as f64);
    };
    time("host_snapshot", &mut || {
        let s = p.host_snapshot(Some(&walker));
        assert!(s.capture_pending, "the inactive snapshot says capture is pending");
    });
    time("begin/end_game_event", &mut || {
        let e = net::session::Event::State { channel: 1, data: vec![] };
        let c = begin_game_event(&p, &e);
        end_game_event(&p, c);
    });
    time("frame_library", &mut || frame_library(&p, &lib, Some(&walker)));
    time("begin_iteration", &mut || begin_iteration(&mut p, true));
    time("health_redraw", &mut || {
        health_redraw(&mut p, true, false);
    });
    time("health_hidden", &mut || {
        health_hidden(&p);
    });
    // nothing was built for the API: no entity records, no queued updates
    let (entities, queued) = CORE.with(|c| (c.borrow().view.entities.len(), crate::modhost::api::core::deferred_len()));
    assert_eq!((entities, queued), (0, 0), "no capture ran");
}

/// An entity update finds its record through the place remembered for it, and a wrong place (a removal
/// shifts the ones after it) costs only a scan: the list stays right, each id once, the moved creature at
/// its new position, the removed one gone. Also `changed_fields` names exactly the keys that differ, sorted.
#[test]
fn entity_updates_keep_the_list_right_through_removals_and_the_changed_keys_are_exact() {
    use crate::modhost::api::core::{CORE};
    let mut p = Play::ui_fixture();
    let _ = p.host_snapshot(None);
    let creature = |id: u32, x: f32| net::entity::Entity {
        id,
        kind: net::entity::TYPE_CREATURE,
        p19: 255,
        pos: [x, 0.0, 0.0],
        actor_pos: [x, 0.0, 0.0],
        creature: Some(net::entity::Creature { name: format!("C{id}"), level: 3, ..Default::default() }),
        ..Default::default()
    };
    p.entities.slots.resize(40, None);
    for i in 0..5u32 {
        p.entities.slots[30 + i as usize] = Some(creature(7000 + i, i as f32));
        p.entity_slot_changed(30 + i as usize);
    }
    crate::modhost::api::core::flush_deferred();
    let ids = || CORE.with(|c| c.borrow().view.entities.iter().filter_map(|e| e["id"].as_u64()).filter(|i| *i >= 7000).collect::<Vec<_>>());
    assert_eq!(ids(), [7000, 7001, 7002, 7003, 7004]);
    // the middle one leaves: the ones after it move up a place in the list
    p.entities.slots[32] = None;
    p.entity_slot_changed(32);
    crate::modhost::api::core::flush_deferred();
    assert_eq!(ids(), [7000, 7001, 7003, 7004]);
    // the last one moves: found although its remembered place is now one too far
    p.entities.slots[34].as_mut().unwrap().pos = [99.0, 0.0, 0.0];
    p.entities.slots[34].as_mut().unwrap().actor_pos = [99.0, 0.0, 0.0];
    p.entity_slot_changed(34);
    crate::modhost::api::core::flush_deferred();
    let x_of = |id: u64| CORE.with(|c| c.borrow().view.entities.iter().find(|e| e["id"] == id).map(|e| e["position"]["x"].as_f64().unwrap()));
    assert_eq!(x_of(7004), Some(99.0));
    assert_eq!(x_of(7003), Some(3.0), "its neighbour is untouched");
    assert_eq!(x_of(7002), None);
    assert_eq!(ids(), [7000, 7001, 7003, 7004], "no duplicate was made");
    // the changed keys: the union of both records' keys that differ, sorted
    use serde_json::json;
    let changed = crate::modhost::api::core::changed_fields;
    assert_eq!(changed(&json!({"b": 1, "a": 1, "c": 1}), &json!({"b": 2, "a": 1, "d": 4})), ["b", "c", "d"]);
    assert_eq!(changed(&json!(null), &json!({"x": 1, "a": null})), ["x"], "a null is the same as a missing key");
    assert_eq!(changed(&json!([1]), &json!({"x": 1})), ["records"]);
    assert!(changed(&json!({"a": 1}), &json!({"a": 1})).is_empty());
}

struct ResetFeatures;

impl Drop for ResetFeatures {
    fn drop(&mut self) {
        crate::live::set_features(crate::live::Features::default());
    }
}

fn open_again(
    p: &mut Play,
    kind: &str,
) -> crate::modhost::api::broker::DispatchOutcome {
    use crate::modhost::api::broker::ActionKind;
    dispatch_broker_action(
        p,
        &ActionKind::OpenWindow {
            kind: kind.into(),
            arg: 0,
        },
    )
}

fn assert_opens(p: &mut Play, kind: &str, mode: i32) {
    use crate::modhost::api::broker::DispatchOutcome;
    p.mode = 0;
    assert!(
        matches!(open_again(p, kind), DispatchOutcome::Completed { .. }),
        "{kind}"
    );
    assert_eq!(p.mode, mode, "{kind}");
}

#[test]
fn auction_and_browse_open_the_auction() {
    let _reset = ResetFeatures;
    let mut p = ready();
    p.dump.bank.p78cc = true;
    assert_opens(&mut p, "auction", 39);
    assert_opens(&mut p, "auction_browse", 39);
}

#[test]
fn auction_search_opens_the_search_form() {
    let _reset = ResetFeatures;
    let mut p = ready();
    crate::live::set_features(crate::live::Features(Some(crate::live::Features::AUCTION)));
    assert_opens(&mut p, "auction_search", 39);
}

#[test]
fn auction_requires_the_games_offer() {
    use crate::modhost::api::broker::DispatchOutcome;
    let _reset = ResetFeatures;
    let mut p = ready();
    for (bank, word) in [(false, None), (true, Some(0))] {
        p.dump.bank.p78cc = bank;
        crate::live::set_features(crate::live::Features(word));
        for kind in ["auction", "auction_browse", "auction_search"] {
            p.mode = 0;
            let outcome = open_again(&mut p, kind);
            assert!(
                matches!(outcome, DispatchOutcome::Refused { code: "not_ready", reason } if !reason.is_empty()),
                "{kind} bank={bank} word={word:?}: expected not_ready"
            );
            assert_eq!(p.mode, 0, "{kind} bank={bank} word={word:?}");
        }
    }
}

#[test]
fn mail_opens_inbox_and_compose_opens_compose() {
    let mut p = ready();
    assert_opens(&mut p, "mail", 24);
    assert_opens(&mut p, "mail_compose", 23);
}

#[test]
fn tell_and_reply_open_their_own_forms() {
    let mut p = ready();
    begin_iteration(&mut p, false);
    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    for (kind, mode) in [("tell", 28), ("reply", 29)] {
        p.mode = 0;
        let code = format!(
            "local id, err = eqoa.actions.open_window('{kind}'); assert(id ~= nil, tostring(err and (err.code .. ': ' .. err.message)))"
        );
        host.execute(&code).unwrap();
        begin_iteration(&mut p, true);
        assert_eq!(p.mode, mode, "{kind}");
    }
}

#[test]
fn who_opens_and_sends_the_list_request() {
    let mut p = ready();
    p.session.record = Some(Vec::new());
    let expected = crate::wholist::Who::default().open();
    assert_opens(&mut p, "who", 35);
    assert_eq!(
        p.session.record.as_deref(),
        Some(&[(drdp::TYPE_GUARANTEED, expected)][..])
    );
    assert!(p.who.pending);
}

#[test]
fn options_opens_from_manual_camera() {
    use crate::modhost::api::broker::DispatchOutcome;
    let mut p = ready();
    assert!(matches!(
        open_again(&mut p, "options"),
        DispatchOutcome::Refused { code: "not_ready", .. }
    ));
    assert_eq!(p.mode, 0);
    p.bags_start_built();
    p.mode = 38;
    assert!(matches!(
        open_again(&mut p, "options"),
        DispatchOutcome::Completed { .. }
    ));
    assert_eq!(p.mode, 34);
}

#[test]
fn search_uses_the_offered_servers_who_fallback() {
    use crate::modhost::api::broker::DispatchOutcome;
    crate::s2::with_rules(crate::s2::Rules::retail(), || {
        let mut p = ready();
        assert!(matches!(
            open_again(&mut p, "search"),
            DispatchOutcome::Refused { code: "unsupported", .. }
        ));
        assert_eq!(p.mode, 0);
    });
    let rules = crate::s2::Rules {
        player_search: true,
        ..crate::s2::Rules::retail()
    };
    crate::s2::with_rules(rules, || {
        let mut p = ready();
        p.dump.player.level = 60;
        p.session.record = Some(Vec::new());
        assert_opens(&mut p, "search", 35);
        assert!(p.search_mode && p.who.pending);
        assert_eq!(
            p.session.record.as_deref(),
            Some(
                &[(
                    drdp::TYPE_GUARANTEED,
                    crate::playersearch::search_levels(60)
                )][..]
            )
        );
    });
}

#[test]
fn open_window_remaining_kinds_match_action_table() {
    use crate::modhost::api::broker::DispatchOutcome;
    let mut p = ready();
    p.bags_start_built();
    p.guild.in_guild = true;

    for (kind, mode) in [
        ("summary", 12),
        ("trainer", 12),
        ("skills", 12),
        ("abilities", 5),
        ("spellbook", 5),
        ("quests", 22),
        ("mastery", 40),
        ("factions", 41),
        ("friends", 18),
        ("buddies", 18),
        ("ignore", 26),
        ("guild", 21),
        ("support", 31),
        ("support_inbox", 32),
        ("start", 13),
        ("menu", 13),
        ("inventory", 13),
        ("bags", 13),
    ] {
        assert_opens(&mut p, kind, mode);
    }

    p.mode = 0;
    p.map.open = false;
    assert!(matches!(
        open_again(&mut p, "map"),
        DispatchOutcome::Completed { .. }
    ));
    assert!(p.map.open);

    p.mode = 0;
    p.craft_outs.clear();
    assert!(matches!(
        open_again(&mut p, "recipes"),
        DispatchOutcome::Completed { .. }
    ));
    assert!(
        p.craft_outs
            .iter()
            .any(|o| matches!(o, crate::craft::CraftOut::OpenRecipe(0)))
    );

    p.mode = 0;
    p.craft_outs.clear();
    assert!(matches!(
        open_again(&mut p, "experiment"),
        DispatchOutcome::Completed { .. }
    ));
    assert!(
        p.craft_outs
            .iter()
            .any(|o| matches!(o, crate::craft::CraftOut::OpenExperiment))
    );
}

#[test]
fn window_capture_names_mercenary_and_dye_modes() {
    let mut p = ready();
    for (mode, name) in [
        (61, "mercenary_items"),
        (62, "mercenary_spells"),
        (63, "dye_picker"),
    ] {
        p.mode = mode;
        let view = capture::quests::windows_json(&p);
        assert_eq!(view["mode"], name, "mode {mode}");
        assert_eq!(view["windows"][0]["kind"], name, "mode {mode}");
    }
}

fn prompt_again(p: &Play, expected: &str) {
    assert_eq!(p.mode, 14);
    let view = capture::quests::windows_json(p);
    let dialog = &view["windows"][0]["dialog"];
    assert_eq!(dialog["kind"], "confirm");
    assert_eq!(dialog["style"], "yes_no");
    assert_eq!(dialog["prompt_kind"], expected);
}

#[test]
fn capture_names_group_invite() {
    let mut p = ready();
    p.show_invite("Alden");
    prompt_again(&p, "group_invite");
}

#[test]
fn capture_names_pet_dismiss() {
    let mut p = ready();
    p.pet_id = 1;
    p.do_action(0x050E_0000, 0);
    prompt_again(&p, "pet_dismiss");
}

#[test]
fn capture_names_quit() {
    let mut p = ready();
    p.start_actions(vec![(0x0A01_0000, 0)]);
    prompt_again(&p, "quit");
}

#[test]
fn capture_names_guild() {
    let mut p = ready();
    p.guild.in_guild = true;
    p.guild_action(0x0B05_1008, 0);
    prompt_again(&p, "guild");
}

#[test]
fn capture_names_report() {
    let mut p = ready();
    p.edit.text = crate::ui::wide("Example report");
    p.edit_done(0x0B0B_1002);
    prompt_again(&p, "report");
}

#[test]
fn capture_uses_other_for_ambiguous_summon_prompts() {
    let mut p = ready();
    p.summon_prompt("Alden", 0);
    prompt_again(&p, "other");
    p.summon_prompt("Alden", 1);
    prompt_again(&p, "other");
}

#[test]
fn dialog_prompt_kind_capability_is_supported() {
    let host = Host::with_test_capabilities(&[]).unwrap();
    host.execute(
        r#"
        local cap = eqoa.capabilities.get("eqoa.windows.Dialog.prompt_kind")
        assert(cap and cap.status == "supported", "Dialog.prompt_kind must be supported")
        "#,
    )
    .unwrap();
}

#[test]
fn waypoint_writes_require_a_grant() {
    use crate::modhost::api::broker as action_broker;
    action_broker::reset_all_for_test();
    let mut p = ready();
    p.map = crate::map::testing::up((640, 448));
    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    p.host_snapshot(None);
    host.execute(r#"
        local req, err = eqoa.map.set_waypoint{world_id=0, x=25300, z=15200}
        assert(req == nil and err.code == 'permission_denied', 'set requires eqoa.map.waypoint')
        req, err = eqoa.map.clear_waypoint()
        assert(req == nil and err.code == 'permission_denied', 'clear requires eqoa.map.waypoint')
    "#).unwrap();
    p.bags_broker_tick();
    assert_eq!(p.map.waypoint(0), None);
}

#[test]
fn waypoint_checks_the_addressed_native_ground_at_dispatch() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::map_waypoint;
    action_broker::reset_all_for_test();
    map_waypoint::reset_for_test();
    let mut p = ready();
    p.map = crate::map::testing::up((640, 448));
    let host = Host::with_test_capabilities(&["eqoa.map.waypoint"]).unwrap();
    p.host_snapshot(None);
    let set = |p: &mut Play, lua_point: &str| {
        host.execute(&format!("req, err = eqoa.map.set_waypoint{lua_point}")).unwrap();
        p.bags_broker_tick();
        host.lua.load(r#"
            if err then return err.code end
            local r = assert(eqoa.actions.status(req))
            return r.code or r.state
        "#).eval::<String>().unwrap()
    };
    assert_eq!(set(&mut p, "{world_id=0,x=25300,z=15200}"), "completed");
    let good = p.map.waypoint(0);
    assert_eq!(good, Some([25300., 15200.]));
    for point in [
        "{world_id=99,x=25300,z=15200}",
        "{world_id=0,x=1000,z=15200}",
        "{world_id=0,x=3.5e38,z=15200}",
        "{world_id=0,x=0/0,z=15200}",
    ] {
        assert_eq!(set(&mut p, point), "invalid_argument", "{point}");
        assert_eq!(p.map.waypoint(0), good, "{point} left the pin alone");
        assert_eq!(p.map.waypoint(99), None);
    }
    p.map = Default::default();
    assert_eq!(set(&mut p, "{world_id=0,x=25300,z=15200}"), "not_ready");
    assert_eq!(p.map.waypoint(0), None);
    map_waypoint::reset_for_test();
}

#[test]
fn disable_clears_every_world_the_mod_still_owns() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::map_waypoint;
    action_broker::reset_all_for_test();
    map_waypoint::reset_for_test();
    let mut p = ready();
    p.map = crate::map::testing::up((640, 448));
    p.map.add_calibrated_world(1);
    let host = Host::with_test_capabilities(&["eqoa.map.waypoint"]).unwrap();
    p.host_snapshot(None);
    for world in [0, 1] {
        host.execute(&format!("assert(eqoa.map.set_waypoint{{world_id={world}, x=22000, z=15000}})")).unwrap();
        p.bags_broker_tick();
        assert_eq!(p.map.waypoint(world), Some([22000., 15000.]));
    }
    native_events::clear(&host);
    p.bags_broker_tick();
    assert_eq!(p.map.waypoint(0), None, "the earlier world's owned pin was cleared");
    assert_eq!(p.map.waypoint(1), None, "the later world's owned pin was cleared");
    map_waypoint::reset_for_test();
}

#[test]
fn player_owns_a_pin_replaced_at_the_same_position() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::map_waypoint;
    action_broker::reset_all_for_test();
    map_waypoint::reset_for_test();
    let mut p = ready();
    p.map = crate::map::testing::up((640, 448));
    assert!(p.map.click([320., 224.], false));
    let point = p.map.waypoint(0).unwrap();
    assert!(p.map.click([320., 224.], false));
    assert_eq!(p.map.waypoint(0), None);
    let host = Host::with_test_capabilities(&["eqoa.map.waypoint"]).unwrap();
    p.host_snapshot(None);
    host.execute(&format!("assert(eqoa.map.set_waypoint{{world_id=0, x={}, z={}}})", point[0], point[1])).unwrap();
    p.bags_broker_tick();
    assert!(p.map.click([320., 224.], false));
    assert_eq!(p.map.waypoint(0), None);
    p.bags_broker_tick();
    assert!(p.map.click([320., 224.], false));
    native_events::clear(&host);
    p.bags_broker_tick();
    assert_eq!(p.map.waypoint(0), Some(point), "the replacement belongs to the player");
    map_waypoint::reset_for_test();
}

#[test]
fn other_mods_identical_pin_survives_disable_in_the_same_step() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::map_waypoint;
    action_broker::reset_all_for_test();
    map_waypoint::reset_for_test();
    let mut p = ready();
    p.map = crate::map::testing::up((640, 448));
    let first = Host::with_test_capabilities(&["eqoa.map.waypoint"]).unwrap();
    let second = Host::with_test_capabilities(&["eqoa.map.waypoint"]).unwrap();
    p.host_snapshot(None);
    let set = "assert(eqoa.map.set_waypoint{world_id=0, x=22000, z=15000})";
    first.execute(set).unwrap();
    p.bags_broker_tick();
    assert_eq!(p.map.waypoint(0), Some([22000., 15000.]));
    second.execute(set).unwrap();
    native_events::clear(&first);
    p.bags_broker_tick();
    assert_eq!(p.map.waypoint(0), Some([22000., 15000.]), "the second VM put this pin");
    native_events::clear(&second);
    p.bags_broker_tick();
    assert_eq!(p.map.waypoint(0), None);
    map_waypoint::reset_for_test();
}

/// A mod disabled just before a logout, with no game step between, loses its pin; the
/// next character's fresh map (pins not read yet) does not bring it back.
#[test]
fn disabled_mods_pin_does_not_return_after_a_logout() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::map_waypoint;
    action_broker::reset_all_for_test();
    map_waypoint::reset_for_test();
    let host = Host::with_test_capabilities(&["eqoa.map.waypoint"]).unwrap();
    let mut a = ready();
    a.map = crate::map::testing::up((640, 448));
    a.host_snapshot(None);
    host.execute("assert(eqoa.map.set_waypoint{world_id=0, x=22000, z=15000})").unwrap();
    a.bags_broker_tick();
    assert_eq!(a.map.waypoint(0), Some([22000., 15000.]));
    native_events::clear(&host);
    drop(a);
    assert!(crate::settings::waypoints().is_empty(), "cleared when the world closed");
    let mut b = ready();
    b.map = crate::map::testing::up((640, 448));
    b.host_snapshot(None);
    b.bags_broker_tick();
    b.map.read_waypoints_again();
    b.bags_broker_tick();
    assert_eq!(b.map.waypoint(0), None, "the disabled mod's pin stays gone on the next character");
    map_waypoint::reset_for_test();
}

/// The game keeps one pin file per window, shared by every
/// character played in it, so a mod's pin and its ownership carry across a logout for the rest of the client
/// session. A game step before the next character's pins are read changes nothing; disabling the mod then
/// clears the pin it still owns.
#[test]
fn mod_pin_ownership_carries_across_characters_until_compared() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::map_waypoint;
    action_broker::reset_all_for_test();
    map_waypoint::reset_for_test();
    let host = Host::with_test_capabilities(&["eqoa.map.waypoint"]).unwrap();
    let mut a = ready();
    a.map = crate::map::testing::up((640, 448));
    a.host_snapshot(None);
    host.execute("assert(eqoa.map.set_waypoint{world_id=0, x=22000, z=15000})").unwrap();
    a.bags_broker_tick();
    drop(a);
    let mut b = ready();
    b.map = crate::map::testing::up((640, 448));
    b.host_snapshot(None);
    b.bags_broker_tick();
    b.bags_broker_tick();
    b.map.read_waypoints_again();
    b.bags_broker_tick();
    b.host_snapshot(None);
    host.execute(r#"
        local w = assert(eqoa.map.get().waypoint, 'the pin shows for the next character')
        assert(w.owner == 'test', 'still the mod pin: ' .. tostring(w.owner))
    "#).unwrap();
    native_events::clear(&host);
    b.bags_broker_tick();
    assert_eq!(b.map.waypoint(0), None, "disabling the mod clears the pin it still owns");
    map_waypoint::reset_for_test();
}

/// What a mod needs to draw the game's Stat Window line for line (`statwnd::Facts`) is in the API: the Lua here is what
/// a mod author would write from `eqoa.player.get()` and `eqoa.player.stats()`; its table must equal the Facts the game's
/// own window draws, and so must the window's entries (labels, values, bonuses, rows). `Facts` is destructured with no
/// `..`: a field upstream adds to the window stops this compiling until the API has it.
fn stat_window_facts_from_lua(host: &Host) -> crate::statwnd::Facts {
    let t: mlua::Table = host
        .lua
        .load(
            r#"
            local p = assert(eqoa.player.get())
            local s = assert(eqoa.player.stats())
            local order = {'strength','stamina','agility','dexterity','wisdom','intelligence','charisma'}
            local f = {hp = {p.hp.current, p.hp.maximum}, power = {p.power.current, p.power.maximum},
                hot = s.hot, pot = s.pot, ac = s.armor.current, stats = {}, resists = {
                s.fire.current, s.cold.current, s.lightning.current, s.arcane.current, s.poison.current, s.disease.current}}
            for i, n in ipairs(order) do f.stats[i] = {p.attributes.total[n], p.attributes.base[n]} end
            local function r(x) return x and {x.low, x.high} or false end
            if s.figures then f.figures = {melee = r(s.figures.melee), ranged = r(s.figures.ranged), defense = r(s.figures.defense)} end
            return f
        "#,
        )
        .eval()
        .unwrap();
    let pair = |t: mlua::Table| [t.get::<i32>(1).unwrap(), t.get::<i32>(2).unwrap()];
    let two = |k: &str| pair(t.get(k).unwrap());
    let opt = |f: &mlua::Table, k: &str| f.get::<mlua::Value>(k).ok().and_then(|v| v.as_table().map(|v| pair(v.clone())));
    let stats: mlua::Table = t.get("stats").unwrap();
    let resists: mlua::Table = t.get("resists").unwrap();
    crate::statwnd::Facts {
        hp: two("hp"),
        power: two("power"),
        hot: t.get("hot").unwrap(),
        pot: t.get("pot").unwrap(),
        ac: t.get("ac").unwrap(),
        stats: std::array::from_fn(|i| pair(stats.get(i + 1).unwrap())),
        resists: std::array::from_fn(|i| resists.get(i + 1).unwrap()),
        figures: t.get::<Option<mlua::Table>>("figures").unwrap().map_or_else(Default::default, |f| net::statfig::Figures {
            melee: opt(&f, "melee"),
            ranged: opt(&f, "ranged"),
            defence: opt(&f, "defense"),
        }),
    }
}

#[test]
fn the_stat_window_can_be_rebuilt_from_the_api() {
    use net::statfig::Figures;
    let mut p = ready();
    let host = Host::new().unwrap();
    let mut cur = [0i32; 29];
    let mut base = [0i32; 29];
    for i in 0..7 {
        cur[i] = 100 + i as i32;
        base[i] = 90 + i as i32;
    }
    cur[2] = base[2];
    cur[6] = base[6] - 5;
    (cur[7], cur[8], cur[9], cur[10]) = (750, 1000, 460, 700);
    (cur[12], cur[13], cur[14]) = (20, 14, 529);
    for (k, s) in (22..28).enumerate() {
        cur[s] = 10 * k as i32;
    }
    p.stats.stat = cur;
    p.stats.base = base;
    CORE.with(|c| c.borrow_mut().stats_received = true);
    let word = |w: i32| format!("w{w}");
    let figures = [
        Figures::default(),
        Figures { melee: Some([12, 31]), ranged: None, defence: Some([4, 17]) },
        Figures { melee: Some([12, 31]), ranged: Some([9, 22]), defence: Some([7, 7]) },
    ];
    for figs in figures {
        p.session.stat_figures = figs;
        // a changed number moves the memoised record too
        p.stats.stat[12] += 1;
        p.host_snapshot(None);
        let mut expect = crate::statwnd::facts(&p.stats.stat, &p.stats.base);
        expect.figures = figs;
        let got = stat_window_facts_from_lua(&host);
        // no `..`: a new Facts field must be answered by the API before this builds
        let crate::statwnd::Facts { hp, power, hot, pot, ac, stats, resists, figures } = got;
        assert_eq!((hp, power, hot, pot, ac, stats, resists, figures),
            (expect.hp, expect.power, expect.hot, expect.pot, expect.ac, expect.stats, expect.resists, expect.figures));
        assert_eq!(crate::statwnd::entries(&got, &word), crate::statwnd::entries(&expect, &word), "the window's own lines");
        if !figs.any() {
            host.execute("assert(eqoa.player.stats().figures == nil, 'no figures from the server: nil')").unwrap();
        }
    }
    // the text is the window's own ("7" when both ends agree, "12-31" otherwise)
    host.execute("local f = eqoa.player.stats().figures; assert(f.defense.text == '7' and f.melee.text == '12-31' and f.ranged.text == '9-22' and f.ranged.low == 9)").unwrap();
    // the existing fields did not move
    host.execute("local s = eqoa.player.stats(); assert(s.hp_max.current == 1000 and s.strength.current == 100 and s.fire.current ~= nil and #s.rows == 16)").unwrap();
}

/// The Support windows open as documented (open-only): Request Help (mode 31) and Help Status (mode 32), as the game's own
/// Start menu opens them. The Start menu mod's Support entries ask for these two.
#[test]
fn the_support_windows_open_when_a_mod_asks() {
    let mut p = ready();
    assert_opens(&mut p, "support", 31);
    assert_opens(&mut p, "support_inbox", 32);
}

#[test]
fn live_regression_extended_carousel_keeps_stock_host_and_native_bar_indices() {
    struct Restore(crate::settings::ClientOptions);
    impl Drop for Restore {
        fn drop(&mut self) {
            crate::settings::set_client(self.0);
        }
    }
    let previous = crate::settings::client();
    let _restore = Restore(previous);
    let mut options = previous;
    options.ability_bars = 4;
    crate::settings::set_client(options);
    let mut p = ready();
    p.session.expansion |= 2;
    let host = Host::new().unwrap();
    for slot in 0..20 {
        p.abilities.insert(
            400 + slot,
            net::dump::Ability {
                id: 400 + slot,
                display_index: slot,
                slot,
                valid: 1,
                icon_back: 10,
                icon_front: 11,
                name: format!("Server slot {slot}"),
                ..Default::default()
            },
        );
    }
    for slot in 252..256 {
        p.abilities.insert(
            1000 + slot,
            net::dump::Ability {
                id: 1000 + slot,
                display_index: slot,
                slot,
                valid: 1,
                icon_front: 11,
                ..Default::default()
            },
        );
    }
    p.hud_menus
        .build(&p.abilities, &p.dump.inventory, &p.gear, p.hud_bars());
    assert_eq!(
        p.hud_menus.defs[0].count, 9,
        "native first menu includes four special slots"
    );
    assert_eq!(p.hud_menus.defs[4].entries[0].id, 410);
    assert_eq!(p.hud_menus.defs[5].entries[0].id, 415);
    host.snapshot.set(p.host_snapshot(None));
    host.execute(
        r#"
        local bars=eqoa.hotbar.list()
        assert(#bars==5 and #bars[1].slots==9)
        for b=1,4 do assert(bars[b].index==b and bars[b].kind=='abilities') end
        assert(bars[5].kind=='items' and #bars[5].slots==4)
        assert(bars[3].slots[1].ability==eqoa.abilities.find('410').ref)
        assert(bars[4].slots[1].ability==eqoa.abilities.find('415').ref)
    "#,
    )
    .unwrap();
}

/// A chat line accepted for sending stays queued while a window (mode 60) is up, goes out when it closes, and a line
/// still queued when the world is lost is dropped and said so. (Through the removed legacy chat adapter
/// before; now through the queue `eqoa.actions` uses.)
#[test]
fn review_fix_m1_accepted_chat_retries_modal_and_diagnoses_world_loss() {
    use crate::modhost::api::chat_out as chat;
    use crate::modhost::api as native;
    let mut p = ready();
    chat::take_outgoing_chat();
    let host = Host::new().unwrap();
    host.snapshot.set(p.host_snapshot(None));
    let sink = || Some(native::diagnostic_sink(&host.lua));
    assert!(chat::queue_owned(None, "hello".into(), sink()));
    assert_eq!(chat::pending_for_test(), 1);
    p.mode = 60;
    begin_iteration(&mut p, true);
    assert_eq!(chat::pending_for_test(), 1, "accepted modal send must remain queued");
    p.mode = 0;
    begin_iteration(&mut p, true);
    assert_eq!(chat::pending_for_test(), 0);
    assert!(chat::queue_owned(None, "world gap".into(), sink()));
    p.session.self_id = None;
    begin_iteration(&mut p, true);
    assert_eq!(chat::pending_for_test(), 0);
    let logs = host.drain_logs().unwrap();
    assert!(
        logs.iter().any(|line| line.contains("SendChatText") && line.contains("cancelled")),
        "world-loss cancellation must be visible: {logs:?}"
    );
}

/// The fixture's game state reaches the mods (player, abilities, entities, group), a second frame reuses the cached
/// view (no view build), a real entity packet invalidates it, and a lost world leaves nothing in the game.
#[test]
fn ui_fixture_projects_native_state_and_invalidates_cached_values() {
    let mut p = Play::ui_fixture();
    let h = Host::new().unwrap();
    let first = p.host_snapshot(None);
    assert!(first.in_game);
    h.execute("assert(eqoa.player.get().hp.current == 2500); assert(#eqoa.abilities.list() == 5); assert(eqoa.entities.find(2002) ~= nil); assert(#eqoa.group.get().members == 2)").unwrap();
    super::capture::take_view_builds();
    p.host_snapshot(None);
    assert_eq!(super::capture::take_view_builds(), 0, "second frame must use cache");
    h.execute("name_before = eqoa.entities.find(2002).name").unwrap();
    // Negative control: a cached old frame must fail after a real entity packet.
    let event = net::session::Event::State { channel: 1, data: vec![] };
    let capture = begin_game_event(&p, &event);
    p.entities.slots[1].as_mut().unwrap().creature.as_mut().unwrap().name = "Changed Snake".into();
    end_game_event(&p, capture);
    p.host_snapshot(None);
    h.execute("assert(eqoa.entities.find(2002).name == 'Changed Snake' and name_before ~= 'Changed Snake')").unwrap();
    p.session.self_id = None;
    assert!(!p.host_snapshot(None).in_game);
}

/// The weapon-set action (`eqoa.actions.use_weapon_set`, spec section 8) sends what the game's own switch sends, through the
/// broker, and refuses as the spec says. (This was `eqoa.WeaponSets.Use` before the reshape; the same assertions.)
/// Negative controls: a set the server has not filled, a window up, a server without weapon sets and a number outside
/// 1..5 each send nothing.
#[test]
#[cfg(desktop)]
fn weapon_set_action_sends_what_the_games_own_switch_sends() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::core::CORE;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    let mut native = ready();
    let mut addon = ready();
    CORE.with(|c| c.borrow_mut().view.in_world = true);
    for p in [&mut native, &mut addon] {
        p.gear.set(1, "set".into(), 10, u32::MAX);
        p.session.record = Some(Vec::new());
        p.hud_menus.build(&p.abilities, &p.dump.inventory, &p.gear, p.hud_bars());
    }
    native.hud_menus.sel = 3;
    native.hud_menus.menus[3].sel = 1;
    native.hud_key(crate::hudmenu::Key::Use);

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e) results[#results + 1] = e.data end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function() last_req, last_err = next_fn() end)
        "#,
    )
    .unwrap();
    let run_lua = |p: &mut Play, code: &str| {
        host.execute(code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
        begin_iteration(p, true);
        native_events::dispatch(&host).unwrap();
    };

    // set 2 (the game's slot 1): the bytes and the menu's selection are the native switch's
    run_lua(&mut addon, "next_fn = function() return eqoa.actions.use_weapon_set(2) end");
    assert_eq!(addon.session.record, native.session.record);
    assert_eq!(addon.session.record.as_ref().unwrap()[0].1, [0x22, 0, 1]);
    assert_eq!(addon.hud_menus.menus[3].sel, 1);
    // native navigation still moves empty slots
    addon.hud_menus.sel = 3;
    addon.hud_key(crate::hudmenu::Key::Down);
    assert_eq!(addon.hud_menus.menus[3].sel, 2);
    let sends = addon.session.record.as_ref().unwrap().len();
    // numbers outside 1..5 are refused before anything is sent
    for n in ["0", "6", "-1"] {
        run_lua(&mut addon, &format!("next_fn = function() return eqoa.actions.use_weapon_set({n}) end"));
        host.execute("assert(last_req == nil and (last_err.code == 'invalid_argument' or last_err.code == 'out_of_range'), last_err and last_err.code)").unwrap();
    }
    // a set the server has not filled: not_ready, nothing sent
    run_lua(&mut addon, "next_fn = function() return eqoa.actions.use_weapon_set(3) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'not_ready')").unwrap();
    // a game window up: not_ready
    addon.mode = 34;
    run_lua(&mut addon, "next_fn = function() return eqoa.actions.use_weapon_set(2) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'not_ready')").unwrap();
    addon.mode = 38;
    // bare hands, by number and by name
    run_lua(&mut addon, "next_fn = function() return eqoa.actions.use_weapon_set(5) end");
    host.execute("assert(results[#results].ok == true)").unwrap();
    assert_eq!(addon.session.record.as_ref().unwrap().len(), sends + 1);
    run_lua(&mut addon, "next_fn = function() return eqoa.actions.use_weapon_set('bare_hands') end");
    host.execute("assert(results[#results].ok == true)").unwrap();
    assert_eq!(addon.session.record.as_ref().unwrap().len(), sends + 2);
    // a server without weapon sets: unsupported
    addon.gear.on = false;
    run_lua(&mut addon, "next_fn = function() return eqoa.actions.use_weapon_set(5) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'unsupported')").unwrap();
    assert_eq!(addon.session.record.as_ref().unwrap().len(), sends + 2, "nothing sent");
    CORE.with(|c| c.borrow_mut().view.in_world = false);
}
