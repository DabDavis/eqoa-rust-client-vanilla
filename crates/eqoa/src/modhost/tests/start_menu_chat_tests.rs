//! Without a running game: the two new takeover kinds and their rules, the session data a mod reads, the
//! chat reads (`tabs`, `reply_to`, a line's `kind`), the three actions' arguments and capabilities, and the two
//! bundled mods (Start Menu, Chat) loaded and driven the way a player does.
//!
//! Each test names its negative control: what it would see if the change were not there.
use crate::modhost::api::broker as action_broker;
use crate::modhost::ui::imgui::Bridge;
use crate::modhost::vm::discovery::{DiscoveredAddon, Extensions};
use crate::modhost::vm::host::Host;
use crate::modhost::api::start_chat as native_a6;
use crate::modhost::api::core::{CORE, Core};
use crate::modhost::api::events as native_events;
use crate::modhost::api::window_sessions as ws;
use crate::modhost::api::window_takeover::{self, TakeoverKind};
use dear_imgui_rs::Context;
use serde_json::json;
use std::path::PathBuf;

fn fresh() {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    crate::modhost::api::core::fixture_demand(true);
    action_broker::reset_all_for_test();
    ws::reset_for_test();
    native_a6::reset_for_test();
    window_takeover::reset_all_for_test();
    window_takeover::forget_switch_for_test();
    CORE.with(|c| c.borrow_mut().view.in_world = true);
}

fn host_with(id: &str, caps: &[&str], replaces: &[&str]) -> Host {
    let host = Host::new().unwrap();
    {
        let sess = crate::modhost::api::session(&host.lua);
        let mut s = sess.borrow_mut();
        s.addon = id.to_string();
        s.native_manifest = true;
        s.capabilities = Some(caps.iter().map(|c| (*c).to_string()).collect());
        s.replaces = replaces.iter().map(|r| (*r).to_string()).collect();
    }
    host
}

const TAKEOVER: &[&str] = &["eqoa.windows.takeover", "eqoa.windows.session", "eqoa.events.on"];

#[test]
fn start_menu_and_chat_entry_are_held_whole_and_declared() {
    fresh();
    let h = host_with("holder", TAKEOVER, &["start_menu", "chat_entry"]);
    h.execute(
        r#"
        for _, kind in ipairs({'start_menu', 'chat_entry'}) do
            local ok, e = eqoa.windows.takeover(kind, {scope = 'own'})
            assert(ok == nil and e.code == 'invalid_argument', kind .. ' own: ' .. tostring(e and e.code))
            local ok2, e2 = eqoa.windows.takeover(kind)
            assert(ok2 == nil and e2.code == 'invalid_argument', 'the default scope is own')
            assert(eqoa.windows.takeover(kind, {scope = 'all'}) == true, kind)
            assert(eqoa.windows.taken(kind) == true)
        end
        local all = eqoa.windows.taken()
        assert(all.start_menu == true and all.chat_entry == true and all.holders.start_menu ~= nil)
        assert(eqoa.windows.release('start_menu') == true)
        assert(eqoa.windows.taken('start_menu') == false and eqoa.windows.taken('chat_entry') == true)
    "#,
    )
    .unwrap();
    // `all` needs the manifest to say it replaces the window (the negative control: the old answer was 'unsupported')
    let bare = host_with("bare", TAKEOVER, &[]);
    bare.execute(
        r#"local ok, e = eqoa.windows.takeover('start_menu', {scope = 'all'}); assert(ok == nil and e.code == 'not_declared', e and e.code)"#,
    )
    .unwrap();
    // one holder: a second mod is told who has it
    let rival = host_with("rival", TAKEOVER, &["chat_entry"]);
    rival
        .execute(r#"local ok, e = eqoa.windows.takeover('chat_entry', {scope = 'all'}); assert(ok == nil and e.code == 'busy', e and e.code)"#)
        .unwrap();
    // the player's switch refuses it and releases it
    window_takeover::set_use_game_windows(true);
    assert!(!window_takeover::is_taken(TakeoverKind::ChatEntry), "the switch released the claim");
    h.execute(r#"local ok, e = eqoa.windows.takeover('chat_entry', {scope = 'all'}); assert(ok == nil and e.code == 'unavailable', e and e.code)"#).unwrap();
    window_takeover::set_use_game_windows(false);
}

#[test]
fn a_mod_cannot_open_these_two_itself() {
    fresh();
    let h = host_with("opener", &["eqoa.windows.session"], &[]);
    h.execute(
        r#"
        for _, kind in ipairs({'start_menu', 'chat_entry'}) do
            local s, e = eqoa.windows.open_session(kind)
            assert(s == nil and e.code == 'invalid_argument', kind .. ': ' .. tostring(e and e.code))
        end
    "#,
    )
    .unwrap();
}

#[test]
fn a_client_session_carries_its_data_and_changes_are_told() {
    fresh();
    let h = host_with("reader", TAKEOVER, &["start_menu"]);
    h.execute("log = {}; eqoa.events.on('windows.session', function(e) log[#log + 1] = e.data.phase .. ':' .. e.data.kind .. ':' .. e.data.revision end)").unwrap();
    let vm = native_events::bus(&h.lua).borrow().vm;
    let data = json!({"entries": [{"text": "Character", "enabled": true, "entries": [{"text": "Summary", "enabled": true, "command": "0x3020000:0"}]}]});
    let s = ws::open_client(vm, "reader", "start_menu", "key", data.clone());
    crate::modhost::api::core::flush_deferred();
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        s = eqoa.windows.session('start_menu')
        assert(s.kind == 'start_menu' and s.origin == 'player' and s.opened_from == 'key' and s.title == 'Start Menu')
        assert(s.data.entries[1].text == 'Character' and s.data.entries[1].entries[1].command == '0x3020000:0')
        assert(log[1]:find('^opened:start_menu:'), log[1])
    "#,
    )
    .unwrap();
    // opened again: the same session, a new revision, told as changed
    let again = ws::open_client(vm, "reader", "start_menu", "key", data);
    assert_eq!(again.id, s.id);
    assert!(again.revision > s.revision);
    crate::modhost::api::core::flush_deferred();
    native_events::dispatch(&h).unwrap();
    h.execute("assert(log[2]:find('^changed:start_menu:'), tostring(log[2]))").unwrap();
    // the mod closes it
    h.execute("assert(eqoa.windows.close_session(s.ref) == true); assert(eqoa.windows.session('start_menu') == nil)").unwrap();
    // control: a session the mod's window opened itself has no data
    let own = ws::open(vm, "reader", "inventory", "key").unwrap();
    assert_eq!(own.json(false)["data"], json!({}), "data is always a table: empty for every other window");
}

#[test]
fn chat_reads() {
    fresh();
    let h = host_with("reader", &["eqoa.events.on"], &[]);
    h.execute("local t, e = eqoa.chat.tabs(); assert(t == nil and e.code == 'not_in_world', e and e.code); local r, e2 = eqoa.chat.reply_to(); assert(r == nil and e2.code == 'not_in_world')").unwrap();
    native_a6::set_chat_info(native_a6::ChatInfo {
        tabs: vec![(0, "Main".into(), vec!["say", "system"]), (2, "Loot".into(), vec!["loot", "rolls"])],
        reply_to: "Dab".into(),
    });
    h.execute(
        r#"
        local t = eqoa.chat.tabs()
        assert(#t.tabs == 2 and t.tabs[1].name == 'Main' and t.tabs[1].index == 0 and t.tabs[2].index == 2)
        assert(t.tabs[2].kinds[1] == 'loot' and t.tabs[2].kinds[2] == 'rolls')
        assert(#t.kinds == 11 and t.kinds[1] == 'say' and t.kinds[10] == 'system' and t.kinds[11] == 'raid')
        assert(eqoa.chat.reply_to() == 'Dab')
    "#,
    )
    .unwrap();
    native_a6::set_chat_info(native_a6::ChatInfo { tabs: vec![(0, "Main".into(), vec![])], reply_to: String::new() });
    h.execute("assert(eqoa.chat.reply_to() == nil, 'nobody has sent a tell')").unwrap();
}

#[test]
fn a_chat_message_says_what_kind_of_line_it_is() {
    fresh();
    let h = host_with("reader", &["eqoa.events.on"], &[]);
    for (text, color) in [
        ("Dab tells you, 'hello'", [1.0, 0.5, 1.0, 1.0]),
        ("Dab shouts: hello", [1.0; 4]),
        ("You gain experience!", [1.0; 4]),
        ("Dab tells the group, 'pull'", [0.5, 0.5, 1.0, 1.0]),
    ] {
        crate::modhost::api::core::observe_text(text, color);
    }
    crate::modhost::api::core::flush_deferred();
    h.execute(
        r#"
        local m = eqoa.chat.history(10)
        assert(m[1].kind == 'tells' and m[2].kind == 'shouts' and m[4].kind == 'group', m[1].kind .. m[2].kind .. m[4].kind)
        assert(#m[1].links == 0)
    "#,
    )
    .unwrap();
}

#[test]
fn chat_line_checks_its_arguments() {
    fresh();
    let h = host_with("sender", &["eqoa.actions.chat", "eqoa.actions.command"], &[]);
    h.execute(
        r#"
        local function bad(code, ...)
            local r, e = eqoa.actions.chat_line(...)
            assert(r == nil and e.code == code, tostring(code) .. ' got ' .. tostring(e and e.code) .. ' for ' .. tostring((...)))
        end
        bad('invalid_argument', 'nowhere', 'hi')
        bad('invalid_argument', 'say', '')
        bad('invalid_argument', 'say', '/quit', nil)
        bad('invalid_argument', 'say', '#x')
        bad('invalid_argument', 'tell', 'hi')
        bad('invalid_argument', 'tell', 'hi', {to = 'two words'})
        bad('invalid_argument', 'say', 'hi', {to = 'Dab'})
        bad('invalid_argument', 'say', '/bug it broke')
        bad('invalid_argument', 'tell', '#bug it broke', {to = 'Dab'})
        bad('out_of_range', 'say', string.rep('x', 126))
        bad('out_of_range', 'say', 'abcdefgh', {links = {{start = 5, len = 9, list = 'inventory', key = 1}}})
        bad('out_of_range', 'say', 'abcdefghij', {links = {
            {start = 1, len = 1, list = 'inventory', key = 1}, {start = 2, len = 1, list = 'inventory', key = 2},
            {start = 3, len = 1, list = 'inventory', key = 3}, {start = 4, len = 1, list = 'inventory', key = 4},
            {start = 5, len = 1, list = 'inventory', key = 5}}})
        bad('invalid_argument', 'say', 'abc', {links = {{start = 1, len = 1, list = 'garden', key = 1}}})
        -- accepted: each channel, a tell with a name, a link
        for _, c in ipairs({'say', 'group', 'guild', 'shout', 'reply'}) do assert(eqoa.actions.chat_line(c, 'hello')) end
        assert(eqoa.actions.chat_line('tell', 'hello', {to = 'Wil'}))
        assert(eqoa.actions.chat_line('say', 'look Sword', {links = {{start = 6, len = 5, list = 'inventory', key = 11}}}))
    "#,
    )
    .unwrap();
    assert_eq!(action_broker::queued_count_for_test(), 7);
    assert!(action_broker::queued_kinds_for_test().iter().all(|k| *k == "chat_line"));
    // the frozen slash rule: every channel but say goes as a slash command and needs `command`; say needs `chat`
    let chat_only = host_with("chat_only", &["eqoa.actions.chat"], &[]);
    chat_only.execute(
        r#"
        assert(eqoa.actions.chat_line('say', 'hello'), 'say is an ordinary line')
        for _, c in ipairs({'group', 'guild', 'shout', 'reply'}) do
            local r, e = eqoa.actions.chat_line(c, 'hello'); assert(r == nil and e.code == 'permission_denied', c .. ': ' .. tostring(e and e.code))
        end
        local r, e = eqoa.actions.chat_line('tell', 'hello', {to = 'Wil'}); assert(r == nil and e.code == 'permission_denied', e and e.code)
    "#,
    )
    .unwrap();
    let command_only = host_with("command_only", &["eqoa.actions.command"], &[]);
    command_only.execute(
        r#"
        assert(eqoa.actions.chat_line('group', 'hello'))
        local r, e = eqoa.actions.chat_line('say', 'hello'); assert(r == nil and e.code == 'permission_denied', e and e.code)
    "#,
    )
    .unwrap();
    action_broker::reset_all_for_test();
    // the negative control: without the chat capability nothing is queued, and the refusal says which
    let none = host_with("mute", &["eqoa.actions.command"], &[]);
    none.execute("local r, e = eqoa.actions.chat_line('say', 'hi'); assert(r == nil and e.code == 'permission_denied', e and e.code)").unwrap();
    let undeclared = Host::new().unwrap();
    undeclared.execute("local r, e = eqoa.actions.chat_line('say', 'hi'); assert(r == nil and e.code == 'not_declared', e and e.code)").unwrap();
}

#[test]
fn set_channel_and_open_link_and_menu_command_need_their_own_capability() {
    fresh();
    let none = host_with("none", &["eqoa.actions.chat"], &[]);
    none.execute(
        r#"
        local r, e = eqoa.actions.set_channel('say'); assert(r == nil and e.code == 'permission_denied', e and e.code)
        local r2, e2 = eqoa.actions.open_link(1, 'x'); assert(r2 == nil and e2.code == 'permission_denied', e2 and e2.code)
        local r3, e3 = eqoa.actions.menu_command('ws-1', 'x'); assert(r3 == nil and e3.code == 'permission_denied', e3 and e3.code)
    "#,
    )
    .unwrap();
    let h = host_with("all", &["eqoa.actions.set_channel", "eqoa.actions.open_link", "eqoa.actions.menu_command"], &[]);
    h.execute(
        r#"
        for _, c in ipairs({'say', 'group', 'shout', 'guild'}) do assert(eqoa.actions.set_channel(c)) end
        local r, e = eqoa.actions.set_channel('tell'); assert(r == nil and e.code == 'invalid_argument')
        local r2, e2 = eqoa.actions.open_link(4242, 'Rusty Sword'); assert(r2 == nil and e2.code == 'not_found', e2 and e2.code)
        local r3, e3 = eqoa.actions.menu_command('ws-1', '0xa010000:0'); assert(r3 == nil and e3.code == 'stale_handle', e3 and e3.code)
    "#,
    )
    .unwrap();
    // a link a chat line carried can be opened (queued: the client opens the card)
    native_a6::stash_links(&[(0, 5, 4242)]);
    crate::modhost::api::core::observe_text("Sword here", [1.0; 4]);
    h.execute("assert(eqoa.actions.open_link(4242, 'Sword'))").unwrap();
    h.execute("local r, e = eqoa.actions.open_link(4242, ''); assert(r == nil and e.code == 'invalid_argument')").unwrap();
    // a link stashed for an event that made no line is not kept for the next line
    native_a6::stash_links(&[(0, 4, 9999)]);
    native_a6::event_boundary();
    native_a6::event_boundary();
    crate::modhost::api::core::observe_text("Plain line", [1.0; 4]);
    h.execute("local r, e = eqoa.actions.open_link(9999, 'Plai'); assert(r == nil and e.code == 'not_found', e and e.code)").unwrap();
}

// ---- the two bundled mods ----




fn context() -> Context {
    let mut context = Context::create();
    context.set_ini_filename::<PathBuf>(None).unwrap();
    context.io_mut().set_display_size([1024.0, 768.0]);
    context.io_mut().set_delta_time(1.0 / 60.0);
    context.font_atlas().try_claim_legacy_renderer().unwrap().build();
    context
}

fn frames(host: &Host, bridge: &Bridge, context: &mut Context, n: usize) -> usize {
    let mut vertices = 0;
    for _ in 0..n {
        context.frame();
        bridge
            .invoke(|| {
                native_events::dispatch(host)?;
                native_events::render(host)
            })
            .unwrap();
        vertices = context.render_legacy().draw_data().total_vtx_count();
    }
    vertices
}

fn key(host: &Host, name: &str, text: &str) {
    CORE.with(|c| {
        c.borrow_mut().emit(
            "input.key",
            json!({"key": name, "combo": name, "down": true, "repeat": false, "synthetic": false, "text": text}),
        )
    });
    native_events::dispatch(host).unwrap();
}







// ---- a test in play evening (lane A): typing, rename, channels, Shift+T, combat -------------------------------

fn tick_n(host: &Host, bridge: &Bridge, context: &mut Context, n: usize) {
    for _ in 0..n {
        CORE.with(|c| c.borrow_mut().frame += 1);
        frames(host, bridge, context, 1);
    }
}

/// A key the way a real keyboard gives it to the mods (`input::route_mod_key`, the viewer's own policy): down and up.
fn real_key(host: &Host, key: winit::keyboard::Key) {
    crate::modhost::ui::input::route_mod_key(&key, true, false, false, true, false);
    crate::modhost::ui::input::route_mod_key(&key, false, false, false, true, false);
    crate::modhost::api::core::flush_deferred();
    native_events::dispatch(host).unwrap();
}

fn real_text(host: &Host, text: &str) {
    for c in text.chars() {
        let key = if c == ' ' { winit::keyboard::Key::Named(winit::keyboard::NamedKey::Space) } else { winit::keyboard::Key::Character(c.to_string().into()) };
        real_key(host, key);
    }
}

fn named(host: &Host, k: winit::keyboard::NamedKey) {
    real_key(host, winit::keyboard::Key::Named(k));
}


fn probe_str(host: &Host, code: &str) -> String {
    host.lua.load(format!("return tostring({code})")).eval().unwrap()
}









#[test]
fn a_failing_handler_releases_its_windows_and_is_told_they_closed() {
    fresh();
    let h = host_with("faulty", TAKEOVER, &["start_menu", "chat_entry"]);
    let other = host_with("steady", TAKEOVER, &["raid_ready"]);
    h.execute(
        r#"
        assert(eqoa.windows.takeover('start_menu', {scope = 'all'}))
        assert(eqoa.windows.takeover('chat_entry', {scope = 'all'}))
        log = {}
        eqoa.events.on('windows.session', function(e) log[#log + 1] = e.data.phase .. ':' .. e.data.kind .. ':' .. tostring(e.data.reason) end)
        eqoa.events.on('windows.session', function(e) if e.data.phase == 'opened' then error('boom') end end)
    "#,
    )
    .unwrap();
    other.execute("assert(eqoa.windows.takeover('raid_ready', {scope = 'all'}))").unwrap();
    let vm = native_events::bus(&h.lua).borrow().vm;
    ws::open_client(vm, "faulty", "start_menu", "key", json!({"entries": []}));
    crate::modhost::api::core::flush_deferred();
    native_events::dispatch(&h).unwrap();
    assert!(!window_takeover::is_taken(TakeoverKind::StartMenu), "released with the failure");
    assert!(!window_takeover::is_taken(TakeoverKind::ChatEntry), "every kind it held");
    assert!(window_takeover::is_taken(TakeoverKind::RaidReady), "another mod's claim stays");
    crate::modhost::api::core::flush_deferred();
    native_events::dispatch(&h).unwrap();
    h.execute("assert(log[2] == 'closed:start_menu:failed', tostring(log[2]))").unwrap();
    assert!(ws::get(vm, "start_menu").is_none());
    // the control: a healthy mod keeps what it holds
    let fine = host_with("fine", TAKEOVER, &["start_menu"]);
    fine.execute("assert(eqoa.windows.takeover('start_menu', {scope = 'all'})); eqoa.events.on('windows.session', function() end)").unwrap();
    let vm2 = native_events::bus(&fine.lua).borrow().vm;
    ws::open_client(vm2, "fine", "start_menu", "key", json!({"entries": []}));
    crate::modhost::api::core::flush_deferred();
    native_events::dispatch(&fine).unwrap();
    assert!(window_takeover::is_taken(TakeoverKind::StartMenu));
    assert!(ws::get(vm2, "start_menu").is_some());
}

include!("chat_hud_scale_tests.rs");


/// A second mod that listens to `input.key` (as a third-party one may) and writes down the text it is given.
fn listener() -> Host {
    let host = Host::new().unwrap();
    host.execute("texts, keys = {}, 0; eqoa.events.on('input.key', function(e) keys = keys + 1; if e.data.text then texts[#texts + 1] = e.data.text end end)").unwrap();
    host
}
fn heard(host: &Host) -> String {
    native_events::dispatch(host).unwrap();
    host.lua.load("return table.concat(texts, '|')").eval().unwrap()
}
fn ctrl_v(host: &Host) {
    paste_key(true);
    real_key(host, winit::keyboard::Key::Character("v".into()));
    paste_key(false);
}




/// Point 2: what a paste lets through is what typing does: everything but control characters, line breaks and tabs as a
/// space, at most 4096 characters. Negative control: the game's own boxes' filter drops the accents and symbols.
#[test]
fn a_paste_keeps_what_typing_keeps() {
    assert_eq!(crate::modhost::ui::input::paste_text_for_test("a\r\nb\rc\nd\te\u{7}f\u{2028}g\u{7f}"), "a b c d ef g");
    assert_eq!(crate::modhost::ui::input::paste_text_for_test("caf\u{e9} & $ ^ < > [ ] { } \\ | ` \u{65e5}"), "caf\u{e9} & $ ^ < > [ ] { } \\ | ` \u{65e5}");
    assert_eq!(crate::modhost::ui::input::paste_text_for_test(&"x".repeat(5000)).chars().count(), 4096);
    assert_eq!(crate::modhost::ui::input::paste_text_for_test(&"\u{e9}".repeat(5000)).chars().count(), 4096);
}


// ---- click a name for a tell: `ChatMessage.sender` and `eqoa.actions.open_chat_line` ----

/// `sender` is the game's own reading of who spoke (`chat::speaker`, which `Play::speaker_of` narrows to players): the bare
/// name, tags left out, nil where no player speaks. Negative control: a line observed with no speaker carries none, and so
/// does a creature's (the game dropped it), so the field follows the game's reading and not the text alone.
#[test]
fn a_chat_message_names_the_player_who_spoke_as_the_games_chat_reads_it() {
    fresh();
    let h = host_with("reader", &["eqoa.events.on"], &[]);
    let white = [1.0f32; 4];
    let tell = [1.0, 127.0 / 255.0, 1.0, 1.0];
    let cases: [(&str, [f32; 4]); 9] = [
        ("Ann: hello", white),
        ("Ann tells you, 'psst'", tell),
        ("[GM] Ann: hello", white),
        ("[OG] [HC] Ann shouts: hello", white),
        ("v.Ann tells the group: pull", [0.5, 0.5, 1.0, 1.0]),
        ("You told Ann, 'hi'", tell),
        ("Usage: /tell name message", white),
        ("You have slain a rat.", white),
        ("An\u{e9}: hello", white),
    ];
    for (text, color) in cases {
        // what `Play::add_chat` hands the observer: the game's reading of the line
        crate::modhost::api::core::observe_text_from(text, color, crate::chat::speaker(text, color));
    }
    // a creature of the line's name in view: the game's `speaker_of` returns none, whatever the text reads like
    crate::modhost::api::core::observe_text_from("Valrean: welcome, traveler", white, None);
    // control: the same line as a player's, with the speaker read
    crate::modhost::api::core::observe_text_from("Ann: hello", white, crate::chat::speaker("Ann: hello", white));
    crate::modhost::api::core::flush_deferred();
    h.execute(
        r#"
        local m = eqoa.chat.history(20)
        local want = { 'Ann', 'Ann', 'Ann', 'Ann', 'v.Ann', false, false, false, false, false, 'Ann' }
        assert(#m == 11, #m)
        for i, w in ipairs(want) do
            if w then assert(m[i].sender == w, i .. ': ' .. tostring(m[i].sender) .. ' for ' .. m[i].text)
            else assert(m[i].sender == nil, i .. ': ' .. tostring(m[i].sender) .. ' for ' .. m[i].text) end
        end
    "#,
    )
    .unwrap();
}

/// `open_chat_line` needs its own capability and checks its text; a valid call is queued and sends nothing.
/// Negative control: a call with the capability and a good text is queued (the refusals are not a broken action).
#[test]
fn open_chat_line_checks_its_text_and_needs_its_capability() {
    fresh();
    let none = host_with("none", &["eqoa.actions.chat", "eqoa.actions.command"], &[]);
    none.execute("local r, e = eqoa.actions.open_chat_line('/tell Ann '); assert(r == nil and e.code == 'permission_denied', e and e.code)").unwrap();
    // the line is judged by what would be sent (spec section 8, rule 4), though the player sends it: a slash line needs
    // `command`, any other `chat`, an empty one neither
    let only = host_with("only", &["eqoa.actions.open_chat_line"], &[]);
    only.execute(
        r#"
        local r, e = eqoa.actions.open_chat_line('/tell Ann '); assert(r == nil and e.code == 'permission_denied', e and e.code)
        local r2, e2 = eqoa.actions.open_chat_line('/quit'); assert(r2 == nil and e2.code == 'permission_denied', e2 and e2.code)
        local r3, e3 = eqoa.actions.open_chat_line('hello'); assert(r3 == nil and e3.code == 'permission_denied', e3 and e3.code)
        assert(eqoa.actions.open_chat_line(''))
    "#,
    )
    .unwrap();
    let chat_only = host_with("chat_only", &["eqoa.actions.open_chat_line", "eqoa.actions.chat"], &[]);
    chat_only
        .execute("local r, e = eqoa.actions.open_chat_line('/quit'); assert(r == nil and e.code == 'permission_denied', 'chat does not cover a slash line'); assert(eqoa.actions.open_chat_line('hello'))")
        .unwrap();
    action_broker::reset_all_for_test();
    let h = host_with("opener", &["eqoa.actions.open_chat_line", "eqoa.actions.chat", "eqoa.actions.command"], &[]);
    h.execute(
        r#"
        local function refused(text, code)
            local r, e = eqoa.actions.open_chat_line(text)
            assert(r == nil and e and e.code == code, tostring(code) .. ' for ' .. tostring(text) .. ': ' .. tostring(e and e.code))
        end
        refused(nil, 'invalid_argument')
        refused(42, 'invalid_argument')
        refused(string.rep('a', 128), 'invalid_argument')
        refused('/tell Ann\nhi', 'invalid_argument')
        refused('/tell Ann\0', 'invalid_argument')
    "#,
    )
    .unwrap();
    assert_eq!(action_broker::queued_count_for_test(), 0, "nothing queued by the refusals");
    h.execute("assert(eqoa.actions.open_chat_line('/tell Ann ')); assert(eqoa.actions.open_chat_line(string.rep('a', 127))); assert(eqoa.actions.open_chat_line(''))").unwrap();
    assert_eq!(action_broker::queued_kinds_for_test(), vec!["open_chat_line"; 3]);
    assert!(crate::modhost::api::chat_out::take_outgoing_chat().is_empty(), "opening a line sends nothing");
}



/// The player's paste key as the system has it: Ctrl+V, and Cmd+V on a Mac (`input::paste_key_held`).
fn paste_key(on: bool) {
    if cfg!(target_os = "macos") {
        crate::modhost::ui::input::set_super(on);
    } else {
        crate::modhost::ui::input::set_modifiers((on, false, false));
    }
}

/// The same with Alt also held (AltGr reads as Ctrl+Alt on Windows): a letter, not a paste.
fn paste_key_with_alt(on: bool) {
    if cfg!(target_os = "macos") {
        crate::modhost::ui::input::set_super(on);
        crate::modhost::ui::input::set_modifiers((false, on, false));
    } else {
        crate::modhost::ui::input::set_modifiers((on, on, false));
    }
}
