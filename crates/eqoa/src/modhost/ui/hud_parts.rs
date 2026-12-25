//! The `eqoa.hud` API a mod holds HUD parts back with, and the parts the published visibility holds in the game's
//! `hideui`. The leases and the registry they hold under are `hud_claims`.
use crate::modhost::ui::hud_claims::{PublishedVisibility, VisibilityLease, disable_element, effective_visibility, enable_element, native_leaves};
use crate::modhost::ui::claims;
use crate::modhost::ui::hud_claims::HOLDERS;
use crate::modhost::vm::host::Host;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// Gives a mod's VM the `eqoa.hud` API for `lease`: the parts of the game's HUD it may hold (`eqoa.hud.hide`), each
/// held under the lease's token and released with it.
pub(crate) fn install_hud_api(host: &Host, lease: &VisibilityLease) -> mlua::Result<()> {
    #[cfg(test)]
    install_test_probes(host, lease)?;
    if host
        .lua
        .named_registry_value::<mlua::Table>("eqoa_modules")
        .is_ok()
    {
        install_native(host, lease)?;
    }
    Ok(())
}

/// Test states only: hold and release the game's health bar under an owner label through the same `disable_element`
/// and `enable_element` the `eqoa.hud` API holds its claims with (the tests of the lease and the manager's health
/// lifecycle drive them with labels, where `eqoa.hud.hide` hands out tokens).
#[cfg(test)]
fn install_test_probes(host: &Host, lease: &VisibilityLease) -> mlua::Result<()> {
    let services = crate::modhost::vm::services::get(&host.lua)?;
    let (intent, snapshot) = (lease.intent.clone(), lease.snapshot.clone());
    services.set(
        "test_hold_health",
        host.lua.create_function(move |_, owner: Option<String>| {
            disable_element(&mut intent.borrow_mut(), snapshot.get(), "health_bar", owner)
        })?,
    )?;
    let (intent, snapshot) = (lease.intent.clone(), lease.snapshot.clone());
    services.set(
        "test_release_health",
        host.lua.create_function(move |_, owner: Option<String>| {
            Ok(enable_element(&mut intent.borrow_mut(), snapshot.get(), "health_bar", owner))
        })?,
    )?;
    let (intent, snapshot) = (lease.intent.clone(), lease.snapshot.clone());
    services.set(
        "test_hold_hud",
        host.lua.create_function(move |_, (element, owner): (String, Option<String>)| {
            let leaves = native_leaves(&element).ok_or_else(|| mlua::Error::runtime("unknown HUD element"))?;
            let mut all = true;
            for leaf in leaves {
                all &= disable_element(&mut intent.borrow_mut(), snapshot.get(), leaf, owner.clone())?;
            }
            Ok(all)
        })?,
    )?;
    Ok(())
}

fn install_native(host: &Host, lease: &VisibilityLease) -> mlua::Result<()> {
    use crate::modhost::api::{bind, error};
    use crate::modhost::api::events::{token, valid_token};
    let lua = &host.lua;
    lease
        .intent
        .borrow()
        .hud_claims
        .borrow_mut()
        .identities
        .insert(lease.intent.borrow().token, host.addon_id());
    HOLDERS.with(|h| {
        h.borrow_mut().push((
            crate::modhost::api::events::bus(lua).borrow().vm,
            lease.intent.borrow().token,
            Rc::downgrade(&lease.intent.borrow().hud_claims),
        ));
    });
    let claims = Rc::new(RefCell::new(HashMap::<u64, (u64, Vec<&'static str>)>::new()));
    let active = claims.clone();
    let intent = lease.intent.clone();
    let snapshot = lease.snapshot.clone();
    bind(
        lua,
        "hud",
        "hide",
        lua.create_function(move |lua, element: mlua::Value| {
            let Some(element) = element
                .as_string()
                .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
            else {
                return error(
                    lua,
                    "eqoa.hud.hide",
                    "invalid_argument",
                    "element must be a string",
                );
            };
            let Some(leaves) = native_leaves(&element) else {
                return error(
                    lua,
                    "eqoa.hud.hide",
                    "invalid_argument",
                    "unknown HUD element",
                );
            };
            let (world, generation) = crate::modhost::api::core::CORE.with(|c| {
                let c = c.borrow();
                (c.view.in_world, c.generation)
            });
            if !world {
                return error(
                    lua,
                    "eqoa.hud.hide",
                    "not_in_world",
                    "enter a loaded world first",
                );
            }
            let t = token(lua, "hud");
            let label = format!("eqoa:{}", t.id);
            if !intent.borrow().active {
                return error(
                    lua,
                    "eqoa.hud.hide",
                    "unavailable",
                    "HUD claim consumer is inactive",
                );
            }
            if leaves.iter().any(|leaf| {
                intent
                    .borrow()
                    .desired
                    .get(*leaf)
                    .is_some_and(|labels| labels.len() >= claims::MAX_OWNERS_PER_VM)
            }) {
                return error(lua, "eqoa.hud.hide", "quota", "HUD claim limit reached");
            }
            for leaf in &leaves {
                disable_element(
                    &mut intent.borrow_mut(),
                    snapshot.get(),
                    leaf,
                    Some(label.clone()),
                )?;
            }
            active.borrow_mut().insert(t.id, (generation, leaves));
            lua.pack_multi((lua.create_userdata(t)?, mlua::Value::Nil))
        })?,
    )?;
    let active = claims;
    let intent = lease.intent.clone();
    let snapshot = lease.snapshot.clone();
    bind(
        lua,
        "hud",
        "show",
        lua.create_function(move |lua, value: mlua::Value| {
            let Some(t) = valid_token(lua, &value, "hud") else {
                return error(
                    lua,
                    "eqoa.hud.show",
                    "stale_handle",
                    "token belongs to another VM or service",
                );
            };
            let claim = active.borrow_mut().remove(&t.id);
            let generation = crate::modhost::api::core::CORE.with(|c| c.borrow().generation);
            if let Some((old, leaves)) = claim {
                let alive = leaves.iter().any(|leaf| {
                    intent
                        .borrow()
                        .desired
                        .get(*leaf)
                        .is_some_and(|labels| labels.contains(&format!("eqoa:{}", t.id)))
                });
                for leaf in leaves {
                    enable_element(
                        &mut intent.borrow_mut(),
                        snapshot.get(),
                        leaf,
                        Some(format!("eqoa:{}", t.id)),
                    );
                }
                return lua.pack_multi((old == generation && alive, mlua::Value::Nil));
            }
            lua.pack_multi((false, mlua::Value::Nil))
        })?,
    )?;
    let registry = lease.intent.borrow().hud_claims.clone();
    bind(
        lua,
        "hud",
        "hidden_by",
        lua.create_function(move |lua, element: String| {
            let Some(leaves) = native_leaves(&element) else {
                return error(
                    lua,
                    "eqoa.hud.hidden_by",
                    "invalid_argument",
                    "unknown HUD element",
                );
            };
            let registry = registry.borrow();
            let mut ids = std::collections::BTreeSet::new();
            for leaf in leaves {
                if let Some(instances) = registry.claims.get(leaf) {
                    for (token, claims) in instances {
                        if !claims.is_empty() {
                            if let Some(id) = registry.identities.get(token) {
                                ids.insert(id.clone());
                            }
                        }
                    }
                }
            }
            let t = lua.create_table()?;
            for id in ids {
                t.raw_push(id)?;
            }
            lua.pack_multi((t, mlua::Value::Nil))
        })?,
    )?;
    Ok(())
}

/// The HUD parts a published visibility holds back (`hideui`). The player's
/// "Use the game's windows" switch gives the Stat Window back whatever is held.
pub(crate) fn held_parts(v: &PublishedVisibility) -> crate::hideui::Parts {
    use crate::hideui::Part;
    let mut parts = crate::hideui::Parts::NONE;
    let mut hold = |held: bool, part: Part| {
        if held {
            parts = parts.with(part);
        }
    };
    hold(v.compass, Part::Compass);
    hold(v.health_bar, Part::Health);
    hold(v.power_bar, Part::Power);
    hold(v.main_exp_bar, Part::Exp);
    hold(v.secondary_exp_bar, Part::ExpSecond);
    hold(v.group_panel, Part::Group);
    hold(v.group_compass_marks, Part::GroupMarks);
    hold(v.raid_list, Part::Raid);
    hold(v.pet, Part::Pet);
    hold(v.target, Part::Target);
    hold(v.minimap, Part::Minimap);
    hold(v.quest_tracker, Part::Quests);
    hold(v.dps_meter, Part::Meter);
    hold(v.active_effects, Part::Effects);
    hold(v.chat, Part::Chat);
    hold(v.breath, Part::Breath);
    hold(v.ability_bar, Part::AbilityBar);
    hold(v.spell_bars, Part::SpellBars);
    hold(v.utility_bars, Part::UtilityBars);
    hold(v.stat_window && !crate::modhost::api::window_takeover::use_game_windows(), Part::StatWindow);
    hold(v.name_plates, Part::Plates);
    hold(v.damage_numbers, Part::Damage);
    hold(v.target_rings, Part::Rings);
    parts
}

/// What the HUD holds back now, from what is published and whether a play is
/// ready: the answer the game's observer gives each frame, and the one a
/// change of either gives at once.
pub(crate) fn sync_held() {
    crate::hideui::hold(held_parts(&effective_visibility()));
}
