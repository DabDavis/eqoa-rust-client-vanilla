use crate::modhost::api::{RefusalShape, bind, describe, describe_module, error, refuse_member};
use crate::modhost::ui::textures::{Handle, Textures};
use mlua::{AnyUserData, Function, Lua, Result, Table, UserData, Value};
use std::{cell::RefCell, rc::Rc};

/// Whether this build brings the Dear ImGui a manifest's `eqoa.imgui` capability asks for (`discovery`).
pub(crate) fn honours(capability: &str) -> bool {
    capability == "eqoa.imgui"
}

pub(crate) fn imgui(lua: &Lua, imgui: &Table) -> Result<()> {
    let root: Table = lua.named_registry_value("eqoa_root")?;
    root.set("imgui", imgui.clone())?;
    for name in ["vec2", "vec4"] {
        let constructor: Table =
            lua.globals()
                .get(if name == "vec2" { "ImVec2" } else { "ImVec4" })?;
        imgui.set(name, constructor.get::<Function>("new")?)?;
    }
    for pair in imgui.clone().pairs::<String, Value>() {
        let (name, v) = pair?;
        if v.is_function() {
            for prefix in ["eqoa.imgui", "ImGui"] {
                describe(lua, &format!("{prefix}.{name}"), "supported", Some(2), "");
            }
        }
    }
    for module in ["eqoa.imgui", "ImGui"] {
        describe_module(lua, module, Some(2), "bounded native bridge");
    }
    // The enum globals mods pass to `ImGui.Begin` and `ImGui.SetNext...`: each name a table holds is a supported member
    // (read from the tables the bridge installed, so the contract names what exists). Values are ImGui's own numbers.
    for enum_name in ["ImGuiWindowFlags", "ImGuiCond"] {
        if let Ok(values) = lua.globals().get::<Table>(enum_name) {
            for pair in values.pairs::<String, Value>() {
                let (name, v) = pair?;
                if matches!(v, Value::Integer(_) | Value::Number(_)) {
                    describe(lua, &format!("{enum_name}.{name}"), "supported", Some(2), "");
                }
            }
        }
    }
    // Not in the bounded ImGui bridge of `eqoa/1`, and not scheduled: each answers `unsupported` with what
    // to use instead.
    const MOUSE: &str = "the ImGui bridge has only IsMouseDown, IsMouseReleased, IsMouseDragging and GetMouseDragDelta for the mouse; for the pointer's position use eqoa.input.pointer(), and the pointer.pressed and pointer.wheel events";
    const NOT_BRIDGED: &str = "not part of the ImGui bridge in eqoa/1";
    for (name, reason) in [
        ("BeginTooltip", NOT_BRIDGED),
        ("EndTooltip", NOT_BRIDGED),
        ("BeginItemTooltip", NOT_BRIDGED),
        ("GetMousePos", MOUSE),
        ("GetMousePosOnOpeningCurrentPopup", MOUSE),
        ("GetMouseWheel", MOUSE),
        ("ResetMouseDragDelta", MOUSE),
        ("IsMouseClicked", MOUSE),
        ("IsMouseDoubleClicked", MOUSE),
        ("IsMousePosValid", MOUSE),
        ("SetMousePos", MOUSE),
        ("SetMouseCursor", MOUSE),
        ("PushStyleVar", NOT_BRIDGED),
        ("PopStyleVar", NOT_BRIDGED),
        ("PushItemWidth", NOT_BRIDGED),
        ("PopItemWidth", NOT_BRIDGED),
        ("SetNextWindowFocus", NOT_BRIDGED),
        ("SetWindowFocus", NOT_BRIDGED),
        ("GetForegroundDrawList", NOT_BRIDGED),
    ] {
        if imgui.raw_get::<Value>(name)?.is_nil() {
            refuse_member(
                lua,
                imgui,
                &format!("ImGui.{name}"),
                "unsupported",
                None,
                reason,
                RefusalShape::Native,
            )?;
        }
    }
    let mt = lua.create_table()?;
    mt.set(
        "__index",
        lua.create_function(|lua, (_, key): (Table, String)| {
            crate::modhost::api::diagnose(
                lua,
                &format!("ImGui.{key}"),
                "unknown_symbol",
                "unbound ImGui member",
            );
            Ok(Value::Nil)
        })?,
    )?;
    imgui.set_metatable(Some(mt))?;
    let package: Table = lua.globals().get("package")?;
    package
        .get::<Table>("loaded")?
        .set("eqoa.imgui", imgui.clone())?;
    bind(lua,"client","display",lua.create_function(|lua,()| {
        unsafe {if dear_imgui_rs::sys::igGetCurrentContext().is_null(){return error(lua,"eqoa.client.display","unavailable","no ImGui display context");}
            let io=dear_imgui_rs::sys::igGetIO_Nil();lua.pack_multi((crate::modhost::api::record(lua,"eqoa.client.DisplayMetrics",&serde_json::json!({"width":(*io).DisplaySize.x as u32,"height":(*io).DisplaySize.y as u32,"render_scale":crate::settings::client().render_scale}))?,Value::Nil))}
    })?)?;
    Ok(())
}
pub(crate) fn textures(lua: &Lua, bank: &Rc<RefCell<Textures>>) -> Result<()> {
    lua.set_app_data(bank.clone());
    if lua.named_registry_value::<Table>("eqoa_root").is_err() {
        return Ok(());
    }
    let legacy = crate::modhost::vm::services::get(lua)?;
    let load: Function = legacy.get(crate::modhost::vm::services::LOAD_TEXTURE)?;
    bind(
        lua,
        "textures",
        "load",
        lua.create_function(move |lua, path: Value| {
            let Some(path) = path
                .as_string()
                .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
            else {
                return error(
                    lua,
                    "eqoa.textures.load",
                    "invalid_argument",
                    "path must be a relative string",
                );
            };
            if path.starts_with(['/', '\\']) || path.contains(':') {
                return error(
                    lua,
                    "eqoa.textures.load",
                    "permission_denied",
                    "native paths must be relative",
                );
            }
            match load.call::<Value>(path)? {
                Value::UserData(ud) => lua.pack_multi((texture_info(lua, ud)?, Value::Nil)),
                _ => error(
                    lua,
                    "eqoa.textures.load",
                    "not_found",
                    "PNG resource could not be loaded; see resource diagnostic",
                ),
            }
        })?,
    )?;
    let create: Function = legacy.get(crate::modhost::vm::services::CREATE_TEXTURE_FROM_MEMORY)?;
    bind(
        lua,
        "textures",
        "rgba",
        lua.create_function(move |lua, (bytes, w, h): (Value, Value, Value)| {
            let Some((w, h)) = crate::modhost::api::base::uint(&w, 2048)
                .zip(crate::modhost::api::base::uint(&h, 2048))
                .filter(|(w, h)| *w > 0 && *h > 0)
            else {
                return error(
                    lua,
                    "eqoa.textures.rgba",
                    "out_of_range",
                    "dimensions must be integers in 1..2048",
                );
            };
            let Some(bytes) = bytes.as_string() else {
                return error(
                    lua,
                    "eqoa.textures.rgba",
                    "invalid_argument",
                    "bytes must be a binary string",
                );
            };
            if bytes.as_bytes().len() != w as usize * h as usize * 4 {
                return error(
                    lua,
                    "eqoa.textures.rgba",
                    "invalid_argument",
                    "RGBA byte count differs from width*height*4",
                );
            }
            match create.call::<AnyUserData>((bytes.clone(), w, h)) {
                Ok(ud) => lua.pack_multi((texture_info(lua, ud)?, Value::Nil)),
                Err(e) => error(lua, "eqoa.textures.rgba", "failed", &e.to_string()),
            }
        })?,
    )?;
    let owner = bank.clone();
    bind(
        lua,
        "textures",
        "release",
        lua.create_function(move |lua, value: Value| {
            if value.is_nil() {
                return lua.pack_multi((true, Value::Nil));
            }
            let Some(ud) = value.as_userdata() else {
                return error(
                    lua,
                    "eqoa.textures.release",
                    "stale_handle",
                    "expected owned Texture",
                );
            };
            let Ok(h) = ud.borrow::<Handle>() else {
                return error(
                    lua,
                    "eqoa.textures.release",
                    "stale_handle",
                    "expected owned Texture",
                );
            };
            if !Rc::ptr_eq(&owner, &h.owner) {
                return error(
                    lua,
                    "eqoa.textures.release",
                    "stale_handle",
                    "texture belongs to another VM",
                );
            }
            owner.borrow_mut().mark_dead(h.id);
            lua.pack_multi((true, Value::Nil))
        })?,
    )?;
    // Capability flags, not Lua values (round 7H): a mod probes them with `eqoa.capabilities.has`.
    describe(lua, "eqoa.textures.formats.png", "supported", Some(2), "PNG files load: a capability flag, probed with eqoa.capabilities.has; there is no eqoa.textures.formats table");
    describe(lua, "eqoa.textures.formats.rgba", "supported", Some(2), "raw RGBA pixels load: a capability flag, probed with eqoa.capabilities.has; there is no eqoa.textures.formats table");
    Ok(())
}
fn texture_info(lua: &Lua, ud: AnyUserData) -> Result<Table> {
    let (w, h) = {
        let handle = ud.borrow::<Handle>()?;
        crate::modhost::ui::textures::dimensions(&handle)?
    };
    let t = lua.create_table()?;
    t.set("texture", ud)?;
    t.set("width", w)?;
    t.set("height", h)?;
    Ok(t)
}

#[derive(Clone)]
struct Sound {
    owner: Rc<RefCell<crate::modhost::ui::sound::SoundBank>>,
    id: crate::modhost::ui::sound::SoundId,
}
impl UserData for Sound {
    fn add_methods<M: mlua::UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(mlua::MetaMethod::Eq, |_, this, other: AnyUserData| {
            Ok(other
                .borrow::<Sound>()
                .is_ok_and(|o| Rc::ptr_eq(&o.owner, &this.owner) && o.id == this.id))
        });
    }
}
pub(crate) fn sound_handle(
    lua: &Lua,
    owner: &Rc<RefCell<crate::modhost::ui::sound::SoundBank>>,
    id: crate::modhost::ui::sound::SoundId,
) -> Result<AnyUserData> {
    lua.create_userdata(Sound {
        owner: owner.clone(),
        id,
    })
}

pub(crate) fn sound(lua: &Lua, owner: &Rc<RefCell<crate::modhost::ui::sound::SoundBank>>) -> Result<()> {
    if lua.named_registry_value::<Table>("eqoa_root").is_err() {
        return Ok(());
    }
    let bank = owner.clone();
    bind(
        lua,
        "sound",
        "load",
        lua.create_function(move |lua, path: Value| {
            let Some(path) = path
                .as_string()
                .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
            else {
                return error(
                    lua,
                    "eqoa.sound.load",
                    "invalid_argument",
                    "path must be a relative string",
                );
            };
            if path.starts_with(['/', '\\']) || path.contains(':') {
                return error(
                    lua,
                    "eqoa.sound.load",
                    "permission_denied",
                    "native paths must be relative",
                );
            }
            let legacy = crate::modhost::vm::services::get(lua)?;
            let load: Function = legacy.get(crate::modhost::vm::services::LOAD_SOUND)?;
            let Some(id) = load.call::<Option<u32>>(path)? else {
                return error(
                    lua,
                    "eqoa.sound.load",
                    "failed",
                    "sound decoder/backend rejected resource",
                );
            };
            let id =
                crate::modhost::ui::sound::SoundId::new(id).map_err(|e| mlua::Error::runtime(e.to_string()))?;
            lua.pack_multi((
                lua.create_userdata(Sound {
                    owner: bank.clone(),
                    id,
                })?,
                Value::Nil,
            ))
        })?,
    )?;
    for name in ["play", "stop", "set_volume", "is_playing", "release"] {
        let bank = owner.clone();
        bind(
            lua,
            "sound",
            name,
            lua.create_function(move |lua, (value, option): (Value, Option<Value>)| {
                let symbol = format!("eqoa.sound.{name}");
                if value.is_nil() && matches!(name, "stop" | "release" | "is_playing") {
                    return lua.pack_multi((name != "is_playing", Value::Nil));
                }
                let Some(ud) = value.as_userdata() else {
                    return error(lua, &symbol, "stale_handle", "expected owned Sound");
                };
                let Ok(sound) = ud.borrow::<Sound>() else {
                    return error(lua, &symbol, "stale_handle", "expected owned Sound");
                };
                if !Rc::ptr_eq(&bank, &sound.owner) {
                    return error(lua, &symbol, "stale_handle", "sound belongs to another VM");
                }
                let mut bank = bank.borrow_mut();
                if !bank.contains(sound.id) && name != "release" {
                    return error(lua, &symbol, "stale_handle", "sound has been released");
                }
                let ok = match name {
                    "is_playing" => {
                        return lua.pack_multi((bank.is_sound_playing(Some(sound.id)), Value::Nil));
                    }
                    "stop" => bank.stop_sound(Some(sound.id)),
                    "release" => {
                        bank.release_sound(Some(sound.id));
                        !bank.contains(sound.id)
                    }
                    "set_volume" => {
                        let Some(volume) = option
                            .as_ref()
                            .and_then(crate::modhost::api::base::number)
                            .filter(|v| (0.0..=1.0).contains(v))
                        else {
                            return error(
                                lua,
                                &symbol,
                                "invalid_argument",
                                "volume must be finite in 0..1",
                            );
                        };
                        bank.set_sound_volume(Some(sound.id), volume as f32)
                    }
                    _ => {
                        let options = match option {
                            None | Some(Value::Nil) => crate::modhost::ui::sound::PlayOptions::default(),
                            Some(Value::Table(t)) => {
                                let v = t.get::<Value>("volume")?;
                                let volume = if v.is_nil() {
                                    1.0
                                } else {
                                    let Some(v) = crate::modhost::api::base::number(&v)
                                        .filter(|v| (0.0..=1.0).contains(v))
                                    else {
                                        return error(
                                            lua,
                                            &symbol,
                                            "invalid_argument",
                                            "volume must be finite in 0..1",
                                        );
                                    };
                                    v as f32
                                };
                                let looping = match t.get::<Value>("loop")? {
                                    Value::Nil => false,
                                    Value::Boolean(v) => v,
                                    _ => {
                                        return error(
                                            lua,
                                            &symbol,
                                            "invalid_argument",
                                            "loop must be a bool",
                                        );
                                    }
                                };
                                crate::modhost::ui::sound::PlayOptions { volume, looping }
                            }
                            _ => {
                                return error(
                                    lua,
                                    &symbol,
                                    "invalid_argument",
                                    "options must be a table",
                                );
                            }
                        };
                        bank.play_sound(Some(sound.id), Some(options))
                    }
                };
                if ok {
                    lua.pack_multi((true, Value::Nil))
                } else {
                    error(
                        lua,
                        &symbol,
                        "failed",
                        "native audio backend rejected operation",
                    )
                }
            })?,
        )?;
    }
    Ok(())
}
