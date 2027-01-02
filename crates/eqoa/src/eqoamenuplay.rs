//! The EQOA button in play (`eqoamenu`): what each entry does, what the button and the
//! panel show, and the mouse on them. A child of `play`, for `Play`'s fields.
//!
//! A window of the start menu's opened from here (or by its own key in the PC interface)
//! closes back to the world, not to the start menu it did not come from (`from_play`).

use super::Play;
use crate::eqoamenu::{self, Bar, ENTRIES, Entry, Hit, MSG_BUTTON, MSG_PANEL, Menu, Sight, Up};
use crate::hudlayout::{Beyond, Piece};
use crate::mouse::Click;
use crate::settings::{ClientOptions, client};
use crate::sound::Cue;
use render::ui::{Anchor, Vertical, frame_from_window};
use vi::ui::Vui;

#[derive(Default)]
pub(super) struct State {
    menu: Menu,
    /// the window up was opened from play: closed, it goes back there
    pub(super) from_play: bool,
    /// the button as the last frame drew it
    button: Option<[f32; 4]>,
    /// how many slots there is room for
    room: usize,
    /// the pad's keys down as the panel's: their release is its too (bits from 128)
    pad_held: u32,
    /// where the pointer was: moved, the mouse has the panel again
    pointer: Option<[f32; 2]>,
}

impl State {
    /// The panel is up (its pictures are wanted).
    pub(super) fn up(&self) -> bool {
        self.menu.open
    }
}

impl Play {
    /// Whether the panel may be on the screen: play alone, in every interface (in the
    /// Controller's only its player's own key or button opens it). The button is the PC's.
    fn eqoa_may(&self) -> bool {
        self.mode == 0 && !self.map.open && !self.search.open && !self.is_dead()
            && !self.loading.up() && !self.cutscene.active() && !crate::hideui::hidden()
    }

    /// The start menu's window of message `msg` straight from play.
    fn open_from_play(&mut self, msg: u32) {
        if self.start.is_none() {
            return;
        }
        self.eqoa.from_play = false;
        self.set_mode_zero();
        self.open_start_menu(false);
        self.menu_asked = Some(msg);
        self.eqoa.from_play = true;
    }

    /// A window opened by its own key (`menu_key`): in the PC interface it closes to play.
    pub(super) fn eqoa_opened_by_key(&mut self) {
        self.eqoa.from_play = crate::settings::pc_mode();
    }

    /// Whether the window closing now goes back to play, asked once.
    pub(super) fn back_to_play(&mut self) -> bool {
        std::mem::take(&mut self.eqoa.from_play)
    }

    /// The button's own keys; true when `msg` was one of them.
    pub(super) fn eqoa_key(&mut self, msg: u32) -> bool {
        match msg {
            // (while the HUD is moved its pieces have the mouse)
            MSG_PANEL if self.eqoa_may() && !self.hud_moving() => self.eqoa_toggle(),
            MSG_BUTTON if crate::settings::pc_mode() && matches!(self.mode, 0 | 38) => {
                let c = client();
                let on = !c.eqoa_button;
                keep(ClientOptions { eqoa_button: on, ..c });
                self.eqoa.menu.close();
                self.cues.push(Cue::Ui(11));
                let line = match eqoa_key_written("eqoa_button") {
                    _ if on => "The EQOA button is back.".to_string(),
                    k if !k.is_empty() => format!("The EQOA button is hidden. {k} shows it again."),
                    _ => "The EQOA button is hidden. Extended > HUD > HUD Layout shows it again.".to_string(),
                };
                self.add_chat(line, [1.0; 4]);
            }
            MSG_PANEL | MSG_BUTTON => {}
            _ => return false,
        }
        true
    }

    fn eqoa_toggle(&mut self) {
        let m = &mut self.eqoa.menu;
        if m.open {
            m.close();
            self.cues.push(Cue::Ui(8));
        } else {
            m.open = true;
            m.note = None;
            m.sel = (!self.keyboard).then_some(Entry::Inventory);
            self.cues.push(Cue::Ui(11));
        }
    }

    /// A pad's key with the panel up: the D-pad goes over the entries, ✕ uses the one lit,
    /// △ closes it. True when it was the panel's; everything else stays the game's.
    pub(super) fn eqoa_pad(&mut self, key: i32, down: bool) -> bool {
        let Some(bit) = u32::try_from(key - 128).ok().and_then(|k| 1u32.checked_shl(k)) else { return false };
        if !down {
            let was = self.eqoa.pad_held & bit != 0;
            self.eqoa.pad_held &= !bit;
            return was;
        }
        if !self.eqoa.menu.open || !self.eqoa_may() {
            return false;
        }
        let way = match key {
            136 => Some([-1.0, 0.0]),
            137 => Some([1.0, 0.0]),
            138 => Some([0.0, -1.0]),
            139 => Some([0.0, 1.0]),
            _ => None,
        };
        match (key, way, self.eqoa.menu.sel) {
            (_, Some(way), _) => {
                let cue = if self.eqoa.menu.step(way) { 11 } else { 9 };
                self.cues.push(Cue::Ui(cue));
            }
            (134, _, Some(e)) => self.eqoa_up(Up::Use(e)),
            (132, ..) => {
                self.eqoa_escape();
            }
            _ => return false,
        }
        self.eqoa.pad_held |= bit;
        true
    }

    /// Escape: what is carried goes back, else the panel closes. True when there was either.
    pub fn eqoa_escape(&mut self) -> bool {
        let m = &mut self.eqoa.menu;
        if m.carried().is_some() {
            m.let_go();
            return true;
        }
        if !m.open {
            return false;
        }
        m.close();
        self.cues.push(Cue::Ui(8));
        true
    }

    /// The mouse left the window, or it lost the keys: nothing is held.
    pub fn eqoa_let_go(&mut self) {
        self.eqoa.menu.let_go();
    }

    /// What of it frame point `f` is on.
    fn eqoa_at(&self, f: [f32; 2]) -> Option<Hit> {
        if !self.eqoa_may() || self.hud_moving() {
            return None;
        }
        self.eqoa.menu.at(f).or_else(|| match self.hud.as_ref()?.2.pick(f) {
            Some(crate::hud::Pick::Eqoa(h)) => Some(h),
            _ => None,
        })
    }

    /// A mouse button down or up at window pixels `at`; true when it was the button's or
    /// the panel's, and so none of the world's or the HUD's.
    pub fn eqoa_mouse(&mut self, right: bool, down: bool, at: [f32; 2], size: (u32, u32)) -> bool {
        let f = frame_from_window(size, at);
        let hit = self.eqoa_at(f);
        let slots = client().eqoa_slots;
        let now = self.session.now() as i64;
        if !down {
            if right || !self.eqoa.menu.pressed() {
                return false;
            }
            self.eqoa.menu.hold(f, now, &slots);
            let up = self.eqoa.menu.release(hit, &slots);
            self.eqoa_up(up);
            return true;
        }
        let Some(hit) = hit else { return false };
        if right {
            self.eqoa.menu.let_go();
            self.eqoa_right(hit);
        } else {
            self.eqoa.menu.press(hit, f, now);
        }
        true
    }

    /// A tap, or a click that came whole (a finger's, a script's).
    pub(super) fn eqoa_point(&mut self, c: Click, f: [f32; 2]) -> bool {
        let Some(hit) = self.eqoa_at(f) else { return false };
        match (c, hit) {
            (Click::Right(..), _) => self.eqoa_right(hit),
            (_, Hit::Button) => self.eqoa_up(Up::Toggle),
            (_, Hit::Entry(e)) => self.eqoa_up(Up::Use(e)),
            (_, Hit::Slot(i)) => self.eqoa_up(client().eqoa_slots.get(i.into()).map_or(Up::Nothing, Up::Use)),
            _ => {}
        }
        true
    }

    fn eqoa_up(&mut self, up: Up) {
        let mut c = client();
        match up {
            Up::Nothing => return,
            Up::Toggle => return self.eqoa_toggle(),
            Up::Use(e) => {
                self.cues.push(Cue::Ui(11));
                return self.eqoa_use(e);
            }
            Up::Put(i, e) => c.eqoa_slots.put(i.into(), e),
            Up::Add(e) => {
                c.eqoa_slots.add(e);
            }
        }
        keep(c);
        self.cues.push(Cue::Ui(13));
    }

    /// A right click: an entry of the panel gets a slot, one in a slot leaves it.
    fn eqoa_right(&mut self, hit: Hit) {
        let mut c = client();
        if !c.eqoa_button {
            self.eqoa.menu.note = Some("The slots are hidden with the button.".into());
            self.cues.push(Cue::Ui(9));
            return;
        }
        let e = match hit {
            Hit::Entry(e) => e,
            Hit::Slot(i) => match c.eqoa_slots.get(i.into()) {
                Some(e) => e,
                None => return,
            },
            _ => return,
        };
        if !c.eqoa_slots.remove(e) && (c.eqoa_slots.len() >= self.eqoa.room || !c.eqoa_slots.add(e)) {
            self.eqoa.menu.note = Some("No free slot. Drag it onto one to swap them.".into());
            self.cues.push(Cue::Ui(9));
            return;
        }
        keep(c);
        self.cues.push(Cue::Ui(13));
    }

    /// What `e` does. An on/off row leaves the panel up.
    pub(super) fn eqoa_use(&mut self, e: Entry) {
        // a slot kept from a server that has it, on one that doesn't
        if self.eqoa_offered() & 1 << e.index() == 0 {
            self.cues.push(Cue::Ui(9));
            return self.add_chat(format!("{} is not available here.", e.row().name), [1.0; 4]);
        }
        match e {
            Entry::Minimap => {
                crate::map::mini::toggle();
                return;
            }
            Entry::QuestHelper => return self.toggle_quest_helper(),
            Entry::StatWindow => return self.toggle_stat_window(),
            Entry::DpsMeter => {
                let c = client();
                keep(ClientOptions { dps_meter: !c.dps_meter, ..c });
                return;
            }
            _ => {}
        }
        self.eqoa.menu.close();
        let msg = match e {
            Entry::Map => return self.map.show(),
            Entry::QuickChat => return self.open_quick_chat(),
            Entry::MoveHud => {
                let line = crate::hudlayout::command("");
                return self.add_chat(line, [1.0; 4]);
            }
            Entry::HideUi => {
                crate::hideui::toggle();
                return;
            }
            Entry::StartMenu => return self.open_start_menu(true),
            Entry::Options => {
                self.open_options();
                self.eqoa.from_play = true;
                return;
            }
            Entry::Controls => {
                self.open_controls();
                self.eqoa.from_play = true;
                return;
            }
            Entry::Macros => {
                self.open_macros();
                self.eqoa.from_play = true;
                return;
            }
            Entry::Support if self.session.bug_reports => {
                self.open_bug_report();
                self.eqoa.from_play = true;
                return;
            }
            Entry::Support => 0x0B0B_1000,
            Entry::Inventory => 0x0200_0000,
            Entry::Abilities => 0x0801_0000,
            Entry::Character => 0x0302_0000,
            Entry::Quests => 0x0B0A_0000,
            Entry::Groups => crate::groupfinder::MSG_GROUP_FINDER,
            Entry::ClassMastery => 0x0208_0000,
            Entry::Factions => 0xAA00_0001,
            Entry::Record => crate::record::MSG_RECORD,
            Entry::Bestiary => crate::bestiary::MSG_BESTIARY,
            Entry::Mercenaries => crate::mercenarymenu::MESSAGE,
            Entry::Mail => 0x0B0B_0002,
            Entry::Friends => 0x0B05_0000,
            Entry::Guild => 0x0B05_1001,
            Entry::FindGuild => crate::guildfinder::MSG_GUILD_LIST,
            Entry::Quit => 0x0A01_0000,
            Entry::Minimap | Entry::QuestHelper | Entry::StatWindow | Entry::DpsMeter => return,
        };
        self.open_from_play(msg);
    }

    /// How much news each entry has: mail, training points a stat can still take, and
    /// players asking to join.
    fn eqoa_news(&self) -> [u16; ENTRIES.len()] {
        let mut n = [0; ENTRIES.len()];
        let mail = self.mail.status;
        n[Entry::Mail.index()] = mail.unread.saturating_add(mail.waiting);
        n[Entry::Character.index()] = self.points_to_spend().min(99) as u16;
        n[Entry::Groups.index()] = self.group_finder.data.standing.asking.len() as u16;
        n
    }

    /// The entries this server and these settings have (bits).
    fn eqoa_offered(&self) -> u32 {
        use crate::settings as set;
        let s = &self.session;
        let bit = |e: Entry, on: bool| u32::from(on) << e.index();
        let hidden = bit(Entry::Map, !set::map()) | bit(Entry::Minimap, !set::map()) | bit(Entry::Groups, !s.group_finder) | bit(Entry::Record, !s.combat_record)
            | bit(Entry::Bestiary, !s.bestiary) | bit(Entry::Mercenaries, !s.merc_menu) | bit(Entry::FindGuild, !s.guild_list) | bit(Entry::DpsMeter, !s.dps_meter_offer);
        ((1 << ENTRIES.len()) - 1) & !hidden
    }

    fn eqoa_sight(&self) -> Sight {
        use crate::settings as set;
        let s = &self.session;
        let bit = |e: Entry, on: bool| u32::from(on) << e.index();
        // a controller's player in its own interface reads no keyboard's keys
        let (pc, pad) = (set::pc_mode(), self.eqoa.menu.sel.is_some());
        let keys = ENTRIES.iter().map(|r| if !pc && !self.keyboard { String::new() } else if r.entry == Entry::Support && s.bug_reports { "F3".to_string() } else { eqoa_key_shown(r.bind) }).collect();
        Sight {
            offered: self.eqoa_offered(),
            switches: bit(Entry::Minimap, true) | bit(Entry::QuestHelper, true) | bit(Entry::StatWindow, true) | bit(Entry::DpsMeter, true),
            on: bit(Entry::Minimap, set::minimap()) | bit(Entry::QuestHelper, set::quest_helper()) | bit(Entry::StatWindow, set::stat_window()) | bit(Entry::DpsMeter, client().dps_meter),
            news: self.eqoa_news(),
            keys,
            button_key: if pc { eqoa_key_written("eqoa_button") } else { String::new() },
            button: client().eqoa_button,
            pad: if pad { eqoa_pad_words() } else { String::new() },
        }
    }

    /// The pointer in frame pixels.
    fn eqoa_pointer(&self, size: (u32, u32)) -> Option<[f32; 2]> {
        self.pointer.map(|(x, y)| frame_from_window(size, [x as f32, y as f32]))
    }

    /// What the HUD draws of it this frame; none in the Controller and original screens,
    /// and with EQOA Button off.
    pub(super) fn eqoa_bar(&mut self, size: (u32, u32)) -> Option<Bar> {
        let c = client();
        if !self.eqoa_may() || self.hud_moving() {
            self.eqoa.menu.close();
        }
        // nothing came of it, or its window is closed
        if self.mode == 0 && self.menu_asked.is_none() {
            self.eqoa.from_play = false;
        }
        let at = self.eqoa_pointer(size);
        if let Some(at) = at {
            self.eqoa.menu.hold(at, self.session.now() as i64, &c.eqoa_slots);
        }
        if !c.pc_mode || !c.eqoa_button {
            self.eqoa.button = None;
            self.eqoa.room = 0;
            return None;
        }
        self.eqoa.button = self.hud.as_ref().and_then(|h| h.2.eqoa_button());
        let bars = crate::hudlayout::drawn(Piece::SpellBars);
        self.eqoa.room = self.eqoa.button.map_or(0, |b| eqoamenu::room(b, bars, Beyond::of(size).screen()[0]));
        let news = self.eqoa_news();
        let marked = c.eqoa_slots.iter().enumerate().filter(|(_, e)| news[e.index()] > 0).fold(0, |m, (i, _)| m | 1 << i);
        Some(Bar {
            slots: c.eqoa_slots,
            news: news.iter().filter(|&&n| n > 0).count(),
            marked,
            open: self.eqoa.menu.open,
            over: at.and_then(|f| self.eqoa_at(f)),
            carrying: self.eqoa.menu.carried().is_some(),
            free: c.eqoa_slots.len() < self.eqoa.room,
        })
    }

    /// The panel, and what is carried, over the HUD.
    pub(super) fn run_eqoa(&mut self, vui: &Vui, r: &mut crate::ui::UiRaster<'_>, size: (u32, u32)) {
        if !self.eqoa.menu.open && self.eqoa.menu.carried().is_none() {
            return;
        }
        let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
        (r.ui.anchor, r.ui.vertical) = (Anchor::Middle, Vertical::Middle);
        let at = self.eqoa_pointer(size);
        if std::mem::replace(&mut self.eqoa.pointer, at) != at && at.is_some() {
            self.eqoa.menu.sel = None;
        }
        // (`hud` is out while it is drawn: the panel's own places alone)
        let over = at.and_then(|f| self.eqoa.menu.at(f));
        let sight = self.eqoa_sight();
        let from = r.ui.quads.len();
        self.eqoa.menu.draw(vui, r, &sight, self.eqoa.button, Beyond::of(size).screen(), over);
        if let Some(at) = at {
            self.eqoa.menu.draw_carried(vui, r, at);
        }
        // at the screen's side or foot, past the 4:3 frame the boxes are cut to
        for q in &mut r.ui.quads[from..] {
            q.clip = Some(render::ui::WHOLE);
        }
        (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
    }
}

/// The key of Controls row `id` written out, as Alt+B; nothing for none.
fn eqoa_key_written(id: &str) -> String {
    let pc = crate::binds::pc_shortcuts();
    crate::binds::row_named(id)
        .and_then(|i| crate::settings::with_binds(|b| b.profile_key(i, pc).filter(|k| !k.is_empty()).map(crate::binds::display)))
        .unwrap_or_default()
}

/// What the pad's buttons do in the panel, by the player's own.
fn eqoa_pad_words() -> String {
    use crate::binds::{bit_index, glyph};
    let of = |b: &crate::binds::Binds, field| glyph(b.button(bit_index(field).unwrap_or(0)));
    crate::settings::with_binds(|b| lang::fill("{} Select  {} Close", &[&of(b, crate::input::bit::CROSS), &of(b, crate::input::bit::TRIANGLE)]))
}

/// The same, short, as the panel's entries have it.
fn eqoa_key_shown(id: &str) -> String {
    let pc = crate::binds::pc_shortcuts();
    crate::binds::row_named(id)
        .and_then(|i| crate::settings::with_binds(|b| b.profile_key(i, pc).filter(|k| !k.is_empty()).map(|k| crate::binds::display_short(k, "+"))))
        .unwrap_or_default()
}

/// The choices of `c` kept at once.
fn keep(c: ClientOptions) {
    if let Err(e) = crate::settings::keep_eqoa(c) {
        crate::say(&format!("the EQOA button's choices not kept: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::liveplay::tests::play;
    use super::*;
    use crate::pointer::testing::{NullRaster, vui};
    use crate::settings::testing;

    const SIZE: (u32, u32) = (640, 448);

    fn pc_play() -> Play {
        testing::reset(false);
        crate::settings::set_client(ClientOptions { pc_mode: true, ..client() });
        let mut p = play();
        p.loading = Default::default();
        p
    }

    fn drawn(p: &mut Play) {
        let sight = p.eqoa_sight();
        p.eqoa.menu.draw(&vui(), &mut NullRaster, &sight, Some([551.0, 418.0, 631.0, 440.0]), [0.0, 0.0, 640.0, 448.0], None);
    }

    /// The panel's key opens and closes it, Escape closes it, the button's key puts the
    /// button away and back and keeps it. The control: none of it in the Controller's screen.
    #[test]
    fn its_keys_open_it_and_put_the_button_away() {
        let mut p = pc_play();
        assert!(p.eqoa_bar(SIZE).is_some_and(|b| !b.open));
        assert_eq!((p.eqoa_sight().button_key.as_str(), p.eqoa_sight().button), ("Alt+B", true));
        p.menu_key(MSG_PANEL);
        assert!(p.eqoa_bar(SIZE).unwrap().open && p.eqoa_escape() && !p.eqoa_escape());
        p.menu_key(MSG_BUTTON);
        assert!(!client().eqoa_button && p.eqoa_bar(SIZE).is_none());
        p.menu_key(MSG_PANEL);
        assert!(p.eqoa.menu.open, "the panel without its button");
        p.menu_key(MSG_BUTTON);
        assert!(client().eqoa_button && !p.eqoa.menu.open);
        crate::settings::set_client(ClientOptions { pc_mode: false, ..client() });
        p.menu_key(MSG_BUTTON);
        assert!(!p.eqoa.menu.open && client().eqoa_button && p.eqoa_bar(SIZE).is_none(), "the Controller has no button");
        testing::reset(false);
    }

    /// A press and a release on an entry use it; an on/off one leaves the panel up; a press
    /// off the panel is the world's.
    #[test]
    fn a_click_on_the_panel_is_its_own() {
        let mut p = pc_play();
        p.menu_key(MSG_PANEL);
        drawn(&mut p);
        let px = |f: [f32; 2]| render::ui::window_from_frame(SIZE, f);
        assert!(!p.eqoa_mouse(false, true, px([20.0, 20.0]), SIZE) && !p.eqoa_mouse(false, false, px([20.0, 20.0]), SIZE));
        let helper = p.eqoa.menu.middle(Entry::QuestHelper).unwrap();
        let was = crate::settings::quest_helper();
        assert!(p.eqoa_mouse(false, true, px(helper), SIZE) && p.eqoa_mouse(false, false, px(helper), SIZE));
        assert!(crate::settings::quest_helper() != was && p.eqoa.menu.open);
        let map = p.eqoa.menu.middle(Entry::Map).unwrap();
        assert!(p.eqoa_mouse(false, true, px(map), SIZE) && p.eqoa_mouse(false, false, px(map), SIZE));
        assert!(p.map.open && !p.eqoa.menu.open, "the map up, the panel gone");
        testing::reset(false);
    }

    /// Held and dropped on a slot, an entry takes it, and it is kept; on the world, nothing.
    #[test]
    fn a_drop_on_a_slot_is_kept() {
        let mut p = pc_play();
        p.eqoa.menu.press(Hit::Entry(Entry::Options), [300.0, 300.0], 0);
        p.eqoa.menu.hold([330.0, 300.0], 1, &client().eqoa_slots);
        let up = p.eqoa.menu.release(Some(Hit::Slot(1)), &client().eqoa_slots);
        p.eqoa_up(up);
        assert_eq!(client().eqoa_slots.to_text(), "inventory,options,map");
        assert_eq!(ClientOptions::from_text(&client().to_text()).eqoa_slots, client().eqoa_slots, "kept in the file");
        p.eqoa_right(Hit::Slot(1));
        assert_eq!(client().eqoa_slots.to_text(), "inventory,map", "a right click takes it out");
        p.eqoa.room = 2;
        p.eqoa_right(Hit::Entry(Entry::Mail));
        assert_eq!((client().eqoa_slots.len(), p.eqoa.menu.note.is_some()), (2, true), "no room: it says so");
        p.eqoa.room = 4;
        p.eqoa_right(Hit::Entry(Entry::Mail));
        assert_eq!(client().eqoa_slots.to_text(), "mail,inventory,map");
        testing::reset(false);
    }

    /// A window play opened closes to play, once; Start's own menu is still the menu.
    #[test]
    fn a_window_from_here_closes_to_play() {
        let mut p = pc_play();
        p.eqoa.from_play = true;
        p.mode = 22;
        p.open_start_menu(false);
        assert_eq!((p.mode, p.eqoa.from_play), (0, false));
        p.eqoa.from_play = true;
        p.eqoa_bar(SIZE);
        assert!(!p.eqoa.from_play, "its window gone another way: the next Start is the menu's");
    }

    /// A box typed in keeps I, J, K, L and B: a weapon set's name, the dye picker's colour.
    /// The control: the same keys with nothing typed in are the windows'.
    #[test]
    fn letters_typed_in_a_window_are_letters() {
        use crate::binds::{KeyEdge, Sent};
        let mut p = pc_play();
        let sent = |p: &mut Play, k: &str| {
            let typing = p.keyboard_typing() || p.dyepick_types(k);
            let mut edge = KeyEdge::default();
            edge.pc_menus = true;
            crate::settings::with_hand_binds(|b| edge.key(k, true, false, typing, b))
        };
        p.mode = 13;
        for k in ["i", "j", "k", "l", "b"] {
            assert!(matches!(sent(&mut p, k), Some(Sent::Open(_))), "{k}");
        }
        p.items.put_editor_up();
        for k in ["i", "j", "k", "l", "b"] {
            assert_eq!(sent(&mut p, k), Some(Sent::Key(k.into())), "{k} in the set's name");
        }
        p.mode = super::super::dyeplay::MODE;
        assert!(p.dyepick_owns());
        assert_eq!(sent(&mut p, "b"), Some(Sent::Key("b".into())), "a colour's digit");
        assert!(matches!(sent(&mut p, "i"), Some(Sent::Open(_))), "no digit");
        testing::reset(false);
    }

    /// In the Controller's interface nothing is shown and no button opens it, until the player
    /// gives it one; then the D-pad goes over every entry, ✕ uses it and △ closes it. With
    /// the panel down, or opened by the mouse, those buttons are the game's.
    #[test]
    fn a_controller_has_it_only_when_asked_and_can_work_it() {
        let mut p = pc_play();
        crate::settings::set_client(ClientOptions { pc_mode: false, ..client() });
        assert!(p.eqoa_bar(SIZE).is_none() && !p.eqoa.up());
        for key in 128..148 {
            assert!(!p.eqoa_pad(key, true) && !p.eqoa_pad(key, false), "{key} is the game's");
        }
        p.keyboard = false;
        p.menu_key(MSG_PANEL);
        drawn(&mut p);
        assert!(p.eqoa_bar(SIZE).is_none() && p.eqoa.up() && p.eqoa.menu.sel == Some(Entry::Inventory));
        assert!(p.eqoa_sight().keys.iter().all(|k| k.is_empty()) && !p.eqoa_sight().pad.is_empty());
        // every entry there is can be reached
        let offered = p.eqoa_offered();
        let mut reached = vec![Entry::Inventory];
        let mut i = 0;
        while i < reached.len() {
            for way in [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]] {
                p.eqoa.menu.sel = Some(reached[i]);
                p.eqoa.menu.step(way);
                let e = p.eqoa.menu.sel.unwrap();
                if !reached.contains(&e) { reached.push(e); }
            }
            i += 1;
        }
        assert_eq!(reached.len() as u32, offered.count_ones(), "{reached:?}");
        // an attack's or a shoulder's button is the game's with the panel up
        assert!(!p.eqoa_pad(140, true) && !p.eqoa_pad(133, true));
        p.eqoa.menu.sel = Some(Entry::Map);
        assert!(p.eqoa_pad(134, true) && p.map.open && !p.eqoa.up());
        assert!(p.eqoa_pad(134, false) && !p.eqoa_pad(134, false), "its release is the panel's, once");
        p.map.open = false;
        p.menu_key(MSG_PANEL);
        assert!(p.eqoa_pad(132, true) && !p.eqoa.up() && p.eqoa_pad(132, false));
        p.keyboard = true;
        p.menu_key(MSG_PANEL);
        assert!(!p.eqoa_pad(134, true), "opened by the mouse, the attack is still the attack");
        testing::reset(false);
    }

    /// A slot the server has nothing for says so and opens nothing. The control: one it has.
    #[test]
    fn a_slot_not_offered_opens_nothing() {
        let mut p = pc_play();
        p.session.group_finder = false;
        p.auto_attack = true;
        p.eqoa_use(Entry::Groups);
        assert_eq!((p.mode, p.menu_asked, p.start_open, p.auto_attack, p.eqoa.from_play), (0, None, None, true, false));
        let was = client().dps_meter;
        p.session.dps_meter_offer = false;
        p.eqoa_use(Entry::DpsMeter);
        assert_eq!(client().dps_meter, was);
        p.session.dps_meter_offer = true;
        p.eqoa_use(Entry::DpsMeter);
        assert_ne!(client().dps_meter, was);
        testing::reset(false);
    }

    /// With the button hidden a right click leaves the slots as they are, and the panel
    /// stays shut in the manual camera.
    #[test]
    fn nothing_is_changed_out_of_sight() {
        let mut p = pc_play();
        p.menu_key(MSG_BUTTON);
        let was = client().eqoa_slots;
        p.eqoa_right(Hit::Entry(Entry::Inventory));
        assert!(client().eqoa_slots == was && p.eqoa.menu.note.is_some());
        p.menu_key(MSG_BUTTON);
        p.eqoa_right(Hit::Entry(Entry::Inventory));
        assert!(client().eqoa_slots != was);
        p.mode = 38;
        p.menu_key(MSG_PANEL);
        assert!(!p.eqoa.menu.open);
        testing::reset(false);
    }

    /// Training points are news only while a stat takes them.
    #[test]
    fn news_is_what_there_is_to_do() {
        let mut p = pc_play();
        assert_eq!(p.eqoa_bar(SIZE).unwrap().news, 0);
        (p.dump.player.p40, p.dump.player.p44) = (5, 100);
        assert_eq!(p.eqoa_news()[Entry::Character.index()], 5);
        p.stats.base[..7].fill(5000);
        assert_eq!(p.eqoa_news()[Entry::Character.index()], 0, "every stat full");
        p.mail.status = crate::mailicon::Status { unread: 2, waiting: 1 };
        let b = p.eqoa_bar(SIZE).unwrap();
        assert_eq!((b.news, p.eqoa_news()[Entry::Mail.index()], b.marked), (1, 3, 0), "no slot has mail");
    }
}
