//! The host's own `eqoa` names that read nothing of the game: numbers, math, text, options, binds and key binds.
use crate::modhost::vm::host::Host;
use crate::modhost::api::{bind, error};
use crate::modhost::api::core::CORE;
use crate::modhost::api::{bind_fn, record};
use mlua::{Lua, Result, Value};
use serde_json::json;
pub(crate) fn uint(v: &Value, max: u64) -> Option<u64> {
    let n = match v {
        Value::Integer(n) => *n as f64,
        Value::Number(n) => *n,
        _ => return None,
    };
    (n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= max as f64).then_some(n as u64)
}
pub(crate) fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Integer(n) => Some(*n as f64),
        Value::Number(n) if n.is_finite() => Some(*n),
        _ => None,
    }
}
pub(crate) fn vec3(v: &Value) -> Option<[f32; 3]> {
    let t = v.as_table()?;
    Some([
        number(&t.get::<Value>("x").ok()?)? as f32,
        number(&t.get::<Value>("y").ok()?)? as f32,
        number(&t.get::<Value>("z").ok()?)? as f32,
    ])
}
pub(crate) fn install(host: &Host) -> Result<()> {
    let lua = &host.lua;
    bind(
        lua,
        "math",
        "facing",
        lua.create_function(|lua, (p, h, d, t): (Value, Value, Value, Value)| {
            let Some(((p, d), (h, t))) = vec3(&p).zip(vec3(&d)).zip(number(&h).zip(number(&t)))
            else {
                return error(
                    lua,
                    "eqoa.math.facing",
                    "invalid_argument",
                    "expected positions and finite angles",
                );
            };
            if !(0.0..=std::f64::consts::PI).contains(&t) {
                return error(
                    lua,
                    "eqoa.math.facing",
                    "out_of_range",
                    "tolerance must be in 0..pi",
                );
            }
            let dx = ee::sub(d[0], p[0]);
            let dz = ee::sub(d[2], p[2]);
            let bearing = ee::libm::atan2f(-dx, -dz) as f64;
            let difference = (bearing - h + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            lua.pack_multi((
                (dx == 0.0 && dz == 0.0) || difference.abs() <= t,
                Value::Nil,
            ))
        })?,
    )?;
    for name in ["degrees", "radians", "normalize"] {
        bind(
            lua,
            "math",
            name,
            lua.create_function(move |lua, v: Value| {
                let Some(n) = number(&v) else {
                    return error(
                        lua,
                        &format!("eqoa.math.{name}"),
                        "invalid_argument",
                        "expected finite number",
                    );
                };
                let n = match name {
                    "degrees" => n.to_degrees(),
                    "radians" => n.to_radians(),
                    _ => n.rem_euclid(std::f64::consts::TAU),
                };
                lua.pack_multi((n, Value::Nil))
            })?,
        )?;
    }
    bind(
        lua,
        "math",
        "is_bit_zero",
        lua.create_function(|lua, (v, m): (Value, Value)| {
            match (uint(&v, u32::MAX as u64), uint(&m, u32::MAX as u64)) {
                (Some(v), Some(m)) => lua.pack_multi((v & m == 0, Value::Nil)),
                _ => error(
                    lua,
                    "eqoa.math.is_bit_zero",
                    "invalid_argument",
                    "expected u32 value and mask",
                ),
            }
        })?,
    )?;
    bind(
        lua,
        "math",
        "signed_angle",
        lua.create_function(
            |lua, (a, b): (Value, Value)| match (number(&a), number(&b)) {
                (Some(a), Some(b)) => lua.pack_multi((
                    ((b - a) + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                        - std::f64::consts::PI,
                    Value::Nil,
                )),
                _ => error(
                    lua,
                    "eqoa.math.signed_angle",
                    "invalid_argument",
                    "expected finite angles",
                ),
            },
        )?,
    )?;
    bind(
        lua,
        "math",
        "bearing",
        lua.create_function(|lua, (a, b): (Value, Value)| match (vec3(&a), vec3(&b)) {
            (Some(a), Some(b)) => {
                let dx = ee::sub(b[0], a[0]);
                let dz = ee::sub(b[2], a[2]);
                lua.pack_multi((
                    if dx == 0.0 && dz == 0.0 {
                        0.0
                    } else {
                        ee::libm::atan2f(-dx, -dz).rem_euclid(std::f32::consts::TAU)
                    },
                    Value::Nil,
                ))
            }
            _ => error(
                lua,
                "eqoa.math.bearing",
                "invalid_argument",
                "expected finite Vec3 values",
            ),
        })?,
    )?;
    bind(
        lua,
        "options",
        "toggle",
        lua.create_function(|lua, spec: Value| {
            let Value::Table(t) = spec else {
                return error(
                    lua,
                    "eqoa.options.toggle",
                    "invalid_argument",
                    "spec must be a table",
                );
            };
            let t = Spec::new(lua, &t)?;
            let id: String = match t.fget("id") {
                Ok(s) => s,
                Err(_) => {
                    return error(
                        lua,
                        "eqoa.options.toggle",
                        "invalid_argument",
                        "id is required",
                    );
                }
            };
            let label: String = t.fget("label").unwrap_or_else(|_| id.clone());
            let default: bool = t.fget("default").unwrap_or(false);
            let addon = crate::modhost::api::session(lua).borrow().addon.clone();
            crate::modhost::ui::toggles::attach_diagnostics(&addon, crate::modhost::api::diagnostic_sink(lua));
            let (val, item_id) = crate::modhost::ui::toggles::register_toggle(&addon, &id, &label, default);
            let j = json!({
                "id": id,
                "label": label,
                "default": default,
                "value": val,
                "item_id": item_id,
            });
            lua.pack_multi((record(lua, "eqoa.options.Toggle", &j)?, Value::Nil))
        })?,
    )?;
    bind_fn(
        lua,
        "options",
        "get",
        |lua, (id, owner): (String, Option<String>)| -> Result<mlua::MultiValue> {
            let addon = crate::modhost::api::session(lua).borrow().addon.clone();
            let val = if let Some(owner) = owner {
                crate::modhost::ui::toggles::get_toggle(&owner, &id)
                    .map(|value| value && crate::modhost::ui::toggles::is_addon_enabled(&owner))
            } else {
                crate::modhost::ui::toggles::get_toggle(&addon, &id)
            };
            lua.pack_multi((val, Value::Nil))
        },
    )?;
    bind(
        lua,
        "options",
        "set",
        lua.create_function(|lua, (id, val): (String, bool)| {
            let addon = crate::modhost::api::session(lua).borrow().addon.clone();
            crate::modhost::ui::toggles::attach_diagnostics(&addon, crate::modhost::api::diagnostic_sink(lua));
            match crate::modhost::ui::toggles::set_toggle_persisted(&addon, &id, val) {
                Ok(()) => lua.pack_multi((true, Value::Nil)),
                Err(message) => error(lua, "eqoa.options.set", "io_error", &message),
            }
        })?,
    )?;
    bind(
        lua,
        "binds",
        "register",
        lua.create_function(
            |lua, (id, default_key, description): (String, String, String)| {
                let addon = crate::modhost::api::session(lua).borrow().addon.clone();
                let ok =
                    crate::modhost::controls::register(&addon, &id, &default_key, &description);
                lua.pack_multi((ok, Value::Nil))
            },
        )?,
    )?;
    bind(
        lua,
        "binds",
        "get",
        lua.create_function(|lua, id: String| {
            let addon = crate::modhost::api::session(lua).borrow().addon.clone();
            let key = crate::modhost::controls::get_key(&addon, &id);
            lua.pack_multi((key, Value::Nil))
        })?,
    )?;
    bind(
        lua,
        "input",
        "bind",
        lua.create_function(|lua, (spec, callback): (Value, Option<Value>)| {
            let Value::Table(t) = spec else {
                return error(
                    lua,
                    "eqoa.input.bind",
                    "invalid_argument",
                    "spec must be a table",
                );
            };
            let id: String = match t.get("id") {
                Ok(s) => s,
                Err(_) => {
                    return error(lua, "eqoa.input.bind", "invalid_argument", "id is required");
                }
            };
            let default_key: String = t.get("default_key").unwrap_or_else(|_| "b".into());
            let label: String = t.get("label").unwrap_or_else(|_| id.clone());
            let cb_fn = match callback.or_else(|| t.get::<Option<Value>>("callback").ok().flatten())
            {
                Some(Value::Function(f)) => Some(f),
                Some(Value::Nil) | None => None,
                Some(_) => {
                    return error(
                        lua,
                        "eqoa.input.bind",
                        "invalid_argument",
                        "callback must be a function",
                    );
                }
            };
            let addon = crate::modhost::api::session(lua).borrow().addon.clone();
            let ok = crate::modhost::controls::register(&addon, &id, &default_key, &label);
            // A second bind of the same id replaces the first: one callback per press (round 7H).
            let binds: mlua::Table = match lua.named_registry_value::<Value>("eqoa_input_binds")? {
                Value::Table(t) => t,
                _ => {
                    let t = lua.create_table()?;
                    lua.set_named_registry_value("eqoa_input_binds", t.clone())?;
                    t
                }
            };
            let events_tbl: mlua::Table = lua.globals().get::<mlua::Table>("eqoa")?.get("events")?;
            let previous: Value = binds.raw_get(id.as_str())?;
            if !previous.is_nil() {
                let off_fn: mlua::Function = events_tbl.get("off")?;
                let _ = off_fn.call::<mlua::MultiValue>(previous)?;
                binds.raw_set(id.as_str(), Value::Nil)?;
            }
            if let Some(cb) = cb_fn {
                let id_for_cb = id.clone();
                let addon_for_cb = addon.clone();
                let vm_for_cb = crate::modhost::api::events::bus(lua).borrow().vm;
                let wrapper = lua.create_function(move |_, ev: Value| {
                    if let Value::Table(et) = &ev {
                        let data: mlua::Table = et.get("data")?;
                        let down = data.get::<Option<bool>>("down")?.unwrap_or(false);
                        let rep = data.get::<Option<bool>>("repeat")?.unwrap_or(false);
                        let synthetic = data.get::<Option<bool>>("synthetic")?.unwrap_or(false);
                        // The press as the game names it: the modifiers held written
                        // before the key (`combo`); a bare event is just its key.
                        let key = match data.get::<Option<String>>("combo")? {
                            Some(combo) => combo,
                            None => data.get::<Option<String>>("key")?.unwrap_or_default(),
                        };
                        if down
                            && !rep
                            && !synthetic
                            && crate::modhost::ui::input::mod_binding_allowed(vm_for_cb)
                        {
                            let bound =
                                crate::modhost::controls::get_key(&addon_for_cb, &id_for_cb);
                            // One press does one thing: a key the game, a macro or
                            // a winning mod has is not this binding's (round 7).
                            if bound.is_some_and(|bound| {
                                !bound.is_empty() && key.eq_ignore_ascii_case(&bound)
                            }) && crate::modhost::controls::fires(&addon_for_cb, &id_for_cb, &key)
                            {
                                crate::modhost::ui::gesture::arm_mod_key(vm_for_cb);
                                cb.call::<()>(ev)?;
                            }
                        }
                    }
                    Ok(())
                })?;
                let on_fn: mlua::Function = events_tbl.get("on")?;
                let subscription = on_fn.call::<mlua::MultiValue>(("input.key", wrapper))?;
                if let Some(sub) = subscription.into_iter().next() {
                    binds.raw_set(id.as_str(), sub)?;
                }
            }
            lua.pack_multi((ok, Value::Nil))
        })?,
    )?;
    bind(
        lua,
        "text",
        "localized",
        lua.create_function(|lua, id: Value| {
            let Some(id) = number(&id)
                .filter(|n| n.fract() == 0.0 && *n >= i32::MIN as f64 && *n <= i32::MAX as f64)
            else {
                return error(
                    lua,
                    "eqoa.text.localized",
                    "invalid_argument",
                    "word id must be an int",
                );
            };
            let value = CORE.with(|c| {
                let c = c.borrow();
                c.words.as_ref().map(|w| {
                    let value = w.get(id as i32, 0);
                    (value != "(null)").then(|| value.to_string())
                })
            });
            match value {
                Some(value) => lua.pack_multi((value, Value::Nil)),
                None => error(
                    lua,
                    "eqoa.text.localized",
                    "unavailable",
                    "localized words have not loaded",
                ),
            }
        })?,
    )?;
    bind(
        lua,
        "input",
        "get",
        lua.create_function(|lua, ()| crate::modhost::ui::input::native_get(lua))?,
    )?;
    crate::modhost::ui::input::native::install(host)?;
    Ok(())
}

/// Spec-table fields the HUD and option calls read.
pub(crate) const SPEC_KEYS: [&str; 23] = [
    "col",
    "row",
    "x",
    "y",
    "text",
    "color",
    "scale",
    "align",
    "outline",
    "shadow",
    "anchor",
    "vertical",
    "clip_width",
    "target_fade",
    "art",
    "fill",
    "lit",
    "w",
    "h",
    "ui_id",
    "id",
    "label",
    "default",
];

/// One pass over a spec table instead of a protected lookup per field: drawing
/// calls read ~13 optional fields, and absent-field lookups dominated their cost.
/// A table with a metatable keeps full `get` semantics (defaults via __index).
pub(crate) struct Spec {
    lua: Lua,
    slots: [Value; SPEC_KEYS.len()],
}

impl Spec {
    pub(crate) fn new(lua: &Lua, t: &mlua::Table) -> Result<Self> {
        let mut slots: [Value; SPEC_KEYS.len()] = std::array::from_fn(|_| Value::Nil);
        if t.metatable().is_some() {
            for (slot, key) in slots.iter_mut().zip(SPEC_KEYS) {
                *slot = t.get(key)?;
            }
        } else {
            t.for_each(|key: Value, value: Value| {
                if let Value::String(key) = key {
                    let bytes = key.as_bytes();
                    if let Some(i) = SPEC_KEYS.iter().position(|k| k.as_bytes() == &*bytes) {
                        slots[i] = value;
                    }
                }
                Ok(())
            })?;
        }
        Ok(Self {
            lua: lua.clone(),
            slots,
        })
    }

    pub(crate) fn fget<V: mlua::FromLua>(&self, key: &str) -> Result<V> {
        let i = SPEC_KEYS
            .iter()
            .position(|k| *k == key)
            .expect("spec key is listed in SPEC_KEYS");
        V::from_lua(self.slots[i].clone(), &self.lua)
    }
}
