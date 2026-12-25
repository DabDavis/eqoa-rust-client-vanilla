//! Typed, bounded source deltas; JSON conversion occurs only at an addon boundary.
use super::*;
use crate::modhost::api::core::{Core};
use crate::modhost::api::events as native_events;
use std::cell::{Cell, RefCell};

#[derive(Clone, Debug, PartialEq)]
struct EntityData {
    entity_type: u8,
    corpse: bool,
    search_flags: Option<u8>,
    npc_flags: Option<u16>,
    id: u32,
    name: String,
    level: Option<u8>,
    position: [f32; 3],
    actor_position: [f32; 3],
    hp: u8,
    is_target: bool,
    power: Option<f32>,
    code: Option<u8>,
    target: Option<u32>,
    flags: Option<u8>,
    disposition: Option<u8>,
    world: i32,
    head_mark: Option<&'static str>,
    merc_tag: Option<String>,
}
impl EntityData {
    fn read(p: &Play, e: &net::entity::Entity) -> Self {
        let creature = e.creature.as_ref();
        let me = p.self_id32();
        let power = if Some(e.id) == me {
            (p.stats.stat[10] > 0).then(|| {
                ee::div(
                    p.stats.stat[9].clamp(0, p.stats.stat[10]) as f32,
                    p.stats.stat[10] as f32,
                )
            })
        } else {
            p.session.power_of(e.id).map(|pw| ee::div(pw as f32, 255.0))
        };
        Self {
            entity_type: e.kind,
            corpse: e.p18 & 2 != 0,
            search_flags: creature.map(|c| c.p255),
            npc_flags: creature.map(|c| c.npc_flags),
            id: e.id,
            name: creature.map_or("", |c| c.name.as_str()).into(),
            level: creature.map(|c| c.level),
            position: e.pos,
            actor_position: actor_position(e),
            hp: e.p19,
            is_target: Some(e.id) == valid_id(p.target),
            power,
            code: creature.map(|c| c.p256),
            target: creature.and_then(|c| valid_id(c.target)),
            flags: creature.map(|c| c.flags262),
            disposition: (e.id == p.target
                && CORE.with(|c| c.borrow().disposition_target == Some(p.target)))
            .then_some(p.target_info)
            .flatten(),
            world: e.world as i32,
            head_mark: p.host_plate_extras(e).0,
            merc_tag: p.host_plate_extras(e).1,
        }
    }
    fn value(&self) -> Json {
        json!({"world_id":self.world,"entity_type":self.entity_type,"is_creature":self.entity_type==net::entity::TYPE_CREATURE,"corpse":self.corpse,"search_flags":self.search_flags,"npc_flags":self.npc_flags,"id":self.id,"name":self.name,"level":self.level,"position":vec3(self.position),"actor_position":vec3(self.actor_position),"hp_fraction":(self.hp!=0 || self.is_target).then(||ee::div(self.hp as f32,255.)),"power":self.power,"kind":match self.code{Some(2)=>"player",Some(0|1)=>"npc",Some(3)=>"pet",_=>"other"},"class_code":self.code,"target_id":self.target,"status_flags":self.flags,"poisoned":self.flags.map(|f|f&4!=0),"diseased":self.flags.map(|f|f&8!=0),"disposition":self.disposition,"disposition_name":self.disposition.and_then(|d|match d{0..=1=>Some("Hostile"),2..=3=>Some("Neutral"),4..=6=>Some("Friendly"),_=>None}),"head_mark":self.head_mark,"merc_tag":self.merc_tag})
    }
}
#[derive(Clone)]
struct PlayerData {
    id: Option<u32>,
    name: String,
    player: net::dump::Player,
    stats: net::dump::Stats,
    player_stats: Option<std::rc::Rc<Json>>,
    known: bool,
    health: crate::modhost::ui::claims::HealthSnapshot,
    target: Option<u32>,
    pet: Option<u32>,
    auto: bool,
    dead: bool,
    fighting: Option<bool>,
}
impl PlayerData {
    fn read(p: &Play) -> Self {
        let id = p.self_id32();
        let health = p
            .host_health()
            .snapshot(p.session.self_id.is_some(), p.in_world_now());
        let known = CORE.with(|c| c.borrow().stats_received) || health.available;
        let _stats = crate::modhost::perf::section("player.stats_view");
        let player_stats = known
            .then(|| {
                let m = &p.cm.m;
                let src = crate::modhost::stats::Source {
                    stats: &p.stats,
                    inv: &p.dump.inventory,
                    mastery: &m.stats,
                    bonuses: &m.bonuses,
                    p44: p.dump.player.p44 as i32,
                };
                crate::modhost::stats::view_json_figures(&src, &p.session.stat_figures)
            })
            .flatten();
        Self {
            id,
            name: p.player.name.clone(),
            player: p.dump.player.clone(),
            stats: p.stats,
            player_stats,
            known,
            health,
            target: valid_id(p.target),
            pet: valid_id(p.pet_id),
            auto: p.auto_attack,
            dead: p.death.is_some(),
            fighting: id
                .and_then(|id| p.entities.slots.iter().flatten().find(|e| e.id == id))
                .and_then(|e| e.creature.as_ref())
                .map(|c| c.p263 != 0),
        }
    }
    fn value(&self, c: &Core) -> Json {
        let p = &self.player;
        let s = &self.stats;
        let h = self.health;
        let known = self.known;
        let mut value = json!({"id":self.id,"name":self.name,"class_id":p.class,"class_name":usize::try_from(p.class).ok().and_then(|i|crate::modhost::api::names::CLASSES.get(i)),"race_id":p.race,"race_name":usize::try_from(p.race).ok().and_then(|i|crate::modhost::api::names::RACES.get(i)),"level":p.level,"experience":p.exp,"experience_debt":p.p2c,"hp":known.then(||json!({"current":if h.available{h.current_hp}else{s.stat[7]},"maximum":if h.available{h.max_hp}else{s.stat[8]},"base":s.base[8]})),"power":known.then(||json!({"current":s.stat[9],"maximum":s.stat[10],"base":s.base[10]})),"attributes":known.then(||json!({"base":stats(&s.base),"total":stats(&s.stat)})),"armor":known.then_some(s.stat[14]),"resists":known.then(||json!({"base":40+s.stat[4].div_euclid(7),"poison":s.stat[22],"disease":s.stat[23],"fire":s.stat[24],"cold":s.stat[25],"lightning":s.stat[26],"arcane":s.stat[27]})),"target_id":self.target,"pet_id":self.pet,"auto_attacking":self.auto,"dead":self.dead,"has_pet":self.pet.is_some(),"fighting":self.fighting,"mastery":c.view.mastery});
        for field in [
            "position",
            "velocity",
            "heading",
            "speed",
            "horizontal_speed",
            "location",
            "entity",
        ] {
            value[field] = c.view.player[field].clone();
        }
        value
    }
}
/// The stat view the record was read with, stored only when it differs from the one held (it
/// usually does not: the player's record is rebuilt every frame for its position).
fn set_player_stats(c: &mut Core, stats: &Option<std::rc::Rc<Json>>) {
    if c.view.player_stats.as_ref() != stats.as_deref() {
        c.view.player_stats = stats.as_deref().cloned();
    }
}
fn interested(name: &str) -> bool {
    native_events::interested(name)
}
fn ref_for(c: &Core, id: &Json) -> Json {
    c.view
        .entities
        .iter()
        .find(|e| e["id"] == *id)
        .map_or(Json::Null, |e| e["ref"].clone())
}
fn patch_player(c: &mut Core, mut after: Json) {
    after["entity"] = ref_for(c, &after["id"]);
    if after == c.view.player {
        return;
    }
    let target_changed = after["target_id"] != c.view.player["target_id"];
    let before = std::mem::replace(&mut c.view.player, after);
    if target_changed {
        if c.selected_target != c.view.player["target_id"].as_u64().map(|id| id as u32) {
            c.disposition_target = None;
        }
        if let Some(old) = c
            .view
            .entities
            .iter_mut()
            .find(|e| e["id"] == before["target_id"])
        {
            old["disposition"] = Json::Null;
            old["disposition_name"] = Json::Null;
        }
        c.selected_target = c.view.player["target_id"].as_u64().map(|id| id as u32);
        if interested("target.changed") {
            c.emit("target.changed",json!({"before":ref_for(c,&before["target_id"]),"after":ref_for(c,&c.view.player["target_id"])}));
        }
    }
    c.player_changed(before);
}
/// Where entity `id` is in the view's list: the remembered place when it still holds it, else a scan.
fn entity_index(c: &mut Core, id: u32) -> Option<usize> {
    let want = Some(id as u64);
    if let Some(&at) = c.entity_hint.get(&id)
        && c.view.entities.get(at).is_some_and(|e| e["id"].as_u64() == want)
    {
        return Some(at);
    }
    let at = c.view.entities.iter().position(|e| e["id"].as_u64() == want)?;
    c.entity_hint.insert(id, at);
    Some(at)
}
fn patch_entity(c: &mut Core, slot: usize, entity: Option<EntityData>) {
    let _timed = crate::modhost::perf::section("patch.entity");
    while c.view.entity_slots.len() <= slot {
        c.view.entity_slots.push(None);
    }
    let old_id = c.view.entity_slots[slot];
    let new_id = entity.as_ref().map(|e| e.id);
    if old_id != new_id {
        if let Some(old) = old_id {
            c.entity_versions.remove(&old);
            c.entity_worlds.remove(&old);
            c.entity_hint.remove(&old);
            if let Some(index) = c
                .view
                .entities
                .iter()
                .position(|e| e["id"].as_u64() == Some(old as u64))
            {
                let before = c.view.entities.remove(index);
                if interested("entity.removed") {
                    c.emit(
                        "entity.removed",
                        json!({"ref":before["ref"],"before":before,"after":null,"changed":[]}),
                    );
                }
            }
        }
        c.view.entity_slots[slot] = new_id;
    }
    let Some(entity) = entity else {
        return;
    };
    c.entity_worlds.insert(entity.id, entity.world);
    let timed = crate::modhost::perf::section("patch.value");
    let mut after = entity.value();
    drop(timed);
    let version = if let Some(v) = c.entity_versions.get(&entity.id) {
        *v
    } else {
        let v = c.next_incarnation();
        c.entity_versions.insert(entity.id, v);
        v
    };
    after["ref"] = json!({"$ref":"entity","key":entity.id.to_string(),"generation":c.generation,"incarnation":version});
    let timed = crate::modhost::perf::section("patch.scan+compare+clone");
    let index = entity_index(c, entity.id);
    let name = if index.is_some() {
        "entity.changed"
    } else {
        "entity.added"
    };
    // the event's copy of the record is made only when an addon listens for the event
    let wanted = interested(name);
    let after_ref = after["ref"].clone();
    let for_event = wanted.then(|| after.clone());
    let before = if let Some(index) = index {
        if c.view.entities[index] == after {
            return;
        }
        Some(std::mem::replace(&mut c.view.entities[index], after))
    } else {
        c.entity_hint.insert(entity.id, c.view.entities.len());
        c.view.entities.push(after);
        None
    };
    drop(timed);
    if let Some(after) = for_event {
        let timed = crate::modhost::perf::section("patch.changed_fields");
        let changed = crate::modhost::api::core::changed_fields(
            before.as_ref().unwrap_or(&Json::Null),
            &after,
        );
        drop(timed);
        let timed = crate::modhost::perf::section("patch.event json");
        // built by moving the two records in (`json!` would copy each a second time)
        let mut data = serde_json::Map::new();
        data.insert("ref".into(), after_ref.clone());
        data.insert("before".into(), before.unwrap_or(Json::Null));
        data.insert("after".into(), after);
        data.insert("changed".into(), Json::Array(changed.into_iter().map(Json::String).collect()));
        let data = Json::Object(data);
        drop(timed);
        c.emit(name, data);
    }
    let _timed = crate::modhost::perf::section("patch.group");
    // the group only moves when the entity is one of its members: no copy of it otherwise
    let member = c.view.group["members"]
        .as_array()
        .is_some_and(|m| m.iter().any(|m| m["id"].as_u64() == Some(entity.id as u64)));
    let old_group = (member && interested("group.changed")).then(|| c.view.group.clone());
    if let Some(members) = c.view.group["members"].as_array_mut() {
        for member in members {
            if member["id"].as_u64() == Some(entity.id as u64) {
                member["position"] = vec3(entity.position);
                member["world_id"] = json!(entity.world);
                member["entity"] = after_ref.clone();
            }
        }
    }
    if let Some(before) = old_group {
        if before != c.view.group {
            c.emit(
                "group.changed",
                json!({"before":before,"after":c.view.group,"changed":["members"]}),
            );
        }
    }
    if c.view.player["id"].as_u64() == Some(entity.id as u64) {
        c.view.player["entity"] = after_ref.clone();
    }
}
fn ability_value(a: &net::dump::Ability) -> Json {
    json!({"id":a.id.to_string(),"name":a.name,"description":a.desc,"display_key":a.display_index,"spellbook_slot":(a.slot>=0).then(||a.slot+1),"usable":a.valid!=0,"learned":a.p14!=0,"level":a.level,"range":a.range,"cast_time":a.cast_time,"power_cost":a.power_cost,"icon_background":(a.icon_back != -1).then_some(a.icon_back as u32),"icon_foreground":(a.icon_front != -1).then_some(a.icon_front as u32),"scope":a.scope,"cooldown":a.cooldown,"equipment_mask":a.equip_req,"lockout":ee::div(a.lockout as f32,1000.)})
}
fn group_value(
    group: &crate::group::Group,
    me: Option<u32>,
    powers: &[Option<f32>],
    c: &Core,
) -> Json {
    json!({"in_group":group.in_group,"self_leader":group.in_group.then(||group.members.first().is_some_and(|m|Some(m.id)==me)),"members":if group.in_group{group.members.iter().enumerate().map(|(idx,m)|{let actor=c.view.entities.iter().find(|e|e["id"].as_u64()==Some(m.id as u64));json!({"id":m.id,"name":m.name,"active":m.active,"hp_fraction":(m.hp_known!=0).then(||ee::div(m.hp as f32,255.)),"power":powers.get(idx).copied().flatten(),"position":actor.map(|e|e["position"].clone()).or_else(||m.active.then(||vec3(m.pos))),"world_id":actor.and_then(|_|c.entity_worlds.get(&m.id).copied()).or_else(||m.active.then_some(m.x)),"entity":actor.map(|e|e["ref"].clone())})}).collect::<Vec<_>>()}else{Vec::new()},"raid":group.raid.iter().map(|m|json!({"id":m.id,"name":m.name,"hp_fraction":ee::div(m.hp as f32,255.),"power_fraction":ee::div(m.power as f32,255.)})).collect::<Vec<_>>(),"invites":group.invites.iter().map(|i|json!({"id":i.id,"name":i.name})).collect::<Vec<_>>()})
}
fn patch_section(c: &mut Core, name: &str, after: Json) {
    let target = match name {
        "group.changed" => &mut c.view.group,
        _ => return,
    };
    if *target == after {
        return;
    }
    let before = std::mem::replace(target, after.clone());
    if interested(name) {
        let changed = crate::modhost::api::core::changed_fields(&before, &after);
        c.emit(
            name,
            json!({"before":before,"after":after,"changed":changed}),
        );
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct FrameKey([u64; 32]);
thread_local! {static KEY:Cell<Option<FrameKey>>=const{Cell::new(None)};static SNAPSHOT:RefCell<Option<(FrameKey,u64,crate::modhost::vm::host::Snapshot)>>=const{RefCell::new(None)};static REVISION:Cell<u64>=const{Cell::new(0)};static LIVE:Cell<bool>=const{Cell::new(false)};}
pub(crate) fn key(play: &Play, walker: Option<&crate::walker::Walker>) -> FrameKey {
    let mut v = [0; 32];
    v[..12].copy_from_slice(&[
        play.self_id32().unwrap_or(0) as u64,
        play.target as u64,
        play.pet_id as u64,
        play.auto_attack as u64,
        play.death.is_some() as u64,
        play.mode as u64,
        play.channel as u64,
        play.hud_menus.sel as u64,
        play.in_world_now() as u64,
        play.dump.player.level as u64,
        play.dump.player.exp as u64,
        play.dump.player.p2c as u64,
    ]);
    for (i, m) in play.hud_menus.menus.iter().enumerate() {
        v[12 + i] = m.sel as u64;
    }
    // The player's position, velocity and heading are not in the key: they are patched into the view on every
    // drawn frame (`patch_live_position`), so a step-gated rebuild never waits on them (v[18..25] stay 0).
    let _ = walker;
    v[26] = play.typing.is_some() as u64;
    v[27] = play.map.open as u64;
    v[28] = crate::modhost::ui::input::is_text_capture_active() as u64;
    v[29] = play.search.open as u64;
    v[30] = play.start.as_ref().is_some_and(|s| s.menu.visible) as u64;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for d in &play.hud_menus.defs {
        d.count.hash(&mut h);
        for e in &d.entries {
            e.msg.hash(&mut h);
            e.id.hash(&mut h);
            e.icon2.hash(&mut h);
        }
    }
    let bars = play.hud_bars();
    bars.abilities.hash(&mut h);
    bars.gear.hash(&mut h);
    for (idx, it) in play.dump.inventory.items.iter().enumerate() {
        if (0..4).contains(&it.quick_slot) {
            (idx, it.inv_index, it.quick_slot).hash(&mut h);
        }
    }
    v[31] = h.finish();
    FrameKey(v)
}
pub(crate) fn inactive() {
    LIVE.with(|l| l.set(false));
    KEY.with(|k| k.set(None));
    super::items::forget();
    super::quests::forget();
    crate::modhost::api::frames::forget();
    crate::modhost::api::character::forget();
    SNAPSHOT.with(|s| *s.borrow_mut() = None);
    crate::modhost::api::core::discard_deferred();
}
pub(crate) fn revision() -> u64 {
    REVISION.with(|r| r.get().wrapping_add(CORE.with(|c| c.borrow().seq)))
}
pub(crate) fn dirty() {
    REVISION.with(|r| r.set(r.get().wrapping_add(1)));
}
pub(crate) fn cached(key: FrameKey) -> Option<crate::modhost::vm::host::Snapshot> {
    SNAPSHOT.with(|s| {
        s.borrow()
            .as_ref()
            .filter(|(k, r, _)| *k == key && *r == revision())
            .map(|(_, _, snapshot)| *snapshot)
    })
}
pub(crate) fn cache(key: FrameKey, snapshot: crate::modhost::vm::host::Snapshot) {
    SNAPSHOT.with(|s| *s.borrow_mut() = Some((key, revision(), snapshot)));
}
thread_local! {
    static STEP: Cell<bool> = const { Cell::new(true) };
    #[cfg(test)]
    static BUILDS: Cell<u64> = const { Cell::new(0) };
}
/// Whether the game stepped since the last rebuild: the game's own 30 Hz step, as `native_core::iteration` is told
/// by the frame hook (the same step that dispatches the mods' actions and advances `Client.tick`). The mods' state
/// is rebuilt on these; the player's position and the camera are patched on every drawn frame, and a state event
/// between steps rebuilds at once (see `refresh`).
fn step_due() -> bool {
    crate::modhost::api::core::take_game_step()
}
/// Set by `refresh`: this call rebuilt the state (a step, or a forced rebuild). `host_snapshot` rebuilds the
/// snapshot on it and otherwise reuses the last one with the live fields patched in.
pub(crate) fn stepped() -> bool {
    STEP.with(Cell::get)
}
/// The last snapshot built, whatever its key (the frames between two steps reuse it).
pub(crate) fn latest() -> Option<crate::modhost::vm::host::Snapshot> {
    SNAPSHOT.with(|s| s.borrow().as_ref().map(|(_, _, snapshot)| *snapshot))
}
#[cfg(test)]
thread_local! {static ITEMS_ONLY_ON_STEPS: Cell<bool> = const { Cell::new(false) };}
/// Test seam: the item lists read on steps only (the build before the fix for hidden sessions).
#[cfg(test)]
pub(crate) fn set_items_only_on_steps_for_test(on: bool) {
    ITEMS_ONLY_ON_STEPS.with(|n| n.set(on));
}
fn items_only_on_steps() -> bool {
    #[cfg(test)]
    return ITEMS_ONLY_ON_STEPS.with(Cell::get);
    #[cfg(not(test))]
    false
}
#[cfg(test)]
thread_local! {static NO_UPGRADE: Cell<bool> = const { Cell::new(false) };}
/// Test seam: the gate as it was before the fix (a state event between steps did not rebuild).
#[cfg(test)]
pub(crate) fn set_no_upgrade_for_test(on: bool) {
    NO_UPGRADE.with(|n| n.set(on));
}
fn no_upgrade() -> bool {
    #[cfg(test)]
    return NO_UPGRADE.with(Cell::get);
    #[cfg(not(test))]
    false
}
#[cfg(test)]
pub(crate) fn builds_for_test() -> u64 {
    BUILDS.with(Cell::get)
}
pub(crate) fn note_build() {
    #[cfg(test)]
    BUILDS.with(|b| b.set(b.get() + 1));
}
/// The live fields (position, velocity, heading, speed, location), taken from the walker into the view on every
/// drawn frame. Same events as before: `patch_player` coalesces motion by tick.
fn patch_live_position(play: &Play, walker: Option<&crate::walker::Walker>) {
    let Some(w) = walker else { return };
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        if c.view.player.is_null() {
            return;
        }
        let p = w.cam.walk.phys.position;
        let v = w.cam.walk.phys.velocity;
        let xz = ee::add(ee::mul(v.x.0, v.x.0), ee::mul(v.z.0, v.z.0));
        let mut after = c.view.player.clone();
        after["position"] = vec3([p.x.0, p.y.0, p.z.0]);
        after["velocity"] = vec3([v.x.0, v.y.0, v.z.0]);
        after["heading"] = json!(w.cam.walk.phys.angles.x.0.rem_euclid(std::f32::consts::TAU));
        after["speed"] = json!(ee::sqrt(ee::add(xz, ee::mul(v.y.0, v.y.0))));
        after["horizontal_speed"] = json!(ee::sqrt(xz));
        after["location"] = play.native_location(walker);
        if after != c.view.player {
            patch_player(&mut c, after);
            dirty();
        }
    });
}
pub(crate) fn refresh(play: &Play, walker: Option<&crate::walker::Walker>) {
    let _timed = crate::modhost::perf::section("api.refresh");
    thread_local! {static EPOCH:Cell<u64>=const{Cell::new(u64::MAX)};}
    thread_local! {static MAP_KEY:Cell<Option<u64>>=const{Cell::new(None)};}
    let epoch_changed =
        EPOCH.with(|e| e.replace(crate::modhost::api::core::capture_epoch())) != crate::modhost::api::core::capture_epoch();
    let first = LIVE.with(|l| !l.replace(true)) || epoch_changed;
    #[cfg(test)]
    let manual = crate::modhost::api::core::fixture_requested();
    #[cfg(not(test))]
    let manual = false;
    // a rebuild is forced at once for a first call, a changed world state and a fresh capture; otherwise the
    // game's 30 Hz step decides
    let forced = first || manual || CORE.with(|c| c.borrow().view.in_world != play.in_world_now());
    let step = step_due() || forced || SNAPSHOT.with(|s| s.borrow().is_none());
    let seq_at_start = crate::modhost::api::core::event_seq();
    STEP.with(|s| s.set(step || !play.in_world_now()));
    if forced {
        crate::modhost::api::core::flush_deferred();
        let view = play.native_view(walker);
        CORE.with(|c| c.borrow_mut().publish(view));
        CORE.with(|c| {
            c.borrow_mut().entity_worlds = play
                .entities
                .slots
                .iter()
                .flatten()
                .map(|e| (e.id, e.world as i32))
                .collect()
        });
        KEY.with(|k| k.set(Some(key(play, walker))));
        MAP_KEY.with(|k| k.set(None));
        super::frames::refresh(play, walker);
        super::character::refresh(play);
        super::items::note(play);
        dirty();
        return;
    }
    if !play.in_world_now() {
        crate::modhost::api::core::flush_deferred();
        return;
    }
    let mut step = step;
    crate::modhost::api::core::flush_deferred();
    if step {
        super::items::refresh(play);
        super::quests::refresh(play, walker);
        super::frames::refresh(play, walker);
        super::character::refresh(play);
        crate::modhost::api::core::flush_deferred();
    } else {
        // Between steps only the camera, the packets' deltas and the item windows run. The item lists are read every
        // drawn frame as before: a hidden loot, merchant or bank session starts and ends with no packet of its own,
        // and a mod that asks `eqoa.loot.get()` must not see the window a frame after the session is gone.
        if !items_only_on_steps() {
            super::items::refresh(play);
        }
        // If the camera, the packets' deltas or the item lists produced an event about the game's state (a target, a
        // window, a quest, an item), the state those events describe is rebuilt now, so a handler never reads a
        // snapshot older than the event it was told about.
        super::quests::refresh(play, walker);
        crate::modhost::api::core::flush_deferred();
        if crate::modhost::api::core::state_event_since(seq_at_start) && !no_upgrade() {
            step = true;
            STEP.with(|s| s.set(true));
            super::items::refresh(play);
            super::frames::refresh(play, walker);
            super::character::refresh(play);
            crate::modhost::api::core::flush_deferred();
        }
    }
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.flush_player_motion();
        c.flush_camera_motion();
    });
    // `eqoa.entities.dots()` reads the view directly rather than a snapshot, and a hover frame
    // often reuses the cached snapshot (creatures move while the player and camera stand still),
    // so this frame's dots are refreshed on every pass.
    let timed_dots = crate::modhost::perf::section("api.refresh.dots");
    let dots = minimap_dots(play);
    drop(timed_dots);
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        if c.view.dots != dots {
            c.view.dots = dots;
        }
    });
    patch_live_position(play, walker);
    let timed_key = crate::modhost::perf::section("api.refresh.key");
    let now = if step { key(play, walker) } else { KEY.with(|k| k.get()).unwrap_or_else(|| key(play, walker)) };
    drop(timed_key);
    let previous = KEY.with(|k| k.replace(Some(now)));
    if previous != Some(now) {
        if previous.is_none_or(|k| k.0[7..18] != now.0[7..18] || k.0[31] != now.0[31]) {
            let bars = hotbars(play);
            CORE.with(|c| patch_hotbars(&mut c.borrow_mut(), bars));
        }
        let _timed_player = crate::modhost::perf::section("api.refresh.player");
        let timed = crate::modhost::perf::section("player.read");
        let player = PlayerData::read(play);
        drop(timed);
        CORE.with(|c| {
            let mut c = c.borrow_mut();
            set_player_stats(&mut c, &player.player_stats);
            let timed = crate::modhost::perf::section("player.value");
            let mut after = player.value(&c);
            drop(timed);
            let _patch = crate::modhost::perf::section("player.patch");
            if let Some(w) = walker {
                let p = w.cam.walk.phys.position;
                let v = w.cam.walk.phys.velocity;
                let xz = ee::add(ee::mul(v.x.0, v.x.0), ee::mul(v.z.0, v.z.0));
                after["position"] = vec3([p.x.0, p.y.0, p.z.0]);
                after["velocity"] = vec3([v.x.0, v.y.0, v.z.0]);
                after["heading"] =
                    json!(w.cam.walk.phys.angles.x.0.rem_euclid(std::f32::consts::TAU));
                after["speed"] = json!(ee::sqrt(ee::add(xz, ee::mul(v.y.0, v.y.0))));
                after["horizontal_speed"] = json!(ee::sqrt(xz));
                after["location"] = play.native_location(walker);
            }
            c.view.channel = crate::modhost::api::start_chat::channel_name(play.channel).unwrap_or("other");
            patch_player(&mut c, after);
        });
        dirty();
    }
    let map_key = play.map.api_key(play.world_id() as i32);
    let changed = MAP_KEY.with(|k| k.replace(Some(map_key))) != Some(map_key);
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        let world = play.world_id() as i32;
        if step && (changed || c.view.map["zone"] != c.view.player["location"]) {
            let mut after =
                play.map
                    .api_state(world, &c.view.player["location"], play.words.as_ref());
            let markers = if changed {
                play.map.api_markers()
            } else {
                c.view.map_markers.clone()
            };
            let mut before = c.view.map.clone();
            before.as_object_mut().map(|m| m.remove("revision"));
            let revision = c.view.map["revision"].as_u64().unwrap_or(0);
            let differs = before != after || markers != c.view.map_markers;
            after["revision"] = json!(revision + u64::from(differs));
            if differs {
                let event = json!({"before":c.view.map,"after":after,"changed":["map","markers"]});
                c.emit("map.changed", event);
                dirty();
            }
            c.view.map = after;
            c.view.map_markers = markers;
            c.view.world_id = Some(world);
        }
        let p = &c.view.player["position"];
        let projection = p["x"].as_f64().zip(p["z"].as_f64()).and_then(|(x, z)| {
            play.map.api_minimap_transform(
                [x as f32, z as f32],
                crate::modhost::ui::hud_layout::get_window_size(),
            )
        });
        if c.view.minimap != projection {
            c.view.minimap = projection;
            dirty();
        }
        crate::modhost::api::guides::update(&mut c);
    });
}

// Called after a packet mutation. Only the affected typed records are copied.
pub(crate) fn capture(play: &Play, event: &Kind, cooldown: Option<(i64, f64)>) {
    dirty();
    match event {
        Kind::Entity(slot) => {
            let _timed = crate::modhost::perf::section("capture.entity (play phase)");
            let slot = *slot;
            let entity = play
                .entities
                .slots
                .get(slot)
                .and_then(|e| e.as_ref())
                .map(|e| EntityData::read(play, e));
            let roster_links_changed = entity.is_none()
                || CORE.with(|c| {
                    c.borrow().view.entity_slots.get(slot).copied().flatten()
                        != entity.as_ref().map(|e| e.id)
                });
            let player = (roster_links_changed
                || entity
                    .as_ref()
                    .is_some_and(|e| Some(e.id) == play.self_id32()))
            .then(|| PlayerData::read(play));
            crate::modhost::api::core::defer(
                512 + entity.as_ref().map_or(0, |e| e.name.len()),
                move |c| patch_entity(c, slot, entity),
            );
            if let Some(player) = player {
                crate::modhost::api::core::defer(2048 + player.name.len(), move |c| {
                    set_player_stats(c, &player.player_stats);
                    let value = player.value(c);
                    patch_player(c, value);
                });
            }
            if roster_links_changed {
                capture(play, &Kind::Group, None);
            }
        }
        Kind::Player => {
            let player = PlayerData::read(play);
            crate::modhost::api::core::defer(2048 + player.name.len(), move |c| {
                set_player_stats(c, &player.player_stats);
                let value = player.value(c);
                patch_player(c, value)
            });
        }
        Kind::Group => {
            let mut group = crate::group::Group::default();
            group.in_group = play.group.in_group;
            group.leader = play.group.leader;
            group.members = play.group.members.clone();
            group.raid = play.group.raid.clone();
            group.invites = play.group.invites.clone();
            let me = play.self_id32();
            let powers = group
                .members
                .iter()
                .map(|m| {
                    if Some(m.id) == me {
                        (play.stats.stat[10] > 0).then(|| {
                            ee::div(
                                play.stats.stat[9].clamp(0, play.stats.stat[10]) as f32,
                                play.stats.stat[10] as f32,
                            )
                        })
                    } else {
                        play.session
                            .power_of(m.id)
                            .map(|p| ee::div(p as f32, 255.0))
                    }
                })
                .collect::<Vec<_>>();
            crate::modhost::api::core::defer(
                2048 + group.members.iter().map(|m| m.name.len()).sum::<usize>()
                    + group.raid.len() * 256,
                move |c| {
                    let value = group_value(&group, me, &powers, c);
                    patch_section(c, "group.changed", value)
                },
            );
        }
        Kind::Ability(id) => {
            if let Some(ability) = play.abilities.get(id) {
                let ability = ability.clone();
                let bytes = ability.name.len() + ability.desc.len() + 512;
                crate::modhost::api::core::defer(bytes, move |c| {
                    let id = ability.id.to_string();
                    let before = interested("abilities.changed").then(|| c.view.abilities.clone());
                    let version = c.next_incarnation();
                    c.ability_versions.insert(id.clone(), version);
                    let mut value = ability_value(&ability);
                    value["ref"] = json!({"$ref":"ability","key":id,"generation":c.generation,"incarnation":version});
                    if let Some(index) = c
                        .view
                        .abilities
                        .iter()
                        .position(|a| a["id"].as_str() == Some(&id))
                    {
                        c.view.abilities[index] = value;
                    } else {
                        c.view.abilities.push(value);
                        c.view.abilities.sort_by_key(|a| {
                            a["id"].as_str().and_then(|id| id.parse::<i64>().ok())
                        });
                    }
                    if let Some(before) = before {
                        c.emit(
                            "abilities.changed",
                            json!({"before":before,"after":c.view.abilities,"changed":["records"]}),
                        );
                    }
                });
            }
            let bars = hotbars(play);
            crate::modhost::api::core::defer(8192, move |c| patch_hotbars(c, bars));
        }
        Kind::Abilities => {
            let records = play
                .abilities
                .values()
                .map(|a| (a.id, a.display_index, a.slot, a.valid, a.p14))
                .collect::<Vec<_>>();
            crate::modhost::api::core::defer(records.len() * 32, move |c| {
                let before = interested("abilities.changed").then(|| c.view.abilities.clone());
                c.view.abilities.retain(|a| {
                    records.iter().any(|r| {
                        a["id"].as_str().and_then(|id| id.parse::<i64>().ok()) == Some(r.0)
                    })
                });
                c.ability_versions
                    .retain(|id, _| records.iter().any(|r| id.parse::<i64>().ok() == Some(r.0)));
                for (id, key, slot, valid, p14) in records {
                    if let Some(a) = c.view.abilities.iter_mut().find(|a| {
                        a["id"].as_str().and_then(|id| id.parse::<i64>().ok()) == Some(id)
                    }) {
                        a["display_key"] = json!(key);
                        a["spellbook_slot"] = json!((slot >= 0).then_some(slot + 1));
                        a["usable"] = json!(valid != 0);
                        a["learned"] = json!(p14 != 0);
                    }
                }
                if let Some(before) = before {
                    if before != c.view.abilities {
                        c.emit(
                            "abilities.changed",
                            json!({"before":before,"after":c.view.abilities,"changed":["records"]}),
                        );
                    }
                }
            });
            let bars = hotbars(play);
            crate::modhost::api::core::defer(8192, move |c| patch_hotbars(c, bars));
        }
        Kind::Effects => {
            let effects = (0..play.effects.count.clamp(0, 8) as usize)
                .map(|i| (play.effects.icon[i], play.effects.name[i].clone()))
                .collect::<Vec<_>>();
            crate::modhost::api::core::defer(4096, move |c| {
                let value=Some(effects.into_iter().enumerate().map(|(i,(icon,name))|json!({"index":i+1,"icon":(icon!=u32::MAX).then_some(icon),"name":String::from_utf16_lossy(&name)})).collect::<Vec<_>>());
                let before = std::mem::replace(&mut c.view.effects, value);
                if interested("effects.changed") && before != c.view.effects {
                    c.emit(
                        "effects.changed",
                        json!({"before":before,"after":c.view.effects,"changed":["records"]}),
                    );
                }
            });
        }
        Kind::Quests => {
            super::quests::capture_quests(play);
        }
        _ => {}
    }
    if let Some((id, old)) = cooldown {
        if let Some(a) = play.abilities.get(&id) {
            let lockout = ee::div(a.lockout as f32, 1000.) as f64;
            let key = a.display_index;
            crate::modhost::api::core::defer(256, move |c| {
                let unresolved = u8::try_from(key)
                    .ok()
                    .and_then(|k| c.unknown_lockouts.remove(&k));
                let old = unresolved.map_or(old, |v| v.2);
                let id = id.to_string();
                if let Some(value) = c
                    .view
                    .abilities
                    .iter_mut()
                    .find(|a| a["id"].as_str() == Some(&id))
                {
                    value["lockout"] = json!(lockout);
                }
                let now = c.receipt_time();
                if lockout == 0. {
                    c.cooldown_edges.remove(&id);
                } else {
                    let start = c
                        .cooldown_edges
                        .get(&id)
                        .map(|v| v.0)
                        .or_else(|| unresolved.map(|v| v.0))
                        .unwrap_or(now);
                    c.cooldown_edges.insert(id.clone(), (start, now, lockout));
                }
                if old != lockout {
                    let ability = c
                        .view
                        .abilities
                        .iter()
                        .find(|a| a["id"].as_str() == Some(&id))
                        .map(|a| a["ref"].clone());
                    c.emit(if lockout==0.{"cooldown.ended"}else if old==0.{"cooldown.started"}else{"cooldown.updated"},
                        json!({"ability":ability,"ability_id":id,"display_key":key,"lockout":lockout}));
                }
            });
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Entity(usize),
    Player,
    Group,
    Ability(i64),
    Abilities,
    Effects,
    Quests,
    Legacy,
    Other,
}
pub(crate) fn kind(play: &Play, event: &net::session::Event) -> Kind {
    use net::session::Event::*;
    match event {
        State { channel: 0x42, .. } | LevelExp { .. } | PlayerP2C(_) | Pet(_) | Assist(_) => {
            Kind::Player
        }
        TargetInfo { .. } => play
            .entities
            .slots
            .iter()
            .position(|e| e.as_ref().is_some_and(|e| e.id == play.target))
            .map_or(Kind::Other, Kind::Entity),
        State { channel: 0x43, .. } => Kind::Effects,
        State { channel: 0x40, .. }
        | GroupRoster { .. }
        | RaidRoster { .. }
        | GroupInvite { .. }
        | GroupInviteGone(_)
        | GroupRemoved(_)
        | GroupDisbanded => Kind::Group,
        State { channel, .. } => {
            net::entity::slot_of_channel(*channel).map_or(Kind::Other, Kind::Entity)
        }
        AbilityAdd { ability, .. } => Kind::Ability(ability.id),
        AbilitySlot { .. }
        | AbilityMoveSlot { .. }
        | AbilityMoveIndex { .. }
        | AbilityRemove { .. }
        | AbilityClearBar { .. }
        | AbilityUsable { .. } => Kind::Abilities,
        Opcode { op: 0x007C | 0x007D, .. } => Kind::Quests,
        InvAdd(_)
        | InvTook { .. }
        | InvMove { .. }
        | InvUse { .. }
        | InvEquip { .. }
        | InvUnequip(_)
        | QuickSlot { .. }
        | GearSet { .. }
        | ItemHp { .. }
        | Opcode { .. } => Kind::Legacy,
        _ => Kind::Other,
    }
}

pub(crate) fn fingerprint(play: &Play, kind: Kind) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match kind {
        Kind::Entity(slot) => {
            if let Some(Some(e)) = play.entities.slots.get(slot) {
                e.id.hash(&mut h);
                e.world.hash(&mut h);
                e.kind.hash(&mut h);
                e.p18.hash(&mut h);
                e.pos.map(f32::to_bits).hash(&mut h);
                e.p19.hash(&mut h);
                play.session.power_of(e.id).hash(&mut h);
                if let Some(c) = &e.creature {
                    c.name.hash(&mut h);
                    c.level.hash(&mut h);
                    c.p256.hash(&mut h);
                    c.p255.hash(&mut h);
                    c.target.hash(&mut h);
                    c.flags262.hash(&mut h);
                    c.p263.hash(&mut h);
                }
                play.target_info.hash(&mut h);
                CORE.with(|c| c.borrow().disposition_target.hash(&mut h));
            }
        }
        Kind::Player => {
            play.dump.player.level.hash(&mut h);
            play.dump.player.exp.hash(&mut h);
            play.dump.player.p2c.hash(&mut h);
            play.stats.stat.hash(&mut h);
            play.stats.base.hash(&mut h);
            play.target.hash(&mut h);
            play.pet_id.hash(&mut h);
            CORE.with(|c| c.borrow().stats_received.hash(&mut h));
        }
        Kind::Group => {
            play.group.in_group.hash(&mut h);
            for m in &play.group.members {
                m.id.hash(&mut h);
                m.name.hash(&mut h);
                m.active.hash(&mut h);
                m.hp_known.hash(&mut h);
                m.hp.hash(&mut h);
                play.session.power_of(m.id).hash(&mut h);
                m.x.hash(&mut h);
                m.pos.map(f32::to_bits).hash(&mut h);
            }
            for m in &play.group.raid {
                m.id.hash(&mut h);
                m.name.hash(&mut h);
                m.hp.hash(&mut h);
                m.power.hash(&mut h);
            }
            for i in &play.group.invites {
                i.id.hash(&mut h);
                i.name.hash(&mut h);
            }
        }
        Kind::Effects => {
            play.effects.count.hash(&mut h);
            play.effects.icon.hash(&mut h);
            for n in &play.effects.name {
                n.hash(&mut h);
            }
            CORE.with(|c| c.borrow().effects_received.hash(&mut h));
        }
        Kind::Ability(id) => id.hash(&mut h),
        Kind::Abilities => {
            for a in play.abilities.values() {
                a.id.hash(&mut h);
                a.display_index.hash(&mut h);
                a.slot.hash(&mut h);
                a.valid.hash(&mut h);
                a.lockout.hash(&mut h);
            }
        }
        Kind::Quests => {
            use std::hash::Hash;
            play.quests.stamp.hash(&mut h);
            play.quests.titles.len().hash(&mut h);
            for t in &play.quests.titles {
                t.hash(&mut h);
            }
        }
        Kind::Other | Kind::Legacy => {}
    }
    h.finish()
}

struct Bar {
    index: usize,
    kind: &'static str,
    selected: bool,
    selected_slot: Option<i32>,
    slots: Vec<(crate::hudmenu::Entry, Option<i64>, Option<u32>)>,
}
fn hotbars(p: &Play) -> Vec<Bar> {
    let bars = p.hud_bars();
    [0, 1, 4, 5, 2, 3]
        .into_iter()
        .filter(|k| match *k {
            0 | 2 => true,
            1 => bars.abilities >= 2,
            3 => bars.gear,
            4 => bars.abilities >= 3,
            5 => bars.abilities >= 4,
            _ => false,
        })
        .enumerate()
        .map(|(i, k)| {
            let d = &p.hud_menus.defs[k];
            let m = &p.hud_menus.menus[k];
            Bar {
                index: i + 1,
                kind: match k {
                    2 => "items",
                    3 => "weapon_sets",
                    _ => "abilities",
                },
                selected: p.hud_menus.sel == k as i32,
                selected_slot: (m.sel >= 0 && m.sel < d.count).then_some(m.sel + 1),
                slots: d
                    .entries
                    .iter()
                    .take(d.count.max(0) as usize)
                    .map(|e| {
                        (
                            *e,
                            (e.msg == 0x8060000)
                                .then(|| p.abilities.get(&e.id).map(|a| a.id))
                                .flatten(),
                            (e.msg == 0x2030000)
                                .then(|| {
                                    usize::try_from(e.id)
                                        .ok()
                                        .and_then(|idx| p.dump.inventory.items.get(idx))
                                        .map(|it| it.inv_index)
                                })
                                .flatten(),
                        )
                    })
                    .collect(),
            }
        })
        .collect()
}
fn patch_hotbars(c: &mut Core, bars: Vec<Bar>) {
    let mut after=bars.into_iter().map(|b|json!({"index":b.index,"kind":b.kind,"selected":b.selected,"selected_slot":b.selected_slot,"slots":b.slots.into_iter().enumerate().map(|(i,(e,id,item_key))|{let kind=match e.msg{0=>"empty",0x8060000=>"ability",0x2030000=>"item",crate::gear::MSG=>"weapon_set",_=>"command"};let ability=id.and_then(|id|c.view.abilities.iter().find(|a|a["id"].as_str().is_some_and(|v|v.parse::<i64>().ok()==Some(id)))).map(|a|a["ref"].clone());json!({"index":i+1,"kind":kind,"ability":ability,"item":null,"item_key":item_key,"weapon_set":(kind=="weapon_set").then_some(e.id+1),"command":null,"icon":null,"ui_icon":(e.icon2>=0).then_some(e.icon2)})}).collect::<Vec<_>>()})).collect::<Vec<_>>();
    c.resolve_hotbar_items(&mut after);
    let before = std::mem::replace(&mut c.view.hotbar, after);
    if interested("hotbar.changed") && before != c.view.hotbar {
        c.emit(
            "hotbar.changed",
            json!({"before":before,"after":c.view.hotbar,"changed":["records"]}),
        );
    }
}
