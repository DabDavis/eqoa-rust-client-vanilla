//! Auto-cast and auto targeting in play (`autocast`, the server owner's of
//! 2026-11-11): each of the game's frames what the player's side and its
//! target are, the choice made and sent as a press sends it (`Send0032`), the
//! target taken as the game takes one (0x0010); `/autocast`, `/autotarget`, a
//! right click, a long press and ○ or E held on a bar's slot. A child of
//! `play`, for `Play`'s fields.

use super::{Play, casting};
use crate::autocast::{self, Foe, Kind, Seen};

/// The server keeps a cast busy this many of VITimer's ticks past its end
/// (`autocast::BUSY_MS`, 983.04 ticks a second).
const BUSY_TICKS: i64 = autocast::BUSY_MS * 98304 / 100_000;

/// The player's effects as auto-cast reads them: channel 0x43's names (the
/// game's strip, eight at most), then each of the player's lines of the buff
/// window's set (`net::buffs`, the server's 0x7E58: sixteen) not among them.
/// The server gives an effect past the eighth no slot of channel 0x43, so a buff
/// landing ninth was never seen there and auto-cast (buff) cast it again and
/// again (Heirloom petition 3540: a bard's Celebration of Nife, landing as
/// her ninth to twelfth effect, recast every few seconds).
fn effect_names(mut channel: Vec<String>, set: Option<&[net::buffs::Line]>) -> Vec<String> {
    for l in set.unwrap_or_default() {
        if l.whose == net::buffs::ON_PLAYER && !l.name.is_empty() && !channel.iter().any(|n| n.eq_ignore_ascii_case(&l.name)) {
            channel.push(l.name.clone());
        }
    }
    channel
}

/// The ms left of each of the player's effects as the buff window's set says,
/// those with an end kept (`net::buffs::NO_END` none).
fn effect_left(set: Option<&[net::buffs::Line]>) -> Vec<(String, i64)> {
    set.unwrap_or_default().iter().filter(|l| l.whose == net::buffs::ON_PLAYER && !l.name.is_empty() && l.left_ms != net::buffs::NO_END).map(|l| (l.name.clone(), l.left_ms as i64)).collect()
}

impl Play {
    /// The player's side besides itself: its pet, its group, its raid.
    fn auto_friends(&self) -> Vec<u32> {
        let mut out: Vec<u32> = self.group.members[..self.group.count()].iter().map(|m| m.id).collect();
        out.extend(self.group.raid.iter().map(|m| m.id));
        if self.pet_id != u32::MAX {
            out.push(self.pet_id);
        }
        out
    }

    /// A 0x00DB for the fights' record: who hit whom.
    pub(super) fn auto_hit(&mut self, attacker: u32, defender: u32) {
        let (me, friends, ms) = (self.self_id32(), self.auto_friends(), self.session.now() as i64);
        self.autocast.hit(attacker, defender, ms, me, &friends);
        if crate::onehand::on() {
            self.one_hand.hit(attacker, defender, ms, me, &friends);
        }
    }

    /// Whether creature `id` is in view and alive (not a corpse, not lying dead).
    fn auto_alive(&self, id: u32) -> bool {
        self.entities.slots.iter().flatten().find(|e| e.id == id).is_some_and(|e| e.p18 & 2 == 0 && e.creature.as_ref().is_some_and(|c| c.state != 14))
    }

    /// A fallen group member can still receive a resurrection during the respawn delay.
    fn targeting_fallen_group_member(&self) -> bool {
        self.group_member(self.target) && self.entities.slots.iter().flatten()
            .find(|e| e.id == self.target && self.in_scene(e))
            .is_some_and(|e| e.creature.as_ref().is_some_and(|c| c.p256 == 2 && (e.p18 & 2 != 0 || c.state == 14)))
    }

    /// Whether creature `id` is one the player may fight: an NPC's plate (not a
    /// player's, not a pet's: a charmed creature is one), not a merchant's,
    /// a banker's or a trainer's (their `npc_flags`), or the player's duel's.
    fn auto_hostile(&self, e: &net::entity::Entity) -> bool {
        e.creature.as_ref().is_some_and(|c| (c.p256 == 0 && c.npc_flags & 0b1011 == 0) || self.is_dueling(e.id))
    }

    /// The pet's effects with the ms left of each, from a server that sends
    /// them (go-eqoa-server's 0x7E33, Extended > Pet Effects on); none from
    /// one that does not (a buff on the pet is then held for its length).
    fn auto_pet_effects(&self) -> Option<Vec<(String, i64)>> {
        if !self.session.pet_effects_offer || !crate::settings::pet_effects() {
            return None;
        }
        let gone = self.session.now().wrapping_sub(self.session.pet_effects_at);
        let gone = if (gone as i32) < 0 { 0 } else { gone };
        Some(self.session.pet_effects.iter().filter(|e| e.left_ms > gone).map(|e| (e.name.clone(), (e.left_ms - gone) as i64)).collect())
    }

    /// Whether the character's auto heals go to its group (Extended > Combat >
    /// Auto-Cast Group Heals, on by default; a cleric, a druid or a shaman
    /// alone: `autocast::heals_group`, Heirloom petition 3915).
    fn auto_group_heals(&self) -> bool {
        crate::settings::auto_heal_group() && autocast::heals_group(self.dump.player.class as u8)
    }

    /// Who of the player's side an auto heal may go to (Group Heals): the
    /// group's members (a merc in the group is one) in this world, their
    /// health from channel 0x40, else their plate's, and the player's own
    /// mercs in view; not the player, not one lying dead. Each how far from
    /// `at` (the place last sent) to where the server last put it, as the
    /// server measures a heal's reach.
    pub(super) fn auto_mates(&self, me: Option<u32>, at: glam::Vec3) -> Vec<autocast::Mate> {
        let now = self.session.now();
        let effects = |id: u32| self.session.effects_of(id, now).into_iter().map(|e| e.name).collect::<Vec<String>>();
        let entity = |id: u32| self.entities.slots.iter().flatten().find(|e| e.id == id);
        let mut out: Vec<autocast::Mate> = Vec::new();
        for m in self.group.members[..self.group.count()].iter().filter(|m| Some(m.id) != me) {
            let e = entity(m.id).filter(|e| self.in_scene(e));
            if e.is_some_and(|e| e.creature.as_ref().is_some_and(|c| c.state == 14)) {
                continue;
            }
            let pos = e.map(|e| e.pos).or_else(|| (m.active && m.x == self.world_id()).then_some(m.pos));
            let hp = if m.active && m.hp_known != 0 { Some(m.hp) } else { e.map(|e| e.p19) };
            if let (Some(pos), Some(hp)) = (pos, hp) {
                out.push(autocast::Mate { id: m.id, hp, distance: at.distance(glam::Vec3::from(pos)), effects: effects(m.id) });
            }
        }
        for e in self.entities.slots.iter().flatten() {
            let Some(c) = e.creature.as_ref() else { continue };
            if Some(e.id) == me || out.iter().any(|m| m.id == e.id) || c.state == 14 || !self.in_scene(e) || !self.own_merc(&c.name) {
                continue;
            }
            out.push(autocast::Mate { id: e.id, hp: e.p19, distance: at.distance(glam::Vec3::from(e.pos)), effects: effects(e.id) });
        }
        out
    }

    /// The ability `id` used as a press uses it, at `target`: 0x0032 with a
    /// press's bytes after the target (`use_skill_tail`), so Auto Weapon Swap
    /// takes up the ability's weapon set for an auto cast too.
    pub(super) fn auto_send(&mut self, id: i64, target: u32, kind: Kind) {
        let Some(slot) = self.abilities.get(&id).map(|a| a.slot) else { return };
        eprintln!("autocast: {} {:?} slot {slot} at {target:#x}", kind.word(), self.abilities.get(&id).map_or("", |a| a.name.as_str()));
        // Attack With Abilities (petition 3015) as a press has it: an attack
        // ability at the hostile target starts the auto-attack once the
        // server's lockout for it comes (Heirloom 3918: auto-cast Disrupt
        // Death never started it); a slot the player set as an attack is one
        // whatever its words (Heirloom 3930: Torment Death, "Magical energy
        // assaults undead creatures", read as no kind)
        self.attack.ability_sent = self.abilities.get(&id).filter(|a| crate::settings::attack_abilities() && !self.auto_attack && target == self.target && (kind == Kind::Attack || super::starts_attack(a)) && self.hostile(target)).map(|_| (id, target, self.session.now())).or(self.attack.ability_sent);
        let mut w = net::stream::Writer::op(0x0032);
        w.u32(self.ability_token).u8(slot as u8).u32(target);
        self.use_skill_tail(&mut w);
        self.session.send(&w.data);
    }

    /// What the server lets auto-cast use, as it last said.
    fn auto_limits(&mut self) {
        self.autocast.limits = self.session.automation.as_ref().map(|a| autocast::Limits { off: a.off, kinds: a.kinds.clone() });
    }

    /// One of the game's frames, the player where `walker` has it
    /// (`auto_frame_at`).
    pub(super) fn auto_frame(&mut self, walker: &crate::walker::Walker) {
        self.auto_frame_at(glam::Vec3::from(walker.cam.walk.phys.smooth_location().to_array()));
    }

    /// One of the game's frames, the player at `at`: whose the auto slots
    /// are, the effects seen, a hold's turn, then auto targeting and an auto
    /// cast.
    fn auto_frame_at(&mut self, at: glam::Vec3) {
        self.autocast.character(self.player.server_id, &self.dump.player.name);
        self.autocast.group_heals = self.auto_group_heals();
        self.auto_limits();
        let ms = self.session.now() as i64;
        let (names, left) = self.auto_effects();
        self.autocast.effects(&names, ms);
        self.hud_menus.auto = if crate::settings::auto_cast() { self.autocast.on_here().into_iter().collect() } else { Vec::new() };
        if let Some(id) = self.autocast.held_long(ms)
            && let Some(a) = self.abilities.get(&id).cloned()
        {
            let line = self.autocast.toggle(&a);
            self.cues.push(crate::sound::Cue::Ui(11));
            self.add_chat(line, [1.0; 4]);
        }
        for line in std::mem::take(&mut self.autocast.said) {
            self.add_chat(line, [1.0, 0.85, 0.4, 1.0]);
        }
        if self.loading.up() || self.world_change.is_some() {
            return;
        }
        let me = self.self_id32();
        let self_e = me.and_then(|me| self.entities.slots.iter().flatten().find(|e| e.id == me));
        let dead = self.is_dead() || self_e.and_then(|e| e.creature.as_ref()).is_some_and(|c| c.state == 14);
        // auto targeting: none, or a dead one, and a creature fighting the side;
        // with Auto Target Swap (petition 3921) a friendly one too, for a
        // creature fighting the player itself; never the player's own self
        // (Heirloom petition 4357: a cleric targeting herself to heal was
        // swapped back to her duel opponent, who got the heal)
        if crate::settings::auto_target() && !dead && !self.window_holds() && !self.targeting_fallen_group_member() {
            let gone = self.target == u32::MAX || !self.auto_alive(self.target);
            let friend = !gone && crate::settings::auto_target_swap() && Some(self.target) != me && self.entities.slots.iter().flatten().find(|e| e.id == self.target).is_some_and(|e| !self.auto_hostile(e));
            let friends = self.auto_friends();
            let seen: Vec<Seen> = self
                .entities
                .slots
                .iter()
                .flatten()
                .filter(|e| Some(e.id) != me && e.id != self.pet_id && self.in_scene(e))
                .map(|e| Seen {
                    id: e.id,
                    npc: self.auto_hostile(e),
                    // NPCs publish their enemy to observers even when only the victim gets the hit message.
                    targeting_friend: e.creature.as_ref().is_some_and(|c| c.p256 == 0 && !matches!(c.target, 0 | u32::MAX)
                        && Some(c.target) != me && friends.contains(&c.target)),
                    alive: self.auto_alive(e.id),
                    distance: at.distance(glam::Vec3::from(e.actor_pos)),
                })
                .collect();
            let pick = if friend {
                self.autocast.swap_target(ms, &seen)
            } else {
                // A selected group member can leave the entity stream and return on a new slot.
                let outside_view = gone && self.target != u32::MAX && self.group_member(self.target) && !self.sees_entity(self.target);
                self.autocast.pick_target(ms, gone && !outside_view, &seen)
            };
            if let Some(id) = pick {
                eprintln!("autotarget: {id:#x} ({})", self.entities.slots.iter().flatten().find(|e| e.id == id).and_then(|e| e.creature.as_ref()).map_or("", |c| c.name.as_str()));
                self.target = id;
                // its own choice, not the player's (the Smart Button's rule)
                self.one_hand.given = Some(id);
                self.target_info = None;
                let mut w = net::stream::Writer::op(0x0010);
                w.u32(0).u32(id);
                self.session.send(&w.data);
            }
        }
        if !crate::settings::auto_cast() || self.autocast.on.is_empty() {
            return;
        }
        let mut auto = std::mem::take(&mut self.autocast);
        let cast = auto.choose(&self.abilities, &self.auto_now(me, names, left));
        self.autocast = auto;
        if let Some(c) = cast {
            let target = c.at.unwrap_or(if c.at_self { me.unwrap_or(self.target) } else { self.target });
            self.auto_send(c.id, target, c.kind);
        }
    }

    /// The player's effects by name, and the ms left of those the server says.
    pub(super) fn auto_effects(&self) -> (Vec<String>, Vec<(String, i64)>) {
        let channel: Vec<String> = (0..self.effects.count.clamp(0, 8) as usize).map(|i| String::from_utf16_lossy(&self.effects.name[i])).collect();
        let set = self.session.buffs_on().then(|| self.session.buffs_left(self.session.now()));
        (effect_names(channel, set.as_deref()), effect_left(set.as_deref()))
    }

    /// The target, a living creature to fight, and how far it is.
    pub(super) fn auto_foe(&self) -> Option<Foe> {
        let me = self.self_id32();
        // a cast's reach as the server measures it (`autocast::Foe`): from the
        // place last sent (0x40) to the creature's as the server gave it, not
        // the drawn ones, with a large creature's allowance
        let sent = glam::Vec3::from(self.last_pos);
        self
            .entities
            .slots
            .iter()
            .flatten()
            .find(|e| e.id == self.target)
            .filter(|e| Some(e.id) != me && self.auto_hostile(e) && self.auto_alive(e.id))
            .map(|e| Foe { distance: sent.distance(glam::Vec3::from(e.pos)), reach: autocast::reach_extra(e.creature.as_ref().map_or(0, |c| c.npc_flags)) })
    }

    /// What a choice is made by (`autocast::AutoCast::choose`), as it is now.
    pub(super) fn auto_now(&self, me: Option<u32>, names: Vec<String>, left: Vec<(String, i64)>) -> autocast::Now<'_> {
        let ms = self.session.now() as i64;
        let self_e = me.and_then(|me| self.entities.slots.iter().flatten().find(|e| e.id == me));
        let dead = self.is_dead() || self_e.and_then(|e| e.creature.as_ref()).is_some_and(|c| c.state == 14);
        let invisible = self_e.and_then(|e| e.creature.as_ref()).is_some_and(|c| c.flags262 & 1 != 0);
        let sent = glam::Vec3::from(self.last_pos);
        let timer = self.session.timer();
        let group_heals = self.auto_group_heals();
        autocast::Now {
            ms,
            dead,
            casting: casting(self.cast_window, timer) || (self.cast_window.1 > 0 && timer < self.cast_window.1 + BUSY_TICKS),
            window: self.window_holds(),
            invisible,
            hp: self.stats.stat[7],
            hp_max: self.stats.stat[8],
            power: self.stats.stat[9],
            alchemist_pack: (self.dump.player.class == 14 && me.is_some()).then_some(self.dump.inventory.items.as_slice()),
            has_pet: self.pet_id != u32::MAX,
            pet: (self.pet_id != u32::MAX).then_some(self.pet_id),
            pet_effects: self.auto_pet_effects(),
            attacking: self.auto_attack,
            foe: self.auto_foe(),
            effects: names,
            left,
            bars: self.pc_slot_capacity().map_or_else(|| self.ability_bars(), |slots| slots / 5),
            carried: self.carried_gem(),
            group_heals,
            mates: if group_heals { self.auto_mates(me, sent) } else { Vec::new() },
            take_turns: crate::settings::auto_take_turns(),
            pressed: None,
        }
    }

    /// A right click or a long press at frame point `p` in the quick menus'
    /// own place: on an ability of a bar, its auto turned (said). True when
    /// it was one.
    pub(super) fn auto_point(&mut self, p: [f32; 2]) -> bool {
        let Some(id) = self.hud_menus.ability_at(p) else { return false };
        let Some(a) = self.abilities.get(&id).cloned() else { return false };
        if let Some(capacity) = self.pc_slot_capacity()
            && (a.valid == 0 || !((0..i64::from(capacity)).contains(&a.slot) || (252..256).contains(&a.slot))) {
            return false;
        }
        self.autocast.character(self.player.server_id, &self.dump.player.name);
        self.autocast.group_heals = self.auto_group_heals();
        self.auto_limits();
        let mut line = self.autocast.toggle(&a);
        if !crate::settings::auto_cast() {
            line.push_str(&format!(" (Auto-Cast is off: {}, or /autocast on.)", crate::options::path_of(78).unwrap_or_default()));
        }
        self.cues.push(crate::sound::Cue::Ui(11));
        self.add_chat(line, [1.0; 4]);
        self.hud_menus.auto = self.autocast.on_here().into_iter().collect();
        true
    }

    /// ○ or E pressed or let go in play: held a second on a bar's ability,
    /// its auto turns (`auto_frame`).
    /// A ○ a macro holds (`macro_circle`, the player's pad not holding it)
    /// is no hold (Heirloom petition 4859: a macro's press turned the auto).
    pub(super) fn auto_use_held(&mut self, down: bool) {
        let id = if down && !self.macro_circle && (self.mode == 0 || self.mode == 38) { self.hud_menus.selected_ability() } else { None };
        self.autocast.hold(id, down, self.session.now() as i64);
    }

    /// `/autocast`: the list, a slot turned or named a kind, every slot off,
    /// the whole on or off (the Extended row, kept by Save Changes).
    pub(super) fn autocast_command(&mut self, arg: &str) {
        use crate::autocast::Command;
        // off on a server with the game's own UI (`settings::qol`)
        if crate::settings::qol::off(crate::settings::qol::AUTO_CAST) {
            self.add_chat(AUTO_OFF_HERE.to_string(), [1.0; 4]);
            return;
        }
        self.autocast.character(self.player.server_id, &self.dump.player.name);
        self.autocast.group_heals = self.auto_group_heals();
        self.auto_limits();
        let lines: Vec<String> = match crate::autocast::command(arg) {
            Command::Help => vec![crate::autocast::HELP.to_string()],
            Command::System(on) => {
                crate::settings::set_client(crate::settings::ClientOptions { auto_cast: on, ..crate::settings::client() });
                vec![if on { "Auto-cast is on." } else { "Auto-cast is off: no slot is used by itself." }.to_string()]
            }
            Command::Clear => {
                for id in self.autocast.on.keys().copied().collect::<Vec<_>>() {
                    self.autocast.set(id, None);
                }
                vec!["Auto-cast: every slot off.".to_string()]
            }
            Command::List => {
                let mut v: Vec<(i64, String)> = self
                    .autocast
                    .on
                    .iter()
                    .filter_map(|(id, k)| self.abilities.get(id).map(|a| (a.slot, format!("  {}{} ({}{})", if a.valid != 0 && (0..40).contains(&a.slot) { format!("{}: ", a.slot + 1) } else { String::new() }, a.name, lang::text(k.word()), lang::text(if self.autocast.kind_here(*id, *k).is_none() { ", off on this server" } else if a.valid == 0 { ", not on a bar" } else { "" })))))
                    .collect();
                v.sort();
                let mut out = vec![format!("Auto-cast is {}; {} auto slot{}.{}", if crate::settings::auto_cast() { "on" } else { "off" }, v.len(), if v.len() == 1 { "" } else { "s" }, if crate::settings::auto_target() { " Auto target is on." } else { "" })];
                out.extend(v.into_iter().map(|x| x.1));
                if out.len() == 1 {
                    out.push(crate::autocast::HELP.to_string());
                }
                out
            }
            Command::Slot { which, kind } => match crate::autocast::find(&self.abilities, &which).cloned() {
                None => vec![format!("Auto-cast: no ability \"{which}\" on your bars.")],
                Some(a) => match kind {
                    None => vec![self.autocast.toggle(&a)],
                    Some(None) => {
                        self.autocast.set(a.id, None);
                        vec![format!("Auto-cast off: {}.", a.name)]
                    }
                    Some(Some(k)) if self.autocast.kind_here(a.id, k).is_none() => vec![autocast::not_here(&a.name)],
                    Some(Some(k)) => {
                        self.autocast.set(a.id, Some(k));
                        vec![format!("Auto-cast on: {} ({}, {}).", a.name, k.word(), k.when_for(&a, self.autocast.group_heals))]
                    }
                },
            },
        };
        for l in lines {
            self.add_chat(l, [1.0; 4]);
        }
    }

    /// `/autotarget` (`on`, `off`, or none: the other): Extended > Combat >
    /// Auto Target, kept by Save Changes.
    pub(super) fn autotarget_command(&mut self, arg: &str) {
        if crate::settings::qol::off(crate::settings::qol::AUTO_CAST) {
            self.add_chat(AUTO_OFF_HERE.to_string(), [1.0; 4]);
            return;
        }
        let on = match arg.trim().to_ascii_lowercase().as_str() {
            "on" => true,
            "off" => false,
            _ => !crate::settings::auto_target(),
        };
        crate::settings::set_client(crate::settings::ClientOptions { auto_target: on, ..crate::settings::client() });
        let line = if on { "Auto target is on: with no target, the nearest creature fighting you (or your pet or group) is targeted." } else { "Auto target is off." };
        self.add_chat(line.to_string(), [1.0; 4]);
    }
}

/// What `/autocast` and `/autotarget` say on a server that turns them off
/// (`settings::qol::AUTO_CAST`).
const AUTO_OFF_HERE: &str = "Auto-cast and auto target are off on this server.";

#[cfg(test)]
pub(super) mod tests {
    use super::super::commands::guaranteed;
    use super::super::*;
    use crate::autocast::{self, Kind};
    use super::effect_names;

    /// Play on a session that records what it sends, the player 0x100 with
    /// 200 of 200 hit points and 100 power, the ability `ab` on the first bar.
    pub(in crate::play) fn rig(ab: &[net::dump::Ability]) -> (Play, std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>) {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        let mut p = Play::new(s, Player::default(), Box::default());
        // in the world: the login's loading screen down
        p.loading = Default::default();
        p.stats.stat[7] = 200;
        p.stats.stat[8] = 200;
        p.stats.stat[9] = 100;
        p.ability_token = 0x55;
        p.abilities = ab.iter().map(|a| (a.id, a.clone())).collect();
        p.auto_frame_at(glam::Vec3::ZERO);
        p.session.flush();
        sent.borrow_mut().clear();
        (p, sent)
    }

    /// ○ held a second on a bar's ability turns its auto, but not a ○ a
    /// macro holds (Heirloom petition 4859: a macro's ○ held a second turned
    /// it). The control: the same hold from the player's own pad turns it.
    #[test]
    fn a_macros_circle_turns_no_auto() {
        let held = |macro_circle: bool| {
            let (mut p, _) = rig(&[ability(12, 0, "Shroud of Death", 2)]);
            p.hud_menus.defs[0] = crate::hudmenu::MenuDef { count: 1, entries: vec![crate::hudmenu::Entry { icon2: 5, x08: -1, msg: 0x8060000, id: 12, ..Default::default() }] };
            p.hud_menus.menus[0].sel = 0;
            p.mode = 0;
            p.macro_circle = macro_circle;
            p.auto_use_held(true);
            p.autocast.held_long(p.session.now() as i64 + crate::autocast::HOLD_MS)
        };
        assert_eq!(held(false), Some(12), "the control: the player's hold");
        assert_eq!(held(true), None, "a macro's ○");
    }

    pub(in crate::play) fn ability(id: i64, slot: i64, name: &str, scope: i64) -> net::dump::Ability {
        net::dump::Ability { id, slot, valid: 1, name: name.into(), scope, power_cost: 10, cast_time: 1, range: 30.0, ..Default::default() }
    }

    /// On a server that limits what the client does by itself (`net::session::
    /// OP_AUTOMATION`), only what it calls the player's own buff goes, whatever kind
    /// the player gave each: Roar, a heal by the server's word, named a buff,
    /// never does. The controls: with no limits each goes, and with an
    /// exemption from heals Roar goes too. The marks are kept.
    #[test]
    fn a_limited_server_casts_only_what_it_allows() {
        let run = |automation: Option<net::session::Automation>| {
            let (mut p, sent) = rig(&[ability(1, 0, "Roar", 0), ability(2, 1, "Strength", 0), ability(3, 2, "Mana Flow", 2), ability(4, 3, "New Spell", 0)]);
            for id in 1..=4 {
                p.autocast.set(id, Some(Kind::Buff));
            }
            p.session.automation = automation;
            let mut slots = Vec::new();
            for _ in 0..6 {
                p.autocast.free_now();
                p.auto_frame_at(glam::Vec3::ZERO);
                slots.extend(uses(&mut p, &sent).into_iter().map(|u| u.0));
            }
            slots.sort();
            slots.dedup();
            let shown = p.hud_menus.auto.len();
            assert_eq!(p.autocast.on.len(), 4, "the marks are kept");
            assert_eq!(shown, slots.len(), "the marks drawn are those that go");
            slots
        };
        let limits = |off| Some(net::session::Automation { off, splits: true, pressed: false, kinds: std::sync::Arc::new([(1, 5), (2, 1), (3, 6)].into()) });
        assert_eq!(run(None), [0, 1, 2, 3], "the control: no limits");
        assert_eq!(run(limits(0x3F)), [1], "the player's own buff alone; a spell not named is not cast");
        assert_eq!(run(limits(0x3F & !crate::settings::automation::HEALS)), [0, 1], "exempt from heals");
    }

    /// `/autocast` on such a server turns no slot it keeps off, and says why.
    #[test]
    fn autocast_says_what_a_limited_server_keeps_off() {
        let (mut p, _) = rig(&[ability(1, 0, "Roar", 0), ability(2, 1, "Strength", 0)]);
        p.session.automation = Some(net::session::Automation { off: 0x3F, splits: true, pressed: false, kinds: std::sync::Arc::new([(1, 5), (2, 1)].into()) });
        p.autocast_command("Roar buff");
        p.autocast_command("Roar");
        assert!(p.autocast.on.is_empty());
        p.autocast_command("Strength buff");
        assert_eq!(p.autocast.on.keys().copied().collect::<Vec<_>>(), [2]);
    }

    /// The auto-cast bit sent beside the limits, for a client that cannot read them,
    /// turns nothing off here: Coach Talk and the rest it takes along stay. The control:
    /// the bit alone (`world.vanilla_ui`) does.
    #[test]
    fn the_limits_leave_what_the_auto_cast_bit_takes() {
        use crate::settings::qol;
        let (mut p, _) = rig(&[]);
        p.session.qol_off = qol::AUTO_CAST | qol::FOLLOW_GROUP_ONLY;
        p.server_ui();
        assert!(qol::off(qol::AUTO_CAST), "the control");
        p.session.automation = Some(net::session::Automation { off: 0x3F, splits: true, ..Default::default() });
        p.server_ui();
        assert!(!qol::off(qol::AUTO_CAST) && qol::off(qol::FOLLOW_GROUP_ONLY));
        assert!(crate::settings::automation::off(crate::settings::automation::MACRO_REPEAT));
        p.autotarget_command("on");
        assert!(crate::settings::auto_target(), "Auto Target still turns on");
        crate::settings::set_client(Default::default());
    }

    /// The 0x0032s sent since the last look: (slot, target).
    pub(in crate::play) fn uses(p: &mut Play, sent: &std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>) -> Vec<(u8, u32)> {
        p.session.flush();
        let out = guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0x32, 0x00])).map(|m| (m[6], u32::from_le_bytes([m[7], m[8], m[9], m[10]]))).collect();
        sent.borrow_mut().clear();
        out
    }

    /// The 0x0010s (targets taken) sent since the last look.
    pub(in crate::play) fn targets(p: &mut Play, sent: &std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>) -> Vec<u32> {
        p.session.flush();
        let out = guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0x10, 0x00])).map(|m| u32::from_le_bytes([m[6], m[7], m[8], m[9]])).collect();
        sent.borrow_mut().clear();
        out
    }

    pub(in crate::play) fn creature(id: u32, p256: u8, at: [f32; 3]) -> net::entity::Entity {
        net::entity::Entity { id, kind: net::entity::TYPE_CREATURE, p18: 1, actor_pos: at, pos: at, creature: Some(net::entity::Creature { p256, name: format!("c{id:x}"), ..Default::default() }), ..Default::default() }
    }

    /// Heirloom petition 3915: a cleric's auto heal (cast at a target) goes
    /// to a group member below half health, as a press at it would (its
    /// 0x0032 names the member), and to the player's own merc out of the
    /// group; the player full. The controls: a ranger's stays the player's
    /// (nothing sent, the player full), and Auto-Cast Group Heals off the
    /// cleric's too; the member above half, nothing.
    #[test]
    fn a_priests_auto_heal_goes_to_the_low_group_member_or_merc() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let setup = |class: u8, member_hp: u8| {
            let (p, sent) = rig(&[ability(4, 1, "Celestial Healing", 1)]);
            // boxed: the four `Play`s this test makes, each kept in its frame
            // until the end, took all but the last ~100 KB of a test
            // thread's 2 MB in a debug build
            let mut p = Box::new(p);
            p.dump.player.class = class as _;
            p.player.name = "Healer".into();
            p.group.in_group = true;
            p.group.members = vec![
                crate::group::Member { id: 0x100, name: "Healer".into(), active: true, hp_known: 1, hp: 255, ..Default::default() },
                crate::group::Member { id: 0x200, name: "Tank".into(), active: true, hp_known: 1, hp: member_hp, ..Default::default() },
            ];
            p.entities.slots[6] = Some(creature(0x200, 2, [5.0, 0.0, 0.0]));
            p.autocast.set(4, Some(Kind::Heal));
            (p, sent)
        };
        let (mut p, sent) = setup(9, 90);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(1, 0x200)], "the cleric heals the tank at 35%");
        let (mut p, sent) = setup(1, 90);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "control: a ranger's heal stays its own");
        crate::settings::set_client(crate::settings::ClientOptions { auto_heal_group: false, ..Default::default() });
        let (mut p, sent) = setup(9, 90);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "control: Auto-Cast Group Heals off");
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, sent) = setup(9, 200);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "the tank at 78%: nothing");
        // the player's own merc, out of the group, by its plate's health
        let mut merc = creature(0x300, 3, [8.0, 0.0, 0.0]);
        merc.p19 = 50;
        merc.creature.as_mut().unwrap().name = "Carian".into();
        p.entities.slots[7] = Some(merc);
        p.session.mercs = Some(net::session::Mercs { own: true, names: vec!["Carian".into()], owners: vec!["Healer".into()], classes: vec![(0, 0)] });
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(1, 0x300)], "its merc at 20%");
    }

    #[test]
    fn an_alchemist_brews_at_self_and_keeps_the_selected_target() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let a = net::dump::Ability { desc: "SELF Summons Acidic Potion".into(), ..ability(7, 2, "Acidic Mixture", 0) };
        let (mut p, sent) = rig(&[a]);
        p.dump.player.class = 14;
        p.entities.slots[5] = Some(creature(0x300, 0, [5.0, 0.0, 0.0]));
        p.target = 0x300;
        p.autocast_command("3");
        assert_eq!(p.autocast.on.get(&7), Some(&Kind::Potion));
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(2, 0x100)]);
        assert_eq!(p.target, 0x300);
        assert!(!p.auto_attack);
        p.autocast_command("Acidic Mixture");
        assert!(!p.autocast.on.contains_key(&7));
    }

    /// An attack slot in a fight sends the press's 0x0032 (the token, its
    /// slot, the target); the controls: none on its timer (the server's
    /// lockout), none with Auto-Cast off, none out of a fight.
    #[test]
    fn an_auto_attack_goes_as_a_press_and_waits_on_its_timer() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let fight = |p: &mut Play| {
            p.entities.slots[5] = Some(creature(0x300, 0, [5.0, 0.0, 0.0]));
            p.target = 0x300;
            p.auto_attack = true;
            p.autocast.set(7, Some(Kind::Attack));
        };
        let (mut p, sent) = rig(&[ability(7, 2, "Fiery Burst", 1)]);
        fight(&mut p);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(2, 0x300)], "a press's 0x0032");
        let (mut p, sent) = rig(&[net::dump::Ability { lockout: 3300, ..ability(7, 2, "Fiery Burst", 1) }]);
        fight(&mut p);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "on its timer");
        let (mut p, sent) = rig(&[ability(7, 2, "Fiery Burst", 1)]);
        fight(&mut p);
        crate::settings::set_client(crate::settings::ClientOptions { auto_cast: false, ..Default::default() });
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "Auto-Cast off");
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, sent) = rig(&[ability(7, 2, "Fiery Burst", 1)]);
        fight(&mut p);
        p.auto_attack = false;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "no fight: it does not pull");
        // a hit taken makes it a fight
        p.auto_hit(0x300, 0x100);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(2, 0x300)], "hit: a fight");
    }

    /// Auto Weapon Swap (jibrish, 2026-12-08: "It works perfectly if manually
    /// hitting the ability, but does not work on autocast"): an auto cast's
    /// 0x0032 ends as a press's does, with the byte that asks the server for
    /// the ability's weapon set when the option is on (`use_skill_tail`). The
    /// controls: off, the game's bytes alone; on a patch whose 0x0032 carries
    /// S2's record of the pad, the record alone after the target.
    #[test]
    fn an_auto_cast_asks_for_auto_weapon_swap_as_a_press_does() {
        let cast = |on: bool, rules: crate::s2::Rules| -> Vec<u8> {
            crate::settings::set_client(crate::settings::ClientOptions { auto_weapon_swap: on, ..Default::default() });
            let (p, sent) = rig(&[ability(7, 2, "True Shot", 1)]);
            let mut p = Box::new(p);
            p.entities.slots[5] = Some(creature(0x300, 0, [5.0, 0.0, 0.0]));
            p.target = 0x300;
            p.auto_attack = true;
            p.autocast.set(7, Some(Kind::Attack));
            crate::s2::with_rules(rules, || p.auto_frame_at(glam::Vec3::ZERO));
            p.session.flush();
            let found = guaranteed(&sent.borrow()).into_iter().find(|m| m.starts_with(&[0x32, 0x00]));
            found.expect("an auto cast's 0x0032")
        };
        let game = [0x32, 0x00, 0x55, 0, 0, 0, 2, 0x00, 0x03, 0, 0];
        assert_eq!(cast(false, crate::s2::Rules::retail()), game, "the control: off, the game's bytes alone");
        let on = cast(true, crate::s2::Rules::retail());
        assert_eq!(on[..11], game[..], "the game's bytes first");
        assert_eq!(on[11..], [AUTO_WEAPON_SWAP], "then the byte a press sends");
        let record = cast(true, crate::s2::Rules { use_skill_record: true, ..crate::s2::Rules::retail() });
        assert_eq!((record.len(), &record[..11]), (22, &game[..]), "the record alone after the target");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    /// 2026-12-07 (True Shot, Manticore Tail): an attack's reach is measured
    /// as the server measures it, from the place last sent (0x40) to the
    /// creature's as the server gave it (`pos`), not the drawn ones, with a
    /// large creature's 3; past it nothing is sent for the server to refuse.
    /// The controls: drawn 29 off (inside the 30), the server's 33 sends
    /// nothing; the same creature large (npc flags 0x400) is reached; the
    /// player's sent place 4 nearer reaches it too.
    #[test]
    fn an_auto_attack_reaches_from_the_places_the_server_has() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let setup = |flags: u16, sent: [f32; 3]| {
            let (p, sent_bytes) = rig(&[ability(7, 0, "True Shot", 1)]);
            let mut p = Box::new(p);
            let mut foe = creature(0x300, 0, [33.0, 0.0, 0.0]);
            foe.actor_pos = [29.0, 0.0, 0.0];
            foe.creature.as_mut().unwrap().npc_flags = flags;
            p.entities.slots[5] = Some(foe);
            p.target = 0x300;
            p.auto_attack = true;
            p.last_pos = sent;
            p.autocast.set(7, Some(Kind::Attack));
            (p, sent_bytes)
        };
        let (mut p, sent) = setup(0, [0.0; 3]);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "the server's 33 past its 30, though drawn at 29");
        let (mut p, sent) = setup(0x400, [0.0; 3]);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(0, 0x300)], "a large creature: 30 + 3");
        let (mut p, sent) = setup(0, [4.0, 0.0, 0.0]);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(0, 0x300)], "the place sent 4 nearer: 29");
    }

    /// Heirloom petition 3540: a buff past the strip's eight (Celebration of Nife
    /// landing ninth) shows only in the buff window's set; auto-cast reads it
    /// there and holds the slot. The controls: the strip's names first, once
    /// (a name in both is not twice, any case), the pet's lines and a nameless
    /// one left out, and with no set (no buff window) the strip's alone.
    #[test]
    fn a_buff_past_the_strips_eight_counts_as_up() {
        use net::buffs::{Line, NO_END, ON_PET, ON_PLAYER};
        let line = |whose, name: &str| Line { whose, removable: true, id: 1, icon: 2, left_ms: NO_END, name: name.into(), stacks: 0 };
        let strip: Vec<String> = (1..=8).map(|i| format!("Buff {i}")).collect();
        let set = [line(ON_PLAYER, "buff 3"), line(ON_PLAYER, "Celebration of Nife"), line(ON_PET, "Pet Ward"), line(ON_PLAYER, "")];
        let names = effect_names(strip.clone(), Some(&set));
        assert_eq!(names.len(), 9, "{names:?}");
        assert_eq!(names[8], "Celebration of Nife");
        assert_eq!(effect_names(strip.clone(), None), strip, "the control: no set, the strip alone");

        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, sent) = rig(&[ability(3, 0, "Celebration of Nife", 0)]);
        p.autocast.set(3, Some(Kind::Buff));
        let ms = p.session.now() as i64;
        p.autocast.effects(&names, ms);
        let now = autocast::Now { ms, hp: 200, hp_max: 200, power: 100, effects: names, bars: 2, ..Default::default() };
        assert!(p.autocast.choose(&p.abilities, &now).is_none(), "seen in the set: held");
        let now = autocast::Now { effects: strip, ..now };
        assert!(p.autocast.choose(&p.abilities, &now).is_some(), "the control: the strip alone, cast again");
        let _ = sent;
    }

    /// A buff slot goes at the player while its effect is not on it, and a
    /// summoning while there is no pet; the controls: the effect on, a pet out.
    #[test]
    fn a_buff_and_a_summoning_go_at_the_player_when_wanted() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, sent) = rig(&[ability(3, 0, "Deft Hands", 0)]);
        p.autocast.set(3, Some(Kind::Buff));
        p.effects.count = 1;
        p.effects.name[0] = "Deft Hands".encode_utf16().collect();
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "on: none");
        p.effects.count = 0;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(0, 0x100)], "gone: at the player");
        let (mut p, sent) = rig(&[ability(9, 1, "Fire Elementaling", 0)]);
        p.autocast.set(9, Some(Kind::Pet));
        p.pet_id = 0x400;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "a pet out: none");
        p.pet_id = u32::MAX;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(1, 0x100)], "no pet: summoned");
    }

    /// Live petition 8350: a training or mastery point's notice, which comes by
    /// itself, holds no Auto Cast. The controls: any other dialog's text in the
    /// same window does, a point's before it or not, and so does a window the
    /// player opened.
    #[test]
    fn a_point_notice_holds_no_auto_cast() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let casts = |up: &dyn Fn(&mut Play)| {
            let (mut p, sent) = rig(&[ability(3, 0, "Deft Hands", 0)]);
            p.autocast.set(3, Some(Kind::Buff));
            up(&mut p);
            p.auto_frame_at(glam::Vec3::ZERO);
            let cast = uses(&mut p, &sent).len();
            // (the character's slots are kept: the next case's first frame
            // would cast it)
            p.autocast.set(3, None);
            (p.mode, cast)
        };
        let point = |p: &mut Play| p.point_notice("You have received a mastery point!".into());
        let text = |p: &mut Play| p.show_dialog_b(&vi::ui::wide("A letter."), true);
        assert_eq!(casts(&|_| {}), (0, 1), "in play");
        assert_eq!(casts(&point), (9, 1), "the notice up, and cast");
        assert_eq!(casts(&text), (9, 0), "another dialog: held");
        assert_eq!(
            casts(&|p| {
                point(p);
                p.close_dialog();
                text(p);
            }),
            (9, 0),
            "another after a closed notice: held"
        );
        assert_eq!(casts(&|p| p.mode = 12), (12, 0), "the trainer's window: held");
    }

    /// Petition 1616: a buff on the pet (scope 3), its effect never on the
    /// player's bar. With the pet's effects sent (0x7E33): none while on the
    /// pet, cast when gone. With none sent: cast, the server's lockout
    /// (0x00CD) comes, and it is not cast again nor switched off.
    #[test]
    fn a_pet_buff_goes_by_the_pets_effects_or_its_begun_cast() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, sent) = rig(&[ability(5, 0, "Motivate", 3)]);
        p.autocast.set(5, Some(Kind::Buff));
        p.pet_id = 0x400;
        p.session.pet_effects_offer = true;
        p.session.pet_effects_at = p.session.now();
        p.session.pet_effects = vec![net::session::PetEffect { icon: 1, left_ms: 200_000, name: "Motivate".into() }];
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "on the pet: none");
        p.session.pet_effects.clear();
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent), [(0, 0x100)], "gone off the pet: cast (the server lands it on the pet)");
        // a server that sends no pet's effects
        let (mut p, sent) = rig(&[ability(5, 0, "Motivate", 3)]);
        p.autocast.set(5, Some(Kind::Buff));
        p.pet_id = 0x400;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent).len(), 1, "cast");
        p.abilities.get_mut(&5).unwrap().lockout = 3300;
        p.auto_frame_at(glam::Vec3::ZERO);
        p.abilities.get_mut(&5).unwrap().lockout = 0;
        for _ in 0..3 {
            p.auto_frame_at(glam::Vec3::ZERO);
        }
        assert!(uses(&mut p, &sent).is_empty(), "held for its length");
        assert_eq!(p.autocast.on.get(&5), Some(&Kind::Buff), "and kept on");
    }

    /// Dead, or a window up: nothing, though wanted (the control: the same
    /// buff goes once they are not).
    #[test]
    fn dead_or_in_a_window_nothing_goes() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, sent) = rig(&[ability(3, 0, "Deft Hands", 0)]);
        p.autocast.set(3, Some(Kind::Buff));
        p.mode = 5;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "the spell book up");
        p.mode = 0;
        p.entities.slots[0] = Some(net::entity::Entity { creature: Some(net::entity::Creature { state: 14, p256: 2, ..Default::default() }), ..creature(0x100, 2, [0.0; 3]) });
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(uses(&mut p, &sent).is_empty(), "lying dead");
        p.entities.slots[0] = Some(creature(0x100, 2, [0.0; 3]));
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(uses(&mut p, &sent).len(), 1, "the control");
    }

    /// Auto Target: with no target, the creature that hit the player is
    /// targeted (0x0010), not a nearer one that hit no one, nor a player who
    /// hit it; the control: Auto Target off, nothing.
    #[test]
    fn auto_target_takes_the_attacker() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, sent) = rig(&[]);
        p.entities.slots[5] = Some(creature(0x300, 0, [8.0, 0.0, 0.0]));
        p.entities.slots[6] = Some(creature(0x301, 0, [2.0, 0.0, 0.0]));
        p.entities.slots[7] = Some(creature(0x302, 2, [1.0, 0.0, 0.0]));
        p.auto_hit(0x300, 0x100);
        p.auto_hit(0x302, 0x100);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(targets(&mut p, &sent).is_empty() && p.target == u32::MAX, "Auto Target off");
        crate::settings::set_client(crate::settings::ClientOptions { auto_target: true, ..Default::default() });
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!((targets(&mut p, &sent), p.target), (vec![0x300], 0x300), "the attacker");
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(targets(&mut p, &sent).is_empty(), "held while it lives");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    #[test]
    fn group_attacker_without_a_personal_damage_message() {
        crate::settings::set_client(crate::settings::ClientOptions { auto_target: true, ..Default::default() });
        let (mut p, sent) = rig(&[]);
        p.group.in_group = true;
        p.group.members = vec![
            crate::group::Member { id: 0x100, active: true, ..Default::default() },
            crate::group::Member { id: 0x200, active: true, ..Default::default() },
        ];
        p.entities.slots[4] = Some(creature(0x200, 2, [6.0, 0.0, 0.0]));
        let mut attacker = creature(0x300, 0, [8.0, 0.0, 0.0]);
        attacker.creature.as_mut().unwrap().target = 0x201;
        p.entities.slots[5] = Some(attacker);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(targets(&mut p, &sent).is_empty(), "an unrelated fight");

        p.entities.slots[5].as_mut().unwrap().creature.as_mut().unwrap().target = 0x200;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!(targets(&mut p, &sent), vec![0x300], "the NPC fighting our group member");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    #[test]
    fn group_cycle_keeps_a_fallen_player_targeted_under_attack() {
        use crate::group::Member;
        let saved = crate::settings::client();
        for swap in [false, true] {
            crate::settings::set_client(crate::settings::ClientOptions { auto_target: true, auto_target_swap: swap, ..Default::default() });
            let (mut p, sent) = rig(&[]);
            p.group.in_group = true;
            p.group.members = vec![
                Member { id: 0x100, active: true, ..Default::default() },
                Member { id: 0x200, active: true, ..Default::default() },
            ];
            let mut fallen = creature(0x200, 2, [3.0, 0.0, 0.0]);
            fallen.creature.as_mut().unwrap().state = 14;
            p.entities.slots[4] = Some(fallen);
            p.entities.slots[5] = Some(creature(0x300, 0, [8.0, 0.0, 0.0]));
            let identity = glam::Mat4::IDENTITY;
            for _ in 0..2 {
                p.cycle_target(true, glam::Vec3::ZERO, glam::Vec3::NEG_Z, 0.0, identity, identity, &mut |_| true);
            }
            assert_eq!(targets(&mut p, &sent), vec![0x100, 0x200], "L1 selects the fallen member");
            p.auto_hit(0x300, 0x100);
            p.auto_frame_at(glam::Vec3::ZERO);
            assert!(targets(&mut p, &sent).is_empty(), "keep the resurrection target, Swap={swap}");
            assert_eq!(p.target, 0x200);

            // Explicitly clearing the target lets Auto Target take the attacker again.
            p.target = u32::MAX;
            p.auto_frame_at(glam::Vec3::ZERO);
            assert_eq!(targets(&mut p, &sent), vec![0x300]);
        }
        crate::settings::set_client(saved);
    }

    /// Auto Target Swap's rig (petition 3921): Auto Target on, Swap `swap`,
    /// a creature 0x300 8 off, the player's merc 0x400 2 off and targeted.
    fn swap_rig(swap: bool) -> (Play, std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>) {
        crate::settings::set_client(crate::settings::ClientOptions { auto_target: true, auto_target_swap: swap, ..Default::default() });
        let (mut p, sent) = rig(&[]);
        p.entities.slots[5] = Some(creature(0x300, 0, [8.0, 0.0, 0.0]));
        p.entities.slots[6] = Some(creature(0x400, 3, [2.0, 0.0, 0.0]));
        p.target = 0x400;
        (p, sent)
    }

    /// Petition 3921: with Auto Target Swap on, a merc targeted (a friend) is
    /// left for the creature hitting the player. The control: Swap off (the
    /// default) keeps the merc.
    #[test]
    fn auto_target_swap_leaves_a_friend_for_the_players_attacker() {
        let (mut p, sent) = swap_rig(false);
        p.auto_hit(0x300, 0x100);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(targets(&mut p, &sent).is_empty() && p.target == 0x400, "control: Swap off, the merc kept");
        drop(p);
        let (mut p, sent) = swap_rig(true);
        p.auto_hit(0x300, 0x100);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!((targets(&mut p, &sent), p.target), (vec![0x300], 0x300), "the merc left for the attacker");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    /// Heirloom petition 4357: Auto Target Swap never leaves the player's own
    /// self-target (a heal on herself) for the creature hitting her; the
    /// control: a merc targeted is left, as before.
    #[test]
    fn auto_target_swap_keeps_the_player_targeting_herself() {
        let (mut p, sent) = swap_rig(true);
        p.entities.slots[0] = Some(creature(0x100, 2, [0.0; 3]));
        p.auto_hit(0x300, 0x100);
        p.target = 0x100;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(targets(&mut p, &sent).is_empty() && p.target == 0x100, "herself kept");
        p.target = 0x400;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!((targets(&mut p, &sent), p.target), (vec![0x300], 0x300), "control: the merc left for the attacker");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    /// Petition 3921: a creature that hit only the group leaves the friend
    /// targeted (a healer on its tank), and a foe targeted is never left.
    #[test]
    fn auto_target_swap_keeps_a_foe_and_ignores_the_groups_attackers() {
        let (mut p, sent) = swap_rig(true);
        p.group.in_group = true;
        p.group.members = vec![crate::group::Member { id: 0x500, name: "Mate".into(), active: true, ..Default::default() }];
        p.auto_hit(0x300, 0x500);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(targets(&mut p, &sent).is_empty() && p.target == 0x400, "it hit only the group: the merc kept");
        // a foe targeted stays, though another hits the player
        p.entities.slots[7] = Some(creature(0x301, 0, [1.0, 0.0, 0.0]));
        p.target = 0x301;
        p.auto_hit(0x300, 0x100);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(targets(&mut p, &sent).is_empty() && p.target == 0x301, "a foe kept");
        // a merchant (npc_flags 1) is a friend: left
        let mut shop = creature(0x401, 0, [3.0, 0.0, 0.0]);
        shop.creature.as_mut().unwrap().npc_flags = 1;
        p.entities.slots[8] = Some(shop);
        p.target = 0x401;
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!((targets(&mut p, &sent), p.target), (vec![0x300], 0x300), "the merchant left");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    /// Auto Target, from 0x00DB as it comes: a creature whose figure on the
    /// player is a heal (positive: a familiar's, petition 2378, Healbot) is
    /// never taken, the one that hit it (negative) is.
    #[test]
    fn auto_target_never_takes_a_healer() {
        crate::settings::set_client(crate::settings::ClientOptions { auto_target: true, ..Default::default() });
        let (mut p, sent) = rig(&[]);
        let me = p.self_id32().expect("the player's id");
        p.entities.slots[5] = Some(creature(0x300, 0, [1.0, 0.0, 0.0]));
        p.entities.slots[6] = Some(creature(0x301, 0, [8.0, 0.0, 0.0]));
        let figure = |attacker: u32, amount: i64| {
            let mut w = net::stream::Writer::default();
            w.u32(attacker).signed(amount).u32(me);
            w.data
        };
        p.damage_indication_tagged(&figure(0x300, 130), 0, false);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert!(targets(&mut p, &sent).is_empty() && p.target == u32::MAX, "the healer was taken");
        p.damage_indication_tagged(&figure(0x301, -40), 0, false);
        p.auto_frame_at(glam::Vec3::ZERO);
        assert_eq!((targets(&mut p, &sent), p.target), (vec![0x301], 0x301), "the attacker, farther, is the one taken");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    /// The typed commands: `/autotarget` (longer than the game's ten
    /// characters of a command word) and `/at` turn Auto Target; `/autocast 1
    /// buff` names a slot's kind, `/autocast 1 off` takes it off.
    #[test]
    fn the_typed_commands() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, _sent) = rig(&[ability(3, 0, "Deft Hands", 0)]);
        p.chat_line("/autotarget on");
        assert!(crate::settings::auto_target());
        p.chat_line("/AutoTarget");
        assert!(!crate::settings::auto_target(), "no word: the other");
        p.chat_line("/at on");
        assert!(crate::settings::auto_target());
        p.chat_line("/autocast 1 buff");
        assert_eq!(p.autocast.on.get(&3), Some(&Kind::Buff));
        p.chat_line("/autocast 1 off");
        assert!(p.autocast.on.is_empty());
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    /// A right click on a bar's ability turns its auto and marks it; on an
    /// empty slot, nothing (the world's click as ever).
    #[test]
    fn a_right_click_on_a_slot_turns_its_auto() {
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let (mut p, _sent) = rig(&[net::dump::Ability { icon_front: 5, desc: "Target, Decrease Hitpoints by 84".into(), ..ability(7, 0, "Fiery Burst", 1) }]);
        let bars = p.hud_bars();
        p.hud_menus.build(&p.abilities, &p.dump.inventory, &p.gear, bars);
        // the first bar where the game puts it (`HudMenu::new`)
        let at = [430, 25];
        let row = |n: i32| [(at[0] + 170) as f32, (at[1] - 4 + 31 * n + 10) as f32];
        assert!(!p.auto_point(row(1)), "an empty slot: not the bar's");
        assert!(p.auto_point(row(0)));
        assert_eq!(p.autocast.on.get(&7), Some(&Kind::Attack));
        assert_eq!(p.hud_menus.auto, [7]);
        assert!(crate::settings::auto_cast_file().contains("7=attack"), "kept");
        assert!(p.auto_point(row(0)));
        assert!(p.autocast.on.is_empty(), "and off again");
    }

    #[test]
    fn selected_group_member_returns_after_leaving_view() {
        let saved = crate::settings::client();
        for swap in [false, true] {
            for clear_manually in [false, true] {
                crate::settings::set_client(crate::settings::ClientOptions { auto_target: true, auto_target_swap: swap, ..Default::default() });
                let (mut p, sent) = rig(&[]);
                p.group.in_group = true;
                p.group.members = vec![crate::group::Member { id: 0x200, active: true, ..Default::default() }];
                let member = creature(0x200, 2, [3.0, 0.0, 0.0]);
                p.entities.slots[4] = Some(member.clone());
                p.target_id(0x200);
                assert_eq!(targets(&mut p, &sent), [0x200]);
                p.entities.slots[4] = None;
                p.entities.slots[5] = Some(creature(0x300, 0, [8.0, 0.0, 0.0]));
                p.auto_hit(0x300, 0x100);
                p.auto_frame_at(glam::Vec3::ZERO);
                assert_eq!(p.target, 0x200);
                assert!(p.target_name().is_none());
                assert!(targets(&mut p, &sent).is_empty());

                // The HUD can resolve the same ID on a different stream slot.
                p.entities.slots[8] = Some(member);
                assert_eq!(p.target_name().as_deref(), Some("c200"));
                p.entities.slots[8] = None;
                if clear_manually {
                    p.clear_target();
                } else {
                    p.group.clear();
                }
                p.auto_frame_at(glam::Vec3::ZERO);
                assert_eq!(targets(&mut p, &sent), [0x300]);
            }
        }
        crate::settings::set_client(saved);
    }
}
