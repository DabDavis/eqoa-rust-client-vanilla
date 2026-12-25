//! The game's weapon sets for a mod: `eqoa.weapon_sets.get()` (spec section 4, "Weapon sets"). It reads native menu 3 of
//! the HUD (the five slots of `gear`: four saved sets and bare hands), not an inferred equipped/active weapon set.
//! Switching is the broker's `eqoa.actions.use_weapon_set` (section 8), which sends what the game's own switch sends.
use crate::modhost::api::{bind, describe, error, record};
use crate::modhost::vm::host::Host;
use mlua::{MultiValue, Result, Value};
use serde_json::json;


#[derive(Clone, Copy)]
pub struct Slot {
    pub populated: bool,
    pub icon: i32,
    pub badge: i32,
    pub name: [u8; 64],
    pub name_len: u8,
}
impl Default for Slot {
    fn default() -> Self {
        Self {
            populated: false,
            icon: -1,
            badge: -1,
            name: [0; 64],
            name_len: 0,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct WeaponSetsSnapshot {
    /// The sets can be read now.
    pub available: bool,
    /// The server has no weapon sets (`gear.on` is off): nothing to read, and a switch is `unsupported`.
    pub unsupported: bool,
    pub selected: i32,
    pub slots: [Slot; crate::gear::ENTRIES],
}

impl WeaponSetsSnapshot {
    pub fn from_native(
        gear: &crate::gear::Gear,
        inv: &net::dump::ItemList,
        menus: &crate::hudmenu::HudMenus,
        ready: bool,
        words: &vi::strtab::StringTable,
        language: i32,
    ) -> Self {
        if !ready {
            return Self::default();
        }
        if !gear.on {
            return Self { unsupported: true, ..Self::default() };
        }
        Self {
            available: true,
            unsupported: false,
            selected: menus.menus[3].sel,
            slots: std::array::from_fn(|i| {
                let populated = i == crate::gear::BARE_HANDS as usize || !gear.empty(i as i64);
                let text = gear.name(i as i64, words, language);
                let mut name = [0; 64];
                let mut len = text.len().min(name.len());
                while !text.is_char_boundary(len) {
                    len -= 1;
                }
                name[..len].copy_from_slice(&text.as_bytes()[..len]);
                Slot {
                    populated,
                    icon: gear.icon(i as i64, inv),
                    badge: gear.badge(i as i64, inv),
                    name,
                    name_len: len as u8,
                }
            }),
        }
    }
}

/// `{index, name, ui_icon, badge, empty}` for each of the five slots. An id is the game's icon id as `Ability.icon_foreground`
/// gives one (`-1` is absent); a slot with nothing in it has no name, icon or badge.
fn record_of(s: &WeaponSetsSnapshot) -> serde_json::Value {
    let id = |v: i32| (v != -1).then_some(v as u32);
    let sets: Vec<_> = s
        .slots
        .iter()
        .enumerate()
        .map(|(i, slot)| {
            json!({
                "index": i + 1,
                "name": slot.populated.then(|| String::from_utf8_lossy(&slot.name[..slot.name_len as usize]).into_owned()),
                "ui_icon": if slot.populated { id(slot.icon) } else { None },
                "badge": if slot.populated { id(slot.badge) } else { None },
                "empty": !slot.populated,
            })
        })
        .collect();
    json!({"selected": (s.selected >= 0).then(|| s.selected + 1), "sets": sets})
}

pub(crate) fn nested_type(path: &str, key: &str) -> Option<&'static str> {
    match (path, key) {
        ("eqoa.weapon_sets.WeaponSets", "sets") => Some("eqoa.weapon_sets.WeaponSet"),
        _ => None,
    }
}

pub fn install(host: &Host) -> Result<()> {
    let lua = &host.lua;
    for (path, fields) in [
        ("eqoa.weapon_sets.WeaponSets", "selected sets"),
        ("eqoa.weapon_sets.WeaponSet", "index name ui_icon badge empty"),
    ] {
        describe(lua, path);
        for field in fields.split_whitespace() {
            describe(lua, &format!("{path}.{field}"));
        }
    }
    let state = host.snapshot.clone();
    bind(
        lua,
        "weapon_sets",
        "get",
        lua.create_function(move |lua, args: MultiValue| {
            const GET: &str = "eqoa.weapon_sets.get";
            if !args.is_empty() {
                return error(lua, GET, "invalid_argument", "this function takes no arguments");
            }
            if !crate::modhost::api::core::CORE.with(|c| c.borrow().view.in_world) {
                return error(lua, GET, "not_in_world", "enter a loaded world first");
            }
            let s = state.get().weapon_sets;
            if s.unsupported {
                return error(lua, GET, "unsupported", "this server has no weapon sets");
            }
            if !s.available {
                return error(lua, GET, "unavailable", "the weapon sets are not ready yet");
            }
            lua.pack_multi((record(lua, "eqoa.weapon_sets.WeaponSets", &record_of(&s))?, Value::Nil))
        })?,
    )
}
