use crate::modhost::api::core::CORE;
use crate::modhost::api::weapon_sets::WeaponSetsSnapshot;
use crate::modhost::vm::host::{Host, Snapshot};

fn in_world(on: bool) {
    CORE.with(|c| c.borrow_mut().view.in_world = on);
}

/// `eqoa.weapon_sets.get()` answers with the usual codes where there is nothing to read: no arguments, not in the world,
/// a server without weapon sets (`unsupported`, spec section 1), data not ready (`unavailable`). The old CamelCase table
/// is gone with no alias.
#[test]
fn weapon_sets_read_answers_with_the_usual_codes() {
    let host = Host::new().unwrap();
    host.execute("assert(eqoa.weapon_sets and eqoa.weapon_sets.get, 'missing native API'); assert(eqoa.WeaponSets == nil)")
        .unwrap();
    let code = |lua: &str| -> String { host.lua.load(lua).eval().unwrap() };
    let call = "local w, e = eqoa.weapon_sets.get(%ARGS%); assert(w == nil); return e.code";
    in_world(false);
    assert_eq!(code(&call.replace("%ARGS%", "")), "not_in_world");
    in_world(true);
    assert_eq!(code(&call.replace("%ARGS%", "")), "unavailable", "nothing read yet");
    assert_eq!(code(&call.replace("%ARGS%", "1")), "invalid_argument");
    // a server without weapon sets
    let mut gear = crate::gear::Gear::default();
    gear.on = false;
    let menus = crate::hudmenu::HudMenus::default();
    host.snapshot.set(Snapshot {
        weapon_sets: WeaponSetsSnapshot::from_native(&gear, &Default::default(), &menus, true, &Default::default(), 0),
        ..Default::default()
    });
    assert_eq!(code(&call.replace("%ARGS%", "")), "unsupported");
    // not ready is not the same answer: the data is only late
    host.snapshot.set(Snapshot {
        weapon_sets: WeaponSetsSnapshot::from_native(&gear, &Default::default(), &menus, false, &Default::default(), 0),
        ..Default::default()
    });
    assert_eq!(code(&call.replace("%ARGS%", "")), "unavailable");
    in_world(false);
}

#[test]
fn weapon_sets_read_returns_native_icons_selection_and_names() {
    let host = Host::new().unwrap();
    let mut gear = crate::gear::Gear::default();
    gear.on = true;
    gear.set(2, "Bow".into(), 7, u32::MAX);
    let inv = net::dump::ItemList {
        items: vec![net::dump::NetItem {
            item: net::dump::Item { id: 7, attack_type: 7, ..Default::default() },
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut menus = crate::hudmenu::HudMenus::default();
    menus.menus[3].sel = 4;
    host.snapshot.set(Snapshot {
        weapon_sets: WeaponSetsSnapshot::from_native(&gear, &inv, &menus, true, &Default::default(), 0),
        ..Default::default()
    });
    in_world(true);
    host.lua.globals().set("expected", gear.icon(2, &inv) as u32).unwrap();
    host.execute(
        "local w, e = eqoa.weapon_sets.get(); assert(w and e == nil)
         assert(w.selected == 5, 'one-based: bare hands is the fifth')
         assert(#w.sets == 5)
         for i, set in ipairs(w.sets) do assert(set.index == i) end
         assert(w.sets[1].empty and w.sets[1].name == nil and w.sets[1].ui_icon == nil and w.sets[1].badge == nil)
         assert(not w.sets[3].empty and w.sets[3].name == 'Bow' and w.sets[3].ui_icon == expected)
         assert(not w.sets[5].empty, 'bare hands is never empty')
         assert(not pcall(function() w.sets[3].name = 'x' end), 'records are read-only')",
    )
    .unwrap();
    // nothing selected in the menu: no `selected`
    menus.menus[3].sel = -1;
    host.snapshot.set(Snapshot {
        weapon_sets: WeaponSetsSnapshot::from_native(&gear, &inv, &menus, true, &Default::default(), 0),
        ..Default::default()
    });
    host.execute("assert(eqoa.weapon_sets.get().selected == nil)").unwrap();
    in_world(false);
}

#[test]
fn review_regression_weapon_sets_uses_native_bare_hands_word() {
    let host = Host::new().unwrap();
    let mut gear = crate::gear::Gear::default();
    gear.on = true;
    let mut lines = vec!["x"; 159];
    lines[158] = "server bare hands";
    let words = vi::strtab::StringTable::parse(lines.join("\n").as_bytes()).unwrap();
    host.snapshot.set(Snapshot {
        weapon_sets: WeaponSetsSnapshot::from_native(&gear, &Default::default(), &Default::default(), true, &words, 0),
        ..Default::default()
    });
    in_world(true);
    host.execute("assert(eqoa.weapon_sets.get().sets[5].name == 'server bare hands')").unwrap();
    in_world(false);
}
