//! The broker's two dispatch functions: the actions a mod asks for, carried out on the game's own paths.
//! Moved out of `play.rs`; `api.rs` calls them.
use super::api::*;
use super::*;

#[cfg(desktop)]
pub(super) fn dispatch_broker_action(
    play: &mut Play,
    kind: &crate::modhost::api::broker::ActionKind,
) -> crate::modhost::api::broker::DispatchOutcome {
    use crate::modhost::api::broker::{ActionKind, DispatchOutcome, ServerMatcher};
    if !play.in_world_now() {
        return DispatchOutcome::Refused {
            code: "not_in_world",
            reason: "enter a loaded world first".into(),
        };
    }
    match kind {
        ActionKind::Assist => {
            if play.is_dead() {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot assist while dead".into(),
                };
            }
            if !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: format!("cannot assist while in mode {}", play.mode),
                };
            }
            play.assist_target();
            DispatchOutcome::AwaitingServer {
                matcher: ServerMatcher::Assist,
                detail: None,
            }
        }
        ActionKind::Target(opt_id) => {
            if !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: format!("cannot change target while in mode {}", play.mode),
                };
            }
            match opt_id {
                None => {
                    play.target_id(u32::MAX);
                    DispatchOutcome::Completed { detail: None }
                }
                Some(id) => {
                    let exists = play
                        .entities
                        .slots
                        .iter()
                        .flatten()
                        .any(|e| e.id == *id && play.in_scene(e) && (e.p18 & 1 != 0));
                    if !exists {
                        return DispatchOutcome::Refused {
                            code: "not_found",
                            reason: format!("entity {id} is not targetable in scene"),
                        };
                    }
                    play.target_id(*id);
                    DispatchOutcome::Completed { detail: None }
                }
            }
        }
        ActionKind::CycleTarget { group, filter } => {
            if play.is_dead() {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot cycle target while dead".into(),
                };
            }
            if !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: format!("cannot cycle target while in mode {}", play.mode),
                };
            }
            if let Some(kind) = filter.as_deref()
                && kind == "corpse"
            {
                let mut ids: Vec<u32> = play
                    .entities
                    .slots
                    .iter()
                    .flatten()
                    .filter(|e| play.in_scene(e) && (e.p18 & 1 != 0) && (e.p18 & 2 != 0))
                    .map(|e| e.id)
                    .collect();
                ids.sort_unstable();
                let next = ids
                    .iter()
                    .copied()
                    .find(|id| *id > play.target)
                    .or_else(|| ids.first().copied());
                play.centre_target(next);
                return DispatchOutcome::Completed { detail: None };
            }
            let view = CACHED_CYCLE_VIEW.with(|c| c.get()).unwrap_or_else(|| {
                let eye = play
                    .self_at
                    .map_or(glam::Vec3::ZERO, |s| glam::Vec3::from(s.0));
                let dir = glam::Vec3::NEG_Z;
                let vp = crate::walker::projection_to(4.0 / 3.0, 300.0)
                    * glam::camera::rh::view::look_to_mat4(eye, dir, glam::Vec3::Y);
                CachedCycleView { eye, dir, feet: eye.y, vp }
            });
            play.cycle_target(*group, view.eye, view.dir, view.feet, view.vp, view.vp);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::Interact => {
            if play.is_dead() || !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot interact right now".into(),
                };
            }
            if play.target == u32::MAX
                || !play
                    .entities
                    .slots
                    .iter()
                    .flatten()
                    .any(|e| e.id == play.target && play.in_scene(e))
            {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "no valid target to interact with".into(),
                };
            }
            play.interact_with_target();
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::OpenLoot { entity_id, keep_target } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38) || play.control_client().casting {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot open corpse right now".into(),
                };
            }
            let corpse_id = match entity_id {
                Some(id) => {
                    let Some(ent) = play
                        .entities
                        .slots
                        .iter()
                        .flatten()
                        .find(|e| e.id == *id && play.in_scene(e) && (e.p18 & 1 != 0))
                    else {
                        return DispatchOutcome::Refused {
                            code: "not_found",
                            reason: format!("corpse {id} is not in scene"),
                        };
                    };
                    if ent.p18 & 2 == 0 {
                        return DispatchOutcome::Refused {
                            code: "invalid_argument",
                            reason: format!("entity {id} is not a corpse"),
                        };
                    }
                    ent.id
                }
                None => {
                    let self_pos = play.self_at.map(|(p, _)| p);
                    let mut best: Option<(u32, f32)> = None;
                    for ent in play.entities.slots.iter().flatten() {
                        if !play.in_scene(ent) || (ent.p18 & 1 == 0) || (ent.p18 & 2 == 0) {
                            continue;
                        }
                        let d2 = self_pos.map_or(0.0, |p| ee_dist_sq(p, ent.actor_pos));
                        if best.is_none_or(|(_, best_d2)| ee::lt(d2, best_d2)) {
                            best = Some((ent.id, d2));
                        }
                    }
                    let Some((id, _)) = best else {
                        return DispatchOutcome::Refused {
                            code: "not_found",
                            reason: "no corpse in scene".into(),
                        };
                    };
                    id
                }
            };
            if *keep_target && crate::modhost::loot_open::use_by_id() {
                // by id: the request names the corpse and nothing else of the player's changes (target, auto-attack)
                let vm = crate::modhost::api::broker::current_dispatch_vm().unwrap_or(0);
                let target_was = play.target;
                let _ = crate::modhost::api::window_takeover::arm_pending_open_by_id(vm, corpse_id);
                crate::modhost::loot_open::note_sent_by_id(vm, corpse_id, target_was);
                tlog!("takeover: mod open_loot BY ID -> corpse {corpse_id:#x}, opcode 0x0015, target left at {target_was:#x}");
                send_loot_request_by_id(play, corpse_id);
                return DispatchOutcome::AwaitingServer {
                    matcher: crate::modhost::api::broker::ServerMatcher::OpenLoot { corpse_id },
                    detail: Some(serde_json::json!({ "entity_id": corpse_id, "method": "keep_target" })),
                };
            }
            if play.target != corpse_id {
                let prev = play.target;
                play.target_id(corpse_id);
                if let Some(vm) = crate::modhost::api::broker::current_dispatch_vm() {
                    crate::modhost::api::window_takeover::note_retarget(vm, prev, corpse_id);
                }
            }
            let still_corpse = play.target == corpse_id
                && play
                    .entities
                    .slots
                    .iter()
                    .flatten()
                    .any(|e| e.id == corpse_id && play.in_scene(e) && (e.p18 & 1 != 0) && (e.p18 & 2 != 0));
            if !still_corpse {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: "target is no longer a valid corpse".into(),
                };
            }
            if let Some(vm) = crate::modhost::api::broker::current_dispatch_vm() {
                let _ = crate::modhost::api::window_takeover::arm_pending_open(
                    crate::modhost::api::window_takeover::TakeoverKind::Loot,
                    vm,
                    corpse_id,
                );
            }
            tlog!("takeover: mod open_loot -> corpse {corpse_id:#x}, opcode 0x0015");
            play.attack_press();
            // keep_target asked for, but this session fell back to the old method: say so in the result
            let detail = if *keep_target {
                crate::modhost::loot_open::note_sent_retarget(
                    crate::modhost::api::broker::current_dispatch_vm().unwrap_or(0),
                    corpse_id,
                );
                serde_json::json!({ "entity_id": corpse_id, "method": "retarget" })
            } else {
                serde_json::json!({ "entity_id": corpse_id })
            };
            DispatchOutcome::AwaitingServer {
                matcher: crate::modhost::api::broker::ServerMatcher::OpenLoot {
                    corpse_id,
                },
                detail: Some(detail),
            }
        }
        ActionKind::Talk { entity_id, kind } => {
            use crate::modhost::api::broker::TalkKind;
            fn talk_target_matches(
                play: &Play,
                e: &net::entity::Entity,
                kind: TalkKind,
            ) -> bool {
                if !play.in_scene(e) || (e.p18 & 1 == 0) || (e.p18 & 2 != 0) {
                    return false;
                }
                let Some(c) = e.creature.as_ref() else {
                    return false;
                };
                if c.p256 == 2 {
                    return false;
                }
                match kind {
                    TalkKind::Merchant => c.npc_flags & 1 != 0,
                    TalkKind::Bank => c.npc_flags & 2 != 0,
                    TalkKind::AnyFriendly => {
                        (c.npc_flags & 0x80 != 0) || (c.npc_flags & 0b1011 != 0)
                    }
                }
            }
            if play.is_dead() || !matches!(play.mode, 0 | 38) || play.control_client().casting {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot interact right now".into(),
                };
            }
            let npc_id = match entity_id {
                Some(id) => {
                    let Some(ent) = play
                        .entities
                        .slots
                        .iter()
                        .flatten()
                        .find(|e| e.id == *id && play.in_scene(e) && (e.p18 & 1 != 0))
                    else {
                        return DispatchOutcome::Refused {
                            code: "not_found",
                            reason: format!("NPC {id} is not in scene"),
                        };
                    };
                    if !talk_target_matches(play, ent, *kind) {
                        return DispatchOutcome::Refused {
                            code: "invalid_argument",
                            reason: format!("entity {id} does not match requested talk target"),
                        };
                    }
                    ent.id
                }
                None => {
                    let self_pos = play.self_at.map(|(p, _)| p);
                    let mut best: Option<(u32, f32)> = None;
                    for ent in play.entities.slots.iter().flatten() {
                        if !talk_target_matches(play, ent, *kind) {
                            continue;
                        }
                        let d2 = self_pos.map_or(0.0, |p| ee_dist_sq(p, ent.actor_pos));
                        if best.is_none_or(|(_, best_d2)| ee::lt(d2, best_d2)) {
                            best = Some((ent.id, d2));
                        }
                    }
                    let Some((id, _)) = best else {
                        return DispatchOutcome::Refused {
                            code: "not_found",
                            reason: "no matching NPC in scene".into(),
                        };
                    };
                    id
                }
            };
            if play.target != npc_id {
                let prev = play.target;
                play.target_id(npc_id);
                if let Some(vm) = crate::modhost::api::broker::current_dispatch_vm() {
                    crate::modhost::api::window_takeover::note_retarget(vm, prev, npc_id);
                }
            }
            let still_valid = play.target == npc_id
                && play
                    .entities
                    .slots
                    .iter()
                    .flatten()
                    .any(|e| e.id == npc_id && talk_target_matches(play, e, *kind));
            if !still_valid {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: "target is no longer a valid NPC".into(),
                };
            }
            let target_flags = play
                .entities
                .slots
                .iter()
                .flatten()
                .find(|e| e.id == npc_id)
                .and_then(|e| e.creature.as_ref())
                .map_or(0, |c| c.npc_flags);
            if let Some(vm) = crate::modhost::api::broker::current_dispatch_vm() {
                use crate::modhost::api::window_takeover::{self, TakeoverKind};
                if (*kind == TalkKind::Merchant
                    || (*kind == TalkKind::AnyFriendly && target_flags & 1 != 0))
                    && window_takeover::arm_pending_open(TakeoverKind::Merchant, vm, npc_id)
                {
                    crate::modhost::api::broker::note_dispatch_claim(TakeoverKind::Merchant);
                }
                if (*kind == TalkKind::Bank
                    || (*kind == TalkKind::AnyFriendly && target_flags & 2 != 0))
                    && window_takeover::arm_pending_open(TakeoverKind::Bank, vm, npc_id)
                {
                    crate::modhost::api::broker::note_dispatch_claim(TakeoverKind::Bank);
                }
            }
            {
                let op = if target_flags & 1 != 0 {
                    0x004C
                } else if target_flags & 2 != 0 {
                    0x124D
                } else if target_flags & 8 != 0 {
                    0x0061
                } else {
                    0x0004
                };
                tlog!(
                    "takeover: mod talk -> npc {npc_id:#x}, npc_flags {target_flags:#04x}, opcode {op:#06x} (the game's own interact path)"
                );
            }
            play.interact_with_target();
            DispatchOutcome::AwaitingServer {
                matcher: crate::modhost::api::broker::ServerMatcher::Talk {
                    npc_id,
                    kind: *kind,
                },
                detail: Some(serde_json::json!({ "entity_id": npc_id })),
            }
        }

        ActionKind::Attack { on } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot toggle attack right now".into(),
                };
            }
            let want_on = match on {
                Some(b) => *b,
                None => !play.auto_attack,
            };
            if !want_on {
                play.auto_attack = false;
                play.attack_release();
                return DispatchOutcome::Completed { detail: None };
            }
            let Some(ent) = play
                .entities
                .slots
                .iter()
                .flatten()
                .find(|e| e.id == play.target && play.in_scene(e))
            else {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "no valid target to attack".into(),
                };
            };
            if Some(ent.id) == play.self_id32()
                || (ent.p18 & 2 != 0)
                || ent
                    .creature
                    .as_ref()
                    .is_none_or(|c| (c.npc_flags & 0x80) != 0)
            {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "current target cannot be attacked".into(),
                };
            }
            play.attack_press();
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::Cast(lookup) => {
            if play.is_dead() || !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot cast right now".into(),
                };
            }
            if play.control_client().casting {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "already casting".into(),
                };
            }
            let Some(ability) = lookup_ability(play, lookup).cloned() else {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: "ability not found in spellbook".into(),
                };
            };
            if ability.valid == 0 || ability.slot < 0 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "ability is not memorized".into(),
                };
            }
            if ability.lockout > 0 {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "ability is on cooldown".into(),
                };
            }
            if ability.power_cost > 0 && (play.stats.stat[9] as i64) < ability.power_cost {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "insufficient power".into(),
                };
            }
            if matches!(ability.scope, 1 | 4) {
                let Some(ent) = play
                    .entities
                    .slots
                    .iter()
                    .flatten()
                    .find(|e| e.id == play.target && play.in_scene(e))
                else {
                    return DispatchOutcome::Refused {
                        code: "not_ready",
                        reason: "ability requires a target in scene".into(),
                    };
                };
                if ability.scope == 4 && (ent.p18 & 2) == 0 {
                    return DispatchOutcome::Refused {
                        code: "not_ready",
                        reason: "ability requires a corpse target".into(),
                    };
                }
                if ability.range > 0.0
                    && let Some((self_pos, _)) = play.self_at
                {
                    let d2 = ee_dist_sq(self_pos, ent.actor_pos);
                    let max_d2 = ee::mul(ability.range, ability.range);
                    if ee::lt(max_d2, d2) {
                        return DispatchOutcome::Refused {
                            code: "not_ready",
                            reason: "target is out of range".into(),
                        };
                    }
                }
            } else if ability.scope == 3 && play.pet_id == u32::MAX {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "ability requires an active pet".into(),
                };
            }
            play.send_0032(ability.id);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::UseHotbar { bar, slot } => {
            if play.is_dead()
                || !matches!(play.mode, 0 | 38)
                || play.typing.is_some()
                || play.map.open
            {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot use hotbar right now".into(),
                };
            }
            if *bar >= play.ability_bars() as usize {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: format!("hotbar {} is not available", bar + 1),
                };
            }
            let menu_idx = [0usize, 1, 4, 5][*bar];
            let entry = play
                .hud_menus
                .defs
                .get(menu_idx)
                .and_then(|d| d.entries.get(*slot))
                .copied()
                .filter(|e| e.msg != 0 && e.id >= 0 && e.icon2 != -1);
            let Some(entry) = entry else {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: "hotbar slot is empty".into(),
                };
            };
            if *bar < 2 {
                play.bar_slot_key(*bar, *slot);
            } else {
                play.hud_menus.menus[menu_idx].sel = *slot as i32;
                play.use_hud_entry(entry.msg, entry.id);
            }
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::Chat { text } | ActionKind::Command { text } => {
            if crate::modhost::ui::gesture::is_forbidden_report_text(text) {
                return DispatchOutcome::Refused {
                    code: "permission_denied",
                    reason: "synthetic report routes (/bug, #bug, /feature, #feature) are forbidden".into(),
                };
            }
            play.chat_line(text);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::Autorun { on } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot toggle autorun right now".into(),
                };
            }
            let want = match on {
                Some(b) => *b,
                None => !play.autorun,
            };
            if play.autorun != want {
                play.toggle_autorun();
            }
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::Follow { target_id } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot follow right now".into(),
                };
            }
            if let Some(id) = target_id {
                if Some(*id) == play.self_id32() {
                    return DispatchOutcome::Refused {
                        code: "invalid_argument",
                        reason: "cannot follow yourself".into(),
                    };
                }
                let exists = play
                    .entities
                    .slots
                    .iter()
                    .flatten()
                    .any(|e| e.id == *id && play.in_scene(e));
                if !exists {
                    return DispatchOutcome::Refused {
                        code: "not_found",
                        reason: format!("entity {id} is not in scene"),
                    };
                }
                if play.target != *id {
                    play.target_id(*id);
                }
                if play.following && play.follow_id == *id {
                    return DispatchOutcome::Completed { detail: None };
                }
                play.following = false;
                play.do_action(0x0B0E_0007, 0);
                if !play.following {
                    return DispatchOutcome::Refused {
                        code: "not_ready",
                        reason: "target cannot be followed".into(),
                    };
                }
            } else if play.following {
                // `follow(nil)` only stops a follow: the game's toggle turns it off
                play.do_action(0x0B0E_0007, 0);
            }
            // nothing followed: `follow(nil)` does nothing (never the toggle, which would follow the target)
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::SetWaypoint { vm, addon, world, x, z, label, keep } => {
            if !crate::settings::map() {
                return DispatchOutcome::Refused {
                    code: "unavailable",
                    reason: "Map is turned off".into(),
                };
            }
            if let Err((code, reason)) = play.map.api_validate_waypoint(*world, play.world_id(), [*x, *z]) {
                return DispatchOutcome::Refused { code, reason: reason.into() };
            }
            play.map.api_set_waypoint(*world, Some([*x, *z]));
            crate::modhost::api::map_waypoint::placed(*vm, addon, *world, [*x, *z], label.clone(), *keep);
            DispatchOutcome::Completed {
                detail: Some(serde_json::json!({"world_id": world, "x": x, "z": z})),
            }
        }
        ActionKind::ClearWaypoint { vm } => {
            if !crate::settings::map() {
                return DispatchOutcome::Refused {
                    code: "unavailable",
                    reason: "Map is turned off".into(),
                };
            }
            play.map.api_load_waypoints();
            match crate::modhost::api::map_waypoint::owned_by(*vm, |world| play.map.waypoint(world)) {
                Some(world) => {
                    play.map.api_set_waypoint(world, None);
                    crate::modhost::api::map_waypoint::cleared(world);
                    DispatchOutcome::Completed {
                        detail: Some(serde_json::json!({"world_id": world})),
                    }
                }
                None => DispatchOutcome::Refused {
                    code: "busy",
                    reason: "the waypoint is not this mod's: the player or another mod moved it, or it was reached"
                        .into(),
                },
            }
        }
        ActionKind::Stop => {
            play.auto_attack = false;
            play.attack_release();
            if play.autorun {
                play.toggle_autorun();
            }
            if play.following {
                play.following = false;
                play.follow_id = u32::MAX;
            }
            play.cast_window = (0, 0);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::OpenWindow { kind, arg } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: format!("cannot open window while in mode {}", play.mode),
                };
            }
            match kind.as_str() {
                "summary" | "trainer" | "skills" => {
                    play.trainer_open = true;
                    trainer_opened_by_host();
                    play.mode = 12;
                }
                "map" => {
                    if !crate::settings::map() {
                        return DispatchOutcome::Refused {
                            code: "unsupported",
                            reason: "map is disabled in settings".into(),
                        };
                    }
                    if !world_map::open_for_mod(play) {
                        play.map.show();
                    }
                }
                "abilities" | "spellbook" => play.start_actions(vec![(0x0801_0000, 0)]),
                "quests" => play.start_actions(vec![(0x0B0A_0000, 0)]),
                "mastery" => play.start_actions(vec![(0x0208_0000, 0)]),
                "factions" => play.start_actions(vec![(0xAA00_0001, 0)]),
                "options" => {
                    if play.start.is_none() || !play.hud_ready() {
                        return DispatchOutcome::Refused {
                            code: "not_ready",
                            reason: "options UI assets not loaded".into(),
                        };
                    }
                    play.start_actions(vec![(0x0B0D_0002, 0)]);
                }
                "friends" | "buddies" => play.start_actions(vec![(0x0B05_0000, 0)]),
                "ignore" => play.start_actions(vec![(0x0B05_3000, 0)]),
                "guild" => {
                    if !play.guild.in_guild {
                        return DispatchOutcome::Refused {
                            code: "not_ready",
                            reason: "character is not in a guild".into(),
                        };
                    }
                    play.do_action(0x0B05_1001, 0);
                }
                "mail" => play.start_actions(vec![(0x0B0B_0002, 0)]),
                "mail_compose" => play.start_actions(vec![(0x0B0B_0000, 0)]),
                "tell" => play.start_actions(vec![(0x0B0D_0000, 0)]),
                "reply" => play.start_actions(vec![(0x0B0D_0001, 0)]),
                "auction" | "auction_browse" | "auction_search" => {
                    if !crate::live::features().auction(play.dump.bank.p78cc) {
                        return DispatchOutcome::Refused {
                            code: "not_ready",
                            reason: "auction is not offered by the current server or bank".into(),
                        };
                    }
                    play.do_action(0xA801_0000, 0);
                }
                // the two Support windows (Request Help, Help Status) open when the player picks them; only the report
                // routes (`window_actions::report_command`, 0x0B0B_1000..) are refused, and they never run from here
                "support" => play.start_actions(vec![(0x0B0B_1000, 0)]),
                "support_inbox" => play.start_actions(vec![(0x0B0B_1001, 0)]),
                "recipes" => play.start_actions(vec![(0xA701_0000, *arg)]),
                "experiment" => play.start_actions(vec![(0xA702_0000, 0)]),
                "who" => play.do_action(0x0B03_0004, 0),
                "search" => {
                    if !crate::s2::get().player_search {
                        return DispatchOutcome::Refused {
                            code: "unsupported",
                            reason: "server does not offer player search".into(),
                        };
                    }
                    play.do_action(0xFF00_0001, 0);
                }
                "start" | "menu" => {
                    if play.start.is_none() {
                        return DispatchOutcome::Refused {
                            code: "not_ready",
                            reason: "start menu UI assets not loaded".into(),
                        };
                    }
                    play.open_start_menu(true);
                }
                "inventory" | "bags" => {
                    if play.start.is_none() {
                        return DispatchOutcome::Refused {
                            code: "not_ready",
                            reason: "start menu UI assets not loaded".into(),
                        };
                    }
                    play.open_start_menu(true);
                    play.start_key(13, true);
                    play.start_key(13, false);
                }
                _ => {
                    return DispatchOutcome::Refused {
                        code: "invalid_argument",
                        reason: format!("unknown window kind '{kind}'"),
                    };
                }
            }
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::WeaponSet { set } => {
            if !play.gear.on {
                return DispatchOutcome::Refused {
                    code: "unsupported",
                    reason: "server has not enabled weapon sets".into(),
                };
            }
            if *set != crate::gear::BARE_HANDS && play.gear.empty(*set) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: format!("weapon set {} is empty", set + 1),
                };
            }
            if !play.host_use_weapon_set(*set) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot switch weapon set right now".into(),
                };
            }
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::PrepareWeaponSet { set, name } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot prepare weapon set right now".into(),
                };
            }
            if !play.gear.on {
                return DispatchOutcome::Refused {
                    code: "unsupported",
                    reason: "server has not enabled weapon sets".into(),
                };
            }
            let has_preparable = play
                .dump
                .inventory
                .items
                .iter()
                .any(|it| it.equip_slot >= 0 && crate::gear::preparable(it.item.wear_slot));
            if !has_preparable {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "no preparable weapon is currently equipped".into(),
                };
            }
            play.item_outs(vec![crate::itemmenu::ItemOut::GearSet(*set, name.clone())]);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::AssignAbility { slot, ability } => {
            if play.is_dead() {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot assign abilities while dead".into(),
                };
            }
            if *slot >= 10 && play.ability_bars() <= 2 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "extended ability bars are not active".into(),
                };
            }
            let Some(found) = lookup_ability(play, ability).cloned() else {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: "ability not found in spellbook".into(),
                };
            };
            // The Abilities page's Memorize (`SpellBook::popup_message`): an ability on a slot already is refused
            // (the 0x0033 would toggle it off), one the character has not learned (`p14`, set by 0x00FD) is
            // refused; any other goes onto the slot. `valid` is "on a slot", not "may be memorized".
            if found.valid != 0 && found.slot >= 0 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "ability is already memorized".into(),
                };
            }
            if found.valid == 0 && found.p14 == 0 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "ability is not learned".into(),
                };
            }
            play.book_actions(vec![crate::spellbook::Out::Send0033(
                found.display_index,
                *slot,
            )]);
            DispatchOutcome::AwaitingServer {
                matcher: ServerMatcher::AbilitySlot {
                    slot: *slot as u8,
                    index: found.display_index as u8,
                },
                detail: None,
            }
        }
        ActionKind::UnmemorizeAbility { slot, ability } => {
            if play.is_dead() {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot unmemorize abilities while dead".into(),
                };
            }
            let found = if let Some(target_slot) = slot {
                play.abilities
                    .values()
                    .find(|a| a.valid != 0 && a.slot == *target_slot)
                    .cloned()
            } else if let Some(lookup) = ability {
                lookup_ability(play, lookup)
                    .filter(|a| a.valid != 0 && a.slot >= 0)
                    .cloned()
            } else {
                None
            };
            let Some(found) = found else {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "ability or slot is not memorized".into(),
                };
            };
            play.book_actions(vec![crate::spellbook::Out::Send0033(
                found.display_index,
                found.slot,
            )]);
            DispatchOutcome::AwaitingServer {
                matcher: ServerMatcher::AbilitySlot {
                    slot: found.slot as u8,
                    index: found.display_index as u8,
                },
                detail: None,
            }
        }
        ActionKind::UnmemorizeAll => {
            if play.is_dead() {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot clear the ability bar while dead".into(),
                };
            }
            if !play.abilities.values().any(|a| a.slot >= 0) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "no abilities are memorized".into(),
                };
            }
            play.book_actions(vec![crate::spellbook::Out::Send00FE]);
            DispatchOutcome::AwaitingServer {
                matcher: ServerMatcher::AbilityClearBar,
                detail: None,
            }
        }
        ActionKind::ArrangeAbility { from, to } => {
            if play.is_dead() {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot rearrange abilities while dead".into(),
                };
            }
            let Some(from_ab) = lookup_ability(play, from).cloned() else {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: "source ability not found in spellbook".into(),
                };
            };
            let Some(to_ab) = lookup_ability(play, to).cloned() else {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: "destination ability not found in spellbook".into(),
                };
            };
            if from_ab.display_index == to_ab.display_index {
                return DispatchOutcome::Refused {
                    code: "invalid_argument",
                    reason: "source and destination abilities must differ".into(),
                };
            }
            play.book_actions(vec![crate::spellbook::Out::Send003A(
                from_ab.display_index,
                to_ab.display_index,
            )]);
            DispatchOutcome::AwaitingServer {
                matcher: ServerMatcher::AbilityMoveIndex {
                    from: from_ab.display_index as u8,
                    to: to_ab.display_index as u8,
                },
                detail: None,
            }
        }
        ActionKind::UseItem { item } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38 | 13) || play.waiting {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot use inventory items right now".into(),
                };
            }
            if !crate::modhost::api::items::is_handle_fresh(item) {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item handle is stale or item moved".into(),
                };
            }
            let Some((slot_idx, it)) = play
                .dump
                .inventory
                .items
                .iter()
                .enumerate()
                .find(|(_, it)| it.inv_index == item.inv_index)
            else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item is no longer in inventory".into(),
                };
            };
            let pl = &play.dump.player;
            if !crate::inventory::can_use(it, pl.class, pl.race, pl.level) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: cannot_use_reason(it, pl),
                };
            }
            play.use_item(slot_idx as i32, 0);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::Equip { item } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38 | 13) || play.waiting {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot equip items right now".into(),
                };
            }
            if !crate::modhost::api::items::is_handle_fresh(item) {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item handle is stale or item moved".into(),
                };
            }
            let Some((slot_idx, it)) = play
                .dump
                .inventory
                .items
                .iter()
                .enumerate()
                .find(|(_, it)| it.inv_index == item.inv_index)
            else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item is no longer in inventory".into(),
                };
            };
            if it.item.wear_slot < 0 {
                return DispatchOutcome::Refused {
                    code: "invalid_argument",
                    reason: "item is not equippable".into(),
                };
            }
            let pl = &play.dump.player;
            if !crate::inventory::can_use(it, pl.class, pl.race, pl.level) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: cannot_use_reason(it, pl),
                };
            }
            play.use_item(slot_idx as i32, 0);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::SwapItems { a, b } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38 | 13) || play.waiting {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot swap inventory items right now".into(),
                };
            }
            if !crate::modhost::api::items::is_handle_fresh(a)
                || !crate::modhost::api::items::is_handle_fresh(b)
            {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item handle is stale or item moved".into(),
                };
            }
            let Some((ia, ita)) = play
                .dump
                .inventory
                .items
                .iter()
                .enumerate()
                .find(|(_, it)| it.inv_index == a.inv_index)
            else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "first item is no longer in inventory".into(),
                };
            };
            let Some((ib, itb)) = play
                .dump
                .inventory
                .items
                .iter()
                .enumerate()
                .find(|(_, it)| it.inv_index == b.inv_index)
            else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "second item is no longer in inventory".into(),
                };
            };
            if ita.equip_slot >= 0 || itb.equip_slot >= 0 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot swap equipped items".into(),
                };
            }
            play.item_outs(vec![crate::itemmenu::ItemOut::Swap(ia as i32, ib as i32)]);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::QuickSlot { item, slot } => {
            if play.is_dead() || !matches!(play.mode, 0 | 38 | 13) || play.waiting {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot assign quick slot right now".into(),
                };
            }
            if !crate::modhost::api::items::is_handle_fresh(item) {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item handle is stale or item moved".into(),
                };
            }
            let Some((idx, it)) = play
                .dump
                .inventory
                .items
                .iter()
                .enumerate()
                .find(|(_, it)| it.inv_index == item.inv_index)
            else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item is no longer in inventory".into(),
                };
            };
            let fits = if play.gear.on {
                (it.item.p4c == 2 && *slot < 2) || (it.item.p4c == 7 && (2..4).contains(slot))
            } else {
                (it.item.p4c == 2 && *slot < 2)
                    || (it.item.p4c == 7 && *slot == 2)
                    || (crate::inventory::fits_slot3(it) && *slot == 3)
            };
            if !fits {
                return DispatchOutcome::Refused {
                    code: "invalid_argument",
                    reason: format!("item does not fit quick slot {}", *slot + 1),
                };
            }
            play.item_outs(vec![crate::itemmenu::ItemOut::QuickSlot(
                idx as i32,
                *slot as i32,
            )]);
            DispatchOutcome::Completed { detail: None }
        }
        ActionKind::Loot {
            item,
            count,
            identity,
        } => {
            if !loot_session_open(play) {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "corpse window is not open".into(),
                };
            }
            if crate::modhost::api::broker::is_master_loot_active() {
                return DispatchOutcome::Refused {
                    code: "permission_denied",
                    reason: "corpse is under master loot rules".into(),
                };
            }
            if LOOT_BUSY.with(|b| b.get()) || PENDING_NPCW_TX.with(|p| p.borrow().is_some()) {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "loot transaction already pending".into(),
                };
            }
            crate::modhost::api::core::flush_deferred();
            let resolved_storage;
            let item = if crate::modhost::api::items::is_handle_fresh(item) {
                item
            } else if let Some(fresh) = identity.as_ref().and_then(|id| {
                crate::modhost::api::items::re_resolve_loot_handle(id, *count)
            }) {
                resolved_storage = fresh;
                &resolved_storage
            } else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "loot handle is stale or corpse changed".into(),
                };
            };
            let Some(corpse) = play.npcw.corpse.as_ref() else {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "corpse window is not open".into(),
                };
            };
            let Some(it) = corpse.items.iter().find(|it| it.inv_index == item.inv_index) else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item is no longer on corpse".into(),
                };
            };
            let n = count.unwrap_or(it.quantity);
            if n < 1 || n > it.quantity {
                return DispatchOutcome::Refused {
                    code: "invalid_argument",
                    reason: format!("invalid loot count {n} (stack has {})", it.quantity),
                };
            }
            if !has_list_room(&play.dump.inventory, it, n, crate::inventory::pack_cap()) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "inventory is full".into(),
                };
            }
            PENDING_NPCW_TX.with(|p| {
                *p.borrow_mut() = Some(PendingNpcwTx::LootOne {
                    key: it.inv_index,
                    count: n as i32,
                });
            });
            DispatchOutcome::Staged {
                matcher: ServerMatcher::LootOne {
                    key: it.inv_index,
                    item_id: it.item.id,
                    qty_before: it.quantity,
                    count: n,
                },
                detail: Some(serde_json::json!({"count": n})),
            }
        }
        ActionKind::LootAll => {
            if !loot_session_open(play) {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "corpse window is not open".into(),
                };
            }
            if crate::modhost::api::broker::is_master_loot_active() {
                return DispatchOutcome::Refused {
                    code: "permission_denied",
                    reason: "corpse is under master loot rules".into(),
                };
            }
            if LOOT_BUSY.with(|b| b.get()) || PENDING_NPCW_TX.with(|p| p.borrow().is_some()) {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "loot transaction already pending".into(),
                };
            }
            let Some(corpse) = play.npcw.corpse.as_ref() else {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "corpse window is not open".into(),
                };
            };
            if corpse.items.is_empty() {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: "corpse has no items to loot".into(),
                };
            }
            let item_ids: Vec<i64> = corpse
                .items
                .iter()
                .filter(|it| it.quantity > 0)
                .map(|it| it.item.id)
                .collect();
            PENDING_NPCW_TX.with(|p| {
                *p.borrow_mut() = Some(PendingNpcwTx::LootAll);
            });
            DispatchOutcome::Staged {
                matcher: ServerMatcher::LootAll { item_ids },
                detail: None,
            }
        }
        ActionKind::ReadyCheckAnswer { id, ready } => {
            match super::super::raidplay::held::answer_ready(play, *id, *ready) {
                Ok(()) => DispatchOutcome::Completed {
                    detail: Some(serde_json::json!({"id": id, "ready": ready, "sent": true})),
                },
                Err((code, reason)) => DispatchOutcome::Refused { code, reason },
            }
        }
        ActionKind::LootRoll { id, choice } => {
            let c = match *choice {
                1 => net::raid::Choice::Need,
                2 => net::raid::Choice::Greed,
                _ => net::raid::Choice::Pass,
            };
            match super::super::raidplay::held::answer_roll(play, *id, c) {
                Ok(()) => {
                    let choice_name = match c {
                        net::raid::Choice::Need => "need",
                        net::raid::Choice::Greed => "greed",
                        net::raid::Choice::Pass => "pass",
                    };
                    DispatchOutcome::Completed {
                        detail: Some(serde_json::json!({"id": id, "choice": choice_name, "sent": true})),
                    }
                }
                Err((code, reason)) => DispatchOutcome::Refused { code, reason },
            }
        }
        ActionKind::LootAssign { item, member_id } => {
            if !loot_session_open(play) {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "corpse window is not open".into(),
                };
            }
            let Some(ml) = crate::modhost::api::raid::master_loot_detail() else {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "corpse is not under master loot rules".into(),
                };
            };
            if LOOT_BUSY.with(|b| b.get()) || PENDING_NPCW_TX.with(|p| p.borrow().is_some()) {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "loot transaction already pending".into(),
                };
            }
            crate::modhost::api::core::flush_deferred();
            if !crate::modhost::api::items::is_handle_fresh(item) {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "loot handle is stale or corpse changed".into(),
                };
            }
            let Some(corpse) = play.npcw.corpse.as_ref() else {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "corpse window is not open".into(),
                };
            };
            let Some(it) = corpse.items.iter().find(|it| it.inv_index == item.inv_index) else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item is no longer on corpse".into(),
                };
            };
            if !ml.members.iter().any(|(id, _)| *id == *member_id) {
                return DispatchOutcome::Refused {
                    code: "not_found",
                    reason: format!("member {member_id} is not eligible for master loot on this corpse"),
                };
            }
            // the game's own window asks "Assign <item> to <name>?" first, so the client does (`play/windows.rs`)
            let member = ml.members.iter().find(|(id, _)| *id == *member_id).map(|(_, n)| n.clone()).unwrap_or_default();
            windows::loot_assign_question(play, it.inv_index, &it.item.name, *member_id, &member)
        }
        ActionKind::LootAbandon { item } => {
            if !loot_session_open(play) {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "corpse window is not open".into(),
                };
            }
            if crate::modhost::api::raid::master_loot_detail().is_none() {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "corpse is not under master loot rules".into(),
                };
            }
            if LOOT_BUSY.with(|b| b.get()) || PENDING_NPCW_TX.with(|p| p.borrow().is_some()) {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "loot transaction already pending".into(),
                };
            }
            if let Some(spec) = item {
                crate::modhost::api::core::flush_deferred();
                if !crate::modhost::api::items::is_handle_fresh(spec) {
                    return DispatchOutcome::Refused {
                        code: "stale_handle",
                        reason: "loot handle is stale or corpse changed".into(),
                    };
                }
                let Some(corpse) = play.npcw.corpse.as_ref() else {
                    return DispatchOutcome::Refused {
                        code: "window_closed",
                        reason: "corpse window is not open".into(),
                    };
                };
                if !corpse.items.iter().any(|it| it.inv_index == spec.inv_index) {
                    return DispatchOutcome::Refused {
                        code: "stale_handle",
                        reason: "item is no longer on corpse".into(),
                    };
                }
            }
            // the game's own window asks before abandoning, so the client does (`play/windows.rs`)
            windows::loot_abandon_question(play)
        }
        ActionKind::Buy { ware, count } => {
            if !merchant_session_open(play) {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "merchant window is not open".into(),
                };
            }
            if play.npcw.shop.pending || PENDING_NPCW_TX.with(|p| p.borrow().is_some()) {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "merchant transaction already pending".into(),
                };
            }
            if !crate::modhost::api::items::is_handle_fresh(ware) {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "merchant ware handle is stale".into(),
                };
            }
            let Some((_, it)) = play
                .npcw
                .shop
                .wares
                .items
                .iter()
                .enumerate()
                .find(|(_, it)| it.inv_index == ware.inv_index)
            else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "ware is no longer offered by merchant".into(),
                };
            };
            if it.item.max_stack == 0 && *count > 1 {
                return DispatchOutcome::Refused {
                    code: "invalid_argument",
                    reason: "non-stackable ware cannot be bought in quantity > 1".into(),
                };
            }
            if it.item.max_stack > 0 && *count > it.item.max_stack {
                return DispatchOutcome::Refused {
                    code: "invalid_argument",
                    reason: format!("count exceeds max stack ({})", it.item.max_stack),
                };
            }
            let unit_price = crate::merchant::merchant_price(it, play.npcw.shop.buy_rate) as i64;
            let total_price = unit_price.saturating_mul(*count);
            if total_price > play.dump.player.p34 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "not enough tunar".into(),
                };
            }
            if !has_list_room(&play.dump.inventory, it, *count, crate::inventory::pack_cap()) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "inventory is full".into(),
                };
            }
            let qty_before: i64 = play
                .dump
                .inventory
                .items
                .iter()
                .filter(|inv_it| inv_it.item.id == it.item.id)
                .map(|inv_it| inv_it.quantity)
                .sum();
            PENDING_NPCW_TX.with(|p| {
                *p.borrow_mut() = Some(PendingNpcwTx::Buy {
                    ware_key: it.inv_index,
                    count: *count as i32,
                });
            });
            DispatchOutcome::Staged {
                matcher: ServerMatcher::MerchantBuy {
                    item_id: it.item.id,
                    qty_before,
                    count: *count,
                },
                detail: Some(serde_json::json!({"count": count, "total_price": total_price})),
            }
        }
        ActionKind::Sell { item, count } => {
            if !merchant_session_open(play) {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "merchant window is not open".into(),
                };
            }
            if play.npcw.shop.pending || PENDING_NPCW_TX.with(|p| p.borrow().is_some()) {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "merchant transaction already pending".into(),
                };
            }
            if !crate::modhost::api::items::is_handle_fresh(item) {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item handle is stale or item moved".into(),
                };
            }
            let Some(it) = play
                .dump
                .inventory
                .items
                .iter()
                .find(|it| it.inv_index == item.inv_index)
            else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item is no longer in inventory".into(),
                };
            };
            if it.equip_slot >= 0 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot sell an equipped item".into(),
                };
            }
            if *count < 1 || *count > it.quantity {
                return DispatchOutcome::Refused {
                    code: "invalid_argument",
                    reason: format!("sell count {} exceeds stack size {}", count, it.quantity),
                };
            }
            // where the game's own window asks before it sells (quick slot, no-trade, not a misc item), so does the
            // client: the question goes to the player and only their Yes sells (`windows::sell_question`)
            if let Some(asked) = windows::sell_question(play, it.inv_index, *count) {
                return asked;
            }
            let unit_price = crate::merchant::sell_price(it, play.npcw.shop.sell_rate) as i64;
            let total_price = unit_price.saturating_mul(*count);
            PENDING_NPCW_TX.with(|p| {
                *p.borrow_mut() = Some(PendingNpcwTx::Sell {
                    item_key: it.inv_index,
                    count: *count as i32,
                });
            });
            DispatchOutcome::Staged {
                matcher: ServerMatcher::MerchantSell {
                    key: it.inv_index,
                    qty_before: it.quantity,
                    count: *count,
                },
                detail: Some(serde_json::json!({"count": count, "total_price": total_price})),
            }
        }
        ActionKind::BankMove {
            from_bank,
            item,
            count,
        } => {
            if !bank_session_open(play) {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "bank window is not open".into(),
                };
            }
            if play.bank.state != 0 || PENDING_BANK_TX.with(|b| b.borrow().is_some()) {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "bank transaction already pending".into(),
                };
            }
            if !crate::modhost::api::items::is_handle_fresh(item) {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item handle is stale or item moved".into(),
                };
            }
            let src_list = if *from_bank {
                &play.dump.bank.items
            } else {
                &play.dump.inventory
            };
            let Some(it) = src_list.items.iter().find(|it| it.inv_index == item.inv_index) else {
                return DispatchOutcome::Refused {
                    code: "stale_handle",
                    reason: "item is no longer in source container".into(),
                };
            };
            if it.equip_slot >= 0 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "cannot deposit an equipped item".into(),
                };
            }
            if *count < 1 || *count > it.quantity {
                return DispatchOutcome::Refused {
                    code: "invalid_argument",
                    reason: format!("bank move count {} exceeds stack size {}", count, it.quantity),
                };
            }
            let (dst_list, cap) = if *from_bank {
                (&play.dump.inventory, crate::inventory::pack_cap())
            } else {
                (&play.dump.bank.items, crate::inventory::bank_cap())
            };
            if !has_list_room(dst_list, it, *count, cap) {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: if *from_bank {
                        "inventory is full".into()
                    } else {
                        "bank is full".into()
                    },
                };
            }
            PENDING_BANK_TX.with(|b| {
                *b.borrow_mut() = Some(PendingBankTx::Move {
                    from_bank: *from_bank,
                    item_key: it.inv_index,
                    count: *count as i32,
                });
            });
            DispatchOutcome::Staged {
                matcher: ServerMatcher::BankMove {
                    from_bank: *from_bank,
                    key: it.inv_index,
                    item_id: it.item.id,
                    qty_before: it.quantity,
                    count: *count,
                },
                detail: Some(serde_json::json!({"from_bank": from_bank, "count": count})),
            }
        }
        ActionKind::BankMoney { dir, amount } => {
            if !bank_session_open(play) {
                return DispatchOutcome::Refused {
                    code: "window_closed",
                    reason: "bank window is not open".into(),
                };
            }
            if play.bank.state != 0 || PENDING_BANK_TX.with(|b| b.borrow().is_some()) {
                return DispatchOutcome::Refused {
                    code: "busy",
                    reason: "bank transaction already pending".into(),
                };
            }
            if *dir == 1 && *amount > play.dump.player.p34 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "not enough carried tunar to deposit".into(),
                };
            }
            if *dir == 2 && *amount > play.dump.player.p38 {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "not enough bank tunar to withdraw".into(),
                };
            }
            PENDING_BANK_TX.with(|b| {
                *b.borrow_mut() = Some(PendingBankTx::Money {
                    dir: *dir,
                    amount: *amount as i32,
                });
            });
            DispatchOutcome::Staged {
                matcher: ServerMatcher::BankMoney {
                    dir: *dir,
                    bank_before: play.dump.player.p38,
                    amount: *amount,
                },
                detail: Some(serde_json::json!({"dir": if *dir == 1 { "deposit" } else { "withdraw" }, "amount": amount})),
            }
        }
        ActionKind::Camera {
            mode,
            heading,
            pitch,
            distance,
        } => {
            if !matches!(play.mode, 0 | 38) || play.is_dead() {
                return DispatchOutcome::Refused {
                    code: "not_ready",
                    reason: "camera cannot change in current state".into(),
                };
            }
            PENDING_CAMERA.with(|c| {
                c.set(Some(PendingCameraReq {
                    mode: *mode,
                    heading: *heading,
                    pitch: *pitch,
                    distance: *distance,
                }));
            });
            DispatchOutcome::Staged {
                matcher: ServerMatcher::Camera,
                detail: None,
            }
        }
        ActionKind::Frame(action) => capture::frames::dispatch(play, action),
        ActionKind::A1(action) => windows::dispatch(play, action),
        ActionKind::A6(action) => start_chat::dispatch(play, action),
        ActionKind::A8(action) => craft::dispatch(play, action),
        ActionKind::A11(action) => merc_dye_fishing::dispatch(play, action),
        ActionKind::A10(action) => mail_auction::dispatch(play, action),
        ActionKind::A7(action) => social::dispatch(play, action),
        ActionKind::A9(action) => trade::dispatch(play, action),
        ActionKind::A5(action) => capture::character::dispatch(play, action),
        ActionKind::DropQuest { .. }
        | ActionKind::MasteryShare { .. }
        | ActionKind::MasteryBrowse { .. }
        | ActionKind::MasteryBuy { .. }
        | ActionKind::MasteryRefund { .. }
        | ActionKind::CloseWindow { .. }
        | ActionKind::SelectRow { .. }
        | ActionKind::ActivateRow { .. }
        | ActionKind::DialogAnswer { .. }
        | ActionKind::InputText { .. }
        | ActionKind::MenuCommand { .. } => dispatch_window_action(play, kind),
    }
}

/// Window and quest actions, dispatched through the native key, edit, class-mastery and
/// quest-journal paths. Windows are revalidated against the live window list (key, incarnation,
/// row/dialog signature) and must hold the input focus; no packet is built here except the
/// game's own `Quests::send_remove` and `Part::{select,browse,send02,send03}` requests.
#[cfg(desktop)]
pub(super) fn dispatch_window_action(
    play: &mut Play,
    kind: &crate::modhost::api::broker::ActionKind,
) -> crate::modhost::api::broker::DispatchOutcome {
    use crate::modhost::api::broker::{ActionKind, DispatchOutcome, WinTarget};
    use crate::modhost::api::window_actions::{report_guard, signature};
    use serde_json::{Value as Json, json};
    let refuse = |code: &'static str, reason: &str| DispatchOutcome::Refused { code, reason: reason.to_string() };
    let keys_sent = |n: usize| DispatchOutcome::Completed { detail: Some(json!({"keys": n, "via": "native key presses"})) };
    // the report confirmation and editor never take synthetic input, whatever the mode says
    let report_owned = (play.mode == 14 && play.mbox.p2 == 0xB0B_1002)
        || (play.mode == 2 && play.edit.purpose == 0xB0B_1002)
        || matches!(play.mode, 31 | 32);
    let window_op = !matches!(
        kind,
        ActionKind::DropQuest { .. }
            | ActionKind::MasteryShare { .. }
            | ActionKind::MasteryBrowse { .. }
            | ActionKind::MasteryBuy { .. }
            | ActionKind::MasteryRefund { .. }
    );
    if report_owned && window_op {
        return refuse("permission_denied", "the report window does not take synthetic input");
    }
    // the live window: same key, same incarnation, same rows, holding the focus
    let live = |play: &Play, win: &WinTarget| -> std::result::Result<Json, DispatchOutcome> {
        if !win.key.starts_with("mode:") || win.key.starts_with("mode:other") {
            return Err(refuse("unsupported", "only mode windows take window actions"));
        }
        let state = capture::quests::windows_json(play);
        let Some(w) = state["windows"]
            .as_array()
            .and_then(|l| l.iter().find(|w| w["_key"].as_str() == Some(win.key.as_str())))
            .cloned()
        else {
            return Err(refuse("stale_handle", "the window is closed"));
        };
        let version = crate::modhost::api::core::CORE.with(|c| c.borrow().window_versions.get(&win.key).copied());
        if version != Some(win.incarnation) || signature(&w) != win.sig {
            return Err(refuse("stale_handle", "the window changed since the handle was taken"));
        }
        if w["focused"] != true {
            return Err(refuse("busy", "the window does not hold the input focus"));
        }
        if !play.key_queue.is_empty() || play.held.is_some() {
            return Err(refuse("busy", "an earlier key sequence is still being delivered"));
        }
        Ok(w)
    };
    // Windows act only in the exact state their exported rows describe. Where a sub-dialog,
    // page or popup lives in private state this client does not expose (bank page, merchant
    // quantity/MBox/inspect, spellbook popup, boxed quest prompt, mastery focus) the action is
    // refused rather than guessed.
    let gate = |play: &Play, op: &str| -> std::result::Result<(), DispatchOutcome> {
        let rows_op = matches!(op, "select" | "activate" | "menu");
        let ok = match play.mode {
            1 => rows_op || op == "close",
            13 => rows_op || op == "close",
            7 => true,
            9 | 14 => !rows_op,
            2 => op == "close",
            12 => op == "select",
            _ => false,
        };
        if !ok {
            return Err(refuse("unsupported", "this window's sub-state is not readable, so the action is refused rather than guessed"));
        }
        if matches!(play.mode, 7 | 9 | 14) && play.hud.is_none() {
            return Err(refuse("not_ready", "the dialog is not drawn yet"));
        }
        if play.mode == 1 && (crate::modhost::api::broker::is_master_loot_active() || LOOT_BUSY.with(|b| b.get())) {
            return Err(refuse("busy", "a loot request or master-loot choice is open"));
        }
        if play.bank.state != 0 || play.npcw.shop.pending || play.waiting || play.cm.pending != 0 {
            return Err(refuse("busy", "a native transaction is pending"));
        }
        Ok(())
    };
    // the keys that move a list selection from `from` to `to` (1-based), then `then`
    let walk = |from: Option<u64>, to: usize, then: &[i32]| -> std::result::Result<Vec<i32>, DispatchOutcome> {
        let Some(from) = from else {
            return Err(refuse("not_ready", "the window has no current selection to move from"));
        };
        let (from, to) = (from as i64, to as i64);
        let mut keys: Vec<i32> = std::iter::repeat_n(if to > from { 139 } else { 138 }, (to - from).unsigned_abs() as usize).collect();
        keys.extend_from_slice(then);
        Ok(keys)
    };
    match kind {
        ActionKind::DropQuest { index, title, revision, stamp } => {
            let current = crate::modhost::api::core::CORE.with(|c| c.borrow().quest_revision);
            let now_title = play
                .quests
                .titles
                .get(index.wrapping_sub(1))
                .map(|t| String::from_utf16_lossy(&t[..t.iter().position(|&c| c == 0).unwrap_or(t.len())]));
            if current != *revision || play.quests.stamp != *stamp || now_title.as_deref() != Some(title.as_str()) {
                return refuse("stale_handle", "the quest journal changed since the handle was taken");
            }
            // Never at once. The question goes to the player; their own Yes sends it (`windows::tick`)
            windows::ask_drop_quest(*index, title, *stamp, *revision)
        }
        ActionKind::MasteryShare { percent } => {
            // the share is a control of the Class Mastery window: the game's, or a mod's window session of kind 'mastery'
            if !capture::character::mastery_open(play) {
                return refuse("not_ready", "the class mastery window (the game's, or a mod's window session of kind 'mastery') must be open");
            }
            let ready = crate::modhost::api::core::CORE.with(|c| c.borrow().mastery_flags.share);
            if !ready {
                return refuse("not_ready", "class mastery has not been received yet");
            }
            match play.cm.select(*percent) {
                Some(m) => {
                    play.session.send(&m);
                    DispatchOutcome::Completed { detail: Some(json!({"sent": true, "percent": percent})) }
                }
                None => refuse("busy", "a class mastery request is still pending"),
            }
        }
        ActionKind::MasteryBrowse { skill_id } | ActionKind::MasteryBuy { skill_id } | ActionKind::MasteryRefund { skill_id } => {
            let ready = crate::modhost::api::core::CORE.with(|c| c.borrow().mastery_flags.skills);
            // The game's window, or a mod's "mastery" window session, which has its list fetched
            if !capture::character::mastery_open(play) || !ready {
                return refuse("not_ready", "the class mastery window (the game's, or a mod's window session of kind 'mastery') must be open with its list loaded");
            }
            if play.cm.pending != 0 {
                return refuse("busy", "a class mastery request is still pending");
            }
            let msg = match kind {
                ActionKind::MasteryBrowse { .. } => {
                    if play.cm.find(*skill_id).is_none() {
                        return refuse("not_found", "no such skill in the loaded list");
                    }
                    play.cm.browse(*skill_id)
                }
                _ => {
                    let Some(node) = play.cm.node.clone().filter(|n| n.x08 == *skill_id) else {
                        return refuse("not_ready", "inspect the skill (mastery_browse) before buying or refunding it");
                    };
                    // the live skill list decides owned/known, never the inspected node's copy
                    let Some(skill) = play.cm.find(*skill_id).map(|k| play.cm.skills[k].clone()) else {
                        return refuse("not_found", "no such skill in the loaded list");
                    };
                    if matches!(kind, ActionKind::MasteryRefund { .. }) {
                        if !skill.on {
                            return refuse("not_ready", "the skill is not owned");
                        }
                        // Never at once. The question goes to the player; their own Yes sends it
                        return capture::character::ask_mastery(play, node.x08, true, node.x10, node.x0c);
                    } else {
                        if skill.on || skill.known == 0 {
                            return refuse("not_ready", "the skill is owned or not yet buyable");
                        }
                        if node.x10 == crate::classmastery::MASTER_CLASS && play.cm.refuses_master_class(node.x08, node.x0c) {
                            play.warn(1840);
                            return refuse("not_ready", "another Master Class is already owned");
                        }
                        return capture::character::ask_mastery(play, node.x08, false, node.x10, node.x0c);
                    }
                }
            };
            match msg {
                Some(m) => {
                    play.session.send(&m);
                    DispatchOutcome::Completed { detail: Some(json!({"sent": true, "skill_id": skill_id})) }
                }
                None => refuse("busy", "a class mastery request is still pending"),
            }
        }
        ActionKind::CloseWindow { win } => match live(play, win).and_then(|w| gate(play, "close").map(|_| w)) {
            Ok(_) => {
                play.press(&[132]);
                keys_sent(1)
            }
            Err(e) => e,
        },
        ActionKind::SelectRow { win, row } | ActionKind::ActivateRow { win, row } => {
            let w = match live(play, win) {
                Ok(w) => w,
                Err(e) => return e,
            };
            let activate = matches!(kind, ActionKind::ActivateRow { .. });
            if let Err(e) = gate(play, if activate { "activate" } else { "select" }) {
                return e;
            }
            let r = &w["rows"][*row - 1];
            if play.mode == 12 {
                // the trainer's stats and details step exactly one row per key, clamped; from
                // Train/Details an Up restores the old stat, so those rows are not a start or target
                let (sel, t_mode) = play.trainer.read_state();
                let limit = match t_mode {
                    0 => 7,
                    3 => 9,
                    _ => return refuse("not_ready", "the trainer's cursor is on its buttons"),
                };
                if activate || *row > limit || sel < 0 || sel >= limit as i32 {
                    return refuse("unsupported", "only a stat or detail row can be selected in the trainer");
                }
            }
            if activate && r["enabled"] != true {
                return refuse("not_ready", "the row is not enabled");
            }
            if report_guard(&w, r["command"].as_str(), None).is_some() {
                return refuse("permission_denied", "report routes are forbidden");
            }
            let then: &[i32] = if matches!(kind, ActionKind::ActivateRow { .. }) { &[134] } else { &[] };
            match walk(w["selected_row"].as_u64(), *row, then) {
                Ok(keys) => {
                    play.press(&keys);
                    keys_sent(keys.len())
                }
                Err(e) => e,
            }
        }
        ActionKind::MenuCommand { win, command } => {
            let w = match live(play, win) {
                Ok(w) => w,
                Err(e) => return e,
            };
            if let Err(e) = gate(play, "menu") {
                return e;
            }
            if report_guard(&w, Some(command), None).is_some() {
                return refuse("permission_denied", "report routes are forbidden");
            }
            let Some(row) = w["rows"]
                .as_array()
                .and_then(|r| r.iter().position(|x| x["command"].as_str() == Some(command.as_str()) && x["enabled"] == true))
            else {
                return refuse("unsupported", "the command is not an enabled row of this window");
            };
            match walk(w["selected_row"].as_u64(), row + 1, &[134]) {
                Ok(keys) => {
                    play.press(&keys);
                    keys_sent(keys.len())
                }
                Err(e) => e,
            }
        }
        ActionKind::DialogAnswer { win, option } => {
            let w = match live(play, win) {
                Ok(w) => w,
                Err(e) => return e,
            };
            if let Err(e) = gate(play, "answer") {
                return e;
            }
            // The game's box answers Yes for its OK button and for Yes on a Yes/No box (`MBox::key`):
            // that is accepting, which a mod may do only for the prompts listed as answerable.
            if play.mode == 14 {
                use crate::modhost::api::window_actions::{PROMPT_CONFIRM_CONTRACT, prompt_answerable};
                let accepts = play.mbox.kind == 0 || (play.mbox.kind == 1 && *option == 1);
                if accepts && !prompt_answerable(play.mbox.p1, play.mbox.p2) {
                    return refuse("not_yet", PROMPT_CONFIRM_CONTRACT);
                }
            }
            let keys = match (play.mode, w["dialog"]["kind"].as_str()) {
                (9, _) if *option == 1 => Ok(vec![134]),
                (7, _) => walk(w["selected_row"].as_u64(), *option, &[134]),
                (14, Some("confirm")) => match w["dialog"]["style"].as_str() {
                    Some("yes_no") => match w["dialog"]["selection"].as_u64() {
                        Some(cur) => {
                            let mut k = Vec::new();
                            if cur as usize != *option {
                                k.push(if *option == 1 { 136 } else { 137 });
                            }
                            k.push(134);
                            Ok(k)
                        }
                        None => Err(refuse("not_ready", "the confirm box has no current selection")),
                    },
                    _ => Ok(vec![134]),
                },
                _ => Err(refuse("unsupported", "this dialog takes no answer")),
            };
            match keys {
                Ok(keys) => {
                    play.press(&keys);
                    keys_sent(keys.len())
                }
                Err(e) => e,
            }
        }
        ActionKind::InputText { win, text, submit, grants } => {
            let w = match live(play, win) {
                Ok(w) => w,
                Err(e) => return e,
            };
            if play.mode != 2 || w["dialog"]["kind"] != "input" {
                return refuse("unsupported", "the window has no edit field");
            }
            if play.edit.password {
                return refuse("permission_denied", "password fields never take synthetic input");
            }
            if report_guard(&w, None, Some(text)).is_some() {
                return refuse("permission_denied", "synthetic report routes are forbidden");
            }
            if crate::editbox::paste_chars(text, true) != *text {
                return refuse("invalid_argument", "the text has characters the game's keyboard cannot type");
            }
            // What the open box sends on submit (`EDIT_BOXES`, `Play::edit_done`) decides what more it needs,
            // judged now, submitted or left to send. The chat editor's line: the Who list's Tell sends
            // `/t <name> <text>`, otherwise the text itself.
            {
                use crate::modhost::api::window_actions::{EditBoxNeed, edit_box_allows, edit_box_need};
                let need = match edit_box_need(play.edit.purpose) {
                    None => return refuse("unsupported", "this text box is not one a mod can fill"),
                    Some(EditBoxNeed::Refused(code)) => return refuse(code, "this text box is never filled by a mod"),
                    Some(need) => need,
                };
                let line = match (&play.who_tell, need) {
                    (Some(name), EditBoxNeed::Line) => format!("/t {name} {text}"),
                    _ => text.clone(),
                };
                if !text.is_empty() && !edit_box_allows(need, *grants, &line) {
                    return refuse(
                        "permission_denied",
                        match need {
                            EditBoxNeed::Chat => "this box sends chat to a channel: requires eqoa.actions.chat",
                            EditBoxNeed::Line if !line.starts_with('/') => "the editor would send chat: requires eqoa.actions.chat",
                            _ => "this box sends a command: requires eqoa.actions.command",
                        },
                    );
                }
            }
            let old = play.edit.text.clone();
            let now = play.session.now() as i64;
            play.edit.clear();
            let typed = play.edit.paste(text, now);
            if typed != text.chars().count() {
                play.edit.set_text(&old);
                return refuse("out_of_range", "the text does not fit the editor's length or rules");
            }
            if *submit {
                let purpose = play.edit.purpose;
                play.edit_done(purpose);
            }
            DispatchOutcome::Completed { detail: Some(json!({"typed": typed, "submitted": submit})) }
        }
        _ => refuse("unsupported", "not a window action"),
    }
}

#[cfg(desktop)]
pub(super) fn cannot_use_reason(it: &net::dump::NetItem, pl: &net::dump::Player) -> String {
    let c = 1i64 << pl.class.clamp(0, 31);
    let r = 1i64 << pl.race.clamp(0, 31);
    if it.item.class_mask & c == 0 {
        "wrong class".into()
    } else if it.item.race_mask & r == 0 {
        "wrong race".into()
    } else if pl.level < it.item.level_req {
        format!("requires level {}", it.item.level_req)
    } else {
        "cannot use item".into()
    }
}

#[cfg(desktop)]
pub(super) fn has_list_room(
    list: &net::dump::ItemList,
    item: &net::dump::NetItem,
    count: i64,
    cap: usize,
) -> bool {
    if item.item.max_stack > 1
        && list.items.iter().any(|existing| {
            existing.item.id == item.item.id
                && existing.quantity + count <= item.item.max_stack
        })
    {
        return true;
    }
    list.items.len() < cap
}

