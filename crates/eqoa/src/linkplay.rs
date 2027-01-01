//! Item links in play (`itemlink`; a GM's petition 1463): making
//! one from the inventory into the chat line, the line kept with its links, the
//! walk through the chat box's links with its history held, the windows, and
//! the server told the Extended row Item Links. The chat line's own sending is
//! `Play::chat_line_linked`.

use super::Play;
use crate::editbox::TextLink;
use net::itemlink::{LINKS_MOST, Linked};

#[cfg(test)]
#[path = "itemlink_test.rs"]
mod itemlink_test;

impl Play {
    /// Links can be made here: the server offered them and Item Links is on.
    pub(crate) fn links_made(&self) -> bool {
        crate::settings::item_links() && self.session.item_links_offer
    }

    /// Each frame: the server told what Item Links says (`agree_item_links`);
    /// off, the windows closed and the kept line's links let go; and the Chat
    /// page's note where the server has none.
    pub(super) fn agree_item_links(&mut self) {
        let on = crate::settings::item_links();
        self.session.agree_item_links(on);
        if !on {
            self.links.close_all();
            self.link_draft = None;
        }
        let note = (!self.session.item_links_offer).then_some("This server has no item links");
        if self.options_wnd.links_note.as_deref() != note {
            self.options_wnd.links_note = note.map(str::to_string);
        }
    }

    /// Link `id` opened, `name` its name as the line showed it: its window,
    /// the server asked for its item when it is not known (`itemlink::Links`).
    pub(super) fn open_link(&mut self, id: u32, name: &str) {
        if !crate::settings::item_links() {
            return;
        }
        if let Some(ask) = self.links.open(id, name) {
            self.session.ask_item_link(ask);
        }
        self.cues.push(crate::sound::Cue::Ui(13));
    }

    /// The item links' windows are up, and the chat box's links there to open:
    /// in play, with the box's history held, in the manual camera, and while a
    /// creature talks or asks (`talking`; Live petition 7677: a quest's choice
    /// writes its rewards' links just before it asks, and they opened only
    /// once it was answered).
    pub(crate) fn links_up(&self) -> bool {
        (self.talking() || matches!(self.mode, 0 | 33 | 38)) && !self.search.open && !crate::hideui::hidden()
    }

    /// A creature's words (mode 9) or its question (7) are up.
    pub(crate) fn talking(&self) -> bool {
        matches!(self.mode, 7 | 9)
    }

    /// Frame point `f` is on the conversation's own window.
    fn talk_covers(&self, f: [f32; 2]) -> bool {
        if self.pc_windows.frame_body().is_some() {
            return self.pc_windows.covers(self.mode, f);
        }
        match self.mode {
            7 => self.response.covers(f),
            9 => self.priv_chat.covers(f),
            _ => false,
        }
    }

    /// A click or a tap at window pixels `at` on an item link of the chat box
    /// (or of one of its windows), where the mouse's own press is not the
    /// box's (`chat_press`): while a creature talks, off its window, and a
    /// finger's in play. The link opened; false where there is none.
    pub(super) fn link_tap(&mut self, at: (f64, f64), size: (u32, u32), finger: bool) -> bool {
        let f = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        if !crate::settings::item_links() || !self.links_up() || !(finger || self.talking()) || self.talk_covers(f) {
            return false;
        }
        let Some(c) = self.wnd_chat.as_ref() else { return false };
        let link = (1..=crate::chat::TABS)
            .rev()
            .filter(|_| crate::settings::pc_mode())
            .find_map(|t| c.pane(t)?.link_at(Self::chat_pane_point(at, size, t)))
            .or_else(|| c.link_at(Self::chat_point(at, size)));
        let Some((id, name)) = link else { return false };
        self.open_link(id, &name);
        true
    }

    /// Escape or △ (the game's Exit; ○ in play is the HUD's Use): a creature's
    /// details window (`mobwnd`), else the newest link window closed; false
    /// with none open.
    pub fn close_link_window(&mut self) -> bool {
        // a creature's details window first (`mobwnd`): the newest of them,
        // where it is drawn (not over a conversation)
        let closed = (!self.talking() && self.mobwnd.close()) || self.links.close_newest();
        if closed {
            self.cues.push(crate::sound::Cue::Ui(8));
        }
        closed
    }

    /// A key while the chat box's history is held (mode 33): left walks up
    /// through the focused pane's links, right back down while one is
    /// lit, ✕ (Enter) opens the lit one, △ (Escape) closes the newest window.
    /// True when it was the walk's.
    pub(super) fn link_key(&mut self, key: i32) -> bool {
        if !crate::settings::item_links() {
            return false;
        }
        let Some(c) = self.wnd_chat.as_mut().map(|c| c.history_mut()) else { return false };
        match key {
            136 | 17 => {
                c.walk_older();
                true
            }
            137 | 18 if c.walking() => {
                c.walk_newer();
                true
            }
            134 | 13 if c.walking() => {
                if let Some((id, name)) = c.walked() {
                    self.open_link(id, &name);
                }
                true
            }
            132 | 27 if self.links.is_open() => self.close_link_window(),
            // □ (the inventory's Inspect key): the newest window's
            // description a page on, the top again after its end (petition 2961)
            133 if self.links.is_open() => {
                let more = self.links.page_newest();
                self.cues.push(crate::sound::Cue::Ui(if more { 11 } else { 9 }));
                true
            }
            _ => false,
        }
    }

    /// □ pressed with a link window up whose description goes on (its foot's
    /// "□ Page 1/2"): the next page, in play and beside a creature's words
    /// too. The foot shows □ all the time and □ turned the page only while the
    /// chat box's history was held (R2, `link_key`; Live petition 7930). △
    /// closes the window, and □ is play's again. False with none such.
    pub(super) fn link_page_key(&mut self) -> bool {
        if !self.links_up() || !self.links.paged() {
            return false;
        }
        self.links.page_newest();
        self.cues.push(crate::sound::Cue::Ui(11));
        true
    }

    /// The history is held where the walk through the links can go (the
    /// keyboard's left is its there).
    pub fn links_walkable(&self) -> bool {
        self.mode == 33 && crate::settings::item_links()
    }

    /// A link is lit by the walk (the keyboard's right and Enter are its).
    pub fn link_walking(&self) -> bool {
        self.mode == 33 && self.wnd_chat.as_ref().is_some_and(|c| c.history().walking())
    }

    /// Where in a `size` window the `k`th newest item link the chat box drew is
    /// (its middle, in the window's pixels): `chat_point` undone. For a
    /// headless run's `linkclick`.
    pub fn link_on_screen(&self, size: (u32, u32), k: usize) -> Option<(f64, f64)> {
        let p = self.wnd_chat.as_ref()?.newest_link_at(k)?;
        let f = crate::hudlayout::frame_point(crate::hudlayout::Piece::Chat, p, crate::hudlayout::Beyond::of(size));
        let w = render::ui::window_from_frame(size, f);
        Some((w[0] as f64, w[1] as f64))
    }

    /// The chat line as R3 and Enter open it (the channel's title), holding the
    /// line kept with its links where there is one.
    pub(super) fn open_chat_line(&mut self) {
        self.open_edit(0xB0F0000, 128, -1, false);
        self.edit.title = self.chat_title();
        if let Some((text, links)) = self.link_draft.clone() {
            self.edit.set_linked(&text, &links);
        }
    }

    /// The chat line given up: kept while it holds a link, until it is sent or
    /// emptied (the petition's "until they hit enter or clear out the text").
    pub(super) fn keep_link_draft(&mut self) {
        self.link_draft = (!self.edit.links.is_empty()).then(|| (self.edit.text.clone(), self.edit.links.clone()));
    }

    /// Item `i` of the player's list `list` (0 the pack, 1 the bank) linked: in
    /// the chat line at its caret where it is open, else the start menu closed
    /// and the chat line opened (with the line kept so far) and the item's name
    /// in it at its end; as a link either way. False, sound 9, where it does not
    /// go in (no room, four links already); nothing at all where links are not
    /// made.
    pub fn link_item(&mut self, list: u8, i: i32) -> bool {
        if !self.links_made() || i < 0 {
            return false;
        }
        let items = if list == 0 { &self.dump.inventory.items } else { &self.dump.bank.items.items };
        let Some(it) = items.get(i as usize) else { return false };
        // the name as a console's keyboard could type it (the server writes
        // its own in its place)
        let name: String = it.item.name.chars().filter(|&c| crate::editbox::typable(c)).collect();
        let (name, key) = (crate::ui::wide(name.trim()), it.inv_index);
        self.link_into_chat(&name, list, key)
    }

    /// Quest `i` of the journal linked as [`Play::link_item`] links an item
    /// (petition 8916), where the server takes quest links: by its journal
    /// line's key, named by the tracker's name for it where it came. The
    /// server puts the quest's name in its place; a pointer's line, after the
    /// quests', is no quest.
    pub fn link_quest(&mut self, i: i32) -> bool {
        if !self.links_made() || !self.session.quest_links_offer {
            return false;
        }
        let Some(i) = usize::try_from(i).ok() else { return false };
        let Some(line) = self.quests.titles.get(i) else { return false };
        let name: String = match self.session.quest_progress.get(i) {
            Some(q) => q.name.chars().filter(|&c| crate::editbox::typable(c)).collect(),
            None if self.session.quest_progress.is_empty() => "quest".to_string(),
            None => {
                self.cues.push(crate::sound::Cue::Ui(9));
                return false;
            }
        };
        let (name, key) = (crate::ui::wide(name.trim()), net::itemlink::line_key(line));
        // the journal gives way to the chat line: not back to the start menu
        self.quest_from_hud = false;
        self.link_into_chat(&name, net::itemlink::LIST_QUEST, key)
    }

    /// `name` into the chat line as a link of `list` and `key`, the line
    /// opened for it where it is not.
    fn link_into_chat(&mut self, name: &[u16], list: u8, key: u32) -> bool {
        if self.mode != 2 || self.edit.purpose != 0x0B0F_0000 {
            // out of the bank's window as its Done takes it out, the chat box
            // let go of the bank's fixed place
            if self.mode == 11 {
                self.bank_close();
                if let Some(c) = self.wnd_chat.as_mut() {
                    c.mode = 0;
                }
            }
            self.set_mode_zero();
            self.open_chat_line();
        }
        let now = self.session.now() as i64;
        let ok = self.edit.insert_link(name, list, key, now);
        self.cues.push(crate::sound::Cue::Ui(if ok { 13 } else { 9 }));
        ok
    }

    /// A typed line's links as they go (`net::itemlink::Linked`): those in it
    /// from `from` on, each one's place counted from there and moved to `at` in
    /// the line that goes; at most `LINKS_MOST`.
    pub(super) fn wire_links(wide: &[u16], links: &[TextLink], from: usize, at: usize) -> Vec<Linked> {
        links
            .iter()
            .filter(|l| l.start >= from && l.len > 0 && l.start + l.len <= wide.len())
            .take(LINKS_MOST)
            .map(|l| Linked { start: (l.start - from + at) as u16, len: l.len as u16, list: l.list, key: l.key })
            .collect()
    }

    /// The link windows (`links_up`), over the world in play and the chat box's
    /// history, and over a creature's words beside their window (none with the
    /// UI hidden): each its item's lines (`infotext`'s `link_item`) and icon.
    /// `side` is the frame pixels the window shows beyond each side (the
    /// windows' band widens by it).
    pub(super) fn run_links(&mut self, vui: &vi::ui::Vui, r: &mut crate::ui::UiRaster, side: i32) {
        self.links.talk = self.talking();
        if !self.links.is_open() || !(self.talking() || matches!(self.mode, 0 | 33 | 38)) || crate::hideui::hidden() {
            return;
        }
        let attack_words = self.start.as_ref().map(|s| s.attack_words.clone()).unwrap_or_default();
        let pl = &self.dump.player;
        let info = crate::infotext::Info {
            words: &vui.words,
            inv: &self.dump.inventory,
            hp: [self.stats.stat[7], self.stats.stat[8], self.stats.stat[9], self.stats.stat[10]],
            base: &self.stats.base,
            cur: Some(&self.stats.stat),
            class: pl.class,
            level: pl.level,
            attack_words: &attack_words,
        };
        let flags = net::session::EXPANSION_FLAGS;
        let describe = |it: &net::dump::NetItem, fits: &dyn Fn(&str) -> bool| info.link_item(it, fits);
        let icon = |it: &net::dump::NetItem| crate::inventory::item_icon(it, flags) as i32;
        let compare = |it: &net::dump::NetItem| crate::compare::Inspection::new(info.inv, it, pl.class, pl.race, pl.level);
        if self.links.use_frames() {
            self.links.draw_framed(vui, r, &describe, &icon, &compare);
        } else {
            // cut to the window's sides, not the 4:3 frame's: a wide window's cards go past those
            let anchor = std::mem::replace(&mut r.ui.anchor, render::ui::Anchor::Wide);
            self.links.draw(vui, r, side, &describe, &icon, &compare);
            r.ui.anchor = anchor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::session::{Player, Session};

    /// Play on a session that offered item links (`linked`) or not, recording
    /// what it sends, its pack holding a sword and a gem and its bank a helm.
    fn play(linked: bool) -> Play {
        struct Nowhere;
        impl net::session::Datagrams for Nowhere {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let mut s = Session::connect_with(Box::new(Nowhere), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        s.record = Some(Vec::new());
        s.item_links_offer = linked;
        let mut dump = Box::<net::dump::MemoryDump>::default();
        let item = |name: &str, key: u32| {
            let mut it = net::dump::NetItem { inv_index: key, ..Default::default() };
            it.item.name = name.to_string();
            it
        };
        dump.inventory.items = vec![item("Rusty Sword", 3), item("Star Rose Quartz", 9)];
        dump.bank.items.items = vec![item("Helm of `Iron", 5)];
        let mut p = Play::new(s, Player::default(), dump);
        p.agree_item_links();
        p
    }

    /// A right click on a monster where the server offered a creature's details
    /// (`mobwnd`, Heirloom petition 3163): targeted, asked about (0x7EFB with its
    /// id) and its window opened; the answer fills it, Escape (`close_link_window`)
    /// closes it. The controls: a townsperson (the NPC bit), a player, a corpse,
    /// and any creature on a server with no offer are no such click (false,
    /// nothing sent).
    #[test]
    fn a_right_click_asks_for_a_creatures_details() {
        let creature = |id: u32, name: &str, flags: u16, p256: u8, p18: u8| net::entity::Entity {
            id,
            p18,
            creature: Some(net::entity::Creature { name: name.into(), npc_flags: flags, p256, ..Default::default() }),
            ..Default::default()
        };
        let mut p = play(false);
        p.entities.slots[0] = Some(creature(0x20, "moss snake", 0, 0, 0));
        p.entities.slots[1] = Some(creature(0x21, "Guard Tolin", 0x80, 0, 0));
        p.entities.slots[2] = Some(creature(0x22, "Kalamer", 0, 2, 0));
        p.entities.slots[3] = Some(creature(0x23, "fruit bat", 0, 0, 2));
        taken(&mut p);
        assert!(!p.mob_details_click(Some(0x20)) && taken(&mut p).is_empty(), "the control: no offer");
        p.session.mob_details_offer = true;
        for id in [0x21, 0x22, 0x23] {
            assert!(!p.mob_details_click(Some(id)), "{id:#x} is no monster");
        }
        assert!(taken(&mut p).is_empty() && !p.mobwnd.is_open());
        assert!(p.mob_details_click(Some(0x20)));
        assert_eq!(p.target, 0x20);
        assert_eq!(taken(&mut p), vec![vec![0x10, 0, 0, 0, 0, 0, 0x20, 0, 0, 0], vec![0xFB, 0x7E, 1, 0x20, 0, 0, 0]], "targeted, then asked");
        assert!(p.mobwnd.is_open());
        let d = net::mobdetails::Details { name: "moss snake".into(), level: 3, class: "Warrior".into(), ..Default::default() };
        assert!(p.mobwnd.record(net::mobdetails::Answer { id: 0x20, status: net::mobdetails::Status::Shown, details: Some(d) }));
        assert!(p.close_link_window() && !p.mobwnd.is_open() && !p.close_link_window());
    }

    /// In a wide window the card beside a conversation is past the 4:3 frame's
    /// side and drawn whole there: the first real run cut it at the side ("Ring
    /// of Shift"). What is drawn after it is placed as before. The control: in a
    /// 4:3 window it is in the frame. Needs a graphics adapter; without one it
    /// says so and passes.
    #[test]
    fn a_card_beside_a_conversation_is_whole_in_a_wide_window() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        // a card's backdrop
        let Some((mut ui, assets)) = crate::ui::tests::layer_with(&[vi::ui::icon_id("black")]) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(false).unwrap();
        let mut p = play(true);
        p.mode = 7;
        for (id, name) in [(1, "Ring of Shifting Sands"), (2, "Ring of Mighty Sands")] {
            p.links.open(id, name);
            let mut it = net::dump::NetItem::default();
            it.item.name = name.into();
            p.links.record(id, Some(net::itemlink::Record::Item(Box::new(it))));
        }
        let vui = crate::pointer::testing::vui();
        for (size, past) in [((1280, 720), true), ((640, 480), false)] {
            ui.begin(size);
            let first = ui.quads.len();
            let side = ui.side() as i32;
            p.run_links(&vui, &mut assets.raster(&mut ui), side);
            assert!(ui.anchor == render::ui::Anchor::Middle, "left as it was");
            let across: Vec<[f32; 2]> = ui.quads[first..].iter().map(|q| q.pos.iter().fold([f32::MAX, f32::MIN], |a, p| [a[0].min(p[0]), a[1].max(p[0])])).collect();
            assert!(!across.is_empty());
            let reach = across.iter().fold([f32::MAX, f32::MIN], |a, x| [a[0].min(x[0]), a[1].max(x[1])]);
            assert_eq!((reach[0] < 0.0, reach[1] > 640.0), (past, past), "{size:?}: {reach:?}");
            for (q, x) in ui.quads[first..].iter().zip(&across) {
                let cut = q.clip.unwrap_or([0, 0, 640, 448]);
                assert!(cut[0] as f32 <= x[0] && x[1] <= cut[2] as f32, "{size:?}: {x:?} cut to {cut:?}");
            }
        }
        crate::settings::testing::reset(false);
    }

    /// The messages sent since the last look (each its bytes, its opcode first).
    fn taken(p: &mut Play) -> Vec<Vec<u8>> {
        std::mem::take(p.session.record.as_mut().unwrap()).into_iter().map(|(_, m)| m).collect()
    }

    /// The links of a 0x7E50 message: (start, len, list, key) each, after its
    /// route, target and text.
    fn wire(m: &[u8]) -> (u8, String, Vec<(u16, u16, u8, u32)>) {
        let mut r = net::stream::Reader::new(&m[2..]);
        let route = r.u8();
        r.u32();
        let text = r.wide(1024);
        let n = r.u8() as usize;
        let links = (0..n).map(|_| (r.u16(), r.u16(), r.u8(), r.u32())).collect();
        assert!(!r.error);
        (route, text, links)
    }

    /// Link Item (or a Shift+click) puts the item's name in the chat line as a
    /// link (its list and key); a second one from the bank goes after it (its
    /// name as a console could type it); Enter sends the line as 0x7E50 in
    /// place of 0x000B, each link where its name is. The control: on a server
    /// that made no offer nothing is linked, and the same words go as 0x000B.
    #[test]
    fn a_linked_line_goes_in_place_of_the_retail_one() {
        let mut p = play(true);
        taken(&mut p);
        p.mode = 13;
        assert!(p.link_item(0, 0));
        assert_eq!(p.mode, 2, "the start menu closed, the chat line open");
        p.edit.paste(" and", 0);
        // given up (Cancel), the line is kept with its link; the bank's helm
        // linked from the inventory opens it again with it
        p.keep_link_draft();
        p.mode = 13;
        assert!(p.link_item(1, 0));
        assert_eq!(String::from_utf16_lossy(&p.edit.text), "Rusty Sword and Helm of Iron");
        // with the chat line open a link goes in at its caret
        p.edit.paste(" or", 0);
        assert!(p.link_item(0, 1));
        assert_eq!(String::from_utf16_lossy(&p.edit.text), "Rusty Sword and Helm of Iron or Star Rose Quartz");
        p.edit.backspace(0);
        assert_eq!(String::from_utf16_lossy(&p.edit.text), "Rusty Sword and Helm of Iron or ", "taken whole, the space before it kept");
        for _ in 0..4 {
            p.edit.backspace(0);
        }
        p.edit_done(0x0B0F_0000);
        let sent = taken(&mut p);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(&sent[0][..2], &[0x50, 0x7E]);
        assert_eq!(wire(&sent[0]), (0, "Rusty Sword and Helm of Iron".into(), vec![(0, 11, 0, 3), (16, 12, 1, 5)]));
        assert!(p.link_draft.is_none(), "sent: nothing kept");
        // the control: no offer, no link; the words as ever
        let mut p = play(false);
        taken(&mut p);
        assert!(!p.link_item(0, 0) && p.mode != 2);
        p.chat_line_linked("Rusty Sword", &[TextLink { start: 0, len: 11, list: 0, key: 3 }]);
        let sent = taken(&mut p);
        assert_eq!(sent.len(), 1);
        assert_eq!(&sent[0][..2], &[0x0B, 0x00], "0x000B");
    }

    /// A slash command's word is not sent: its links count from after it; /s
    /// is a shout's route, /gu the guild's, /t goes whole. The control: an
    /// unknown command goes plain.
    #[test]
    fn a_commands_links_count_from_what_it_sends() {
        let mut p = play(true);
        taken(&mut p);
        let sword = |at: usize| [TextLink { start: at, len: 11, list: 0, key: 3 }];
        let first = |p: &mut Play| taken(p).into_iter().find(|m| m[1] == 0x7E).unwrap();
        p.chat_line_linked("/g see Rusty Sword", &sword(7));
        assert_eq!(wire(&first(&mut p)), (0, "see Rusty Sword".into(), vec![(4, 11, 0, 3)]));
        p.chat_line_linked("/s Rusty Sword", &sword(3));
        assert_eq!(wire(&first(&mut p)).0, 1, "a shout");
        p.chat_line_linked("/gu Rusty Sword", &sword(4));
        assert_eq!(wire(&first(&mut p)).0, 2, "the guild's");
        p.chat_line_linked("/t Bob Rusty Sword", &sword(7));
        assert_eq!(wire(&first(&mut p)), (0, "/t Bob Rusty Sword".into(), vec![(7, 11, 0, 3)]));
        p.reply_name = "Annabel".into();
        p.chat_line_linked("/r Rusty Sword", &sword(3));
        assert_eq!(wire(&first(&mut p)), (0, "/t Annabel Rusty Sword".into(), vec![(11, 11, 0, 3)]));
        p.chat_line_linked("/bug Rusty Sword", &sword(5));
        assert!(taken(&mut p).iter().all(|m| m[1] != 0x7E || m[0] == 0x0F), "a command: the plain line");
    }

    #[test]
    fn chat_punctuation_reaches_the_outgoing_line() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        for inline in [false, true] {
            let mut p = play(false);
            p.wnd_chat = Some(crate::chat::WndChat::new());
            p.keyboard = true;
            crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, inline_chat: inline, ..crate::settings::client() });
            p.keyboard_chat_key("");
            assert_eq!(p.inline_editing(), inline);
            taken(&mut p);
            for c in "WTB [shield] <$25> |".chars() {
                p.edit_key(c as i32, true);
            }
            let vui = vui();
            p.run_edit(&vui, &NullRaster);
            p.edit.paste(r"& * {a\b} ^`|", 0);
            p.edit_key(13, true);
            p.run_edit(&vui, &NullRaster);
            let sent = taken(&mut p);
            assert_eq!(sent.len(), 1);
            assert_eq!(&sent[0][..2], &[0x0B, 0]);
            assert_eq!(net::stream::Reader::new(&sent[0][2..]).wide(128), r"WTB [shield] <$25> & * {a\b} ^`");
        }
    }

    #[test]
    fn inline_keyboard_channel_switch_send_reply_and_cancel() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let mut p = play(true);
        p.wnd_chat = Some(crate::chat::WndChat::new());
        p.keyboard_chat_key("");
        assert!(!p.inline_editing(), "default keyboard window");
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, inline_chat: true, ..crate::settings::client() });
        let key = |p: &mut Play, k| {
            p.edit_key(k, true);
            p.run_edit(&vui(), &NullRaster);
        };
        key(&mut p, 27);
        p.keyboard = false;
        p.keyboard_chat_key("");
        assert!(!p.inline_editing(), "controller-bound chat key");
        key(&mut p, 27);
        p.keyboard = true;
        p.open_chat_line();
        assert!(!p.inline_editing(), "R3 and the pointer keep their popup");
        key(&mut p, 27);
        p.keyboard_chat_key("");
        assert!(p.inline_editing());
        p.edit.paste("/g", 0);
        taken(&mut p);
        key(&mut p, 13);
        assert!(p.inline_editing() && taken(&mut p).is_empty() && p.channel == 0, "no group, keep the draft");
        p.group.in_group = true;
        p.group.members.resize(2, Default::default());
        p.guild.in_guild = true;
        for (command, mode, label) in [("/S", 3, "Shout"), ("/g", 2, "Group"), ("/Gu", 4, "Guild"), ("/sa", 0, "Say")] {
            p.edit.set_text(&crate::ui::wide(command));
            assert_eq!(p.inline_label(), label);
            key(&mut p, 13);
            assert!(p.inline_editing() && p.edit.text.is_empty());
            assert_eq!((p.channel, p.inline_label()), (mode, label));
            assert_eq!(taken(&mut p), [vec![0x0E, 0x00, mode]], "no empty message");
        }
        p.edit.paste("/t Ann hello", 0);
        key(&mut p, 13);
        assert_eq!(p.mode, 0);
        assert_eq!(taken(&mut p).len(), 1);
        p.keyboard_chat_key("/r ");
        key(&mut p, 13);
        assert!(p.inline_editing() && taken(&mut p).is_empty(), "no previous tell");
        p.reply_name = "Ann".into();
        key(&mut p, 13);
        assert_eq!(String::from_utf16_lossy(&p.edit.text), "/t Ann ");
        assert!(p.link_item(0, 0));
        key(&mut p, 13);
        assert_eq!(wire(&taken(&mut p)[0]), (0, "/t Ann Rusty Sword".into(), vec![(7, 11, 0, 3)]));
        p.keyboard_chat_key("");
        p.edit.paste("discard me", 0);
        key(&mut p, 27);
        assert!(p.mode == 0 && taken(&mut p).is_empty(), "Escape cancels without sending");
    }

    /// The line given up with a link in it is kept and comes back at the next
    /// plain open; emptied and given up, it is gone. The control: a line with no
    /// link is not kept.
    #[test]
    fn a_line_with_a_link_is_kept_until_sent_or_emptied() {
        let mut p = play(true);
        p.link_item(0, 0);
        p.keep_link_draft();
        p.mode = 0;
        p.chat_key("", true);
        assert_eq!(String::from_utf16_lossy(&p.edit.text), "Rusty Sword");
        assert_eq!(p.edit.links.len(), 1, "the link with it");
        p.edit.clear();
        p.keep_link_draft();
        assert!(p.link_draft.is_none(), "emptied: gone");
        p.chat_key("", true);
        p.edit.paste("hello", 0);
        p.keep_link_draft();
        assert!(p.link_draft.is_none(), "the control: no link, not kept");
    }

    /// A line the server sent with links: the next chat line read takes them,
    /// and only that one. The control: a link's event followed by another
    /// event leaves the line after that plain.
    #[test]
    fn a_lines_links_go_to_that_line_alone() {
        let mut p = play(true);
        let l = net::itemlink::ChatLink { start: 5, len: 5, id: 77 };
        p.event_no = 10;
        p.next_links = Some((10, vec![l]));
        p.event_no = 11;
        p.add_chat("Ann: Sword".into(), [1.0; 4]);
        assert_eq!(p.chat_pending.last().unwrap().3, vec![l]);
        p.add_chat("Ann: again".into(), [1.0; 4]);
        assert!(p.chat_pending.last().unwrap().3.is_empty(), "taken once");
        p.next_links = Some((11, vec![l]));
        p.event_no = 13;
        p.add_chat("Ann: late".into(), [1.0; 4]);
        assert!(p.chat_pending.last().unwrap().3.is_empty(), "the control: not the event right after");
    }

    /// A link opened asks the server once for its item; the record comes into
    /// its window; with Item Links off nothing opens. The control: one known
    /// already is not asked for again.
    #[test]
    fn a_link_opened_asks_for_its_item() {
        let mut p = play(true);
        taken(&mut p);
        p.open_link(42, "Rusty Sword");
        assert_eq!(taken(&mut p), vec![vec![0x52, 0x7E, 42, 0, 0, 0]]);
        let mut it = net::dump::NetItem::default();
        it.item.name = "Rusty Sword".into();
        p.links.record(42, Some(net::itemlink::Record::Item(Box::new(it))));
        p.close_link_window();
        p.open_link(42, "Rusty Sword");
        assert!(taken(&mut p).is_empty(), "the control: known, not asked again");
        assert!(p.links.is_open());
        crate::settings::set_client(crate::settings::ClientOptions { item_links: false, ..crate::settings::client() });
        p.agree_item_links();
        assert!(!p.links.is_open(), "off: the windows closed");
        p.open_link(43, "Helm");
        assert!(!p.links.is_open(), "off: nothing opens");
        assert_eq!(taken(&mut p), vec![vec![0x4F, 0x7E, 0]], "the server told");
        crate::settings::set_client(crate::settings::ClientOptions { item_links: true, ..crate::settings::client() });
    }

    /// A click on a link in the chat box (the window's press and release on
    /// it) opens it: its window, the server asked for its item, and the click
    /// is the box's (Done). The control: a click beside it on the line is the
    /// line's, as ever.
    #[test]
    fn a_click_on_a_link_opens_it() {
        let mut p = play(true);
        let mut c = crate::chat::WndChat::new();
        c.text.add_text_linked(&crate::ui::wide("Ann: see Sword ok"), [1.0; 4], 0, |s| s.len() as i32 * 8, &[net::itemlink::ChatLink { start: 9, len: 5, id: 31 }]);
        let v = crate::pointer::testing::vui();
        for _ in 0..30 {
            c.draw(&v, &mut crate::pointer::testing::NullRaster, 0, 0.1);
        }
        // the link's place, found as a pointer would find it
        let mut on = None;
        'scan: for y in (300..448).step_by(2) {
            for x in (0..640).step_by(2) {
                if c.link_at([x as f32, y as f32]).is_some() {
                    on = Some([x as f32 + 2.0, y as f32 + 2.0]);
                    break 'scan;
                }
            }
        }
        let on = on.expect("the link drawn");
        p.wnd_chat = Some(c);
        taken(&mut p);
        assert!(p.wnd_chat.as_mut().unwrap().press(on, (1.0, 1.0)));
        assert_eq!(p.chat_release(), crate::chat::Let::Done, "the box's");
        assert_eq!(p.links.windows.iter().map(|w| w.id).collect::<Vec<_>>(), [31]);
        assert_eq!(taken(&mut p), vec![vec![0x52, 0x7E, 31, 0, 0, 0]]);
        assert!(p.wnd_chat.as_mut().unwrap().press([on[0] - 60.0, on[1]], (2.0, 2.0)));
        assert_eq!(p.chat_release(), crate::chat::Let::Click(2.0, 2.0), "the control: the line's");
    }

    /// A chat box drawn with a line holding link 31, `after` more lines under it.
    fn linked_chat(after: usize) -> crate::chat::WndChat {
        let mut c = crate::chat::WndChat::new();
        c.text.add_text_linked(&crate::ui::wide("Choice 1: Sword"), [1.0; 4], 0, |s| s.len() as i32 * 8, &[net::itemlink::ChatLink { start: 10, len: 5, id: 31 }]);
        for _ in 0..after {
            c.text.add_text(&crate::ui::wide("more"), [1.0; 4], 0, |s| s.len() as i32 * 8);
        }
        let v = crate::pointer::testing::vui();
        for _ in 0..30 {
            c.draw(&v, &mut crate::pointer::testing::NullRaster, 0, 0.1);
        }
        c
    }

    /// While a creature asks (Live petition 7677: a quest's choice names its
    /// rewards as links in the chat, then asks) a click on a link in the chat
    /// box opens it and the question stays; △ closes the item's window first,
    /// the question after it. The controls: a click beside the link opens
    /// nothing, and one where the question's own window is over the chat box
    /// is the question's.
    #[test]
    fn a_link_opens_while_a_creature_asks() {
        use crate::mouse::Click;
        let size = (1280, 896);
        let ids = |p: &Play| p.links.windows.iter().map(|w| w.id).collect::<Vec<_>>();
        for mode in [7, 9] {
            let mut p = play(true);
            p.wnd_chat = Some(linked_chat(0));
            p.mode = mode;
            taken(&mut p);
            let (x, y) = p.link_on_screen(size, 0).expect("the link drawn");
            assert!(!p.link_tap((x - 90.0, y), size, false) && ids(&p).is_empty(), "the control: beside it");
            assert!(p.point(Click::Target(x, y), size, false));
            assert_eq!((ids(&p), p.mode), (vec![31], mode), "open, and the creature still waits");
            assert_eq!(taken(&mut p), vec![vec![0x52, 0x7E, 31, 0, 0, 0]], "its item asked for");
            assert!(p.other_window_key(132, true));
            assert_eq!((ids(&p), p.mode), (vec![], mode), "△: the item's window alone");
        }
        // the question's window over the chat box: its own click
        let mut p = play(true);
        p.wnd_chat = Some(linked_chat(4));
        p.mode = 7;
        let (x, y) = p.link_on_screen(size, 0).expect("the link drawn");
        let v = crate::pointer::testing::vui();
        let long = crate::ui::wide(&"a line\n".repeat(60));
        p.response.set_dialog(&v, crate::dialog::DialogBox { id: 1, text: long, options: vec![crate::ui::wide("Yes")] });
        p.response.draw(&v, &mut crate::pointer::testing::NullRaster);
        let f = render::ui::frame_from_window(size, [x as f32, y as f32]);
        assert!(p.response.covers(f), "{f:?}");
        assert!(!p.link_tap((x, y), size, false) && ids(&p).is_empty());
    }

    /// In play a finger's tap on a link opens it (it opened the chat line). The
    /// controls: with Item Links off it does not, and the mouse's click there is
    /// the chat box's own (`chat_press`), not this one.
    #[test]
    fn a_finger_opens_a_link_in_play() {
        let size = (1280, 896);
        let mut p = play(true);
        p.wnd_chat = Some(linked_chat(0));
        let at = p.link_on_screen(size, 0).expect("the link drawn");
        assert!(!p.link_tap(at, size, false), "the control: the mouse's is the box's");
        crate::settings::set_client(crate::settings::ClientOptions { item_links: false, ..crate::settings::client() });
        assert!(!p.link_tap(at, size, true), "the control: Item Links off");
        crate::settings::set_client(crate::settings::ClientOptions { item_links: true, ..crate::settings::client() });
        assert!(p.point(crate::mouse::Click::Target(at.0, at.1), size, true));
        assert_eq!(p.links.windows.iter().map(|w| w.id).collect::<Vec<_>>(), [31]);
        assert_eq!(p.mode, 0, "and no chat line");
    }

    /// Live petition 7930: a linked item's text longer than its window says
    /// "□ Page 1/2", and □ turned the page only while R2 was held. In play,
    /// aiming and beside a creature's words □ turns it now (and talks to
    /// nobody), whichever window goes on; △ closes the window and □ is play's
    /// again. The controls: a window whose text fits leaves □ to play, and
    /// with R2 held it turns the page as before.
    #[test]
    fn square_turns_a_links_page() {
        for mode in [0, 38, 7, 9, 33] {
            let mut p = play(true);
            p.loading.wait = None;
            p.open_link(9, "Robe");
            p.mode = mode;
            if mode == 33 {
                p.wnd_chat = Some(crate::chat::WndChat::new());
            }
            // whether □ was a window's (play's own otherwise: `set_key` asks here first)
            let press = |p: &mut Play| {
                let was = p.window_key(133, true);
                p.window_key(133, false);
                was
            };
            let play_s = matches!(mode, 0 | 38);
            assert_eq!(press(&mut p), !play_s, "mode {mode}: the control, a text that fits");
            assert_eq!(p.links.windows[0].page_of().0, 0, "mode {mode}: nothing to turn");
            p.links.windows[0].set_lines(30, 12);
            taken(&mut p);
            assert!(press(&mut p), "mode {mode}: □ is the window's");
            assert_eq!(p.links.windows[0].page_of().0, 12, "mode {mode}: a page on");
            assert!(press(&mut p) && press(&mut p));
            assert_eq!(p.links.windows[0].page_of().0, 0, "mode {mode}: round to the top");
            // a newer window that fits: the older one's page still turns
            p.links.open(10, "Ring");
            p.links.windows[1].set_lines(4, 4);
            assert!(press(&mut p));
            assert_eq!(p.links.windows.iter().map(|w| w.page_of().0).collect::<Vec<_>>(), [12, 0], "mode {mode}");
            assert!(taken(&mut p).is_empty(), "mode {mode}: nobody talked to");
            assert_eq!(p.mode, mode);
            // both closed (△): □ is play's again
            while p.close_link_window() {}
            assert_eq!(press(&mut p), !play_s, "mode {mode}: no window up");
        }
    }

    /// With the history held, ✕ on the walk's lit link opens it; △ closes the
    /// newest window. The control: with no link lit, ✕ is not the walk's.
    #[test]
    fn the_walk_opens_a_link() {
        let mut p = play(true);
        p.wnd_chat = Some(crate::chat::WndChat::new());
        let c = p.wnd_chat.as_mut().unwrap();
        c.text.add_text_linked(&crate::ui::wide("Ann: Sword"), [1.0; 4], 0, |s| s.len() as i32 * 8, &[net::itemlink::ChatLink { start: 5, len: 5, id: 9 }]);
        c.set_scroll(1);
        p.mode = 33;
        assert!(!p.link_key(134), "nothing lit: ✕ is not the walk's");
        assert!(p.link_key(136) && p.link_walking());
        taken(&mut p);
        assert!(p.link_key(134));
        assert_eq!(p.links.windows.iter().map(|w| w.id).collect::<Vec<_>>(), [9]);
        assert_eq!(taken(&mut p), vec![vec![0x52, 0x7E, 9, 0, 0, 0]]);
        assert!(p.link_key(132) && !p.links.is_open(), "△ closes it");
    }
}
