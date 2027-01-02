//! The start menu's item menu (CLIENT `viwnditemmenu.cpp`, `VIWndItemMenu`)
//! with the windows it opens (`viwndinspect.cpp`, `viwndquantity.cpp`, a
//! `VIWndMBox`), and the four inventory menus `VIWndGame::UpdateQuickBars`
//! rebuilds every frame (`BuildMenu0310`, `BuildMenu0300`, `BuildInvMenu`,
//! `BuildEquipMenu`): the tabs Usable, Equipment, Charged and Misc (words
//! 437, 438, 1473, 439), each item's sub-menu (use or equip, inspect, quick
//! slot, move, destroy), the description of the selected item beside the
//! list, and the quick-slot mode. With SOE's final live client's layout
//! (`gear`: a server that keeps weapon sets) the quick slots are its own
//! (potions on 0-1, gems on 2-3) and Prepare on a weapon makes a weapon set:
//! its weapon-set mode, the sets' column and their name editor
//! (`VIWndEdit`), read off that build
//! (the maintainer's notes).
//!
//! What it asks of the client comes back as `ItemOut`, which `play` sends.
//! A pointer (`pointer`) takes the tabs, the rows and their popups, the
//! quick-slot column and the windows it opens.

#![allow(clippy::too_many_arguments)]

use crate::client_image::{Menu, MenuEntry, Menus};
use crate::dialog::{BoxAnswer, Key as BoxKey, MBox};
use crate::editbox::{EditBox, EditUp};
use crate::infotext::{self, Info};
use crate::inventory;
use crate::pointer::{Hits, key};
use crate::quantity::{Quantity, QuantityUp};
use crate::startmenu::KeyFlash;
use crate::ui::Layout;
use crate::wndlist::{ListUp, WndMenu};
use net::dump::ItemList;
use render::ui::Anchor;
use vi::ui::{Raster, Vui, Window, wide};

/// `sSlotIcons`: the icon on each quick slot; the live client's (0x013FCED0)
/// a gem's on 3 too.
const SLOT_ICONS: [i32; 4] = [5, 5, 3, 2];
const SLOT_ICONS_LIVE: [i32; 4] = [5, 5, 3, 3];

/// What the item menu asks of the client.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemOut {
    /// `UseItem(i, b)`: 0x003E (62), use or equip
    UseItem(i32, u8),
    /// `UseItemOn(i, n)`: 0x003C, destroy `n`
    UseItemOn(i32, i32),
    /// `SwapItems(i, j)`: 0x003D (61)
    Swap(i32, i32),
    /// `RequestQuickSlot(i, pos)`: 0x000A
    QuickSlot(i32, i32),
    /// The live client's `RequestGearSet(set, name)` (0x012C33E8): 0x0021
    GearSet(i32, String),
    /// The client's own Link Item (`itemlink`): the item linked in the chat line
    Link(i32),
    /// Hide Look (true) or Show Look on a worn item (`hidelook`)
    HideLook(i32, bool),
    /// 260 to the start menu: back to its main menu
    Back,
    /// An entry's message the game's menu has none of (a merc's window's
    /// Give and Take Back, the inventory's Give to the merc: `mercwnd`), with
    /// the item's index
    Custom(u32, i32),
}

/// The four inventory menus, with their sub-menus, as the frame's
/// `UpdateQuickBars` leaves them: (menus, [A usable, B equipment, C
/// charged, D misc]). `counts` are the definitions' slot counts (gItemMenu4,
/// gItemMenu3, gInvMenu, gEquipMenu, out of CLIENT).
#[cfg(test)]
pub fn build(inv: &ItemList, counts: [i32; 4], icon: &dyn Fn(usize) -> i32, can_use: &dyn Fn(usize) -> bool) -> (Menus, [usize; 4]) {
    build_linked(inv, counts, icon, can_use, false)
}

/// The client's own Link Item message (`itemlink`): the item put in the chat
/// line as a link.
pub const MSG_LINK_ITEM: u32 = 0x020F_0000;

/// `build`, each item's sub-menu with Link Item after Inspect where `link`
/// (`itemlink`: a server that offers item links, the Extended row on).
pub fn build_linked(inv: &ItemList, counts: [i32; 4], icon: &dyn Fn(usize) -> i32, can_use: &dyn Fn(usize) -> bool, link: bool) -> (Menus, [usize; 4]) {
    let mut menus = Menus::default();
    let entry = |word: i32, msg: u32, id: i32| MenuEntry { word, msg, id, icon: -1, icon2: -1, number: -1, ..Default::default() };
    let x08 = |k: usize, none_flagged: bool| {
        let it = &inv.items[k];
        if it.item.max_hp > 0 {
            if (it.cur_hp as f32 / it.item.max_hp as f32) < 0.25 { 1 } else { -1 }
        } else if none_flagged {
            1
        } else {
            -1
        }
    };
    let mut out = [0; 4];
    for (tab, count) in counts.iter().enumerate() {
        let keep: fn(&net::dump::NetItem) -> bool = match tab {
            0 => infotext::is_usable,
            1 => infotext::is_wearable,
            2 => infotext::is_charged,
            _ => infotext::is_misc,
        };
        let mut entries = vec![MenuEntry::default(); (*count).max(0) as usize];
        let mut slot = 0;
        for k in 0..inv.items.len() {
            if slot >= entries.len() || !keep(&inv.items[k]) {
                continue;
            }
            let it = &inv.items[k];
            let id = k as i32;
            let mut e = MenuEntry { icon: icon(k), number: it.quantity as i32, x08: -1, word: -1, msg: 0, id, icon2: -1, sub: None };
            let sub = match tab {
                // SetMenu0310Item: use, inspect, (quick slot,) move, destroy;
                // a type-5 item has no quick slot
                0 => {
                    let five = it.item.p4c == 5;
                    let mut v = vec![entry(120, 0x2030000, id), entry(122, 0x2020000, id)];
                    if !five {
                        v.push(entry(433, 0x2070000, id));
                    }
                    v.push(entry(200, 0x2050000, id));
                    v.push(entry(281, 0x2060000, id));
                    v
                }
                // SetMenu0300Item: equip (unequip when worn, badge 138;
                // 140 and "equip" when it cannot be used), inspect, quick
                // slot, move, destroy
                1 => {
                    e.x08 = x08(k, true);
                    let mut first = 121;
                    if it.equip_slot != -1 {
                        e.icon2 = 138;
                        first = 154;
                    }
                    if !can_use(k) {
                        e.icon2 = 140;
                        first = 121;
                    }
                    vec![entry(first, 0x2030000, id), entry(122, 0x2020000, id), entry(433, 0x2070000, id), entry(200, 0x2050000, id), entry(281, 0x2060000, id)]
                }
                // SetInvMenuItem / SetEquipMenuItem: inspect, move, destroy
                _ => {
                    if tab == 2 {
                        e.x08 = x08(k, false);
                    }
                    vec![entry(122, 0x2020000, id), entry(200, 0x2050000, id), entry(281, 0x2060000, id)]
                }
            };
            let mut sub = sub;
            if link && let Some(k) = sub.iter().position(|e| e.msg == 0x2020000) {
                sub.insert(k + 1, entry(crate::wndlist::WORD_LINK_ITEM, MSG_LINK_ITEM, id));
            }
            e.sub = Some(menus.push(Menu { x00: -1, x04: -1, entries: sub }));
            entries[slot] = e;
            slot += 1;
        }
        out[tab] = menus.push(Menu { x00: -1, x04: -1, entries });
    }
    (menus, out)
}

/// `VIWndInspect`: the scrolling description, Triangle to close, X to go a
/// level deeper (the stats) where there is one. Opened on an item outside
/// the pack (a merchant's, an auction's), Compare Gear at Always sets the
/// window left of the middle and the comparison beside it
/// (`set_comparison`, Heirloom ticket 4032), its lines scrolling with the
/// text.
#[derive(Default)]
pub struct Inspect {
    pub depth: i32,
    p28: i32,
    text: Vec<u16>,
    lines: i32,
    rows: i32,
    top: i32,
    shown: i32,
    text_width: i32,
    compare: Option<crate::compare::Inspection>,
    /// where the comparison was drawn last (frame x0 y0 x1 y1)
    compare_at: [i32; 4],
    window: Window,
    pub flash: KeyFlash,
    pub visible: bool,
}

impl Inspect {
    /// `Init(depth, p)` and `SetText`.
    pub fn set(&mut self, depth: i32, p: i32, text: &str) {
        self.depth = depth;
        self.p28 = p;
        self.text = wide(text);
        self.lines = 0;
        self.compare = None;
        self.compare_at = [0; 4];
    }

    /// The comparison beside the text (after `set`, before `focus`).
    pub fn set_comparison(&mut self, compare: Option<crate::compare::Inspection>) {
        self.compare = compare;
        self.compare_at = [0; 4];
    }

    /// Whether a comparison is shown beside the text.
    pub fn comparing(&self) -> bool {
        self.compare.is_some()
    }

    /// `OnMessage` 295: the window sized to the text.
    pub fn focus(&mut self, vui: &Vui, r: &mut dyn Raster) {
        let comparing = self.compare.is_some();
        let x = if comparing { 213 } else { 320 };
        self.text_width = if comparing { 348 } else { 410 };
        self.window.init(vui, r, [x, 170], self.text_width, 14, 1);
        let text = self.text.clone();
        self.lines = self.window.count_lines(vui, r, &text, self.text_width);
        self.rows = (self.lines + 2).min(17);
        self.top = 0;
        self.shown = self.rows - 2;
        let w = self.text_width + if self.shown < self.lines { 60 } else { 40 };
        self.window.init(vui, r, [x, 170], w, self.rows, 1);
        if self.window.is_open() {
            self.window.close(true);
        }
        self.window.open(false);
        self.flash.reset();
    }

    /// The keys of a window with no stats behind it (depth 1): Triangle
    /// closes it (true, sound 8), the arrows scroll while held.
    pub fn key(&mut self, key: i32, down: bool, cues: &mut Vec<i32>) -> bool {
        if !down {
            match key {
                19 | 138 => self.flash.release(138),
                20 | 139 => self.flash.release(139),
                _ => {}
            }
            return false;
        }
        match key {
            27 | 132 => {
                cues.push(8);
                return true;
            }
            19 | 138 => self.flash.press(138),
            20 | 139 => self.flash.press(139),
            _ => {}
        }
        false
    }

    /// Whether frame point `p` is on the window (the spell book's and the
    /// merchant's: a click off it closes it, △).
    pub fn at(&self, p: [f32; 2]) -> bool {
        let (tl, br) = (self.window.top_left(), self.window.bottom_right());
        let on_text = (tl[0] as f32..br[0] as f32).contains(&p[0]) && (tl[1] as f32..br[1] as f32).contains(&p[1]);
        let c = self.compare_at;
        on_text || self.compare.is_some() && (c[0] as f32..c[2] as f32).contains(&p[0]) && (c[1] as f32..c[3] as f32).contains(&p[1])
    }

    /// The text's lines and the rows shown of them, as `focus` sized it.
    #[cfg(test)]
    pub fn lines_shown(&self) -> (i32, i32) {
        (self.lines, self.shown)
    }

    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, cues: &mut Vec<i32>) {
        let white = [1.0; 4];
        self.window.draw(vui, r);
        let text = self.text.clone();
        let text_max = (self.lines - self.shown).max(0);
        let scroll_max = text_max.max(self.compare.as_ref().map_or(0, |c| c.scroll_max()));
        let text_top = self.top.min(text_max);
        if scroll_max > 0 {
            self.window.draw_frame_vscroll(vui, r, 20, 0, self.text_width + 10, self.shown, self.top as f32 / scroll_max as f32);
        }
        self.window.text_box(vui, r, &text, 20, 0, self.text_width, self.shown, white, ((text_top as u32) << 24) | 1);
        if let Some(c) = &self.compare {
            use crate::compare::Inspection;
            self.compare_at = c.draw(vui, r, self.window.bottom_right()[0] + Inspection::GAP, self.window.top_left()[1], Inspection::WIDTH, self.top);
        }
        let w = |id: i32| vui.words.get(id, vui.language).to_string();
        let s = if self.depth > 1 { format!("|x{}   |t{}", w(77), w(161)) } else { format!("|t{}", w(161)) };
        self.window.text(vui, r, &wide(&s), 20, self.rows - 1, white, 1);
        if self.flash.pulse(139) && scroll_max > 0 {
            if self.top < scroll_max {
                cues.push(11);
                self.top += 1;
            } else {
                cues.push(9);
            }
        }
        if self.flash.pulse(138) && scroll_max > 0 {
            if self.top <= 0 {
                cues.push(9);
                self.top = 0;
            } else {
                cues.push(11);
                self.top -= 1;
            }
        }
    }
}

/// Which of the item menu's windows has the focus.
#[derive(Clone, Copy, PartialEq)]
enum Focus {
    /// the tab's menu
    Menu,
    /// the quick-slot mode, the item menu itself
    Slots,
    /// the live client's weapon-set mode, the item menu itself
    Gear,
    /// the live client's set name editor (`m_edit`)
    Edit,
    Inspect,
    Quantity,
    MBox,
}

/// `VIWndItemMenu`.
pub struct ItemMenu {
    /// A usable, B equipment, C charged, D misc (by `m_menu`)
    menus: [WndMenu; 4],
    tab: i32,
    /// the tab shown, -1 in the quick-slot mode, -2 in the weapon-set mode
    /// (the live client's; the disc's none was -2), -3 none
    menu: i32,
    item: i32,
    slot: i32,
    alpha: f32,
    fade_in: i32,
    time: i64,
    desc: String,
    slot_name: String,
    second_item_slots: Option<[Option<usize>; crate::itemquickbar::SLOTS]>,
    window: Window,
    inspect: Inspect,
    quantity: Quantity,
    mbox: MBox,
    focus: Focus,
    pub visible: bool,
    /// the four inventory menus as this frame built them (`set_built`)
    built: (Menus, [usize; 4]),
    /// the tabs and the quick slots (or the sets), where they were drawn
    tab_hits: Hits,
    slot_hits: Hits,
    /// the live client's weapon sets this frame (`set_gear`)
    gear: crate::gear::View,
    /// the set name editor (`m_edit`, the live `Init`'s `VIWndEdit`)
    edit: EditBox,
    /// A merc's window's tabs in place of the game's four (`mercwnd`): their
    /// labels, two to four; none, the player's own item menu
    pub tabs: Option<Vec<String>>,
    /// Lines over the description (a merc's window's: its name and figures)
    pub header: String,
    /// Inventory Style at Bags (`bags`): the grid's selection, top row,
    /// carried item and hovered cell
    bag: crate::bags::Bag,
    /// the grid's cells and the Sort button where they were drawn (-2 the
    /// button)
    bag_hits: Hits,
    /// the grid's order and cells as the frame drew them (the pointer's)
    bag_order: Vec<usize>,
    bag_cells: i32,
    /// the pointer over the window (frame points), for the hovered item's
    /// description and comparison (`hover`), until a key is pressed
    pointer: crate::pointer::Over,
    /// the player's class, race and level (`set_player`), for Compare Gear
    player: (i64, i64, i64),
}

impl Default for ItemMenu {
    fn default() -> Self {
        let mut mbox = MBox::default();
        mbox.pos = [190, 115];
        ItemMenu {
            menus: std::array::from_fn(|_| WndMenu::new([32, 48], 1)),
            tab: 0,
            menu: -3,
            item: -1,
            slot: 0,
            alpha: 1.0,
            fade_in: 1,
            time: 0,
            desc: String::new(),
            slot_name: String::new(),
            second_item_slots: None,
            window: Window::default(),
            inspect: Inspect::default(),
            quantity: Quantity::default(),
            mbox,
            focus: Focus::Menu,
            visible: false,
            built: (Menus::default(), [0; 4]),
            tab_hits: Hits::default(),
            slot_hits: Hits::default(),
            gear: crate::gear::View::default(),
            edit: {
                // the live Init: centred on (320, 310) as it is made
                let mut e = EditBox::default();
                e.set_center([320, 310]);
                e
            },
            tabs: None,
            header: String::new(),
            bag: crate::bags::Bag::default(),
            bag_hits: Hits::default(),
            bag_order: Vec::new(),
            bag_cells: 0,
            pointer: Default::default(),
            player: (0, 0, 0),
        }
    }
}

impl ItemMenu {

    pub fn set_second_item_slots(&mut self, slots: Option<[Option<usize>; crate::itemquickbar::SLOTS]>, inv: &ItemList) {
        self.second_item_slots = slots;
        if matches!(self.focus, Focus::Slots) {
            if self.second_item_slots.is_none() {
                self.slot %= crate::itemquickbar::SLOTS as i32;
            }
            self.update_slot_name(inv);
        }
    }

    /// A pointer at frame point `p` (`pointer`), to the window with the
    /// focus: a tab is the left or right steps to it (the popup closed
    /// first); a row, its popup's rows, the quick slots (up and down to it,
    /// `ChangeSlot`'s rules), the quantity picker and the box take it as
    /// theirs. The keys to press.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        match self.focus {
            // the description scrolls on the wheel; its legend is glyphs
            Focus::Inspect => Vec::new(),
            Focus::Quantity => self.quantity.point(p),
            Focus::MBox => self.mbox.point(p).then_some(key::CROSS).into_iter().collect(),
            Focus::Slots | Focus::Gear => match self.slot_hits.at(p) {
                Some(i) if i == self.slot => vec![key::CROSS],
                Some(i) if matches!(self.focus, Focus::Slots) && self.second_item_slots.is_some() => {
                    let slots = crate::itemquickbar::SLOTS as i32;
                    let mut keys = crate::pointer::steps(self.slot / slots, i / slots, key::LEFT, key::RIGHT);
                    keys.extend(crate::pointer::steps(self.slot % slots, i % slots, key::UP, key::DOWN));
                    keys
                }
                Some(i) => crate::pointer::steps(self.slot, i, key::UP, key::DOWN),
                None => Vec::new(),
            },
            Focus::Edit => self.edit.point(p).flatten().into_iter().collect(),
            Focus::Menu if self.bags_on() => self.bag_point(p),
            Focus::Menu if self.menu >= 0 => {
                let m = &mut self.menus[self.menu as usize];
                match self.tab_hits.at(p) {
                    Some(t) => {
                        let mut keys = Vec::new();
                        if m.sub.as_ref().is_some_and(|s| s.visible) {
                            keys.push(key::TRIANGLE);
                        }
                        keys.extend(crate::pointer::steps(self.menu, t, key::LEFT, key::RIGHT));
                        keys
                    }
                    None => m.point(p),
                }
            }
            Focus::Menu => Vec::new(),
        }
    }
    /// The item a row of the tab shown is under frame point `p` (a Shift+click's,
    /// `itemlink`): its index in the inventory; none with a popup or another
    /// window of the menu's up.
    pub fn item_at(&self, p: [f32; 2]) -> Option<i32> {
        if !self.visible || self.focus != Focus::Menu || self.menu < 0 {
            return None;
        }
        if self.bags_on() {
            if self.menus[self.menu as usize].sub.as_ref().is_some_and(|s| s.visible) {
                return None;
            }
            let c = self.bag_hits.at(p).filter(|&c| c >= 0)?;
            return self.bag_order.get(c as usize).map(|&k| k as i32);
        }
        let m = &self.menus[self.menu as usize];
        if m.sub.as_ref().is_some_and(|s| s.visible) {
            return None;
        }
        let id = m.id(&self.built.0, m.list.row_at(p)?);
        (id >= 0).then_some(id)
    }

    /// Inventory Style at Bags (`bags`): the player's own items as a grid; a
    /// merc's window (`tabs`) keeps its lists.
    pub fn bags_on(&self) -> bool {
        self.tabs.is_none() && crate::settings::inventory_bags()
    }

    /// The pointer over the window (frame points), or gone: the item under
    /// it described and compared in place of the selection's.
    pub fn hover(&mut self, p: Option<[f32; 2]>) {
        self.pointer.moved(p);
    }

    /// The player's class, race and level this frame (Compare Gear's).
    pub fn set_player(&mut self, class: i64, race: i64, level: i64) {
        self.player = (class, race, level);
    }

    /// The wheel over the grid: its rows scrolled (`lines` up positive).
    pub fn wheel(&mut self, p: [f32; 2], lines: i32) -> bool {
        if !self.visible || !self.bags_on() || self.focus != Focus::Menu {
            return false;
        }
        let g = crate::bags::grid_rect();
        if p[0] < (g[0] - 8) as f32 || p[0] >= (g[2] + 8) as f32 || p[1] < (g[1] - 8) as f32 || p[1] >= (g[3] + 8) as f32 {
            return false;
        }
        self.bag.scroll(-lines, self.bag_cells);
        true
    }

    /// A pointer in the grid (`point`): with the popup up, its row used or,
    /// off it, the popup closed (the cell under the pointer selected); else
    /// the Sort button is □, a cell selected, the selected one used (✕); an
    /// item carried by Move is let go on the cell clicked.
    fn bag_point(&mut self, p: [f32; 2]) -> Vec<i32> {
        let tab = self.menu.max(0) as usize;
        if let Some(s) = self.menus[tab].sub.as_mut().filter(|s| s.visible) {
            if let Some(k) = s.point(p) {
                return k.into_iter().collect();
            }
            let mut keys = Vec::new();
            if let Some(c) = self.bag_hits.at(p).filter(|&c| c >= 0 && c != self.bag.sel) {
                self.bag.sel = c;
                keys.push(crate::pointer::MOVED);
            }
            keys.push(key::TRIANGLE);
            return keys;
        }
        match self.bag_hits.at(p) {
            Some(-2) => vec![key::SQUARE],
            Some(c) if c >= 0 && self.bag.carry.is_some() => {
                self.bag.sel = c;
                vec![key::CROSS]
            }
            Some(c) if c == self.bag.sel => vec![key::CROSS],
            Some(c) if c >= 0 => {
                self.bag.sel = c;
                vec![crate::pointer::MOVED]
            }
            _ => Vec::new(),
        }
    }

    /// A key to the grid (Focus::Menu at Bags): the popup's while it is up,
    /// its action the list's (`action`); else the d-pad over the cells, ✕
    /// the cell's item's popup (its tab's own) or a carried item let go
    /// there (`SwapItems`), △ back (or Move undone), □ the next Bag Sort.
    fn bag_key(&mut self, vui: &Vui, r: &mut dyn Raster, key: i32, down: bool, inv: &ItemList, info: &Info, waiting: bool, cues: &mut Vec<i32>, out: &mut Vec<ItemOut>) {
        let now = vui.time;
        let tab = self.menu.max(0) as usize;
        if self.menus[tab].sub.as_ref().is_some_and(|s| s.visible) {
            let up = {
                let (menus, _) = &self.built;
                self.menus[tab].key(menus, key, down, now, cues)
            };
            if let ListUp::Action(msg, id) = up {
                self.action(tab, msg, id, inv, info, vui, r, waiting, cues, out);
            }
            return;
        }
        if !down {
            return;
        }
        let order = crate::bags::order(inv, crate::settings::bag_sort());
        let cells = crate::bags::cells(inv.items.len());
        match key {
            17 | 136 => cues.push(self.bag.step(-1, 0, cells)),
            18 | 137 => cues.push(self.bag.step(1, 0, cells)),
            19 | 138 => cues.push(self.bag.step(0, -1, cells)),
            20 | 139 => cues.push(self.bag.step(0, 1, cells)),
            133 => {
                cues.push(11);
                if let Err(e) = crate::settings::set_bag_sort(crate::settings::bag_sort().step(1)) {
                    crate::say(&format!("options: could not save Bag Sort: {e}"));
                }
            }
            27 | 132 => {
                cues.push(8);
                if self.bag.carry.take().is_none() {
                    out.push(ItemOut::Back);
                }
            }
            13 | 134 => {
                if let Some(from) = self.bag.carry.take() {
                    cues.push(13);
                    if let Some(to) = crate::bags::drop_target(&order, self.bag.sel, from) {
                        out.push(ItemOut::Swap(from as i32, to as i32));
                    }
                    return;
                }
                match order.get(self.bag.sel.max(0) as usize) {
                    Some(&k) => self.bag_popup(k, inv, now, cues),
                    None => cues.push(10),
                }
            }
            _ => {}
        }
    }

    /// Item `k`'s popup, the one its tab's row opens (`WndMenu`'s ✕ on that
    /// row), beside its cell.
    fn bag_popup(&mut self, k: usize, inv: &ItemList, now: i64, cues: &mut Vec<i32>) {
        let Some(tab) = inv.items.get(k).and_then(crate::bags::tab_of) else {
            cues.push(10);
            return;
        };
        let menus = &self.built.0;
        let Some(row) = menus.list.get(self.menus[tab].menu).and_then(|m| m.entries.iter().position(|e| e.id == k as i32 && e.sub.is_some())) else {
            cues.push(10);
            return;
        };
        self.menu = tab as i32;
        self.tab = tab as i32;
        let m = &mut self.menus[tab];
        m.list.x60 = false;
        m.list.sel = row as i32;
        m.list.top = row as i32;
        let _ = m.key(menus, key::CROSS, true, now, cues);
        if let (Some(s), Some(rc)) = (m.sub.as_mut(), crate::bags::cell_rect(self.bag.sel, self.bag.top)) {
            s.list.pos = [rc[2] + 2, rc[1] - 10];
        }
    }

    /// The item the comparison is of (and the grid's description): the one
    /// under the pointer, else the selection's (the grid's or the tab's).
    fn shown_item(&self) -> i32 {
        if self.bags_on() {
            let cell = self.bag.hover.filter(|_| self.bag.carry.is_none()).unwrap_or(self.bag.sel);
            return self.bag_order.get(cell.max(0) as usize).map_or(-1, |&k| k as i32);
        }
        if self.menu < 0 {
            return -1;
        }
        // the list's: the row under the pointer only for the comparison
        // (its description stays the selection's, as the game's)
        let m = &self.menus[self.menu as usize];
        let popup = m.sub.as_ref().is_some_and(|s| s.visible);
        let row = self.pointer.at().filter(|_| !popup && crate::settings::compare_gear(false)).and_then(|p| m.list.row_at(p)).unwrap_or(m.list.sel);
        m.id(&self.built.0, row)
    }

    /// Where the item shown is drawn: its grid cell, or its row of the tab
    /// (`None` off the rows shown).
    fn shown_rect(&self) -> Option<[i32; 4]> {
        if self.bags_on() {
            let cell = self.bag.hover.filter(|_| self.bag.carry.is_none()).unwrap_or(self.bag.sel);
            return crate::bags::cell_rect(cell, self.bag.top);
        }
        let l = &self.menus[self.menu.max(0) as usize].list;
        let row = self.pointer.at().filter(|_| crate::settings::compare_gear(false)).and_then(|p| l.row_at(p)).unwrap_or(l.sel);
        let k = row - l.top;
        (0..6).contains(&k).then(|| [l.pos[0], l.pos[1] + 44 * k, l.pos[0] + 114, l.pos[1] + 44 * k + 44])
    }

    /// The live client's weapon sets this frame (`gear::Gear::view`): with
    /// them on, the quick slots and Prepare are the live client's.
    pub fn set_gear(&mut self, v: crate::gear::View) {
        self.gear = v;
    }

    /// The set name editor has the keys: the keyboard types into it.
    pub fn typing(&self) -> bool {
        self.visible && self.focus == Focus::Edit
    }

    /// The set name editor put up, as Prepare's menu does.
    #[cfg(test)]
    pub fn put_editor_up(&mut self) {
        (self.visible, self.focus) = (true, Focus::Edit);
    }

    /// The frame's four menus (`SetMenuA`..`D` point the tabs at them).
    pub fn set_built(&mut self, built: (Menus, [usize; 4])) {
        for (m, &k) in self.menus.iter_mut().zip(&built.1) {
            m.menu = k;
        }
        self.built = built;
    }

    /// `Open`: tab 0 at its top, the description window. On the clock the
    /// menu draws with (`vui.time`): the game has one (`m_p07568`), and the
    /// tab's list fades by the time since its focus came, so a focus stamped
    /// on another clock left its rows and empty slots at a negative alpha
    /// until a tab change stamped it again (F3 20261020-204418).
    pub fn open(&mut self, vui: &Vui, r: &dyn Raster) {
        let now = vui.time;
        self.quantity.visible = false;
        self.inspect.visible = false;
        for m in &mut self.menus {
            m.visible = false;
        }
        self.visible = true;
        self.tab = 0;
        self.desc.clear();
        self.menu = 0;
        self.menus[0].reset();
        self.menus[0].focus(true, now);
        self.focus = Focus::Menu;
        self.window.init(vui, r, [535, 180], 200, DESC_ROWS, 1);
        self.window.open(true);
        self.time = now;
        self.bag.carry = None;
        self.bag.hover = None;
        self.bag.show(crate::bags::cells(self.bag_order.len()));
    }

    /// `ShowMenu(reset)`: the tab's menu shown and given the focus.
    fn show_menu(&mut self, reset: bool, now: i64) {
        for m in &mut self.menus {
            m.visible = false;
        }
        if let Some(m) = self.menus.get_mut(self.menu.max(0) as usize).filter(|_| self.menu >= 0) {
            if reset {
                m.reset();
            }
            m.visible = true;
            m.list.set_x64(true);
            m.focus(true, now);
        }
        self.focus = Focus::Menu;
    }

    /// The tabs shown: the game's four, or a merc's window's (`tabs`).
    fn tab_count(&self) -> i32 {
        self.tabs.as_ref().map_or(4, |t| t.len().clamp(1, 4) as i32)
    }

    /// `ChangeTab`.
    fn change_tab(&mut self, d: i32, now: i64, cues: &mut Vec<i32>) {
        let last = self.tab_count() - 1;
        if self.menu + d < 0 {
            cues.push(9);
            self.menu = 0;
            self.tab = 0;
        } else if self.menu + d > last {
            cues.push(9);
            self.menu = last;
            self.tab = last;
        } else {
            cues.push(11);
            self.menu += d;
            self.tab += d;
        }
        self.show_menu(true, now);
        self.fade_in = 1;
        self.alpha = 1.0;
        self.time = now;
    }

    /// `ChangeSlot`: slots 0-1 for a type-2 item; type 7 and the third
    /// slot's items stay put. The live client's (0x013745E0): a type-7 item
    /// over 2-3, any other over 0-1.
    fn change_slot(&mut self, d: i32, inv: &ItemList, now: i64, cues: &mut Vec<i32>) {
        let p4c = inv.items.get(self.item.max(0) as usize).map_or(0, |it| it.item.p4c);
        if self.second_item_slots.is_some() {
            let slots = crate::itemquickbar::SLOTS as i32;
            let next = self.slot + d;
            let fits = (0..2 * slots).contains(&next)
                && (d.abs() == slots || self.slot / slots == next / slots)
                && inv.items.get(self.item as usize).is_some_and(|item| inventory::fits_quick_slot(item, (next % slots) as usize, self.gear.on));
            if fits {
                self.slot = next;
            }
            cues.push(if fits { 11 } else { 9 });
        } else if self.slot + d < 0 {
            cues.push(9);
            self.slot = 0;
        } else if self.slot + d >= 4 {
            cues.push(9);
            self.slot = 3;
        } else if self.gear.on {
            if (p4c == 7) == (self.slot + d >= 2) {
                cues.push(11);
                self.slot += d;
            } else {
                cues.push(9);
            }
        } else if self.slot == 3 || p4c == 7 {
            cues.push(9);
        } else if self.slot + d < 2 {
            cues.push(11);
            self.slot += d;
        } else {
            cues.push(9);
        }
        self.update_slot_name(inv);
        self.fade_in = 1;
        self.alpha = 1.0;
        self.time = now;
    }

    /// `UpdateSlotName`: what is on the slot now.
    fn update_slot_name(&mut self, inv: &ItemList) {
        let slots = crate::itemquickbar::SLOTS;
        let index = if (self.slot as usize) < slots {
            inventory::find_by_quick_slot(inv, self.slot as i64)
        } else {
            self.second_item_slots.as_ref().and_then(|assigned| assigned.get(self.slot as usize - slots).copied().flatten())
        };
        self.slot_name = index.and_then(|i| inv.items.get(i)).map_or_else(String::new, |item| lang::server(&item.item.name).into_owned());
    }

    /// The live client's `ChangeGearSlot` (0x013746F8): the set chosen, 0-3.
    fn change_gear_slot(&mut self, d: i32, now: i64, cues: &mut Vec<i32>) {
        let n = self.slot + d;
        if n < 0 {
            cues.push(9);
            self.slot = 0;
        } else if n >= crate::gear::SETS as i32 {
            cues.push(9);
            self.slot = crate::gear::SETS as i32 - 1;
        } else {
            cues.push(11);
            self.slot = n;
        }
        self.update_gear_name();
        self.fade_in = 1;
        self.alpha = 1.0;
        self.time = now;
    }

    /// The live client's `UpdateGearName` (0x01374810): the set's name.
    fn update_gear_name(&mut self) {
        self.slot_name = self.gear.names.get(self.slot.max(0) as usize).cloned().unwrap_or_default();
    }

    /// `AssignSlot`: tab A's items go to slot 0 (type 2) or 2 (type 7), tab
    /// B's to 3; the quick-slot mode starts. With the live client's sets
    /// (its `AssignSlot`, 0x01373EF0) a weapon of tab B makes a set instead:
    /// worn first when it is not (`UseItem(i, 0)`), and the weapon-set mode
    /// starts on the first empty set, else the first. (The live one updates
    /// the quick slots' name before it sets the slot, and so names the last
    /// slot's item until the cursor moves: here the disc's order.)
    fn assign_slot(&mut self, tab: usize, item: i32, inv: &ItemList, out: &mut Vec<ItemOut>) -> bool {
        self.item = item;
        let it = inv.items.get(item.max(0) as usize).filter(|_| item >= 0);
        let p4c = it.map_or(0, |it| it.item.p4c);
        match tab {
            0 => match p4c {
                2 => self.slot = 0,
                7 => self.slot = 2,
                _ => return false,
            },
            1 if self.gear.on => {
                let Some(it) = it.filter(|it| crate::gear::preparable(it.item.wear_slot)) else { return false };
                if it.equip_slot == -1 {
                    out.push(ItemOut::UseItem(item, 0));
                }
                self.slot = (0..crate::gear::SETS).find(|&k| self.gear.empty[k]).unwrap_or(0) as i32;
                self.menus[tab].list.set_x64(false);
                self.menu = -2;
                self.update_gear_name();
                self.focus = Focus::Gear;
                return true;
            }
            1 => self.slot = 3,
            _ => return false,
        }
        self.menus[tab].list.set_x64(false);
        self.menu = -1;
        self.update_slot_name(inv);
        self.focus = Focus::Slots;
        true
    }

    /// `BackToMenu`.
    fn back_to_menu(&mut self, now: i64) {
        self.menu = if self.menus[3].visible {
            3
        } else if self.menus[0].visible {
            0
        } else {
            1
        };
        self.show_menu(false, now);
    }

    /// `Use(item, count)` as SOE's final live client has it (0x013738E0):
    /// every item asks first, in the Yes/No box starting on No: a worn one
    /// with word 916, a quick-slotted one 917, a no-trade one 918 and any
    /// other with 1841, 'Destroy item "<name>"?'. The disc's copied 915
    /// ("Destroy item?") into the box and destroyed an ordinary item at once
    /// (the client asked with 915 since F3 20261023-082704, the user's
    /// choice).
    fn use_item(&mut self, item: i32, count: i32, inv: &ItemList, vui: &Vui, waiting: bool, now: i64) {
        let Some(it) = inv.items.get(item.max(0) as usize).filter(|_| item >= 0 && !waiting) else {
            self.show_menu(false, now);
            return;
        };
        let w = |id: i32| crate::livewords::word(&vui.words, id, vui.language);
        let name = &*lang::server(&it.item.name);
        let text = if it.equip_slot != -1 {
            w(916).replacen("%s", name, 1).replacen("%S", name, 1)
        } else if it.quick_slot >= 0 {
            w(917).replacen("%s", name, 1).replacen("%S", name, 1)
        } else if it.item.no_trade > 0 {
            w(918)
        } else {
            w(1841).replacen("%s", name, 1).replacen("%S", name, 1)
        };
        self.mbox.prompt(&wide(&text), 1, item, count, now);
        self.focus = Focus::MBox;
    }

    /// `Inspect(item)`: the tab's long description in the inspect window.
    fn inspect(&mut self, item: i32, info: &Info, vui: &Vui, r: &mut dyn Raster) {
        let wearable = info.inv.items.get(item.max(0) as usize).is_some_and(infotext::is_wearable);
        let (depth, p, text) = match self.menu {
            // a merc's window: by the item, its tabs being its own
            _ if self.tabs.is_some() && wearable => (2, item, info.inv_equipment(item)),
            _ if self.tabs.is_some() => (1, -1, info.inv_misc(item)),
            0 => (1, -1, info.inv_usable(item)),
            1 => (2, item, info.inv_equipment(item)),
            3 => (1, -1, info.inv_misc(item)),
            _ => (1, -1, info.inv_charged(item)),
        };
        self.inspect.set(depth, p, &text);
        for m in &mut self.menus {
            m.visible = false;
        }
        self.inspect.visible = true;
        self.inspect.focus(vui, r);
        self.focus = Focus::Inspect;
    }

    /// A key (the game's codes), down or up, to the window with the focus;
    /// what the client must do comes back in `out`.
    pub fn key(&mut self, vui: &Vui, r: &mut dyn Raster, key: i32, down: bool, inv: &ItemList, info: &Info, waiting: bool, cues: &mut Vec<i32>, out: &mut Vec<ItemOut>) {
        let now = vui.time;
        if down {
            self.pointer.key();
        }
        match self.focus {
            Focus::Inspect => {
                if !down {
                    match key {
                        19 | 138 => self.inspect.flash.release(138),
                        20 | 139 => self.inspect.flash.release(139),
                        _ => {}
                    }
                    return;
                }
                match key {
                    27 | 132 => {
                        cues.push(8);
                        self.inspect.visible = false;
                        self.show_menu(false, now);
                    }
                    13 | 134 if self.inspect.depth > 1 => {
                        // 297: InspectBack, the stats
                        self.inspect.depth -= 1;
                        cues.push(13);
                        let text = info.inv_stats(self.inspect.p28);
                        self.inspect.text = wide(&text);
                        self.inspect.focus(vui, r);
                    }
                    19 | 138 => self.inspect.flash.press(138),
                    20 | 139 => self.inspect.flash.press(139),
                    _ => {}
                }
            }
            Focus::Quantity => match self.quantity.key(key, down, cues) {
                // 293: the value, at most the maximum
                Some(QuantityUp::Value(v, id)) => {
                    self.quantity.visible = false;
                    if v > 0 {
                        self.use_item(id, v, inv, vui, waiting, now);
                    } else {
                        self.show_menu(false, now);
                    }
                }
                Some(QuantityUp::Cancel) => {
                    self.quantity.visible = false;
                    self.show_menu(false, now);
                }
                None => {}
            },
            Focus::MBox => {
                if !down {
                    return;
                }
                let k = match key {
                    13 | 134 => BoxKey::Enter,
                    27 | 132 => BoxKey::Escape,
                    17 | 136 => BoxKey::Left,
                    18 | 137 => BoxKey::Right,
                    _ => return,
                };
                match self.mbox.key(k, cues) {
                    // 268: UseItemOn; 260: back to the menu
                    Some(BoxAnswer::Yes(i, n)) => {
                        out.push(ItemOut::UseItemOn(i, n));
                        self.show_menu(false, now);
                    }
                    Some(BoxAnswer::No(..)) => self.show_menu(false, now),
                    None => {}
                }
            }
            Focus::Slots => {
                if !down {
                    return;
                }
                match key {
                    27 | 132 => {
                        cues.push(8);
                        self.back_to_menu(now);
                    }
                    13 | 134 => {
                        cues.push(13);
                        out.push(ItemOut::QuickSlot(self.item, self.slot));
                        self.back_to_menu(now);
                    }
                    19 | 138 => self.change_slot(-1, inv, now, cues),
                    20 | 139 => self.change_slot(1, inv, now, cues),
                    17 | 136 if self.second_item_slots.is_some() => self.change_slot(-(crate::itemquickbar::SLOTS as i32), inv, now, cues),
                    18 | 137 if self.second_item_slots.is_some() => self.change_slot(crate::itemquickbar::SLOTS as i32, inv, now, cues),
                    _ => {}
                }
            }
            // the live client's OnKeyDown in the weapon-set mode: X opens the
            // name editor on the set's name (SetRows(1), SetMaxLength(16),
            // its title word 160)
            Focus::Gear => {
                if !down {
                    return;
                }
                match key {
                    27 | 132 => {
                        cues.push(8);
                        self.back_to_menu(now);
                    }
                    13 | 134 => {
                        cues.push(13);
                        let name = wide(&self.gear.names.get(self.slot.max(0) as usize).cloned().unwrap_or_default());
                        self.edit.set_rows(1);
                        self.edit.set_max_length(crate::gear::NAME_MAX);
                        self.edit.set_text(&name);
                        self.edit.title = wide(&crate::gear::word(&vui.words, 160, vui.language));
                        self.edit.focus(now);
                        self.focus = Focus::Edit;
                    }
                    19 | 138 => self.change_gear_slot(-1, now, cues),
                    20 | 139 => self.change_gear_slot(1, now, cues),
                    _ => {}
                }
            }
            // the name editor: done is the live OnMessage 259, RequestGearSet
            // with its text, cancelled 260; either goes back to the menu
            Focus::Edit => {
                if !down {
                    self.edit.key_up(key);
                    return;
                }
                match self.edit.key(vui, &*r, key, now, cues) {
                    EditUp::Done(_) => {
                        out.push(ItemOut::GearSet(self.slot, String::from_utf16_lossy(&self.edit.text)));
                        self.back_to_menu(now);
                    }
                    EditUp::Cancel => self.back_to_menu(now),
                    EditUp::None => {}
                }
            }
            Focus::Menu if self.bags_on() => self.bag_key(vui, r, key, down, inv, info, waiting, cues, out),
            Focus::Menu => {
                let Some(tab) = (self.menu >= 0).then_some(self.menu as usize) else { return };
                // left and right fall through the menu to here (OnKeyDown)
                if down && matches!(key, 17 | 136 | 18 | 137) && !self.menus[tab].sub.as_ref().is_some_and(|s| s.visible) {
                    self.change_tab(if matches!(key, 17 | 136) { -1 } else { 1 }, now, cues);
                    return;
                }
                let up = {
                    let (menus, _) = &self.built;
                    self.menus[tab].key(menus, key, down, now, cues)
                };
                match up {
                    ListUp::Back => out.push(ItemOut::Back),
                    ListUp::Swap(a, b) => {
                        if a != b {
                            out.push(ItemOut::Swap(a, b));
                        }
                        self.menus[tab].list.x60 = false;
                        self.menus[tab].list.select(-1);
                    }
                    ListUp::Action(msg, id) => self.action(tab, msg, id, inv, info, vui, r, waiting, cues, out),
                    ListUp::None => {}
                }
            }
        }
    }

    /// `OnMessage` 261 from a tab's menu: the entry's message, with sound 13
    /// (10 while a request is waiting or for one refused).
    fn action(&mut self, tab: usize, msg: u32, id: i32, inv: &ItemList, info: &Info, vui: &Vui, r: &mut dyn Raster, waiting: bool, cues: &mut Vec<i32>, out: &mut Vec<ItemOut>) {
        let now = vui.time;
        let valid = id >= 0 && (id as usize) < inv.items.len() && !waiting;
        let mut sound = 13;
        if waiting {
            sound = 10;
        } else {
            match msg {
                0x0203_0000 => {
                    if valid {
                        out.push(ItemOut::UseItem(id, 0));
                    } else {
                        sound = 10;
                    }
                }
                0x0202_0000 => {
                    if valid {
                        self.inspect(id, info, vui, r);
                    } else {
                        sound = 10;
                    }
                }
                0x0206_0000 => {
                    if !valid {
                        sound = 10;
                    } else if inv.items[id as usize].quantity > 1 {
                        self.quantity.open(vui, r, inv.items[id as usize].quantity as i32, id, -1);
                        self.focus = Focus::Quantity;
                    } else {
                        self.use_item(id, 1, inv, vui, waiting, now);
                    }
                }
                0x0207_0000 => {
                    if (tab == 0 || tab == 1) && !self.assign_slot(tab, id, inv, out) {
                        sound = 10;
                    }
                }
                MSG_LINK_ITEM => {
                    if valid {
                        out.push(ItemOut::Link(id));
                    } else {
                        sound = 10;
                    }
                }
                crate::hidelook::MSG_HIDE_LOOK | crate::hidelook::MSG_SHOW_LOOK => {
                    if valid {
                        out.push(ItemOut::HideLook(id, msg == crate::hidelook::MSG_HIDE_LOOK));
                    } else {
                        sound = 10;
                    }
                }
                // Move in the grid: the item carried, in the pack's order
                // (what Move changes), to the cell ✕ lets it go on
                0x0205_0000 if self.bags_on() => {
                    if !valid || inv.items.len() < 2 {
                        sound = 10;
                    } else {
                        if crate::settings::bag_sort() != crate::bags::Sort::Pack
                            && let Err(e) = crate::settings::set_bag_sort(crate::bags::Sort::Pack)
                        {
                            crate::say(&format!("options: could not save Bag Sort: {e}"));
                        }
                        self.bag.carry = Some(id as usize);
                        self.bag.sel = id;
                        self.bag.show(crate::bags::cells(inv.items.len()));
                    }
                }
                0x0205_0000 => {
                    let l = &mut self.menus[tab].list;
                    if l.count() >= 2 {
                        let sel = l.sel;
                        l.select(sel);
                        l.x60 = true;
                    }
                }
                // a message of the client's own (`ItemOut::Custom`)
                _ if valid => out.push(ItemOut::Custom(msg, id)),
                _ => sound = 10,
            }
        }
        cues.push(sound);
    }

    /// `OnDrawSelf` (with `UpdateDesc`), then the open windows over it. In a
    /// window wider than 4:3 it stays in the start menu's 4:3 picture, whose
    /// left post its own left panel covers: the post goes back over it
    /// (`startmenu::close_sides`).
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Layout, info: &Info, cues: &mut Vec<i32>) {
        if !self.visible {
            return;
        }
        let now = vui.time;
        let dt = (now - self.time) as f32 * 0.001;
        self.time = now;
        let bags = self.bags_on();
        if bags {
            self.bag_order = crate::bags::order(info.inv, crate::settings::bag_sort());
            self.bag_cells = crate::bags::cells(info.inv.items.len());
            self.bag.show(self.bag_cells);
            let popup = self.menus[self.menu.max(0) as usize].sub.as_ref().is_some_and(|s| s.visible);
            self.bag.hover = self.pointer.at().filter(|_| !popup && self.focus == Focus::Menu).and_then(|p| self.bag.cell_at(p, self.bag_cells));
        }
        let shown = self.shown_item();
        // UpdateDesc: the selected entry's short description
        let menus = &self.built.0;
        self.desc = match self.menu {
            // the grid's: the item shown, by its tab's describer
            0..=3 if bags => match info.inv.items.get(shown.max(0) as usize).filter(|_| shown >= 0).and_then(crate::bags::tab_of) {
                Some(3) => info.inv_food(shown),
                Some(0) => info.inv_consumable(shown),
                Some(1) => info.inv_equipment_short(shown),
                Some(_) => info.inv_charged_short(shown),
                None => String::new(),
            },
            // a merc's window: its header, then the item by its kind
            0..=3 if self.tabs.is_some() => {
                let m = &self.menus[self.menu as usize];
                let item = m.id(menus, m.list.sel);
                let wearable = info.inv.items.get(item.max(0) as usize).filter(|_| item >= 0).is_some_and(infotext::is_wearable);
                let d = if item < 0 {
                    String::new()
                } else if wearable {
                    info.inv_equipment_short(item)
                } else {
                    info.inv_food(item)
                };
                format!("{}\n \n{d}", self.header)
            }
            0..=3 => {
                let m = &self.menus[self.menu as usize];
                let item = m.id(menus, m.list.sel);
                match self.menu {
                    3 => info.inv_food(item),
                    0 => info.inv_consumable(item),
                    1 => info.inv_equipment_short(item),
                    _ => info.inv_charged_short(item),
                }
            }
            _ => String::new(),
        };
        let (white, black) = ([1.0; 4], [0.0, 0.0, 0.0, 1.0]);
        let mut pos = [110, 20];
        let mut lift = pos;
        vui.blit_bar(r, &[], black, [70, 8], 33, 34, 500, 0, 1.0, 0, true);
        self.tab_hits.clear();
        let labels: Vec<(String, i32)> = match &self.tabs {
            // the grid has no tabs: its header is its own (`bags::draw`)
            _ if bags => Vec::new(),
            Some(t) => t.iter().map(|s| (s.clone(), 140)).collect(),
            None => [(437, 100), (438, 140), (1473, 140), (439, 0)].iter().map(|&(w, step)| (vui.words.get(w, vui.language).to_string(), step)).collect(),
        };
        for (k, (word, step)) in labels.iter().enumerate() {
            let label = wide(word);
            self.tab_hits.push([pos[0] - 25, 8, pos[0] + vui.string_width(r, &label) + 10, 34], k as i32);
            vui.draw_centered_string_ex(r, &label, pos[0], pos[1], white, 1, true);
            if self.tab == k as i32 {
                lift[0] = pos[0] - 25;
            }
            pos[0] += step;
        }
        if !bags {
            vui.blit_rect(r, 51, [-1, 48], [175, 265], 0, 1.0);
        }
        r.anchor(Anchor::Frame);
        // ended at the start menu's bottom rail's bar, as its frame is
        let below = crate::startmenu::BOTTOM_RAIL + crate::startmenu::RAIL_BAR;
        crate::startmenu::close_sides(vui, &mut crate::ui::Cut::new(r, below), crate::startmenu::MIDDLE, true);
        r.anchor(Anchor::Middle);
        let e = vui.entry(89);
        lift[1] = pos[1] - e.uv1[1] / 2;
        if !bags {
            vui.blit_ex(r, e.x00, lift, 0, 1.0, 0);
        }
        let width = self.window.size[0];
        // Compare Gear (`compare`): the item shown beside what it replaces,
        // a tooltip at its cell or row, while the menu has the focus (the
        // player's own items: not a merc's window's). Beside the grid it is
        // in the text's own column, and a long one covered the item's name
        // (Heirloom petition 4716): it is trimmed to leave the text
        // MIN_TEXT_ROWS, and the text keeps the rows over it.
        let popup = self.menu >= 0 && self.menus[self.menu as usize].sub.as_ref().is_some_and(|s| s.visible);
        let mut compared = None;
        if self.focus == Focus::Menu && self.menu >= 0 && !popup && self.tabs.is_none() && crate::settings::compare_gear(bags) {
            let (class, race, level) = self.player;
            compared = crate::compare::compare(info.inv, shown.max(0) as usize, class, race, level).filter(|_| shown >= 0);
        }
        let mut rows = DESC_ROWS;
        if bags && self.shown_rect().is_some()
            && let Some(c) = compared.take()
        {
            let first = self.window.row_center(vui, r, 0)[1];
            let pitch = self.window.row_center(vui, r, 1)[1] - first;
            let (c, left) = share_column(c, first - pitch / 2, pitch);
            rows = left;
            compared = Some(c);
        }
        match self.menu {
            -1 => self.draw_slots(vui, r),
            -2 => self.draw_gear_slots(vui, r),
            _ => {
                let desc = wide(&self.desc);
                self.window.text_box(vui, r, &desc, 20, 0, width - 40, rows, white, 3);
            }
        }
        if self.menu == -1 || self.menu == -2 {
            if self.fade_in == -1 {
                self.alpha = (self.alpha - dt * 2.0).max(0.0);
                if self.alpha == 0.0 {
                    self.fade_in = 1;
                }
            } else {
                self.alpha = (self.alpha + dt * 3.0).min(1.0);
                if self.alpha == 1.0 {
                    self.fade_in = -1;
                }
            }
        } else {
            self.alpha = 1.0;
        }
        if bags {
            self.draw_bag(vui, r, info, now, cues);
        } else {
            for m in &mut self.menus {
                m.draw(vui, r, &self.built.0, now, cues);
            }
        }
        if let Some(c) = compared
            && let Some(anchor) = self.shown_rect()
        {
            let (at, w) = compare_at(crate::compare::height(&c), anchor, bags);
            crate::compare::draw_w(vui, r, &c, info.inv, at, w, 1.0);
        }
        if self.inspect.visible {
            self.inspect.draw(vui, r, cues);
        }
        if self.quantity.visible {
            self.quantity.draw(vui, r, cues);
        }
        if self.focus == Focus::MBox {
            self.mbox.draw(vui, r, now);
        }
        if self.focus == Focus::Edit {
            self.edit.draw(vui, r, now, cues);
        }
    }

    /// The grid in place of the tabs' lists (`bags::draw`), then the popup
    /// of the tab whose item's it is.
    fn draw_bag(&mut self, vui: &Vui, r: &mut dyn Layout, info: &Info, now: i64, cues: &mut Vec<i32>) {
        let (class, race, level) = self.player;
        let carried = self.bag.carry;
        let cells: Vec<Option<crate::bags::Cell>> = (0..self.bag_cells)
            .map(|c| {
                let k = *self.bag_order.get(c as usize)?;
                let it = &info.inv.items[k];
                Some(crate::bags::Cell {
                    icon: self.icon_of(k),
                    quantity: it.quantity,
                    worn: it.equip_slot != -1,
                    unusable: infotext::is_wearable(it) && !inventory::can_use(it, class, race, level),
                    carried: carried == Some(k),
                })
            })
            .collect();
        let pulse = 0.55 + 0.45 * ((now % 1000) as f32 / 1000.0 * std::f32::consts::TAU).cos();
        let room = crate::inventory::pack_cap();
        crate::bags::draw(vui, r, &self.bag, &cells, info.inv.items.len(), room, crate::settings::bag_sort(), pulse, &mut self.bag_hits);
        for m in &mut self.menus {
            m.list.hits.clear();
        }
        if let Some(s) = self.menus[self.menu.max(0) as usize].sub.as_mut().filter(|s| s.visible) {
            s.draw(vui, r, &self.built.0, now, cues);
        }
    }

    /// Item `k`'s icon as the frame's menus have it (`build_linked`'s).
    fn icon_of(&self, k: usize) -> i32 {
        let menus = &self.built.0;
        self.menus.iter().find_map(|m| menus.list.get(m.menu)?.entries.iter().find(|e| e.id == k as i32 && e.sub.is_some()).map(|e| e.icon)).unwrap_or(-1)
    }

    /// `DrawSlots`: the slot column, the cursor pulsing on the slot, the
    /// slotted item's name.
    fn draw_slots(&mut self, vui: &Vui, r: &mut dyn Raster) {
        let (top, mid) = (vui.entry(158), vui.entry(121));
        self.slot_hits.clear();
        let icons = if self.gear.on { SLOT_ICONS_LIVE } else { SLOT_ICONS };
        let second_bar = self.second_item_slots.is_some();
        for bar in 0..=usize::from(second_bar) {
            let mut base = [522 + bar as i32 * 56, 60];
            let mut pos = [base[0] + 6, base[1] + 8];
            if second_bar {
                let label = wide(if bar == 0 { "Bar 1" } else { "Bar 2" });
                vui.draw_centered_string_ex(r, &label, base[0] + 17, base[1] - 9, [1.0; 4], 0, true);
            }
            vui.blit_ex(r, top.x00, base, 0, 1.0, 0);
            base[1] += top.uv1[1];
            for k in 0..icons.len() {
                let h = if k + 1 == icons.len() { mid.uv1[1] - 4 } else { mid.uv1[1] };
                vui.blit_ex_size(r, mid.x00, base, [34, h], 0, 1.0, 0);
                base[1] += h;
            }
            vui.blit_ex_size(r, 158, base, [top.uv1[0], 3], 0, 1.0, 2);
            for (i, &icon) in icons.iter().enumerate() {
                let slot = (bar * icons.len() + i) as i32;
                self.slot_hits.push([pos[0] - 6, pos[1] - 4, pos[0] + 28, pos[1] + 28], slot);
                if slot == self.slot {
                    vui.blit_ex(r, 86, [pos[0] - 25, pos[1] + 2], 3, self.alpha, 1);
                }
                vui.blit(r, icon, pos);
                pos[1] += 32;
            }
        }
        let width = self.window.size[0];
        let name = wide(&self.slot_name);
        self.window.text_box(vui, r, &name, 20, 11, width - 40, 2, [1.0; 4], 11);
    }

    /// The live client's `DrawGearSlots` (0x01372FB0): the quick slots'
    /// column a row taller, the cursor pulsing on the set, each of the sets'
    /// menu's five entries (the sets, bare hands) its badge then its icon,
    /// whole (`VIUI::Blit(id, at)`), and the set's name.
    fn draw_gear_slots(&mut self, vui: &Vui, r: &mut dyn Raster) {
        let mut base = [522, 60];
        let mut pos = [base[0] + 6, base[1] + 8];
        let (top, mid) = (vui.entry(158), vui.entry(121));
        vui.blit_ex(r, top.x00, base, 0, 1.0, 0);
        base[1] += top.uv1[1];
        for k in 0..5 {
            let h = if k == 4 { mid.uv1[1] - 4 } else { mid.uv1[1] };
            vui.blit_ex_size(r, mid.x00, base, [34, h], 0, 1.0, 0);
            base[1] += h;
        }
        vui.blit_ex_size(r, 158, base, [top.uv1[0], 3], 0, 1.0, 2);
        self.slot_hits.clear();
        for i in 0..crate::gear::ENTRIES {
            // only a set is chosen; bare hands is shown
            if i < crate::gear::SETS {
                self.slot_hits.push([pos[0] - 6, pos[1] - 4, pos[0] + 28, pos[1] + 28], i as i32);
            }
            if i as i32 == self.slot {
                vui.blit_ex(r, 86, [pos[0] - 25, pos[1] + 2], 3, self.alpha, 1);
            }
            for id in [self.gear.badges[i], self.gear.icons[i]] {
                if id != -1 {
                    vui.blit_id(r, id as u32, pos, 0, 1.0, 0);
                }
            }
            pos[1] += 32;
        }
        let width = self.window.size[0];
        let name = wide(&self.slot_name);
        self.window.text_box(vui, r, &name, 20, 11, width - 40, 2, [1.0; 4], 11);
    }
}

/// The description window's rows.
const DESC_ROWS: i32 = 15;
/// The comparison's lowest foot: above the start menu's bottom rail.
const COMPARE_BOTTOM: i32 = 334;

/// The grid's right column shared by the item's text, its first row's top at
/// `top` and its rows `pitch` apart, and the comparison at the column's foot:
/// the comparison trimmed to leave `compare::MIN_TEXT_ROWS`, and the rows the
/// text has over it.
fn share_column(c: crate::compare::Compare, top: i32, pitch: i32) -> (crate::compare::Compare, i32) {
    let least = crate::compare::MIN_TEXT_ROWS;
    let c = crate::compare::fit(c, COMPARE_BOTTOM - top - least * pitch);
    let rows = ((COMPARE_BOTTOM - crate::compare::height(&c) - top) / pitch.max(1)).clamp(least, DESC_ROWS);
    (c, rows)
}

/// Where Compare Gear's panel (`h` high) goes, and how wide, for the item
/// shown at `anchor` (its cell or its row): beside the grid, never over it
/// (Heirloom petition 3267: under the cell it hid most of the grid round
/// it), in the column right of the grid at the foot of the item's text,
/// `compare::WIDTH_BESIDE` wide; beside the list, in the middle of the
/// picture, level with the row. Kept above the start menu's bottom rail.
fn compare_at(h: i32, anchor: [i32; 4], bags: bool) -> ([i32; 2], i32) {
    const BOTTOM: i32 = COMPARE_BOTTOM;
    if bags {
        let g = crate::bags::grid_rect();
        // right of the grid's frame (8 out from its cells), to the picture's edge
        let x = g[2] + 8 + 4;
        let w = crate::compare::WIDTH_BESIDE.min(640 - 4 - x);
        ([x, (BOTTOM - h).max(4)], w)
    } else {
        ([anchor[2] + 34, anchor[1].clamp(48, (BOTTOM - h).max(48))], crate::compare::WIDTH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::dump::NetItem;

    /// Compare Gear beside the grid (petition 3267): for every cell shown,
    /// and a short and a tall panel, the panel is clear of the grid's frame
    /// and inside the picture, above the bottom rail; the control: the
    /// list's is beside its row as before.
    #[test]
    fn the_comparison_never_covers_the_grid() {
        let g = crate::bags::grid_rect();
        let frame = [g[0] - 8, g[1] - 8, g[2] + 8, g[3] + 8];
        for cell in 0..crate::bags::COLS * crate::bags::ROWS {
            let anchor = crate::bags::cell_rect(cell, 0).unwrap();
            for h in [60, 200] {
                let ([x, y], w) = compare_at(h, anchor, true);
                assert!(x >= frame[2] && x + w <= 640 && y >= 0 && y + h <= 334, "cell {cell}, {h} high: at ({x}, {y}), {w} wide");
            }
        }
        let row = [32, 92, 146, 136];
        assert_eq!(compare_at(100, row, false), ([180, 92], crate::compare::WIDTH), "the control: the list's");
    }

    /// Heirloom petition 4716: a comparison of many stats covered the item's
    /// name at Bags. The text keeps its first rows, clear of the panel, the
    /// stats that change kept first; the control: a short one is left whole
    /// and the text has the more rows.
    #[test]
    fn a_long_comparison_leaves_the_items_name() {
        use crate::compare::{height, Compare, Line, MIN_TEXT_ROWS};
        let of = |n: i64| Compare { index: 0, replaced: vec![1], lines: (0..n).map(|i| Line { stat: i, new: if i % 2 == 0 { 5 } else { 2 }, worn: 2 }).collect(), usable: true, more: 0 };
        let (top, pitch) = (41, 18);
        let (long, rows) = share_column(of(18), top, pitch);
        assert!(COMPARE_BOTTOM - height(&of(18)) < top + pitch, "the case: it covered the name");
        assert!(rows >= MIN_TEXT_ROWS && top + rows * pitch <= COMPARE_BOTTOM - height(&long), "{rows} rows over {} high", height(&long));
        assert!(long.lines.iter().take(9).all(|l| l.diff() != 0), "the changes first: {:?}", long.lines);
        assert!(long.more > 0 && long.lines.len() + long.more == 18, "what is left out is said: {} and {}", long.lines.len(), long.more);
        let (short, more) = share_column(of(3), top, pitch);
        assert_eq!(short, of(3), "the control: whole, in order");
        assert!(more > rows && top + more * pitch <= COMPARE_BOTTOM - height(&short), "{more} rows");
    }

    fn it(wear: i64, p4c: i64, p54: i64, qty: i64) -> NetItem {
        let mut n = NetItem { quantity: qty, equip_slot: -1, quick_slot: -1, ..Default::default() };
        n.item.wear_slot = wear;
        n.item.p4c = p4c;
        n.item.p54 = p54;
        n
    }

    /// The blits at the item list's six row places (32, 48 + 44 k): the
    /// empty slots of the grid, with their alpha.
    #[derive(Default)]
    struct Slots(Vec<f32>);

    impl Layout for Slots {}

    impl Raster for Slots {
        fn blit(&mut self, _: u32, _: u32, at: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, alpha: f32) {
            if at[0] == 32 && (48..48 + 6 * 44).contains(&at[1]) && (at[1] - 48) % 44 == 0 {
                self.0.push(alpha);
            }
        }
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
        fn string_width(&self, s: &[u16]) -> i32 {
            s.len() as i32 * 8
        }
        fn point_size(&self) -> i32 {
            16
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 640, 448]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    /// Destroy asks for every item, in the Yes/No box starting on No, and
    /// only Yes sends 0x003C: a worn item with word 916, a quick-slotted one
    /// with 917 and a NO TRADE one with 918, as the game's `Use` asks
    /// (`VIWndItemMenu::Use`, byte-exact), and any other item with the live
    /// client's 1841 and its name (live 0x01373A24; the table here lacks the
    /// row, so it is `livewords`'). By keys and by the pointer: a click on No
    /// keeps it, on Yes destroys it. The control: the disc's rule, an
    /// ordinary item destroyed with no box, fails it.
    #[test]
    fn destroying_asks_for_every_item() {
        let mut lines = vec![String::new(); 918];
        lines[914] = "Destroy item?".into();
        lines[915] = "Destroy equipped item \"%S\"?".into();
        lines[916] = "Destroy prepared item \"%S\"?".into();
        lines[917] = "Destroy this NO TRADE item?".into();
        let words = vi::strtab::StringTable::parse(lines.join("\n").as_bytes()).unwrap();
        let mut vui = Vui::new(words, Default::default(), Vec::new());
        vui.time = 1_000;
        let named = |name: &str, f: fn(&mut NetItem)| {
            let mut x = it(-1, 2, 0, 1);
            x.item.name = name.into();
            f(&mut x);
            x
        };
        let inv = ItemList {
            p04: 0,
            items: vec![
                named("Rusty Dagger", |_| {}),
                named("Fine Sword", |x| x.equip_slot = 2),
                named("Healing Potion", |x| x.quick_slot = 0),
                named("Quest Token", |x| x.item.no_trade = 1),
            ],
        };
        let words = vui.words.clone();
        let base = [0; 29];
        let info = Info { words: &words, inv: &inv, hp: [0; 4], base: &base, cur: None, class: 0, level: 1, attack_words: &[] };
        let menu = || {
            let mut m = ItemMenu::default();
            m.set_built(build(&inv, [30, 30, 30, 40], &|_| -1, &|_| true));
            m
        };
        let press = |m: &mut ItemMenu, k: i32, out: &mut Vec<ItemOut>| {
            m.key(&vui, &mut crate::pointer::testing::NullRaster, k, true, &inv, &info, false, &mut Vec::new(), out);
        };
        let cases = [(0, "Destroy item \"Rusty Dagger\"?"), (1, "Destroy equipped item \"Fine Sword\"?"), (2, "Destroy prepared item \"Healing Potion\"?"), (3, "Destroy this NO TRADE item?")];
        for (k, text) in cases {
            let mut m = menu();
            let mut out = Vec::new();
            m.use_item(k, 1, &inv, &vui, false, vui.time);
            assert!(m.focus == Focus::MBox, "item {k}: the box first");
            assert_eq!(String::from_utf16_lossy(&m.mbox.text), text);
            // ✕ on No, where the box starts: nothing destroyed
            press(&mut m, 13, &mut out);
            assert!(out.is_empty() && m.focus != Focus::MBox, "item {k}: No keeps it");
            // again, left to Yes and ✕: destroyed
            m.use_item(k, 1, &inv, &vui, false, vui.time);
            press(&mut m, 17, &mut out);
            press(&mut m, 13, &mut out);
            assert_eq!(out, vec![ItemOut::UseItemOn(k, 1)], "item {k}: Yes destroys it");
        }
        // the pointer, on the ordinary item: the box drawn, its two buttons
        // found where a click takes them (Yes left of No), No then Yes
        let mut m = menu();
        m.open(&vui, &crate::pointer::testing::NullRaster);
        m.use_item(0, 1, &inv, &vui, false, vui.time);
        m.draw(&vui, &mut crate::pointer::testing::NullRaster, &info, &mut Vec::new());
        let mut row: Vec<[f32; 2]> = Vec::new();
        for y in (0..448).step_by(2) {
            for x in (0..640).step_by(2) {
                if !m.point([x as f32, y as f32]).is_empty() {
                    row.push([x as f32, y as f32]);
                }
            }
        }
        assert!(!row.is_empty(), "the box's buttons take a pointer");
        let y = row[0][1];
        let on_row: Vec<f32> = row.iter().filter(|p| p[1] == y).map(|p| p[0]).collect();
        let (yes, no) = ([on_row[0], y], [*on_row.last().unwrap(), y]);
        let mut out = Vec::new();
        for k in m.point(no) {
            press(&mut m, k, &mut out);
        }
        assert!(out.is_empty(), "a click on No keeps it");
        m.use_item(0, 1, &inv, &vui, false, vui.time);
        m.draw(&vui, &mut crate::pointer::testing::NullRaster, &info, &mut Vec::new());
        for k in m.point(yes) {
            press(&mut m, k, &mut out);
        }
        assert_eq!(out, vec![ItemOut::UseItemOn(0, 1)], "a click on Yes destroys it");
    }

    /// The inventory opened shows its grid from the first frame on: the
    /// tab's list is focused on the clock it is drawn with (`vui.time`, the
    /// HUD's), whatever clock the session keeps, so its six empty slots are
    /// drawn whole frame after frame. With the focus stamped on another
    /// clock (the DRDP clock, milliseconds from the wall clock at connect)
    /// the list's fade ran from a huge negative time and the slots were
    /// drawn at an alpha far below zero until a tab change (F3
    /// 20261020-204418).
    #[test]
    fn the_grid_is_drawn_from_the_first_frame() {
        let inv = ItemList { p04: 0, items: Vec::new() };
        let mut vui = crate::pointer::testing::vui();
        let words = vui.words.clone();
        let base = [0; 29];
        let info = Info { words: &words, inv: &inv, hp: [0; 4], base: &base, cur: None, class: 0, level: 1, attack_words: &[] };
        let mut m = ItemMenu::default();
        m.set_built(build(&inv, [30, 30, 30, 40], &|_| -1, &|_| true));
        vui.time = 1_000;
        m.open(&vui, &Slots::default());
        assert_eq!(m.menus[0].list.time, vui.time, "focused on the HUD's clock");
        for frame in 1..=3 {
            vui.time = 1_000 + 33 * frame;
            let mut r = Slots::default();
            let mut cues = Vec::new();
            m.draw(&vui, &mut r, &info, &mut cues);
            assert_eq!(r.0.len(), 6, "six empty slots");
            assert!(r.0.iter().all(|&a| a == 1.0), "frame {frame}: the slots drawn whole, {:?}", r.0);
        }
    }

    /// The inventory stays in the start menu's 4:3 picture in a wide window:
    /// a pointer meets its rows and tabs at their places there, as on a 4:3
    /// window (where a wide one had the rows, out at its left side until
    /// 2026-10-23, is off them: the control). Its own left panel, laid over
    /// the start menu's, has the posts drawn again right over it, on a wide
    /// window only.
    #[test]
    fn the_inventory_stays_in_the_picture() {
        use crate::pointer::testing::Wide;
        use crate::startmenu::posts;
        let inv = ItemList { p04: 0, items: vec![it(-1, 2, 0, 1), it(-1, 2, 0, 1)] };
        let words = crate::pointer::testing::vui().words.clone();
        let base = [0; 29];
        let info = Info { words: &words, inv: &inv, hp: [0; 4], base: &base, cur: None, class: 0, level: 1, attack_words: &[] };
        let menu = |side: i32| {
            let mut vui = posts::vui();
            vui.time = 1_000;
            let mut m = ItemMenu::default();
            m.set_built(build(&inv, [30, 30, 30, 40], &|k| 100 + k as i32, &|_| true));
            m.open(&vui, &Wide::new(side));
            vui.time = 1_033;
            let mut r = Wide::new(side);
            m.draw(&vui, &mut r, &info, &mut Vec::new());
            (m, r)
        };
        let row1 = [32.0 + 50.0, 48.0 + 44.0 + 20.0];
        for side in [0, 106] {
            let (mut m, _) = menu(side);
            assert!(m.point([row1[0] - 106.0, row1[1]]).is_empty(), "side {side}: off the list");
            assert_eq!(m.point(row1), vec![crate::pointer::MOVED], "side {side}: row 1");
            // the tabs (the third, two steps right)
            assert_eq!(m.point([110.0 + 240.0, 20.0]), vec![key::RIGHT, key::RIGHT]);
        }
        let ((_, tv), (_, wide)) = (menu(0), menu(106));
        // ended at the start menu's bottom rail's bar
        let below = crate::startmenu::BOTTOM_RAIL + crate::startmenu::RAIL_BAR;
        let want = posts::made_below(Anchor::Frame, crate::startmenu::MIDDLE[0], true, below);
        let panel = wide.2.iter().position(|b| b.1 == [-1, 48]).expect("the left panel");
        assert_eq!(wide.2[panel + 1..panel + 1 + want.len()], want[..], "the posts over the panel");
        let added: Vec<_> = wide.2.iter().filter(|b| !tv.2.contains(b)).copied().collect();
        assert_eq!(added, want, "nothing else; no post on a 4:3 window");
        assert!(wide.2.iter().all(|b| b.0 == Anchor::Middle || b.0 == Anchor::Frame), "nothing at a side");
    }

    #[test]
    fn the_four_menus() {
        let mut worn = it(1, 0, 0, 1);
        worn.equip_slot = 0;
        let inv = ItemList { p04: 0, items: vec![it(-1, 2, 0, 3), worn, it(-1, 5, 0, 1), it(-1, 0, 4, 2), it(-1, 0, 0, 1), it(12, 0, 0, 1)] };
        let (menus, t) = build(&inv, [30, 30, 30, 40], &|k| 100 + k as i32, &|k| k != 5);
        let ids = |m: usize| menus.list[m].entries.iter().filter(|e| e.id >= 0).map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(ids(t[0]), vec![0, 2]);
        assert_eq!(ids(t[1]), vec![1, 5]);
        assert_eq!(ids(t[2]), vec![3]);
        assert_eq!(ids(t[3]), vec![4]);
        assert_eq!(menus.list[t[3]].entries.len(), 40, "the definition's slots, the rest empty");
        let sub = |m: usize, k: usize| menus.list[menus.list[m].entries[k].sub.unwrap()].entries.iter().map(|e| e.word).collect::<Vec<_>>();
        assert_eq!(sub(t[0], 0), vec![120, 122, 433, 200, 281]);
        assert_eq!(sub(t[0], 1), vec![120, 122, 200, 281], "type 5: no quick slot");
        assert_eq!(sub(t[1], 0), vec![154, 122, 433, 200, 281], "worn: unequip");
        assert_eq!(menus.list[t[1]].entries[0].icon2, 138);
        assert_eq!((menus.list[t[1]].entries[1].icon2, sub(t[1], 1)[0]), (140, 121), "unusable");
        assert_eq!(menus.list[t[1]].entries[0].x08, 1, "no hit points: flagged");
        assert_eq!(menus.list[t[0]].entries[0].icon, 100);
        assert_eq!(menus.list[t[0]].entries[0].number, 3);
    }

    /// A pack of 100 misc items (a server that holds 100, `inventory::pack_cap`,
    /// `Play::run_start_menu`'s counts): the Misc tab lists every one; the
    /// control is the definition's 40, which lists the first 40.
    #[test]
    fn a_tab_holds_a_pack_of_a_hundred() {
        let inv = ItemList { p04: 0, items: (0..100).map(|_| it(-1, 0, 0, 1)).collect() };
        let ids = |counts: [i32; 4]| {
            let (menus, t) = build(&inv, counts, &|k| 100 + k as i32, &|_| true);
            menus.list[t[3]].entries.iter().filter(|e| e.id >= 0).map(|e| e.id).collect::<Vec<_>>()
        };
        let counts = crate::inventory::with_caps([100, 100], || [40; 4].map(|c| c.max(crate::inventory::pack_cap() as i32)));
        assert_eq!(ids(counts), (0..100).collect::<Vec<_>>());
        assert_eq!(ids([40; 4]), (0..40).collect::<Vec<_>>(), "the control: the definition's 40");
    }

    /// Words 159 and 160 as the disc has them ("UNUSED"), the rest empty.
    fn gear_vui() -> Vui {
        let mut lines = vec![String::new(); 160];
        lines[158] = "UNUSED".into();
        lines[159] = "UNUSED".into();
        let words = vi::strtab::StringTable::parse(lines.join("\n").as_bytes()).unwrap();
        let mut vui = Vui::new(words, Default::default(), Vec::new());
        vui.time = 1_000;
        vui
    }

    fn gear_view(empty: [bool; 4]) -> crate::gear::View {
        crate::gear::View {
            on: true,
            names: ["Dirk".into(), String::new(), "Pick".into(), String::new(), "bare hands".into()],
            icons: [11, -1, 12, -1, 15],
            badges: [21, -1, -1, -1, -1],
            empty,
        }
    }

    /// SOE's live layout (its `AssignSlot`, `OnKeyDown` and `OnMessage`):
    /// Prepare on a weapon not worn puts it on first (`UseItem(i, 0)`) and
    /// starts the weapon-set mode on the first empty set; up and down pick
    /// 0-3 with sound 9 at the ends; X opens the name editor on the set's
    /// name, titled "NAME CONFIGURATION" where the disc's word 160 is
    /// "UNUSED"; Enter sends the set its name (`RequestGearSet`, 0x0021) and
    /// the menu is back; Escape sends nothing. A weapon already worn is not
    /// put on again, and an item Prepare makes no set of is refused. The
    /// control: without the sets, Prepare on a weapon is the disc's slot 3.
    #[test]
    fn prepare_on_a_weapon_makes_a_weapon_set() {
        let vui = gear_vui();
        let mut worn = it(14, 0, 0, 1);
        worn.equip_slot = 14;
        let inv = ItemList { p04: 0, items: vec![it(12, 0, 0, 1), worn, it(5, 0, 0, 1)] };
        let words = vui.words.clone();
        let base = [0; 29];
        let info = Info { words: &words, inv: &inv, hp: [0; 4], base: &base, cur: None, class: 0, level: 1, attack_words: &[] };
        let mut r = crate::pointer::testing::NullRaster;
        let menu = |gear: Option<crate::gear::View>| {
            let mut m = ItemMenu::default();
            m.set_built(build(&inv, [30, 30, 30, 40], &|_| -1, &|_| true));
            if let Some(g) = gear {
                m.set_gear(g);
            }
            m
        };
        let (mut cues, mut out) = (Vec::new(), Vec::new());
        // the control: the disc's, slot 3 and the quick-slot mode
        let mut m = menu(None);
        m.action(1, 0x0207_0000, 0, &inv, &info, &vui, &mut r, false, &mut cues, &mut out);
        assert!(out.is_empty() && m.focus == Focus::Slots && (m.menu, m.slot) == (-1, 3), "the disc's Prepare");
        // the live layout
        let mut m = menu(Some(gear_view([false, true, false, true])));
        m.action(1, 0x0207_0000, 0, &inv, &info, &vui, &mut r, false, &mut cues, &mut out);
        assert_eq!(out, vec![ItemOut::UseItem(0, 0)], "the sword not worn: put on first");
        assert!(m.focus == Focus::Gear && (m.menu, m.slot) == (-2, 1), "the first empty set, 1");
        let mut press = |m: &mut ItemMenu, k: i32, cues: &mut Vec<i32>, out: &mut Vec<ItemOut>| {
            m.key(&vui, &mut r, k, true, &inv, &info, false, cues, out);
        };
        cues.clear();
        out.clear();
        press(&mut m, 19, &mut cues, &mut out);
        press(&mut m, 19, &mut cues, &mut out);
        assert_eq!((m.slot, cues.as_slice()), (0, &[11, 9][..]), "up to 0, then its end");
        assert_eq!(m.slot_name, "Dirk", "the set's name shown");
        for _ in 0..4 {
            press(&mut m, 20, &mut cues, &mut out);
        }
        assert_eq!((m.slot, cues.last()), (3, Some(&9)), "down to 3, never bare hands");
        press(&mut m, 19, &mut cues, &mut out);
        assert_eq!(m.slot, 2);
        press(&mut m, 13, &mut cues, &mut out);
        assert!(m.focus == Focus::Edit && m.typing() == m.visible, "the name editor");
        assert_eq!(String::from_utf16_lossy(&m.edit.text), "Pick", "on the set's name");
        assert_eq!(String::from_utf16_lossy(&m.edit.title), "NAME CONFIGURATION");
        // Escape: nothing sent, back to the menu
        press(&mut m, 27, &mut cues, &mut out);
        assert!(out.is_empty() && m.focus == Focus::Menu, "cancelled");
        // again, the name typed over: Enter sends it
        m.action(1, 0x0207_0000, 1, &inv, &info, &vui, &mut crate::pointer::testing::NullRaster, false, &mut cues, &mut out);
        assert!(out.is_empty(), "the worn dirk: nothing put on");
        press(&mut m, 13, &mut cues, &mut out);
        for _ in 0..4 {
            press(&mut m, 8, &mut cues, &mut out);
        }
        for c in "Tank".chars() {
            press(&mut m, c as i32, &mut cues, &mut out);
        }
        press(&mut m, 13, &mut cues, &mut out);
        assert_eq!(out, vec![ItemOut::GearSet(1, "Tank".into())], "set 1, the first empty, named");
        assert!(m.focus == Focus::Menu && m.menu >= 0, "back to the menu");
        // a tunic: no set, refused
        out.clear();
        cues.clear();
        m.action(1, 0x0207_0000, 2, &inv, &info, &vui, &mut crate::pointer::testing::NullRaster, false, &mut cues, &mut out);
        assert!(out.is_empty() && m.focus == Focus::Menu && cues == [10], "refused with sound 10");
    }

    /// The live quick slots (its `ChangeSlot`): a gem moves over 2-3 and
    /// anything else over 0-1. The control: the disc's keeps a gem on 2.
    #[test]
    fn the_live_quick_slots_take_gems_on_2_and_3() {
        let vui = gear_vui();
        let inv = ItemList { p04: 0, items: vec![it(-1, 7, 0, 1), it(-1, 2, 0, 1)] };
        let words = vui.words.clone();
        let base = [0; 29];
        let info = Info { words: &words, inv: &inv, hp: [0; 4], base: &base, cur: None, class: 0, level: 1, attack_words: &[] };
        let mut r = crate::pointer::testing::NullRaster;
        for live in [false, true] {
            let mut m = ItemMenu::default();
            m.set_built(build(&inv, [30, 30, 30, 40], &|_| -1, &|_| true));
            if live {
                m.set_gear(gear_view([true; 4]));
            }
            let (mut cues, mut out) = (Vec::new(), Vec::new());
            m.action(0, 0x0207_0000, 0, &inv, &info, &vui, &mut r, false, &mut cues, &mut out);
            assert_eq!(m.slot, 2, "a gem starts on 2");
            cues.clear();
            m.key(&vui, &mut r, 20, true, &inv, &info, false, &mut cues, &mut out);
            m.key(&vui, &mut r, 19, true, &inv, &info, false, &mut cues, &mut out);
            m.key(&vui, &mut r, 19, true, &inv, &info, false, &mut cues, &mut out);
            if live {
                assert_eq!((m.slot, cues.as_slice()), (2, &[11, 11, 9][..]), "live: down to 3, back to 2, not below");
            } else {
                assert_eq!((m.slot, cues.as_slice()), (2, &[9, 9, 9][..]), "the disc's: a gem stays on 2");
            }
            m.key(&vui, &mut r, 13, true, &inv, &info, false, &mut cues, &mut out);
            assert_eq!(out, vec![ItemOut::QuickSlot(0, 2)]);
            // a potion: 0-1 in both
            out.clear();
            cues.clear();
            m.action(0, 0x0207_0000, 1, &inv, &info, &vui, &mut r, false, &mut cues, &mut out);
            m.key(&vui, &mut r, 20, true, &inv, &info, false, &mut cues, &mut out);
            m.key(&vui, &mut r, 20, true, &inv, &info, false, &mut cues, &mut out);
            assert_eq!((m.slot, &cues[1..]), (1, &[11, 9][..]), "live {live}: a potion to 1, not 2");
        }
    }

    #[test]
    fn prepare_can_choose_the_second_item_bar_with_the_pointer_or_controller() {
        let vui = gear_vui();
        let inv = ItemList { p04: 0, items: vec![it(-1, 2, 0, 1)] };
        let info = Info { words: &vui.words, inv: &inv, hp: [0; 4], base: &[0; 29], cur: None, class: 0, level: 1, attack_words: &[] };
        let mut r = crate::pointer::testing::NullRaster;
        let mut menu = ItemMenu::default();
        menu.set_built(build(&inv, [30, 30, 30, 40], &|_| -1, &|_| true));
        menu.set_gear(gear_view([true; 4]));
        menu.set_second_item_slots(Some([None; 4]), &inv);
        let (mut cues, mut out) = (Vec::new(), Vec::new());
        menu.action(0, 0x0207_0000, 0, &inv, &info, &vui, &mut r, false, &mut cues, &mut out);
        menu.draw_slots(&vui, &mut r);
        let second_potion = [592.0, 114.0];
        for key in menu.point(second_potion) {
            menu.key(&vui, &mut r, key, true, &inv, &info, false, &mut cues, &mut out);
        }
        assert_eq!(menu.slot, 5);
        menu.key(&vui, &mut r, key::DOWN, true, &inv, &info, false, &mut cues, &mut out);
        assert_eq!(menu.slot, 5, "a potion cannot be put on a gem slot");
        for key in menu.point(second_potion) {
            menu.key(&vui, &mut r, key, true, &inv, &info, false, &mut cues, &mut out);
        }
        assert_eq!(out, [ItemOut::QuickSlot(0, 5)]);

        out.clear();
        menu.action(0, 0x0207_0000, 0, &inv, &info, &vui, &mut r, false, &mut cues, &mut out);
        menu.key(&vui, &mut r, key::RIGHT, true, &inv, &info, false, &mut cues, &mut out);
        menu.key(&vui, &mut r, key::CROSS, true, &inv, &info, false, &mut cues, &mut out);
        assert_eq!(out, [ItemOut::QuickSlot(0, 4)]);
    }

    /// Records where whole surfaces are blitted (the sets' badges and icons).
    #[derive(Default)]
    struct Whole(Vec<(u32, [i32; 2])>);

    impl Layout for Whole {}

    impl Raster for Whole {
        fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, id: u32, _: u32, at: [i32; 2], _: i32, _: f32) {
            self.0.push((id, at));
        }
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
        fn string_width(&self, s: &[u16]) -> i32 {
            s.len() as i32 * 8
        }
        fn point_size(&self) -> i32 {
            16
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 640, 448]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    /// The weapon-set mode's column (`DrawGearSlots`): each of the five
    /// entries' badge, then its icon, whole, at (528, 68) and 32 apart, bare
    /// hands last; a pointer on a set's row steps to it and on the chosen
    /// one presses X, and the bare hands row takes none.
    #[test]
    fn the_sets_column_is_drawn_and_pointed_at() {
        let vui = gear_vui();
        let mut worn = it(14, 0, 0, 1);
        worn.equip_slot = 14;
        let inv = ItemList { p04: 0, items: vec![worn] };
        let words = vui.words.clone();
        let base = [0; 29];
        let info = Info { words: &words, inv: &inv, hp: [0; 4], base: &base, cur: None, class: 0, level: 1, attack_words: &[] };
        let mut m = ItemMenu::default();
        m.set_built(build(&inv, [30, 30, 30, 40], &|_| -1, &|_| true));
        m.set_gear(gear_view([false; 4]));
        m.open(&vui, &crate::pointer::testing::NullRaster);
        let (mut cues, mut out) = (Vec::new(), Vec::new());
        m.action(1, 0x0207_0000, 0, &inv, &info, &vui, &mut crate::pointer::testing::NullRaster, false, &mut cues, &mut out);
        assert_eq!((m.menu, m.slot), (-2, 0), "every set prepared: the first");
        let mut r = Whole::default();
        m.draw(&vui, &mut r, &info, &mut cues);
        assert_eq!(r.0, vec![(21, [528, 68]), (11, [528, 68]), (12, [528, 132]), (15, [528, 196])], "set 0's badge then icon, set 2's icon, bare hands' icon");
        let row = |k: i32| [540.0, (68 + 32 * k + 10) as f32];
        assert_eq!(m.point(row(2)), vec![key::DOWN, key::DOWN]);
        assert_eq!(m.point(row(0)), vec![key::CROSS]);
        assert!(m.point(row(4)).is_empty(), "bare hands is not a set to name");
    }


    /// Link Item (`itemlink`): with links made, every item's popup has it right
    /// after Inspect, in every tab, and choosing it asks for that item's link
    /// (none while a reply is awaited); a Shift+click finds the item under the
    /// pointer on the tab shown. The control: built without links, no popup has it.
    #[test]
    fn link_item_follows_inspect_where_links_are_made() {
        let vui = crate::pointer::testing::vui();
        let named = |name: &str, wear: i64| {
            let mut x = NetItem::default();
            x.item.name = name.into();
            x.item.wear_slot = wear;
            x
        };
        let inv = ItemList { p04: 0, items: vec![named("Sword", 14), named("Gem", -1)] };
        let (menus, tabs) = build_linked(&inv, [30, 30, 30, 40], &|_| -1, &|_| true, true);
        let mut seen = 0;
        for t in tabs {
            for e in menus.list[t].entries.iter().filter(|e| e.sub.is_some()) {
                let sub = &menus.list[e.sub.unwrap()].entries;
                let k = sub.iter().position(|x| x.msg == 0x2020000).expect("Inspect");
                assert_eq!((sub[k + 1].msg, sub[k + 1].word, sub[k + 1].id), (MSG_LINK_ITEM, crate::wndlist::WORD_LINK_ITEM, e.id));
                seen += 1;
            }
        }
        assert_eq!(seen, 2, "both items, each in its tab");
        let (plain, tabs) = build(&inv, [30, 30, 30, 40], &|_| -1, &|_| true);
        for t in tabs {
            for e in plain.list[t].entries.iter().filter(|e| e.sub.is_some()) {
                assert!(plain.list[e.sub.unwrap()].entries.iter().all(|x| x.msg != MSG_LINK_ITEM), "the control: none");
            }
        }
        let words = vui.words.clone();
        let base = [0; 29];
        let info = Info { words: &words, inv: &inv, hp: [0; 4], base: &base, cur: None, class: 0, level: 1, attack_words: &[] };
        let mut m = ItemMenu::default();
        m.set_built(build_linked(&inv, [30, 30, 30, 40], &|_| -1, &|_| true, true));
        let (mut out, mut cues) = (Vec::new(), Vec::new());
        m.action(1, MSG_LINK_ITEM, 0, &inv, &info, &vui, &mut crate::pointer::testing::NullRaster, false, &mut cues, &mut out);
        assert_eq!(out, vec![ItemOut::Link(0)]);
        out.clear();
        m.action(1, MSG_LINK_ITEM, 0, &inv, &info, &vui, &mut crate::pointer::testing::NullRaster, true, &mut cues, &mut out);
        assert!(out.is_empty(), "a reply awaited: nothing");
        // the rows drawn, a Shift+click's item is found under the pointer
        m.open(&vui, &crate::pointer::testing::NullRaster);
        m.change_tab(1, vui.time, &mut cues);
        m.draw(&vui, &mut crate::pointer::testing::NullRaster, &info, &mut cues);
        let mut found = None;
        'scan: for y in (0..448).step_by(4) {
            for x in (0..640).step_by(4) {
                if let Some(i) = m.item_at([x as f32, y as f32]) {
                    found = Some(i);
                    break 'scan;
                }
            }
        }
        assert_eq!(found, Some(0), "the sword's row, on the Equipment tab");
    }

    /// Inventory Style at Bags (petition 3118): the grid's d-pad, and each
    /// cell's item opening its own tab's popup, so the list's actions go
    /// out as the list sends them: Equip (UseItem), Move (carried, let go on
    /// another cell: SwapItems), Destroy of a stack (the quantity first).
    /// The pointer: a cell selected, used on a second click; the Sort
    /// button turns Bag Sort. The control: at Retail List the same right is
    /// the next tab, the grid untouched.
    #[test]
    fn the_bags_grid_routes_the_lists_actions() {
        crate::settings::testing::reset(false);
        let vui = crate::pointer::testing::vui();
        let mut helm = it(1, 0, 0, 1);
        helm.item.class_mask = -1;
        helm.item.race_mask = -1;
        let inv = ItemList { p04: 0, items: vec![it(-1, 2, 0, 1), helm, it(-1, 0, 0, 5)] };
        let words = vui.words.clone();
        let base = [0; 29];
        let info = Info { words: &words, inv: &inv, hp: [0; 4], base: &base, cur: None, class: 0, level: 1, attack_words: &[] };
        let fresh = || {
            let mut m = ItemMenu::default();
            m.set_built(build(&inv, [40, 40, 40, 40], &|_| -1, &|_| true));
            m.open(&vui, &crate::pointer::testing::NullRaster);
            m.draw(&vui, &mut crate::pointer::testing::NullRaster, &info, &mut Vec::new());
            m
        };
        let press = |m: &mut ItemMenu, k: i32, out: &mut Vec<ItemOut>| {
            for down in [true, false] {
                m.key(&vui, &mut crate::pointer::testing::NullRaster, k, down, &inv, &info, false, &mut Vec::new(), out);
                m.draw(&vui, &mut crate::pointer::testing::NullRaster, &info, &mut Vec::new());
            }
        };
        // the control: the game's list, right is the Equipment tab
        let mut m = fresh();
        let mut out = Vec::new();
        press(&mut m, 18, &mut out);
        assert_eq!((m.menu, m.bag.sel), (1, 0), "Retail List: the next tab");
        let mut o = crate::settings::client();
        o.inventory_bags = true;
        crate::settings::set_client(o);
        // Equip: right to the helm, ✕ its popup (the Equipment tab's), ✕ Equip
        let mut m = fresh();
        press(&mut m, 18, &mut out);
        assert_eq!((m.bag.sel, m.menu), (1, 0), "the grid's next cell");
        press(&mut m, 13, &mut out);
        assert!(m.menus[1].sub.as_ref().is_some_and(|s| s.visible), "the helm's popup is its tab's");
        press(&mut m, 13, &mut out);
        assert_eq!(out, vec![ItemOut::UseItem(1, 0)], "Equip, as the list sends it");
        // Move: the bread's popup (Usable: use, inspect, quick slot, move,
        // destroy), Move carries it; two cells on, ✕ lets it go there
        out.clear();
        press(&mut m, 17, &mut out);
        press(&mut m, 13, &mut out);
        assert!(m.menus[0].sub.as_ref().is_some_and(|s| s.visible));
        for _ in 0..3 {
            press(&mut m, 20, &mut out);
        }
        press(&mut m, 13, &mut out);
        assert_eq!(m.bag.carry, Some(0), "carried");
        press(&mut m, 18, &mut out);
        press(&mut m, 18, &mut out);
        press(&mut m, 13, &mut out);
        assert_eq!((out.clone(), m.bag.carry), (vec![ItemOut::Swap(0, 2)], None), "SwapItems to the ore's place");
        // Destroy on the stack of five (Misc: inspect, move, destroy): the
        // quantity asked first
        out.clear();
        press(&mut m, 13, &mut out);
        assert!(m.menus[3].sub.as_ref().is_some_and(|s| s.visible), "the ore's popup is Misc's");
        press(&mut m, 20, &mut out);
        press(&mut m, 20, &mut out);
        press(&mut m, 13, &mut out);
        assert!(m.focus == Focus::Quantity && out.is_empty(), "how many first");
        // △ on the grid is back to the start menu
        let mut m = fresh();
        press(&mut m, 27, &mut out);
        assert_eq!(out.last(), Some(&ItemOut::Back));
        // the pointer: the helm's cell selected, then used; the Sort button
        let mut m = fresh();
        let r = crate::bags::cell_rect(1, 0).unwrap();
        let mid = [(r[0] + r[2]) as f32 / 2.0, (r[1] + r[3]) as f32 / 2.0];
        assert_eq!(m.point(mid), vec![crate::pointer::MOVED]);
        assert_eq!(m.bag.sel, 1);
        assert_eq!(m.point(mid), vec![key::CROSS], "the selection: used");
        assert_eq!(m.item_at(mid), Some(1), "Shift+click links the cell's item");
        let b = crate::bags::SORT_BUTTON;
        let keys = m.point([(b[0] + b[2]) as f32 / 2.0, (b[1] + b[3]) as f32 / 2.0]);
        assert_eq!(keys, vec![key::SQUARE]);
        out.clear();
        press(&mut m, key::SQUARE, &mut out);
        assert_eq!(crate::settings::bag_sort(), crate::bags::Sort::Slot, "Bag Sort turned and kept");
        // the mouse left over a cell, the pad on another: the pad's item is
        // the one described, till the mouse moves (Live petition 7988)
        let mut m = fresh();
        let draw = |m: &mut ItemMenu| m.draw(&vui, &mut crate::pointer::testing::NullRaster, &info, &mut Vec::new());
        m.hover(Some(mid));
        draw(&mut m);
        assert_eq!((m.bag.sel, m.bag.hover, m.shown_item()), (0, Some(1), m.bag_order[1] as i32), "the control: the mouse's");
        press(&mut m, 18, &mut out);
        press(&mut m, 18, &mut out);
        m.hover(Some(mid));
        draw(&mut m);
        assert_eq!((m.bag.sel, m.bag.hover, m.shown_item()), (2, None, m.bag_order[2] as i32), "the pad's");
        m.hover(Some([mid[0] + 4.0, mid[1]]));
        draw(&mut m);
        assert_eq!((m.bag.hover, m.shown_item()), (Some(1), m.bag_order[1] as i32), "the mouse moved");
        // an [OG] account's: the game's list whatever is kept
        crate::settings::qol::set_off(crate::settings::qol::LOCKED);
        assert!(!m.bags_on());
        crate::settings::qol::set_off(0);
        crate::settings::testing::reset(false);
    }
}
