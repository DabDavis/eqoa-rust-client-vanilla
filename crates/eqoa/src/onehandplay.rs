//! One-Handed Mode in play (`onehand`): the Smart Button, Go To Target, the
//! Action Menu and what the button strip shows. A child of `play`, for
//! `Play`'s fields.
//!
//! - The Smart Button uses one ability at a press: the first that is ready of
//!   those on the bars it uses (Smart Button Uses, and each one left out on
//!   the Action Menu's own page), chosen as auto-cast chooses
//!   (`autocast::AutoCast::choose`: a heal, the pet, in a fight the attacks,
//!   the buffs) and sent as a press sends it. It has a record of its own, so
//!   what is on auto-cast stays as it was. It never targets, moves or loots.
//!   On a server that limits auto-cast (`net::session::Automation`) it casts
//!   where the server says it may (`Automation::pressed`), a press at a time
//!   (`onehand::Pace`) and at a target the player picked; elsewhere it only
//!   shows the next ability. With no limits a hold goes on casting, which
//!   spares a tired hand.
//! - Go To Target steers as a follow does (`controls::Follow`), straight at
//!   the target, and stops within reach (`Client::near`).

use super::Play;
use crate::autocast::{self, AutoCast, Kind};
use crate::onehand::{self, Bars, Menu, Press, Reach, TILES, Tile, View};
use std::collections::BTreeSet;

/// The file the abilities the Smart Button leaves alone are kept in, as
/// auto-cast's own (`autocast::FILE`): a line a character.
const FILE: &str = "smart-button.opt";
/// Within this of a creature (and its size's allowance) the attack starts.
const SWING: f32 = 5.0;
/// Go To Target's stop beside a creature, a person or a corpse.
const BESIDE: f32 = 2.5;
/// The longest an attack may reach and still be a fighter's.
const FAR_ATTACK: f32 = 12.0;
/// A walk that gets no nearer for this long is given up...
const STUCK_MS: i64 = 2000;
/// ...nearer by at least this.
const NEARER: f32 = 0.5;
/// A target already in reach is turned to for this long.
const TURN_MS: i64 = 700;
/// The same line is not said again for this long.
const SAY_AGAIN_MS: i64 = 4000;
/// Go To Target is for the last steps to something near: no farther off than
/// this (Next Target reaches 200), nor on after one that leads away.
const GO_MOST: f32 = 40.0;
/// One walk is no longer than this, and the next begins no sooner after it
/// began than the other.
const GO_LONGEST_MS: i64 = 8000;
const GO_AGAIN_MS: i64 = 3000;

/// A walk to a creature.
#[derive(Clone, Copy, Debug)]
pub(super) struct Go {
    pub id: u32,
    pub near: f32,
    began: i64,
    /// where the player was
    from: glam::Vec3,
    best: f32,
    better: i64,
}

#[derive(Default)]
pub(super) struct State {
    /// the Smart Button's own record
    picker: AutoCast,
    /// the abilities it leaves alone, and whose
    skip: BTreeSet<i64>,
    who: Option<(i64, String)>,
    /// the ability a press uses now
    pub next: Option<i64>,
    /// the button is down
    held: bool,
    pace: onehand::Pace,
    /// the target the client took by itself (Auto Target); none once the
    /// player picks one
    pub given: Option<u32>,
    pub go: Option<Go>,
    /// when the last walk began
    went: Option<i64>,
    menu: Option<(usize, usize)>,
    /// the window is in front
    pub front: bool,
    said: Option<(i64, String)>,
    /// keys the strip and the menu pressed, for the window's dispatch
    keys: std::collections::VecDeque<&'static str>,
    /// and those it holds a moment, for how many ms
    holds: Vec<(&'static str, u64)>,
}

impl State {
    /// Who hit whom, for whether a fight is on.
    pub fn hit(&mut self, attacker: u32, defender: u32, ms: i64, me: Option<u32>, friends: &[u32]) {
        self.picker.hit(attacker, defender, ms, me, friends);
    }
}

/// `text` with the character's line of abilities left alone.
fn with_skipped(text: &str, who: &(i64, String), skip: &BTreeSet<i64>) -> String {
    let me = format!("{}:{}", who.0, who.1);
    let mut out: String = text.lines().filter(|l| l.split('\t').next() != Some(me.as_str()) && !l.trim().is_empty()).map(|l| format!("{l}\n")).collect();
    if !skip.is_empty() {
        out += &me;
        for id in skip {
            out += &format!("\t{id}");
        }
        out.push('\n');
    }
    out
}

fn skipped(text: &str, who: &(i64, String)) -> BTreeSet<i64> {
    let me = format!("{}:{}", who.0, who.1);
    text.lines().filter_map(|l| l.split_once('\t')).filter(|(n, _)| *n == me).flat_map(|(_, ids)| ids.split('\t').filter_map(|i| i.parse().ok())).collect()
}

/// Where Go To Target stops by the ranges of the attacks on the bars: beside
/// the target for a fighter, inside the shortest of the far ones for a caster
/// or an archer, most of whose attacks reach far.
fn stop_at(reach: Reach, ranges: &[f32]) -> Option<f32> {
    let far: Vec<f32> = ranges.iter().copied().filter(|&r| r > FAR_ATTACK).collect();
    let shortest = far.iter().copied().reduce(f32::min)?;
    match reach {
        Reach::Close => None,
        Reach::Spell => Some(shortest * 0.85),
        Reach::Auto => (far.len() * 2 > ranges.len()).then_some(shortest * 0.85),
    }
}

impl Play {
    /// Whether this server limits what the client casts by itself for this
    /// account: then the Smart Button is held to a press at a time.
    fn smart_limited(&self) -> bool {
        use crate::settings::{automation as a, qol};
        match &self.session.automation {
            Some(l) => l.off & (a::ATTACKS | a::HEALS | a::GROUP_SPELLS | a::PET_SUMMONS) != 0,
            // a server that turns auto-cast off whole
            None => qol::off(qol::AUTO_CAST),
        }
    }

    /// Whether the Smart Button casts here, or only shows the next ability.
    fn smart_casts(&self) -> bool {
        !onehand::current().show_only && (!self.smart_limited() || self.session.automation.as_ref().is_some_and(|a| a.pressed))
    }

    /// The attack's button is a toggle: the game's Auto Attack option, or a
    /// one-handed layout, which holds nothing.
    pub(super) fn attack_toggles(&self) -> bool {
        self.options.auto_attack != 0 || onehand::on()
    }

    /// The chat box's history opens at a press and closes at the next.
    pub fn history_taps() -> bool {
        onehand::on() && !onehand::current().hold_history
    }

    fn one_hand_say(&mut self, line: &str) {
        let ms = self.session.now() as i64;
        if self.one_hand.said.as_ref().is_none_or(|(at, l)| l != line || ms - at > SAY_AGAIN_MS) {
            self.one_hand.said = Some((ms, line.to_string()));
            self.add_chat(line.to_string(), [1.0, 0.85, 0.4, 1.0]);
        }
    }

    fn slot_shown(&self, slot: i64) -> bool {
        let shown = i64::from(self.pc_slot_capacity().unwrap_or_else(|| 5 * self.ability_bars()));
        (0..shown).contains(&slot) || (252..256).contains(&slot)
    }

    /// The abilities on the bars the Smart Button uses, each with what it is:
    /// the kind `/autocast` gave it, else what its words say.
    fn smart_kinds(&self) -> Vec<(i64, i64, Kind)> {
        let most = match onehand::current().bars {
            Bars::All => i64::MAX,
            Bars::First => 5,
            Bars::FirstTwo => 10,
        };
        // a bar of the PC interface is ten
        let most = if crate::binds::pc_shortcuts() { most.saturating_mul(2) } else { most };
        let mut all: Vec<(i64, i64, Kind)> = self
            .abilities
            .values()
            .filter(|a| a.valid != 0 && self.slot_shown(a.slot) && (a.slot < most || (252..256).contains(&a.slot)) && !autocast::pays_own_health(a))
            .filter_map(|a| Some((a.slot, a.id, self.autocast.on.get(&a.id).copied().or_else(|| autocast::guess(a))?)))
            .collect();
        all.sort();
        all
    }

    /// One of the game's frames: whose the choices are, the next ability, the
    /// walk to the target, and a button held.
    pub(super) fn one_hand_frame(&mut self, at: glam::Vec3) {
        if !onehand::on() {
            if self.one_hand.who.is_some() {
                self.one_hand = State { front: self.one_hand.front, given: self.one_hand.given, pace: self.one_hand.pace, went: self.one_hand.went, ..Default::default() };
                self.hud_menus.next = None;
            }
            return;
        }
        let who = (self.player.server_id, self.dump.player.name.clone());
        if self.one_hand.who.as_ref() != Some(&who) {
            self.one_hand = State { front: self.one_hand.front, given: self.one_hand.given, pace: self.one_hand.pace, went: self.one_hand.went, skip: skipped(&crate::settings::one_hand_file(FILE), &who), who: Some(who), ..Default::default() };
        }
        let ms = self.session.now() as i64;
        if self.loading.up() || self.world_change.is_some() {
            self.one_hand.go = None;
            self.one_hand.menu = None;
            self.one_hand.next = None;
            self.hud_menus.next = None;
            return;
        }
        if self.window_up() || self.is_dead() {
            self.one_hand.menu = None;
        }
        self.go_frame(at, ms);
        let led = self.one_hand.go.is_some() || self.following || self.ride.is_some();
        self.one_hand.pace.frame(ms, at.to_array(), led, turn(ms));
        let kinds = self.smart_kinds();
        self.one_hand.picker.on = kinds.into_iter().filter(|(_, id, _)| !self.one_hand.skip.contains(id)).map(|(_, id, k)| (id, k)).collect();
        // what the next press would use, on a copy: nothing is counted sent
        self.one_hand.next = self.smart_choice(true).map(|c| c.id);
        self.hud_menus.next = self.one_hand.next;
        if self.one_hand.held && self.smart_casts() && !self.smart_limited() && self.one_hand.next.is_some() {
            self.smart_use();
        }
    }

    /// The target, unless the client took it by itself where the player must.
    fn smart_target_ok(&self) -> bool {
        !self.smart_limited() || self.one_hand.given != Some(self.target)
    }

    fn smart_choice(&mut self, peek: bool) -> Option<autocast::Cast> {
        let me = self.self_id32();
        let (names, left) = self.auto_effects();
        let ms = self.session.now() as i64;
        let mut picker = std::mem::take(&mut self.one_hand.picker);
        picker.effects(&names, ms);
        let cast = {
            let mut now = self.auto_now(me, names, left);
            now.pressed = Some(i32::from(onehand::current().heal));
            if !self.smart_target_ok() {
                now.foe = None;
            }
            // the group is not healed by itself here: the one the player
            // targets is
            if !now.group_heals {
                now.mates = self.auto_mates(me, glam::Vec3::from(self.last_pos)).into_iter().filter(|m| m.id == self.target).collect();
                now.group_heals = !now.mates.is_empty();
            }
            // the press begins the fight
            now.attacking |= now.foe.is_some();
            if peek { picker.clone().choose(&self.abilities, &now) } else { picker.choose(&self.abilities, &now) }
        };
        picker.said.clear();
        self.one_hand.picker = picker;
        cast
    }

    /// The Smart Button pressed or let go.
    pub fn smart_button(&mut self, down: bool) {
        self.one_hand.held = down;
        if !down || !onehand::on() || self.window_up() || self.map.open || self.keyboard_typing() || self.is_dead() {
            return;
        }
        if !self.smart_casts() {
            if !onehand::current().show_only {
                self.one_hand_say("On this server the Smart Button shows your next ability. To have it cast, ask for control assistance under Support.");
            }
            return;
        }
        if self.smart_limited() {
            let ms = self.session.now() as i64;
            if !self.one_hand.pace.press(ms) || !self.one_hand.front || !crate::input::by_hand() {
                return;
            }
        }
        self.smart_use();
    }

    /// One thing done: the attack begun on a target in reach, or an ability.
    fn smart_use(&mut self) {
        let foe = self.auto_foe();
        if onehand::current().attack && !self.auto_attack && self.smart_target_ok() && foe.is_some_and(|f| f.distance <= SWING + f.reach) {
            self.attack_press();
            return;
        }
        if let Some(c) = self.smart_choice(false) {
            let me = self.self_id32();
            let target = c.at.unwrap_or(if c.at_self { me.unwrap_or(self.target) } else { self.target });
            self.auto_send(c.id, target, c.kind);
            return;
        }
        if foe.is_some() && !self.smart_target_ok() {
            self.one_hand_say("Press Next Target, or click it, to pick this target.");
        } else if let Some(f) = foe && self.smart_ranges().iter().all(|&r| r > 0.0 && f.distance > r + f.reach) && !self.smart_ranges().is_empty() {
            self.one_hand_say("Your target is too far away. Get closer, or press Go To Target when it is near.");
        }
    }

    fn smart_ranges(&self) -> Vec<f32> {
        self.one_hand.picker.on.iter().filter(|(_, k)| **k == Kind::Attack).filter_map(|(id, _)| self.abilities.get(id)).map(|a| a.range).collect()
    }

    /// A target picked by the player: any but Auto Target's own.
    pub(super) fn target_picked(&mut self) {
        self.one_hand.given = None;
    }

    /// Next Target on the one Auto Target took: it is picked, and not passed.
    pub(super) fn target_confirmed(&mut self) -> bool {
        let given = onehand::on() && self.target != u32::MAX && self.one_hand.given == Some(self.target) && self.auto_foe().is_some();
        if given {
            self.target_picked();
            self.cues.push(crate::sound::Cue::Ui(11));
        }
        given
    }

    // ---- Go To Target ---------------------------------------------------------

    /// Go To Target pressed: begun, or ended. One press is one short walk to
    /// the one the player picked.
    pub fn go_to_target(&mut self) {
        if !onehand::on() || self.window_up() || self.map.open || self.is_dead() || crate::freecam::on() {
            return;
        }
        if self.one_hand.go.take().is_some() {
            return;
        }
        let id = self.target;
        let Some(e) = self.entities.slots.iter().flatten().find(|e| e.id == id && Some(id) != self.self_id32() && self.in_scene(e)) else {
            self.one_hand_say("Pick a target first: Next Target, or a click.");
            return;
        };
        let flags = e.creature.as_ref().map_or(0, |c| c.npc_flags);
        // (a corpse is no fight's target)
        if self.one_hand.given == Some(id) && e.p18 & 2 == 0 {
            self.one_hand_say("Press Next Target, or click it, to pick this target.");
            return;
        }
        let me = self.self_at.map_or(self.last_pos, |s| s.0);
        let from = glam::Vec3::from(me);
        if from.distance(glam::Vec3::from(e.actor_pos)) > GO_MOST {
            self.one_hand_say("Too far for Go To Target. Walk closer first.");
            return;
        }
        let far = self.auto_foe().and_then(|_| stop_at(onehand::current().reach, &self.smart_ranges()));
        let near = far.unwrap_or(BESIDE + autocast::reach_extra(flags));
        let ms = self.session.now() as i64;
        if self.smart_limited() && !(self.one_hand.pace.go(ms) && self.one_hand.front && crate::input::by_hand()) || self.one_hand.went.is_some_and(|t| ms - t < GO_AGAIN_MS) {
            return;
        }
        self.following = false;
        self.one_hand.went = Some(ms);
        self.one_hand.go = Some(Go { id, near, began: ms, from, best: f32::MAX, better: ms });
    }

    fn go_frame(&mut self, at: glam::Vec3, ms: i64) {
        let Some(mut go) = self.one_hand.go else { return };
        let there = self.actor_pos(go.id).filter(|_| go.id == self.target && !self.is_dead() && !self.window_up());
        let Some(there) = there else {
            self.one_hand.go = None;
            return;
        };
        if at.distance(go.from) > GO_MOST || ms - go.began > GO_LONGEST_MS {
            self.one_hand.go = None;
            return;
        }
        // as the walk measures it (`controls`): over the ground
        let far = glam::Vec2::new(at.x - there[0], at.z - there[2]).length();
        if far <= go.near {
            if ms - go.began >= TURN_MS {
                self.one_hand.go = None;
                return;
            }
        } else if far < go.best - NEARER {
            (go.best, go.better) = (far, ms);
        } else if ms - go.better > STUCK_MS {
            self.one_hand.go = None;
            self.one_hand_say("Something is in the way. Walk round it and press Go To Target again.");
            return;
        }
        self.one_hand.go = Some(go);
    }

    // ---- the Action Menu ------------------------------------------------------

    /// Something is up that the hand's keys work: a window, the map, a
    /// server's search or the Action Menu.
    pub fn hand_window(&self) -> bool {
        self.window_up() || self.map.open || self.search.open || self.one_hand.menu.is_some()
    }

    /// The key a layout's window key `to` is in the window up: a dialog, the
    /// map and the dye picker take Enter where the rest take E, and the
    /// fishing line is cast with G.
    pub fn hand_key(&self, to: &'static str) -> &'static str {
        match to {
            "e" if matches!(self.mode, 7 | 9 | 14) || self.map.open || self.dyepick_owns() => "enter",
            // the map: zoomed in, as the next key zooms it out
            "tab" if self.map.open => "pageup",
            "e" if self.fishing_owns() => "g",
            "q" if self.fishing_owns() => "e",
            _ => to,
        }
    }

    pub fn action_menu_up(&self) -> bool {
        self.one_hand.menu.is_some()
    }

    /// The Action Menu's key: opened, or closed.
    pub fn action_menu(&mut self) {
        if !onehand::on() || self.window_up() || self.map.open || self.is_dead() {
            return;
        }
        self.one_hand.menu = if self.one_hand.menu.is_some() { None } else { Some((0, 0)) };
        self.cues.push(crate::sound::Cue::Ui(11));
    }

    /// With the menu up, a key of the windows' (`Play::set_key`'s codes): the
    /// d-pad's ways, ✕, △. True when it was the menu's.
    pub fn action_menu_key(&mut self, key: i32, down: bool) -> bool {
        let Some((page, sel)) = self.one_hand.menu else { return false };
        if !(132..=139).contains(&key) {
            return false;
        }
        if down {
            match key {
                138 => self.one_hand.menu = Some((page, onehand::menu_move(sel, 0))),
                139 => self.one_hand.menu = Some((page, onehand::menu_move(sel, 1))),
                136 => self.one_hand.menu = Some((page, onehand::menu_move(sel, 2))),
                137 => self.one_hand.menu = Some((page, onehand::menu_move(sel, 3))),
                134 => {
                    let press = self.menu_view().and_then(|m| if sel < TILES { m.tiles.get(sel).cloned().flatten().map(|t| t.press) } else { onehand::FOOT.get(sel - TILES).map(|f| f.1) });
                    if let Some(p) = press {
                        self.one_hand_press(p);
                    }
                }
                132 => self.one_hand.menu = None,
                _ => {}
            }
        }
        true
    }

    /// The menu's pages: what everyone does, the group, the spells a bar a
    /// row, the items, and what the Smart Button uses.
    fn menu_pages(&self) -> Vec<(String, Vec<Option<Tile>>)> {
        let key = |label: &str, k| Some(Tile::new(label, Press::Key(k)));
        let mut pages = vec![(
            "Actions".to_string(),
            vec![
                Some(Tile::new("Attack", Press::Key("g")).lit(self.auto_attack)),
                key("Talk / Loot", "q"),
                Some(Tile::new("Run", Press::Key("x")).lit(self.autorun)),
                key("Jump", "space"),
                Some(Tile::new("Clear Target", Press::Clear)),
                key("Map", "m"),
                key("Chat", "enter"),
                key("Chat History", "c").filter(|_| Self::history_taps()),
                key("Quick Chat", "z"),
                key("Main Menu", "escape"),
            ],
        )];
        let names: Vec<String> = {
            let me = self.self_id32();
            self.group.members[..self.group.count()].iter().filter(|m| Some(m.id) != me).map(|m| m.name.clone()).collect()
        };
        let mut group = vec![key("Myself", "1")];
        for (i, k) in ["2", "3", "4", "5"].into_iter().enumerate() {
            group.push(names.get(i).filter(|n| !n.is_empty()).map(|n| Tile::new(n.clone(), Press::Key(k))));
        }
        group.push((self.pet_id != u32::MAX).then(|| Tile::new("My Pet", Press::Key("6"))));
        group.push(Some(Tile::new("Follow", Press::Follow).lit(self.following)));
        group.push(key("Assist", "f"));
        group.push(key("Set Focus", "["));
        group.push(key("Target Focus", "]"));
        pages.push(("Group and Targets".to_string(), group));
        // what the hand's own keys may lack: the camera, and a mouse's steps
        let hold = |label: &str, k| Some(Tile::new(label, Press::Hold(k)));
        pages.push((
            "Camera and Steps".to_string(),
            vec![
                hold("Camera Up", "i"),
                hold("Camera Down", "k"),
                hold("Camera Left", "j"),
                hold("Camera Right", "l"),
                // (here for its room: the other two are full)
                key("Cancel Cast", "y").filter(|_| self.session.cancel_cast_offer),
                hold("Tilt Up", "pageup"),
                hold("Tilt Down", "pagedown"),
                hold("Step Back", "s"),
                hold("Left", "a"),
                hold("Right", "d"),
            ],
        ));
        let on_slot = |slot: i64| self.abilities.values().find(|a| a.valid != 0 && a.slot == slot);
        // a macro on the slot (`macrogems`)
        let inner = |slot: i64| self.macro_gems.on.get(&slot).map(|g| String::from_utf16_lossy(&g.name)).filter(|n| !n.is_empty());
        let bars = self.pc_slot_capacity().map_or_else(|| self.ability_bars(), |n| n / 5).max(1) as usize;
        for first in (0..bars).step_by(2) {
            let tiles: Vec<Option<Tile>> = (0..TILES)
                .map(|i| {
                    let (bar, slot) = (first + i / onehand::ACROSS, i % onehand::ACROSS);
                    if bar >= bars {
                        return None;
                    }
                    let at = (bar * 5 + slot) as i64;
                    // past the game's four bars the PC interface's rows of ten
                    let press = if bar < crate::hudmenu::MAX_BARS as usize { Press::Slot(bar as u8, slot as u8) } else {
                        let n = bar * 5 + slot - 20;
                        Press::Slot((crate::hudmenu::PC_ACTION_BAR + n / 10) as u8, (n % 10) as u8)
                    };
                    match on_slot(at) {
                        Some(a) => Some(Tile::new(a.name.clone(), press).ready(a.lockout <= 0)),
                        None => Some(Tile::new(inner(at)?, press)),
                    }
                })
                .collect();
            if tiles.iter().any(Option::is_some) {
                pages.push((format!("Spells {}", first / 2 + 1), tiles));
            }
        }
        let items: Vec<Option<Tile>> = (0..TILES)
            .map(|i| {
                let (bar, slot) = if i < onehand::ACROSS { (crate::hudmenu::ITEMS_BAR, i) } else { (crate::hudmenu::SECOND_ITEMS_BAR, i - onehand::ACROSS) };
                let (msg, id) = self.hud_menus.slot_entry(bar, slot)?;
                let name = (msg == 0x2030000).then(|| self.dump.inventory.items.get(id as usize)).flatten()?.item.name.clone();
                Some(Tile::new(name, Press::Slot(bar as u8, slot as u8)))
            })
            .collect();
        if items.iter().any(Option::is_some) {
            pages.push(("Items".to_string(), items));
        }
        let kinds = self.smart_kinds();
        let most = kinds.len().div_ceil(TILES);
        for (n, some) in kinds.chunks(TILES).enumerate() {
            let tiles = some
                .iter()
                .filter_map(|&(_, id, _)| Some(Some(Tile::new(self.abilities.get(&id)?.name.clone(), Press::Use(id)).lit(!self.one_hand.skip.contains(&id)))))
                .collect();
            let part = if most > 1 { format!(" {}/{most}", n + 1) } else { String::new() };
            pages.push((format!("Smart Button Uses{part}"), tiles));
        }
        pages
    }

    fn menu_view(&self) -> Option<Menu> {
        let (page, sel) = self.one_hand.menu?;
        let mut pages = self.menu_pages();
        let n = pages.len();
        let page = page.min(n - 1);
        let (title, mut tiles) = pages.swap_remove(page);
        tiles.resize(TILES, None);
        Some(Menu { title: format!("{}  ({}/{n})", lang::text(&title), page + 1), tiles, sel })
    }

    /// One of the mode's buttons pressed, by a click or in the menu.
    pub(super) fn one_hand_press(&mut self, p: Press) {
        self.cues.push(crate::sound::Cue::Ui(11));
        let stays = matches!(p, Press::Key(onehand::ACTIONS) | Press::Page(_) | Press::Use(_) | Press::Way(_) | Press::Hold(_));
        match p {
            Press::Key(k) => self.one_hand.keys.push_back(k),
            Press::Follow => self.toggle_follow(),
            Press::Clear => self.clear_target(),
            // a step is a little longer than a camera's nudge
            Press::Hold(k) => self.one_hand.holds.push((k, if matches!(k, "w" | "s" | "a" | "d") { 450 } else { 250 })),
            Press::Slot(bar, slot) => {
                self.one_hand.menu = None;
                self.bar_slot_key(bar as usize, slot as usize);
            }
            Press::Use(id) => {
                if !self.one_hand.skip.remove(&id) {
                    self.one_hand.skip.insert(id);
                }
                if let Some(who) = &self.one_hand.who {
                    crate::settings::save_one_hand_file(FILE, &with_skipped(&crate::settings::one_hand_file(FILE), who, &self.one_hand.skip));
                }
            }
            Press::Page(d) => {
                let n = self.menu_pages().len() as i32;
                if let Some((page, _)) = self.one_hand.menu.as_mut() {
                    *page = (*page as i32 + i32::from(d)).rem_euclid(n) as usize;
                }
            }
            Press::Close => {}
            Press::Way(w) => self.one_hand_way(w as usize),
        }
        if !stays {
            self.one_hand.menu = None;
        }
    }

    /// The next key the strip or the menu pressed, for the window's dispatch.
    pub fn one_hand_key(&mut self) -> Option<&'static str> {
        self.one_hand.keys.pop_front()
    }

    pub fn one_hand_hold(&mut self) -> Option<(&'static str, u64)> {
        self.one_hand.holds.pop()
    }

    /// A way pressed (an index of `onehand::WAYS`).
    pub fn one_hand_way(&mut self, w: usize) {
        if onehand::on() && self.smart_limited() {
            let ms = self.session.now() as i64;
            self.one_hand.pace.way(w, ms, turn(ms));
        }
    }

    /// The strip as it is when a way is asked (the pictures' test).
    #[cfg(test)]
    pub(super) fn one_hand_ask(&mut self) {
        let ms = self.session.now() as i64;
        self.one_hand.pace.asked(ms);
    }

    pub fn one_hand_front(&mut self, front: bool) {
        self.one_hand.front = front;
        self.one_hand.held &= front;
    }

    // ---- the HUD --------------------------------------------------------------

    /// What the HUD draws of the mode; none while it is off.
    pub(super) fn one_hand_view(&self, steering: bool) -> Option<View> {
        let s = onehand::current();
        if !s.layout.on() {
            return None;
        }
        let ms = self.session.now() as i64;
        let limited = self.smart_limited();
        let next = self.one_hand.next.and_then(|id| self.abilities.get(&id));
        let target = self.target != u32::MAX;
        let strip = if s.strip {
            vec![
                Tile::new(next.map_or("Smart Button", |a| a.name.as_str()), Press::Key(onehand::SMART)).lit(next.is_some()).ready(next.is_some()),
                Tile::new("Next", Press::Key("tab")),
                Tile::new("Go To", Press::Key(onehand::GO)).lit(self.one_hand.go.is_some()).ready(target),
                Tile::new("Attack", Press::Key("g")).lit(self.auto_attack).ready(target),
                Tile::new("Talk", Press::Key("q")).ready(target),
                Tile::new("Run", Press::Key("x")).lit(self.autorun),
                if s.layout == onehand::Layout::Mouse { Tile::new("Steer", Press::Key(onehand::STEER)).lit(steering) } else { Tile::new("Jump", Press::Key("space")) },
                Tile::new("Myself", Press::Key("1")),
                Tile::new("Actions", Press::Key(onehand::ACTIONS)).lit(self.one_hand.menu.is_some()),
            ]
        } else {
            Vec::new()
        };
        Some(View {
            strip,
            wait: if limited { self.one_hand.pace.wait(ms) } else { 0.0 },
            cue: if limited { self.one_hand.pace.cue(ms) } else { None },
            menu: self.menu_view(),
        })
    }
}

/// A number that turns with the clock, for the way asked.
fn turn(ms: i64) -> u32 {
    (ms as u32).wrapping_mul(2_654_435_761) >> 20
}

#[cfg(test)]
mod tests {
    use super::super::autoplay::tests::{ability, creature, rig, targets, uses};
    use super::super::*;
    use super::*;
    use crate::onehand::{Layout, Settings};

    type Sent = std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>;

    fn mode(s: Settings) {
        crate::settings::set_client(crate::settings::ClientOptions { onehand: s, ..Default::default() });
    }

    /// A bolt and a slower one on the first bar, a creature 20 away targeted,
    /// the mode on (the number of a layout is nothing here).
    fn fight(automation: Option<net::session::Automation>) -> (Box<Play>, Sent) {
        crate::settings::testing::reset(false);
        mode(Settings { layout: Layout::LeftKeys, ..Default::default() });
        let (p, sent) = rig(&[ability(7, 0, "True Shot", 1), ability(8, 1, "Long Shot", 1)]);
        let mut p = Box::new(p);
        p.entities.slots[0] = Some(creature(0x100, 2, [0.0; 3]));
        p.entities.slots[5] = Some(creature(0x300, 0, [20.0, 0.0, 0.0]));
        p.target = 0x300;
        for id in [7, 8] {
            p.autocast.set(id, Some(Kind::Attack));
        }
        p.session.automation = automation;
        p.one_hand.front = true;
        p.one_hand_frame(glam::Vec3::ZERO);
        // set for the kinds alone: auto-cast itself is not run here
        sent.borrow_mut().clear();
        (p, sent)
    }

    fn limits(pressed: bool) -> Option<net::session::Automation> {
        Some(net::session::Automation { off: 0x3F, splits: true, pressed, kinds: std::sync::Arc::new([(7, 5), (8, 5)].into()) })
    }

    fn press(p: &mut Play) {
        p.smart_button(true);
        p.smart_button(false);
    }

    /// Every ability may be tried again: the server took the last at once.
    fn again(p: &mut Play) {
        let on = std::mem::take(&mut p.one_hand.picker.on);
        p.one_hand.picker = AutoCast::default();
        p.one_hand.picker.on = on;
    }

    fn apart() {
        std::thread::sleep(std::time::Duration::from_millis(onehand::APART_MS as u64 + 30));
    }

    /// One press is one ability at the target, whatever the server limits
    /// besides, and nothing goes with no press. The controls: a server that
    /// does not let it, and Show Only, cast nothing and still name the next.
    #[test]
    fn a_press_is_one_cast_where_it_may() {
        for automation in [None, limits(true)] {
            let (mut p, sent) = fight(automation);
            for _ in 0..5 {
                p.one_hand_frame(glam::Vec3::ZERO);
            }
            assert!(uses(&mut p, &sent).is_empty(), "no press, no cast");
            assert_eq!(p.one_hand.next, Some(7), "the next is shown");
            press(&mut p);
            assert_eq!(uses(&mut p, &sent), [(0, 0x300)]);
        }
        let (mut p, sent) = fight(limits(false));
        press(&mut p);
        assert!(uses(&mut p, &sent).is_empty());
        assert_eq!(p.one_hand.next, Some(7));
        let (mut p, sent) = fight(None);
        mode(Settings { layout: Layout::LeftKeys, show_only: true, ..Default::default() });
        p.smart_button(true);
        p.one_hand_frame(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "Show Only, held too");
    }

    /// Off, the button is nothing and the game's own frame is untouched.
    #[test]
    fn off_it_does_nothing() {
        let (mut p, sent) = fight(None);
        mode(Settings::default());
        p.options.auto_attack = 0;
        assert_eq!(p.hud_menus.next, Some(7), "marked while it is on");
        p.one_hand_frame(glam::Vec3::ZERO);
        assert_eq!(p.hud_menus.next, None, "no mark is left on the bar");
        press(&mut p);
        p.go_to_target();
        p.action_menu();
        assert!(uses(&mut p, &sent).is_empty());
        assert!(p.one_hand.go.is_none() && !p.action_menu_up() && p.one_hand_view(false).is_none());
        assert!(!p.attack_toggles(), "the attack's button is held again");
    }

    /// With the server's limits, presses nearer than the wait do nothing and
    /// begin it again; a press after it casts. A window behind another casts
    /// nothing, nor does a target Auto Target took until the player picks it.
    #[test]
    fn a_limited_press_is_apart_in_front_and_at_a_picked_target() {
        let (mut p, sent) = fight(limits(true));
        press(&mut p);
        assert_eq!(uses(&mut p, &sent).len(), 1);
        for _ in 0..12 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            again(&mut p);
            press(&mut p);
        }
        assert!(uses(&mut p, &sent).is_empty(), "600 ms of presses 50 ms apart");
        apart();
        again(&mut p);
        press(&mut p);
        assert_eq!(uses(&mut p, &sent).len(), 1, "one after the wait");

        apart();
        p.one_hand_front(false);
        again(&mut p);
        press(&mut p);
        assert!(uses(&mut p, &sent).is_empty(), "behind another window");
        p.one_hand_front(true);

        apart();
        p.one_hand.given = Some(0x300);
        press(&mut p);
        assert!(uses(&mut p, &sent).is_empty(), "Auto Target's");
        assert!(p.target_confirmed(), "Next Target picks it");
        assert!(!p.target_confirmed(), "and then goes on to the next");
        apart();
        again(&mut p);
        press(&mut p);
        assert_eq!(uses(&mut p, &sent).len(), 1, "picked");
    }

    /// Without limits a hold goes on casting, so a tired hand need not press;
    /// with them it is one press. Let go it stops.
    #[test]
    fn a_hold_goes_on_only_without_limits() {
        for (automation, more) in [(None, true), (limits(true), false)] {
            let (mut p, sent) = fight(automation);
            p.smart_button(true);
            assert_eq!(uses(&mut p, &sent).len(), 1);
            again(&mut p);
            p.one_hand_frame(glam::Vec3::ZERO);
            assert_eq!(!uses(&mut p, &sent).is_empty(), more);
            p.smart_button(false);
            again(&mut p);
            p.one_hand_frame(glam::Vec3::ZERO);
            assert!(uses(&mut p, &sent).is_empty(), "let go");
        }
    }

    /// One attack and no timer on it: it goes again a second after its cast,
    /// not at auto-cast's slower pace, and not twice before that.
    #[test]
    fn a_lone_attack_is_not_held_back() {
        let (mut p, sent) = fight(None);
        p.abilities.remove(&8);
        press(&mut p);
        press(&mut p);
        assert_eq!(uses(&mut p, &sent).len(), 1);
        std::thread::sleep(std::time::Duration::from_millis(1000 + autocast::PRESS_RETRY_MS as u64 + 50));
        press(&mut p);
        assert_eq!(uses(&mut p, &sent).len(), 1);
    }

    /// An ability left out on the menu's page is passed over, for this
    /// character, and read back; auto-cast's own marks are not touched.
    #[test]
    fn an_ability_left_out_is_kept_and_passed_over() {
        let (mut p, sent) = fight(None);
        p.one_hand_press(Press::Use(7));
        p.one_hand_frame(glam::Vec3::ZERO);
        press(&mut p);
        assert_eq!(uses(&mut p, &sent), [(1, 0x300)], "the second slot's");
        assert_eq!(p.autocast.on.len(), 2);
        let who = p.one_hand.who.clone().unwrap();
        let text = crate::settings::one_hand_file(FILE);
        assert_eq!(skipped(&text, &who), BTreeSet::from([7]));
        assert_eq!(skipped(&text, &(who.0, "Other".into())), BTreeSet::new());
        let both = with_skipped(&text, &(who.0, "Other".into()), &BTreeSet::from([8, 9]));
        assert_eq!((skipped(&both, &who).len(), skipped(&both, &(who.0, "Other".into())).len()), (1, 2), "{both}");
        p.one_hand_press(Press::Use(7));
        assert!(skipped(&crate::settings::one_hand_file(FILE), &who).is_empty());
    }

    /// Go To Target goes for the target, stops in reach, and ends when it is
    /// asked again, the target changes or nothing comes nearer.
    #[test]
    fn go_to_target_stops_in_reach_and_gives_up() {
        let (mut p, _) = fight(None);
        p.go_to_target();
        let near = p.one_hand.go.expect("begun").near;
        assert!((25.0..26.0).contains(&near), "inside 30 for one whose attacks reach far: {near}");
        p.go_to_target();
        assert!(p.one_hand.go.is_none(), "again: ended");
        p.go_to_target();
        assert!(p.one_hand.go.is_none(), "and none so soon after");
        p.one_hand.went = None;
        mode(Settings { layout: Layout::LeftKeys, reach: Reach::Close, ..Default::default() });
        p.go_to_target();
        assert_eq!(p.one_hand.go.unwrap().near, BESIDE);
        p.self_at = Some(([0.0; 3], None));
        let c = p.control_client();
        assert!(matches!(c.follow, crate::controls::Follow::At(at, _) if at[0] == 20.0) && c.near == BESIDE);
        let ms = p.session.now() as i64;
        p.go_frame(glam::Vec3::ZERO, ms);
        p.go_frame(glam::Vec3::new(5.0, 0.0, 0.0), ms + 1900);
        p.go_frame(glam::Vec3::new(5.0, 0.0, 0.0), ms + 3800);
        assert!(p.one_hand.go.is_some(), "still nearing");
        p.go_frame(glam::Vec3::new(5.0, 0.0, 0.0), ms + 4000);
        assert!(p.one_hand.go.is_none(), "stuck");
        p.one_hand.went = None;
        p.go_to_target();
        p.go_frame(glam::Vec3::new(18.0, 0.0, 0.0), ms + TURN_MS + 500);
        assert!(p.one_hand.go.is_none(), "there");
        p.one_hand.went = None;
        p.go_to_target();
        p.target = 0x301;
        p.go_frame(glam::Vec3::ZERO, ms);
        assert!(p.one_hand.go.is_none(), "another target");
        // over the ground, as the walk stops: a target on a step is reached
        p.target = 0x300;
        p.one_hand.went = None;
        p.go_to_target();
        p.go_frame(glam::Vec3::new(17.6, 2.0, 0.0), ms + TURN_MS + 500);
        assert!(p.one_hand.go.is_none() && p.one_hand.said.as_ref().is_none_or(|s| s.0 < ms + 4000), "there, and nothing said");
    }

    /// It is for the last steps to something near that the player picked: not
    /// from afar, not at Auto Target's, not on after one that leads away or
    /// for long, and on a server with limits only while the button goes on.
    #[test]
    fn go_to_target_is_a_short_walk_to_a_picked_target() {
        let (mut p, _) = fight(None);
        let put = |p: &mut Play, x: f32| {
            p.entities.slots[5] = Some(creature(0x300, 0, [x, 0.0, 0.0]));
            p.one_hand.went = None;
            p.one_hand.go = None;
        };
        put(&mut p, GO_MOST + 1.0);
        p.go_to_target();
        assert!(p.one_hand.go.is_none(), "too far");
        put(&mut p, GO_MOST - 1.0);
        p.one_hand.given = Some(0x300);
        p.go_to_target();
        assert!(p.one_hand.go.is_none(), "not picked by the player");
        // Next Target picks it on a server without limits too
        assert!(p.target_confirmed());
        p.go_to_target();
        assert!(p.one_hand.go.is_some(), "the control: near and picked");
        assert!(p.control_client().go, "the attack going on does not end it");
        let ms = p.session.now() as i64;
        // it backs off as it is walked after
        p.entities.slots[5] = Some(creature(0x300, 0, [90.0, 0.0, 0.0]));
        p.go_frame(glam::Vec3::new(GO_MOST - 1.0, 0.0, 0.0), ms + 1000);
        assert!(p.one_hand.go.is_some());
        p.go_frame(glam::Vec3::new(GO_MOST + 1.0, 0.0, 0.0), ms + 1100);
        assert!(p.one_hand.go.is_none(), "led away");
        put(&mut p, GO_MOST - 1.0);
        p.go_to_target();
        p.go_frame(glam::Vec3::new(1.0, 0.0, 0.0), ms + GO_LONGEST_MS + 1000);
        assert!(p.one_hand.go.is_none(), "too long");
        let (mut p, _) = fight(limits(true));
        put(&mut p, 20.0);
        p.go_to_target();
        assert!(p.one_hand.go.is_some());
        put(&mut p, 20.0);
        p.one_hand_ask();
        p.go_to_target();
        assert!(p.one_hand.go.is_none(), "the button rests, and so does this");
        assert!(p.one_hand_view(false).unwrap().cue.is_some() || p.one_hand.pace.resting(p.session.now() as i64));
    }

    /// A server that turns auto-cast off whole, and one that frees attacks
    /// alone, hold the button to a press at a time as the full limits do.
    #[test]
    fn every_kind_of_limit_counts() {
        let (mut p, sent) = fight(None);
        crate::settings::qol::set_off(crate::settings::qol::AUTO_CAST);
        assert!(p.smart_limited() && !p.smart_casts());
        press(&mut p);
        assert!(uses(&mut p, &sent).is_empty());
        crate::settings::qol::set_off(0);
        assert!(!p.smart_limited() && p.smart_casts(), "the control");
        let mut l = limits(true).unwrap();
        l.off &= !crate::settings::automation::ATTACKS;
        p.session.automation = Some(l.clone());
        assert!(p.smart_limited() && p.smart_casts());
        l.off = crate::settings::automation::MACRO_REPEAT;
        p.session.automation = Some(l);
        assert!(!p.smart_limited(), "no casting is limited");
    }

    /// A hurt friend the player targets is healed where the group is not
    /// healed by itself; the control: untargeted, it is not.
    #[test]
    fn a_targeted_friend_is_healed() {
        for (target, healed) in [(0x200, true), (0x300, false)] {
            let (mut p, sent) = fight(limits(true));
            p.abilities = [(9, ability(9, 0, "Minor Healing", 1))].into();
            p.autocast.set(9, Some(Kind::Heal));
            let mut friend = creature(0x200, 2, [5.0, 0.0, 0.0]);
            friend.p19 = 60;
            p.entities.slots[6] = Some(friend);
            p.group.in_group = true;
            p.group.members = vec![crate::group::Member { id: 0x200, hp: 60, hp_known: 1, active: true, x: 0, pos: [5.0, 0.0, 0.0], name: "Friend".into() }];
            p.target = target;
            p.one_hand_frame(glam::Vec3::ZERO);
            press(&mut p);
            assert_eq!(uses(&mut p, &sent), if healed { vec![(0, 0x200)] } else { vec![] });
        }
    }

    /// Cancel puts every layout's keys back, one stepped past too, and
    /// writes none; Copy Keybinds is the player's own keys.
    #[test]
    fn a_layouts_keys_are_dropped_by_cancel_and_never_shared() {
        use crate::settings;
        settings::testing::reset(false);
        let row = crate::binds::row_named("smart_button").unwrap();
        let of = |l| {
            mode(Settings { layout: l, ..Default::default() });
            settings::with_binds(|b| b.key(row).map(str::to_string))
        };
        let first = of(Layout::LeftKeys);
        let mut b = settings::binds();
        b.bind_key(row, "f7");
        settings::set_binds(b);
        of(Layout::RightKeys);
        assert_eq!(of(Layout::LeftKeys).as_deref(), Some("f7"), "kept while the page is open");
        settings::drop_one_hand_changes();
        assert_eq!(of(Layout::LeftKeys), first);
        assert_eq!(settings::one_hand_file(&Layout::LeftKeys.file()), "", "nothing was written");
        let own = settings::own_binds().to_text().into_bytes();
        let code = settings::transfer::entries(&crate::options::GameOptions::default(), settings::transfer::Kind::Keys);
        assert_eq!(code, [("keys", own)]);
    }

    /// A box, the map and the fishing line get the keys they take.
    #[test]
    fn a_dialog_is_answered_with_the_button() {
        let (mut p, _) = fight(None);
        for m in [7, 9, 14] {
            p.mode = m;
            assert_eq!((p.hand_key("e"), p.hand_key("escape")), ("enter", "escape"));
        }
        p.mode = 34;
        assert_eq!(p.hand_key("e"), "e", "the control: another window");
        p.mode = 36;
        assert_eq!((p.hand_key("e"), p.hand_key("q")), ("g", "e"));
    }

    /// Off and on again is no fresh start, and the strip's Actions closes the
    /// menu it opened.
    #[test]
    fn turning_it_off_and_on_keeps_the_count() {
        let (mut p, _) = fight(limits(true));
        p.one_hand_ask();
        for layout in [Layout::Off, Layout::RightKeys] {
            mode(Settings { layout, ..Default::default() });
            p.one_hand_frame(glam::Vec3::ZERO);
        }
        assert!(p.one_hand.pace.resting(p.session.now() as i64));
        p.action_menu();
        p.one_hand_press(Press::Key(onehand::ACTIONS));
        assert_eq!(p.one_hand_key(), Some(onehand::ACTIONS));
        p.action_menu();
        assert!(!p.action_menu_up());
    }

    /// The Action Menu is walked and used by four ways and one button, and
    /// takes every one of those keys while it is up; each spell on the bars
    /// is on a page and is used from there.
    #[test]
    fn the_action_menu_reaches_every_spell() {
        let (mut p, sent) = fight(None);
        p.action_menu();
        assert!(p.action_menu_key(137, true) && p.action_menu_key(137, false));
        assert_eq!(p.menu_view().unwrap().sel, 1);
        assert!(p.action_menu_key(134, true));
        assert_eq!(p.one_hand_key(), Some("q"), "Talk / Loot");
        assert!(!p.action_menu_up(), "used, it closes");
        assert!(!p.action_menu_key(134, true), "down, the keys are the game's");
        let pages = p.menu_pages();
        let shown: Vec<_> = pages.iter().filter(|(t, _)| t.starts_with("Spells")).flat_map(|(_, t)| t.iter().flatten()).map(|t| (t.label.clone(), t.press)).collect();
        assert_eq!(shown, [("True Shot".to_string(), Press::Slot(0, 0)), ("Long Shot".to_string(), Press::Slot(0, 1))]);
        assert!(pages.iter().all(|(_, t)| t.len() <= TILES));
        let entry = |id| crate::hudmenu::Entry { icon2: 5, x08: -1, msg: 0x8060000, id, ..Default::default() };
        p.hud_menus.defs[0] = crate::hudmenu::MenuDef { count: 2, entries: vec![entry(7), entry(8)] };
        p.one_hand_press(Press::Slot(0, 1));
        assert_eq!(uses(&mut p, &sent), [(1, 0x300)]);
        p.action_menu();
        p.one_hand_press(Press::Page(-1));
        assert!(p.menu_view().unwrap().title.starts_with("Smart Button Uses"), "round the end");
        assert!(p.action_menu_key(132, true) && !p.action_menu_up());
        assert!(targets(&mut p, &sent).is_empty());
    }

    /// The chat box's history opens at a press and stays when the key is let
    /// go; the next press closes it. The control: with the hold kept it is
    /// the game's, closed as the key is let go.
    #[test]
    fn the_chat_history_is_a_tap() {
        for hold_history in [false, true] {
            let (mut p, _) = fight(None);
            mode(Settings { layout: Layout::LeftKeys, hold_history, ..Default::default() });
            p.chat_history_key(99, true);
            assert_eq!(p.mode, 33);
            p.chat_history_key(99, false);
            assert_eq!(p.mode == 33, !hold_history);
            if !hold_history {
                p.chat_history_key(99, true);
                p.chat_history_key(99, false);
                assert_eq!(p.mode, 0, "the next press");
                p.chat_history_key(143, true);
                p.chat_history_key(132, true);
                assert_eq!(p.mode, 0, "the back button");
            }
        }
    }

    /// Every key a button of the strip or the menu presses is one the
    /// window's dispatch has a row for.
    #[test]
    fn every_button_presses_a_key_there_is() {
        let (mut p, _) = fight(None);
        let mut tiles: Vec<Tile> = p.menu_pages().into_iter().flat_map(|(_, t)| t.into_iter().flatten()).collect();
        for layout in [Layout::Mouse, Layout::LeftKeys] {
            mode(Settings { layout, ..Default::default() });
            tiles.extend(p.one_hand_view(false).unwrap().strip);
        }
        for t in tiles {
            if let Press::Key(k) | Press::Hold(k) = t.press {
                assert!(crate::binds::ROWS.iter().any(|r| r.keys.contains(&k)), "{}: {k}", t.label);
            }
        }
        p.one_hand_press(Press::Key("tab"));
        assert_eq!((p.one_hand_key(), p.one_hand_key()), (Some("tab"), None), "once");
    }

    #[test]
    fn a_fighter_stops_beside_and_a_caster_in_range() {
        assert_eq!(stop_at(Reach::Auto, &[5.0, 5.0, 30.0]), None);
        assert_eq!(stop_at(Reach::Auto, &[30.0, 40.0, 5.0]), Some(30.0 * 0.85));
        assert_eq!(stop_at(Reach::Close, &[30.0]), None);
        assert_eq!(stop_at(Reach::Spell, &[5.0, 5.0, 30.0]), Some(30.0 * 0.85));
        assert_eq!(stop_at(Reach::Spell, &[5.0]), None, "nothing that reaches");
        assert!(!Play::history_taps() || onehand::on());
    }
}
