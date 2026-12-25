//! Managed desired visibility is separate from the standalone effective registry.
use crate::modhost::ui::claims::{self, HealthBarClaimsRegistry, HealthSnapshot, InstanceToken};
#[cfg(test)]
use crate::modhost::vm::host::Host;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

pub const ALL_UI_ELEMENTS: &[&str] = &[
    "health_bar",
    "power_bar",
    "main_exp_bar",
    "secondary_exp_bar",
    "compass_face",
    "compass_back",
    "target_nameplate",
    "group_member_panel",
    "group_compass_marks",
    "pet_panel",
    "chat_window",
    "hotbar_draw_compact",
    "hotbar_draw_expanded",
    "active_effects",
];

/// Shared registry tracking suppression claims across all HUD elements.
#[derive(Default, Debug)]
pub struct HudClaimsRegistry {
    // element_name -> (InstanceToken -> HashSet<owner_label>)
    pub(in crate::modhost::ui) claims: HashMap<String, HashMap<InstanceToken, HashSet<String>>>,
    pub(in crate::modhost::ui) identities: HashMap<InstanceToken, String>,
}

impl HudClaimsRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_hidden(&self, element: &str) -> bool {
        self.claims.get(element).map_or(false, |instances| {
            instances.values().any(|set| !set.is_empty())
        })
    }

    pub fn release_instance(&mut self, token: InstanceToken) {
        for instances in self.claims.values_mut() {
            instances.remove(&token);
        }
    }

    pub fn disable(&mut self, element: &str, token: InstanceToken, owner: &str) {
        self.claims
            .entry(element.to_string())
            .or_default()
            .entry(token)
            .or_default()
            .insert(owner.to_string());
    }

    #[allow(dead_code)]
    pub fn enable(&mut self, element: &str, token: InstanceToken, owner: &str) {
        if let Some(instances) = self.claims.get_mut(element) {
            if let Some(set) = instances.get_mut(&token) {
                set.remove(owner);
                if set.is_empty() {
                    instances.remove(&token);
                }
            }
        }
    }

    pub fn get_hidden_by(&self, element: &str) -> Vec<String> {
        let mut owners = Vec::new();
        if let Some(instances) = self.claims.get(element) {
            for set in instances.values() {
                for label in set {
                    if !owners.contains(label) {
                        owners.push(label.clone());
                    }
                }
            }
        }
        owners.sort();
        owners
    }

    #[allow(dead_code)]
    pub fn total_claims_count(&self) -> usize {
        self.claims
            .values()
            .map(|instances| instances.values().map(|set| set.len()).sum::<usize>())
            .sum()
    }
}

thread_local! {
    /// Each running mod's VM with the instance its hide claims are kept under and the registry they are in. Entries of a mod that is gone are dropped
    /// on the next look.
    pub(in crate::modhost::ui) static HOLDERS: RefCell<Vec<(u64, InstanceToken, std::rc::Weak<RefCell<HudClaimsRegistry>>)>> = const { RefCell::new(Vec::new()) };
}

pub(in crate::modhost::ui) struct Intent {
    pub(in crate::modhost::ui) desired: HashMap<String, HashSet<String>>,
    pub(in crate::modhost::ui) active: bool,
    pub(in crate::modhost::ui) suspended: bool,
    pub(in crate::modhost::ui) token: InstanceToken,
    pub(in crate::modhost::ui) registry: Rc<RefCell<HealthBarClaimsRegistry>>,
    pub(in crate::modhost::ui) hud_claims: Rc<RefCell<HudClaimsRegistry>>,
    native_generation: u64,
}

impl Intent {
    fn project(&self, snapshot: HealthSnapshot) {
        let mut health_reg = self.registry.borrow_mut();
        let mut hud_reg = self.hud_claims.borrow_mut();
        health_reg.release_instance(self.token);
        hud_reg.release_instance(self.token);
        if self.active && !self.suspended && snapshot.is_available() {
            for (element, labels) in &self.desired {
                for label in labels {
                    hud_reg.disable(element, self.token, label);
                    if element == "health_bar" {
                        health_reg
                            .disable(self.token, Some(label), true)
                            .expect("bounded validated intent");
                    }
                }
            }
        }
    }
}

pub(crate) struct VisibilityLease {
    pub snapshot: Rc<Cell<HealthSnapshot>>,
    pub(in crate::modhost::ui) intent: Rc<RefCell<Intent>>,
}

impl VisibilityLease {
    pub fn new(
        registry: Rc<RefCell<HealthBarClaimsRegistry>>,
    ) -> Result<Self, crate::modhost::ui::claims::TokenExhaustionError> {
        Self::with_hud_claims(registry, Rc::new(RefCell::new(HudClaimsRegistry::new())))
    }

    pub fn with_hud_claims(
        registry: Rc<RefCell<HealthBarClaimsRegistry>>,
        hud_claims: Rc<RefCell<HudClaimsRegistry>>,
    ) -> Result<Self, crate::modhost::ui::claims::TokenExhaustionError> {
        Ok(Self {
            snapshot: Rc::new(Cell::new(HealthSnapshot::unavailable())),
            intent: Rc::new(RefCell::new(Intent {
                desired: HashMap::new(),
                active: false,
                suspended: false,
                token: InstanceToken::next()?,
                registry,
                hud_claims,
                native_generation: 0,
            })),
        })
    }

    pub fn update(&self, health: HealthSnapshot, active: bool) {
        self.snapshot.set(health);
        let mut intent = self.intent.borrow_mut();
        let (world, generation) = crate::modhost::api::core::CORE.with(|c| {
            let c = c.borrow();
            (c.view.in_world, c.generation)
        });
        if !world || generation != intent.native_generation {
            for labels in intent.desired.values_mut() {
                labels.retain(|label| !label.starts_with("eqoa:"));
            }
            intent.native_generation = generation;
        }
        intent.active = active;
        intent.suspended = false;
        intent.project(health);
    }

    pub fn suspend(&self) {
        let mut i = self.intent.borrow_mut();
        i.suspended = true;
        i.project(self.snapshot.get());
    }

    pub fn clear(&self) {
        let mut i = self.intent.borrow_mut();
        i.active = false;
        i.desired.clear();
        i.project(self.snapshot.get());
    }
}

impl Drop for VisibilityLease {
    fn drop(&mut self) {
        self.clear();
    }
}

pub(in crate::modhost::ui) fn disable_element(
    intent: &mut Intent,
    snapshot: HealthSnapshot,
    element: &str,
    owner: Option<String>,
) -> mlua::Result<bool> {
    let label = owner.as_deref().unwrap_or(claims::ANONYMOUS_OWNER);
    if label.len() > claims::MAX_OWNER_LABEL_BYTES {
        return Err(mlua::Error::runtime("owner label exceeds 128 bytes limit"));
    }
    if !intent.active {
        return Ok(false);
    }
    let set = intent.desired.entry(element.to_string()).or_default();
    if !set.contains(label) && set.len() >= claims::MAX_OWNERS_PER_VM {
        return Err(mlua::Error::runtime(
            "VM owner claims limit exceeded (max 32)",
        ));
    }
    set.insert(label.to_owned());
    intent.project(snapshot);
    Ok(snapshot.is_available() && !intent.suspended)
}

pub(in crate::modhost::ui) fn enable_element(
    intent: &mut Intent,
    snapshot: HealthSnapshot,
    element: &str,
    owner: Option<String>,
) -> bool {
    let label = owner.as_deref().unwrap_or(claims::ANONYMOUS_OWNER);
    if let Some(set) = intent.desired.get_mut(element) {
        set.remove(label);
    }
    intent.project(snapshot);
    true
}


pub(crate) const CLASS_ICON_TEX_IDS: [u32; 15] = [
    0x17, // 0: Warrior
    0x13, // 1: Ranger
    0x12, // 2: Paladin
    0x15, // 3: Shadowknight
    0x10, // 4: Monk
    0x0B, // 5: Bard
    0x14, // 6: Rogue
    0x0D, // 7: Druid
    0x16, // 8: Shaman
    0x0C, // 9: Cleric
    0x0F, // 10: Magician
    0x11, // 11: Necromancer
    0x0E, // 12: Enchanter
    0x18, // 13: Wizard
    0xFB, // 14: Alchemist
];

pub(crate) fn disposition_tex_id(d: i64) -> u32 {
    if d <= 1 {
        0x73
    } else if (4..=6).contains(&d) {
        0x75
    } else {
        0x74
    }
}





pub(crate) fn native_leaves(element: &str) -> Option<Vec<&'static str>> {
    Some(match element {
        "minimap" => vec!["minimap"],
        "player" => vec![
            "health_bar",
            "power_bar",
            "main_exp_bar",
            "secondary_exp_bar",
            "compass_face",
            "compass_back",
            "group_compass_marks",
        ],
        "health" => vec!["health_bar"],
        "power" => vec!["power_bar"],
        "experience_main" => vec!["main_exp_bar"],
        "experience_secondary" => vec!["secondary_exp_bar"],
        "compass" => vec!["compass_face", "compass_back"],
        "target" => vec!["target_nameplate"],
        "group_panel" => vec!["group_member_panel"],
        "group_markers" => vec!["group_compass_marks"],
        "raid_list" => vec!["raid_list"],
        "pet" => vec!["pet_panel"],
        "effects" => vec!["active_effects"],
        "hotbar" => vec!["hotbar_draw_compact", "hotbar_draw_expanded"],
        "spell_bars" => vec!["spell_bars"],
        "utility_bars" => vec!["utility_bars"],
        "chat" => vec!["chat_window"],
        "quest_tracker" => vec!["quest_tracker"],
        "dps_meter" => vec!["dps_meter"],
        "breath" => vec!["breath"],
        // What the game draws in the world, for a mod that draws its own
        "name_plates" => vec!["name_plates"],
        "damage_numbers" => vec!["damage_numbers"],
        "target_rings" => vec!["target_rings"],
        // the game's own Stat Window (F4, `/stats`), which a stats window mod replaces
        "stat_window" => vec!["stat_window"],
        "all" => ALL_UI_ELEMENTS.to_vec(),
        "all_pieces" => {
            let mut all = ALL_UI_ELEMENTS.to_vec();
            all.extend_from_slice(&[
                "raid_list",
                "quest_tracker",
                "dps_meter",
                "breath",
                "spell_bars",
                "utility_bars",
            ]);
            all
        }
        _ => return None,
    })
}

pub(in crate::modhost) fn is_hud_disclosure(token: &str) -> bool {
    token.strip_prefix("hud.").is_some_and(|piece| native_leaves(piece).is_some())
}


#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct PublishedVisibility {
    pub minimap: bool,
    pub health_bar: bool,
    pub power_bar: bool,
    pub main_exp_bar: bool,
    pub secondary_exp_bar: bool,
    pub compass: bool,
    pub target: bool,
    pub group_panel: bool,
    pub group_compass_marks: bool,
    pub raid_list: bool,
    pub pet: bool,
    pub chat: bool,
    pub ability_bar: bool,
    pub spell_bars: bool,
    pub utility_bars: bool,
    pub active_effects: bool,
    pub quest_tracker: bool,
    pub dps_meter: bool,
    pub breath: bool,
    pub name_plates: bool,
    pub damage_numbers: bool,
    pub target_rings: bool,
    pub stat_window: bool,
}

#[allow(dead_code)]
impl PublishedVisibility {
    pub fn player_hidden(&self) -> bool {
        self.compass
            && self.health_bar
            && self.power_bar
            && self.main_exp_bar
            && self.secondary_exp_bar
    }

    pub fn any_hidden(&self) -> bool {
        self.minimap
            || self.health_bar
            || self.power_bar
            || self.main_exp_bar
            || self.secondary_exp_bar
            || self.compass
            || self.target
            || self.group_panel
            || self.group_compass_marks
            || self.raid_list
            || self.pet
            || self.chat
            || self.ability_bar
            || self.spell_bars
            || self.utility_bars
            || self.active_effects
            || self.quest_tracker
            || self.dps_meter
            || self.breath
            || self.name_plates
            || self.damage_numbers
            || self.target_rings
            || self.stat_window
    }
}

const REPORT_ELEMENTS: &[&str] = &[
    "health_bar",
    "power_bar",
    "main_exp_bar",
    "secondary_exp_bar",
    "compass_face",
    "compass_back",
    "target_nameplate",
    "group_member_panel",
    "group_compass_marks",
    "pet_panel",
    "chat_window",
    "hotbar_draw_compact",
    "hotbar_draw_expanded",
    "active_effects",
    "raid_list",
    "quest_tracker",
    "dps_meter",
    "breath",
    "spell_bars",
    "utility_bars",
    "name_plates",
    "damage_numbers",
    "target_rings",
    "stat_window",
];

thread_local! {
    static REPORT_CLAIMS: Cell<u32> = const { Cell::new(0) };
    static PLAY_READY: Cell<bool> = const { Cell::new(true) };
    static PUBLISHED_VIS: Cell<PublishedVisibility> = const { Cell::new(PublishedVisibility {
        minimap: false,
        health_bar: false,
        power_bar: false,
        main_exp_bar: false,
        secondary_exp_bar: false,
        compass: false,
        target: false,
        group_panel: false,
        group_compass_marks: false,
        raid_list: false,
        pet: false,
        chat: false,
        ability_bar: false,
        spell_bars: false,
        utility_bars: false,
        active_effects: false,
        quest_tracker: false,
        dps_meter: false,
        breath: false,
        name_plates: false,
        damage_numbers: false,
        target_rings: false,
        stat_window: false,
    }) };
}

pub(crate) fn publish(hidden: bool) {
    REPORT_CLAIMS.set(u32::from(hidden));
    PLAY_READY.set(true);
    PUBLISHED_VIS.set(PublishedVisibility {
        health_bar: hidden,
        ..PublishedVisibility::default()
    });
    crate::modhost::ui::hud_parts::sync_held();
}

pub(crate) fn publish_claims(claims: &HudClaimsRegistry) {
    REPORT_CLAIMS.set(
        REPORT_ELEMENTS
            .iter()
            .enumerate()
            .fold(0u32, |bits, (i, element)| {
                bits | (u32::from(claims.is_hidden(element)) << i)
            }),
    );
    PLAY_READY.set(true);
    PUBLISHED_VIS.set(PublishedVisibility {
        minimap: claims.is_hidden("minimap"),
        health_bar: claims.is_hidden("health_bar"),
        power_bar: claims.is_hidden("power_bar"),
        main_exp_bar: claims.is_hidden("main_exp_bar"),
        secondary_exp_bar: claims.is_hidden("secondary_exp_bar"),
        compass: claims.is_hidden("compass_face") || claims.is_hidden("compass_back"),
        target: claims.is_hidden("target_nameplate"),
        group_panel: claims.is_hidden("group_member_panel"),
        group_compass_marks: claims.is_hidden("group_compass_marks"),
        raid_list: claims.is_hidden("raid_list"),
        pet: claims.is_hidden("pet_panel"),
        chat: claims.is_hidden("chat_window"),
        ability_bar: claims.is_hidden("hotbar_draw_compact")
            || claims.is_hidden("hotbar_draw_expanded"),
        spell_bars: claims.is_hidden("spell_bars"),
        utility_bars: claims.is_hidden("utility_bars"),
        active_effects: claims.is_hidden("active_effects"),
        quest_tracker: claims.is_hidden("quest_tracker"),
        dps_meter: claims.is_hidden("dps_meter"),
        breath: claims.is_hidden("breath"),
        name_plates: claims.is_hidden("name_plates"),
        damage_numbers: claims.is_hidden("damage_numbers"),
        target_rings: claims.is_hidden("target_rings"),
        stat_window: claims.is_hidden("stat_window"),
    });
    crate::modhost::ui::hud_parts::sync_held();
}

pub(crate) fn set_play_ready(ready: bool) {
    PLAY_READY.set(ready);
    crate::modhost::ui::hud_parts::sync_held();
}

pub(crate) fn effective_visibility() -> PublishedVisibility {
    if PLAY_READY.get() {
        PUBLISHED_VIS.get()
    } else {
        PublishedVisibility::default()
    }
}

pub(crate) fn published_visibility() -> PublishedVisibility {
    PUBLISHED_VIS.get()
}

pub(crate) fn report_claims() -> String {
    let bits = REPORT_CLAIMS.get();
    let names: Vec<_> = REPORT_ELEMENTS
        .iter()
        .enumerate()
        .filter_map(|(i, name)| (bits & (1u32 << i) != 0).then_some(*name))
        .collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

pub(crate) fn published_health_hidden() -> bool {
    PUBLISHED_VIS.get().health_bar
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> Host {
        use crate::modhost::vm::discovery::DiscoveredAddon;
        Host::for_addon(&DiscoveredAddon {
            id: "visibility".into(),
            name: "visibility".into(),
            entry: "main.lua".into(),
            script_root: ".".into(),
            package_root: ".".into(),
            module_dirs: vec![],
            resource_dirs: vec![],
            api: None,
            capabilities_declared: true,
            requested_capabilities: vec![],
            extensions: Default::default(),
            initially_enabled: true,
            mods_root: None,
        })
        .unwrap()
    }







    #[test]
    fn host_visibility_pending_labels_bounded_and_drop_clears_effective_claims() {
        let registry = Rc::new(RefCell::new(HealthBarClaimsRegistry::new()));
        let lease = VisibilityLease::new(registry.clone()).unwrap();
        let host = host();
        crate::modhost::ui::hud_parts::install_hud_api(&host, &lease).unwrap();
        lease.update(HealthSnapshot::unavailable(), true);
        assert!(
            host.execute("SERVICES.test_hold_health(string.rep('x',129))")
                .is_err()
        );
        host.execute(
            "for i=1,32 do SERVICES.test_hold_health(tostring(i)) end",
        )
        .unwrap();
        assert!(host.execute("SERVICES.test_hold_health('overflow')").is_err());
        lease.update(HealthSnapshot::new(true, 1, 100), true);
        assert_eq!(registry.borrow().total_claims_count(), 32);
        drop(lease);
        assert!(
            !registry.borrow().is_hidden(),
            "Lua closure references must not prevent owner cleanup"
        );
    }

    #[test]
    fn host_visibility_pending_ready_two_owners_suspend_disable_and_explicit_enable() {
        let registry = Rc::new(RefCell::new(HealthBarClaimsRegistry::new()));
        let a = VisibilityLease::new(registry.clone()).unwrap();
        let b = VisibilityLease::new(registry.clone()).unwrap();
        let host_a = host();
        let host_b = host();
        crate::modhost::ui::hud_parts::install_hud_api(&host_a, &a).unwrap();
        crate::modhost::ui::hud_parts::install_hud_api(&host_b, &b).unwrap();
        a.update(HealthSnapshot::unavailable(), true);
        host_a
            .execute(
                "assert(SERVICES.test_hold_health('hearts')==false)",
            )
            .unwrap();
        assert!(!registry.borrow().is_hidden());
        let ready = HealthSnapshot::new(true, 0, 100);
        a.update(ready, true);
        assert!(
            registry.borrow().is_hidden(),
            "pending Initialize intent promotes without another callback"
        );
        b.update(ready, true);
        host_b
            .execute("assert(SERVICES.test_hold_health('hearts'))")
            .unwrap();
        a.clear();
        assert!(registry.borrow().is_hidden(), "neighbor keeps its claim");
        b.suspend();
        assert!(!registry.borrow().is_hidden());
        b.update(ready, true);
        assert!(registry.borrow().is_hidden());
        b.clear();
        b.update(ready, true);
        assert!(
            !registry.borrow().is_hidden(),
            "disable does not resurrect intent"
        );
        a.update(HealthSnapshot::unavailable(), true);
        host_a
            .execute("SERVICES.test_hold_health('hearts');SERVICES.test_release_health('hearts')")
            .unwrap();
        a.update(ready, true);
        assert!(
            !registry.borrow().is_hidden(),
            "explicit Enable removes pending too"
        );
        a.clear();
        host_a
            .execute("assert(SERVICES.test_hold_health('inactive')==false)")
            .unwrap();
        a.update(ready, true);
        assert!(
            !registry.borrow().is_hidden(),
            "inactive callback cannot leave intent"
        );
    }
}

#[cfg(test)]
mod minimap_claim_tests {
    use super::*;
    #[test]
    fn minimap_claim_uses_play_health_and_releases_without_hiding_compass() {
        let mut p = crate::play::Play::ui_fixture();
        p.map.mini.up = true;
        p.map.mini.frame_px = [474.0, 50.0, 586.0, 162.0];
        assert!(crate::modhost::minimap_contains(&p.map, [530.0, 106.0]));
        let h = crate::modhost::vm::host::Host::new().unwrap();
        let snapshot = p.host_snapshot(None);
        h.snapshot.set(snapshot);
        let lease =
            VisibilityLease::new(Rc::new(RefCell::new(HealthBarClaimsRegistry::new()))).unwrap();
        lease.update(snapshot.health, true);
        crate::modhost::ui::hud_parts::install_hud_api(&h, &lease).unwrap();
        h.execute("all=assert(eqoa.hud.hide('all'));assert(#eqoa.hud.hidden_by('minimap')==0)")
            .unwrap();
        publish_claims(&lease.intent.borrow().hud_claims.borrow());
        assert!(
            !effective_visibility().minimap,
            "all keeps the minimap visible"
        );
        h.execute("assert(eqoa.hud.show(all))").unwrap();
        h.execute("claim=assert(eqoa.hud.hide('minimap'))").unwrap();
        publish_claims(&lease.intent.borrow().hud_claims.borrow());
        assert!(crate::modhost::ui::hud_layout::hud_element_visible("compass"));
        assert!(!crate::modhost::ui::hud_layout::hud_element_visible("minimap"));
        assert!(!crate::modhost::minimap_contains(&p.map, [530.0, 106.0]));
        h.execute("assert(eqoa.hud.show(claim));local x,e=eqoa.hud.hide('bogus');assert(x==nil and e.code=='invalid_argument')").unwrap();
        publish_claims(&lease.intent.borrow().hud_claims.borrow());
        assert!(crate::modhost::ui::hud_layout::hud_element_visible("minimap"));
        assert!(crate::modhost::minimap_contains(&p.map, [530.0, 106.0]));
    }
}

#[cfg(test)]
#[test]
fn minimap_layout_tracks_upstream_drag_and_reset() {
    use crate::hudlayout::{self, Beyond, Piece};
    hudlayout::reset();
    let before = crate::modhost::ui::hud_layout::hud_layout_json((640, 448));
    assert_eq!(before["minimap"]["frame_x"], 474.0);
    hudlayout::frame_begin();
    hudlayout::note(Piece::Minimap, [474.0, 50.0, 586.0, 162.0], [0.0, 0.0]);
    hudlayout::frame_end();
    hudlayout::set_unlocked(true);
    let b = Beyond::of((640, 448));
    hudlayout::press([530.0, 106.0], b);
    hudlayout::drag_to([500.0, 126.0], b);
    assert!(hudlayout::release());
    let moved = crate::modhost::ui::hud_layout::hud_layout_json((640, 448));
    assert_eq!(
        moved["minimap"]["frame_x"].as_f64().unwrap(),
        before["minimap"]["frame_x"].as_f64().unwrap() - 30.0
    );
    assert_eq!(moved["minimap"]["frame_y"], 70.0);
    assert_eq!(
        moved["player"], before["player"],
        "moving minimap does not move player bars"
    );
    hudlayout::reset();
    hudlayout::set_unlocked(false);
    assert_eq!(
        crate::modhost::ui::hud_layout::hud_layout_json((640, 448))["minimap"],
        before["minimap"]
    );
}
