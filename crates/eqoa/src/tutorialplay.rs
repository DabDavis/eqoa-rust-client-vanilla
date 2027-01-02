//! The new player's tutorial in play (`crate::tutorial`): when its card is up, what the player
//! did of it, and its one button.

use super::Play;
use crate::tutorial::{Giver, QUEST_LEVELS, See, Topic, Way, is_coachman, is_spiritmaster};
use vi::ui::Vui;

/// How far the player walks to have learnt to (game units).
const WALKED: f32 = 3.0;
/// How often the guide looks at the character (ms): it goes through what is carried and the
/// quests' marks, which is nothing to do every frame on a weak machine.
const LOOK: i64 = 300;
/// The card at the left, under the compass and the player's bars, where the middle of the view
/// (and whoever it says to talk to) stays clear: its top, and its middle from the screen's side.
/// A group's bars and a pet's are there too, and a 4:3 screen has no such room: then it is in
/// the middle at the top.
const LEFT: [i32; 2] = [165, 104];
/// The card's top in the middle: the frame's, or under the PC interface's target box and the touch
/// screen's Select and Start.
const TOP: i32 = 14;
const TOP_PC: i32 = 84;
const TOP_TOUCH: i32 = 48;
/// The art every spell scroll carries (go-eqoa-server's `scrollIcon`).
const SCROLL: u32 = -607_649_328_i32 as u32;

/// go-eqoa-server's word, once a session, to who has no boon on and may have one, on a server
/// whose boards give it: what it gives is between these.
const BOON_LINE: [&str; 2] = ["The Boon is available at all City Announcements: ", " of play."];
/// The boards (world, x, z), for the way to one not in view yet; the one in view is where it is.
const BOARDS: [(u8, f32, f32); 18] = [
    (0, 25306.0, 15748.0), (0, 15304.0, 8971.0), (0, 15358.0, 9272.0), (0, 24915.0, 9429.0), (0, 13176.0, 4388.0), (0, 18417.0, 7493.0), (0, 19314.0, 6727.0), (0, 9205.0, 12733.0), (0, 4614.0, 17186.0),
    (0, 23457.0, 6495.0), (0, 23635.0, 6262.0), (0, 16787.0, 15344.0), (0, 25290.0, 31213.0), (0, 4863.0, 21454.0), (0, 4938.0, 21376.0), (0, 18749.0, 11086.0), (0, 13598.0, 14776.0), (1, 8949.0, 7229.0),
];
/// How far a board is still the town's the player is in.
const TOWN: f32 = 900.0;

/// What the boon gives, of the server's line of it: "4x experience for 4 hours".
fn boon_of(line: &str) -> Option<&str> {
    line.strip_prefix(BOON_LINE[0])?.strip_suffix(BOON_LINE[1])
}

/// Whether an NPC is a town's announcement board (the server's `boardName`; Surefall's is short an n).
fn is_board(name: &str) -> bool {
    ["Announcements", "Anouncements"].iter().any(|w| name.ends_with(w))
}

/// Quests anyone may take at level 1 that are no class's own: the crafts' and the stories'.
fn aside(name: &str) -> bool {
    ["crafting", "Tailoring", "Tales of"].iter().any(|w| name.contains(w))
}

/// Who has the class's next quest: of the marks of a quest to take ("!") in the player's
/// world, the highest level's, then the nearest.
fn giver(marks: &[net::session::QuestMark], world: u8, level: i32, [x, _, z]: [f32; 3]) -> Option<Giver> {
    let of = |m: &net::session::QuestMark| {
        m.quests.iter().filter(|q| !q.later && q.levels.1 >= 60 && !aside(&q.name)).map(|q| i32::from(q.levels.0)).filter(|l| *l <= level && QUEST_LEVELS.contains(l)).max()
    };
    marks
        .iter()
        .filter(|m| m.kind == 1 && m.world == world)
        .filter_map(|m| Some((of(m)?, m)))
        .min_by(|(a, m), (b, n)| b.cmp(a).then((m.x - x).hypot(m.z - z).total_cmp(&(n.x - x).hypot(n.z - z))))
        .map(|(level, m)| Giver { name: m.npc.clone(), level, to: [m.x - x, m.z - z], ..Default::default() })
}

/// Whom the quests it is on send the character to next: the marks of a step at an NPC ("?") in
/// the player's world, the nearest first.
fn steps(marks: &[net::session::QuestMark], world: u8, [x, _, z]: [f32; 3]) -> Vec<Giver> {
    let mut v: Vec<Giver> = marks
        .iter()
        .filter(|m| m.kind == 2 && m.world == world)
        .map(|m| Giver { name: m.npc.clone(), line: m.quests.first().map(|q| q.line.clone()).unwrap_or_default(), level: 0, to: [m.x - x, m.z - z] })
        .collect();
    v.sort_by(|a, b| a.to[0].hypot(a.to[1]).total_cmp(&b.to[0].hypot(b.to[1])));
    v
}

/// The nearest of what its quests hunt.
fn prey(marks: &[net::session::QuestMark], world: u8, [x, _, z]: [f32; 3]) -> Option<Giver> {
    let near = |g: &Giver| g.to[0].hypot(g.to[1]);
    let all = marks.iter().filter(|m| m.kind == 3 && m.world == world).map(|m| Giver { name: m.npc.clone(), to: [m.x - x, m.z - z], ..Default::default() });
    all.min_by(|a, b| near(a).total_cmp(&near(b)))
}

/// Something carried the character can wear in a place with nothing in it: armour, or a
/// weapon for empty hands.
fn wearable(items: &[net::dump::NetItem], class: i64, race: i64, level: i64) -> Option<String> {
    let taken = |slot: i64| items.iter().any(|i| i.equip_slot == slot);
    items
        .iter()
        .filter(|i| i.equip_slot == -1 && i.item.wear_slot != -1 && crate::inventory::can_use(i, class, race, level))
        .find(|i| (0..=14).chain([21]).any(|s| crate::inventory::can_wear_in(i.item.wear_slot, s) && !taken(s)))
        .map(|i| i.item.name.clone())
}

/// The ability a scroll teaches, as the server reads its name: "Sneak Scroll" is Sneak, "Root
/// (CL)" Root.
fn taught(name: &str) -> &str {
    let n = name.split(" (").next().unwrap_or(name).trim();
    match n.len().checked_sub(7) {
        Some(k) if n.is_char_boundary(k) && n[k..].eq_ignore_ascii_case(" scroll") => &n[..k],
        _ => n,
    }
}

/// An ability a carried scroll would teach the character that it does not `know`. What only
/// looks like a scroll (a letter, a quest's parchment) is every class's, and a scroll is not.
fn learnable(items: &[net::dump::NetItem], class: i64, race: i64, level: i64, know: impl Fn(&str) -> bool) -> Option<String> {
    const EVERY_CLASS: i64 = 0x7FFF;
    items
        .iter()
        .filter(|i| i.item.icon as u32 == SCROLL && i.item.class_mask & EVERY_CLASS != EVERY_CLASS && crate::inventory::can_use(i, class, race, level))
        .map(|i| taught(&i.item.name))
        .find(|n| !know(n))
        .map(str::to_string)
}

impl Play {
    /// The character's guide, as it enters the world.
    pub(super) fn enter_tutorial(&mut self) {
        let (id, level) = (self.player.server_id, self.dump.player.level as i32);
        let name = self.dump.player.name.clone();
        self.tutorial.enter(id, &name, level);
        match std::env::var("EQOA_TUTORIAL").as_deref() {
            Ok("new") => self.tutorial.begin(),
            Ok(_) => self.tutorial.start(),
            Err(_) => {}
        }
    }

    /// What the words go by now: what was pressed last, and what the character has.
    pub(super) fn tutorial_way(&self) -> Way {
        use crate::tutorial::{Device, last_used};
        let touch = self.touched || last_used(Device::Touch);
        Way {
            pad: touch || !self.keyboard || last_used(Device::Pad),
            touch,
            pc: crate::settings::pc_mode(),
            mouse: crate::tutorial::mouse(),
            map: crate::settings::map(),
            finder: self.session.group_finder,
            jump: self.session.jumps,
            boon: self.tutorial.boon.is_some(),
        }
    }

    /// `/tips` goes on with the tutorial, `/tips off` pauses it, `/tips all` is every card to read.
    pub(super) fn tutorial_command(&mut self, rest: &str) {
        let line = match rest.trim().to_ascii_lowercase().as_str() {
            "off" => {
                self.tutorial.pause();
                if self.tutorial.has() { "Tutorial paused. Type /tips to go on from here." } else { "Tips are off. Type /tips to see them again." }
            }
            rest if rest == "all" || !self.tutorial.has() => {
                self.tutorial.read();
                "Here are all the tips. Type /tips off to end them."
            }
            _ => {
                self.tutorial.start();
                "On with the tutorial. Type /tips off to pause it."
            }
        };
        self.add_chat(line.into(), [1.0; 4]);
    }

    /// A line of the chat, as the server wrote it: the boon there is to have.
    pub(super) fn tutorial_heard(&mut self, line: &str) {
        if let Some(b) = boon_of(line) {
            self.tutorial.boon = Some(b.to_string());
        }
    }

    /// The town's announcement board: the nearest in view, else where one is known to stand.
    fn tutorial_board(&self) -> Option<Giver> {
        let [x, _, z] = self.last_pos;
        let near = |v: &[f32; 2]| v[0].hypot(v[1]);
        let seen = self.entities.slots.iter().flatten().filter(|e| e.creature.as_ref().is_some_and(|c| is_board(&c.name))).map(|e| [e.pos[0] - x, e.pos[2] - z]);
        let to = seen.min_by(|a, b| near(a).total_cmp(&near(b))).or_else(|| {
            let world = self.player.world as u8;
            BOARDS.iter().filter(|b| b.0 == world).map(|b| [b.1 - x, b.2 - z]).filter(|v| near(v) <= TOWN).min_by(|a, b| near(a).total_cmp(&near(b)))
        })?;
        Some(Giver { to, ..Default::default() })
    }

    /// The character as the guide sees it.
    fn tutorial_see(&self) -> See {
        let p = &self.dump.player;
        let (items, level) = (&self.dump.inventory.items, p.level as i32);
        let [hp, most] = [self.stats.stat[7], self.stats.stat[8]];
        let marks = crate::settings::quest_markers() && crate::settings::map() && self.session.quest_marks_offer;
        let world = self.player.world as u8;
        See {
            level,
            fighting: self.auto_attack || self.self_fighting() == Some(true),
            hurt: most > 0 && hp > 0 && hp * 2 < most,
            well: hp * 10 >= most * 9,
            died: self.tutorial.died,
            exp: p.exp,
            quests: self.session.quest_progress.iter().map(|q| q.name.clone()).collect(),
            finished: 0,
            prey: if marks { prey(&self.session.quest_marks, world, self.last_pos) } else { None },
            hunt: marks && self.session.quest_marks.iter().any(|m| m.kind == 3 && m.world == world),
            marks,
            giver: if marks { giver(&self.session.quest_marks, world, level, self.last_pos) } else { None },
            steps: if marks { steps(&self.session.quest_marks, world, self.last_pos) } else { Vec::new() },
            boon: None,
            board: self.tutorial.boon.as_ref().and_then(|_| self.tutorial_board()),
            wear: wearable(items, p.class, p.race, p.level),
            worn: items.iter().filter(|i| i.equip_slot != -1).count(),
            scroll: learnable(items, p.class, p.race, p.level, |n| self.abilities.values().any(|a| a.name.eq_ignore_ascii_case(n))),
            unslotted: self.abilities.values().any(|a| a.slot < 0),
            loot: items.iter().filter(|i| i.equip_slot == -1 && i.quick_slot == -1 && i.item.no_trade == 0).count(),
            grouped: self.group.in_group,
            heading: 0.0,
        }
    }

    /// What the player does now that the tutorial waits for: whatever is up, as most are windows.
    fn tutorial_saw(&mut self, s: &See) {
        let talks = |p: &Play, is: fn(&str) -> bool| {
            p.talking() && p.entities.slots.iter().flatten().any(|e| e.id == p.target && e.creature.as_ref().is_some_and(|c| is(&c.name)))
        };
        let blessed = (0..self.effects.count.max(0) as usize).any(|i| String::from_utf16_lossy(&self.effects.name[i]).starts_with("Boon"));
        let did = [
            (Topic::Move, self.tutorial.from.is_some_and(|f| (f[0] - self.last_pos[0]).hypot(f[2] - self.last_pos[2]) >= WALKED)),
            (Topic::Boon, blessed),
            (Topic::Bind, talks(self, is_spiritmaster)),
            (Topic::Coach, talks(self, is_coachman)),
            (Topic::Abilities, self.mode == 5),
            (Topic::Map, self.map.open),
            (Topic::Switch, self.mode == 34),
            (Topic::Loot, self.npcw.corpse.is_some()),
            (Topic::Sell, self.mode == 10),
            (Topic::Bank, self.mode == 11),
            (Topic::Group, self.group_finder_owns()),
            (Topic::Rest, s.well),
            (Topic::Scroll, s.scroll.is_none()),
        ];
        for (t, _) in did.into_iter().filter(|d| d.1) {
            self.tutorial.saw(t);
        }
    }

    /// Training points sent off.
    pub(super) fn tutorial_trained(&mut self) {
        self.tutorial.saw(Topic::Train);
    }

    /// Whether the card may be on the screen: play alone, or its chat line, the update's
    /// question not there. A fight does not take it away (one of them is about fighting).
    fn tutorial_may(&mut self) -> bool {
        let play = matches!(self.mode, 0 | 38) || self.mode == 2 && self.edit.inline_chat;
        play && !self.map.open && !self.is_dead() && self.world_change.is_none() && !self.loading_up() && !self.cutscene.active() && !crate::hideui::hidden() && !self.hud_moving() && !crate::update::offer_shown()
    }

    /// Its frame: what was done of it, and the card. `heading`: the camera's.
    pub(super) fn run_tutorial(&mut self, vui: &Vui, r: &mut dyn crate::ui::Layout, heading: f32) {
        if !self.tutorial.on() {
            return;
        }
        let dead = self.is_dead();
        self.tutorial.died |= self.tutorial.dead && !dead;
        self.tutorial.dead = dead;
        if self.tutorial.looked.is_none_or(|t| !(0..LOOK).contains(&(vui.time - t))) {
            self.tutorial.looked = Some(vui.time);
            self.tutorial.see = self.tutorial_see();
            let s = self.tutorial.see.clone();
            self.tutorial.look(&s, vui.time);
        }
        let mut s = std::mem::take(&mut self.tutorial.see);
        s.heading = heading;
        self.tutorial_saw(&s);
        if self.tutorial_may() {
            let w = self.tutorial_way();
            if let Some(c) = self.tutorial.frame(&w, &s, vui.time) {
                self.cues.push(crate::sound::Cue::Ui(c));
            }
            // it tells of the group finder itself: the finder's own welcome is not for after it
            if self.tutorial.topic() == Some(Topic::Group) && self.group_finder_welcomed() {
                crate::settings::finder_welcome_seen();
            }
            self.tutorial.from.get_or_insert(self.last_pos);
            let side = r.side();
            let top = if w.touch { TOP_TOUCH } else if w.pc { TOP_PC } else { TOP };
            // a 4:3 screen's minimap and ability bar leave the middle less room on their side
            let mid = if !w.pc && side < 40 { 320 - 36 } else { 320 };
            let clear = !w.touch && side >= 40 && !s.grouped && self.pet_id == u32::MAX;
            let at = if clear { LEFT } else { [mid, top] };
            // (drawn from the screen's own side; a press is measured from the frame's)
            self.tutorial.shift = if clear { side } else { 0 };
            if clear {
                r.anchor(render::ui::Anchor::Left);
            }
            crate::settings::with_hand_binds(|b| self.tutorial.draw(vui, r, &w, &s, b, at));
            r.anchor(render::ui::Anchor::Middle);
        } else {
            self.tutorial.hide();
        }
        self.tutorial.see = s;
    }

    /// A press at frame point `p` on the card.
    pub(super) fn tutorial_press(&mut self, p: [f32; 2]) -> bool {
        let (w, s) = (self.tutorial_way(), self.tutorial.see.clone());
        let now = self.tutorial.looked.unwrap_or(0);
        let took = self.tutorial.press(&w, &s, p, now);
        if took {
            self.cues.push(crate::sound::Cue::Ui(11));
        }
        took
    }

    /// A card up and play alone: a held Backspace's repeats are nothing.
    pub fn tutorial_up(&self) -> bool {
        self.tutorial.topic().is_some() && matches!(self.mode, 0 | 38)
    }

    /// Backspace or Select: the card's while one is up in play, nothing else's then. `now`:
    /// the window's clock, which times the hold.
    pub fn tutorial_button(&mut self, down: bool, now: i64) -> bool {
        if self.tutorial.topic().is_none() || down && (!matches!(self.mode, 0 | 38) || self.keyboard_typing()) {
            return false;
        }
        let (w, s) = (self.tutorial_way(), self.tutorial.see.clone());
        self.tutorial.button(&w, &s, down, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::session::{MarkQuest, QuestMark};

    fn mark(npc: &str, at: [f32; 2], quest: &str, levels: (u8, u8)) -> QuestMark {
        QuestMark { kind: 1, world: 0, x: at[0], z: at[1], npc: npc.into(), quests: vec![MarkQuest { name: quest.into(), levels, ..Default::default() }] }
    }

    /// The class's own next quest: the highest the level allows, the nearest of those; the
    /// crafts', a story's, one of another land or for later are not it.
    #[test]
    fn who_has_the_next_quest() {
        let mut marks = vec![
            mark("Merchant Ulan", [1.0, 0.0], "Armorcrafting", (1, 60)),
            mark("Bard Olly", [2.0, 0.0], "Tales of the Sands", (1, 60)),
            mark("Lilara", [2.0, 0.0], "Lilara's Lost Kitty", (5, 20)),
            mark("Commander Nothard", [40.0, 30.0], "The Militia Bracer", (1, 60)),
            mark("Far Away", [400.0, 30.0], "A Warrior's Tunic", (1, 60)),
        ];
        let at = |m: &[QuestMark], level| giver(m, 0, level, [10.0, 5.0, -10.0]).map(|g| (g.name, g.level, g.to));
        assert_eq!(at(&marks, 1), Some(("Commander Nothard".into(), 1, [30.0, 40.0])));
        marks.push(mark("Guard Sareken", [90.0, 0.0], "Bandits", (5, 60)));
        assert_eq!(at(&marks, 4).unwrap().0, "Commander Nothard");
        assert_eq!(at(&marks, 6).unwrap(), ("Guard Sareken".into(), 5, [80.0, 10.0]));
        assert_eq!(giver(&marks, 2, 6, [0.0; 3]), None, "another land's");
        marks.iter_mut().for_each(|m| m.quests[0].later = true);
        assert_eq!(at(&marks, 6), None);
    }

    /// What is carried and could be worn: not what is worn, what its place is taken for, or
    /// what the class, race or level has no use of.
    #[test]
    fn what_could_be_worn() {
        let item = |name: &str, wear: i64, equip: i64| net::dump::NetItem {
            equip_slot: equip, quick_slot: -1,
            item: net::dump::Item { name: name.into(), wear_slot: wear, class_mask: 1, race_mask: 1, level_req: 1, ..Default::default() }, ..Default::default()
        };
        let see = |i: &[net::dump::NetItem]| wearable(i, 0, 0, 1);
        assert_eq!(see(&[item("Rat Fur", -1, -1), item("Tunic", 5, -1)]).as_deref(), Some("Tunic"));
        assert_eq!(see(&[item("Tunic", 5, 5), item("Better Tunic", 5, -1)]), None, "its place is taken");
        assert_eq!(see(&[item("Ring", 3, 2), item("Ring", 3, -1)]).as_deref(), Some("Ring"), "the other finger");
        assert_eq!(see(&[item("Axe", 12, -1)]).as_deref(), Some("Axe"));
        assert_eq!(see(&[item("Sword", 12, 14), item("Great Axe", 20, -1)]), None);
        assert_eq!(wearable(&[item("Tunic", 5, -1)], 1, 0, 1), None, "another class's");
    }

    /// The server's line of the boon, and the boards' names.
    #[test]
    fn the_boon_is_heard_of() {
        assert_eq!(boon_of("The Boon is available at all City Announcements: 4x experience for 4 hours of play."), Some("4x experience for 4 hours"));
        assert_eq!(boon_of("Ulf: The Boon is available at all City Announcements: none"), None);
        assert!(is_board("Halas Announcements") && is_board("Surefall Anouncements") && !is_board("signpost"));
    }

    /// Whom the quests send the player to, the nearest first; a creature's mark and another
    /// land's are not it.
    #[test]
    fn where_the_quest_goes_next() {
        let step = |npc: &str, x: f32, kind: u8| QuestMark { kind, ..mark(npc, [x, 0.0], "A Rogue's Tunic", (1, 60)) };
        let marks = [step("Far", 90.0, 2), step("Near", -20.0, 2), step("large rat", 1.0, 3), step("Giver", 2.0, 1), QuestMark { world: 3, ..step("Elsewhere", 0.0, 2) }];
        let v = steps(&marks, 0, [0.0; 3]);
        assert_eq!(v.iter().map(|g| (g.name.as_str(), g.to)).collect::<Vec<_>>(), [("Near", [-20.0, 0.0]), ("Far", [90.0, 0.0])]);
    }

    /// A scroll to learn from: not one known, another class's, for a later level, or a letter.
    #[test]
    fn what_could_be_learnt() {
        let scroll = |name: &str, classes: i64, level: i64| net::dump::NetItem {
            equip_slot: -1, quick_slot: -1,
            item: net::dump::Item { name: name.into(), icon: i64::from(SCROLL), wear_slot: -1, class_mask: classes, race_mask: 1, level_req: level, ..Default::default() }, ..Default::default()
        };
        let see = |i: &[net::dump::NetItem]| learnable(i, 6, 0, 4, |n| n.eq_ignore_ascii_case("Quick Blade"));
        assert_eq!(see(&[scroll("mystical parchment", 0x7FFF, 1), scroll("Sneak Scroll", 64, 3)]).as_deref(), Some("Sneak"));
        assert_eq!(see(&[scroll("quick blade scroll", 64, 1), scroll("Root (CL)", 512, 1), scroll("Acrobatics Scroll", 64, 7)]), None);
        assert_eq!((taught("Root (SHA/DRD)"), taught("Scroll"), taught("Minor Blessing")), ("Root", "Scroll", "Minor Blessing"));
    }

    /// A card comes up in play, goes while a window is, and what it asks finishes it; a click
    /// on its button passes it and one beside it is the world's.
    #[test]
    fn a_card_is_done_by_doing_it() {
        if !super::super::offline_hud_test::has_disc() {
            return;
        }
        crate::settings::testing::reset(false);
        let mut p = super::super::offline_hud_test::fixture_play();
        let (mut vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        p.loading.wait = None;
        p.dump.player.level = 1;
        p.dump.inventory.items.clear();
        let mut run = |p: &mut Play, ms: i64| {
            for _ in 0..ms / 100 {
                vui.time += 100;
                p.run_tutorial(&vui, &mut r, 0.0);
            }
        };
        p.tutorial.begin();
        run(&mut p, 1000);
        assert_eq!(p.tutorial.topic(), Some(Topic::Move));
        assert!(!p.tutorial_press([5.0, 400.0]), "the world's");
        // Hide makes it small, and a click opens it
        let hide = p.tutorial.hit(true);
        assert!(p.tutorial_press(hide));
        run(&mut p, 100);
        let bar = p.tutorial.hit(true);
        assert!(p.tutorial_press(bar) && p.tutorial.topic() == Some(Topic::Move));
        p.last_pos[0] += 20.0;
        run(&mut p, 3000);
        assert_eq!(p.tutorial.topic(), Some(Topic::Quest), "walked");
        p.session.quest_marks_offer = true;
        p.session.quest_progress = vec![net::session::TrackedQuest { name: "The Militia Bracer".into(), goals: Vec::new(), ability: false }];
        run(&mut p, 3000);
        assert_eq!(p.tutorial.topic(), Some(Topic::First), "taken; no boon here");
        p.session.quest_progress.clear();
        p.dump.player.level = 2;
        run(&mut p, 3000);
        assert_eq!(p.tutorial.topic(), Some(Topic::Train), "handed in");
        p.mode = 12;
        run(&mut p, 1000);
        p.mode = 0;
        run(&mut p, 1000);
        assert_eq!(p.tutorial.topic(), Some(Topic::Train), "looked at, not spent");
        p.tutorial_trained();
        run(&mut p, 3000);
        assert_ne!(p.tutorial.topic(), Some(Topic::Train));
        let at = p.tutorial.topic();
        p.tutorial_command("off");
        run(&mut p, 500);
        assert!(!p.tutorial.on() && p.tutorial.topic().is_none());
        p.tutorial_command("");
        run(&mut p, 500);
        assert_eq!(p.tutorial.topic(), at, "where it was");
        p.mode = 5;
        let hide = p.tutorial.hit(true);
        run(&mut p, 900);
        assert!(!p.tutorial_press(hide), "a window is up: no card, no press");
    }

    /// The first death's card comes as the character stands again.
    #[test]
    fn a_death_is_told_of_after() {
        if !super::super::offline_hud_test::has_disc() {
            return;
        }
        crate::settings::testing::reset(false);
        let mut p = super::super::offline_hud_test::fixture_play();
        let (mut vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        p.loading.wait = None;
        p.tutorial.begin();
        p.tutorial.dead = true;
        for _ in 0..40 {
            vui.time += 100;
            p.run_tutorial(&vui, &mut r, 0.0);
            if p.tutorial.topic() == Some(Topic::Move) {
                p.last_pos[0] += 1.0;
            }
        }
        assert!(p.tutorial.died);
    }
}
