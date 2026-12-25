//! From Play-shaped state: a window the server opens over a hidden session (the backlog item of
//! ), the mercenary windows' requests, the dye picker's token and its asking first, and fishing's keys and
//! requests. Where the game has a native press for the same act, the bytes are compared with that press.
//!
//! Each test says what its negative control is: the behaviour without the change would fail the assertion named.
use super::*;
use crate::fishing::state;
use crate::modhost::api::broker as action_broker;
use crate::modhost::api::confirm;
use crate::modhost::vm::host::Host;
use crate::modhost::api::core::{CORE, Core};
use crate::modhost::api::events as native_events;
use crate::modhost::api::window_sessions as ws;
use crate::modhost::api::window_takeover::{self, TakeoverKind, TakeoverScope};
use crate::pointer::testing::{NullRaster, vui};
use net::mercwin::testing::{item, spells_body, window_body};
use net::mercwin::{CARRIED, OPEN, SLOTS, STOCK, WORN};
use winit::keyboard::{Key, NamedKey};

fn ready() -> Play {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    crate::modhost::api::core::fixture_demand(true);
    action_broker::reset_all_for_test();
    ws::reset_for_test();
    window_takeover::reset_all_for_test();
    window_takeover::forget_switch_for_test();
    confirm::reset_for_test();
    crate::modhost::api::dialog_sessions::reset_for_test();
    crate::modhost::controls::reset_in_memory();
    super::super::trade::reset_for_test();
    reset_for_test();
    let mut p = super::super::tests::play();
    let _ = p.loading.wait.take();
    p.hud = Some((
        crate::ui::Vui::new(Default::default(), Default::default(), vec![]),
        Default::default(),
        crate::hud::Hud::new(),
    ));
    p.session.record = Some(Vec::new());
    CORE.with(|c| c.borrow_mut().view.in_world = true);
    p
}

/// What the client sent since the last call, whole.
fn sent(p: &mut Play) -> Vec<Vec<u8>> {
    p.session.record.as_mut().map(std::mem::take).unwrap_or_default().into_iter().map(|(_, d)| d).collect()
}

/// What the client sent since the last call, of one opcode's low and high byte.
fn sent_op(p: &mut Play, lo: u8, hi: u8) -> Vec<Vec<u8>> {
    sent(p).into_iter().filter(|d| d.len() >= 2 && d[0] == lo && d[1] == hi).collect()
}

/// A hidden bank session of some mod: the game's mode reads 0 while the server's bank is open for it.
fn hide_a_session(p: &mut Play) {
    let _ = p;
    assert!(window_takeover::takeover(7, "mod", TakeoverKind::Bank, TakeoverScope::Own).is_ok());
    assert!(window_takeover::activate_hidden_for_test(7, TakeoverKind::Bank, 3));
    assert!(window_takeover::is_hidden_active(TakeoverKind::Bank));
}

fn merc_items() -> Vec<net::mercwin::MercRecord> {
    vec![item(7, WORN, "Mithril Breastplate", 5, 5), item(9, CARRIED, "Buckler", 13, -1), item(11, STOCK, "Healing Potion", 20, -1)]
}

fn open_merc(p: &mut Play) {
    p.session.merc_windows = true;
    p.session.mercs = net::session::Mercs::read(&[1, 1, 1, 0, 3, b'K', b'e', b'l']);
    assert!(p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items())));
}

fn dye_open(token: u32, alpha: bool) -> Vec<u8> {
    let mut v = vec![net::dyepick::OPEN];
    v.extend(token.to_le_bytes());
    v.push(0); // a character's
    v.push(alpha as u8);
    v.extend(0x1122_33FFu32.to_le_bytes());
    v.push(4);
    v.extend(b"Dye!");
    v.push(1);
    v.push(0); // slot 0
    v.push(0); // no palette
    v
}

/// The picker up, as the server's open and the next HUD frame make it.
fn open_dye(p: &mut Play, token: u32, alpha: bool) {
    p.dyepick_opcode(&dye_open(token, alpha));
    let (v, mut r) = (vui(), NullRaster);
    p.run_dyepick(&v, &mut r);
}

fn rig() -> (Play, Host) {
    let p = ready();
    let host = Host::with_test_capabilities(&[
        "eqoa.actions.*",
        "eqoa.merc.get",
        "eqoa.dye.get",
        "eqoa.fishing.get",
        "eqoa.windows.session",
        "eqoa.events.on",
    ])
    .unwrap();
    host.execute(
        r#"
        results, closed = {}, {}
        eqoa.events.on("action.result", function(e) results[#results + 1] = e.data end)
        eqoa.events.on("confirm.closed", function(e) closed[#closed + 1] = e.data end)
        evs = {}
        for _, n in ipairs({"merc.changed", "dye.changed", "fishing.changed"}) do
            eqoa.events.on(n, function(e) evs[#evs + 1] = n .. ":" .. tostring(e.data.open) .. ":" .. tostring(e.data.revision ~= nil) end)
        end
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function() last_req, last_err = next_fn() end)
        "#,
    )
    .unwrap();
    (p, host)
}

fn step(p: &mut Play, host: &Host) {
    super::super::begin_iteration(p, true);
    native_events::dispatch(host).unwrap();
}

fn press_9(host: &Host) {
    CORE.with(|c| {
        c.borrow_mut().emit("input.key", serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}))
    });
    native_events::dispatch(host).unwrap();
}

/// The mod asks in a player gesture (a key press), the game steps, the mod hears. The result's `ok`, `code`.
fn ask(p: &mut Play, host: &Host, code: &str) -> (bool, String) {
    host.execute(&format!("results = {{}}; closed = {{}}; last_err = nil; last_req = nil; next_fn = function() {code} end")).unwrap();
    press_9(host);
    step(p, host);
    host.lua
        .load("local r = results[#results]; if r == nil then return false, last_err and last_err.code or 'none' end return r.ok == true, r.code or ''")
        .eval()
        .unwrap()
}

fn key(k: NamedKey) {
    assert!(confirm::key(&Key::Named(k)));
}

// ---- windows the server opens over a hidden session ---------------------------------------------------------------

/// A mercenary's window opened by the server while a hidden session holds the game is not opened over it: the game
/// does not open one over any window. The state is kept, and with the hidden session gone the same open works.
/// Negative control: without the hook, the first assertion (mode stays 0) fails, the window opens over the session.
#[test]
fn a_mercenary_window_does_not_open_over_a_hidden_session() {
    let mut p = ready();
    hide_a_session(&mut p);
    open_merc(&mut p);
    assert_eq!(p.mode, 0, "the game's mode stays plain: nothing opened over the hidden session");
    assert!(p.merc.window.is_some(), "the state is kept: a later Items > Inventory shows it");
    let log = window_takeover::take_log_for_test().join("\n");
    assert!(log.contains("mercenary window") && log.contains("hidden session"), "{log}");
    // the session ends: the open that waited is made, not lost (a tick, with no new packet)
    window_takeover::set_hidden_inactive(TakeoverKind::Bank);
    tick(&mut p, true);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "the waiting inventory window opens when the hidden session ends");
    let (v, mut r) = (vui(), NullRaster);
    p.run_merc_windows(&v, &mut r);
    // the control: a window the server opens with no hidden session opens at once, as before
    p.mode = 0;
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items()));
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE);
    // the spells window waits the same way, and a hire gone while it waits opens nothing
    p.mode = 0;
    hide_a_session(&mut p);
    p.merc_win_opcode(net::mercwin::OP_MERC_SPELLS_STATE, &spells_body(OPEN, &[(950, 5, -1)], [0; SLOTS]));
    assert_eq!(p.mode, 0, "the spell window does not open over it either");
    window_takeover::set_hidden_inactive(TakeoverKind::Bank);
    tick(&mut p, true);
    assert_eq!(p.mode, crate::play::mercplay::SPELLS_MODE);
    p.mode = 0;
    hide_a_session(&mut p);
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items()));
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(net::mercwin::GONE, 1, "Kel", &[]));
    window_takeover::set_hidden_inactive(TakeoverKind::Bank);
    tick(&mut p, true);
    assert_eq!(p.mode, 0, "the hire is gone: nothing opens");
}

/// The dye picker waits where the game keeps it waiting (a window up) and opens when the hidden session ends.
/// Negative control: without the hook the picker opens at once, mode 63 over the session.
#[test]
fn the_dye_picker_waits_for_a_hidden_session_to_end() {
    let mut p = ready();
    hide_a_session(&mut p);
    p.dyepick_opcode(&dye_open(0xAABB_CCDD, true));
    let (v, mut r) = (vui(), NullRaster);
    for _ in 0..3 {
        p.run_dyepick(&v, &mut r);
    }
    assert_eq!(p.mode, 0, "waiting, not over the hidden session");
    assert!(!p.dyepick.picker.open);
    window_takeover::set_hidden_inactive(TakeoverKind::Bank);
    p.run_dyepick(&v, &mut r);
    assert_eq!(p.mode, crate::play::dyeplay::MODE, "the session ended: the picker opens, as when a game window closes");
    assert_eq!(p.dyepick.open.as_ref().map(|o| o.token), Some(0xAABB_CCDD));
}

/// A fishing session that starts over a hidden session is cancelled to the server, as the game cancels one that
/// starts under another window. Negative control: without the hook mode 36 opens and nothing is cancelled. The
/// control after it: with no hidden session the session opens and nothing is cancelled.
#[test]
fn a_fishing_session_over_a_hidden_session_is_cancelled_as_under_any_window() {
    let mut p = ready();
    hide_a_session(&mut p);
    sent(&mut p);
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    assert_eq!(p.mode, 0);
    assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::sub_msg(2)], "the game's own cancel, 0x0F01 2");
    assert!(p.chat.iter().any(|(t, _)| t.starts_with("Fishing stopped: a mod window was busy")), "the player is told why");
    window_takeover::set_hidden_inactive(TakeoverKind::Bank);
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    assert_eq!(p.mode, 36, "no hidden session: the window opens as before");
    assert!(sent_op(&mut p, 0x01, 0x0F).is_empty());
}

// ---- the mercenary's requests ---------------------------------------------------------------------------------------

/// Equip, Unequip, Take Back and a stock take send the bytes the window's own menu sends (the same literal the game's
/// window test pins), one at a time, only for a record the merc holds in that way.
/// Negative control: dropping the record check makes the stale ids reach the server.
#[test]
fn merc_requests_are_the_windows_own_bytes_one_at_a_time() {
    let mut p = ready();
    open_merc(&mut p);
    sent(&mut p);
    assert!(matches!(dispatch(&mut p, &A11Action::MercEquip { id: 9 }), DispatchOutcome::Completed { .. }));
    assert_eq!(sent_op(&mut p, 0x73, 0x7E), vec![vec![0x73, 0x7E, 1, 3, 9, 0, 0, 0, 0xFF]], "the window's Equip, from its own test");
    assert!(p.merc.waiting);
    assert!(matches!(dispatch(&mut p, &A11Action::MercTake { id: 9 }), DispatchOutcome::Refused { code: "busy", .. }), "one ask at a time");
    assert!(sent(&mut p).is_empty());
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_RESULT, &[0x73, 3, 1]);
    // each in its kind
    for (action, code) in [
        (A11Action::MercEquip { id: 7 }, "stale_handle"),
        (A11Action::MercUnequip { id: 9 }, "stale_handle"),
        (A11Action::MercTake { id: 99 }, "stale_handle"),
        (A11Action::MercStock { id: 9, count: 1 }, "stale_handle"),
    ] {
        assert!(matches!(dispatch(&mut p, &action), DispatchOutcome::Refused { code: c, .. } if c == code), "{action:?}");
    }
    assert!(sent(&mut p).is_empty(), "nothing went for a record that is not there");
    assert!(matches!(dispatch(&mut p, &A11Action::MercUnequip { id: 7 }), DispatchOutcome::Completed { .. }));
    assert_eq!(sent_op(&mut p, 0x73, 0x7E), vec![crate::mercwnd::ask_bytes(crate::mercwnd::Ask::Unequip(7), 1)]);
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_RESULT, &[0x73, 4, 1]);
    assert!(matches!(dispatch(&mut p, &A11Action::MercStock { id: 11, count: 1 }), DispatchOutcome::Completed { .. }));
    assert_eq!(sent_op(&mut p, 0x73, 0x7E), vec![crate::mercwnd::ask_bytes(crate::mercwnd::Ask::Stock(11, 1), 1)]);
}

/// Upstream's layout 2 sends a merc's carried food and drink as the record kind USE.
/// To a mod it is still "carried" (the `eqoa/1` schema has no new kind), and Take Back takes it as it takes any carried
/// record. Negative control: before the fix its kind read "other" and Take Back refused it as a stale handle.
#[test]
fn review_a_mercs_carried_food_reads_carried_and_is_taken_back() {
    let mut p = ready();
    p.session.merc_windows = true;
    p.session.mercs = net::session::Mercs::read(&[1, 1, 1, 0, 3, b'K', b'e', b'l']);
    let mut items = merc_items();
    items.push(item(15, net::mercwin::USE, "Fresh Bread", 3, -1));
    assert!(p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &items)));
    let state = merc_state(&p).expect("the merc's window is up");
    let kinds: Vec<(i64, String)> = state["inventory"]["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["id"].as_i64().unwrap(), r["kind"].as_str().unwrap().to_string()))
        .collect();
    assert!(kinds.contains(&(15, "carried".into())), "the meal is a carried record: {kinds:?}");
    assert!(kinds.contains(&(9, "carried".into())) && kinds.contains(&(7, "worn".into())), "control: the others keep their kinds");
    sent(&mut p);
    assert!(matches!(dispatch(&mut p, &A11Action::MercTake { id: 15 }), DispatchOutcome::Completed { .. }), "Take Back takes the meal");
    assert_eq!(sent_op(&mut p, 0x73, 0x7E), vec![crate::mercwnd::ask_bytes(crate::mercwnd::Ask::Take(15), 1)]);
}

/// Memorizing onto one of the ten slots sends the spell window's own bytes (the literal its own test pins); a spell
/// that is not in the book, and a state the server has not sent, are refused.
#[test]
fn merc_spell_slots_are_the_windows_own_bytes() {
    let mut p = ready();
    p.session.merc_windows = true;
    assert!(matches!(dispatch(&mut p, &A11Action::MercSpellsClear), DispatchOutcome::Refused { code: "not_ready", .. }), "no state yet");
    p.merc_win_opcode(net::mercwin::OP_MERC_SPELLS_STATE, &spells_body(0, &[(950, 5, -1), (951, 8, -1)], [0; SLOTS]));
    sent(&mut p);
    assert!(matches!(dispatch(&mut p, &A11Action::MercSpellSet { slot: 0, spell: 950 }), DispatchOutcome::Completed { .. }));
    assert_eq!(sent_op(&mut p, 0x76, 0x7E), vec![vec![0x76, 0x7E, 1, 2, 0, 0xB6, 3, 0, 0]], "Ice Bolt (950) onto slot 0, as the window's own test");
    assert!(matches!(dispatch(&mut p, &A11Action::MercSpellSet { slot: 1, spell: 12345 }), DispatchOutcome::Refused { code: "stale_handle", .. }));
    assert!(matches!(dispatch(&mut p, &A11Action::MercSpellSet { slot: 10, spell: 950 }), DispatchOutcome::Refused { code: "out_of_range", .. }));
    assert!(sent(&mut p).is_empty());
    assert!(matches!(dispatch(&mut p, &A11Action::MercSpellsClear), DispatchOutcome::Completed { .. }));
    assert_eq!(sent_op(&mut p, 0x76, 0x7E), vec![net::mercwin::spells_ask(1, net::mercwin::SPELLS_CLEAR, 0, 0)]);
}

/// Dismissing a mercenary is asked first: the call sends nothing, only the player's Yes sends 0x7E5C (the game's own
/// entry's bytes), and a No sends nothing. Negative control: an unasked dismissal would send at the call.
#[test]
fn dismissing_a_mercenary_asks_the_player_first() {
    let (mut p, host) = rig();
    open_merc(&mut p);
    sent(&mut p);
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.merc_dismiss()");
    assert!(ok, "asked");
    assert!(sent(&mut p).is_empty(), "nothing is sent by the call");
    let q = confirm::current_for_test().expect("the question is up");
    assert!(!q.yes && q.act.kind() == "merc_dismiss", "starts on No: {}", q.text);
    key(NamedKey::Escape);
    step(&mut p, &host);
    assert!(sent(&mut p).is_empty(), "No sends nothing");
    host.execute("assert(closed[1].kind == 'merc_dismiss' and closed[1].answer == 'no')").unwrap();
    ask(&mut p, &host, "return eqoa.actions.merc_dismiss()");
    key(NamedKey::ArrowRight);
    key(NamedKey::Enter);
    step(&mut p, &host);
    assert_eq!(sent_op(&mut p, 0x5C, 0x7E), vec![vec![0x5C, 0x7E, 1]], "the Start menu entry's own bytes");
    host.execute("assert(closed[1].answer == 'yes')").unwrap();
    // with no merc of the player's out, the question is not even asked
    p.session.mercs = None;
    let (ok, code) = ask(&mut p, &host, "return eqoa.actions.merc_dismiss()");
    assert!(!ok && code == "not_ready", "{code}");
    assert!(!confirm::is_open());
}

// ---- the dye picker --------------------------------------------------------------------------------------------------

/// A colour is applied only with the picker's own token, echoed exactly, after the player's Yes: the bytes are the
/// picker's OK. A token that is not the picker's is refused before any question. A No sends nothing; Cancel goes at
/// once with the picker's cancel bytes. Negative control: an unchecked token would reach the server wrong.
#[test]
fn the_dye_picker_echoes_its_token_and_asks_before_a_colour() {
    let (mut p, host) = rig();
    open_dye(&mut p, 0xAABB_CCDD, false);
    assert_eq!(p.mode, crate::play::dyeplay::MODE);
    sent(&mut p);
    let (ok, code) = ask(&mut p, &host, "return eqoa.actions.dye_pick(0x11111111, 0x336699FF)");
    assert!(!ok && code == "stale_handle", "a token that is not the picker's: {code}");
    assert!(!confirm::is_open());
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.dye_pick(0xAABBCCDD, 0x33669900)");
    assert!(ok);
    assert!(sent(&mut p).is_empty(), "asking sends nothing");
    let q = confirm::current_for_test().unwrap();
    assert!(q.text.contains("#336699") && !q.yes, "{}", q.text);
    key(NamedKey::Escape);
    step(&mut p, &host);
    assert!(sent(&mut p).is_empty() && p.dyepick.picker.open, "No: the picker stays as it was");
    ask(&mut p, &host, "return eqoa.actions.dye_pick(0xAABBCCDD, 0x33669900)");
    key(NamedKey::ArrowRight);
    key(NamedKey::Enter);
    step(&mut p, &host);
    // alpha is not the player's to choose here: FF, as the picker sends it
    assert_eq!(sent_op(&mut p, 0x96, 0x7E), vec![net::dyepick::picked(0xAABB_CCDD, 0x3366_99FF)]);
    assert!(!p.dyepick.picker.open && p.mode == 0, "the picker is down, as after its OK");
    // a second pick after the picker is down has nothing to answer
    let (ok, code) = ask(&mut p, &host, "return eqoa.actions.dye_pick(0xAABBCCDD, 0x336699FF)");
    assert!(!ok && code == "window_closed", "{code}");
}

#[test]
fn the_dye_picker_cancel_and_the_reads() {
    let (mut p, host) = rig();
    open_dye(&mut p, 0x0000_0102, true);
    step(&mut p, &host);
    host.execute(
        "local d = eqoa.dye.get(); assert(d.token == 0x102 and d.target == 'character' and d.title == 'Dye!' and d.open == true and d.alpha == true, d and d.title)",
    )
    .unwrap();
    sent(&mut p);
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.dye_cancel(0x102)");
    assert!(ok);
    assert_eq!(sent_op(&mut p, 0x96, 0x7E), vec![net::dyepick::cancelled(0x102)], "the picker's own Cancel");
    assert_eq!(p.mode, 0);
    step(&mut p, &host);
    host.execute("assert(eqoa.dye.get() == nil)").unwrap();
    // the open and the close are one stream: told when the picker came up and when it went
    host.execute("assert(evs[1] == 'dye.changed:true:true' and evs[#evs] == 'dye.changed:false:true', table.concat(evs, ' '))").unwrap();
}

// ---- fishing ---------------------------------------------------------------------------------------------------------

fn fishing(p: &mut Play) {
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    assert_eq!(p.mode, 36);
    sent(p);
}

/// Reel, Pull and Keep send the catch window's own bytes; a second one waits for the server; Cancel is the Escape key's
/// (0x0F01 2, or 4 with a catch on the line). Negative control: with no guard a repeat would go out twice.
#[test]
fn fishing_requests_are_the_windows_own_bytes_and_not_repeated() {
    let mut p = ready();
    fishing(&mut p);
    // nothing on the line: no reel, keep or pull
    assert!(matches!(dispatch(&mut p, &A11Action::FishReel), DispatchOutcome::Refused { code: "not_ready", .. }));
    p.fish.part.state = state::CAUGHT;
    p.fish.wnd.list_visible = true;
    let mut one = net::dump::NetItem { quantity: 3, equip_slot: -1, quick_slot: -1, inv_index: 10, ..Default::default() };
    one.item.name = "Perch".into();
    p.fish.part.catch.items.push(one);
    assert!(matches!(dispatch(&mut p, &A11Action::FishReel), DispatchOutcome::Completed { .. }));
    assert_eq!(sent(&mut p), vec![crate::fishing::sub_msg(3)], "the list's top row");
    assert!(matches!(dispatch(&mut p, &A11Action::FishReel), DispatchOutcome::Refused { code: "busy", .. }));
    assert!(matches!(dispatch(&mut p, &A11Action::FishPull), DispatchOutcome::Refused { code: "busy", .. }));
    assert!(sent(&mut p).is_empty(), "not replayed");
    // the server answers (its catch changes): the next may go
    p.fish.part.catch.items.clear();
    assert!(matches!(dispatch(&mut p, &A11Action::FishPull), DispatchOutcome::Completed { .. }));
    assert_eq!(sent(&mut p), vec![crate::fishing::sub_msg(4)]);
    // keep: a row of the catch, with its count, as the list's pick sends
    let mut again = net::dump::NetItem { quantity: 3, equip_slot: -1, quick_slot: -1, inv_index: 10, ..Default::default() };
    again.item.name = "Perch".into();
    p.fish.part.catch.items.push(again);
    p.fish.part.state = state::CAUGHT;
    assert!(matches!(dispatch(&mut p, &A11Action::FishKeep { slot: 5 }), DispatchOutcome::Refused { code: "out_of_range", .. }));
    assert!(matches!(dispatch(&mut p, &A11Action::FishKeep { slot: 0 }), DispatchOutcome::Completed { .. }));
    assert_eq!(sent(&mut p), vec![crate::fishing::keep_msg(10, 3)]);
    assert_eq!(p.fish.part.state, state::KEEPING);
    // the server answers the keep: the catch is gone and the line waits again; the guard lets go with no help from here
    p.fish.part.catch.items.clear();
    p.fish.part.state = state::WAITING;
    tick(&mut p, false);
    // Escape at a waiting line is 2
    assert!(matches!(dispatch(&mut p, &A11Action::FishCancel), DispatchOutcome::Completed { .. }));
    assert_eq!(sent(&mut p), vec![crate::fishing::sub_msg(2)]);
    // a cancel is never held back (the player can always get out), so a second one goes too
    assert!(matches!(dispatch(&mut p, &A11Action::FishCancel), DispatchOutcome::Completed { .. }));
    sent(&mut p);
    // the server stops the session; a new one starts at the very same (waiting, no catch): cancel works again.
    // Negative control: the old guard never let go and refused here for the whole second session.
    p.fish.part.state = state::OFF;
    tick(&mut p, false);
    p.fish.part.state = state::WAITING;
    tick(&mut p, false);
    assert!(matches!(dispatch(&mut p, &A11Action::FishCancel), DispatchOutcome::Completed { .. }), "second session");
    assert_eq!(sent(&mut p), vec![crate::fishing::sub_msg(2)]);
    p.fish.part.state = state::OFF;
    tick(&mut p, false);
    p.fish.part.state = state::WAITING;
    tick(&mut p, false);
    // two catches of the same size, each reeled: the second is not refused
    for round in 0..2 {
        let mut fish = net::dump::NetItem { quantity: 1, equip_slot: -1, quick_slot: -1, inv_index: 20 + round, ..Default::default() };
        fish.item.name = "Perch".into();
        p.fish.part.catch.items.push(fish);
        p.fish.part.state = state::CAUGHT;
        p.fish.wnd.list_visible = true;
        tick(&mut p, false);
        assert!(matches!(dispatch(&mut p, &A11Action::FishReel), DispatchOutcome::Completed { .. }), "catch {round}");
        assert_eq!(sent(&mut p), vec![crate::fishing::sub_msg(3)]);
        p.fish.part.catch.items.clear();
        p.fish.part.state = state::WAITING;
        tick(&mut p, false);
    }
    // Escape with a catch on the line is 4
    let mut last = net::dump::NetItem { quantity: 1, equip_slot: -1, quick_slot: -1, inv_index: 30, ..Default::default() };
    last.item.name = "Perch".into();
    p.fish.part.catch.items.push(last);
    p.fish.part.state = state::CAUGHT;
    tick(&mut p, false);
    assert!(matches!(dispatch(&mut p, &A11Action::FishCancel), DispatchOutcome::Completed { .. }));
    assert_eq!(sent(&mut p), vec![crate::fishing::sub_msg(4)]);
}

/// The cast is the game's window's own: the call presses its key, the meter and its clock are the window's, and a mod
/// has no way to give a power. Release needs a cast under way; a cast under way is not started again; none of it
/// without the window up.
#[test]
fn fishing_cast_is_the_windows_own_key_never_a_chosen_power() {
    let mut p = ready();
    assert!(matches!(dispatch(&mut p, &A11Action::FishCast), DispatchOutcome::Refused { code: "window_closed", .. }), "no window");
    fishing(&mut p);
    p.fish.part.state = state::WAITING;
    assert!(matches!(dispatch(&mut p, &A11Action::FishRelease), DispatchOutcome::Refused { code: "not_ready", .. }), "nothing cast yet");
    assert!(matches!(dispatch(&mut p, &A11Action::FishCast), DispatchOutcome::Completed { detail: Some(d) } if d["pressed"] == true));
    assert!(sent(&mut p).is_empty(), "the throw is the window's: nothing goes to the server at the press");
    p.fish.wnd.cast(0);
    assert!(matches!(dispatch(&mut p, &A11Action::FishCast), DispatchOutcome::Refused { code: "busy", .. }), "a cast is under way");
    // the release is the game's own second press of the same key (the window throws when its meter comes round)
    assert!(matches!(dispatch(&mut p, &A11Action::FishRelease), DispatchOutcome::Completed { detail: Some(d) } if d["pressed"] == true));
    // the action API has no argument for a power: a number given is no power, it is an argument error
    let (_p2, host) = rig();
    host.execute("local ok, e = eqoa.actions.fishing_cast(60); assert(ok == nil and e and e.code == 'invalid_argument', e and e.code)").unwrap();
}

/// The three reads, and nil when there is nothing to read; a merc's records and slots as the window holds them.
#[test]
fn the_reads_say_what_the_windows_hold() {
    let (mut p, host) = rig();
    step(&mut p, &host);
    host.execute("assert(eqoa.merc.get() == nil and eqoa.dye.get() == nil and eqoa.fishing.get() == nil)").unwrap();
    open_merc(&mut p);
    p.mode = 0;
    p.merc_win_opcode(net::mercwin::OP_MERC_SPELLS_STATE, &spells_body(0, &[(950, 5, 1)], [0; SLOTS]));
    fishing(&mut p);
    p.fish.part.state = state::WAITING;
    step(&mut p, &host);
    host.execute(
        r#"
        local m = eqoa.merc.get()
        assert(m.available == true and m.own_out == true and m.inventory.open == false and m.inventory.name == 'Kel')
        assert(#m.inventory.records == 3 and m.inventory.records[2].kind == 'carried' and m.inventory.records[2].id == 9)
        assert(m.inventory.records[3].kind == 'stock' and m.spells.spells[1].id == '950')
        assert(type(m.inventory.records[2].item_id) == 'string' and #m.spells.slots == 10 and type(m.spells.slots[1]) == 'string', 'item and spell ids are Id strings')
        local f = eqoa.fishing.get()
        assert(f.open == true and f.state == 'waiting' and f.casting == false and f.perfect_from == 56 and f.perfect_to == 63)
        "#,
    )
    .unwrap();
    // the revision only moves when a field does
    host.execute("local seen = table.concat(evs, ' '); assert(seen:find('merc.changed:false:true') and seen:find('fishing.changed:true:true'), seen)").unwrap();
    host.execute("rev = eqoa.merc.get().revision").unwrap();
    step(&mut p, &host);
    host.execute("assert(eqoa.merc.get().revision == rev)").unwrap();
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(net::mercwin::GONE, 1, "Kel", &[]));
    step(&mut p, &host);
    host.execute("assert(eqoa.merc.get().revision ~= rev and eqoa.merc.get().inventory == nil)").unwrap();
}

/// A mod that does not declare a capability cannot read or act; with no mod the game's windows are what they were.
#[test]
fn capabilities_are_checked_and_the_games_windows_are_unchanged() {
    let p = ready();
    let host = Host::with_test_capabilities(&["eqoa.merc.get"]).unwrap();
    host.execute("assert(eqoa.merc.get() == nil)").unwrap();
    host.execute("local v, e = eqoa.dye.get(); assert(v == nil and e ~= nil and e.code == 'permission_denied', e and e.code)").unwrap();
    host.execute("local r, e = eqoa.actions.merc_dismiss(); assert(r == nil and e ~= nil and e.code == 'permission_denied', e and e.code)").unwrap();
    // no hidden session, no mod: the three hooks say "open" (the game as before)
    assert!(!blocked("mercenary window"));
    drop(p);
}

// ---- takeover kinds: the server's windows held by a mod ----------------------------------------------------------------

fn hold(host: &Host, kind: TakeoverKind) -> u64 {
    let vm = native_events::bus(&host.lua).borrow().vm;
    assert!(window_takeover::takeover(vm, "mod", kind, TakeoverScope::All).is_ok());
    vm
}

/// The packet bytes the game handles, as the event the client's hooks see.
fn dye_packet(bytes: Vec<u8>) -> net::session::Event {
    net::session::Event::Opcode { op: net::dyepick::OP_DYE_PICKER, data: bytes }
}

fn session_ok(host: &Host, kind: &str) -> bool {
    host.lua.load(format!("return eqoa.windows.session('{kind}') ~= nil")).eval().unwrap()
}

/// A mercenary window the server opens while a mod holds `mercenary_items` is the mod's session, not the game's
/// window; its data follows the window's state; the server's gone flag ends it. Negative control: with no claim the
/// same packet puts the game in mode 61 (the first assertion of the control).
#[test]
fn a_held_mercenary_inventory_is_a_session_and_follows_the_servers_state() {
    let (mut p, host) = rig();
    // the control: no claim, the game's window opens
    open_merc(&mut p);
    post_event(&mut p);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "control: unclaimed, the game's own window");
    p.mode = 0;
    p.merc_items_open(false);
    hold(&host, TakeoverKind::MercItems);
    host.execute("ev = {}; eqoa.events.on('windows.session', function(e) ev[#ev + 1] = e.data.phase .. ':' .. tostring(e.data.kind) .. ':' .. tostring(e.data.reason) end)").unwrap();
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items()));
    post_event(&mut p);
    assert_eq!(p.mode, 0, "held: the game's window is not up");
    step(&mut p, &host);
    host.execute("local s = assert(eqoa.windows.session('mercenary_items')); assert(s.origin == 'server' and s.data.inventory.name == 'Kel' and #s.data.inventory.records == 3 and s.data.inventory.open == true)").unwrap();
    // the server changes a record: the session's data follows (told as changed)
    let two = vec![item(7, WORN, "Mithril Breastplate", 5, 5), item(9, CARRIED, "Buckler", 13, -1)];
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(0, 1, "Kel", &two));
    step(&mut p, &host);
    host.execute("assert(#eqoa.windows.session('mercenary_items').data.inventory.records == 2); assert(ev[#ev]:find('changed:mercenary_items'), ev[#ev])").unwrap();
    // the hire is gone
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(net::mercwin::GONE, 1, "Kel", &[]));
    step(&mut p, &host);
    host.execute("assert(eqoa.windows.session('mercenary_items') == nil and ev[#ev] == 'closed:mercenary_items:server', ev[#ev])").unwrap();
}

/// A mercenary window opened from the native roster and taken by a mod does not leave the way back to the roster
/// set: closing an unrelated merc window afterwards does not pop the roster up. Negative control: without the clear
/// (the `before` check) the flag is still set when the window is taken.
#[test]
fn a_taken_mercenary_window_does_not_leave_the_way_back_to_the_roster() {
    let (mut p, host) = rig();
    p.session.merc_menu = true;
    hold(&host, TakeoverKind::MercItems);
    p.mode = crate::mercenarymenu::MODE;
    LOCAL.with(|l| l.borrow_mut().pre_mode = p.mode); // what the game's event hook notes before it handles the packet
    open_merc(&mut p);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "before: the game opened its window from the roster");
    post_event(&mut p);
    assert_eq!(p.mode, crate::mercenarymenu::MODE, "the roster stays as it was beside the mod's window");
    // later, a merc window of the game's own from plain play, closed
    p.mode = crate::play::mercplay::ITEMS_MODE;
    p.mercenary_child_closed();
    assert_eq!(p.mode, 0, "closing it does not pop the roster up");
}

/// Closing a held inventory window sends what the game's own close sends (0x7E73 7, the window's test pins the same
/// bytes); `pass` and a released claim give the window back to the game (nothing is lost); asking for the window while
/// a hidden session is up still gives the mod its session. Negative control: without the give, the passed window never
/// opens (mode stays 0).
#[test]
fn closing_passing_and_releasing_a_held_mercenary_window() {
    let (mut p, host) = rig();
    let vm = hold(&host, TakeoverKind::MercItems);
    hide_a_session(&mut p);
    open_merc(&mut p);
    post_event(&mut p);
    step(&mut p, &host);
    assert!(session_ok(&host, "mercenary_items"), "the mod's session even over a hidden session");
    window_takeover::set_hidden_inactive(TakeoverKind::Bank);
    sent(&mut p);
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.close_window(eqoa.windows.session('mercenary_items').ref)");
    assert!(ok);
    assert_eq!(sent_op(&mut p, 0x73, 0x7E), vec![vec![0x73, 0x7E, 1, 7]], "the game's own close of the window");
    assert!(!session_ok(&host, "mercenary_items"));
    // a second opening, passed to the game
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items()));
    post_event(&mut p);
    step(&mut p, &host);
    assert_eq!(p.mode, 0);
    host.execute("assert(eqoa.windows.pass(eqoa.windows.session('mercenary_items').ref))").unwrap();
    step(&mut p, &host);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "passed: the game's own window opens");
    assert!(!session_ok(&host, "mercenary_items"));
    // a third, then the claim is released: the game's window, not a lost window
    p.mode = 0;
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items()));
    post_event(&mut p);
    step(&mut p, &host);
    assert_eq!((p.mode, session_ok(&host, "mercenary_items")), (0, true));
    assert!(window_takeover::release(vm, TakeoverKind::MercItems));
    step(&mut p, &host);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "released: the window comes back as the game's");
}

/// The dye picker a mod holds: a session with the token, the game's picker not up; Cancel sends the picker's own
/// bytes; the colour asks first and goes out with the picker's token; the server's close ends the session; `pass`
/// opens the game's picker. Negative control: without the claim the picker opens natively (mode 63).
#[test]
fn a_held_dye_picker_is_a_session_with_the_pickers_own_answers() {
    let (mut p, host) = rig();
    // control: no claim
    open_dye(&mut p, 0x0000_0001, true);
    assert_eq!(p.mode, crate::play::dyeplay::MODE, "control: the game's picker");
    p.dyepick_done(PickerUp::Cancel);
    sent(&mut p);
    hold(&host, TakeoverKind::DyePicker);
    let up = |p: &mut Play, token: u32| {
        let bytes = dye_open(token, false);
        pre_event(p, &dye_packet(bytes.clone()));
        p.dyepick_opcode(&bytes);
        post_event(p);
        let (v, mut r) = (vui(), NullRaster);
        p.run_dyepick(&v, &mut r);
    };
    up(&mut p, 0xAABB_CCDD);
    assert_eq!((p.mode, p.dyepick.picker.open), (0, false), "held: not the game's window");
    step(&mut p, &host);
    host.execute("local s = eqoa.windows.session('dye_picker'); assert(s.data.token == 0xAABBCCDD and s.data.open == true); assert(eqoa.dye.get().token == 0xAABBCCDD)").unwrap();
    let (ok, code) = ask(&mut p, &host, "return eqoa.actions.dye_pick(0x1, 0x336699FF)");
    assert!(!ok && code == "stale_handle", "{code}");
    // a colour asks first, then the picker's own OK bytes
    ask(&mut p, &host, "return eqoa.actions.dye_pick(0xAABBCCDD, 0x33669900)");
    assert!(sent(&mut p).is_empty(), "asking sends nothing");
    key(NamedKey::ArrowRight);
    key(NamedKey::Enter);
    step(&mut p, &host);
    assert_eq!(sent_op(&mut p, 0x96, 0x7E), vec![net::dyepick::picked(0xAABB_CCDD, 0x3366_99FF)]);
    assert!(!session_ok(&host, "dye_picker"));
    // Cancel at once
    up(&mut p, 0x0000_0102);
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.dye_cancel(0x102)");
    assert!(ok);
    assert_eq!(sent_op(&mut p, 0x96, 0x7E), vec![net::dyepick::cancelled(0x102)]);
    // the server closes it
    up(&mut p, 0x0000_0103);
    let close = vec![net::dyepick::CLOSE, 3, 1, 0, 0];
    pre_event(&p, &dye_packet(close.clone()));
    p.dyepick_opcode(&close);
    post_event(&mut p);
    step(&mut p, &host);
    assert!(!session_ok(&host, "dye_picker"), "the server's close ended the session");
    // pass: the game's picker opens
    up(&mut p, 0x0000_0104);
    host.execute("assert(eqoa.windows.pass(eqoa.windows.session('dye_picker').ref))").unwrap();
    step(&mut p, &host);
    let (v, mut r) = (vui(), NullRaster);
    p.run_dyepick(&v, &mut r);
    assert_eq!((p.mode, p.dyepick.open.as_ref().map(|o| o.token)), (crate::play::dyeplay::MODE, Some(0x104)));
}

/// A fishing session a mod holds: the session instead of the game's window, a cast the game's meter runs (a mod picks
/// no power), the cast request the window itself would send, and a close that is the window's Escape. Negative control:
/// with no claim the window opens (mode 36).
#[test]
fn a_held_fishing_window_keeps_the_meter_and_sends_the_games_cast() {
    let (mut p, host) = rig();
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    post_event(&mut p);
    assert_eq!(p.mode, 36, "control: the game's window");
    p.mode = 0;
    p.fish.wnd.blur();
    p.fish.part.state = state::OFF;
    hold(&host, TakeoverKind::Fishing);
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    post_event(&mut p);
    assert_eq!(p.mode, 0);
    step(&mut p, &host);
    host.execute("assert(eqoa.windows.session('fishing').data.state == 'waiting')").unwrap();
    // pole and bait, as the game's cast checks them
    let mut pole = net::dump::NetItem { quantity: 1, equip_slot: 14, quick_slot: -1, cur_hp: 5, inv_index: 1, ..Default::default() };
    pole.item.wear_slot = 20;
    let mut bait = net::dump::NetItem { quantity: 3, equip_slot: 15, quick_slot: -1, inv_index: 2, ..Default::default() };
    bait.item.wear_slot = 21;
    p.dump.inventory.items = vec![pole, bait];
    sent(&mut p);
    assert!(matches!(dispatch(&mut p, &A11Action::FishCast), DispatchOutcome::Completed { .. }));
    assert!(p.fish.wnd.casting, "the game's own meter started, on the window's clock, with no window drawn");
    // the throw: the meter's power then is the game's (a release 1.6 s in), the splash asked for the walk's place
    let t = p.session.timer();
    p.fish.wnd.cast(t - 1600);
    assert!(matches!(dispatch(&mut p, &A11Action::FishRelease), DispatchOutcome::Completed { .. }));
    let zero = (vi::vect::Vect3::default(), vi::vect::Vect3::default());
    hidden_fishing_step(&mut p, zero);
    assert!(p.fish_water_owed(), "the splash asks for water, as the window's does");
    assert_eq!(sent_op(&mut p, 0x47, 0x00), vec![vec![0x47, 0x00, 65]], "PlayAction(65)");
    // the water was found and the splash is over: the window's cast request, with the quality the meter gave
    p.fish.wnd.splash_time -= 3000;
    p.fish.wnd.hit = true;
    hidden_fishing_step(&mut p, zero);
    assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::cast_msg(p.fish.wnd.quality)]);
    assert_eq!(p.fish.wnd.quality, crate::fishing::quality(p.fish.wnd.power), "the quality is the meter's, nothing else");
    // a close is the window's Escape
    p.fish.part.state = state::WAITING;
    sent(&mut p);
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.close_window(eqoa.windows.session('fishing').ref)");
    assert!(ok);
    assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::sub_msg(2)]);
    // the server stops the session
    p.fishing_opcode(crate::fishing::OP_IN, &[2]);
    step(&mut p, &host);
    assert!(!session_ok(&host, "fishing"));
}

// ---- ---------------------------------------------------------------------------------------------------------

fn merc_open_held(p: &mut Play, kind_mode: i32, host: &Host) {
    if kind_mode == crate::play::mercplay::ITEMS_MODE {
        p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items()));
    } else {
        p.merc_win_opcode(net::mercwin::OP_MERC_SPELLS_STATE, &spells_body(OPEN, &[(950, 5, -1)], [0; SLOTS]));
    }
    post_event(p);
    step(p, host);
}

/// H1: a window given back (or waiting) opens whatever the last state's flags say: the server clears the open flag with
/// every later state. Negative control: the old test of the open flag dropped both.
#[test]
fn r2_a_merc_window_given_back_or_waiting_opens_after_any_state_update() {
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::MercItems);
    merc_open_held(&mut p, crate::play::mercplay::ITEMS_MODE, &host);
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(0, 1, "Kel", &merc_items()));
    host.execute("assert(eqoa.windows.pass(eqoa.windows.session('mercenary_items').ref))").unwrap();
    step(&mut p, &host);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "passed after a state with no open flag: the game's window opens");
    // a plain wait behind a hidden session, with a state update in between
    let mut p = ready();
    hide_a_session(&mut p);
    open_merc(&mut p);
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(0, 1, "Kel", &merc_items()));
    window_takeover::set_hidden_inactive(TakeoverKind::Bank);
    tick(&mut p, true);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "the wait survives a state update");
}

/// H2 and M3: a fishing window given back with a catch on the line has its list; given back under another window it
/// waits (nothing is cancelled) and opens with the list; the idle limit does not run while something is on the line.
/// Negative control: the old give-back left no list, cancelled under a window, and idled out.
#[test]
fn r2_a_fishing_window_given_back_with_a_catch_is_usable() {
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::Fishing);
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    post_event(&mut p);
    step(&mut p, &host);
    let mut fish = net::dump::NetItem { quantity: 3, equip_slot: -1, quick_slot: -1, inv_index: 10, ..Default::default() };
    fish.item.name = "Perch".into();
    p.fish.part.catch.items.push(fish);
    p.fish.part.state = state::CAUGHT;
    // idle: two 100 s stretches in a row would pass the 120 s limit; something on the line keeps the session
    for _ in 0..2 {
        crate::modhost::api::dialog_sessions::age_for_test(std::time::Duration::from_secs(100));
        step(&mut p, &host);
    }
    assert!(session_ok(&host, "fishing"), "the idle limit does not run with a catch on the line");
    // given back under another window: waits, nothing is cancelled
    sent(&mut p);
    p.mode = 13;
    host.execute("assert(eqoa.windows.pass(eqoa.windows.session('fishing').ref))").unwrap();
    step(&mut p, &host);
    assert_eq!(p.mode, 13);
    assert!(sent_op(&mut p, 0x01, 0x0F).is_empty(), "no cancel: the session is not lost");
    assert!(p.chat.iter().any(|(t, _)| t.starts_with("Fishing:")), "the player is told");
    p.mode = 0;
    step(&mut p, &host);
    assert_eq!(p.mode, 36);
    assert!(p.fish.wnd.list_visible, "the catch's list is up: something can be done with the catch");
}

/// H3: closing a held fishing window with a catch on the line is the game's Escape: the catch is let go (4) and the
/// window stays until the server stops the session; closing again at a waiting line cancels (2) and ends it.
/// Negative control: the old close ended the session after the 4 and stranded the server's session.
#[test]
fn r2_closing_a_held_fishing_window_with_a_catch_keeps_it_until_the_server_answers() {
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::Fishing);
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    post_event(&mut p);
    step(&mut p, &host);
    p.fish.part.state = state::CAUGHT;
    sent(&mut p);
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.close_window(eqoa.windows.session('fishing').ref)");
    assert!(ok);
    assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::sub_msg(4)]);
    assert!(session_ok(&host, "fishing"), "the session stays: the server's fishing goes on");
    p.fish.part.state = state::WAITING;
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.close_window(eqoa.windows.session('fishing').ref)");
    assert!(ok);
    assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::sub_msg(2)]);
    assert!(!session_ok(&host, "fishing"));
}

/// M1 and M7: a window passed while another window is up waits for the game and is never made the mod's session by a
/// packet that comes meanwhile; two windows given back together both open, one after the other. Negative control: the
/// old single slot lost one, and the old wait bounced a pass back to the mod.
#[test]
fn r2_passed_merc_windows_wait_for_the_game_and_two_survive() {
    let (mut p, host) = rig();
    let vm = hold(&host, TakeoverKind::MercItems);
    hold(&host, TakeoverKind::MercSpells);
    merc_open_held(&mut p, crate::play::mercplay::ITEMS_MODE, &host);
    merc_open_held(&mut p, crate::play::mercplay::SPELLS_MODE, &host);
    // another game window is up: the pass waits
    p.mode = 13;
    host.execute("assert(eqoa.windows.pass(eqoa.windows.session('mercenary_items').ref))").unwrap();
    step(&mut p, &host);
    // a packet comes: the passed window is not taken for the mod
    p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items()));
    post_event(&mut p);
    step(&mut p, &host);
    assert!(!session_ok(&host, "mercenary_items"), "the game's window, not a new session of the mod");
    // the mod is disabled with the spells window still held: both come back, one at a time
    window_takeover::release_vm(vm);
    p.mode = 0;
    step(&mut p, &host);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE);
    p.mode = 0;
    step(&mut p, &host);
    assert_eq!(p.mode, crate::play::mercplay::SPELLS_MODE, "the second window was not lost");
}

/// M2: zoning leaves nothing of a held window in the new world: the picker's token is gone, so is a waiting window.
/// Negative control: the old state survived and `eqoa.dye.get()` still named the old zone's picker.
#[test]
fn r2_zoning_clears_the_held_dye_and_the_waiting_windows() {
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::DyePicker);
    let bytes = dye_open(0xAABB_CCDD, true);
    pre_event(&p, &dye_packet(bytes.clone()));
    p.dyepick_opcode(&bytes);
    post_event(&mut p);
    step(&mut p, &host);
    host.execute("assert(eqoa.dye.get().token == 0xAABBCCDD)").unwrap();
    p.world_change = Some(("zone".to_string(), crate::play::Spawn { pos: [0.0; 3], heading: 0.0, placing: crate::play::Placing::AsGiven }));
    step(&mut p, &host);
    p.world_change = None;
    window_takeover::release_all();
    step(&mut p, &host);
    host.execute("assert(eqoa.dye.get() == nil)").unwrap();
    assert!(LOCAL.with(|l| l.borrow().dye.is_none() && l.borrow().merc_waits.is_empty()));
}

/// M4: the one-request guard lets go at any answer of the fishing server, even one that changes nothing.
/// Negative control: the old guard stayed busy while state and catch size were the same.
#[test]
fn r2_the_fishing_guard_lets_go_at_any_answer() {
    let mut p = ready();
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    p.fish.part.state = state::CAUGHT;
    p.fish.wnd.list_visible = true;
    let mut fish = net::dump::NetItem { quantity: 3, equip_slot: -1, quick_slot: -1, inv_index: 10, ..Default::default() };
    fish.item.name = "Perch".into();
    p.fish.part.catch.items.push(fish);
    assert!(matches!(dispatch(&mut p, &A11Action::FishReel), DispatchOutcome::Completed { .. }));
    assert!(matches!(dispatch(&mut p, &A11Action::FishReel), DispatchOutcome::Refused { code: "busy", .. }));
    // the answer changes nothing the guard can see (a full pack)
    pre_event(&p, &net::session::Event::Opcode { op: crate::fishing::OP_IN, data: vec![4, 0, 0, 0, 0, 0, 0, 0, 0] });
    post_event(&mut p);
    assert!(matches!(dispatch(&mut p, &A11Action::FishReel), DispatchOutcome::Completed { .. }), "an answer arrived");
    // and a cancel is never held back
    assert!(matches!(dispatch(&mut p, &A11Action::FishCancel), DispatchOutcome::Completed { .. }));
}

/// M5, M6: a held fishing session starts over a hidden session (it is the mod's window, nothing is cancelled), and
/// walking more than 25 units from where it opened ends it with the game's cancel. Negative control: the old hook
/// cancelled the start, and a held session let the player walk away for good.
#[test]
fn r2_held_fishing_over_a_hidden_session_and_walking_away() {
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::Fishing);
    hide_a_session(&mut p);
    sent(&mut p);
    p.self_at = Some(([0.0, 0.0, 0.0], Default::default()));
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    post_event(&mut p);
    step(&mut p, &host);
    assert!(session_ok(&host, "fishing"), "the mod's window, even over a hidden session");
    assert!(sent_op(&mut p, 0x01, 0x0F).is_empty(), "not cancelled");
    p.self_at = Some(([30.0, 0.0, 0.0], Default::default()));
    host.execute("ev2 = {}; eqoa.events.on('windows.session', function(e) ev2[#ev2 + 1] = e.data.phase .. ':' .. tostring(e.data.reason) end)").unwrap();
    step(&mut p, &host);
    assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::sub_msg(2)], "the game's own cancel");
    host.execute("assert(ev2[#ev2] == 'closed:walked_away', ev2[#ev2])").unwrap();
}

/// L1, L2, L3, L8: no cast after the server's Stop; the merc's waiting flag is reset by a new session; a second dye open
/// cancels the first; the quality of a throw is pinned (1.6 s of the meter is a poor throw, 1.99 s a perfect one).
#[test]
fn r2_small_things() {
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::Fishing);
    hold(&host, TakeoverKind::MercItems);
    hold(&host, TakeoverKind::DyePicker);
    // L2
    p.merc.waiting = true;
    merc_open_held(&mut p, crate::play::mercplay::ITEMS_MODE, &host);
    assert!(!p.merc.waiting, "a new session starts with no answer owed");
    // L3
    let first = dye_open(0x11, true);
    pre_event(&p, &dye_packet(first.clone()));
    p.dyepick_opcode(&first);
    post_event(&mut p);
    sent(&mut p);
    let second = dye_open(0x22, true);
    pre_event(&p, &dye_packet(second.clone()));
    p.dyepick_opcode(&second);
    post_event(&mut p);
    assert_eq!(sent_op(&mut p, 0x96, 0x7E), vec![net::dyepick::cancelled(0x11)], "the game cancels the picker it replaces");
    // L8 and L1
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    post_event(&mut p);
    let mut pole = net::dump::NetItem { quantity: 1, equip_slot: 14, quick_slot: -1, cur_hp: 5, inv_index: 1, ..Default::default() };
    pole.item.wear_slot = 20;
    let mut bait = net::dump::NetItem { quantity: 3, equip_slot: 15, quick_slot: -1, inv_index: 2, ..Default::default() };
    bait.item.wear_slot = 21;
    p.dump.inventory.items = vec![pole, bait];
    let zero = (vi::vect::Vect3::default(), vi::vect::Vect3::default());
    for (ms, quality) in [(1600, 15), (1990, 0)] {
        let t = p.session.timer();
        p.fish.wnd.cast(t - ms);
        p.fish.wnd.release = true;
        p.fish.wnd.hit = false;
        hidden_fishing_step(&mut p, zero);
        assert_eq!(p.fish.wnd.quality, quality, "a release {ms} ms into the meter");
        p.fish.wnd.splash_time -= 3000;
        p.fish.wnd.hit = true;
        sent(&mut p);
        hidden_fishing_step(&mut p, zero);
        assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::cast_msg(quality)]);
        p.fish.part.state = state::WAITING;
    }
    // L1: after Stop (state OFF) a splash that ends sends no cast
    let t = p.session.timer();
    p.fish.wnd.cast(t - 1600);
    p.fish.wnd.release = true;
    p.fish.part.state = state::OFF;
    sent(&mut p);
    hidden_fishing_step(&mut p, zero);
    assert!(sent(&mut p).is_empty());
}

// ---- ---------------------------------------------------------------------------------------------------------

/// HIGH 1: `Drop for Play` (`modplay::dropped`) must clear both A10 and A11 state on native (a bad merge had moved
/// `mail_auction::dropped()` out of `dropped()` into a wasm stub). Negative control: without `mail_auction::dropped()` in
/// `dropped()`, `native_a10::current_mail()` and `current_auction()` remain `Some` after `drop(p)`.
#[test]
fn r3_play_drop_clears_a10_and_a11_snapshots() {
    use crate::modhost::api::mail_auction as native_a10;
    let p = ready();
    native_a10::publish_mail(serde_json::json!({"revision": 0, "status": "idle", "entries": []}));
    native_a10::publish_auction(serde_json::json!({"revision": 0, "pending": "none", "results": []}));
    crate::modhost::api::merc_dye_fishing::publish(Read::Merc, serde_json::json!({"revision": 0, "available": true}));
    assert!(native_a10::current_mail().is_some());
    assert!(native_a10::current_auction().is_some());
    assert!(crate::modhost::api::merc_dye_fishing::current(Read::Merc).is_some());
    drop(p);
    assert!(native_a10::current_mail().is_none(), "Drop for Play must clear A10 mail snapshot");
    assert!(native_a10::current_auction().is_none(), "Drop for Play must clear A10 auction snapshot");
    assert!(crate::modhost::api::merc_dye_fishing::current(Read::Merc).is_none(), "Drop for Play must clear A11 snapshot");
}

/// HIGH 2: `LOCAL` (`dye`, `merc_waits`, `fish_wait`, `fish_sent`) and `native_a11` published reads are cleared on
/// every `Event::Teleport` (including same-world, where `world_change` is never set), `Event::WorldEntry` (including
/// when `viewer.rs` calls `take_world_change()` before `Play::frame`), and `Event::Disconnected`, both when mods
/// listen (`interested == true`) and when none do (`interested == false`), and `session_ended` / `give_back` does not
/// refill waiting lists afterwards. Negative control: polling `play.world_change.is_some()` in `tick` leaves `LOCAL`
/// and `eqoa.dye.get()` stale on same-world teleports and after `take_world_change()`.
#[test]
fn r3_world_entry_teleport_and_disconnect_clear_local_and_reads() {
    use net::session::Event;

    for (label, interested, kind) in [
        ("same-world teleport (interested)", true, "teleport"),
        ("same-world teleport (uninterested)", false, "teleport"),
        ("cross-world WorldEntry after take_world_change", true, "world_entry"),
        ("disconnect", true, "disconnect"),
    ] {
        let (mut p, host) = rig();
        p.player.world = 1;
        // Hold MercItems, MercSpells, DyePicker, and Fishing; pass MercItems and Fishing behind mode 13 so
        // `merc_waits` and `fish_wait` are populated while MercSpells and DyePicker remain held sessions.
        hold(&host, TakeoverKind::MercItems);
        hold(&host, TakeoverKind::MercSpells);
        hold(&host, TakeoverKind::DyePicker);
        hold(&host, TakeoverKind::Fishing);

        merc_open_held(&mut p, crate::play::mercplay::ITEMS_MODE, &host);
        merc_open_held(&mut p, crate::play::mercplay::SPELLS_MODE, &host);
        let d_bytes = dye_open(0x1111_2222, true);
        pre_event(&p, &dye_packet(d_bytes.clone()));
        p.dyepick_opcode(&d_bytes);
        post_event(&mut p);
        assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
        post_event(&mut p);
        step(&mut p, &host);

        // Set `fish_sent` via a cancel so `LOCAL.fish_sent` is populated too.
        p.fish.part.state = state::WAITING;
        assert!(matches!(dispatch(&mut p, &A11Action::FishCancel), DispatchOutcome::Completed { .. }));
        assert!(LOCAL.with(|l| l.borrow().fish_sent.is_some()), "{label}: fish_sent primed");

        // Pass MercItems and Fishing under mode 13 -> fills `merc_waits` and `fish_wait`; MercSpells + DyePicker stay held.
        p.mode = 13;
        host.execute(
            "assert(eqoa.windows.pass(eqoa.windows.session('mercenary_items').ref)); \
             assert(eqoa.windows.pass(eqoa.windows.session('fishing').ref))",
        )
        .unwrap();
        step(&mut p, &host);
        assert!(
            LOCAL.with(|l| {
                let l = l.borrow();
                !l.merc_waits.is_empty() && l.fish_wait && l.dye.is_some() && l.fish_sent.is_some()
            }),
            "{label}: all LOCAL fields populated before event"
        );
        assert!(crate::modhost::api::merc_dye_fishing::current(Read::Merc).is_some(), "{label}: merc published");
        assert!(crate::modhost::api::merc_dye_fishing::current(Read::Dye).is_some(), "{label}: dye published");
        assert!(crate::modhost::api::merc_dye_fishing::current(Read::Fishing).is_some(), "{label}: fishing published");

        if !interested {
            crate::modhost::api::core::fixture_demand(false);
        }

        let ev = match kind {
            "teleport" => Event::Teleport { world: 1, pos: [10.0, 0.0, 10.0], hpr: [0.0; 3], token: 7 },
            "world_entry" => Event::WorldEntry {
                self_id: 0x100,
                player: net::session::Player { world: 2, ..Default::default() },
                dump: Default::default(),
            },
            _ => Event::Disconnected(3),
        };

        // Real event path (`Play::frame` loop): begin_game_event -> game handler effect -> divert_event -> end_game_event.
        let cap = super::super::begin_game_event(&p, &ev);
        match kind {
            "teleport" => {
                // Same-world teleport: `msg_00b2` sets `mode = 0`, never sets `world_change`.
                p.mode = 0;
            }
            "world_entry" => {
                p.mode = 0;
                p.world_change = Some((
                    "world2".to_string(),
                    crate::play::Spawn { pos: [0.0; 3], heading: 0.0, placing: crate::play::Placing::AsGiven },
                ));
                // `viewer.rs:6543` takes `world_change` before `Play::frame` calls `begin_iteration` -> `merc_dye_fishing::tick`.
                let taken = p.take_world_change();
                assert!(taken.is_some(), "{label}: viewer took world_change");
                assert!(p.world_change.is_none());
            }
            _ => {
                p.disconnected = Some(3);
            }
        }
        super::super::divert_event(&mut p);
        super::super::end_game_event(&p, cap);

        // Immediately cleared on the event itself (before the next tick).
        assert!(
            LOCAL.with(|l| {
                let l = l.borrow();
                l.dye.is_none() && l.merc_waits.is_empty() && !l.fish_wait && l.fish_sent.is_none()
            }),
            "{label}: LOCAL must be cleared on the event"
        );
        assert!(crate::modhost::api::merc_dye_fishing::current(Read::Merc).is_none(), "{label}: merc read cleared");
        assert!(crate::modhost::api::merc_dye_fishing::current(Read::Dye).is_none(), "{label}: dye read cleared");
        assert!(crate::modhost::api::merc_dye_fishing::current(Read::Fishing).is_none(), "{label}: fishing read cleared");

        if !interested {
            crate::modhost::api::core::fixture_demand(true);
        }

        // Next frame: `dialogs::tick` and `merc_dye_fishing::tick` must NOT refill waiting lists or reopen old windows.
        step(&mut p, &host);
        if kind != "disconnect" {
            assert_eq!(p.mode, 0, "{label}: old waiting merc/fishing windows must not open in the new zone");
        } else {
            assert!(crate::modhost::api::merc_dye_fishing::current(Read::Merc).is_none(), "{label}: merc read stays cleared while disconnected");
            assert!(crate::modhost::api::merc_dye_fishing::current(Read::Dye).is_none(), "{label}: dye read stays cleared while disconnected");
            assert!(crate::modhost::api::merc_dye_fishing::current(Read::Fishing).is_none(), "{label}: fishing read stays cleared while disconnected");
        }
        assert!(
            LOCAL.with(|l| {
                let l = l.borrow();
                l.dye.is_none() && l.merc_waits.is_empty() && !l.fish_wait && l.fish_sent.is_none()
            }),
            "{label}: waiting lists must stay empty after tick (session_ended/give_back did not refill them)"
        );
        host.execute(
            "assert(eqoa.dye.get() == nil); \
             assert(eqoa.windows.session('dye_picker') == nil); \
             assert(eqoa.windows.session('mercenary_spells') == nil)",
        )
        .unwrap();

        if kind != "disconnect" {
            // A fresh native dye picker in the new zone must work (not rejected as stale_handle against old 0x1111_2222).
            open_dye(&mut p, 0x3333_4444, true);
            assert_eq!(p.mode, crate::play::dyeplay::MODE, "{label}: new native dye picker opens");
            let (ok, code) = ask(&mut p, &host, "return eqoa.actions.dye_cancel(0x33334444)");
            assert!(ok, "{label}: new dye picker token must be accepted, got {code}");
        }
    }
}

/// MEDIUM 3: a passed merc window waiting in `merc_waits` must not open natively over a newly held session started
/// when a fresh `OPEN` arrives in dialog mode 7 or 9. Negative control: keeping `(mode, true)` in `merc_waits` when
/// `post_event` starts the new session and not checking `up(kind)` in `resume_merc` opens native `ITEMS_MODE` (61)
/// over the mod's active session when mode returns to 0.
#[test]
fn r3_passed_merc_window_does_not_open_over_a_fresh_session() {
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::MercItems);
    merc_open_held(&mut p, crate::play::mercplay::ITEMS_MODE, &host);
    // NPC response dialog is up (`mode == 7`, where `merc_win_may_open()` is true): pass queues `(61, true)`.
    p.mode = 7;
    host.execute("assert(eqoa.windows.pass(eqoa.windows.session('mercenary_items').ref))").unwrap();
    step(&mut p, &host);
    assert!(!session_ok(&host, "mercenary_items"));
    assert!(LOCAL.with(|l| l.borrow().merc_waits.contains(&(crate::play::mercplay::ITEMS_MODE, true))));
    // While `mode == 7`, a fresh OPEN arrives -> `mercplay` opens mode 61, `post_event` takes it for the mod and
    // restores `mode = 7`.
    let pkt = net::session::Event::Opcode {
        op: net::mercwin::OP_MERC_WINDOW_STATE,
        data: window_body(OPEN, 1, "Kel", &merc_items()),
    };
    pre_event(&p, &pkt);
    assert!(p.merc_win_opcode(net::mercwin::OP_MERC_WINDOW_STATE, &window_body(OPEN, 1, "Kel", &merc_items())));
    post_event(&mut p);
    step(&mut p, &host);
    assert_eq!(p.mode, 7, "post_event restored the NPC dialog mode");
    assert!(session_ok(&host, "mercenary_items"), "fresh session started for the mod");
    assert!(LOCAL.with(|l| l.borrow().merc_waits.is_empty()), "stale passed wait dropped when fresh session started");
    // NPC dialog closes -> `mode = 0`: the old passed wait must NOT open native ITEMS_MODE over the active session.
    p.mode = 0;
    step(&mut p, &host);
    assert_eq!(p.mode, 0, "native merc window must not open over the newly held session");
    assert!(session_ok(&host, "mercenary_items"), "fresh mod session remains active");
}

/// MEDIUM 4: waiting merc and fishing windows (`merc_waits`, `fish_wait`) are cleared at death (matching the game's
/// `msg_005e` -> `set_mode_0`, which closes open windows rather than reopening them) and never open on a dead
/// character. Negative control: without the `play.is_dead()` check in `resume_merc`/`resume_fishing`, mode becomes
/// 61/36 while dead.
#[test]
fn r3_waiting_windows_do_not_open_on_a_dead_character() {
    let dead_cam = || crate::death::DeathCam::new([0.0; 3], [0.0, 0.0, 1.0], [0.0; 3]);

    // Case A: merc window waiting behind a hidden bank session when the character dies.
    let mut p = ready();
    hide_a_session(&mut p);
    open_merc(&mut p);
    assert!(LOCAL.with(|l| l.borrow().merc_waits.contains(&(crate::play::mercplay::ITEMS_MODE, false))));
    p.death = Some(dead_cam());
    window_takeover::set_hidden_inactive(TakeoverKind::Bank);
    tick(&mut p, true);
    assert_eq!(p.mode, 0, "waiting merc window must not open while dead");
    assert!(LOCAL.with(|l| l.borrow().merc_waits.is_empty()), "waiting merc window is cleared at death");
    // Standing up afterwards does not pop up the pre-death waiting window.
    p.death = None;
    tick(&mut p, true);
    assert_eq!(p.mode, 0, "cleared pre-death wait does not reopen later");

    // Case B: passed merc window and passed fishing window waiting behind mode 13 when death clears mode to 0.
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::MercItems);
    hold(&host, TakeoverKind::Fishing);
    merc_open_held(&mut p, crate::play::mercplay::ITEMS_MODE, &host);
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    post_event(&mut p);
    step(&mut p, &host);
    p.mode = 13;
    host.execute(
        "assert(eqoa.windows.pass(eqoa.windows.session('mercenary_items').ref)); \
         assert(eqoa.windows.pass(eqoa.windows.session('fishing').ref))",
    )
    .unwrap();
    step(&mut p, &host);
    assert!(LOCAL.with(|l| !l.borrow().merc_waits.is_empty() && l.borrow().fish_wait));
    // Character dies (`msg_005e` sets death and clears mode to 0).
    p.death = Some(dead_cam());
    p.mode = 0;
    step(&mut p, &host);
    assert_eq!(p.mode, 0, "neither passed merc nor passed fishing opens on a dead character");
    assert!(LOCAL.with(|l| l.borrow().merc_waits.is_empty() && !l.borrow().fish_wait), "both waits cleared at death");
}

/// LOW 5a: `TakeoverKind::parse` error text for both unsupported known windows and invalid names lists the four A11
/// kinds (`mercenary_items`, `mercenary_spells`, `dye_picker`, `fishing`). Negative control: without the updated
/// message text, the assertion on `'mercenary_items'` fails.
#[test]
fn r3_low_parse_errors_name_a11_kinds() {
    for (bad, want_code) in [("inventory", "unsupported"), ("not_a_window_kind", "invalid_argument")] {
        let err = TakeoverKind::parse(bad).expect_err("expected parse error");
        assert_eq!(err.0, want_code);
        for k in ["'mercenary_items'", "'mercenary_spells'", "'dye_picker'", "'fishing'"] {
            assert!(err.1.contains(k), "parse({bad:?}) error should name {k}: {}", err.1);
        }
    }
}

/// LOW 5b: `eqoa.actions.dialog_answer(ref, 1)` on an A11 session returns `unsupported` (matching spec §7), not
/// `out_of_range`. Negative control: returning `0` from `Item::answers()` and passing it to `whole(..., 1, 0)`
/// returns `out_of_range`.
#[test]
fn r3_low_dialog_answer_returns_unsupported_on_a11_sessions() {
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::MercItems);
    hold(&host, TakeoverKind::DyePicker);
    hold(&host, TakeoverKind::Fishing);
    merc_open_held(&mut p, crate::play::mercplay::ITEMS_MODE, &host);
    let d1 = dye_open(0x1234, true);
    pre_event(&p, &dye_packet(d1.clone()));
    p.dyepick_opcode(&d1);
    post_event(&mut p);
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    post_event(&mut p);
    step(&mut p, &host);
    for kind in ["mercenary_items", "dye_picker", "fishing"] {
        let (ok, code) = ask(&mut p, &host, &format!("return eqoa.actions.dialog_answer(eqoa.windows.session('{kind}').ref, 1)"));
        assert!(!ok && code == "unsupported", "dialog_answer on {kind} must return unsupported, got {code}");
    }
}

/// LOW 5c: `dye_pick` and `dye_no_dye` confirms carry `session_kind = "dye_picker"` so ending the session (`pass` or
/// `close_window`) cancels the open confirm instead of letting it fire on a native picker with the same token.
/// Negative control: passing `session_kind = ""` leaves `confirm::is_open() == true` after `pass` and `close_window`.
#[test]
fn r3_low_dye_confirm_ends_with_session() {
    let (mut p, host) = rig();
    p.session.dye_picker_version = 2;
    hold(&host, TakeoverKind::DyePicker);
    let d1 = dye_open(0x1234, true);
    pre_event(&p, &dye_packet(d1.clone()));
    p.dyepick_opcode(&d1);
    post_event(&mut p);
    step(&mut p, &host);

    // `dye_pick` confirm is tied to the `"dye_picker"` session: `pass` cancels it before the native picker opens
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.dye_pick(0x1234, 0xFF0000FF)");
    assert!(ok && confirm::is_open(), "dye_pick opened confirm");
    sent(&mut p);
    host.execute("closed = {}; assert(eqoa.windows.pass(eqoa.windows.session('dye_picker').ref))").unwrap();
    step(&mut p, &host);
    assert!(!confirm::is_open(), "passing the dye_picker session must cancel its open confirm");
    host.execute("assert(#closed >= 1 and closed[#closed].kind == 'dye_pick' and closed[#closed].answer == 'passed')").unwrap();
    // Native picker now opens with the same token 0x1234: pressing Yes keys must NOT fire the cancelled confirm.
    let (v, mut r) = (vui(), NullRaster);
    p.run_dyepick(&v, &mut r);
    assert_eq!(p.mode, crate::play::dyeplay::MODE);
    assert!(!confirm::key(&Key::Named(NamedKey::ArrowRight)), "no confirm open to answer");
    step(&mut p, &host);
    assert!(sent_op(&mut p, 0x96, 0x7E).is_empty(), "cancelled confirm must not answer the native picker");
    p.dyepick_done(PickerUp::Cancel);
    sent(&mut p);

    // Same for `dye_no_dye` cancelled on `close_window`
    let d2 = dye_open(0x5678, true);
    pre_event(&p, &dye_packet(d2.clone()));
    p.dyepick_opcode(&d2);
    post_event(&mut p);
    step(&mut p, &host);
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.dye_no_dye(0x5678)");
    assert!(ok && confirm::is_open(), "dye_no_dye opened confirm");
    let (ok, _) = ask(&mut p, &host, "return eqoa.actions.close_window(eqoa.windows.session('dye_picker').ref)");
    assert!(ok);
    assert!(!confirm::is_open(), "closing the dye_picker session must cancel its open dye_no_dye confirm");
}

// ---- merge with develop: M1 and LOW 1 / LOW 2 ----------------------------------------------------------------------------

fn deliver_a9(p: &mut Play, op: u16, data: Vec<u8>) {
    let ev = net::session::Event::Opcode { op, data: data.clone() };
    let cap = super::super::begin_game_event(p, &ev);
    let handled = p.npcw_opcode(op, &data) || p.duel_opcode(op, &data, None) || p.support_opcode(op, &data);
    assert!(handled, "A9 opcode {op:#06x} not handled");
    super::super::divert_event(p);
    super::super::end_game_event(p, cap);
}

fn open_hidden_a9(p: &mut Play, which: &str) {
    use net::stream::Writer;
    match which {
        "trade" => {
            assert!(window_takeover::takeover(7, "a9mod", TakeoverKind::Trade, TakeoverScope::All).is_ok());
            p.npcw.trade_state.asked = true;
            p.npcw.trade_state.with = 77;
            let mut w = Writer::default();
            w.u8(2).u32(77);
            deliver_a9(p, 0x0056, w.data);
        }
        "duel" => {
            assert!(window_takeover::takeover(7, "a9mod", TakeoverKind::Duel, TakeoverScope::All).is_ok());
            let mut open = vec![1u8];
            open.extend(5u32.to_le_bytes());
            deliver_a9(p, crate::duel::OP_IN, open);
            let mut inv = Writer::default();
            inv.u8(6).u8(0).u8(40).string(b"Lanerender").wide("").wide("");
            let mut inv_pkt = vec![2u8];
            inv_pkt.extend(5u32.to_le_bytes());
            inv_pkt.extend(inv.data);
            deliver_a9(p, crate::duel::OP_IN, inv_pkt);
            let mut wager = vec![13u8];
            wager.extend(5u32.to_le_bytes());
            deliver_a9(p, crate::duel::OP_IN, wager);
        }
        "blacksmith" => {
            assert!(window_takeover::takeover(7, "a9mod", TakeoverKind::Blacksmith, TakeoverScope::All).is_ok());
            deliver_a9(p, 0x0061, 4242u32.to_le_bytes().to_vec());
        }
        other => panic!("unknown A9 window {other}"),
    }
    assert_eq!(p.mode, 0, "{which}: hidden A9 window leaves play.mode at 0");
    assert!(super::super::trade::hidden_active(), "{which}: A9 reports hidden window active");
}

fn close_hidden_a9(p: &mut Play, which: &str) {
    use net::stream::Writer;
    match which {
        "trade" => {
            let mut w = Writer::default();
            w.u8(1).u32(77);
            deliver_a9(p, 0x0056, w.data);
        }
        "duel" => {
            let mut done = vec![15u8];
            done.extend(5u32.to_le_bytes());
            done.extend([1u8, 1, 1]);
            deliver_a9(p, crate::duel::OP_IN, done);
        }
        "blacksmith" => {
            deliver_a9(p, 0x0063, vec![]);
        }
        other => panic!("unknown A9 window {other}"),
    }
    assert!(!super::super::trade::hidden_active(), "{which}: hidden A9 window ended");
}

/// M1: A9's hidden trade, duel, and blacksmith windows count in `merc_dye_fishing::hidden_held()`: while one is hidden,
/// mercenary windows wait (and open when it closes), the dye picker waits (and opens when it closes), and a fishing
/// start is cancelled with the game's cancel bytes and chat notice. Negative control: without `trade::hidden_active()`
/// in `hidden_held()`, all three open natively over the hidden trade/duel/blacksmith.
#[test]
fn m1_merc_dye_and_fishing_respect_hidden_trade_duel_and_blacksmith() {
    for which in ["trade", "duel", "blacksmith"] {
        // 1. Mercenary inventory waits behind hidden A9 window, then opens when it closes
        let mut p = ready();
        open_hidden_a9(&mut p, which);
        open_merc(&mut p);
        assert_eq!(p.mode, 0, "{which}: merc inventory must wait behind hidden {which}");
        assert!(p.merc.window.is_some());
        close_hidden_a9(&mut p, which);
        tick(&mut p, true);
        assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "{which}: waiting merc opens after hidden {which} closes");

        // 2. Dye picker waits behind hidden A9 window, then opens when it closes
        let mut p = ready();
        open_hidden_a9(&mut p, which);
        p.dyepick_opcode(&dye_open(0x5555_6666, true));
        let (v, mut r) = (vui(), NullRaster);
        p.run_dyepick(&v, &mut r);
        assert_eq!(p.mode, 0, "{which}: dye picker must wait behind hidden {which}");
        assert!(!p.dyepick.picker.open);
        close_hidden_a9(&mut p, which);
        p.run_dyepick(&v, &mut r);
        assert_eq!(p.mode, crate::play::dyeplay::MODE, "{which}: waiting dye picker opens after hidden {which} closes");
        assert_eq!(p.dyepick.open.as_ref().map(|o| o.token), Some(0x5555_6666));

        // 3. Fishing start is cancelled behind hidden A9 window with chat notice
        let mut p = ready();
        open_hidden_a9(&mut p, which);
        sent(&mut p);
        assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
        assert_eq!(p.mode, 0, "{which}: fishing must not open over hidden {which}");
        assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::sub_msg(2)], "{which}: fishing sends cancel");
        assert!(
            p.chat.iter().any(|(t, _)| t == "Fishing stopped: a mod window was busy, cast again"),
            "{which}: fishing tells the player why it stopped"
        );
    }
}

/// LOW 1: zoning/teleporting with a held dye picker sends the exact same `cancelled(token)` bytes as the native
/// picker (`dyeplay.rs`, `run_dyepick` when `mode` leaves `MODE`); disconnecting sends nothing. Negative control:
/// dropping `LOCAL.dye` without queueing `dye_cancel_owed` sends no cancel bytes on teleport.
#[test]
fn r4_low1_zoning_with_held_dye_picker_sends_same_cancel_bytes_as_native() {
    use net::session::Event;

    // Native picker baseline: Teleport sets mode = 0, then `run_dyepick` cancels with `net::dyepick::cancelled(token)`.
    let native_bytes = {
        let mut p = ready();
        open_dye(&mut p, 0xCAFE_BABE, true);
        assert_eq!(p.mode, crate::play::dyeplay::MODE);
        sent(&mut p);
        p.mode = 0;
        let (v, mut r) = (vui(), NullRaster);
        p.run_dyepick(&v, &mut r);
        sent_op(&mut p, 0x96, 0x7E)
    };
    assert_eq!(native_bytes, vec![net::dyepick::cancelled(0xCAFE_BABE)]);

    // Held picker on same-world Teleport: exact same bytes sent.
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::DyePicker);
    let bytes = dye_open(0xCAFE_BABE, true);
    pre_event(&p, &dye_packet(bytes.clone()));
    p.dyepick_opcode(&bytes);
    post_event(&mut p);
    step(&mut p, &host);
    sent(&mut p);
    let tp = Event::Teleport { world: p.player.world as u8, pos: [5.0, 0.0, 5.0], hpr: [0.0; 3], token: 9 };
    let cap = super::super::begin_game_event(&p, &tp);
    p.mode = 0;
    super::super::divert_event(&mut p);
    super::super::end_game_event(&p, cap);
    let held_bytes = sent_op(&mut p, 0x96, 0x7E);
    assert_eq!(held_bytes, native_bytes, "held dye picker on teleport must send the same Cancel bytes as native");
    assert!(LOCAL.with(|l| l.borrow().dye.is_none() && l.borrow().dye_cancel_owed.is_none()));

    // Disconnect sends nothing on the dead connection.
    let (mut p, host) = rig();
    hold(&host, TakeoverKind::DyePicker);
    let bytes = dye_open(0xBEEF_0001, true);
    pre_event(&p, &dye_packet(bytes.clone()));
    p.dyepick_opcode(&bytes);
    post_event(&mut p);
    step(&mut p, &host);
    sent(&mut p);
    let dc = Event::Disconnected(3);
    let cap = super::super::begin_game_event(&p, &dc);
    p.disconnected = Some(3);
    super::super::divert_event(&mut p);
    super::super::end_game_event(&p, cap);
    step(&mut p, &host);
    assert!(sent_op(&mut p, 0x96, 0x7E).is_empty(), "disconnect must not send Cancel on a dead connection");
}

/// LOW 2: if the mod goes away (disable/error) in the same step the character dies, `dialog_sessions::death()` wipes
/// `give_back` before `give_window` runs; `merc_dye_fishing::tick` cancels and clears the orphaned `LOCAL.dye` token so
/// `eqoa.dye.get()` clears and a later native picker is not refused `stale_handle`. Negative control: without the
/// orphan check in `tick`, `LOCAL.dye` stays `Some(0xDEAD_BEEF)`.
#[test]
fn r4_low2_dye_token_cleared_when_mod_goes_in_same_step_as_death() {
    let (mut p, host) = rig();
    let vm = hold(&host, TakeoverKind::DyePicker);
    let bytes = dye_open(0xDEAD_BEEF, true);
    pre_event(&p, &dye_packet(bytes.clone()));
    p.dyepick_opcode(&bytes);
    post_event(&mut p);
    step(&mut p, &host);
    host.execute("assert(eqoa.dye.get().token == 0xDEADBEEF)").unwrap();
    sent(&mut p);

    // Same step: mod goes away (`end_vm` -> `vm_gone` puts DyePicker into `give_back`) AND character dies.
    ws::end_vm(vm);
    window_takeover::release_vm(vm);
    p.death = Some(crate::death::DeathCam::new([0.0; 3], [0.0, 0.0, 1.0], [0.0; 3]));
    p.mode = 0;
    step(&mut p, &host);

    assert!(LOCAL.with(|l| l.borrow().dye.is_none()), "orphaned dye token must be cleared when mod goes at death");
    assert_eq!(sent_op(&mut p, 0x96, 0x7E), vec![net::dyepick::cancelled(0xDEAD_BEEF)], "orphaned dye picker cancelled");
    assert!(crate::modhost::api::merc_dye_fishing::current(Read::Dye).is_none(), "published dye read cleared");
    host.execute("assert(eqoa.dye.get() == nil)").unwrap();

    // After reviving, a fresh native picker works (not blocked by stale token 0xDEAD_BEEF).
    p.death = None;
    open_dye(&mut p, 0x1111_2222, true);
    let (ok, code) = ask(&mut p, &host, "return eqoa.actions.dye_cancel(0x11112222)");
    assert!(ok, "new picker after death must succeed, got {code}");
}

// ---- one answer to "a mod holds a window", and the order on a world change ----------

/// A text dialog a mod holds: the game's mode reads 0 while it is shown.
fn hold_a_dialog(vm: u64, addon: &str) -> String {
    assert!(window_takeover::takeover(vm, addon, TakeoverKind::TextDialog, TakeoverScope::All).is_ok());
    crate::modhost::api::dialog_sessions::hold(
        crate::modhost::api::dialog_sessions::Item::Text { text: "Hail, traveller.".encode_utf16().collect(), talked_to: None },
        None,
    );
    assert!(crate::modhost::api::dialog_sessions::start_next(true, None).is_some(), "the dialog session started");
    let id = ws::get(vm, "text_dialog").expect("the session").id;
    assert!(mod_window_up(), "a held dialog is a mod window up");
    id
}

/// M3: a held NPC dialog counts as a mod window up, as a hidden corpse or trade does: a mercenary window and the dye
/// picker wait for it and open when it ends, and a fishing start under it is cancelled. Negative control (run red):
/// with `dialog_sessions::any_up()` out of `mod_window_up()` (the old `hidden_held()`), all three open natively over it.
#[test]
fn m3_merc_dye_and_fishing_respect_a_held_dialog() {
    // 1. the mercenary inventory waits behind the dialog, then opens when it ends
    let mut p = ready();
    let id = hold_a_dialog(7, "dialogs");
    open_merc(&mut p);
    assert_eq!(p.mode, 0, "the merc window must wait behind the held dialog");
    assert!(p.merc.window.is_some());
    crate::modhost::api::dialog_sessions::finish(&id, "answered");
    tick(&mut p, true);
    assert_eq!(p.mode, crate::play::mercplay::ITEMS_MODE, "the waiting merc window opens when the dialog ends");

    // 2. the dye picker waits, then opens
    let mut p = ready();
    let id = hold_a_dialog(7, "dialogs");
    p.dyepick_opcode(&dye_open(0x5555_6666, true));
    let (v, mut r) = (vui(), NullRaster);
    p.run_dyepick(&v, &mut r);
    assert_eq!(p.mode, 0, "the dye picker must wait behind the held dialog");
    assert!(!p.dyepick.picker.open);
    crate::modhost::api::dialog_sessions::finish(&id, "answered");
    p.run_dyepick(&v, &mut r);
    assert_eq!(p.mode, crate::play::dyeplay::MODE, "the waiting dye picker opens when the dialog ends");

    // 3. a fishing start is cancelled, with the game's cancel bytes and the chat line
    let mut p = ready();
    hold_a_dialog(7, "dialogs");
    sent(&mut p);
    assert!(p.fishing_opcode(crate::fishing::OP_IN, &[1]));
    assert_eq!(p.mode, 0, "fishing must not open over a held dialog");
    assert_eq!(sent_op(&mut p, 0x01, 0x0F), vec![crate::fishing::sub_msg(2)], "fishing sends its cancel");
    assert!(p.chat.iter().any(|(t, _)| t == "Fishing stopped: a mod window was busy, cast again"));
}

/// The one check counts a Start menu a mod shows (opened as the client opens it, `open_client`) and nothing else
/// client-side: not the chat line, not the map (the game leaves fishing, merc and dye windows alone under them), and
/// not a view of the mod's own (Bags). Negative control (run red): with `client_window_up` matching `held` (the old
/// check) the real Start menu session is not counted; matching all three kinds counts chat_entry and map.
#[test]
fn m3_the_one_check_counts_the_start_menu_and_not_the_chat_line_map_or_views() {
    let _p = ready();
    assert!(!mod_window_up(), "nothing held");
    ws::open(7, "mod", "inventory", "mod").unwrap();
    assert!(!mod_window_up(), "Bags, a view of the mod's own, hides nothing");
    ws::reset_for_test();
    for kind in ["chat_entry", "map"] {
        ws::open_client(7, "mod", kind, "key", serde_json::Value::Null);
        assert!(!mod_window_up(), "an open {kind} is not a window the game counts");
    }
    ws::open_client(7, "mod", "start_menu", "key", serde_json::Value::Null);
    assert!(mod_window_up(), "an open Start menu counts");
    ws::reset_for_test();
    assert!(!mod_window_up(), "closed again");
}

/// P5a: on every kind of world change a mod hears `world.leaving` first, then the end of what it held (`zoning`), then
/// `state.reset`: over a teleport, a new world entry into the same world (the server restarting under the player), a
/// new entry into another world (a zone) and a disconnect. Negative control (run red): with the closes left in the
/// outbox (the old order) they arrived after `state.reset`.
#[test]
fn a_world_change_tells_leaving_then_the_closed_sessions_then_the_reset() {
    use net::session::Event;
    for which in ["teleport", "world_entry_same_world", "world_entry_other_world", "disconnect"] {
        let (mut p, host) = rig();
        CORE.with(|c| c.borrow_mut().view.in_world = true);
        host.execute(
            r#"seen = {}
            for _, n in ipairs({"world.leaving", "state.reset", "windows.session", "confirm.closed"}) do
                eqoa.events.on(n, function(e)
                    local d = e.data
                    seen[#seen + 1] = n .. (d.phase and (":" .. d.phase .. ":" .. tostring(d.reason)) or "")
                end)
            end"#,
        )
        .unwrap();
        let vm = native_events::bus(&host.lua).borrow().vm;
        hold_a_dialog(vm, "dialogs");
        step(&mut p, &host);
        host.execute("seen = {}").unwrap();
        let ev = match which {
            "teleport" => Event::Teleport { world: p.player.world as u8, pos: [5.0, 0.0, 5.0], hpr: [0.0; 3], token: 9 },
            "world_entry_same_world" => Event::WorldEntry { self_id: 0x100, player: p.player.clone(), dump: Default::default() },
            "world_entry_other_world" => {
                let mut other = p.player.clone();
                other.world = other.world.wrapping_add(1);
                Event::WorldEntry { self_id: 0x100, player: other, dump: Default::default() }
            }
            _ => Event::Disconnected(3),
        };
        let cap = super::super::begin_game_event(&p, &ev);
        p.mode = 0;
        super::super::divert_event(&mut p);
        super::super::end_game_event(&p, cap);
        step(&mut p, &host);
        let seen: String = host.lua.load("return table.concat(seen, ' ')").eval().unwrap();
        let at = |needle: &str| seen.find(needle).unwrap_or_else(|| panic!("{which}: {needle} not told: {seen}"));
        assert!(
            at("world.leaving") < at("windows.session:closed:zoning") && at("windows.session:closed:zoning") < at("state.reset"),
            "{which}: order was: {seen}"
        );
    }
}
