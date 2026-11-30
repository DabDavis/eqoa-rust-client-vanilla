use crate::modhost::vm::host::Host;
use crate::modhost::api::{bind, error};
use crate::modhost::api::events::{bus, token, valid_token};
use super::*;
use mlua::Value;
pub(super) fn pad_value(r: crate::input::Report) -> serde_json::Value {
    let d = r.data();
    let names = [
        "select", "l3", "r3", "start", "up", "right", "down", "left", "l2", "r2", "l1", "r1",
        "triangle", "circle", "cross", "square",
    ];
    serde_json::json!({"buttons":names.iter().enumerate().filter_map(|(i,n)|(r.buttons&(1<<i)!=0).then_some(n)).collect::<Vec<_>>(),"left":{"x":r.sticks[2],"y":r.sticks[3]},"right":{"x":r.sticks[0],"y":r.sticks[1]},"raw_left":{"x":d[6],"y":d[7]},"raw_right":{"x":d[4],"y":d[5]}})
}
/// When a mod's text capture was last asked for (a test's look: the client lets it lapse unless it is renewed).
#[cfg(test)]
pub(crate) fn text_capture_stamp() -> Option<Instant> {
    INPUT_STATE.with(|s| s.borrow().text_capture_owners.values().max().copied())
}

pub(crate) fn release_vm(lua: &mlua::Lua) {
    let prefix = format!("\u{1f}{}:", bus(lua).borrow().vm);
    INPUT_STATE.with(|s| {
        let mut s = s.borrow_mut();
        let keys = s
            .key_claims
            .iter()
            .filter_map(|(k, v)| v.starts_with(&prefix).then_some(*k))
            .collect::<Vec<_>>();
        for key in keys {
            s.key_claims.remove(&key);
            s.suppress_shadow.remove(&key);
        }
        // the mod's windows let go of Escape: the next window in line holds it
        s.escape_drop_prefix(&prefix);
        s.hook_claims.retain(|v| !v.starts_with(&prefix));
        s.text_capture_owners.retain(|v, _| !v.starts_with(&prefix));
        s.key_cursors.retain(|v, _| !v.starts_with(&prefix));
        s.dpad_claims.retain(|v| !v.starts_with(&prefix));
        s.dpad_requests.retain(|v, _| !v.starts_with(&prefix));
        s.dpad_rotated = s.dpad_requests.values().any(|v| *v);
        s.text_capture = !s.text_capture_owners.is_empty();
    });
}
pub(crate) fn install(host: &Host) -> mlua::Result<()> {
    let lua = &host.lua;
    let claims = Rc::new(RefCell::new(HashMap::<u64, u8>::new()));
    let claimed = claims.clone();
    bind(
        lua,
        "input",
        "claim",
        lua.create_function(move |lua, (key, suppress): (Value, Option<Value>)| {
            let Some(key) = key
                .as_string()
                .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
            else {
                return error(
                    lua,
                    "eqoa.input.claim",
                    "invalid_argument",
                    "key must be an app key name",
                );
            };
            let code = match key.as_str() {
                "Enter" => Some(0x0d),
                "Tab" => Some(9),
                "Backspace" => Some(8),
                "Escape" => Some(0x1b),
                "Space" => Some(0x20),
                _ if key.len() == 1 && key.as_bytes()[0].is_ascii_graphic() => {
                    Some(key.as_bytes()[0])
                }
                _ => None,
            };
            let Some(code) = code else {
                return error(
                    lua,
                    "eqoa.input.claim",
                    "invalid_argument",
                    "unknown app key name",
                );
            };
            let suppress = match suppress {
                None | Some(Value::Nil) => false,
                Some(Value::Boolean(v)) => v,
                _ => {
                    return error(
                        lua,
                        "eqoa.input.claim",
                        "invalid_argument",
                        "suppress must be bool",
                    );
                }
            };
            // Escape is shared by the mods' windows: a claim of it goes in front of the windows that hold it (the newest
            // window holds it; when it lets go the one before holds it again). Every other key has one owner.
            let escape = code == 0x1b;
            if INPUT_STATE.with(|s| {
                let s = s.borrow();
                if escape { !s.escape_claimable() } else { s.key_claims.contains_key(&code) }
            }) {
                return error(lua, "eqoa.input.claim", "busy", "key already has an owner");
            }
            // One claim of Escape per mod: asked again while it holds one, the mod gets the same claim back (the same
            // token, its place in the line unchanged, its `suppress` as asked now), so the line never grows past one
            // claim per mod and a claim made each frame does not jump to the front each frame.
            if escape {
                let vm = bus(lua).borrow().vm;
                let held = INPUT_STATE.with(|s| s.borrow().escape_claim_of(vm));
                if let Some(owner) = held
                    && let Some(id) = owner.rsplit(':').next().and_then(|id| id.parse::<u64>().ok())
                {
                    INPUT_STATE.with(|s| {
                        let mut s = s.borrow_mut();
                        if let Some(claim) = s.escape_line.iter_mut().find(|(o, _)| *o == owner) {
                            claim.1 = suppress;
                        }
                        s.mirror_escape();
                    });
                    let t = crate::modhost::api::events::Token { vm, id, kind: "input" };
                    return lua.pack_multi((lua.create_userdata(t)?, Value::Nil));
                }
            }
            let t = token(lua, "input");
            INPUT_STATE.with(|s| {
                let mut s = s.borrow_mut();
                let owner = format!("\u{1f}{}:native:{}", t.vm, t.id);
                if escape {
                    s.escape_push(owner, suppress);
                } else {
                    s.key_claims.insert(code, owner);
                    s.suppress_shadow.insert(code, suppress);
                }
            });
            claimed.borrow_mut().insert(t.id, code);
            lua.pack_multi((lua.create_userdata(t)?, Value::Nil))
        })?,
    )?;
    bind(
        lua,
        "input",
        "release",
        lua.create_function(move |lua, value: Value| {
            let Some(t) = valid_token(lua, &value, "input") else {
                return error(
                    lua,
                    "eqoa.input.release",
                    "stale_handle",
                    "token belongs to another VM or service",
                );
            };
            let Some(code) = claims.borrow_mut().remove(&t.id) else {
                return lua.pack_multi((false, Value::Nil));
            };
            let owner = format!("\u{1f}{}:native:{}", t.vm, t.id);
            let removed = INPUT_STATE.with(|s| {
                let mut s = s.borrow_mut();
                if code == 0x1b {
                    s.escape_remove(&owner)
                } else if s.key_claims.get(&code) == Some(&owner) {
                    s.key_claims.remove(&code);
                    s.suppress_shadow.remove(&code);
                    true
                } else {
                    false
                }
            });
            lua.pack_multi((removed, Value::Nil))
        })?,
    )?;
    bind(
        lua,
        "input",
        "capture_text",
        lua.create_function(|lua, value: Value| {
            let Value::Boolean(active) = value else {
                return error(
                    lua,
                    "eqoa.input.capture_text",
                    "invalid_argument",
                    "active must be bool",
                );
            };
            let owner = format!("\u{1f}{}:native:text", bus(lua).borrow().vm);
            INPUT_STATE.with(|s| {
                let mut s = s.borrow_mut();
                if active {
                    s.text_capture_owners.insert(owner, Instant::now());
                } else {
                    s.text_capture_owners.remove(&owner);
                }
                s.text_capture = !s.text_capture_owners.is_empty();
            });
            lua.pack_multi((true, Value::Nil))
        })?,
    )?;
    bind(
        lua,
        "input",
        "rotate_dpad",
        lua.create_function(|lua, value: Value| {
            let Value::Boolean(active) = value else {
                return error(
                    lua,
                    "eqoa.input.rotate_dpad",
                    "invalid_argument",
                    "active must be bool",
                );
            };
            if !crate::modhost::api::core::CORE.with(|c| c.borrow().view.in_world) {
                return error(
                    lua,
                    "eqoa.input.rotate_dpad",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let owner = format!("\u{1f}{}:native:dpad", bus(lua).borrow().vm);
            INPUT_STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.dpad_requests.insert(owner, active);
                s.dpad_rotated = s.dpad_requests.values().any(|v| *v);
            });
            lua.pack_multi((true, Value::Nil))
        })?,
    )?;
    Ok(())
}
pub(crate) fn scope_legacy(lua: &mlua::Lua, module: &mlua::Table) -> mlua::Result<()> {
    for name in [
        "AcquireKeyHook",
        "ReleaseKeyHook",
        "AcquireKey",
        "ReleaseKey",
        "SetTextCaptureActive",
        "SetKeySuppressed",
        "ClearAllSuppressedKeys",
        "PollKeyEvents",
        "AcquireDpadRotation",
        "ReleaseDpadRotation",
        "SetDpadRotated",
    ] {
        let inner: mlua::Function = module.get(name)?;
        module.set(
            name,
            lua.create_function(move |lua, mut args: mlua::MultiValue| {
                let prefix = format!("\u{1f}{}:legacy:", bus(lua).borrow().vm);
                let owner = if name == "SetKeySuppressed" && args.len() == 2 {
                    let key = args
                        .front()
                        .and_then(|v| crate::modhost::api::base::uint(v, 255))
                        .unwrap_or(0) as u8;
                    INPUT_STATE
                        .with(|s| {
                            s.borrow()
                                .key_claims
                                .get(&key)
                                .filter(|o| o.starts_with(&prefix))
                                .cloned()
                        })
                        .unwrap_or_else(|| format!("{prefix}__default"))
                } else {
                    let owner = args.pop_front().unwrap_or(Value::Nil);
                    let owner = owner
                        .as_string()
                        .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
                        .unwrap_or_else(|| "__default".into());
                    format!("{prefix}{owner}")
                };
                if name == "ClearAllSuppressedKeys" && owner.ends_with(":__default") {
                    INPUT_STATE.with(|s| {
                        let mut s = s.borrow_mut();
                        let keys = s
                            .key_claims
                            .iter()
                            .filter_map(|(k, o)| o.starts_with(&prefix).then_some(*k))
                            .collect::<Vec<_>>();
                        for k in keys {
                            s.suppress_shadow.remove(&k);
                        }
                    });
                    return lua.pack_multi(true);
                }
                args.push_front(Value::String(lua.create_string(&owner)?));
                {
                    let mut result = inner.call::<mlua::MultiValue>(args)?;
                    if name == "AcquireKey" {
                        if let Some(Value::String(message)) = result.get(1) {
                            let text = message.to_str()?.to_string();
                            if let Some(start) = text.find('\u{1f}') {
                                if let Some((_, tail)) = text[start..].split_once(":legacy:") {
                                    result[1] = Value::String(lua.create_string(format!(
                                        "{}{}",
                                        &text[..start],
                                        tail
                                    ))?);
                                }
                            }
                        }
                        if let Some(Value::String(owner)) = result.get(2) {
                            let owner = owner.to_str()?.to_string();
                            if let Some((_, label)) = owner.split_once(":legacy:") {
                                result[2] = Value::String(lua.create_string(label)?);
                            }
                        }
                    }
                    Ok(result)
                }
            })?,
        )?;
    }
    for (name, install, dpad) in [
        ("InstallKeyHook", true, false),
        ("UninstallKeyHook", false, false),
        ("InstallDpadHook", true, true),
        ("UninstallDpadHook", false, true),
    ] {
        module.set(
            name,
            lua.create_function(move |lua, ()| {
                let prefix = format!("\u{1f}{}:legacy:", bus(lua).borrow().vm);
                let label = format!("{prefix}__hook");
                INPUT_STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    if dpad {
                        if install {
                            s.dpad_claims.insert(label);
                        } else {
                            s.dpad_claims.retain(|o| !o.starts_with(&prefix));
                            s.dpad_requests.retain(|o, _| !o.starts_with(&prefix));
                        }
                        s.dpad_desired = !s.dpad_claims.is_empty();
                        s.dpad_installed = s.dpad_desired;
                        s.dpad_rotated = s.dpad_requests.values().any(|v| *v);
                    } else {
                        if install {
                            s.hook_claims.insert(label);
                        } else {
                            let keys = s
                                .key_claims
                                .iter()
                                .filter_map(|(k, o)| o.starts_with(&prefix).then_some(*k))
                                .collect::<Vec<_>>();
                            for key in keys {
                                s.key_claims.remove(&key);
                                s.suppress_shadow.remove(&key);
                            }
                            s.hook_claims.retain(|o| !o.starts_with(&prefix));
                            s.text_capture_owners.retain(|o, _| !o.starts_with(&prefix));
                        }
                        s.key_hook_desired = !s.hook_claims.is_empty();
                        s.key_hook_installed = s.key_hook_desired;
                    }
                });
                Ok(true)
            })?,
        )?;
    }
    let get: mlua::Function = module.get("GetKeyOwner")?;
    module.set(
        "GetKeyOwner",
        lua.create_function(move |_, key: u32| {
            let owner = get.call::<Option<String>>(key)?;
            Ok(owner.map(|owner| {
                owner
                    .split_once(":legacy:")
                    .map_or(owner.clone(), |(_, label)| label.to_string())
            }))
        })?,
    )?;
    let get: mlua::Function = module.get("GetKeyOwners")?;
    module.set(
        "GetKeyOwners",
        lua.create_function(move |lua, ()| {
            let owners: mlua::Table = get.call(())?;
            let t = lua.create_table()?;
            for pair in owners.pairs::<Value, String>() {
                let (key, owner) = pair?;
                t.set(
                    key,
                    owner
                        .split_once(":legacy:")
                        .map_or(owner.clone(), |(_, label)| label.to_string()),
                )?;
            }
            Ok(t)
        })?,
    )?;
    Ok(())
}
