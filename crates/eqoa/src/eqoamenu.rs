//! The EQOA button of the PC interface (jibrish, 2027-01-01: "add an EQOA button to
//! the PC UI that when clicked has menus for everything, like spells, maps, inventory
//! and so on"), where its Settings button was. The client's own.
//!
//! - The button opens a panel of everything a player opens ([`ENTRIES`]): six tiles,
//!   then four short lists, each with its key. An on/off row turns in place.
//! - Beside it are slots ([`Slots`]), a click away: an entry held, or pulled, comes off
//!   the panel as an icon to drop on one ("press and hold on settings, it gives a button,
//!   they swap it with one of the buttons on it"); one that is in another slot changes
//!   places with it. A right click puts an entry beside the button or takes it away.
//! - A red mark is for mail, training points to spend and players asking to join the
//!   group, on the button and on its entry.
//!
//! What an entry does is `eqoamenuplay`'s. The panel is no window of the game's: play
//! goes on under it, and only its own clicks are its.

use crate::pointer::Hits;
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// The keys' messages (`binds::menu_of`): the panel, and the button and slots themselves.
pub const MSG_PANEL: u32 = 0x7EE0_0001;
pub const MSG_BUTTON: u32 = 0x7EE0_0002;

/// The pictures' ids in the 2D layer (the client's own number space, no DictID).
pub const ICONS_ID: u32 = 0x7EE0_0101;
pub const FACE_ID: u32 = 0x7EE0_0102;
pub const ICONS_PNG: &[u8] = include_bytes!("eqoamenu/icons.png");
pub const FACE_PNG: &[u8] = include_bytes!("eqoamenu/button.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Inventory,
    Abilities,
    Character,
    Quests,
    Map,
    Groups,
    ClassMastery,
    Factions,
    Record,
    Bestiary,
    Mercenaries,
    Mail,
    Friends,
    Guild,
    FindGuild,
    QuickChat,
    Minimap,
    QuestHelper,
    StatWindow,
    DpsMeter,
    MoveHud,
    HideUi,
    Options,
    Controls,
    Macros,
    Support,
    StartMenu,
    Quit,
}

/// An entry as the panel has it; its icon is its place in [`ENTRIES`].
pub struct Row {
    pub entry: Entry,
    /// what the slots' file calls it
    pub id: &'static str,
    pub name: &'static str,
    /// the Controls page's row whose key it shows (`binds::ROWS`)
    pub bind: &'static str,
    pub help: &'static str,
}

const fn row(entry: Entry, id: &'static str, name: &'static str, bind: &'static str, help: &'static str) -> Row {
    Row { entry, id, name, bind, help }
}

pub const ENTRIES: [Row; 28] = [
    row(Entry::Inventory, "inventory", "Inventory", "menu_inventory", "Your bags, gear and coins."),
    row(Entry::Abilities, "abilities", "Abilities", "menu_abilities", "Your spell book. Put spells on your bars here."),
    row(Entry::Character, "character", "Character", "menu_summary", "Your stats, and training points to spend."),
    row(Entry::Quests, "quests", "Quests", "menu_quests", "The quests you are on."),
    row(Entry::Map, "map", "Map", "map", "The world map."),
    row(Entry::Groups, "groups", "Groups", "menu_groups", "Find a group, or list yours."),
    row(Entry::ClassMastery, "mastery", "Class Mastery", "menu_cm", "Spend your class mastery points."),
    row(Entry::Factions, "factions", "Factions", "menu_factions", "Who likes you, and who doesn't."),
    row(Entry::Record, "record", "Combat Record", "", "Your kills and deaths."),
    row(Entry::Bestiary, "bestiary", "Bestiary", "", "The creatures you have fought."),
    row(Entry::Mercenaries, "mercenaries", "Mercenaries", "", "Your mercenaries."),
    row(Entry::Mail, "mail", "Mail", "menu_mail", "Read your mail."),
    row(Entry::Friends, "friends", "Friends", "", "See which friends are on."),
    row(Entry::Guild, "guild", "Guild", "", "Your guild's members."),
    row(Entry::FindGuild, "find_guild", "Find a Guild", "", "Guilds looking for members."),
    row(Entry::QuickChat, "quick_chat", "Quick Chat", "quick_chat", "Say something without typing."),
    row(Entry::Minimap, "minimap", "Minimap", "minimap", "Show or hide the minimap."),
    row(Entry::QuestHelper, "quest_helper", "Quest Helper", "quest_helper", "Quest marks on the map, and the tracker."),
    row(Entry::StatWindow, "stat_window", "Stat Window", "stat_window", "Your stats and resists on the screen."),
    row(Entry::DpsMeter, "dps_meter", "DPS Meter", "", "Your group's damage and healing."),
    row(Entry::MoveHud, "move_hud", "Move HUD", "", "Drag any part of the screen where you want it."),
    row(Entry::HideUi, "hide_ui", "Hide UI", "hide_ui", "Hide everything. The same key shows it."),
    row(Entry::Options, "options", "Options", "settings", "Graphics, sound and everything else."),
    row(Entry::Controls, "controls", "Controls", "controls", "See and change your keys."),
    row(Entry::Macros, "macros", "Macros", "", "Make and change macros."),
    row(Entry::Support, "support", "Support", "", "Report a bug or ask for help."),
    row(Entry::StartMenu, "start_menu", "Start Menu", "start_menu", "The game's own menu."),
    row(Entry::Quit, "quit", "Quit", "", "Leave the world. It asks first."),
];

/// The tiles are the first entries; the lists take the rest in order.
const TILES: usize = 6;
/// Each list's name, width and entries: Display has its switches' room.
const LISTS: [(&str, i32, std::ops::Range<usize>); 4] = [("Character", 112, 6..11), ("Social", 90, 11..16), ("Display", 126, 16..22), ("Game", 110, 22..28)];

impl Entry {
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn row(self) -> &'static Row {
        &ENTRIES[self.index()]
    }
    fn of(i: i32) -> Option<Entry> {
        ENTRIES.get(usize::try_from(i).ok()?).map(|r| r.entry)
    }
    fn named(id: &str) -> Option<Entry> {
        ENTRIES.iter().find(|r| r.id == id).map(|r| r.entry)
    }
}

// ---- the slots ----------------------------------------------------------------

pub const SLOTS: usize = 6;

/// The entries beside the button, left to right, no gap between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots([Option<Entry>; SLOTS]);

impl Default for Slots {
    fn default() -> Self {
        Slots([Some(Entry::Inventory), Some(Entry::Abilities), Some(Entry::Map), None, None, None])
    }
}

impl Slots {
    pub fn iter(&self) -> impl Iterator<Item = Entry> + '_ {
        self.0.iter().flatten().copied()
    }
    pub fn len(&self) -> usize {
        self.iter().count()
    }
    pub fn get(&self, i: usize) -> Option<Entry> {
        self.0.get(i).copied().flatten()
    }
    fn at(&self, e: Entry) -> Option<usize> {
        self.iter().position(|x| x == e)
    }

    /// `e` dropped on slot `i`: it takes the place of what is there, or changes places
    /// with it when it has a slot itself.
    pub fn put(&mut self, i: usize, e: Entry) {
        if i >= self.len() {
            return;
        }
        match self.at(e) {
            Some(j) => self.0.swap(i, j),
            None => self.0[i] = Some(e),
        }
    }

    /// `e` in a slot of its own before the others; false with none free.
    pub fn add(&mut self, e: Entry) -> bool {
        self.remove(e);
        let n = self.len();
        if n == SLOTS {
            return false;
        }
        self.0.copy_within(0..n, 1);
        self.0[0] = Some(e);
        true
    }

    pub fn remove(&mut self, e: Entry) -> bool {
        let Some(i) = self.at(e) else { return false };
        self.0.copy_within(i + 1.., i);
        self.0[SLOTS - 1] = None;
        true
    }

    pub fn to_text(self) -> String {
        self.iter().map(|e| e.row().id).collect::<Vec<_>>().join(",")
    }

    /// An entry this build doesn't know, or said twice, is left out.
    pub fn from_text(s: &str) -> Slots {
        let mut out = Slots([None; SLOTS]);
        for e in s.split(',').filter_map(|id| Entry::named(id.trim())) {
            let n = out.len();
            if n < SLOTS && out.at(e).is_none() {
                out.0[n] = Some(e);
            }
        }
        out
    }
}

// ---- the button and its slots, a piece of the HUD --------------------------------

/// What the HUD draws of it (`hud::HudState`).
#[derive(Clone, Debug, Default)]
pub struct Bar {
    pub slots: Slots,
    /// how many kinds of news there are
    pub news: usize,
    /// the slots with news, and those with an on/off row that is on (bits)
    pub marked: u32,
    pub open: bool,
    /// what is under the pointer
    pub over: Option<Hit>,
    /// an entry is carried: each slot shows that it takes it, and one more if there is room
    pub carrying: bool,
    /// there is room for one more slot
    pub free: bool,
}

/// What a point of it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Button,
    Slot(u8),
    /// the slot more there is while an entry is carried
    Free,
    Entry(Entry),
    /// the panel, off its entries
    Panel,
}

/// The button, right edge at 630 as the Settings button's, and a slot, in the HUD's pixels.
pub const BUTTON: [i32; 4] = [540, 414, 630, 438];
const SLOT: i32 = 22;
const STEP: i32 = SLOT + 2;
const FACE: [i32; 2] = [264, 70];

/// Slot `i` of `n` (the one more is `i` -1).
pub fn slot_rect(i: i32, n: usize) -> [i32; 4] {
    let x = BUTTON[0] - (n as i32 - i) * STEP;
    [x, BUTTON[1] + 1, x + SLOT, BUTTON[1] + 1 + SLOT]
}

/// How many slots there is room for: from `button`'s left edge, as the last frame drew
/// it, to the spell bars when they stand beside it, or to the screen's `left`.
pub fn room(button: [f32; 4], bars: Option<[f32; 4]>, left: f32) -> usize {
    let scale = (button[2] - button[0]) / (BUTTON[2] - BUTTON[0]) as f32;
    let end = bars.filter(|b| b[1] < button[3] && button[1] < b[3] && b[2] <= button[0] + 1.0).map_or(left, |b| b[2].max(left));
    (((button[0] - end) / (STEP as f32 * scale).max(0.1)) as usize).min(SLOTS)
}

pub fn draw_bar(vui: &Vui, r: &mut dyn Raster, b: &Bar) {
    let n = b.slots.len();
    if b.carrying && b.free {
        let a = slot_rect(-1, n);
        frame(vui, r, a, if b.over == Some(Hit::Free) { BRIGHT } else { GOLD });
        vui.fill_rectangle(r, [[a[0] + 2, a[1] + 2], [a[2] - 2, a[3] - 2]], [0.16, 0.14, 0.10, 1.0]);
        let (x, y) = ((a[0] + a[2]) / 2, (a[1] + a[3]) / 2);
        vui.fill_rectangle(r, [[x - 5, y - 1], [x + 5, y + 1]], GOLD);
        vui.fill_rectangle(r, [[x - 1, y - 5], [x + 1, y + 5]], GOLD);
    }
    for (i, e) in b.slots.iter().enumerate() {
        let a = slot_rect(i as i32, n);
        let over = b.over == Some(Hit::Slot(i as u8));
        frame(vui, r, a, if over { BRIGHT } else if b.carrying { GOLD } else { EDGE });
        icon(r, e, [a[0] + 2, a[1] + 2], SLOT - 4);
        if b.marked & 1 << i != 0 {
            mark(vui, r, [a[2] - 2, a[1] + 1], None);
        }
    }
    let face = if b.open { 2 } else { i32::from(b.over == Some(Hit::Button)) };
    let [x, y, x1, y1] = BUTTON;
    r.stretch_blit(FACE_ID, 0, [x, y], [x1 - x, y1 - y], [0, face * FACE[1]], FACE, 3, 1.0);
    if b.news > 0 {
        mark(vui, r, [x1 - 5, y + 1], Some(b.news));
    }
}

/// A small icon: the sheet's second strip, twelve across.
fn icon(r: &mut dyn Raster, e: Entry, at: [i32; 2], size: i32) {
    let i = e.index() as i32;
    r.stretch_blit(ICONS_ID, 0, at, [size, size], [i % 12 * 48 + 1, 97 + i / 12 * 48], [46, 46], 3, 1.0);
}

/// The red mark round `at`, and how many.
fn mark(vui: &Vui, r: &mut dyn Raster, at: [i32; 2], n: Option<usize>) {
    let s = if n.is_some() { 5 } else { 3 };
    let [x, y] = at;
    for (d, c) in [(1, [0.25, 0.02, 0.01, 1.0]), (0, [0.90, 0.17, 0.10, 1.0])] {
        vui.fill_rectangle(r, [[x - s - d + 1, y - s - d], [x + s + d - 1, y + s + d]], c);
        vui.fill_rectangle(r, [[x - s - d, y - s - d + 1], [x + s + d, y + s + d - 1]], c);
    }
    if let Some(n) = n {
        let t = wide(&n.min(9).to_string());
        let w = vui.string_width(r, &t);
        r.draw_string_scaled([x as f32 - w as f32 * 0.3, y as f32 - vui.font_height(r) as f32 * 0.3], [1.0; 4], &t, 0.6);
    }
}

// ---- the panel ------------------------------------------------------------------

/// What the panel shows of the player.
#[derive(Clone, Debug, Default)]
pub struct Sight {
    /// the entries this server and these settings have (bits, by `Entry::index`)
    pub offered: u32,
    /// the on/off rows there are, and those on
    pub switches: u32,
    pub on: u32,
    /// how much news each entry has
    pub news: [u16; ENTRIES.len()],
    /// each one's key
    pub keys: Vec<String>,
    /// the key that hides the button or shows it, written out, and whether it is shown
    pub button_key: String,
    pub button: bool,
    /// what ✕ and △ do, said while the pad has the panel
    pub pad: String,
}

/// An entry or the button under a held mouse button.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    hit: Hit,
    at: [f32; 2],
    since: i64,
    carried: Option<Entry>,
}

/// What a press let go asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Up {
    Nothing,
    /// the button: the panel up or down
    Toggle,
    Use(Entry),
    /// dropped on a slot, or on the one more
    Put(u8, Entry),
    Add(Entry),
}

/// How long an entry is held before it comes off, and how far it is pulled.
const HOLD: i64 = 350;
const PULL: f32 = 5.0;

#[derive(Default)]
pub struct Menu {
    pub open: bool,
    window: Window,
    hits: Hits,
    press: Option<Press>,
    /// the entry the pad is on, none while the mouse has the panel
    pub sel: Option<Entry>,
    /// a line in place of the help, until the pointer is on an entry
    pub note: Option<String>,
}

const PANEL_HIT: i32 = 1000;

impl Menu {
    pub fn close(&mut self) {
        self.open = false;
        self.press = None;
        self.sel = None;
        self.note = None;
        self.hits.clear();
    }

    /// The pad's selection one way over (`dx`, `dy`): the nearest entry there, or where it
    /// is with none; the first press of a panel the mouse opened lights the first entry.
    pub fn step(&mut self, [dx, dy]: [f32; 2]) -> bool {
        let mid = |e: Entry| self.hits.rect_of(e.index() as i32).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]);
        let drawn = || ENTRIES.iter().filter_map(|r| Some((r.entry, mid(r.entry)?)));
        let to = match self.sel.and_then(mid) {
            None => drawn().next(),
            Some(at) => drawn()
                .filter_map(|(e, p)| {
                    let d = [p[0] - at[0], p[1] - at[1]];
                    let (on, off) = (d[0] * dx + d[1] * dy, (d[0] * dy).abs() + (d[1] * dx).abs());
                    (on > 2.0).then_some((e, p, on + off * 3.0))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(e, p, _)| (e, p)),
        };
        let Some((e, _)) = to else { return false };
        self.sel = Some(e);
        true
    }

    pub fn carried(&self) -> Option<Entry> {
        self.press.and_then(|p| p.carried)
    }

    pub fn let_go(&mut self) {
        self.press = None;
    }

    pub fn at(&self, p: [f32; 2]) -> Option<Hit> {
        if !self.open {
            return None;
        }
        self.hits.at(p).map(|i| Entry::of(i).map_or(Hit::Panel, Hit::Entry))
    }

    /// The left button down on `hit`. `slots`: what the slots hold.
    pub fn press(&mut self, hit: Hit, at: [f32; 2], now: i64) {
        self.sel = None;
        self.press = Some(Press { hit, at, since: now, carried: None });
    }

    pub fn pressed(&self) -> bool {
        self.press.is_some()
    }

    /// The pointer at `at` with the button down: held or pulled, the entry comes off.
    pub fn hold(&mut self, at: [f32; 2], now: i64, slots: &Slots) {
        let Some(p) = &mut self.press else { return };
        let entry = match p.hit {
            Hit::Entry(e) => Some(e),
            Hit::Slot(i) => slots.get(i.into()),
            _ => None,
        };
        if p.carried.is_none() && (now - p.since >= HOLD || (at[0] - p.at[0]).abs().max((at[1] - p.at[1]).abs()) >= PULL) {
            p.carried = entry;
        }
    }

    /// The button let go over `hit`.
    pub fn release(&mut self, hit: Option<Hit>, slots: &Slots) -> Up {
        let Some(p) = self.press.take() else { return Up::Nothing };
        if let Some(e) = p.carried {
            return match hit {
                Some(Hit::Slot(i)) if slots.get(i.into()) != Some(e) => Up::Put(i, e),
                Some(Hit::Free) => Up::Add(e),
                // held, and let go where it was: a slow click
                h if h == Some(p.hit) => Up::Use(e),
                _ => Up::Nothing,
            };
        }
        match p.hit {
            h if hit != Some(h) => Up::Nothing,
            Hit::Button => Up::Toggle,
            Hit::Entry(e) => Up::Use(e),
            Hit::Slot(i) => slots.get(i.into()).map_or(Up::Nothing, Up::Use),
            _ => Up::Nothing,
        }
    }

    /// The panel over the button (`button`, as the last frame drew it), or under it when
    /// the button stands in the screen's upper half, and kept on `screen`.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn crate::ui::Layout, s: &Sight, button: Option<[f32; 4]>, screen: [f32; 4], over: Option<Hit>) {
        self.hits.clear();
        if !self.open {
            return;
        }
        let r = &mut crate::ui::TextScale::new(r, SCALE);
        let [left, top, right, bottom] = screen.map(|v| v as i32);
        let b = button.map_or([right - 90, bottom - 8, right - 8, bottom - 8], |b| b.map(|v| v as i32));
        let x0 = (b[2] - WIDTH + 4).clamp(left + 4, (right - 4 - WIDTH).max(left + 4));
        let under = b[1] + b[3] < top + bottom;
        let y0 = if under { b[3] + PLATE_OVER + 6 } else { b[1] - 9 - HEIGHT };
        let y0 = y0.clamp(top + PLATE_OVER, (bottom - 4 - HEIGHT).max(top + PLATE_OVER));
        self.window.init(vui, r, [x0 + WIDTH / 2, 0], WIDTH, 1, 0);
        self.window.size[1] = HEIGHT;
        self.window.center[1] = y0 + HEIGHT / 2;
        self.window.set_title(Some(&wide("EverQuest Online Adventures")));
        self.window.open(true);
        self.window.draw(vui, r);
        let [x0, y0] = self.window.top_left();
        self.hits.push([x0, y0 - PLATE_OVER, x0 + WIDTH, y0 + HEIGHT], PANEL_HIT);
        let inner = WIDTH - 2 * PAD;
        let has = |i: usize| s.offered & 1 << i != 0;
        let over = self.sel.map(Hit::Entry).or(over);
        let lit = |i: usize| over == Some(Hit::Entry(ENTRIES[i].entry));

        let tiles: Vec<usize> = (0..TILES).filter(|&i| has(i)).collect();
        let n = tiles.len().max(1) as i32;
        let w = (inner - (n - 1) * TILE_GAP) / n;
        let y = y0 + HEAD;
        for (k, &i) in tiles.iter().enumerate() {
            let x = x0 + PAD + k as i32 * (w + TILE_GAP);
            let a = [x, y, x + w, y + TILE_H];
            vui.fill_rectangle(r, [[a[0], a[1]], [a[2], a[3]]], if lit(i) { GOLD } else { EDGE });
            vui.fill_rectangle(r, [[a[0] + 1, a[1] + 1], [a[2] - 1, a[3] - 1]], if lit(i) { PICKED } else { PLATE });
            let at = [x + (w - PICTURE) / 2, y + 4];
            vui.fill_rectangle(r, [[at[0] - 1, at[1] - 1], [at[0] + PICTURE + 1, at[1] + PICTURE + 1]], EDGE);
            r.stretch_blit(ICONS_ID, 0, at, [PICTURE, PICTURE], [i as i32 * 96 + 1, 1], [94, 94], 3, 1.0);
            self.say(vui, r, &lang::text(ENTRIES[i].name), [x + 2, y + TILE_H - 8], w - 4, INK, Side::Middle);
            if let Some(key) = s.keys.get(i).filter(|k| !k.is_empty()) {
                let kw = self.window.text_width(vui, r, &wide(key)) + 5;
                let k = [a[2] - 2 - kw, y + 2, a[2] - 2, y + 13];
                vui.fill_rectangle(r, [[k[0], k[1]], [k[2], k[3]]], EDGE);
                vui.fill_rectangle(r, [[k[0] + 1, k[1] + 1], [k[2] - 1, k[3] - 1]], PICKED);
                self.say(vui, r, key, [k[0], y + 8], kw, INK, Side::Middle);
            }
            if s.news[i] > 0 {
                mark(vui, r, [a[0] + 5, a[1] + 5], Some(s.news[i].into()));
            }
            self.hits.push(a, i as i32);
        }

        let y = y + TILE_H + 8;
        let mut x = x0 + PAD;
        for (name, w, range) in &LISTS {
            let w = *w;
            self.say(vui, r, &lang::text(name), [x + 2, y + 6], w - 4, SOFT, Side::Left);
            vui.fill_rectangle(r, [[x, y + 13], [x + w, y + 14]], EDGE);
            for (k, i) in range.clone().filter(|&i| has(i)).enumerate() {
                let y = y + 16 + k as i32 * LINE;
                let a = [x, y, x + w, y + LINE];
                if lit(i) {
                    vui.fill_rectangle(r, [[a[0], a[1]], [a[2], a[3]]], GOLD);
                    vui.fill_rectangle(r, [[a[0] + 1, a[1] + 1], [a[2] - 1, a[3] - 1]], PICKED);
                }
                let mid = y + LINE / 2;
                let mut from = x + 3;
                if s.switches & 1 << i != 0 {
                    let on = s.on & 1 << i != 0;
                    vui.fill_rectangle(r, [[from, mid - 4], [from + 15, mid + 4]], EDGE);
                    vui.fill_rectangle(r, [[from + 1, mid - 3], [from + 14, mid + 3]], if on { GOLD } else { OFF });
                    let knob = from + if on { 8 } else { 2 };
                    vui.fill_rectangle(r, [[knob, mid - 2], [knob + 5, mid + 2]], EDGE);
                    from += 18;
                }
                let mut to = x + w - 3;
                if let Some(key) = s.keys.get(i).filter(|k| !k.is_empty()) {
                    let kw = self.window.text_width(vui, r, &wide(key));
                    self.say(vui, r, key, [to - kw, mid], kw + 2, SOFT, Side::Left);
                    to -= kw + 3;
                }
                if s.news[i] > 0 {
                    mark(vui, r, [to - 5, mid], Some(s.news[i].into()));
                    to -= 13;
                }
                self.say(vui, r, &lang::text(ENTRIES[i].name), [from, mid], to - from, INK, Side::Left);
                self.hits.push(a, i as i32);
            }
            x += w + LIST_GAP;
        }

        let y = y0 + HEIGHT - FOOT;
        vui.fill_rectangle(r, [[x0 + PAD, y], [x0 + WIDTH - PAD, y + 1]], EDGE);
        let line = match (over, &self.note) {
            _ if self.carried().is_some() => lang::text("Drop it on a slot beside the button."),
            (Some(Hit::Entry(e)), _) => lang::text(e.row().help),
            (_, Some(n)) => lang::text(n),
            _ if s.button_key.is_empty() => "".into(),
            _ => lang::text("Drag an entry to a slot, or right-click it."),
        };
        // the button's own key, always there (jibrish, 2027-01-01)
        let mut room = inner - 4;
        if !s.pad.is_empty() || !s.button_key.is_empty() {
            let t = if !s.pad.is_empty() { s.pad.clone() } else { lang::fill(if s.button { "{} hides the button" } else { "{} shows the button" }, &[&s.button_key]) };
            let w = self.window.text_width(vui, r, &wide(&t));
            self.say(vui, r, &t, [x0 + WIDTH - PAD - 2 - w, y + 9], w, INK, Side::Left);
            room -= w + 8;
        }
        self.say(vui, r, &line, [x0 + PAD + 2, y + 9], room, SOFT, Side::Left);
    }

    /// The entry carried, by the pointer.
    pub fn draw_carried(&self, vui: &Vui, r: &mut dyn Raster, at: [f32; 2]) {
        let Some(e) = self.carried() else { return };
        let a = [at[0] as i32 - 12, at[1] as i32 - 12, at[0] as i32 + 12, at[1] as i32 + 12];
        frame(vui, r, a, BRIGHT);
        icon(r, e, [a[0] + 2, a[1] + 2], 20);
    }

    /// One line of words already the player's, its middle at `at`'s height, cut to `w`.
    fn say(&self, vui: &Vui, r: &mut dyn Raster, s: &str, at: [i32; 2], w: i32, c: [f32; 4], side: Side) {
        let mut t = wide(s);
        if self.window.text_width(vui, r, &t) > w {
            let dots = wide("..");
            while !t.is_empty() && self.window.text_width(vui, r, &t) + self.window.text_width(vui, r, &dots) > w {
                t.pop();
            }
            t.extend(dots);
        }
        let x = if side == Side::Middle { at[0] + (w - self.window.text_width(vui, r, &t)) / 2 } else { at[0] };
        lang::plain(|| self.window.draw_text_internal(vui, r, &t, x, at[1], c, 0));
    }

    #[cfg(test)]
    pub fn middle(&self, e: Entry) -> Option<[f32; 2]> {
        self.hits.middle_of(e.index() as i32)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Middle,
}

/// A slot's or the carried icon's edge, two wide.
fn frame(vui: &Vui, r: &mut dyn Raster, a: [i32; 4], c: [f32; 4]) {
    vui.fill_rectangle(r, [[a[0], a[1]], [a[2], a[3]]], [0.08, 0.06, 0.03, 1.0]);
    vui.fill_rectangle(r, [[a[0] + 1, a[1] + 1], [a[2] - 1, a[3] - 1]], c);
}

const SCALE: f32 = 0.7;
const WIDTH: i32 = 498;
const PAD: i32 = 18;
const HEAD: i32 = 24;
const TILE_H: i32 = 62;
const TILE_GAP: i32 = 5;
const PICTURE: i32 = 41;
const LIST_GAP: i32 = 8;
const LINE: i32 = 15;
const FOOT: i32 = 29;
const HEIGHT: i32 = HEAD + TILE_H + 8 + 16 + 6 * LINE + 4 + FOOT;
/// How far the title's plate stands over the window's top.
const PLATE_OVER: i32 = 14;
const INK: [f32; 4] = UI_COLORS[0];
const SOFT: [f32; 4] = [0.27, 0.20, 0.10, 1.0];
const EDGE: [f32; 4] = [0.35, 0.29, 0.20, 1.0];
const PLATE: [f32; 4] = [0.83, 0.78, 0.66, 1.0];
const PICKED: [f32; 4] = [0.95, 0.91, 0.80, 1.0];
const GOLD: [f32; 4] = [0.90, 0.72, 0.30, 1.0];
const BRIGHT: [f32; 4] = [1.0, 0.93, 0.62, 1.0];
const OFF: [f32; 4] = [0.55, 0.50, 0.41, 1.0];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, Said, vui};

    const SCREEN: [f32; 4] = [0.0, 0.0, 640.0, 448.0];
    const AT: [f32; 4] = [551.0, 418.0, 631.0, 440.0];

    fn all() -> Sight {
        Sight { offered: u32::MAX >> 4, ..Default::default() }
    }

    #[test]
    fn every_entry_has_its_own_place_name_and_icon() {
        for (i, r) in ENTRIES.iter().enumerate() {
            assert_eq!(r.entry.index(), i, "{}", r.id);
            assert_eq!(Entry::named(r.id), Some(r.entry));
            assert!(r.bind.is_empty() || crate::binds::row_named(r.bind).is_some(), "{}: no such Controls row", r.id);
        }
        let listed: Vec<usize> = (0..TILES).chain(LISTS.iter().flat_map(|l| l.2.clone())).collect();
        assert_eq!(listed, (0..ENTRIES.len()).collect::<Vec<_>>(), "each entry on the panel once");
        assert!(LISTS.iter().all(|l| l.2.len() <= 6), "a list fits the panel");
        assert_eq!(LISTS.iter().map(|l| l.1).sum::<i32>() + 3 * LIST_GAP, WIDTH - 2 * PAD, "and they fill it");
        let p = crate::texpack::read_png(ICONS_PNG).unwrap();
        assert_eq!((p.width, p.height), (576, 240));
        let f = crate::texpack::read_png(FACE_PNG).unwrap();
        assert_eq!((f.width as i32, f.height as i32), (FACE[0], 3 * FACE[1]));
    }

    #[test]
    fn slots_swap_take_and_are_kept() {
        let mut s = Slots::default();
        s.put(0, Entry::Options);
        assert_eq!(s.to_text(), "options,abilities,map", "it takes the place of what was there");
        s.put(0, Entry::Map);
        assert_eq!(s.to_text(), "map,abilities,options", "one with a slot changes places");
        s.put(5, Entry::Quit);
        assert_eq!(s.to_text(), "map,abilities,options", "no such slot");
        assert!(s.add(Entry::Mail) && s.remove(Entry::Abilities) && !s.remove(Entry::Abilities));
        assert_eq!(s.to_text(), "mail,map,options");
        assert_eq!(Slots::from_text(&s.to_text()), s);
        assert_eq!(Slots::from_text("map, nonsense,map,quit").to_text(), "map,quit");
        assert_eq!(Slots::from_text("").len(), 0, "all taken away is kept too");
        for e in [Entry::Quit, Entry::Guild, Entry::Friends] {
            assert!(s.add(e));
        }
        assert!(!s.add(Entry::Controls), "six is the most");
        assert_eq!(s.len(), SLOTS);
    }

    #[test]
    fn every_entry_answers_where_it_is_drawn_on_every_screen() {
        for (screen, at) in [(SCREEN, AT), ([-79.0, 0.0, 719.0, 448.0], [630.0, 418.0, 710.0, 440.0]), (SCREEN, [4.0, 4.0, 84.0, 28.0]), ([0.0, -120.0, 640.0, 568.0], [551.0, 538.0, 631.0, 560.0])] {
            let mut m = Menu { open: true, ..Default::default() };
            m.draw(&vui(), &mut NullRaster, &all(), Some(at), screen, None);
            for r in &ENTRIES {
                let p = m.middle(r.entry).unwrap();
                assert_eq!(m.at(p), Some(Hit::Entry(r.entry)), "{} at {at:?}", r.id);
                assert!(screen[0] < p[0] && p[0] < screen[2] && screen[1] < p[1] && p[1] < screen[3], "{} off the screen", r.id);
                assert!(!(at[0] <= p[0] && p[0] <= at[2] && at[1] <= p[1] && p[1] <= at[3]), "{} over the button", r.id);
            }
            m.close();
            assert_eq!(m.at([400.0, 300.0]), None, "down, it takes nothing");
        }
    }

    #[test]
    fn what_a_server_has_not_is_left_out() {
        let mut m = Menu { open: true, ..Default::default() };
        let mut s = all();
        s.offered &= !(1 << Entry::Bestiary.index() | 1 << Entry::Groups.index());
        let mut said = Said::default();
        m.draw(&vui(), &mut said, &s, Some(AT), SCREEN, None);
        assert!(m.middle(Entry::Bestiary).is_none() && m.middle(Entry::Groups).is_none() && m.middle(Entry::Mercenaries).is_some());
        assert!(!said.0.iter().any(|t| t.contains("Bestiary")));
        assert!(!said.0.iter().any(|t| t.contains("the button")), "no key on it, no word of it");
        for (button, line) in [(true, "Alt+B hides the button"), (false, "Alt+B shows the button")] {
            (s.button_key, s.button) = ("Alt+B".into(), button);
            let mut said = Said::default();
            m.draw(&vui(), &mut said, &s, Some(AT), SCREEN, None);
            assert!(said.0.iter().any(|t| t == line), "{line}: {:?}", said.0);
        }
    }

    #[test]
    fn a_click_uses_a_hold_or_a_pull_carries() {
        let s = Slots::default();
        let (opt, at) = (Hit::Entry(Entry::Options), [300.0, 300.0]);
        let mut m = Menu { open: true, ..Default::default() };
        m.press(opt, at, 0);
        m.hold([302.0, 301.0], 200, &s);
        assert_eq!((m.carried(), m.release(Some(opt), &s)), (None, Up::Use(Entry::Options)), "a click");
        m.press(opt, at, 0);
        m.hold(at, HOLD, &s);
        assert_eq!(m.carried(), Some(Entry::Options), "held, it comes off");
        assert_eq!(m.release(Some(Hit::Slot(1)), &s), Up::Put(1, Entry::Options));
        m.press(opt, at, 0);
        m.hold([320.0, 300.0], 30, &s);
        assert_eq!(m.release(Some(Hit::Free), &s), Up::Add(Entry::Options), "pulled, at once");
        m.press(opt, at, 0);
        m.hold([320.0, 300.0], 30, &s);
        assert_eq!(m.release(None, &s), Up::Nothing, "dropped on the world: as it was");
        m.press(Hit::Slot(2), at, 0);
        m.hold([320.0, 300.0], 30, &s);
        assert_eq!(m.release(Some(Hit::Slot(0)), &s), Up::Put(0, Entry::Map), "a slot's to another");
        m.press(Hit::Button, at, 0);
        m.hold([320.0, 300.0], 900, &s);
        assert_eq!((m.carried(), m.release(Some(Hit::Button), &s)), (None, Up::Toggle), "the button itself stays");
        m.press(opt, at, 0);
        assert_eq!(m.release(Some(Hit::Panel), &s), Up::Nothing, "let go off it");
    }

    #[test]
    fn slots_stop_at_the_spell_bars() {
        // the 4:3 screen's measured pieces (`hudlayout`'s test), the button 0.85 of its size
        let b = [554.5, 418.0, 631.0, 438.0];
        assert_eq!(room(b, Some([175.5, 346.4, 464.5, 445.0]), 0.0), 4);
        assert_eq!(room(b, Some([175.5, 100.0, 464.5, 200.0]), 0.0), SLOTS, "bars moved away");
        assert_eq!(room([20.0, 418.0, 96.5, 438.0], None, 0.0), 0);
    }
}
