//! The last corrections before the `eqoa/1` freeze, driven from a `Play` through the action broker
//! as a mod's key press would (items 1, 2, 5, 6 and 7 of the D2 list).
use super::*;
use crate::modhost::api::broker as action_broker;
use crate::modhost::vm::host::Host;
use crate::modhost::api::core::{CORE, Core};
use crate::modhost::api::events as native_events;

fn ready() -> Play {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    crate::modhost::api::core::fixture_demand(true);
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    quests::forget();
    let mut p = super::super::tests::play();
    let _ = p.loading.wait.take();
    p.hud = Some((
        crate::ui::Vui::new(Default::default(), Default::default(), vec![]),
        Default::default(),
        crate::hud::Hud::new(),
    ));
    p.session.conn = Some(usize::MAX);
    CORE.with(|c| c.borrow_mut().view.in_world = true);
    p
}

fn rig() -> (Play, Host) {
    let p = ready();
    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e) results[#results + 1] = e.data end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_req, last_err = next_fn()
        end)
        "#,
    )
    .unwrap();
    (p, host)
}

/// The player's key press that runs `next_fn` (a gesture), then one client iteration that dispatches.
fn gesture(p: &mut Play, host: &Host, code: &str) {
    quests::refresh(p, None);
    host.execute(&format!("results = {{}}; last_err = nil; last_req = nil; next_fn = function() {code} end"))
        .unwrap();
    CORE.with(|c| {
        c.borrow_mut().emit(
            "input.key",
            serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
        )
    });
    native_events::dispatch(host).unwrap();
    super::super::begin_iteration(p, true);
    native_events::dispatch(host).unwrap();
}

fn done(host: &Host) {
    let _ = host;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

/// Another player's character in view, the kind the game lets you follow.
fn other_player(p: &mut Play, id: u32) {
    p.entities.slots[1] = Some(net::entity::Entity {
        id,
        world: p.player.world as i8,
        kind: net::entity::TYPE_CREATURE,
        pos: [0.0, 0.0, -5.0],
        actor_pos: [0.0, 0.0, -5.0],
        p18: 1,
        p19: 255,
        creature: Some(net::entity::Creature { name: "Ally".into(), p256: 2, ..Default::default() }),
        ..Default::default()
    });
}

/// Item 1 (did not reproduce): `Windows.active` is the window that has the keyboard, the last one listed.
#[test]
fn case_1_windows_active_is_the_focused_window() {
    let (mut p, host) = rig();
    p.mode = 22; // the quest journal
    quests::refresh(&p, None);
    host.execute(
        r#"
        local g = eqoa.windows.get()
        local last = g.windows[#g.windows]
        assert(last ~= nil and last.focused == true, 'no focused window')
        assert(g.active ~= nil and g.active == last.ref, 'Windows.active is ' .. tostring(g.active))
    "#,
    )
    .unwrap();
    p.mode = 0;
    quests::refresh(&p, None);
    host.execute("local g = eqoa.windows.get(); assert(#g.windows == 0 and g.active == nil)").unwrap();
    done(&host);
}

/// Item 2: `follow(nil)` only stops a follow. With nothing followed it completes and starts nothing, even
/// with a followable target selected.
#[test]
fn case_2_follow_nil_only_stops_following() {
    let (mut p, host) = rig();
    other_player(&mut p, 700);
    p.target = 700;
    p.following = false;
    gesture(&mut p, &host, "return eqoa.actions.follow(nil)");
    host.execute("assert(last_err == nil and results[1] and results[1].state == 'completed', tostring(results[1] and results[1].reason))")
        .unwrap();
    assert!(!p.following, "follow(nil) with nothing followed started following the target");

    // following someone: follow(nil) stops it
    gesture(&mut p, &host, "return eqoa.actions.follow(700)");
    assert!(p.following && p.follow_id == 700, "the control: follow(700) follows");
    gesture(&mut p, &host, "return eqoa.actions.follow(nil)");
    host.execute("assert(results[1] and results[1].state == 'completed')").unwrap();
    assert!(!p.following, "follow(nil) stops the follow");
    done(&host);
}

/// Item 5: the game has no hostile or friendly cycling (upstream `Play::cycle_target` takes only "group or
/// not"), so those filters are refused `unsupported` instead of cycling as if no filter were given.
#[test]
fn case_5_cycle_target_refuses_filters_the_game_does_not_have() {
    let (mut p, host) = rig();
    for filter in ["hostile", "friendly"] {
        gesture(&mut p, &host, &format!("return eqoa.actions.cycle_target('{filter}')"));
        host.execute(&format!(
            "assert(last_req == nil and last_err and last_err.code == 'unsupported', '{filter}: ' .. tostring(last_err and last_err.code))"
        ))
        .unwrap();
    }
    for filter in ["nil", "'group'", "'corpse'"] {
        gesture(&mut p, &host, &format!("return eqoa.actions.cycle_target({filter})"));
        host.execute(&format!("assert(last_req ~= nil and last_err == nil, [[{filter} was refused]])")).unwrap();
    }
    done(&host);
}

/// Item 6: `ok` is nil until the outcome is known: a request sent and awaiting the server is `dispatched`
/// with no `ok`, in its event and in `status`; the server's answer makes it `completed` with `ok = true`.
#[test]
fn case_6_a_dispatched_result_has_no_ok_until_the_outcome_is_known() {
    let (mut p, host) = rig();
    p.abilities.insert(
        601,
        net::dump::Ability { id: 601, display_index: 3, valid: 1, slot: -1, name: "Heal".into(), ..Default::default() },
    );
    gesture(&mut p, &host, "return eqoa.actions.assign_ability(1, 601)");
    host.execute(
        r#"
        assert(last_req ~= nil, tostring(last_err and last_err.code))
        local r = results[#results]
        assert(r.state == 'dispatched' and r.phase == 'dispatch', r.state)
        assert(r.ok == nil, 'a dispatched result says ok = ' .. tostring(r.ok))
        local s = eqoa.actions.status(last_req)
        assert(s.state == 'dispatched' and s.ok == nil, 'status says ok = ' .. tostring(s.ok))
    "#,
    )
    .unwrap();
    let ev = net::session::Event::AbilitySlot { token: 1, index: 3, slot: 0 };
    let cap = super::super::begin_game_event(&p, &ev);
    super::super::end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    host.execute("local r = results[#results]; assert(r.state == 'completed' and r.ok == true, r.state)").unwrap();
    done(&host);
}

/// a test in play: `Ability.valid` (the API's `usable`) is "on a slot", so an ability learned and not yet
/// memorized has it 0. `assign_ability` follows the Abilities page's Memorize (`SpellBook::popup_message`): refuses one
/// already on a slot and one not learned (`p14` 0), and sends the rest. (Before, it refused every ability not
/// memorized, so a real Memorize never went out.)
#[test]
fn assign_ability_memorizes_a_learned_ability_and_refuses_one_on_a_slot_or_not_learned() {
    let (mut p, host) = rig();
    let ab = |id: i64, index: i64, valid: i64, slot: i64, p14: i64| {
        net::dump::Ability { id, display_index: index, valid, slot, p14, name: format!("Spell {id}"), ..Default::default() }
    };
    p.abilities.insert(601, ab(601, 3, 0, -1, 1)); // learned, not memorized (Return Home)
    p.abilities.insert(602, ab(602, 4, 1, 2, 1)); // memorized in slot 3
    p.abilities.insert(603, ab(603, 5, 0, -1, 0)); // not learned
    gesture(&mut p, &host, "return eqoa.actions.assign_ability(7, 601)");
    host.execute("assert(last_req ~= nil and results[#results].state == 'dispatched', tostring(last_err and last_err.message) .. ' / ' .. tostring(results[#results] and results[#results].reason))").unwrap();
    for (id, why) in [(602, "already memorized"), (603, "not learned")] {
        gesture(&mut p, &host, &format!("return eqoa.actions.assign_ability(7, {id})"));
        host.execute(&format!(
            "local r = results[#results]; assert(r and r.ok == false and r.code == 'not_ready' and r.reason:find('{why}'), tostring(r and r.code) .. ' ' .. tostring(r and r.reason))"
        ))
        .unwrap();
    }
    done(&host);
}

/// Item 7: the game asks Yes/No before dropping a quest (`questlog.rs`, word 574) and before buying or
/// refunding a Class Mastery skill (`classmastery.rs`, words 1663/1664 and 1665/1666). The last corrections before the freeze made these
/// `not_yet` for native mods until the player's own answer could be asked for; since rounds A1 and A5 each asks the
/// player first (the client's own question, `confirm.rs`), so they are supported and send nothing on their own.
/// The game never asks before Unmemorize All (`spellbook.rs`, the menu's 0x0809_0000), so `unmemorize_all` stays
/// supported.
#[test]
fn case_7_steps_the_game_confirms_never_send_on_their_own() {
    let (mut p, host) = rig();
    p.quests.titles = ["Bat Eyes", "The Militia"].iter().map(|t| crate::ui::wide(t)).collect();
    p.quests.stamp = 7;
    p.mode = 22;
    p.cm.m.x08 = 50;
    p.cm.skills = vec![crate::classmastery::Skill { id: 100, x00: 1, known: 1, ..Default::default() }];
    // Drop_quest is no longer here: it is supported and asks the player first (`a1_play_tests`)
    for (name, call) in [
        ("mastery_buy", "eqoa.actions.mastery_buy(100)"),
        ("mastery_refund", "eqoa.actions.mastery_refund(100)"),
    ] {
        let sent = p.session.sends_lost;
        gesture(&mut p, &host, &format!("return {call}"));
        host.execute(&format!(
            r#"
            assert(eqoa.capabilities.get('eqoa.actions.{name}').status == 'supported', '{name} is ' .. eqoa.capabilities.get('eqoa.actions.{name}').status)
            -- mode 22 is the quest journal: no Class Mastery window is open, so there is nothing to buy from
            local c = (last_err and last_err.code) or (results[1] and results[1].code)
            assert(c == 'not_ready', '{name}: ' .. tostring(c))
        "#
        ))
        .unwrap();
        assert_eq!(p.session.sends_lost, sent, "{name} sent something");
        assert!(!crate::modhost::api::confirm::is_open(), "{name} asked with no window to buy from");
    }
    assert_eq!(p.quests.titles.len(), 2);
    host.execute("assert(eqoa.capabilities.get('eqoa.actions.unmemorize_all').status == 'supported')").unwrap();
    done(&host);
}

// ---- more corrections ----

const BOX: &str = "local w = eqoa.windows.find('confirm'); ";

/// The character in a guild, as its leader (disband needs the leader, leave any member).
fn in_guild_as_leader(p: &mut Play) {
    let me = p.dump.player.id as i32;
    p.guild.in_guild = true;
    p.guild.members.insert(
        me,
        crate::guild::Member { id: me, name: "Me".into(), class: 0, race: 0, level: 1, rank: 3, online: true },
    );
}

/// Fix 1: a game Yes/No box that guards a step (quit, dismiss the pet, disband or leave the guild) cannot be
/// accepted by a mod: `dialog_answer` Yes is refused `not_yet`, the box stays up, nothing is sent. Declining
/// works. A group invitation can be accepted; an NPC response dialog still answers.
#[test]
fn fix1_a_mod_cannot_accept_a_guarded_game_prompt() {
    let routes: [(&str, fn(&mut Play), i32); 4] = [
        ("quit", |p| p.start_actions(vec![(0x0A01_0000, 0)]), 0x0A01_0000),
        ("pet_dismiss", |p| {
            p.pet_id = 2002; // the command needs a pet (else word 1021)
            p.do_action(0x050E_0000, 0)
        }, 0x050E_0000),
        ("guild disband", |p| {
            in_guild_as_leader(p);
            p.guild_action(0x0B05_1007, 0)
        }, 0x0B05_1007),
        ("guild leave", |p| {
            in_guild_as_leader(p);
            p.guild_action(0x0B05_1008, 0)
        }, 0x0B05_1008),
    ];
    for (name, open, tag) in routes {
        let (mut p, host) = rig();
        open(&mut p);
        assert!(p.mode == 14 && p.mbox.p2 == tag, "{name}: the game's own box is up");
        let sent = p.session.sends_lost;
        gesture(&mut p, &host, &format!("{BOX} return eqoa.actions.dialog_answer(w.ref, 1)"));
        host.execute(&format!(
            "assert(results[1] and results[1].state == 'refused' and results[1].code == 'not_yet', [[{name}: ]] .. tostring(last_err and last_err.code or results[1] and results[1].state .. ' ' .. tostring(results[1].code)))"
        ))
        .unwrap();
        assert!(p.mode == 14 && p.mbox.p2 == tag, "{name}: the box is still up");
        assert!(p.held.is_none() && p.key_queue.is_empty(), "{name}: no key pressed");
        assert_eq!(p.session.sends_lost, sent, "{name}: nothing sent");
        assert!(!p.quit, "{name}: the game did not quit");

        // declining is always allowed and changes nothing
        gesture(&mut p, &host, &format!("{BOX} return eqoa.actions.dialog_answer(w.ref, 2)"));
        host.execute(&format!("assert(results[1] and results[1].state == 'completed', [[{name} decline]])")).unwrap();
        p.pump_keys();
        p.pump_keys();
        assert_eq!(p.mode, 0, "{name}: No closed the box");
        assert_eq!(p.session.sends_lost, sent, "{name}: declining sent nothing");
        assert!(!p.quit);
        done(&host);
    }

    // a group invitation is answerable: Yes goes through the game's own box
    let (mut p, host) = rig();
    // the invitation as the server delivers it: pending, then the box
    p.group.invites.push(crate::group::Invite { id: 3001, name: "Ally".into() });
    p.show_invite("Ally");
    let sent = p.session.sends_lost;
    gesture(&mut p, &host, &format!("{BOX} return eqoa.actions.dialog_answer(w.ref, 1)"));
    host.execute("assert(results[1] and results[1].state == 'completed', tostring(results[1] and results[1].code))").unwrap();
    for _ in 0..3 {
        p.pump_keys();
    }
    assert_eq!(p.mode, 0, "the invitation was answered");
    assert!(p.session.sends_lost > sent, "accepting the invitation went to the server");
    assert!(p.group.in_group, "and the game joined the group");
    done(&host);

    // an NPC response dialog (not a Yes/No box) still answers
    let (mut p, host) = rig();
    let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
    p.mode = 7;
    p.response.set_dialog(
        &vui,
        crate::dialog::DialogBox {
            id: 42,
            text: crate::ui::wide("Choose:"),
            options: (1..=3).map(|i| crate::ui::wide(&format!("Option {i}"))).collect(),
        },
    );
    gesture(&mut p, &host, "local w = eqoa.windows.find('response_dialog'); return eqoa.actions.dialog_answer(w.ref, 2)");
    host.execute("assert(results[1] and results[1].state == 'completed', tostring(results[1] and results[1].code))").unwrap();
    done(&host);
}

/// Fix 2: a request already sent to the server cannot be cancelled: `cancel` returns false, the request
/// keeps waiting, and the server's answer is delivered as its result.
#[test]
fn fix2_cancel_cannot_unsend_a_request_and_its_result_still_arrives() {
    let (mut p, host) = rig();
    p.abilities.insert(
        601,
        net::dump::Ability { id: 601, display_index: 3, valid: 1, slot: -1, name: "Heal".into(), ..Default::default() },
    );
    gesture(&mut p, &host, "return eqoa.actions.assign_ability(1, 601)");
    host.execute(
        r#"
        assert(results[#results].state == 'dispatched')
        local v, err = eqoa.actions.cancel(last_req)
        assert(v == false and err == nil, 'cancel of a sent request: ' .. tostring(v) .. ' ' .. tostring(err and err.code))
        assert(eqoa.actions.status(last_req).state == 'dispatched')
    "#,
    )
    .unwrap();
    let ev = net::session::Event::AbilitySlot { token: 1, index: 3, slot: 0 };
    let cap = super::super::begin_game_event(&p, &ev);
    super::super::end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    host.execute(
        "local r = results[#results]; assert(r.state == 'completed' and r.ok == true, 'the server answer was not delivered: ' .. r.state)",
    )
    .unwrap();
    // a queued request is still cancelled
    host.execute("q = eqoa.actions.assign_ability(2, 601); local v, err = eqoa.actions.cancel(q); assert(v == true and err == nil)")
        .unwrap();
    done(&host);
}


/// The spellbook's other three actions follow `assign_ability`: the character dead, the Abilities page cannot be used, so
/// nothing is sent. The control is the same call with the character alive, which is sent.
#[test]
fn unmemorize_ability_unmemorize_all_and_arrange_ability_do_nothing_while_dead_as_assign_ability_does() {
    for call in ["unmemorize_ability(1)", "unmemorize_all()", "arrange_ability(601, 602)"] {
        for dead in [false, true] {
            let (mut p, host) = rig();
            p.abilities.insert(601, net::dump::Ability { id: 601, display_index: 3, valid: 1, slot: 0, name: "Heal".into(), ..Default::default() });
            p.abilities.insert(602, net::dump::Ability { id: 602, display_index: 4, valid: 1, slot: -1, name: "Bolt".into(), ..Default::default() });
            if dead {
                p.death = Some(crate::death::DeathCam::new([0.; 3], [0., 0., 1.], [0.; 3]));
            }
            let sent = p.session.sends_lost;
            gesture(&mut p, &host, &format!("return eqoa.actions.{call}"));
            if dead {
                host.execute(&format!(
                    "local c = (last_err and last_err.code) or (results[1] and results[1].code); assert(c == 'not_ready', '{call} dead: ' .. tostring(c))"
                ))
                .unwrap();
                assert_eq!(p.session.sends_lost, sent, "{call} sent something while dead");
            } else {
                host.execute(&format!("assert(last_req ~= nil, 'control, {call} alive: ' .. tostring(last_err and last_err.code))")).unwrap();
            }
        }
    }
}
