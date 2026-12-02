//! Window and quest actions, driven from Play-shaped state through the broker.
use super::*;
use crate::modhost::api::broker as action_broker;
use crate::modhost::vm::host::Host;
use crate::modhost::api::core::{CORE, Core};
use crate::modhost::api::events as native_events;

fn ready() -> Play {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    crate::modhost::api::core::fixture_demand(true);
    action_broker::reset_all_for_test();
    crate::modhost::api::window_sessions::reset_for_test();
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
    rig_with_capabilities(&["eqoa.actions.*"])
}

/// `rig` for the steps the game confirms: `drop_quest`, `mastery_buy` and `mastery_refund` all ask the player first
/// (for the quest, the window API for the two Class Mastery steps).
fn rig_confirm_gated() -> (Play, Host) {
    rig()
}

/// The player's own Yes to the question that is up (Right, then Enter), and the game step that carries it out.
fn player_says_yes(p: &mut Play) {
    use crate::modhost::api::confirm;
    use winit::keyboard::{Key, NamedKey};
    assert!(confirm::is_open(), "a question is up");
    assert!(confirm::key(&Key::Named(NamedKey::ArrowRight)));
    assert!(confirm::key(&Key::Named(NamedKey::Enter)));
    super::super::begin_iteration(p, true);
}

fn rig_with_capabilities(caps: &[&str]) -> (Play, Host) {
    let p = ready();
    let host = Host::with_test_capabilities(caps).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e) results[#results + 1] = e.data end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            called = true
            last_req, last_err = next_fn()
        end)
        "#,
    )
    .unwrap();
    (p, host)
}

fn press_k(host: &Host) {
    CORE.with(|c| {
        c.borrow_mut().emit(
            "input.key",
            serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
        )
    });
    native_events::dispatch(host).unwrap();
}

/// Refresh the captured state, queue the action in a player gesture and dispatch it.
fn gesture(p: &mut Play, host: &Host, code: &str) {
    quests::refresh(p, None);
    host.execute(&format!("results = {{}}; last_err = nil; last_req = nil; called = false; next_fn = function() {code} end")).unwrap();
    press_k(host);
    super::super::begin_iteration(p, true);
    native_events::dispatch(host).unwrap();
}

/// Queue in a gesture but dispatch only after `mutate` changed the game.
fn gesture_then(p: &mut Play, host: &Host, code: &str, mutate: impl FnOnce(&mut Play)) {
    quests::refresh(p, None);
    host.execute(&format!("results = {{}}; last_err = nil; last_req = nil; called = false; next_fn = function() {code} end")).unwrap();
    press_k(host);
    mutate(p);
    super::super::begin_iteration(p, true);
    native_events::dispatch(host).unwrap();
}

fn last_ok(host: &Host) -> bool {
    host.execute("assert(results[1] ~= nil and results[1].ok == true, tostring(last_err and last_err.code or results[1] and results[1].code))").unwrap();
    true
}

/// The refusal code of the last gesture: at queue time (`last_err`) or at dispatch (the result).
fn expect_code(host: &Host, code: &str) {
    host.execute(&format!(
        "local c = (last_err and last_err.code) or (results[1] and results[1].code); assert(c == '{code}', tostring(c) .. ' req=' .. tostring(last_req) .. ' n=' .. #results .. ' msg=' .. tostring(last_err and last_err.message) .. ' called=' .. tostring(called))"
    ))
    .unwrap();
}

fn quests(p: &mut Play, titles: &[&str]) {
    p.quests.titles = titles.iter().map(|t| crate::ui::wide(t)).collect();
    p.quests.stamp = 7;
}

#[test]
fn drop_quest_sends_native_remove_and_refuses_stale_or_ungestured() {
    let (mut p, host) = rig_confirm_gated();
    quests(&mut p, &["Bat Eyes", "The Militia"]);
    let sent = p.session.sends_lost;
    gesture(&mut p, &host, "return eqoa.actions.drop_quest(eqoa.quests.list()[2].ref)");
    assert!(last_ok(&host));
    // The call only asks (the client's own question, on No); the player's Yes sends the drop
    assert_eq!(p.session.sends_lost, sent, "nothing is sent by the call itself");
    crate::modhost::api::confirm::key(&winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowRight));
    crate::modhost::api::confirm::key(&winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter));
    super::super::begin_iteration(&mut p, true);
    assert!(p.session.sends_lost > sent, "0x007D went out through the session after the player's Yes");

    // a ref from before the journal changed is stale at queue time
    host.execute("old = eqoa.quests.list()[1].ref").unwrap();
    quests(&mut p, &["The Militia"]);
    let sent = p.session.sends_lost;
    gesture(&mut p, &host, "return eqoa.actions.drop_quest(old)");
    expect_code(&host, "stale_handle");
    assert_eq!(p.session.sends_lost, sent);

    // a change between queue and dispatch is caught by the dispatch revalidation
    quests(&mut p, &["Bat Eyes", "The Militia"]);
    gesture_then(&mut p, &host, "return eqoa.actions.drop_quest(eqoa.quests.list()[2].ref)", |p| {
        p.quests.titles[1] = crate::ui::wide("Something Else");
    });
        expect_code(&host, "stale_handle");
    assert_eq!(p.session.sends_lost, sent);

    // outside a gesture the call succeeds autonomously when not stale
    quests(&mut p, &["Bat Eyes", "The Militia"]);
    quests::refresh(&p, None);
    host.execute("e1, e2 = eqoa.actions.drop_quest(eqoa.quests.list()[1].ref)").unwrap();
    host.execute("assert(e1 ~= nil and e2 == nil)").unwrap();
}

#[test]
fn mastery_actions_use_native_requests_and_gates() {
    let (mut p, host) = rig_confirm_gated();
    p.cm.m.x08 = 50;
    p.cm.skills = vec![crate::classmastery::Skill { id: 100, x00: 1, known: 1, ..Default::default() }];
    quests::refresh(&p, None);

    // the share is a control of the Class Mastery window: with it closed nothing is sent
    let sent = p.session.sends_lost;
    gesture(&mut p, &host, "return eqoa.actions.mastery_share(0.25)");
    expect_code(&host, "not_ready");
    assert_eq!((p.cm.pending, p.session.sends_lost), (0, sent), "a share with no window sent something");
    p.mode = 40;

    // the share: exact steps only; one request at a time (the part's pending lock)
    gesture(&mut p, &host, "return eqoa.actions.mastery_share(0.555)");
    expect_code(&host, "invalid_argument");
    gesture(&mut p, &host, "return eqoa.actions.mastery_share(0.25)");
    assert!(last_ok(&host));
    assert_eq!(p.cm.pending, 1, "Part::select(25) is the native request");
    gesture(&mut p, &host, "return eqoa.actions.mastery_share(0.5)");
    expect_code(&host, "busy");

    // browse, buy and refund need the open window; buy and refund need the inspected node
    p.cm.pending = 0;
    p.mode = 0;
    gesture(&mut p, &host, "return eqoa.actions.mastery_browse(100)");
    expect_code(&host, "not_ready");
    p.mode = 40;
    gesture(&mut p, &host, "return eqoa.actions.mastery_buy(100)");
    expect_code(&host, "not_ready");
    gesture(&mut p, &host, "return eqoa.actions.mastery_browse(999)");
    expect_code(&host, "not_found");
    gesture(&mut p, &host, "return eqoa.actions.mastery_browse(100)");
    assert!(last_ok(&host));
    assert_eq!(p.cm.pending, 5, "Part::browse is sub-op 5");

    p.cm.pending = 0;
    p.cm.node = Some(crate::classmastery::Node { x08: 100, x05: 1, ..Default::default() });
    gesture(&mut p, &host, "return eqoa.actions.mastery_refund(100)");
    expect_code(&host, "not_ready");
    gesture(&mut p, &host, "return eqoa.actions.mastery_buy(100)");
    assert!(last_ok(&host));
    assert_eq!(p.cm.pending, 0, "the call only asks; nothing is sent before the player's Yes");
    player_says_yes(&mut p);
    assert_eq!(p.cm.pending, 2, "Part::send02 is the purchase");
    p.cm.pending = 0;
    p.cm.skills[0].on = true;
    p.cm.node = Some(crate::classmastery::Node { x08: 100, x05: 1, x04: 1, ..Default::default() });
    gesture(&mut p, &host, "return eqoa.actions.mastery_buy(100)");
    expect_code(&host, "not_ready");
    gesture(&mut p, &host, "return eqoa.actions.mastery_refund(100)");
    assert!(last_ok(&host));
    assert_eq!(p.cm.pending, 0, "the call only asks");
    player_says_yes(&mut p);
    assert_eq!(p.cm.pending, 3, "Part::send03 is the refund");
}

fn response(p: &mut Play) {
    let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
    p.mode = 7;
    p.response.set_dialog(
        &vui,
        crate::dialog::DialogBox {
            id: 42,
            text: crate::ui::wide("Choose:"),
            options: (1..=4).map(|i| crate::ui::wide(&format!("Option {i}"))).collect(),
        },
    );
}

const RESP: &str = "local w = eqoa.windows.find('response_dialog'); ";

#[test]
fn window_rows_walk_native_keys_and_refuse_stale_or_bad_rows() {
    let (mut p, host) = rig();
    response(&mut p);
    gesture(&mut p, &host, &format!("{RESP} return eqoa.actions.select_row(w.ref, 3)"));
    assert!(last_ok(&host));
    assert_eq!(p.held, Some(139), "the first of two Down keys is held");
    assert_eq!(p.key_queue.iter().copied().collect::<Vec<_>>(), vec![139]);

    // a second sequence waits for the first to be delivered
    gesture(&mut p, &host, &format!("{RESP} return eqoa.actions.select_row(w.ref, 2)"));
    expect_code(&host, "busy");
    p.key_queue.clear();
    p.held = None;

    gesture(&mut p, &host, &format!("{RESP} return eqoa.actions.activate_row(w.ref, 1)"));
    assert!(last_ok(&host));
    // the first held key already moved the dialog's cursor (selection is native, immediate), so
    // the walk back is one Up, then Cross
    let mut got = vec![p.held.unwrap()];
    got.extend(p.key_queue.iter().copied());
    assert_eq!(got, vec![138, 134], "the selected row is confirmed with Cross");
    p.held = None;
    p.key_queue.clear();

    gesture(&mut p, &host, &format!("{RESP} return eqoa.actions.close_window(w.ref)"));
    assert!(last_ok(&host));
    assert_eq!(p.held, Some(132));
    p.held = None;
    response(&mut p); // the Triangle really closed it

    // 1-based visible positions; an unknown command is unsupported
    gesture(&mut p, &host, &format!("{RESP} return eqoa.actions.select_row(w.ref, 99)"));
    expect_code(&host, "out_of_range");
    gesture(&mut p, &host, &format!("{RESP} return eqoa.actions.menu_command(w.ref, 'pet.attack')"));
    expect_code(&host, "unsupported");

    // a page change between queue and dispatch makes the handle stale
    gesture_then(&mut p, &host, &format!("{RESP} return eqoa.actions.select_row(w.ref, 2)"), |p| {
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
        p.response.set_dialog(
            &vui,
            crate::dialog::DialogBox { id: 43, text: crate::ui::wide("Other:"), options: vec![crate::ui::wide("Only")] },
        );
    });
    expect_code(&host, "stale_handle");
    assert_eq!(p.held, None);

    // a window that closed is stale too
    host.execute(&format!("{RESP} w_old = w")).unwrap();
    p.mode = 0;
    gesture(&mut p, &host, "return eqoa.actions.close_window(w_old.ref)");
    expect_code(&host, "stale_handle");

    // outside a gesture a live ref still succeeds, while stale_handle is still caught
    host.execute("e1, e2 = eqoa.actions.close_window(w_old.ref)").unwrap();
    host.execute("assert(e1 == nil and e2.code == 'stale_handle')").unwrap();
}

#[test]
fn review_d_windows_with_unreadable_sub_state_or_pending_locks_refuse() {
    // F1/F6: the journal's boxed prompt (and the bank page, merchant picker, spellbook popup,
    // mastery focus) are private state: row, dialog and close actions are refused, never guessed
    let (mut p, host) = rig();
    quests(&mut p, &["One", "Two", "Three"]);
    p.mode = 22;
    for call in [
        "eqoa.actions.select_row(w.ref, 2)",
        "eqoa.actions.activate_row(w.ref, 1)",
        "eqoa.actions.close_window(w.ref)",
    ] {
        gesture(&mut p, &host, &format!("local w = eqoa.windows.find('quest_log'); return {call}"));
        expect_code(&host, "unsupported");
        assert_eq!(p.held, None);
        assert!(p.key_queue.is_empty());
    }
    // F6: a pending native transaction refuses close_window instead of pressing Triangle
    p.mode = 0;
    response(&mut p);
    p.waiting = true;
    gesture(&mut p, &host, &format!("{RESP} return eqoa.actions.close_window(w.ref)"));
    expect_code(&host, "busy");
    assert_eq!(p.held, None);
    p.waiting = false;
    gesture(&mut p, &host, &format!("{RESP} return eqoa.actions.close_window(w.ref)"));
    assert!(last_ok(&host));
}

#[test]
fn review_d_trainer_select_is_exact_or_refused() {
    let (mut p, host) = rig();
    let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
    let mut null_r = crate::pointer::testing::NullRaster;
    p.mode = 12;
    p.trainer_open = true;
    p.run_trainer(&vui, &mut null_r);
    let tr = "local w = eqoa.windows.find('trainer'); ";
    // on the stats: Strength to Wisdom is four Down keys
    gesture(&mut p, &host, &format!("{tr} return eqoa.actions.select_row(w.ref, 5)"));
    assert!(last_ok(&host));
    let mut got = vec![p.held.unwrap()];
    got.extend(p.key_queue.iter().copied());
    assert_eq!(got, vec![139, 139, 139, 139]);
    p.held = None;
    p.key_queue.clear();
    // the buttons rows are not a target, and activation is not offered
    gesture(&mut p, &host, &format!("{tr} return eqoa.actions.select_row(w.ref, 8)"));
    expect_code(&host, "unsupported");
    gesture(&mut p, &host, &format!("{tr} return eqoa.actions.activate_row(w.ref, 1)"));
    expect_code(&host, "unsupported");
    // with the cursor on Train an Up restores the old stat, so no walk starts there
    p.trainer_keys.clear();
    for _ in 0..7 {
        p.trainer_keys.push((139, true));
        p.run_trainer(&vui, &mut null_r);
    }
    gesture(&mut p, &host, &format!("{tr} return eqoa.actions.select_row(w.ref, 5)"));
    expect_code(&host, "not_ready");
    assert_eq!(p.held, None);
}

#[test]
fn review_d_mastery_buy_refund_use_the_live_skill_list() {
    let (mut p, host) = rig_confirm_gated();
    p.cm.m.x08 = 50;
    p.cm.skills = vec![crate::classmastery::Skill { id: 100, x00: 1, known: 1, on: true, ..Default::default() }];
    p.mode = 40;
    // the inspected node still says "not owned" after the purchase: the live list says owned
    p.cm.node = Some(crate::classmastery::Node { x08: 100, x05: 1, x04: 0, ..Default::default() });
    quests::refresh(&p, None);
    gesture(&mut p, &host, "return eqoa.actions.mastery_buy(100)");
    expect_code(&host, "not_ready");
    assert_eq!(p.cm.pending, 0, "no duplicate purchase request");
    gesture(&mut p, &host, "return eqoa.actions.mastery_refund(100)");
    assert!(last_ok(&host));
    assert_eq!(p.cm.pending, 0, "the call only asks");
    player_says_yes(&mut p);
    assert_eq!(p.cm.pending, 3);
}

#[test]
fn review_d_edit_box_replaced_and_quest_stamp_changed_are_stale() {
    let (mut p, host) = rig_confirm_gated();
    p.open_edit(0x0B0F_0000, 128, -1, false);
    gesture_then(
        &mut p,
        &host,
        "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'Bob', true)",
        |p| p.edit.purpose = 0x0B04_0000,
    );
    expect_code(&host, "stale_handle");
    assert!(p.edit.text.is_empty());
    assert_eq!(p.mode, 2);

    // the journal's stamp moved with the same titles before dispatch
    quests(&mut p, &["Bat Eyes", "The Militia"]);
    let sent = p.session.sends_lost;
    gesture_then(&mut p, &host, "return eqoa.actions.drop_quest(eqoa.quests.list()[2].ref)", |p| p.quests.stamp = 8);
    expect_code(&host, "stale_handle");
    assert_eq!(p.session.sends_lost, sent);
}

#[test]
fn review_d_text_dialog_done_and_report_confirm_refused_at_queue_time() {
    let (mut p, host) = rig();
    p.mode = 9;
    p.priv_chat.set_text(&crate::ui::wide("Hail!"));
    gesture(&mut p, &host, "local w = eqoa.windows.find('text_dialog'); return eqoa.actions.dialog_answer(w.ref, 1)");
    assert!(last_ok(&host));
    assert_eq!(p.held, Some(134), "Done is Cross");
    p.held = None;
    p.mode = 9; // Cross really closed it; open it again
    p.priv_chat.set_text(&crate::ui::wide("Hail!"));
    gesture(&mut p, &host, "local w = eqoa.windows.find('text_dialog'); return eqoa.actions.dialog_answer(w.ref, 2)");
    expect_code(&host, "out_of_range");

    p.mode = 14;
    p.mbox.prompt(&crate::ui::wide("Send report?"), 1, 0, 0x0B0B_1002, 0);
    gesture(&mut p, &host, "local w = eqoa.windows.find('confirm'); return eqoa.actions.dialog_answer(w.ref, 1)");
    host.execute("assert(last_err and last_err.code == 'permission_denied' and results[1] == nil, 'refused before queueing')").unwrap();
}

#[test]
fn dialog_answer_walks_the_confirm_and_the_report_guard_holds() {
    let (mut p, host) = rig();
    p.mode = 14;
    // a group invitation: the prompt a mod may accept
    p.mbox.prompt(&crate::ui::wide("Join the group?"), 1, 0, 0x0702_0000, 0);
    gesture(&mut p, &host, "local w = eqoa.windows.find('confirm'); sel = w.dialog.selection; return eqoa.actions.dialog_answer(w.ref, 1)");
    assert!(last_ok(&host));
    host.execute("assert(sel == 2, 'a yes/no box starts on No')").unwrap();
    // from No the answer Yes is Left then Enter
    let want: Vec<i32> = vec![136, 134];
    let mut got = vec![p.held.unwrap()];
    got.extend(p.key_queue.iter().copied());
    assert_eq!(got, want);
    p.held = None;
    p.key_queue.clear();

    gesture(&mut p, &host, "local w = eqoa.windows.find('confirm'); return eqoa.actions.dialog_answer(w.ref, 3)");
    expect_code(&host, "out_of_range");

    // the report confirmation never takes synthetic input
    p.mbox.p2 = 0x0B0B_1002;
    gesture(&mut p, &host, "local w = eqoa.windows.find('confirm'); return eqoa.actions.dialog_answer(w.ref, 1)");
    expect_code(&host, "permission_denied");
    assert_eq!(p.held, None);
    gesture(&mut p, &host, "local w = eqoa.windows.find('confirm'); return eqoa.actions.close_window(w.ref)");
    expect_code(&host, "permission_denied");
    assert_eq!(p.held, None);

    // the support window is refused already at queue time
    p.mbox.p2 = 0;
    p.mode = 31;
    gesture(&mut p, &host, "local w = eqoa.windows.find('support_request'); return eqoa.actions.close_window(w.ref)");
    expect_code(&host, "permission_denied");
}

#[test]
fn input_text_types_through_the_editor_and_guards_reports_and_passwords() {
    let (mut p, host) = rig();
    p.open_edit(0x0B0F_0000, 128, -1, false);
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'hello there')");
    assert!(last_ok(&host));
    assert_eq!(String::from_utf16_lossy(&p.edit.text), "hello there");
    assert_eq!(p.mode, 2, "not submitted");

    // characters the game's keyboard cannot type are refused, the old text stays
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'caf\u{e9}')");
    expect_code(&host, "invalid_argument");
    assert_eq!(String::from_utf16_lossy(&p.edit.text), "hello there");

    // the report routes, also wrapped in a tell, never reach the editor
    for text in ["/bug my note", "#BUG", "/tell Bob /bug x"] {
        gesture(&mut p, &host, &format!("local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, '{text}', true)"));
        expect_code(&host, "permission_denied");
        assert_eq!(String::from_utf16_lossy(&p.edit.text), "hello there");
    }

    // submit is the player's edit_done: the chat line goes out and the editor closes
    let sent = p.session.sends_lost;
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'hi all', true)");
    assert!(last_ok(&host));
    assert_eq!(p.mode, 0);
    assert!(p.session.sends_lost > sent);

    // password fields and the report editor are refused
    p.open_edit(0x0B0F_0000, 128, -1, false);
    p.edit.password = true;
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'secret')");
    expect_code(&host, "permission_denied");
    assert!(p.edit.text.is_empty());
    p.edit.password = false;
    p.edit.purpose = 0x0B0B_1002;
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'note')");
    expect_code(&host, "permission_denied");
    assert!(p.edit.text.is_empty());
}

#[test]
fn capabilities_are_supported_for_what_is_wired() {
    let (_p, host) = rig();
    host.execute(
        r#"
        -- drop_quest is supported (the player's own question comes first)
        for _, n in ipairs({"mastery_share","mastery_browse","close_window","select_row","activate_row","dialog_answer","input_text","menu_command","drop_quest","destroy"}) do
            local c = eqoa.capabilities.get("eqoa.actions." .. n)
            assert(c and c.status == "supported", n)
        end
        -- the mastery steps the game confirms are supported: each asks the player first
        for _, n in ipairs({"mastery_buy","mastery_refund","train_stats","request_factions","request_combat_record"}) do
            local c = eqoa.capabilities.get("eqoa.actions." .. n)
            assert(c and c.status == "supported", n)
        end
        local b = eqoa.capabilities.get("eqoa.actions.buttons")
        assert(b and b.status == "unknown")
        "#,
    )
    .unwrap();
}

#[test]
fn batch_chat_checks_the_grant_for_the_final_line() {
    let p = ready();
    let host = Host::with_test_capabilities(&["eqoa.actions.chat", "eqoa.actions.batch"]).unwrap();
    host.execute(
        r#"
        local id, err = eqoa.actions.batch({{kind='chat', text='/sit'}})
        assert(id == nil and err.code == 'permission_denied', 'batch slash line requires command')
        assert(err.message:find('eqoa.actions.command', 1, true), err.message)
        assert(eqoa.actions.batch({{kind='chat', text='hello'}}))
        "#,
    )
    .unwrap();
    drop(p);
}

#[test]
fn native_chat_editor_checks_the_submitted_lines_grant() {
    let (mut p, host) = rig_with_capabilities(&["eqoa.actions.input_text", "eqoa.actions.chat"]);
    p.open_edit(0x0B0F_0000, 128, -1, false);
    let sent = p.session.sends_lost;
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, '/say hidden', true)");
    expect_code(&host, "permission_denied");
    assert_eq!(p.session.sends_lost, sent);
    assert!(p.edit.text.is_empty());
    assert_eq!(p.mode, 2);
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'hello', true)");
    assert!(last_ok(&host));
    assert!(p.session.sends_lost > sent);
}

#[test]
fn batch_chat_rejects_the_utf16_cutoff() {
    let (mut p, host) = rig();
    let sent = p.session.sends_lost;
    for line in ["a".repeat(128), "😀".repeat(64)] {
        host.lua.globals().set("chat_line", line).unwrap();
        gesture(&mut p, &host, "return eqoa.actions.batch({{kind='chat', text=chat_line}})");
        expect_code(&host, "invalid_argument");
        assert_eq!(p.session.sends_lost, sent);
    }
    host.lua.globals().set("chat_line", format!("{}a", "😀".repeat(63))).unwrap();
    gesture(&mut p, &host, "return eqoa.actions.batch({{kind='chat', text=chat_line}})");
    assert!(last_ok(&host));
    assert!(p.session.sends_lost > sent);
}

const TYPE_HELLO: &str = "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'hello', true)";

/// The Who list's Tell opens the chat editor, and submitting it sends `/t <name> <text>`:
/// a slash command whatever the typed text is, so it needs `eqoa.actions.command`.
#[test]
fn who_list_tell_editor_needs_the_command_grant() {
    let (mut p, host) = rig_with_capabilities(&["eqoa.actions.input_text", "eqoa.actions.chat"]);
    p.open_edit(0xB0F0000, 128, -1, false);
    p.who_tell = Some("Bob".into());
    let sent = p.session.sends_lost;
    gesture(&mut p, &host, TYPE_HELLO);
    expect_code(&host, "permission_denied");
    assert_eq!(p.session.sends_lost, sent, "no tell went out");
    assert_eq!(p.who_tell.as_deref(), Some("Bob"), "the Tell editor is still open");

    let (mut p, host) =
        rig_with_capabilities(&["eqoa.actions.input_text", "eqoa.actions.chat", "eqoa.actions.command"]);
    p.open_edit(0xB0F0000, 128, -1, false);
    p.who_tell = Some("Bob".into());
    let sent = p.session.sends_lost;
    gesture(&mut p, &host, TYPE_HELLO);
    assert!(last_ok(&host));
    assert!(p.session.sends_lost > sent, "with the command grant the tell goes out");
}

/// The line is judged when it is dispatched, from what the game will send then: a chat
/// editor that became the Who list's Tell after the request was queued refuses a chat-only mod.
#[test]
fn input_text_judges_the_line_at_dispatch() {
    let (mut p, host) = rig_with_capabilities(&["eqoa.actions.input_text", "eqoa.actions.chat"]);
    p.open_edit(0xB0F0000, 128, -1, false);
    let sent = p.session.sends_lost;
    gesture_then(&mut p, &host, TYPE_HELLO, |p| p.who_tell = Some("Bob".into()));
    expect_code(&host, "permission_denied");
    assert_eq!(p.session.sends_lost, sent, "no tell went out");
}

/// A slash line typed into the chat editor without submitting is still a command the
/// player is one key from sending: it needs the command grant like a submitted one.
#[test]
fn prefilled_slash_line_needs_the_command_grant() {
    let (mut p, host) = rig_with_capabilities(&["eqoa.actions.input_text", "eqoa.actions.chat"]);
    p.open_edit(0x0B0F_0000, 128, -1, false);
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, '/sit', false)");
    expect_code(&host, "permission_denied");
    assert!(p.edit.text.is_empty(), "nothing was typed");
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, 'hello', false)");
    assert!(last_ok(&host));
    assert_eq!(p.edit.text, crate::ui::wide("hello"));
}

/// Types `text` into the open edit box with `purpose` and submits it, for a mod holding `caps`.
fn submit_into(purpose: u32, caps: &[&str], text: &str) -> (Play, Host, u32) {
    let (mut p, host) = rig_with_capabilities(caps);
    p.open_edit(purpose, 64, -1, false);
    let sent = p.session.sends_lost;
    host.lua.globals().set("box_text", text).unwrap();
    gesture(&mut p, &host, "local w = eqoa.windows.find('input'); return eqoa.actions.input_text(w.ref, box_text, true)");
    (p, host, sent)
}

const TEXT_ONLY: &[&str] = &["eqoa.actions.input_text"];
const WITH_CHAT: &[&str] = &["eqoa.actions.input_text", "eqoa.actions.chat"];
const WITH_COMMAND: &[&str] = &["eqoa.actions.input_text", "eqoa.actions.command"];

/// A box that names a player (buddy add, guild invite, ignore) takes `input_text` alone.
#[test]
fn name_boxes_need_only_input_text() {
    for purpose in [0x0B04_0000u32, 0x0B05_1000, 0x0B05_3001] {
        let (p, host, _) = submit_into(purpose, TEXT_ONLY, "Bob");
        assert!(last_ok(&host), "{purpose:#x}");
        assert_eq!(p.mode, 0, "{purpose:#x} was submitted");
    }
}

/// A box whose submit sends chat to a channel (Guild Say, the guild's message of the day)
/// also needs `eqoa.actions.chat`.
#[test]
fn channel_boxes_need_the_chat_grant() {
    for purpose in [0x0B05_1006u32, 0x0B05_100B] {
        let (p, host, sent) = submit_into(purpose, TEXT_ONLY, "hello guild");
        expect_code(&host, "permission_denied");
        assert_eq!(p.session.sends_lost, sent, "{purpose:#x} sent nothing");
        let (p, host, sent) = submit_into(purpose, WITH_CHAT, "hello guild");
        assert!(last_ok(&host), "{purpose:#x}");
        assert!(p.session.sends_lost > sent, "{purpose:#x} sent with the chat grant");
    }
}

/// A box whose submit runs a command (a GM command edit, the alarm) also needs
/// `eqoa.actions.command`.
#[test]
fn command_boxes_need_the_command_grant() {
    for purpose in [0xA100_0005u32, 0x0B0E_000A] {
        let (_, host, _) = submit_into(purpose, WITH_CHAT, "10");
        expect_code(&host, "permission_denied");
        let (_, host, _) = submit_into(purpose, WITH_COMMAND, "10");
        assert!(last_ok(&host), "{purpose:#x}");
    }
}

/// A box not in the table is refused `unsupported`, and the report and community
/// suggestion boxes are refused whatever the grants.
#[test]
fn unlisted_and_refused_boxes() {
    let all = &["eqoa.actions.input_text", "eqoa.actions.chat", "eqoa.actions.command"];
    let (p, host, sent) = submit_into(0x0B0D_0042, all, "anything");
    expect_code(&host, "unsupported");
    assert_eq!(p.session.sends_lost, sent);
    let (_, host, _) = submit_into(0x0B0B_1002, all, "Bob");
    expect_code(&host, "permission_denied");
    let (p, host, _) = submit_into(crate::map::community::NOTE_PURPOSE, all, "a note");
    expect_code(&host, "unsupported");
    assert!(p.map.community.draft.is_none());
}
