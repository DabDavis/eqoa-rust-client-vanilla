//! Plain owned game values and an ordered commit journal. No Lua at mutation sites.
use serde_json::{Value as Json, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    time::Instant,
};

pub(crate) fn none_windows_json() -> Json {
    json!({
        "mode": "none",
        "game_mode": 0,
        "busy": false,
        "start_menu_open": false,
        "any_window_open": false,
        "active": Json::Null,
        "windows": [],
    })
}

#[derive(Clone, Debug)]
pub(crate) struct View {
    pub in_world: bool,
    pub phase: &'static str,
    pub world_id: Option<i32>,
    pub player: Json,
    pub minimap: Option<crate::modhost::api::map_views::Projection>,
    pub map: Json,
    pub map_markers: Vec<Json>,
    pub player_stats: Option<Json>,
    pub entities: Vec<Json>,
    pub entity_slots: Vec<Option<u32>>,
    /// The entities the native minimap draws as dots, at this frame's drawn positions
    /// `(id, x, z)`: what a minimap hover walks without a record per creature.
    pub dots: Vec<(u32, f32, f32)>,
    pub abilities: Vec<Json>,
    pub group: Json,
    pub hotbar: Vec<Json>,
    pub effects: Option<Vec<Json>>,
    /// The four item containers (`eqoa.inventory/bank/loot/merchant.get`), as the client holds
    /// them; `Null` where the container is unavailable (loot and merchant while closed).
    pub inventory: Json,
    pub bank: Json,
    pub loot: Json,
    pub merchant: Json,
    pub quests: Vec<Json>,
    pub mastery: Option<Json>,
    pub mastery_skills: Option<Vec<Json>>,
    pub mastery_node: Option<Json>,
    pub camera: Json,
    pub camera_compass: Option<f32>,
    pub camera_orbit_x: Option<f32>,
    pub windows_state: Json,
    pub channel: &'static str,
}
impl Default for View {
    fn default() -> Self {
        Self {
            in_world: false,
            phase: "pregame",
            world_id: None,
            player: Json::Null,
            minimap: None,
            map: Json::Null,
            map_markers: Vec::new(),
            player_stats: None,
            entities: Vec::new(),
            entity_slots: Vec::new(),
            dots: Vec::new(),
            abilities: Vec::new(),
            group: json!({"in_group":false,"self_leader":null,"members":[],"raid":[],"invites":[]}),
            hotbar: Vec::new(),
            effects: None,
            inventory: Json::Null,
            bank: Json::Null,
            loot: Json::Null,
            merchant: Json::Null,
            quests: Vec::new(),
            mastery: None,
            mastery_skills: None,
            mastery_node: None,
            camera: Json::Null,
            camera_compass: None,
            camera_orbit_x: None,
            windows_state: none_windows_json(),
            channel: "other",
        }
    }
}

/// Which individual Class Mastery counters have been populated by dump or 0x1402 replies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MasteryFlags {
    pub available_spent: bool,
    pub share: bool,
    pub progress: bool,
    pub stats: bool,
    pub skills: bool,
}

impl MasteryFlags {
    pub fn from_dump(&mut self) {
        self.available_spent = true;
        self.share = true;
        self.progress = true;
        self.stats = true;
    }

    pub fn apply_subop(&mut self, op: u8) {
        match op {
            1 => self.share = true,
            3 => self.available_spent = true,
            4 => self.progress = true,
            5 => {
                self.available_spent = true;
                self.stats = true;
            }
            6 => self.stats = true,
            8 => self.skills = true,
            10 => {
                self.available_spent = true;
                self.stats = true;
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
pub(crate) struct Event {
    pub player_command: bool,
    pub player_action: Option<std::sync::Arc<std::sync::atomic::AtomicU8>>,
    pub name: String,
    pub seq: u64,
    pub time: f64,
    pub tick: u64,
    pub frame: u64,
    pub generation: u64,
    /// shared by every VM the event is published to (a copy of it is a count, not a tree)
    pub data: std::sync::Arc<Json>,
    pub bytes: usize,
    /// Told to this one VM only (the player's paste goes to the mod whose text entry had the keyboard, `input::poll_paste`).
    pub only_vm: Option<u64>,
    /// Told to these VMs only, and still the player's gesture (`input.key`: a key typed while a mod's text editor holds the
    /// keyboard goes to that mod, Escape to the mod window that holds it; `input::route_mod_key_based`). `None`: every VM.
    pub audience: Option<std::sync::Arc<[u64]>>,
}

impl Event {
    pub(in crate::modhost) fn expire_player(&mut self) {
        if let Some(action) = self.player_action.take() {
            action.store(2, std::sync::atomic::Ordering::Release);
        }
        self.player_command = false;
    }
}

pub(crate) struct Core {
    pub view: View,
    pub generation: u64,
    pub tick: u64,
    pub frame: u64,
    pub seq: u64,
    pub combat_total: u64,
    pub words: Option<vi::strtab::StringTable>,
    pub events: VecDeque<Event>,
    pub stream_counts: BTreeMap<String, u64>,
    event_bytes: usize,
    motion_tick: u64,
    pending_player_before: Option<Json>,
    camera_tick: u64,
    pending_camera_before: Option<Json>,
    pub chat: VecDeque<Json>,
    pub stats_received: bool,
    pub effects_received: bool,
    pub entity_worlds: BTreeMap<u32, i32>,
    /// Where an entity was last found in `view.entities`: a hint, checked before it is used, so the
    /// list is scanned only when the hint is wrong.
    pub entity_hint: std::collections::HashMap<u32, usize>,
    pub entity_versions: BTreeMap<u32, u64>,
    pub ability_versions: BTreeMap<String, u64>,
    /// Per item list, the incarnation of each stack by its wire key (`native_items`).
    pub item_versions: BTreeMap<&'static str, BTreeMap<u32, u64>>,
    /// Per item list, the revision the container last published with.
    pub item_revisions: BTreeMap<&'static str, u64>,
    pub quest_revision: u64,
    /// the journal's stamp as of the last capture (`Quests::stamp`), what `drop_quest` queued against
    pub quest_stamp: u32,
    pub window_versions: BTreeMap<String, u64>,
    pub mastery_flags: MasteryFlags,
    pub cm_pending_ops: u16,
    /// `gAttackWords` (the start menu's data), for the attack-type names.
    pub attack_words: Vec<(i32, i64)>,
    pub cooldown_edges: BTreeMap<String, (f64, f64, f64)>,
    pub unknown_lockouts: BTreeMap<u8, (f64, f64, f64)>,
    pub disposition_target: Option<u32>,
    pub selected_target: Option<u32>,
    pub text_channel: &'static str,
    next_version: u64,
    started: Instant,
    source_time: Option<f64>,
}
impl Default for Core {
    fn default() -> Self {
        Self {
            view: View::default(),
            generation: 0,
            tick: 0,
            frame: 0,
            seq: 0,
            combat_total: 0,
            words: None,
            events: VecDeque::new(),
            stream_counts: BTreeMap::new(),
            event_bytes: 0,
            motion_tick: u64::MAX,
            pending_player_before: None,
            camera_tick: u64::MAX,
            pending_camera_before: None,
            chat: VecDeque::new(),
            stats_received: false,
            effects_received: false,
            entity_worlds: BTreeMap::new(),
            entity_hint: std::collections::HashMap::new(),
            entity_versions: BTreeMap::new(),
            ability_versions: BTreeMap::new(),
            item_versions: BTreeMap::new(),
            item_revisions: BTreeMap::new(),
            quest_revision: 0,
            quest_stamp: 0,
            window_versions: BTreeMap::new(),
            mastery_flags: MasteryFlags::default(),
            cm_pending_ops: 0,
            attack_words: Vec::new(),
            cooldown_edges: BTreeMap::new(),
            unknown_lockouts: BTreeMap::new(),
            disposition_target: None,
            selected_target: None,
            text_channel: "system",
            next_version: 0,
            started: Instant::now(),
            source_time: None,
        }
    }
}
thread_local! { pub(crate) static CORE: RefCell<Core> = RefCell::new(Core::default()); }
pub(crate) fn time() -> f64 {
    CORE.with(|c| c.borrow().started.elapsed().as_secs_f64())
}
pub(crate) fn time_unborrowed(c: &Core) -> f64 {
    c.started.elapsed().as_secs_f64()
}
pub(crate) fn presentation() {
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.frame += 1;
        PRESENTATION_COUNT.with(|f| f.set(c.frame));
    });
}
pub(crate) fn iteration(game_step: bool) {
    GAME_STEP.with(|g| {
        let (_, pending) = g.get();
        g.set((true, pending || game_step));
    });
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.tick += u64::from(game_step);
    });
}
// (an iteration has been seen, a game step has passed since the state was last rebuilt)
thread_local! {static GAME_STEP:std::cell::Cell<(bool,bool)>=const{std::cell::Cell::new((false,false))};}
/// Whether the game stepped since the last call (the build's per-frame hook `iteration` says so). Where no
/// iteration was ever run (headless tests) every call is a step, as it was before the gate.
pub(crate) fn take_game_step() -> bool {
    #[cfg(test)]
    if EVERY_CALL_STEPS.with(|e| e.get()) {
        return true;
    }
    GAME_STEP.with(|g| {
        let (seen, pending) = g.get();
        g.set((seen, false));
        !seen || pending
    })
}
/// Whether an event other than the per-frame motion ones (`camera.changed`, `player.changed`) was emitted after
/// `seq`: the state those events describe must be rebuilt before a mod sees them.
pub(crate) fn state_event_since(seq: u64) -> bool {
    CORE.with(|c| {
        c.borrow()
            .events
            .iter()
            .rev()
            .take_while(|e| e.seq > seq)
            .any(|e| !matches!(e.name.as_str(), "camera.changed" | "player.changed"))
    })
}
#[cfg(test)]
thread_local! {static EVERY_CALL_STEPS:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
/// Test seam: every rebuild is a step (the build before the 30 Hz gate), to compare a scripted session with it.
#[cfg(test)]
pub(crate) fn set_every_call_steps_for_test(on: bool) {
    EVERY_CALL_STEPS.with(|e| e.set(on));
}
#[cfg(test)]
pub(crate) fn reset_game_step_for_test() {
    GAME_STEP.with(|g| g.set((false, false)));
}
pub(crate) fn event_seq() -> u64 {
    CORE.with(|c| c.borrow().seq)
}
pub(crate) fn emit(name: &str, data: Json) {
    CORE.with(|c| c.borrow_mut().emit(name, data));
}

impl Core {
    pub(crate) fn receipt_time(&self) -> f64 {
        self.source_time
            .unwrap_or_else(|| self.started.elapsed().as_secs_f64())
    }
    pub(crate) fn next_incarnation(&mut self) -> u64 {
        self.next_version += 1;
        self.next_version
    }

    pub fn emit(&mut self, name: &str, data: Json) {
        self.emit_scoped(name, data, None, None);
    }

    /// `emit`, told to the one VM `only_vm` and to no other (and not a gesture: it carries no player action of its own).
    pub(crate) fn emit_to(&mut self, vm: u64, name: &str, data: Json) {
        self.emit_scoped(name, data, Some(vm), None);
    }

    /// `emit`, told only to the VMs in `audience` (`None`: every VM, as `emit`). Unlike `emit_to` the event keeps its
    /// player gesture: it is the player's own key press, only fewer mods hear it.
    pub(crate) fn emit_for(&mut self, audience: Option<std::sync::Arc<[u64]>>, name: &str, data: Json) {
        self.emit_scoped(name, data, None, audience);
    }

    fn emit_scoped(&mut self, name: &str, data: Json, only_vm: Option<u64>, audience: Option<std::sync::Arc<[u64]>>) {
        let _timed = crate::modhost::perf::section("events.emit");
        match self.stream_counts.get_mut(name) {
            Some(n) => *n += 1,
            None => {
                self.stream_counts.insert(name.into(), 1);
            }
        }
        if name == "combat.hit" {
            self.combat_total += 1;
        }
        self.seq += 1;
        let bytes = json_len(&data) + 128;
        while self.events.len() >= 2048 || self.event_bytes.saturating_add(bytes) > 4 * 1024 * 1024
        {
            let Some(old) = self.events.pop_front() else {
                break;
            };
            self.event_bytes = self.event_bytes.saturating_sub(old.bytes);
        }
        if bytes > 4 * 1024 * 1024 {
            return;
        }
        self.event_bytes += bytes;
        let event = Event {
            player_command: false,
            player_action: (only_vm.is_none()
                && ((name == "input.key"
                    && data["down"] == true
                    && data["synthetic"] != true
                    && data["repeat"] != true)
                    || (name == "pointer.pressed" && data["inside_window"] == true)))
                .then(|| std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0))),
            name: name.into(),
            seq: self.seq,
            time: self
                .source_time
                .unwrap_or_else(|| self.started.elapsed().as_secs_f64()),
            tick: self.tick,
            frame: self.frame,
            generation: self.generation,
            data: std::sync::Arc::new(data),
            bytes,
            only_vm,
            audience,
        };
        crate::modhost::api::events::publish(&event);
        self.events.push_back(event);
    }
    pub(crate) fn player_changed(&mut self, before: Json) {
        if !crate::modhost::api::events::interested("player.changed") {
            self.pending_player_before = None;
            return;
        }
        let motion = [
            "position",
            "velocity",
            "heading",
            "speed",
            "horizontal_speed",
            "location",
        ];
        let non_motion = before
            .as_object()
            .into_iter()
            .flat_map(|v| v.keys())
            .chain(
                self.view
                    .player
                    .as_object()
                    .into_iter()
                    .flat_map(|v| v.keys()),
            )
            .any(|key| !motion.contains(&key.as_str()) && before[key] != self.view.player[key]);
        if non_motion || self.motion_tick != self.tick {
            let before = self.pending_player_before.take().unwrap_or(before);
            self.emit_player_change(before);
        } else if self.pending_player_before.is_none() {
            self.pending_player_before = Some(before);
        }
    }
    fn emit_player_change(&mut self, before: Json) {
        self.motion_tick = self.tick;
        let changed = changed_fields(&before, &self.view.player);
        self.emit(
            "player.changed",
            json!({"before":before,"after":self.view.player,"changed":changed}),
        );
    }
    pub(crate) fn flush_player_motion(&mut self) {
        if !crate::modhost::api::events::interested("player.changed") {
            self.pending_player_before = None;
        } else if self.motion_tick != self.tick {
            if let Some(before) = self.pending_player_before.take() {
                self.emit_player_change(before);
            }
        }
    }
    pub(crate) fn camera_changed(&mut self, before: Json) {
        if !crate::modhost::api::events::interested("camera.changed") {
            self.pending_camera_before = None;
            return;
        }
        if self.camera_tick != self.tick {
            let before = self.pending_camera_before.take().unwrap_or(before);
            self.emit_camera_change(before);
        } else if self.pending_camera_before.is_none() {
            self.pending_camera_before = Some(before);
        }
    }
    fn emit_camera_change(&mut self, before: Json) {
        self.camera_tick = self.tick;
        let changed = changed_fields(&before, &self.view.camera);
        self.emit(
            "camera.changed",
            json!({"before":(!before.is_null()).then_some(before),"after":self.view.camera,"changed":changed}),
        );
    }
    pub(crate) fn flush_camera_motion(&mut self) {
        if !crate::modhost::api::events::interested("camera.changed") {
            self.pending_camera_before = None;
        } else if self.camera_tick != self.tick {
            if let Some(before) = self.pending_camera_before.take() {
                self.emit_camera_change(before);
            }
        }
    }
    pub fn reset(&mut self, reason: &str) {
        crate::modhost::ui::input::reset_input_state_for_world();
        crate::modhost::api::broker::reset_session(reason);
        if self.view.in_world {
            self.emit(
                "world.leaving",
                json!({"reason":reason,"world_id":self.view.world_id}),
            );
        }
        // `world.leaving` comes first (spec section 3); what the world's end closes (held sessions, questions) is
        // told right after it and before `state.reset`, not at the next flush, which would be after `state.reset`.
        crate::modhost::api::window_takeover::release_all();
        for (name, data) in crate::modhost::api::window_sessions::take_outbox() {
            self.emit(name, data);
        }
        self.items_reset_events();
        self.generation += 1;
        self.pending_player_before = None;
        self.motion_tick = u64::MAX;
        self.pending_camera_before = None;
        self.camera_tick = u64::MAX;
        self.entity_worlds.clear();
        self.entity_hint.clear();
        self.entity_versions.clear();
        self.ability_versions.clear();
        self.item_versions.clear();
        self.item_revisions.clear();
        self.quest_revision = 0;
        self.quest_stamp = 0;
        self.window_versions.clear();
        self.mastery_flags = MasteryFlags::default();
        self.cm_pending_ops = 0;
        self.cooldown_edges.clear();
        self.unknown_lockouts.clear();
        self.disposition_target = None;
        self.selected_target = None;
        self.stats_received = false;
        self.effects_received = false;
        self.words = None;
        self.chat.clear();
        self.view = View::default();
        crate::modhost::api::guides::update(self);
        self.emit("state.reset", json!({"in_world":false,"initial":false}));
    }
    pub(crate) fn resolve_hotbar_items(&self, bars: &mut [Json]) {
        let inv_vers = self.item_versions.get("inventory");
        for bar in bars {
            if let Some(slots) = bar["slots"].as_array_mut() {
                for slot in slots {
                    if let Some(key) = slot["item_key"].as_u64().map(|k| k as u32) {
                        slot["item"] = inv_vers
                            .and_then(|m| m.get(&key))
                            .map(|ver| {
                                json!({
                                    "$ref": "item",
                                    "key": format!("inventory:{key}"),
                                    "generation": self.generation,
                                    "incarnation": ver,
                                })
                            })
                            .unwrap_or(Json::Null);
                    }
                    if let Some(obj) = slot.as_object_mut() {
                        obj.remove("item_key");
                    }
                }
            }
        }
    }

    pub(crate) fn assign_window_refs(&mut self, windows_state: &mut Json) {
        let Some(list) = windows_state["windows"].as_array_mut() else {
            self.window_versions.clear();
            windows_state["active"] = Json::Null;
            return;
        };
        let active_keys: Vec<String> = list
            .iter()
            .filter_map(|w| w["_key"].as_str().map(str::to_string))
            .collect();
        self.window_versions
            .retain(|k, _| active_keys.iter().any(|ak| ak == k));
        let mut active_ref = Json::Null;
        for w in list.iter_mut() {
            let key = w["_key"].as_str().unwrap_or("").to_string();
            let version = *self.window_versions.entry(key.clone()).or_insert_with(|| {
                self.next_version += 1;
                self.next_version
            });
            let r = json!({
                "$ref": "window",
                "key": key,
                "generation": self.generation,
                "incarnation": version,
            });
            if w["focused"].as_bool() == Some(true) {
                active_ref = r.clone();
            }
            w["ref"] = r;
            if let Some(rows) = w["rows"].as_array_mut() {
                for row in rows {
                    let item_ref = row["_item_container"]
                        .as_str()
                        .zip(row["_item_key"].as_u64().map(|k| k as u32))
                        .and_then(|(container, item_key)| {
                            self.item_versions
                                .get(container)
                                .and_then(|m| m.get(&item_key))
                                .map(|ver| {
                                    json!({
                                        "$ref": "item",
                                        "key": format!("{container}:{item_key}"),
                                        "generation": self.generation,
                                        "incarnation": ver,
                                    })
                                })
                        });
                    if let Some(ir) = item_ref {
                        row["item"] = ir;
                    }
                    if let Some(obj) = row.as_object_mut() {
                        obj.remove("_item_container");
                        obj.remove("_item_key");
                    }
                }
            }
            if let Some(obj) = w.as_object_mut() {
                obj.remove("_key");
            }
        }
        windows_state["active"] = active_ref;
    }
    pub fn publish(&mut self, mut view: View) {
        let target = view.player["target_id"].as_u64().map(|id| id as u32);
        if target != self.selected_target {
            self.disposition_target = None;
            self.selected_target = target;
            for e in &mut view.entities {
                e["disposition"] = Json::Null;
                e["disposition_name"] = Json::Null;
            }
        }
        let entered = view.in_world && !self.view.in_world;
        if !view.in_world && self.view.in_world {
            self.reset(if view.phase == "disconnected" {
                "disconnect"
            } else {
                "zone"
            });
        }
        if entered && self.generation == 0 {
            self.generation = 1;
        }
        self.entity_versions.retain(|id, _| {
            view.entities
                .iter()
                .any(|r| r["id"].as_u64() == Some(*id as u64))
        });
        for r in &mut view.entities {
            let id = r["id"].as_u64().unwrap_or(0) as u32;
            let version = *self.entity_versions.entry(id).or_insert_with(|| {
                self.next_version += 1;
                self.next_version
            });
            r["ref"] = json!({"$ref":"entity","key":id.to_string(),"generation":self.generation,"incarnation":version});
        }
        self.ability_versions
            .retain(|id, _| view.abilities.iter().any(|r| r["id"].as_str() == Some(id)));
        for r in &mut view.abilities {
            let id = r["id"].as_str().unwrap_or("").to_string();
            let version = *self.ability_versions.entry(id.clone()).or_insert_with(|| {
                self.next_version += 1;
                self.next_version
            });
            r["ref"] = json!({"$ref":"ability","key":id,"generation":self.generation,"incarnation":version});
        }
        let refs = view
            .entities
            .iter()
            .filter_map(|e| Some((e["id"].as_u64()?, e["ref"].clone())))
            .collect::<BTreeMap<_, _>>();
        let entity_ref = |id: &Json| {
            id.as_u64()
                .and_then(|id| refs.get(&id))
                .cloned()
                .unwrap_or(Json::Null)
        };
        if view.player.is_object() {
            view.player["entity"] = entity_ref(&view.player["id"]);
            view.player["mastery"] = view.mastery.clone().unwrap_or(Json::Null);
        }
        if view.windows_state.is_object() {
            self.assign_window_refs(&mut view.windows_state);
        }
        let quests_same = view.quests.len() == self.view.quests.len()
            && view
                .quests
                .iter()
                .zip(&self.view.quests)
                .all(|(a, b)| a["index"] == b["index"] && a["title"] == b["title"]);
        if !quests_same || self.quest_revision == 0 {
            self.quest_revision += 1;
        }
        for q in &mut view.quests {
            let key = q["index"].as_u64().unwrap_or(0).to_string();
            q["ref"] = json!({"$ref":"quest","key":key,"generation":self.generation,"incarnation":self.quest_revision});
        }
        if let Some(members) = view.group["members"].as_array_mut() {
            for m in members {
                m["entity"] = entity_ref(&m["id"]);
            }
        }
        for bar in &mut view.hotbar {
            if let Some(slots) = bar["slots"].as_array_mut() {
                for slot in slots {
                    if let Some(id) = slot["ability_id"].as_str() {
                        slot["ability"] = view
                            .abilities
                            .iter()
                            .find(|r| r["id"].as_str() == Some(id))
                            .map(|r| r["ref"].clone())
                            .unwrap_or(Json::Null);
                    }
                    slot.as_object_mut().unwrap().remove("ability_id");
                }
            }
        }
        if entered {
            if self.generation == 0 {
                self.generation = 1;
            }
            self.emit(
                "world.entered",
                json!({"world_id":view.world_id,"initial":false}),
            );
            self.emit("state.reset", json!({"in_world":true,"initial":false}));
        }
        let mut before = self.view.map.clone();
        let mut after = view.map.clone();
        if let Some(m) = before.as_object_mut() {
            m.remove("revision");
        }
        if let Some(m) = after.as_object_mut() {
            m.remove("revision");
        }
        let revision = self.view.map["revision"].as_u64().unwrap_or(0);
        if view.map.is_object() {
            view.map["revision"] = json!(revision + u64::from(before != after));
        }
        if before != after {
            self.emit("map.changed", json!({"before":self.view.map,"after":view.map,"changed":changed_fields(&before,&after)}));
        }
        let item_changes = self.items_prepare(&mut view, entered);
        self.resolve_hotbar_items(&mut view.hotbar);
        let previous = std::mem::replace(&mut self.view, view);
        self.items_emit(item_changes);
        crate::modhost::api::guides::update(self);
        if self.view.in_world && previous.player_stats != self.view.player_stats {
            self.emit("player.stats_changed", json!({}));
        }
        if !entered && self.view.in_world {
            if previous.quests != self.view.quests {
                self.emit(
                    "quests.changed",
                    json!({"before":previous.quests,"after":self.view.quests,"changed":["records"]}),
                );
            }
            if previous.mastery != self.view.mastery {
                let before = previous.mastery.as_ref().unwrap_or(&Json::Null);
                let after = self.view.mastery.as_ref().unwrap_or(&Json::Null);
                self.emit(
                    "mastery.changed",
                    json!({"before":previous.mastery,"after":self.view.mastery,"changed":changed_fields(before,after)}),
                );
            }
        }

        if !entered && self.view.in_world {
            if previous.player["target_id"] != self.view.player["target_id"] {
                let before = previous
                    .entities
                    .iter()
                    .find(|e| e["id"] == previous.player["target_id"])
                    .map(|e| e["ref"].clone());
                let after = self
                    .view
                    .entities
                    .iter()
                    .find(|e| e["id"] == self.view.player["target_id"])
                    .map(|e| e["ref"].clone());
                self.emit("target.changed", json!({"before":before,"after":after}));
            }
            if previous.player != self.view.player {
                self.player_changed(previous.player);
            }
            if !self.view.camera.is_null() && previous.camera != self.view.camera {
                self.camera_changed(previous.camera);
            }
            if previous.windows_state != self.view.windows_state {
                let changed = changed_fields(&previous.windows_state, &self.view.windows_state);
                self.emit(
                    "windows.changed",
                    json!({"before":previous.windows_state,"after":self.view.windows_state,"changed":changed}),
                );
            }
        }
    }
}
pub(crate) fn changed_fields(before: &Json, after: &Json) -> Vec<String> {
    if before.is_array() || after.is_array() {
        return vec!["records".into()];
    }
    // the keys whose value differs (a missing one reads as null), sorted
    let empty = serde_json::Map::new();
    let (b, a) = (before.as_object().unwrap_or(&empty), after.as_object().unwrap_or(&empty));
    let mut keys: Vec<&String> = a.iter().filter(|(k, v)| b.get(*k).unwrap_or(&Json::Null) != *v).map(|(k, _)| k).collect();
    keys.extend(b.iter().filter(|(k, v)| !a.contains_key(*k) && !v.is_null()).map(|(k, _)| k));
    keys.sort_unstable();
    keys.into_iter().cloned().collect()
}

/// The length `serde_json` writes for `value`, worked out without writing it (every event's size is
/// counted for the queue limits, and an entity event is two whole records).
pub(crate) fn json_len(value: &Json) -> usize {
    use std::fmt::Write;
    struct Count(usize);
    impl Write for Count {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0 += s.len();
            Ok(())
        }
    }
    fn string(s: &str) -> usize {
        2 + s
            .bytes()
            .map(|b| match b {
                b'"' | b'\\' | 0x08 | 0x09 | 0x0a | 0x0c | 0x0d => 2,
                0..=0x1f => 6,
                _ => 1,
            })
            .sum::<usize>()
    }
    match value {
        Json::Null => 4,
        Json::Bool(true) => 4,
        Json::Bool(false) => 5,
        Json::Number(n) => {
            let mut c = Count(0);
            let _ = write!(c, "{n}");
            c.0
        }
        Json::String(s) => string(s),
        Json::Array(items) => 2 + items.len().saturating_sub(1) + items.iter().map(json_len).sum::<usize>(),
        Json::Object(fields) => {
            2 + fields.len().saturating_sub(1) + fields.iter().map(|(k, v)| string(k) + 1 + json_len(v)).sum::<usize>()
        }
    }
}

pub(crate) fn observe_text(text: &str, color: [f32; 4]) {
    observe_text_from(text, color, None);
}

/// `ChatMessage.sender` for a line: the player's name as the game's own chat reads it (`Play::speaker_of`: where the
/// name lies in the line, in UTF-16 units; `chat::speaker`), without the tags before it, so a tell to it is
/// `/tell <sender> `. None for a line no player speaks (a creature's, a system line) and for the player's own.
fn sender_of(text: &str, speaker: Option<(u16, u16)>) -> Option<String> {
    let (at, len) = speaker?;
    let wide: Vec<u16> = text.encode_utf16().collect();
    let name = String::from_utf16_lossy(wide.get(at as usize..at as usize + len as usize)?);
    Some(crate::chat::plain_name(&name).to_owned()).filter(|n| !n.is_empty())
}

/// `observe_text` with the line's speaker (`Play::speaker_of`): the `sender` of the message.
pub(crate) fn observe_text_from(text: &str, color: [f32; 4], speaker: Option<(u16, u16)>) {
    if !capture_requested() {
        return;
    }
    let sender = sender_of(text, speaker);
    let mut end = text.len().min(8192);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = text[..end].to_owned();
    let channel = CORE.with(|c| c.borrow().text_channel);
    // What the chat box's tabs sort a line by (`chat::kind_of`)
    let kind = crate::chat::kind_of(&text, color).key();
    let links = crate::modhost::api::start_chat::take_line_links(&text);
    defer(text.len() + 256, move |c| {
        let mut message = json!({"seq":c.seq+1,"time":c.source_time.unwrap_or_else(||time_unborrowed(c)),"text":text,"color":{"r":color[0],"g":color[1],"b":color[2],"a":color[3]},"channel":channel,"sender":sender,"kind":kind});
        message["links"] = json!(links);
        if c.chat.len() == 1000 {
            c.chat.pop_front();
        }
        c.chat.push_back(message.clone());
        c.emit("chat.message", message);
    });
}
pub(crate) fn observe_hit(attacker: u32, defender: u32, amount: i32, color: Option<[u8; 3]>) {
    observe_hit_tagged(attacker, defender, amount, color, None);
}
/// `observe_hit` with the server's tag byte of the figure as `(pet, merc)` and no kind: see [`observe_hit_numbered`].
pub(crate) fn observe_hit_tagged(attacker: u32, defender: u32, amount: i32, color: Option<[u8; 3]>, tag: Option<(bool, bool)>) {
    observe_hit_numbered(attacker, defender, amount, color, tag.map(|(pet, merc)| net::session::NumberTag { kind: 0, pet, merc }));
}

/// `combat.hit`'s `hit_kind` from a tag's kind bits (`net::session::NumberTag::kind`); nil for a kind not known (0, 8 up).
pub(crate) fn hit_kind(kind: u8) -> Option<&'static str> {
    Some(match kind {
        1 => "swing",
        2 => "spell",
        3 => "dot",
        4 => "shield",
        5 => "proc",
        6 => "heal",
        7 => "hot",
        _ => return None,
    })
}

/// `observe_hit` with the server's tag of the figure (`net::session::NumberTag`): a server that tags the numbers
/// tells a pet's or a merc's hit with the player as its attacker, so the ids alone cannot say who made it
/// (`combat.hit`'s `by_player` and `from_merc`). `attribution` says how they were found: `"tag"` (the tag was read),
/// `"id"` (no tag, but the attacker is not the player's id, so it follows from the ids that the player did not make
/// it) or `"unknown"` (no tag and the attacker is the player's id: a pet's or merc's hit credited to the player cannot
/// be told from the player's own, so `by_player` and `from_merc` are nil, never a guess).
pub(crate) fn observe_hit_numbered(attacker: u32, defender: u32, amount: i32, color: Option<[u8; 3]>, tag: Option<net::session::NumberTag>) {
    defer(256, move |c| {
        let me = c.view.player["id"].as_u64();
        let pet = c.view.player["pet_id"].as_u64();
        let outgoing = me == Some(attacker as u64);
        let (attribution, by_player, from_merc) = match tag {
            Some(t) => ("tag", json!(outgoing && !t.pet && !t.merc), json!(t.merc)),
            // the player's own id must be known to say a hit is not the player's from the ids alone
            None if me.is_some() && !outgoing => ("id", json!(false), json!(false)),
            None => ("unknown", Json::Null, Json::Null),
        };
        let hit_kind = tag.and_then(|t| hit_kind(t.kind));
        c.emit("combat.hit",json!({"attacker_id":attacker,"defender_id":defender,"amount":amount.unsigned_abs(),"kind":if amount>0 {"heal"}else{"damage"},"color":color,"outgoing":outgoing,"incoming":me==Some(defender as u64),"from_pet":pet==Some(attacker as u64),"to_pet":pet==Some(defender as u64),"by_player":by_player,"from_merc":from_merc,"attribution":attribution,"hit_kind":hit_kind}));
    });
}

thread_local! {
    static MANAGER_DEMAND: std::cell::Cell<Option<u64>> = const {std::cell::Cell::new(None)};
    static PRESENTATION_COUNT: std::cell::Cell<u64> = const {std::cell::Cell::new(0)};
    #[cfg(test)]
    static FIXTURE_DEMAND: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};
}
pub(crate) fn manager_demand(wanted: bool) {
    MANAGER_DEMAND
        .with(|d| d.set(wanted.then(|| PRESENTATION_COUNT.with(|f| f.get().saturating_add(1)))));
}
#[cfg(test)]
pub(crate) fn fixture_demand(wanted: bool) {
    FIXTURE_DEMAND.with(|d| d.set(wanted));
}
pub(crate) fn capture_requested() -> bool {
    #[cfg(test)]
    if FIXTURE_DEMAND.with(|d| d.get()) {
        return true;
    }
    MANAGER_DEMAND.with(|d| {
        let wanted = d
            .get()
            .is_some_and(|until| PRESENTATION_COUNT.with(|f| f.get() <= until));
        if !wanted {
            d.set(None);
        }
        wanted
    }) || crate::modhost::api::events::has_consumers()
}

// Source sites enqueue only compact owned Rust values. Serialization runs at Lua boundaries.
type PendingApply = Box<dyn FnOnce(&mut Core)>;
struct Pending {
    apply: PendingApply,
    time: f64,
    generation: u64,
    tick: u64,
    frame: u64,
    bytes: usize,
}
#[derive(Default)]
struct Deferred {
    queue: VecDeque<Pending>,
    bytes: usize,
    lost: u64,
    flushing: bool,
}
thread_local! {static DEFERRED:RefCell<Deferred>=RefCell::new(Deferred::default());}
pub(crate) fn defer(bytes: usize, apply: impl FnOnce(&mut Core) + 'static) {
    if !capture_requested() {
        return;
    }
    let (time, tick, frame, generation) = CORE.with(|c| {
        let c = c.borrow();
        (time_unborrowed(&c), c.tick, c.frame, c.generation)
    });
    let dropped = DEFERRED.with(|d| {
        let mut d = d.borrow_mut();
        let before = d.lost;
        while d.queue.len() >= 8192 || d.bytes.saturating_add(bytes) > 32 * 1024 * 1024 {
            let Some(old) = d.queue.pop_front() else {
                break;
            };
            d.bytes = d.bytes.saturating_sub(old.bytes);
            d.lost += 1;
            CAPTURE_EPOCH.with(|e| e.set(e.get().wrapping_add(1)));
        }
        if bytes > 32 * 1024 * 1024 {
            d.lost += 1;
            CAPTURE_EPOCH.with(|e| e.set(e.get().wrapping_add(1)));
            return d.lost - before;
        }
        d.bytes += bytes;
        d.queue.push_back(Pending {
            apply: Box::new(apply),
            time,
            generation,
            tick,
            frame,
            bytes,
        });
        d.lost - before
    });
    if dropped != 0 {
        crate::modhost::api::events::capture_diagnostic(
            "quota",
            &format!(
                "source.capture overflow discarded {dropped} pending deltas in this batch; current-state bootstrap required"
            ),
        );
    }
}

/// Pending deltas discarded inside the core never became events, so they have no event numbers:
/// `events.dropped` gives the count and the stream, and no `first_seq`/`last_seq`.
fn source_loss(c: &mut Core, count: u64, stream: &str) {
    if count == 0 {
        return;
    }
    c.emit("events.dropped", json!({"count":count,"streams":[stream]}));
}
fn generation_loss(c: &mut Core, count: u64) {
    if count != 0 {
        crate::modhost::api::events::capture_diagnostic(
            "cancelled",
            &format!(
                "source.generation discarded {count} pending deltas after the world generation changed"
            ),
        );
        source_loss(c, count, "source.generation");
    }
}
pub(crate) fn flush_deferred() {
    crate::modhost::ui::input::poll_paste();
    crate::modhost::api::window_sessions::flush_outbox();
    // An empty flush (no queued capture, nothing lost, no guide to check) changes nothing: skip the timer, the
    // CORE borrow and `guides::update`. Runs once per VM per frame, so this is the common case.
    let idle = DEFERRED.with(|d| {
        let d = d.borrow();
        !d.flushing && d.queue.is_empty() && d.lost == 0
    });
    let idle = idle && crate::modhost::api::guides::none_set();
    if idle {
        return;
    }
    let _timed = crate::modhost::perf::section("deferred.flush");
    let batch = DEFERRED.with(|d| {
        let mut d = d.borrow_mut();
        if d.flushing {
            return None;
        }
        d.flushing = true;
        d.bytes = 0;
        Some((std::mem::take(&mut d.queue), std::mem::take(&mut d.lost)))
    });
    let Some((batch, lost)) = batch else { return };
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        let saved = (c.tick, c.frame, c.source_time);
        if lost != 0 {
            source_loss(&mut c, lost, "source.capture");
            let world = c.view.in_world;
            c.emit("state.reset", json!({"in_world":world,"initial":false}));
        }
        let stale = batch
            .iter()
            .filter(|p| p.generation != c.generation)
            .count() as u64;
        generation_loss(&mut c, stale);
        for pending in batch {
            if pending.generation != c.generation {
                continue;
            }
            c.tick = pending.tick;
            c.frame = pending.frame;
            c.source_time = Some(pending.time);
            (pending.apply)(&mut c);
        }
        crate::modhost::api::guides::update(&mut c);
        (c.tick, c.frame, c.source_time) = saved;
    });
    DEFERRED.with(|d| d.borrow_mut().flushing = false);
}
#[cfg(test)]
pub(crate) fn deferred_len() -> usize {
    DEFERRED.with(|d| d.borrow().queue.len())
}
pub(crate) fn discard_deferred() {
    let has_queue = DEFERRED.with(|d| !d.borrow().queue.is_empty());
    let stale = if has_queue {
        let generation = CORE.with(|c| c.borrow().generation);
        DEFERRED.with(|d| {
            d.borrow()
                .queue
                .iter()
                .filter(|p| p.generation != generation)
                .count() as u64
        })
    } else {
        0
    };
    DEFERRED.with(|d| {
        let mut d = d.borrow_mut();
        d.queue.clear();
        d.bytes = 0;
        d.lost = 0;
    });
    if stale != 0 {
        CORE.with(|c| generation_loss(&mut c.borrow_mut(), stale));
    }
}

#[cfg(test)]
pub(crate) fn fixture_requested() -> bool {
    FIXTURE_DEMAND.with(|d| d.get())
}

thread_local! {static CAPTURE_EPOCH:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
pub(crate) fn capture_epoch() -> u64 {
    CAPTURE_EPOCH.with(|e| e.get())
}
pub(crate) fn invalidate_capture() {
    CAPTURE_EPOCH.with(|e| e.set(e.get().wrapping_add(1)));
    discard_deferred();
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.pending_player_before = None;
        c.motion_tick = u64::MAX;
        c.pending_camera_before = None;
        c.camera_tick = u64::MAX;
        c.unknown_lockouts.clear();
    });
}

pub(crate) fn unknown_lockout(key: u8, lockout: f64) {
    defer(256, move |c| {
        let previous = c.unknown_lockouts.get(&key).copied();
        let old = previous.map_or(0., |v| v.2);
        if old == lockout {
            return;
        }
        let now = c.receipt_time();
        if lockout == 0. {
            c.unknown_lockouts.remove(&key);
        } else {
            c.unknown_lockouts
                .insert(key, (previous.map_or(now, |v| v.0), now, lockout));
        }
        c.emit(
            if lockout == 0. {
                "cooldown.ended"
            } else if old == 0. {
                "cooldown.started"
            } else {
                "cooldown.updated"
            },
            json!({"ability":null,"ability_id":null,"display_key":key,"lockout":lockout}),
        );
    });
}
