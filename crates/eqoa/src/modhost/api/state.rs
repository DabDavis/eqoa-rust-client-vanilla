use crate::modhost::vm::host::Host;
use crate::modhost::api::{bind, bind_fn, error, record};
#[cfg(test)]
use crate::modhost::api::base::number;
use crate::modhost::api::base::{Spec, uint, vec3};
use crate::modhost::api::core::{CORE, View};
use mlua::{AnyUserData, Lua, MetaMethod, Result, Table, UserData, UserDataMethods, Value};
use serde_json::{Value as Json, json};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ref {
    pub kind: String,
    pub key: String,
    pub generation: u64,
    pub incarnation: u64,
}
impl UserData for Ref {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Eq, |_, this, other: AnyUserData| {
            Ok(other.borrow::<Ref>().is_ok_and(|o| *this == *o))
        });
    }
}
pub(crate) fn make_ref(lua: &Lua, v: &Json) -> Result<Value> {
    Ok(Value::UserData(lua.create_userdata(Ref {
        kind: v["$ref"].as_str().unwrap_or("").into(),
        key: v["key"].as_str().unwrap_or("").into(),
        generation: v["generation"].as_u64().unwrap_or(0),
        incarnation: v["incarnation"].as_u64().unwrap_or(0),
    })?))
}
fn resolve(value: &Value, view: &View, generation: u64, kind: &str) -> Option<Json> {
    let ud = value.as_userdata()?;
    let r = ud.borrow::<Ref>().ok()?;
    if r.kind != kind || r.generation != generation {
        return None;
    }
    let list = if kind == "entity" {
        &view.entities
    } else {
        &view.abilities
    };
    list.iter()
        .find(|a| {
            a["ref"]["key"].as_str() == Some(r.key.as_str())
                && a["ref"]["incarnation"].as_u64() == Some(r.incarnation)
        })
        .cloned()
}
fn read(
    lua: &Lua,
    symbol: &str,
    path: &str,
    f: impl FnOnce(&View) -> Json,
) -> Result<mlua::MultiValue> {
    let cloned = crate::modhost::perf::section("read.clone");
    let value = CORE.with(|c| {
        let c = c.borrow();
        c.view.in_world.then(|| f(&c.view))
    });
    drop(cloned);
    match value {
        Some(v) => lua.pack_multi((
            crate::modhost::api::record_cached(lua, symbol, path, &v)?,
            Value::Nil,
        )),
        None => error(lua, symbol, "not_in_world", "enter a loaded world first"),
    }
}
pub(crate) fn install(host: &Host) -> Result<()> {
    let lua = &host.lua;
    bind(
        lua,
        "map",
        "markers",
        lua.create_function(|lua, value: Value| {
            let world = match value {
                Value::Integer(v) if (0..=255).contains(&v) => v as i32,
                Value::Number(v)
                    if v.is_finite() && v.fract() == 0.0 && (0.0..=255.0).contains(&v) =>
                {
                    v as i32
                }
                _ => {
                    return error(
                        lua,
                        "eqoa.map.markers",
                        "invalid_argument",
                        "world_id must be an integer in 0..255",
                    );
                }
            };
            read(lua, "eqoa.map.markers", "eqoa.map.Marker", |v| {
                let mut marks = (*crate::map::extension::static_markers(world)).clone();
                marks.extend(
                    v.map_markers
                        .iter()
                        .filter(|m| m["world_id"].as_i64() == Some(world as i64))
                        .map(|m| {
                            let mut m = m.clone();
                            m.as_object_mut().unwrap().remove("world_id");
                            m
                        }),
                );
                Json::Array(marks)
            })
        })?,
    )?;

    bind(
        lua,
        "map",
        "open",
        lua.create_function(|lua, ()| {
            if !CORE.with(|c| c.borrow().view.in_world) {
                return error(
                    lua,
                    "eqoa.map.open",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            if !crate::settings::map() {
                return error(lua, "eqoa.map.open", "unavailable", "Map is turned off");
            }
            if !crate::modhost::api::actions::queue_open_map() {
                return error(lua, "eqoa.map.open", "busy", "the action queue is full");
            }
            lua.pack_multi((true, Value::Nil))
        })?,
    )?;

    bind(
        lua,
        "map",
        "get",
        lua.create_function(|lua, ()| {
            read(lua, "eqoa.map.get", "eqoa.map.MapState", |v| {
                let mut map = v.map.clone();
                if map.is_object() {
                    map["search_anchor"] = json!(
                        crate::modhost::build_slots::search_anchor()
                            .map(|a| json!({"x":a[0],"y":a[1],"width":a[2],"height":a[3]}))
                    );
                }
                map
            })
        })?,
    )?;

    bind(lua,"client","get",lua.create_function(|lua,()| CORE.with(|c| {let c=c.borrow();record(lua,"eqoa.client.Client",&json!({"in_world":c.view.in_world,"phase":c.view.phase,"generation":c.generation,"tick":c.tick,"frame":c.frame,"time":crate::modhost::api::core::time_unborrowed(&c),"world_id":c.view.world_id}))}))?)?;
    for (module, name, path) in [
        ("player", "get", "eqoa.player.Player"),
        ("entities", "list", "eqoa.entities.Entity"),
        ("target", "get", "eqoa.entities.Entity"),
        ("group", "get", "eqoa.group.Group"),
        ("abilities", "list", "eqoa.abilities.Ability"),
        ("hotbar", "list", "eqoa.hotbar.Hotbar"),
    ] {
        let symbol = format!("eqoa.{module}.{name}");
        bind(
            lua,
            module,
            name,
            lua.create_function(move |lua, ()| {
                read(lua, &symbol, path, |v| match module {
                    "player" => v.player.clone(),
                    "entities" => json!(v.entities),
                    "group" => v.group.clone(),
                    "abilities" => json!(v.abilities),
                    "hotbar" => json!(v.hotbar),
                    _ => v
                        .entities
                        .iter()
                        .find(|e| e["id"] == v.player["target_id"])
                        .cloned()
                        .unwrap_or(Json::Null),
                })
            })?,
        )?;
    }
    for (module, kind) in [
        ("entities", "entity"),
        ("abilities", "ability"),
        ("cooldowns", "ability"),
    ] {
        let symbol = format!("eqoa.{module}.get");
        bind(lua,module,"get",lua.create_function(move |lua,r:Value| {
            let (world,value)=CORE.with(|c| {let c=c.borrow();(c.view.in_world,resolve(&r,&c.view,c.generation,kind))});
            if !world {return error(lua,&symbol,"not_in_world","enter a loaded world first");}
            let Some(value)=value else {return error(lua,&symbol,"stale_handle","record no longer exists in this world");};
            if module=="cooldowns" {let lockout=value["lockout"].as_f64().unwrap_or(0.0);return lua.pack_multi((record(lua,"eqoa.cooldowns.Cooldown",&json!({"active":lockout>0.0,"lockout":lockout,"started_at":CORE.with(|c|c.borrow().cooldown_edges.get(value["id"].as_str().unwrap_or_default()).map(|e|e.0)),"estimated_remaining":CORE.with(|c|{let c=c.borrow();c.cooldown_edges.get(value["id"].as_str().unwrap_or_default()).map(|e|(e.2-(crate::modhost::api::core::time_unborrowed(&c)-e.1)).max(0.0))})}))?,Value::Nil));}
            lua.pack_multi((record(lua,if kind=="entity" {"eqoa.entities.Entity"}else{"eqoa.abilities.Ability"},&value)?,Value::Nil))
        })?)?;
    }
    bind(
        lua,
        "entities",
        "find",
        lua.create_function(|lua, id: Value| {
            let Some(id) = uint(&id, u32::MAX as u64) else {
                return error(
                    lua,
                    "eqoa.entities.find",
                    "invalid_argument",
                    "id must be a u32 integer",
                );
            };
            read(lua, "eqoa.entities.find", "eqoa.entities.Entity", |v| {
                v.entities
                    .iter()
                    .find(|e| e["id"].as_u64() == Some(id))
                    .cloned()
                    .unwrap_or(Json::Null)
            })
        })?,
    )?;
    // Pick directly from this frame's compact dots: no per-creature Lua allocation or call.
    bind_fn(lua, "entities", "pick_dot", |lua, q: Table| {
        let x: f32 = q.get("x")?;
        let y: f32 = q.get("y")?;
        let sx: f32 = q.get("scale_x")?;
        let sy: f32 = q.get("scale_y")?;
        let cx: f32 = q.get("center_x")?;
        let cy: f32 = q.get("center_y")?;
        let radius: f32 = q.get("radius")?;
        let reach: f32 = q.get("reach")?;
        if ![x, y, sx, sy, cx, cy, radius, reach]
            .iter()
            .all(|v| v.is_finite())
            || sx <= 0.0
            || sy <= 0.0
            || radius < 0.0
            || reach < 0.0
        {
            return error(
                lua,
                "eqoa.entities.pick_dot",
                "invalid_argument",
                "finite coordinates and positive scales required",
            );
        }
        let exclude: Vec<u32> = q
            .get::<Option<Table>>("exclude")?
            .map(|t| t.sequence_values().collect::<Result<Vec<u32>>>())
            .transpose()?
            .unwrap_or_default();
        CORE.with(|c| {
            let c = c.borrow();
            if !c.view.in_world {
                return error(
                    lua,
                    "eqoa.entities.pick_dot",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let Some(p) = c.view.minimap else {
                return error(
                    lua,
                    "eqoa.entities.pick_dot",
                    "unavailable",
                    "the game's minimap has not been prepared",
                );
            };
            let mut best: Option<(u32, f32, f32, f32, f32, f32)> = None;
            for &(id, wx, wz) in &c.view.dots {
                if exclude.contains(&id) {
                    continue;
                }
                let (px, py, _) = p.project(112.0, wx, wz);
                let (px, py) = (px * sx, py * sy);
                let dist = (px - x) * (px - x) + (py - y) * (py - y);
                if dist <= reach * reach
                    && (px - cx) * (px - cx) + (py - cy) * (py - cy) <= radius * radius
                    && best.is_none_or(|b| dist < b.5 || (dist == b.5 && id < b.0))
                {
                    best = Some((id, px, py, wx, wz, dist));
                }
            }
            let value = if let Some((id, px, py, wx, wz, _)) = best {
                let t = lua.create_table()?;
                t.set("id", id)?;
                t.set("x", px)?;
                t.set("y", py)?;
                t.set("world_x", wx)?;
                t.set("world_z", wz)?;
                Value::Table(t)
            } else {
                Value::Nil
            };
            lua.pack_multi((value, Value::Nil))
        })
    })?;
    // `eqoa.entities.dots()`: what the native minimap draws, as bare values. A caller that
    // hit-tests or maps the dots every frame cannot afford a guarded record per creature per
    // frame, so this returns plain columns built from the frame's own list.
    bind_fn(lua, "entities", "dots", |lua, ()| {
        let dots = CORE.with(|c| {
            let c = c.borrow();
            c.view
                .in_world
                .then(|| c.view.dots.clone())
        });
        let Some(dots) = dots else {
            return error(
                lua,
                "eqoa.entities.dots",
                "not_in_world",
                "enter a loaded world first",
            );
        };
        let list = lua.create_table_with_capacity(0, 3)?;
        // columns rather than a table per dot: a per-frame scan allocates three tables, not one
        // per creature
        let ids = lua.create_table_with_capacity(dots.len(), 0)?;
        let xs = lua.create_table_with_capacity(dots.len(), 0)?;
        let zs = lua.create_table_with_capacity(dots.len(), 0)?;
        for (i, (id, x, z)) in dots.into_iter().enumerate() {
            ids.raw_set(i + 1, id)?;
            xs.raw_set(i + 1, x)?;
            zs.raw_set(i + 1, z)?;
        }
        list.raw_set("ids", ids)?;
        list.raw_set("xs", xs)?;
        list.raw_set("zs", zs)?;
        lua.pack_multi((Value::Table(list), Value::Nil))
    })?;
    bind(
        lua,
        "entities",
        "named",
        lua.create_function(|lua, (name, exact): (Value, Value)| {
            let Some(name) = name
                .as_string()
                .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
            else {
                return error(
                    lua,
                    "eqoa.entities.named",
                    "invalid_argument",
                    "name must be a string",
                );
            };
            let exact = match exact {
                Value::Nil => true,
                Value::Boolean(exact) => exact,
                _ => {
                    return error(
                        lua,
                        "eqoa.entities.named",
                        "invalid_argument",
                        "exact must be a boolean",
                    );
                }
            };
            let name = name.to_lowercase();
            read(lua, "eqoa.entities.named", "eqoa.entities.Entity", |v| {
                json!(
                    v.entities
                        .iter()
                        .filter(|e| e["name"].as_str().is_some_and(|candidate| {
                            let candidate = candidate.to_lowercase();
                            if exact {
                                candidate == name
                            } else {
                                candidate.contains(&name)
                            }
                        }))
                        .collect::<Vec<_>>()
                )
            })
        })?,
    )?;
    bind(
        lua,
        "abilities",
        "find",
        lua.create_function(|lua, id: Value| {
            let id = id
                .as_string()
                .and_then(|s| s.to_str().ok().map(|s| s.to_string()));
            let Some(id) = id.filter(|s| s.parse::<i64>().is_ok_and(|id| id.to_string() == *s))
            else {
                return error(
                    lua,
                    "eqoa.abilities.find",
                    "invalid_argument",
                    "id must be a canonical decimal i64 string",
                );
            };
            read(lua, "eqoa.abilities.find", "eqoa.abilities.Ability", |v| {
                v.abilities
                    .iter()
                    .find(|a| a["id"].as_str() == Some(&id))
                    .cloned()
                    .unwrap_or(Json::Null)
            })
        })?,
    )?;
    bind(
        lua,
        "effects",
        "list",
        lua.create_function(|lua, ()| {
            let (world, effects) = CORE.with(|c| {
                let c = c.borrow();
                (c.view.in_world, c.view.effects.clone())
            });
            if !world {
                return error(
                    lua,
                    "eqoa.effects.list",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            match effects {
                Some(e) => {
                    lua.pack_multi((record(lua, "eqoa.effects.Effect", &json!(e))?, Value::Nil))
                }
                None => error(
                    lua,
                    "eqoa.effects.list",
                    "unavailable",
                    "waiting for effect state channel 0x43",
                ),
            }
        })?,
    )?;
    bind(
        lua,
        "chat",
        "channel",
        lua.create_function(|lua, ()| {
            read(lua, "eqoa.chat.channel", "", |v| json!(v.channel))
        })?,
    )?;
    bind(
        lua,
        "chat",
        "channel_name",
        lua.create_function(|_, channel: String| {
            Ok(match channel.as_str() {
                "say" => "Say",
                "group" => "Party",
                "guild" => "Guild",
                "shout" => "Shout",
                "tell" => "Tell",
                "system" => "System",
                _ => "Unknown Message Type",
            })
        })?,
    )?;
    bind(
        lua,
        "chat",
        "history",
        lua.create_function(|lua, (limit, before): (Option<Value>, Option<Value>)| {
            let Some(limit) = limit.as_ref().map_or(Some(100), |v| uint(v, 1000)) else {
                return error(
                    lua,
                    "eqoa.chat.history",
                    "invalid_argument",
                    "limit must be an integer in 0..1000",
                );
            };
            let before = match before {
                Some(v) => match uint(&v, 9_007_199_254_740_991) {
                    Some(n) => n,
                    None => {
                        return error(
                            lua,
                            "eqoa.chat.history",
                            "invalid_argument",
                            "before_seq must be a nonnegative integer",
                        );
                    }
                },
                None => u64::MAX,
            };
            let (world, messages) = CORE.with(|c| {
                let c = c.borrow();
                let mut records = c
                    .chat
                    .iter()
                    .rev()
                    .filter(|r| r["seq"].as_u64().is_some_and(|n| n < before))
                    .take(limit as usize)
                    .cloned()
                    .collect::<Vec<_>>();
                records.reverse();
                (c.view.in_world, records)
            });
            if !world {
                return error(
                    lua,
                    "eqoa.chat.history",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            lua.pack_multi((
                record(lua, "eqoa.chat.ChatMessage", &json!(messages))?,
                Value::Nil,
            ))
        })?,
    )?;
    bind(
        lua,
        "player",
        "experience_for_level",
        lua.create_function(|lua, level: Value| {
            let Some(level) = uint(&level, u32::MAX as u64) else {
                return error(
                    lua,
                    "eqoa.player.experience_for_level",
                    "invalid_argument",
                    "level must be an unsigned integer",
                );
            };
            lua.pack_multi(if (1..=59).contains(&level) {
                Some(crate::hud::exp_for_level(level as i32))
            } else {
                None
            })
        })?,
    )?;
    install_math(lua)?;
    crate::modhost::api::base::install(host)?;
    Ok(())
}
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [
        ee::sub(b[0], a[0]),
        ee::sub(b[1], a[1]),
        ee::sub(b[2], a[2]),
    ];
    ee::sqrt(ee::add(
        ee::add(ee::mul(d[0], d[0]), ee::mul(d[1], d[1])),
        ee::mul(d[2], d[2]),
    ))
}
// Release the session borrow before the caller may emit a diagnostic.
fn queue_hud_command(
    lua: &Lua,
    cmd: crate::modhost::ui::hud_layer::HudCommand,
) -> std::result::Result<(), &'static str> {
    let session = crate::modhost::api::session(lua);
    let session = session.borrow();
    let addon = if session.addon.is_empty() {
        "default"
    } else {
        session.addon.as_str()
    };
    crate::modhost::ui::hud_layer::queue_command(addon, cmd)
}

fn install_math(lua: &Lua) -> Result<()> {
    bind(
        lua,
        "entities",
        "distance",
        lua.create_function(|lua, (a, b): (Value, Value)| match (vec3(&a), vec3(&b)) {
            (Some(a), Some(b)) => lua.pack_multi((distance(a, b), Value::Nil)),
            _ => error(
                lua,
                "eqoa.entities.distance",
                "invalid_argument",
                "expected finite Vec3 values",
            ),
        })?,
    )?;
    bind(lua,"abilities","in_range",lua.create_function(|lua,(r,a,b):(Value,Value,Value)| {
        let Some((a,b))=vec3(&a).zip(vec3(&b)) else {return error(lua,"eqoa.abilities.in_range","invalid_argument","expected finite Vec3 values");};
        let ability=CORE.with(|c| {let c=c.borrow();resolve(&r,&c.view,c.generation,"ability")});
        let Some(ability)=ability else {return error(lua,"eqoa.abilities.in_range","stale_handle","ability is no longer present");};
        let d=distance(a,b);let range=ability["range"].as_f64().unwrap_or(0.0) as f32;
        lua.pack_multi((record(lua,"eqoa.abilities.RangeResult",&json!({"in_range":range==0.0 || ability["scope"]==0 || ee::le(d,range),"distance":d}))?,Value::Nil))
    })?)?;
    bind(
        lua,
        "player",
        "stats",
        lua.create_function(|lua, ()| {
            read(lua, "eqoa.player.stats", "eqoa.player.Stats", |v| {
                v.player_stats.clone().unwrap_or(Json::Null)
            })
        })?,
    )?;
    bind(
        lua,
        "hud",
        "frame",
        lua.create_function(|lua, arg: Option<Value>| {
            let (w, h) = match arg {
                Some(Value::Table(t)) => {
                    let w = t.get::<Option<u32>>("width")?.unwrap_or(640);
                    let h = t.get::<Option<u32>>("height")?.unwrap_or(448);
                    (w, h)
                }
                _ => crate::modhost::ui::hud_layout::get_window_size(),
            };
            let j = crate::modhost::ui::hud_layout::hud_frame_json((w, h));
            lua.pack_multi((
                crate::modhost::api::record_cached(lua, "eqoa.hud.frame", "eqoa.hud.Frame", &j)?,
                Value::Nil,
            ))
        })?,
    )?;
    bind(
        lua,
        "hud",
        "layout",
        lua.create_function(|lua, arg: Option<Value>| {
            let (w, h) = match arg {
                Some(Value::Table(t)) => {
                    let w = t.get::<Option<u32>>("width")?.unwrap_or(640);
                    let h = t.get::<Option<u32>>("height")?.unwrap_or(448);
                    (w, h)
                }
                _ => crate::modhost::ui::hud_layout::get_window_size(),
            };
            let j = crate::modhost::ui::hud_layout::hud_layout_json((w, h));
            lua.pack_multi((
                crate::modhost::api::record_cached(lua, "eqoa.hud.layout", "eqoa.hud.Layout", &j)?,
                Value::Nil,
            ))
        })?,
    )?;
    bind_fn(
        lua,
        "hud",
        "visible",
        |lua, element: Option<String>| -> Result<mlua::MultiValue> {
            let in_world = CORE.with(|c| c.borrow().view.in_world);
            if !in_world {
                return lua.pack_multi((false, Value::Nil));
            }
            let vis = match element {
                Some(name) => crate::modhost::ui::hud_layout::hud_element_visible(&name),
                None => crate::modhost::ui::hud_layout::hud_element_visible("hud"),
            };
            lua.pack_multi((vis, Value::Nil))
        },
    )?;
    let parse_anchor_vert = |t: &Spec| -> Result<(render::ui::Anchor, render::ui::Vertical)> {
        let anchor_s: Option<mlua::LuaString> = t.fget("anchor")?;
        let anchor = match anchor_s.as_ref().map(|s| s.as_bytes()).as_deref() {
            Some(b"right") => render::ui::Anchor::Right,
            Some(b"center") => render::ui::Anchor::Middle,
            _ => render::ui::Anchor::Left,
        };
        let vert_s: Option<mlua::LuaString> = t.fget("vertical")?;
        let vertical = match vert_s.as_ref().map(|s| s.as_bytes()).as_deref() {
            Some(b"bottom") => render::ui::Vertical::Bottom,
            Some(b"center") => render::ui::Vertical::Middle,
            _ => render::ui::Vertical::Top,
        };
        Ok((anchor, vertical))
    };
    bind_fn(
        lua,
        "hud",
        "text",
        move |lua, spec: Value| -> Result<mlua::MultiValue> {
            let in_world = CORE.with(|c| c.borrow().view.in_world);
            if !in_world {
                return error(
                    lua,
                    "eqoa.hud.text",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let Value::Table(t) = spec else {
                return error(
                    lua,
                    "eqoa.hud.text",
                    "invalid_argument",
                    "spec must be a table",
                );
            };
            let t = Spec::new(lua, &t)?;
            let col: Option<usize> = t.fget("col")?;
            let row: Option<usize> = t.fget("row")?;
            let has_cell = col
                .zip(row)
                .is_some_and(|(c, r)| (1..=2).contains(&c) && (1..=8).contains(&r));
            let x: f32 = match t.fget::<Option<f32>>("x")? {
                Some(v) => v,
                None if has_cell => 0.0,
                None => return error(lua, "eqoa.hud.text", "invalid_argument", "x required"),
            };
            let y: f32 = match t.fget::<Option<f32>>("y")? {
                Some(v) => v,
                None if has_cell => 0.0,
                None => return error(lua, "eqoa.hud.text", "invalid_argument", "y required"),
            };
            let text: mlua::LuaString = match t.fget::<mlua::LuaString>("text") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.text", "invalid_argument", "text required");
                }
            };
            let color = match t.fget::<Option<mlua::Table>>("color")? {
                Some(c) if c.raw_len() >= 4 => {
                    [c.raw_get(1)?, c.raw_get(2)?, c.raw_get(3)?, c.raw_get(4)?]
                }
                Some(c) if c.raw_len() == 3 => [c.raw_get(1)?, c.raw_get(2)?, c.raw_get(3)?, 1.0],
                _ => [1.0, 1.0, 1.0, 1.0],
            };
            let scale: f32 = t.fget::<Option<f32>>("scale")?.unwrap_or(1.0);
            let align_str: Option<mlua::LuaString> = t.fget("align")?;
            let align = match align_str.as_ref().map(|s| s.as_bytes()).as_deref() {
                Some(b"center") => crate::modhost::ui::hud_layer::TextAlign::Center,
                Some(b"right") => crate::modhost::ui::hud_layer::TextAlign::Right,
                _ => crate::modhost::ui::hud_layer::TextAlign::Left,
            };
            let outline: bool = t.fget::<Option<bool>>("outline")?.unwrap_or(false);
            let shadow: bool = t.fget::<Option<bool>>("shadow")?.unwrap_or(false);
            let (anchor, vertical) = parse_anchor_vert(&t)?;
            let clip_width: Option<i32> = t.fget("clip_width")?;
            let stat_cell = col
                .zip(row)
                .filter(|&(c, r)| (1..=2).contains(&c) && (1..=8).contains(&r))
                .map(|(c, r)| (c - 1, r - 1, align == crate::modhost::ui::hud_layer::TextAlign::Right));

            let cmd = crate::modhost::ui::hud_layer::HudCommand::Text {
                x,
                y,
                text: crate::modhost::ui::hud_layer::text_buffer(&text.to_str()?),
                target_fade: t.fget::<Option<bool>>("target_fade")?.unwrap_or(false),
                color,
                scale,
                align,
                outline,
                shadow,
                anchor,
                vertical,
                clip_width,
                stat_cell,
            };
            if let Err(e) = queue_hud_command(lua, cmd) {
                return error(lua, "eqoa.hud.text", "limit_exceeded", e);
            }
            lua.pack_multi((true, Value::Nil))
        },
    )?;
    bind_fn(
        lua,
        "hud",
        "gauge",
        move |lua, spec: Value| -> Result<mlua::MultiValue> {
            let in_world = CORE.with(|c| c.borrow().view.in_world);
            if !in_world {
                return error(
                    lua,
                    "eqoa.hud.gauge",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let Value::Table(t) = spec else {
                return error(
                    lua,
                    "eqoa.hud.gauge",
                    "invalid_argument",
                    "spec must be a table",
                );
            };
            let t = Spec::new(lua, &t)?;
            let x: i32 = match t.fget::<i32>("x") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.gauge", "invalid_argument", "x required");
                }
            };
            let y: i32 = match t.fget::<i32>("y") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.gauge", "invalid_argument", "y required");
                }
            };
            let art: i32 = match t.fget::<i32>("art") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.gauge", "invalid_argument", "art required");
                }
            };
            let fill: f32 = match t.fget::<f32>("fill") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.gauge", "invalid_argument", "fill required");
                }
            };
            let lit: bool = t.fget::<Option<bool>>("lit")?.unwrap_or(true);
            let scale: f32 = t.fget::<Option<f32>>("scale")?.unwrap_or(1.0);
            if !scale.is_finite() || scale <= 0.0 {
                return error(
                    lua,
                    "eqoa.hud.gauge",
                    "invalid_argument",
                    "scale must be a number above 0",
                );
            }
            let (anchor, vertical) = parse_anchor_vert(&t)?;

            let cmd = crate::modhost::ui::hud_layer::HudCommand::Gauge {
                x,
                y,
                art,
                fill,
                lit,
                scale,
                anchor,
                vertical,
            };
            if let Err(e) = queue_hud_command(lua, cmd) {
                return error(lua, "eqoa.hud.gauge", "limit_exceeded", e);
            }
            lua.pack_multi((true, Value::Nil))
        },
    )?;
    bind_fn(
        lua,
        "hud",
        "image",
        move |lua, spec: Value| -> Result<mlua::MultiValue> {
            let in_world = CORE.with(|c| c.borrow().view.in_world);
            if !in_world {
                return error(
                    lua,
                    "eqoa.hud.image",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let Value::Table(t) = spec else {
                return error(
                    lua,
                    "eqoa.hud.image",
                    "invalid_argument",
                    "spec must be a table",
                );
            };
            if !t.get::<Value>("texture")?.is_nil() {
                // A texture is sized with `w` and `h`; a `scale` it cannot honour is refused, never ignored.
                if !t.get::<Value>("scale")?.is_nil() {
                    return error(
                        lua,
                        "eqoa.hud.image",
                        "invalid_argument",
                        "scale does not apply to a texture: size it with w and h",
                    );
                }
                return crate::modhost::ui::hud_textures::image(lua, &t);
            }
            let t = Spec::new(lua, &t)?;
            let x: i32 = match t.fget::<i32>("x") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.image", "invalid_argument", "x required");
                }
            };
            let y: i32 = match t.fget::<i32>("y") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.image", "invalid_argument", "y required");
                }
            };
            let w: Option<i32> = t.fget("w")?;
            let h: Option<i32> = t.fget("h")?;
            let color = match t.fget::<Option<mlua::Table>>("color")? {
                Some(c) if c.raw_len() >= 4 => {
                    Some([c.raw_get(1)?, c.raw_get(2)?, c.raw_get(3)?, c.raw_get(4)?])
                }
                Some(c) if c.raw_len() == 3 => {
                    Some([c.raw_get(1)?, c.raw_get(2)?, c.raw_get(3)?, 1.0])
                }
                _ => None,
            };
            let (anchor, vertical) = parse_anchor_vert(&t)?;
            let scale: f32 = t.fget::<Option<f32>>("scale")?.unwrap_or(1.0);
            if !scale.is_finite() || scale <= 0.0 {
                return error(
                    lua,
                    "eqoa.hud.image",
                    "invalid_argument",
                    "scale must be a number above 0",
                );
            }

            let cmd = match t.fget::<Value>("ui_id")? {
                Value::String(s) if s.to_str()? == "panel" => crate::modhost::ui::hud_layer::HudCommand::Panel {
                    x,
                    y,
                    w: w.unwrap_or(148),
                    h: h.unwrap_or(132),
                    scale,
                    anchor,
                    vertical,
                },
                Value::Integer(id) => crate::modhost::ui::hud_layer::HudCommand::Image {
                    ui_id: id as i32,
                    target_fade: t.fget::<Option<bool>>("target_fade")?.unwrap_or(false),
                    x,
                    y,
                    w,
                    h,
                    color,
                    scale,
                    anchor,
                    vertical,
                },
                Value::Number(n) => crate::modhost::ui::hud_layer::HudCommand::Image {
                    ui_id: n as i32,
                    target_fade: t.fget::<Option<bool>>("target_fade")?.unwrap_or(false),
                    x,
                    y,
                    w,
                    h,
                    color,
                    scale,
                    anchor,
                    vertical,
                },
                _ => return error(lua, "eqoa.hud.image", "invalid_argument", "ui_id required"),
            };

            if let Err(e) = queue_hud_command(lua, cmd) {
                return error(lua, "eqoa.hud.image", "limit_exceeded", e);
            }
            lua.pack_multi((true, Value::Nil))
        },
    )?;
    bind_fn(
        lua,
        "hud",
        "panel",
        move |lua, spec: Value| -> Result<mlua::MultiValue> {
            let in_world = CORE.with(|c| c.borrow().view.in_world);
            if !in_world {
                return error(
                    lua,
                    "eqoa.hud.panel",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let Value::Table(t) = spec else {
                return error(
                    lua,
                    "eqoa.hud.panel",
                    "invalid_argument",
                    "spec must be a table",
                );
            };
            let t = Spec::new(lua, &t)?;
            let x: i32 = match t.fget::<i32>("x") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.panel", "invalid_argument", "x required");
                }
            };
            let y: i32 = match t.fget::<i32>("y") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.panel", "invalid_argument", "y required");
                }
            };
            let w: i32 = match t.fget::<i32>("w") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.panel", "invalid_argument", "w required");
                }
            };
            let h: i32 = match t.fget::<i32>("h") {
                Ok(v) => v,
                Err(_) => {
                    return error(lua, "eqoa.hud.panel", "invalid_argument", "h required");
                }
            };
            let (anchor, vertical) = parse_anchor_vert(&t)?;

            let cmd = crate::modhost::ui::hud_layer::HudCommand::Panel {
                x,
                y,
                w,
                h,
                scale: 1.0,
                anchor,
                vertical,
            };
            if let Err(e) = queue_hud_command(lua, cmd) {
                return error(lua, "eqoa.hud.panel", "limit_exceeded", e);
            }
            lua.pack_multi((true, Value::Nil))
        },
    )?;
    Ok(())
}

