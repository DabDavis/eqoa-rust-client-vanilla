//! The session contract: what a session's `data` holds, kind by
//! kind. A field a kind's `data` carries is declared on `eqoa.windows.SessionData`; reading a declared field a kind does
//! not carry is nil and silent; a name nothing declares is still `unknown_symbol`. The spec's table is checked against the
//! list the code declares from, so the two cannot drift.
use crate::modhost::vm::host::Host;
use crate::modhost::api::start_chat::SESSION_DATA;
use crate::modhost::api::events as native_events;
use crate::modhost::api::window_sessions as ws;
use crate::modhost::api::window_takeover::TakeoverKind;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// A sample value for a `data` field, shaped as the client builds it (so nested records are guarded as they are in play).
fn sample(field: &str) -> Value {
    match field {
        "talked_to" => json!({"id": 7, "name": "Guard"}),
        "offer" => json!({"seq": 1, "name": "Sword", "list": "inventory", "key": 3}),
        "inventory" => json!({"open": true, "slot": 1, "name": "Kel", "stats": [1, 2, 3, 4, 5, 6, 7], "records": []}),
        "spells" => json!({"open": true, "slot": 1, "name": "Kel", "slots": ["0", "0", "0", "0", "0", "0", "0", "0", "0", "0"], "spells": []}),
        "entries" | "links" | "catch" | "slots" | "options" | "rolls" | "choices" => json!([]),
        "available" | "own_out" | "waiting" | "alpha" | "open" | "no_dye" | "casting" | "ready" | "list" => json!(true),
        "token" | "current" | "perfect_from" | "perfect_to" | "fair_from" | "fair_to" => json!(5),
        _ => json!("x"),
    }
}

fn data_for(fields: &str) -> Value {
    let mut o = serde_json::Map::new();
    for f in fields.split_whitespace() {
        o.insert(f.to_string(), sample(f));
    }
    Value::Object(o)
}

fn union() -> BTreeSet<&'static str> {
    SESSION_DATA.iter().flat_map(|(_, f)| f.split_whitespace()).collect()
}

fn host() -> Host {
    Host::with_test_capabilities(&["eqoa.windows.session", "eqoa.events.on"]).unwrap()
}

/// For every kind: each field the table gives it reads, each other declared field reads nil, and neither says anything
/// to the log. A name nobody declares still does. Negative control (run red, see the report): with the A2 and A11 names
/// left out of `SESSION_DATA_ALL`, `data.options` on a `text_dialog` raised `SessionData.options [unknown_symbol]`.
#[test]
fn session_data_every_kinds_fields_read_without_a_diagnostic() {
    ws::reset_for_test();
    let h = host();
    let vm = native_events::bus(&h.lua).borrow().vm;
    let every: BTreeSet<&str> = union();
    let mut kinds: Vec<(&str, &str)> = SESSION_DATA.to_vec();
    // kinds that carry no `data`: their table is empty, and every declared name still reads nil
    for none in ["loot", "trade", "friend_request", "map", "blacksmith"] {
        kinds.push((none, ""));
    }
    for (kind, fields) in &kinds {
        let k = TakeoverKind::parse(kind).unwrap();
        let s = ws::start_dialog_session(vm, "t", k, if fields.is_empty() { Value::Null } else { data_for(fields) });
        let have: BTreeSet<&str> = fields.split_whitespace().collect();
        let mut lua = format!("local s = assert(eqoa.windows.session('{kind}'), '{kind}')\nassert(s.ref == '{}')\n", s.id);
        for f in &every {
            if have.contains(f) {
                lua.push_str(&format!("assert(s.data.{f} ~= nil, '{kind}: {f} is carried')\n"));
            } else {
                lua.push_str(&format!("assert(s.data.{f} == nil, '{kind}: {f} is not carried')\n"));
            }
        }
        h.execute(&lua).unwrap();
        let logs = h.drain_logs().unwrap();
        assert!(logs.iter().all(|l| !l.contains("unknown_symbol")), "{kind}: a documented field was diagnosed: {logs:?}");
    }
    // an undocumented name is still diagnosed, on a kind with data and on one without
    for kind in ["response_dialog", "loot"] {
        // a name once diagnosed is not told twice: one name for each kind
        let name = format!("not_a_field_{kind}");
        h.execute(&format!("assert(eqoa.windows.session('{kind}').data.{name} == nil)")).unwrap();
        let logs = h.drain_logs().unwrap();
        assert!(
            logs.iter().any(|l| l.contains(&format!("SessionData.{name}")) && l.contains("unknown_symbol")),
            "{kind}: an undeclared name is diagnosed: {logs:?}"
        );
    }
}

/// The nested records are guarded too: a field a mercenary's `inventory` has reads; one it has not is diagnosed.
#[test]
fn session_data_nested_records_are_guarded_as_their_own_shapes() {
    ws::reset_for_test();
    let h = host();
    let vm = native_events::bus(&h.lua).borrow().vm;
    ws::start_dialog_session(vm, "t", TakeoverKind::TextDialog, data_for("text talked_to"));
    ws::start_dialog_session(vm, "t", TakeoverKind::MercItems, data_for("available own_out waiting inventory"));
    h.execute("local d = eqoa.windows.session('text_dialog').data; assert(d.talked_to.id == 7 and d.talked_to.name == 'Guard')").unwrap();
    h.execute("local d = eqoa.windows.session('mercenary_items').data; assert(d.inventory.name == 'Kel' and d.inventory.max_hp == nil)").unwrap();
    assert!(h.drain_logs().unwrap().iter().all(|l| !l.contains("unknown_symbol")));
    h.execute("assert(eqoa.windows.session('text_dialog').data.talked_to.rank == nil)").unwrap();
    assert!(h.drain_logs().unwrap().iter().any(|l| l.contains("TalkedTo.rank") && l.contains("unknown_symbol")));
}





