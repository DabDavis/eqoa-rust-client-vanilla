//! The HUD's quick menus: `VIWndHUDMenu` (CLIENT `viwndhudmenu.cpp`) and how
//! `VIWndGame` builds and switches them (`UpdateQuickBars`,
//! `BuildAbilityMenu0/1`, `BuildQuickMenu`, the d-pad's left and right).
//!
//! Menu 0 holds the abilities on slots 0-4 and, packed after them, the ones
//! on 252-255; menu 1 (the second bar, when the expansion mask has bit 1)
//! slots 5-9; menu 2 the inventory's four quick slots. One is up at a time,
//! a carousel with the selection at its head; using an entry sends what its
//! message says: 0x8060000 an ability (`Send0032`), 0x2030000 an item.
//!
//! SOE's final live client (`gear`: a server that keeps weapon sets) adds menu
//! 3, the four sets and bare hands (`BuildGearMenu` 0x01359FD0, drawn by its
//! own `DrawGear` 0x0136A888), round the carousel after the items; its item
//! menu shows only potions and gems (`SetQuickMenuItem` 0x01359E60) and its
//! slots' icons are a gem's on 3 too (`sSlotIcons` 0x013FBA30, {5, 5, 3, 3}).
//!
//! The client's own beyond them (the Extended page's Ability Bars, with the
//! second bar there): menus 4 and 5, bars 3 and 4, the abilities on slots
//! 10-14 and 15-19, built and drawn as menu 1 is and reached round the
//! carousel after it, the items and the sets still after them. The game
//! sends a slot as it is (0x0033 puts an ability on one, 0x0032 uses what is
//! on one) and CLIENT shows only 0-9 and 252-255, so what is on 10-19 is the
//! server's to keep: a server that keeps any slot (go-eqoa-server does)
//! needs no change for them.
//!
//! Stacked Spell Bars (Extended > UI > HUD, a player's ticket 1913, "move your
//! spellbars vertically, and nest them x2 evenly above the chat box stacked on
//! top of each other. Scale them down about 5% and remove the pop up horizontal
//! box on the current bar that tells you what the spell is. This should be for
//! PC players"): the client's own, on a computer (the keyboard and the mouse;
//! a controller's or a touch screen's play keeps the carousel). The first bar
//! (menu 0, its packed 252-255 too) and the second (menu 1) are drawn as two
//! rows of their slots' frames, the first over the second, just above the
//! chat box's full height, a piece of their own to move (`draw_stacked`,
//! `Piece::SpellBars`; with the chat box's, `Piece::Chat`, until petition 5229),
//! at 95% (`STACKED_SCALE`), with no title bar: no name pops up. A click on a
//! slot uses it, a right click turns its auto (`stacked_at`), and each slot
//! of both can be given a key on the Controls page (`binds::bar_slot`,
//! `slot_entry`). The arrows and E still walk and use the bar up, its
//! selection outlined: stacked, the bars lie across, so left and right walk
//! along the bar up and up and down go to the bar above and below, round the
//! carousel's order (`HudMenus::key`; a player's petition 2457: "since the
//! bars are now horizontal, it would make much more sense that left/right on
//! the dpad would cycle through the same bar's 5 icons and up/down would go
//! to the next"), the d-pad's and the arrows' alike. Played with a controller
//! (`HudMenus::named`: the last input no key, mouse or finger), the name of
//! what the selection holds shows over the bars while the bar is lit, as the
//! carousel's title bar shows it (`draw_name`; the same petition: "can we
//! still see the name of the spell/item the cursor is over when using the
//! dpad?"); on the keyboard and the mouse, none, as ticket 1913 asked.
//!
//! With Ability Bars at 3 or 4 (the server owner, 2026-11-18: "When players
//! turn on 4 they need to be able to stack 4 spell bars, or 2 columns of 2,
//! side by side"), bars 3 and 4 (menus 4 and 5) are stacked too, as Spell Bar
//! Layout has them (`Layout`, `stacked_grid`): Stacked, one column, bar 1 on
//! top and the last bar on the chat box; 2 Columns, bars 1 and 2 at the left
//! and bars 3 and 4 beside them, bar 3 level with bar 1. Their slots take
//! keys as the first two bars' do (`BAR_MENUS`), and the whole block is one
//! piece to move (`Piece::SpellBars`): every cell's frame is drawn, at Spell
//! Bar Opacity 0 unseen, so the piece is the whole block wherever its
//! abilities are.
//!
//! The Utility Bars (the server owner, 2026-11-18: "the player also needs the
//! utility bars in this fashion. They can go in the upper left, side by side
//! vertical, or down below and the player decides. They need to be able to
//! free move these in freemove mode like the others but otherwise work the
//! same way"): while the spell bars are stacked the carousel is not drawn, and
//! with it went the item quick slots (menu 2) and the weapon sets (menu 3).
//! They are drawn as bars of the stacked bars' cells (`draw_utility`), as
//! Utility Bar Layout has them (`UtilityLayout`): Upper Left, a column a bar
//! side by side; Below, a row a bar on the chat box, the spell bars standing
//! on them (`utility_height`). A piece of their own to move
//! (`Piece::UtilityBars`); a click on a cell uses it (`point_utility`), and
//! each slot can be given a key on the Controls page (`ITEMS_BAR`,
//! `SETS_BAR`, `key_menu`), stacked or not.

use crate::macroicon::Plate;
use crate::gear::Gear;
use crate::ui::Vui;
use net::dump::{Ability, ItemList};
use std::collections::BTreeMap;
use vi::ui::{Raster, TextScroll};

/// `VIMenuEntry`, the fields the HUD menus use.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub icon2: i32,
    /// Server-supplied UI.CSF gem back; -1 or 0 means none.
    pub icon_back: i64,
    /// 61: the ability is locked out (the badge)
    pub x08: i32,
    pub msg: u32,
    pub id: i64,
    /// An item quick slot's item's own icon (`VIClient::ItemIcon`, an
    /// ITEMICON.ESF banner's DictID; `set_item_art`), drawn in the slot's
    /// place with Extended's Item Slot Icons at Item (petitions 2926, 2928);
    /// -1 for none.
    pub art: i32,
    /// The count drawn in the slot's corner with Extended's Bar Counts
    /// (`barcounts`, Heirloom petition 4928): an item quick slot's item in
    /// the pack, a ranged weapon set's ammunition; -1 none.
    pub count: i64,
}

impl Default for Entry {
    fn default() -> Self {
        Entry { icon2: -1, icon_back: -1, x08: -1, msg: 0, id: 0, art: -1, count: -1 }
    }
}

impl Entry {
    /// Whether a key on it uses something. An item's entry has no icon of its
    /// own (the stack draws the slot's), nor a macro gem's (`macrogems`: its
    /// plate is drawn); of the others one without is not to be used, as a
    /// weapon set whose weapon is no longer in the pack.
    pub fn usable(&self) -> bool {
        self.msg != 0 && self.id >= 0 && (self.icon2 != -1 || matches!(self.msg, 0x2030000 | crate::itemquickbar::USE | crate::macrogems::MSG))
    }

    fn spell(a: &Ability) -> Self {
        Self { icon2: a.icon_front as i32, icon_back: a.icon_back, x08: if a.lockout > 0 { 61 } else { -1 }, msg: 0x8060000, id: a.id, art: -1, count: -1 }
    }
}

/// An item's banner (ITEMICON.ESF's, `wndlist::draw_icon`'s 114 by 44: the
/// item drawn in its middle on a grey plate) as a quick slot shows it: the
/// middle, where the item is (texels x, y, w, h: a potion, gem or stone
/// whole in it), drawn `ART_SIZE` big (frame pixels, before a bar's scale):
/// near square, about a spell icon's 22 (Heirloom petition 2956: "the new
/// icons are a bit too wide and a bit too short for the native ability
/// bar", a 60 by 40 middle drawn 30 by 20). The crop's shape is the size's,
/// so the item is not stretched. Centred where the disc's items stand, 54
/// across (their middles over all 379 icons, measured; not the banner's 57),
/// their whole height (4 to 40), 55 across (27 to 82: a potion's whole
/// width, the widest of what goes on a quick slot; a long weapon's ends cut),
/// drawn 32 by 23 (Graga's again, "truncated on the left side ... weren't
/// increased in height": the 44 by 40 crop centred at 57 cut a potion's cork
/// and bulb, 22 high).
pub const ART_CROP: [i32; 4] = [27, 2, 55, 40];
pub const ART_SIZE: [i32; 2] = [32, 23];

/// Draws item art `id` (`ART_CROP`) `size` big with its middle at `mid`, at
/// `alpha`. False when the raster has no such surface (the slot's own icon
/// is drawn instead).
fn draw_art(r: &mut dyn Raster, id: i32, mid: [i32; 2], size: [i32; 2], alpha: f32) -> bool {
    if id == -1 || !r.has(id as u32) {
        return false;
    }
    let [x, y, w, h] = ART_CROP;
    r.stretch_blit(id as u32, 0, [mid[0] - size[0] / 2, mid[1] - size[1] / 2], size, [x, y], [w, h], 3, alpha);
    true
}

/// `VIMenuDef`
#[derive(Clone, Debug)]
pub struct MenuDef {
    pub count: i32,
    pub entries: Vec<Entry>,
}

/// The slot icons of the stacked menu (`sSlotIcons`): the disc's, a weapon's
/// on 3, and the live client's, a gem's there too.
pub const SLOT_ICONS: [i32; 4] = [5, 5, 3, 2];
pub const SLOT_ICONS_LIVE: [i32; 4] = [5, 5, 3, 3];

/// The menus: the game's three (bars 1 and 2, the items), the live client's
/// weapon sets, and the client's bars 3 and 4 and optional second item bar.
pub const MENUS: usize = 7;
/// The items' menu, the one drawn as a stack.
const ITEMS: usize = 2;
/// The weapon sets' menu (`m_hud[3]`).
const GEAR: usize = 3;
const SECOND_ITEMS: usize = 6;
/// The ability bars in order, then the item bars, then the sets.
const ORDER: [usize; MENUS] = [0, 1, 4, 5, ITEMS, SECOND_ITEMS, GEAR];
/// The most bars the client shows (the Extended page's Ability Bars).
pub const MAX_BARS: i32 = 4;
/// Each ability bar's menu, by the bar (from 0): the game's two, then the
/// client's bars 3 and 4.
pub const BAR_MENUS: [usize; MAX_BARS as usize] = [0, 1, 4, 5];

/// The first slot of the bar menu `k` shows, five from it: menu 1's 5, and
/// the client's bars 3 and 4 (menus 4 and 5) 10 and 15 (menu 0 is built as
/// the game builds it).
fn first_slot(k: usize) -> i64 {
    if k == 1 { 5 } else { (k as i64 - 2) * 5 }
}

/// What the carousel holds besides the first bar and the items: the ability
/// bars (one; the game's two with the expansion mask's bit 1; up to
/// `MAX_BARS` with the Extended page's Ability Bars) and the weapon sets (a
/// server that keeps them, `gear::Gear::on`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    pub abilities: i32,
    pub gear: bool,
    pub second_item_bar: bool,
}

impl Default for Bars {
    fn default() -> Self {
        Bars { abilities: 1, gear: false, second_item_bar: false }
    }
}

/// Whether menu `k` is in the carousel: the first bar and the items always,
/// the other bars with as many, the sets with theirs.
fn shown(k: usize, bars: Bars) -> bool {
    match k {
        0 | ITEMS => true,
        1 => bars.abilities >= 2,
        GEAR => bars.gear,
        SECOND_ITEMS => bars.second_item_bar,
        _ => bars.abilities >= k as i32 - 1,
    }
}

/// A key for the menus, as `VIWndHUDMenu::OnKeyDown` and `VIWndGame`'s
/// pad keys take them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// W / pad up (138): the selection up
    Up,
    /// S / pad down (139)
    Down,
    /// D / pad right (137): `VIWndGame::Interact`'s cycle
    Right,
    /// A / pad left (136): the other way
    Left,
    /// E / X (135): use the selection
    Use,
}

/// Stacked Spell Bars' scale (ticket 1913: "scale them down about 5%").
pub const STACKED_SCALE: f32 = 0.95;

fn stacked_px(v: i32) -> i32 {
    (v as f32 * STACKED_SCALE).round() as i32
}

fn draw_stacked_icon(vui: &Vui, r: &mut dyn Raster, e: Entry, [x, y]: [i32; 2], pc: bool) -> [i32; 2] {
    let s = stacked_px;
    let mut icon = [x + s(7), y + s(2)];
    let mut icon_size = [s(22), s(22)];
    // Fit the spell book's gem background and pictogram into a PC cell.
    if pc && matches!(e.msg, 0x8060000 | crate::macrogems::MSG) && e.icon2 != -1 && e.icon_back != -1 && e.icon_back != 0 && r.has(e.icon_back as u32) {
        let at = [x + 1, y + 2];
        let size = [s(CELL[0]) - 2, s(CELL[1]) - 4];
        r.stretch_blit(e.icon_back as u32, 0, at, size, [0, 0], [46, 34], 3, 1.0);
        icon = [at[0] + 13 * size[0] / 46, at[1] + 6 * size[1] / 34];
        icon_size = [22 * size[0] / 46, 22 * size[1] / 34];
    }
    if e.icon2 != -1 {
        r.stretch_blit(e.icon2 as u32, 0, icon, icon_size, [0, 0], [22, 22], 3, 1.0);
    }
    if e.x08 == 61 {
        let badge = vui.entry(61);
        r.stretch_blit(vui.entry_id(&badge), 0, [x + s(5), y], [s(26), s(26)], badge.uv0, [26, 26], 3, 0.5);
    }
    icon
}

pub(crate) fn draw_cursor_gem(vui: &Vui, r: &mut dyn Raster, a: &Ability, p: [f32; 2], screen: [f32; 4]) {
    let origin = |axis| {
        let length = stacked_px(CELL[axis]) as f32;
        let p = p[axis];
        let after = p + 8.0;
        (if after + length <= screen[axis + 2] { after } else { p - 8.0 - length }) as i32
    };
    draw_stacked_icon(vui, r, Entry::spell(a), [origin(0), origin(1)], true);
}

/// A macro gem held on a computer (`macrogems`): drawn by the pointer as a
/// carried spell gem is (`draw_cursor_gem`).
pub(crate) fn draw_cursor_macro(vui: &Vui, r: &mut dyn Raster, plate: &Plate, p: [f32; 2], screen: [f32; 4]) {
    let size = [stacked_px(CELL[0]), stacked_px(CELL[1])];
    let origin = |axis: usize| {
        let length = size[axis] as f32;
        let after = p[axis] + 8.0;
        (if after + length <= screen[axis + 2] { after } else { p[axis] - 8.0 - length }) as i32
    };
    draw_stacked_icon(vui, r, macro_entry(0, plate.icon), [origin(0), origin(1)], true);
    draw_macro_gem(r, [origin(0) + 2, origin(1) + 2, size[0] - 4, size[1] - 4], plate, 1.0, false);
}

/// A macro gem's entry on `slot`: its picture's, if it has one, drawn as an
/// ability's is.
fn macro_entry(slot: i64, icon: usize) -> Entry {
    let (icon2, icon_back) = crate::macroicon::picture(icon).unwrap_or((-1, -1));
    Entry { msg: crate::macrogems::MSG, id: slot, icon2, icon_back: icon_back.into(), ..Entry::default() }
}

/// A slot's cell in the carousel's list, frame pixels (`row_at`'s: 36 across
/// from its frame's left, its rows 31 apart), which the stacked bars scale.
const CELL: [i32; 2] = [36, 31];

/// A key label's shadow at `scale` of the font, frame pixels down and right.
fn shortcut_shadow(scale: f32) -> f32 {
    (2.0 * scale).max(1.0)
}

/// A slot's key label at the cell's top right: where, its scale of the font
/// and the text. It and its shadow stay in the cell's top half, off the icon,
/// at no more than `most` of the font (Hotkey Label Size %, petition 2945).
/// The whole name shrinks to the cell's width ("Shift+1"); one that would be
/// under `HOTKEY_LABEL_MIN` is written short ("C+S+1", "M4"), then without
/// its pluses ("CAS1"), and only one too long even so loses its end.
fn shortcut_label(r: &dyn Raster, cell: [i32; 4], key: &str, most: f32) -> Option<([f32; 2], f32, Vec<u16>)> {
    let (width, font) = ((cell[2] - cell[0] - 5) as f32, r.point_size() as f32);
    // under the cell's top line; the shadow is a pixel, or two of the font's
    let room = (cell[3] - cell[1]) as f32 / 2.0 - 1.0;
    if width <= 0.0 || font <= 0.0 || room <= 1.0 {
        return None;
    }
    let tall = most.min((room - 1.0) / font).min(room / (font + 2.0));
    let least = tall.min(f32::from(crate::settings::HOTKEY_LABEL_MIN) / 100.0);
    let place = |scale: f32, s: Vec<u16>| ([cell[2] as f32 - 3.0 - r.string_width(&s) as f32 * scale, cell[1] as f32 + 1.0], scale, s);
    let short = crate::binds::display_short(key, "");
    for name in [&crate::binds::display(key), &crate::binds::display_short(key, "+"), &short] {
        let s = crate::ui::wide(name);
        let w = r.string_width(&s) as f32;
        if w < 0.0 {
            return None;
        }
        if w * least <= width {
            return Some(place(tall.min(width / w.max(1.0)), s));
        }
    }
    let mut chars: Vec<char> = short.chars().collect();
    loop {
        chars.pop()?;
        let s = crate::ui::wide(&format!("{}..", chars.iter().collect::<String>()));
        if r.string_width(&s) as f32 * least <= width {
            return Some(place(least, s));
        }
    }
}

/// How far the stacked bars stand above the chat box's window top, frame pixels:
/// its panel is drawn 10 inside it, so they stand 2 above the panel.
const STACKED_GAP: i32 = -8;

/// The space between the stacked bars' two columns (Spell Bar Layout's 2
/// Columns), frame pixels before `STACKED_SCALE`.
const COLUMN_GAP: i32 = 6;

/// The keys' bars (`binds::bar_slot`) past the ability bars: the item quick
/// slots' (`items_slot1`..4) and the weapon sets' (`sets_slot1`..5).
pub const ITEMS_BAR: usize = 4;
pub const SETS_BAR: usize = 5;
/// The two PC-only rows for server-confirmed equipped slots 20–39.
pub const PC_ACTION_BAR: usize = 6;
pub const SECOND_ITEMS_BAR: usize = 8;

/// The menu a key's bar reads (`binds::bar_slot`): the ability bars'
/// (`BAR_MENUS`), then the items' and the weapon sets'.
pub fn key_menu(bar: usize) -> Option<usize> {
    match bar {
        b if b < BAR_MENUS.len() => Some(BAR_MENUS[b]),
        ITEMS_BAR => Some(ITEMS),
        SECOND_ITEMS_BAR => Some(SECOND_ITEMS),
        SETS_BAR => Some(GEAR),
        _ => None,
    }
}

/// Utility Bar Layout (Extended > HUD Layout; the server owner, 2026-11-18:
/// "the player also needs the utility bars in this fashion. They can go in
/// the upper left, side by side vertical, or down below and the player
/// decides"): where the Utility Bars (the item quick slots, and the weapon
/// sets on a server that keeps them) stand while the spell bars are stacked
/// (`HudMenus::draw_utility`), each a piece of its own to move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UtilityLayout {
    /// a column a bar, side by side, at the screen's upper left
    /// (`UPPER_LEFT_AT`, clear of the character's frame, the effects and
    /// the group's bars)
    #[default]
    UpperLeft,
    /// a row a bar, the items over the sets, standing on the chat box with
    /// the spell bars standing on them
    Below,
}

impl UtilityLayout {
    /// The Extended row's word.
    pub fn name(self) -> &'static str {
        match self {
            UtilityLayout::UpperLeft => "Upper Left",
            UtilityLayout::Below => "Below",
        }
    }

    /// The other layout (the row turned either way).
    pub fn other(self) -> UtilityLayout {
        match self {
            UtilityLayout::UpperLeft => UtilityLayout::Below,
            UtilityLayout::Below => UtilityLayout::UpperLeft,
        }
    }

    /// As `client.opt` keeps it (`settings`).
    pub fn opt(self) -> &'static str {
        match self {
            UtilityLayout::UpperLeft => "upper_left",
            UtilityLayout::Below => "below",
        }
    }

    /// From `client.opt`'s word.
    pub fn from_opt(s: &str) -> Option<UtilityLayout> {
        match s {
            "upper_left" => Some(UtilityLayout::UpperLeft),
            "below" => Some(UtilityLayout::Below),
            _ => None,
        }
    }
}

/// Upper Left's top left, frame pixels (anchored at the screen's left and
/// top): right of the group's bars (from x 20, about 180 wide) and under the
/// effects' strip and the buff window (from (143, 15)).
pub const UPPER_LEFT_AT: [i32; 2] = [206, 120];

/// Spell Bar Layout (Extended > HUD Layout; the server owner, 2026-11-18):
/// how the stacked bars stand once Ability Bars shows more than two
/// (`stacked_grid`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// one column: bar 1 on top, the last bar on the chat box
    #[default]
    Stacked,
    /// columns of two side by side: bars 1 and 2 at the left, bars 3 and 4
    /// at their right, bar 3 level with bar 1
    Columns,
}

impl Layout {
    /// The Extended row's word.
    pub fn name(self) -> &'static str {
        match self {
            Layout::Stacked => "Stacked",
            Layout::Columns => "2 Columns",
        }
    }

    /// The other layout (the row turned either way).
    pub fn other(self) -> Layout {
        match self {
            Layout::Stacked => Layout::Columns,
            Layout::Columns => Layout::Stacked,
        }
    }

    /// As `client.opt` keeps it (`settings`).
    pub fn opt(self) -> &'static str {
        match self {
            Layout::Stacked => "stacked",
            Layout::Columns => "columns",
        }
    }

    /// From `client.opt`'s word.
    pub fn from_opt(s: &str) -> Option<Layout> {
        match s {
            "stacked" => Some(Layout::Stacked),
            "columns" => Some(Layout::Columns),
            _ => None,
        }
    }
}

/// Where each bar shown stands in the stacked block: (its menu, its column,
/// its row in the column from the top), and how many rows a column holds.
/// Stacked: one column of every bar; 2 Columns: columns of two, bar n in
/// column n / 2 (one bar or two stay one column).
fn stacked_grid(bars: Bars, layout: Layout) -> (Vec<(usize, usize, usize)>, usize) {
    let n = bars.abilities.clamp(1, MAX_BARS) as usize;
    let per = match layout {
        Layout::Stacked => n,
        Layout::Columns => n.min(2),
    };
    (BAR_MENUS[..n].iter().enumerate().map(|(b, &menu)| (menu, b / per, b % per)).collect(), per)
}

/// `VIWndHUDMenu`
pub struct HudMenu {
    lit: i32,
    alpha: f32,
    pub sel: i32,
    time: i64,
    index: i32,
    pos: [i32; 2],
    text: TextScroll,
}

impl HudMenu {
    fn new(index: i32) -> Self {
        HudMenu { lit: -1, alpha: 0.3, sel: 0, time: 0, index, pos: [430, 25], text: TextScroll::default() }
    }

    fn clamp(&mut self, menu: &MenuDef) {
        if self.sel >= menu.count {
            self.sel = menu.count - 1;
        }
    }

    /// `Move`: the selection round the carousel (sound 11).
    fn step(&mut self, menu: &MenuDef, d: i32, cues: &mut Vec<crate::sound::Cue>) {
        cues.push(crate::sound::Cue::Ui(11));
        let n = self.sel + d;
        self.sel = if n < 0 {
            menu.count - 1
        } else if n >= menu.count {
            0
        } else {
            n
        };
    }

    /// `OnDrawSelf`: the light fades in fast while a key keeps it lit (20 s)
    /// and out slowly to 0.3, then the list (the bars: menus 0, 1, 4 and 5),
    /// the stack (2, its slot icons the live client's with `live`) or the
    /// sets (3).
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, menu: &MenuDef, now: i64, name: &dyn Fn(u32, i64) -> Vec<u16>, live: bool, auto: &[i64], cd: &Cooldowns, macros: &BTreeMap<i64, Plate>) {
        if self.time < now {
            self.lit = -1;
        }
        self.clamp(menu);
        self.alpha = if self.lit > 0 { (self.alpha + 0.32).min(1.0) } else { (self.alpha - 0.105).max(0.3) };
        self.text.init(vui, r, [self.pos[0] + 81, self.pos[1] + 10], 158, 0, 1);
        self.text.window.open(true);
        self.text.on = (self.alpha > 0.35) as i32;
        match self.index as usize {
            ITEMS | SECOND_ITEMS => self.draw_stack(vui, r, menu, name, live),
            GEAR => self.draw_gear(vui, r, menu, name),
            _ => self.draw_list(vui, r, menu, name, auto, cd, macros),
        }
    }

    /// `DrawList`: the title bar with the selection's name, then the entries
    /// down a frame that grows past five, each its icon, badged while locked;
    /// an ability the player made auto (`autocast`, the client's own) marked
    /// with a gold "A" in its icon's corner; a macro gem (`macrogems`, the
    /// client's own) its plate and name in the icon's place.
    #[allow(clippy::too_many_arguments)]
    fn draw_list(&mut self, vui: &Vui, r: &mut dyn Raster, menu: &MenuDef, name: &dyn Fn(u32, i64) -> Vec<u16>, auto: &[i64], cd: &Cooldowns, macros: &BTreeMap<i64, Plate>) {
        let a = self.alpha;
        let at = self.pos;
        let sel = menu.entries.get(self.sel.max(0) as usize).copied().unwrap_or_default();
        let s = if (sel.icon2 != -1 || sel.msg == crate::macrogems::MSG) && sel.id >= 0 && sel.msg != 0 { name(sel.msg, sel.id) } else { Vec::new() };
        vui.blit_bar(r, &[], [1.0, 1.0, 1.0, a], at, 27, 28, 162, 3, a, 0, true);
        self.text.text_scroll(vui, r, &s, [1.0, 1.0, 1.0, a], 9);
        let mut pos = [at[0] + 159, at[1] - 12];
        vui.blit_ex(r, 30, pos, 3, a, 0);
        let h = if menu.count > 5 { (menu.count - 5) * 31 } else { 0 };
        pos[1] += 159 + h;
        vui.blit_ex(r, 31, pos, 3, a, 2);
        pos = [pos[0] + 4, pos[1] - 151 - h];
        let mut n = self.sel;
        for _ in 0..menu.count {
            if n >= menu.count {
                n = 0;
            }
            let e = menu.entries.get(n.max(0) as usize).copied().unwrap_or_default();
            let icon = [pos[0] + 7, pos[1] + 2];
            vui.blit_ex(r, 29, pos, 3, a, 0);
            if e.icon2 != -1 {
                // VIUI::Blit(int id, at, a, b): the texels (0, 0) .. (22, 22)
                r.blit(e.icon2 as u32, 0, icon, [0, 0], [22, 22], 3, a);
            }
            if e.msg == crate::macrogems::MSG && let Some(m) = macros.get(&e.id) {
                draw_macro_gem(r, [icon[0], icon[1], 22, 22], m, a, false);
            }
            if e.x08 == 61 {
                vui.blit_ex_size(r, 61, [icon[0] - 2, icon[1] - 2], [26, 26], 3, a * 0.5, 0);
            }
            if e.msg == 0x8060000 && e.icon2 != -1 && auto.contains(&e.id) {
                draw_auto_mark(r, icon, a);
            }
            // Spell Cooldowns (petition 2946)
            if e.msg == 0x8060000 && e.icon2 != -1 && let Some(left) = cd.left(e.id) {
                draw_cooldown(vui, r, [icon[0], icon[1], 22, 22], left);
            }
            pos[1] += 31;
            n += 1;
        }
    }

    /// `DrawStack`: the title bar, then a column of slot icons in a frame.
    fn draw_stack(&mut self, vui: &Vui, r: &mut dyn Raster, menu: &MenuDef, name: &dyn Fn(u32, i64) -> Vec<u16>, live: bool) {
        let a = self.alpha;
        let at = self.pos;
        let sel = menu.entries.get(self.sel.max(0) as usize).copied().unwrap_or_default();
        let s = if sel.id >= 0 && sel.msg != 0 { name(sel.msg, sel.id) } else { Vec::new() };
        vui.blit_bar(r, &[], [1.0, 1.0, 1.0, a], at, 27, 28, 162, 3, a, 0, true);
        self.text.text_scroll(vui, r, &s, [1.0, 1.0, 1.0, a], 9);
        let pos = [at[0] + 146, at[1]];
        let mut icon = [pos[0] + 17, pos[1] - 5];
        let (top, mid) = (vui.entry(158), vui.entry(121));
        vui.blit_ex(r, top.x00, icon, 3, a, 0);
        icon[1] += top.uv1[1];
        for k in 0..4 {
            let hgt = if k == 3 { mid.uv1[1] - 4 } else { mid.uv1[1] };
            vui.blit_ex_size(r, mid.x00, icon, [34, hgt], 3, a, 0);
            icon[1] += hgt;
        }
        vui.blit_ex_size(r, 158, icon, [top.uv1[0], 3], 3, a, 2);
        let icons = if live { SLOT_ICONS_LIVE } else { SLOT_ICONS };
        let art = crate::settings::item_icons();
        let mut list = [pos[0] + 17 + 6, pos[1] - 5 + 8];
        let mut n = self.sel;
        for _ in 0..menu.count {
            if n >= menu.count {
                n = 0;
            }
            // Item Slot Icons at Item (petitions 2926, 2928): the item's own,
            // the size of the slot's
            let e = menu.entries.get(n.max(0) as usize).copied().unwrap_or_default();
            let id = icons[(n.max(0) as usize).min(3)];
            let size = vui.entry(id).uv1;
            let mid = [list[0] + size[0] / 2, list[1] + size[1] / 2];
            if !(art && e.msg != 0 && draw_art(r, e.art, mid, ART_SIZE, a)) {
                vui.blit_ex(r, id, list, 3, a, 0);
            }
            draw_count(r, &e, [list[0], list[1], list[0] + size[0], list[1] + size[1]], a);
            list[1] += 32;
            n += 1;
        }
    }

    /// The live client's `DrawGear` (0x0136A888): the stack's title bar and
    /// frame, a row taller (five), and each entry its badge, then its icon,
    /// 22 by 22 (`VIUI::Blit(id, at, (22, 22), (0, 0))`) where the stack draws
    /// its slot icons; the title is the selected set's name.
    fn draw_gear(&mut self, vui: &Vui, r: &mut dyn Raster, menu: &MenuDef, name: &dyn Fn(u32, i64) -> Vec<u16>) {
        let a = self.alpha;
        let at = self.pos;
        let sel = menu.entries.get(self.sel.max(0) as usize).copied().unwrap_or_default();
        let s = if sel.id >= 0 && sel.msg != 0 { name(sel.msg, sel.id) } else { Vec::new() };
        vui.blit_bar(r, &[], [1.0, 1.0, 1.0, a], at, 27, 28, 162, 3, a, 0, true);
        self.text.text_scroll(vui, r, &s, [1.0, 1.0, 1.0, a], 9);
        let pos = [at[0] + 146, at[1]];
        let mut icon = [pos[0] + 17, pos[1] - 5];
        let (top, mid) = (vui.entry(158), vui.entry(121));
        vui.blit_ex(r, top.x00, icon, 3, a, 0);
        icon[1] += top.uv1[1];
        for k in 0..5 {
            let hgt = if k == 4 { mid.uv1[1] - 4 } else { mid.uv1[1] };
            vui.blit_ex_size(r, mid.x00, icon, [34, hgt], 3, a, 0);
            icon[1] += hgt;
        }
        vui.blit_ex_size(r, 158, icon, [top.uv1[0], 3], 3, a, 2);
        let mut list = [pos[0] + 17 + 6, pos[1] - 5 + 8];
        let mut n = self.sel;
        for _ in 0..menu.count {
            if n >= menu.count {
                n = 0;
            }
            let e = menu.entries.get(n.max(0) as usize).copied().unwrap_or_default();
            for id in [e.x08, e.icon2] {
                if id != -1 {
                    r.blit(id as u32, 0, list, [0, 0], [22, 22], 3, a);
                }
            }
            draw_count(r, &e, [list[0], list[1], list[0] + 22, list[1] + 22], a);
            list[1] += 32;
            n += 1;
        }
    }
}

/// The auto mark (`autocast`): a gold "A" on a dark square at the bottom
/// right of a 22-pixel icon at `icon`, at the menu's alpha `a`.
fn draw_auto_mark(r: &mut dyn Raster, icon: [i32; 2], a: f32) {
    let at = [icon[0] + 13, icon[1] + 11];
    r.fill_fan([0.0, 0.0, 0.0, 0.7 * a], [at, [at[0] + 11, at[1]], [at[0] + 11, at[1] + 12], [at[0], at[1] + 12]]);
    r.draw_centered_string([at[0] + 6, at[1] + 6], [1.0, 0.82, 0.25, a], &[b'A' as u16], 0);
}

/// Bar Counts (`barcounts`, Heirloom petition 4928): entry `e`'s count in
/// the bottom right corner of `cell` (x0, y0, x1, y1), as the pack draws a
/// stack (`bags`): white with a shadow, as big as fits the cell's lower half
/// (at most the font's own size), at alpha `a`; nothing without a count or
/// with the option off.
fn draw_count(r: &mut dyn Raster, e: &Entry, cell: [i32; 4], a: f32) {
    if e.count < 0 || e.msg == 0 || !crate::settings::bar_counts() {
        return;
    }
    let s = crate::ui::wide(&crate::barcounts::text(e.count));
    let (w, font) = (r.string_width(&s) as f32, r.point_size() as f32);
    if w <= 0.0 || font <= 0.0 {
        return;
    }
    let room = [(cell[2] - cell[0] - 3) as f32, (cell[3] - cell[1]) as f32 * 0.5];
    let scale = 1.0f32.min(room[0] / w).min(room[1] / font);
    let at = [cell[2] as f32 - 2.0 - w * scale, cell[3] as f32 - 1.0 - font * scale];
    let shadow = shortcut_shadow(scale);
    r.draw_string_scaled([at[0] + shadow, at[1] + shadow], [0.0, 0.0, 0.0, a], &s, scale);
    r.draw_string_scaled(at, [1.0, 1.0, 1.0, a], &s, scale);
}

/// A macro gem (`macrogems`, the client's own) in rectangle `rect` (x, y, w,
/// h) at alpha `a`: a blue plate, outlined, with its name as big as fits
/// across it (at most `most` of the font; one too long even at the least is
/// cut), shadowed, at its foot (`low`: a computer's cell keeps its top half
/// for the key's label) or its middle.
/// One with a picture is drawn already, as an ability is (`macro_entry`; the
/// plate where the disc's art lacks it); a square is its colour alone.
pub(crate) fn draw_macro_gem(r: &mut dyn Raster, rect: [i32; 4], plate: &Plate, a: f32, low: bool) {
    // its name is the player's own (`lang`)
    let _keep = lang::keep();
    let name = &plate.name;
    if crate::macroicon::picture(plate.icon).is_some_and(|(front, _)| r.has(front as u32)) {
        return;
    }
    let [x, y, w, h] = rect;
    if let Some([red, green, blue]) = crate::macroicon::square(plate.icon) {
        r.fill_fan([red, green, blue, a], [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
        outline(r, [x, y, x + w, y + h], [1.0, 1.0, 1.0, 0.6 * a]);
        return;
    }
    r.fill_fan([0.08, 0.20, 0.42, 0.92 * a], [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
    outline(r, [x, y, x + w, y + h], [0.55, 0.78, 1.0, 0.9 * a]);
    let font = r.point_size() as f32;
    let width = (w - 3) as f32;
    if font <= 0.0 || width <= 0.0 {
        return;
    }
    let most: f32 = if low { 0.62 } else { 0.55 };
    const LEAST: f32 = 0.38;
    let mut s: Vec<u16> = name.iter().copied().skip_while(|&c| c == b' ' as u16).collect();
    while s.last() == Some(&(b' ' as u16)) {
        s.pop();
    }
    let mut scale = most;
    loop {
        let sw = r.string_width(&s) as f32;
        if sw <= 0.0 {
            break;
        }
        scale = most.min(width / sw);
        if scale >= LEAST || s.len() <= 1 {
            scale = scale.max(LEAST);
            break;
        }
        s.pop();
    }
    if s.is_empty() {
        return;
    }
    let sw = r.string_width(&s).max(0) as f32 * scale;
    let tall = font * scale;
    let top = if low { (y + h) as f32 - tall - 1.0 } else { y as f32 + (h as f32 - tall) / 2.0 };
    let at = [x as f32 + (w as f32 - sw) / 2.0, top];
    r.draw_string_scaled([at[0] + 1.0, at[1] + 1.0], [0.0, 0.0, 0.0, a], &s, scale);
    r.draw_string_scaled(at, [1.0, 1.0, 1.0, a], &s, scale);
}

/// `text` centred across `at` (its top), `scale` of the font, shadowed; one
/// wider than `most` is drawn up to a sixth smaller, then loses its end.
fn ring_text(r: &mut dyn Raster, text: &[u16], at: [i32; 2], scale: f32, most: i32, color: [f32; 4]) {
    let mut s = text.to_vec();
    let scale = scale * (most as f32 / (r.string_width(&s).max(1) as f32 * scale)).clamp(0.84, 1.0);
    let wide = |r: &dyn Raster, s: &[u16]| r.string_width(s).max(0) as f32 * scale;
    if wide(r, &s) > most as f32 {
        while !s.is_empty() && wide(r, &[&s[..], &[b'.' as u16; 2]].concat()) > most as f32 {
            s.pop();
        }
        while s.last() == Some(&(b' ' as u16)) {
            s.pop();
        }
        s.extend([b'.' as u16; 2]);
    }
    if s.is_empty() {
        return;
    }
    let x = at[0] as f32 - wide(r, &s) / 2.0;
    r.draw_string_scaled([x + 1.0, at[1] as f32 + 1.0], [0.0, 0.0, 0.0, 1.0], &s, scale);
    r.draw_string_scaled([x, at[1] as f32], color, &s, scale);
}

/// The Smart Button's next ability: two outlines, dark and bright, so it
/// stands out by its weight and not by a colour alone.
fn draw_next_mark(r: &mut dyn Raster, c: [i32; 4]) {
    outline(r, [c[0] - 1, c[1] - 1, c[2] + 1, c[3] + 1], [0.0, 0.0, 0.0, 1.0]);
    outline(r, c, [0.35, 1.0, 0.95, 1.0]);
    outline(r, [c[0] + 1, c[1] + 1, c[2] - 1, c[3] - 1], [0.35, 1.0, 0.95, 1.0]);
}

/// A one-pixel outline of rectangle `c` (x0, y0, x1, y1) in `color`.
fn outline(r: &mut dyn Raster, c: [i32; 4], color: [f32; 4]) {
    let [x0, y0, x1, y1] = c;
    for [a, b] in [[[x0, y0], [x1, y0 + 1]], [[x0, y1 - 1], [x1, y1]], [[x0, y0], [x0 + 1, y1]], [[x1 - 1, y0], [x1, y1]]] {
        r.fill_fan(color, [a, [b[0], a[1]], b, [a[0], b[1]]]);
    }
}

/// The chosen slot's outline on the Stacked Spell Bars and the Utility Bars
/// until Slot Highlight picks another colour.
const SLOT_GOLD: [f32; 4] = [1.0, 0.85, 0.3, 1.0];

/// The outline's colour: Slot Highlight's (petition 7366), the gold at
/// Default.
fn slot_highlight() -> [f32; 4] {
    crate::numcolor::swatch(crate::settings::client().slot_highlight).unwrap_or(SLOT_GOLD)
}

/// The menus and which is up (`m_hudSel`), and whether the items' stack
/// is drawn with the live client's slot icons (the layout `build` saw);
/// the abilities the player made auto (`autocast`), marked as drawn.
pub struct HudMenus {
    pub sel: i32,
    pub menus: [HudMenu; MENUS],
    pub defs: [MenuDef; MENUS],
    /// Server-confirmed equipped abilities for PC rows three and four.
    pub pc_defs: [MenuDef; 2],
    live: bool,
    pub auto: Vec<i64>,
    /// the ability the Smart Button uses next (`onehand`), marked
    pub next: Option<i64>,
    /// Stacked Spell Bars are drawn (the module's doc): the pointer reads
    /// the stacked rows' cells (`stacked`), not the carousel's.
    pub stacked: bool,
    /// The cells the stacked bars last drew: (menu, entry, rectangle x0, y0,
    /// x1, y1 in the chat box's frame points).
    stacked_hits: Vec<(usize, i32, [i32; 4])>,
    /// The cells the Utility Bars last drew, as `stacked_hits` (in their
    /// own place, `draw_utility`).
    utility_hits: Vec<(usize, i32, [i32; 4])>,
    /// The menus whose stacked cells were last drawn faint (a server without
    /// the second bar): drawn, not the d-pad's to stand on (`note_nav`).
    stacked_off: Vec<usize>,
    equipment_hits: Vec<(usize, i32, [i32; 4])>,
    equipment_hover: Option<i32>,
    /// The Utility Bars' cell the mouse is over (petitions 2926, 2928:
    /// `hover_utility`), named over the bars (`draw_utility_hover_name`).
    utility_hover: Option<(usize, i32)>,
    /// The stacked bars are played with a controller (the last input no key,
    /// mouse or finger: play's): the selection's name is drawn over them
    /// (`draw_name`).
    pub named: bool,
    /// Every cell the d-pad can stand on while the bars are stacked, where the
    /// screen has it (frame pixels, each bar's piece moved and sized as Move
    /// HUD has it): the spell rows, the equipment, the item bars (`note_nav`).
    nav: Vec<(usize, i32, [f32; 4])>,
    /// The d-pad's selection on a PC row past the second: their cells are no
    /// menu's (`pc_defs`).
    pad_cell: Option<(usize, i32)>,
    /// Last mouse position resolved against the spell cells.
    hover: Option<(usize, i32)>,
    /// The abilities' recast timers as the server sent them (0x00CD), drawn
    /// on their icons with Spell Cooldowns on (petition 2946, `Cooldowns`).
    pub cooldowns: Cooldowns,
    /// The macro gems on the bars (`place_macros`): their names by slot.
    macro_names: BTreeMap<i64, Plate>,
}

/// Spell Cooldowns (Heirloom petition 2946: "a raw number on each spell icon
/// on our bar representing how long until we can recast, or ... darkened
/// with a clock swipe"): each ability's lockout (0x00CD, `Msg00CD`'s
/// milliseconds, 0 when it is over) kept from when it came, by its id, so
/// the bars darken its icon by the time left, a clock's hand sweeping round
/// from twelve, and say the seconds left in its middle (`draw_cooldown`).
/// How much of a kept lockout may still be to run when the server's end of
/// it comes, for the end to be its own (`Cooldowns::stale_end`): a trip and
/// a tick's lateness either way.
pub const STALE_END_MS: i64 = 1000;

#[derive(Clone, Debug, Default)]
pub struct Cooldowns {
    /// The session's clock now (ms), set each frame (`Play`).
    pub now: i64,
    /// Drawn (Spell Cooldowns on, and not under the game's own UI).
    pub shown: bool,
    on: BTreeMap<i64, (i64, i64)>,
}

impl Cooldowns {
    /// Ability `id`'s lockout of `ms` came at `now`; 0 (or less) ends it.
    pub fn set(&mut self, id: i64, ms: i64, now: i64) {
        if ms > 0 {
            self.on.insert(id, (now, ms));
        } else {
            self.on.remove(&id);
        }
    }

    /// Whether a lockout's end (0x00CD of 0) for ability `id` coming at `now`
    /// is a stale one: the one kept has more than `STALE_END_MS` still to
    /// run (Heirloom petition 3012, Cucumber: "when you fast click an ability
    /// it seems to skip over the cooldown/recast ... wont let me cast again,
    /// but it visually shows available"). go-eqoa-server ends a lockout on
    /// its tick after its time: a press that casts again in the moment
    /// between (a button pressed fast as it comes ready) begins a new lockout,
    /// and the old one's end follows it and read as the new one's. A
    /// server's real end comes when the kept time is up (give or take the
    /// trip), so one with seconds still to go is the old one's.
    pub fn stale_end(&self, id: i64, now: i64) -> bool {
        self.on.get(&id).is_some_and(|&(at, total)| total - (now - at).max(0) > STALE_END_MS)
    }

    /// Msg00CD's lockout of `ms` for ability `id` came at `now`: into the
    /// ability's own field (`held`, `Ability::lockout`, the game's lock
    /// badge) and the recast timer, unless it is a stale end (`stale_end`),
    /// which changes neither (false).
    pub fn came(&mut self, id: i64, held: &mut i64, ms: i64, now: i64) -> bool {
        if ms <= 0 && *held > 0 && self.stale_end(id, now) {
            return false;
        }
        *held = ms;
        self.set(id, ms, now);
        true
    }

    /// The abilities whose kept lockout ran out more than `STALE_END_MS`
    /// before `now` with no end heard, their timers let go: the caller lets
    /// go their `Ability::lockout` too (Heirloom petition 3821: the
    /// spell buttons stayed dark after their recast). An end `came` kept
    /// out as the last lockout's (`stale_end`, 3012) can be the lockout's own
    /// when the one kept began late (a start the trip or a stalled frame held
    /// back): no other end follows, and the lock badge stayed for good. The
    /// kept time never ends before the server's (it starts when its start
    /// came, after the server's), so one a second past it is over there too.
    /// The session's clock wraps (`Session::now`, a u32): the time gone is
    /// counted round it.
    pub fn overdue(&mut self, now: i64) -> Vec<i64> {
        let gone = |at: i64| (now as u32).wrapping_sub(at as u32) as i64;
        let due: Vec<i64> = self.on.iter().filter(|&(_, &(at, total))| gone(at) > total + STALE_END_MS).map(|(&id, _)| id).collect();
        for id in &due {
            self.on.remove(id);
        }
        due
    }

    /// What is left of ability `id`'s lockout now: the share of it (1 at its
    /// start) and the milliseconds; none when it is not shown, has none, or
    /// its time is up.
    pub fn left(&self, id: i64) -> Option<(f32, i64)> {
        if !self.shown {
            return None;
        }
        let &(at, total) = self.on.get(&id)?;
        let gone = self.now - at;
        let left = total - gone.max(0);
        (left > 0 && gone >= 0).then(|| (left as f32 / total as f32, left))
    }
}

/// The seconds a lockout's `ms` show on its icon: "12" (rounded up), "2m"
/// past a minute and a half, "1h" past ninety minutes.
pub fn cooldown_text(ms: i64) -> String {
    let s = (ms + 999) / 1000;
    if s >= 5400 {
        format!("{}h", (s + 1800) / 3600)
    } else if s >= 90 {
        format!("{}m", (s + 30) / 60)
    } else {
        s.to_string()
    }
}

/// The points of the clock swipe over an icon `rect` (x, y, w, h) with
/// `share` of the time left: from twelve o'clock round the rectangle's edge
/// clockwise, the dark part the time still to go (it sweeps back toward
/// twelve as the lockout runs out), as triangles from the middle, each
/// (middle, a, b): split at the corners so they keep to the square.
pub fn swipe_triangles(rect: [i32; 4], share: f32) -> Vec<[[f32; 2]; 3]> {
    let [x, y, w, h] = rect.map(|v| v as f32);
    let mid = [x + w / 2.0, y + h / 2.0];
    // the edge from twelve clockwise as a length round the perimeter
    let per = 2.0 * (w + h);
    let at = |d: f32| -> [f32; 2] {
        let d = d.rem_euclid(per);
        let half = w / 2.0;
        if d <= half {
            [mid[0] + d, y]
        } else if d <= half + h {
            [x + w, y + (d - half)]
        } else if d <= half + h + w {
            [x + w - (d - half - h), y + h]
        } else if d <= half + 2.0 * h + w {
            [x, y + h - (d - half - h - w)]
        } else {
            [x + (d - half - 2.0 * h - w), y]
        }
    };
    let share = share.clamp(0.0, 1.0);
    // the time gone is the clear part from twelve; the rest, to twelve, dark
    let (from, to) = (per * (1.0 - share), per);
    let corners = [w / 2.0, w / 2.0 + h, w / 2.0 + h + w, w / 2.0 + 2.0 * h + w];
    let mut cuts = vec![from];
    cuts.extend(corners.iter().copied().filter(|&c| c > from && c < to));
    cuts.push(to);
    cuts.windows(2).filter(|p| p[1] > p[0]).map(|p| [mid, at(p[0]), at(p[1])]).collect()
}

/// A lockout's look over an icon `rect` (x, y, w, h): the clock swipe's
/// dark part (`swipe_triangles`) and the seconds left in its middle,
/// outlined (Spell Cooldowns, petition 2946).
fn draw_cooldown(vui: &Vui, r: &mut dyn Raster, rect: [i32; 4], (share, ms): (f32, i64)) {
    for [m, a, b] in swipe_triangles(rect, share) {
        let p = |q: [f32; 2]| [q[0].round() as i32, q[1].round() as i32];
        r.fill_fan([0.0, 0.0, 0.0, 0.6], [p(m), p(a), p(b), p(b)]);
    }
    let text = crate::ui::wide(&cooldown_text(ms));
    vui.draw_centered_string_ex(r, &text, rect[0] + rect[2] / 2, rect[1] + rect[3] / 2, [1.0, 0.95, 0.6, 1.0], 0, true);
}

impl Default for HudMenus {
    fn default() -> Self {
        HudMenus {
            sel: 0,
            menus: std::array::from_fn(|k| HudMenu::new(k as i32)),
            defs: std::array::from_fn(|k| match k {
                0 => MenuDef { count: 5, entries: vec![Entry::default(); 9] },
                ITEMS | SECOND_ITEMS => MenuDef { count: 4, entries: vec![Entry::default(); 4] },
                _ => MenuDef { count: 5, entries: vec![Entry::default(); 5] },
            }),
            pc_defs: std::array::from_fn(|_| MenuDef { count: 10, entries: vec![Entry::default(); 10] }),
            live: false,
            auto: Vec::new(),
            next: None,
            stacked: false,
            stacked_hits: Vec::new(),
            stacked_off: Vec::new(),
            utility_hits: Vec::new(),
            equipment_hits: Vec::new(),
            equipment_hover: None,
            utility_hover: None,
            named: false,
            nav: Vec::new(),
            pad_cell: None,
            hover: None,
            cooldowns: Cooldowns::default(),
            macro_names: BTreeMap::new(),
        }
    }
}

impl HudMenus {
    /// Reflect confirmed server slots 20–39 and hide the gem on the pointer.
    pub fn sync_pc_slots(&mut self, abilities: &BTreeMap<i64, Ability>, carried: Option<i64>) {
        if let Some(id) = carried {
            for entry in self.defs.iter_mut().flat_map(|def| &mut def.entries) {
                if entry.msg == 0x8060000 && entry.id == id {
                    *entry = Entry::default();
                }
            }
        }
        for def in &mut self.pc_defs { def.entries.fill(Entry::default()); }
        for a in abilities.values().filter(|a| Some(a.id) != carried && a.valid != 0 && (20..40).contains(&a.slot)) {
            let i = (a.slot - 20) as usize;
            self.pc_defs[i / 10].entries[i % 10] = Entry::spell(a);
        }
    }

    /// The character's macro gems (`macrogems`, the client's own) on the
    /// bars' slots, after `build` (and `sync_pc_slots`): a slot's entry is
    /// the gem's (`macrogems::MSG`, its id the slot) where no spell or item
    /// is (a spell's slot is the server's), slots 0-19 on the four bars'
    /// menus (the first bar's 0-4, not its packed 252-255) and 20-39 on a
    /// computer's rows three and four.
    pub fn place_macros(&mut self, gems: &BTreeMap<i64, crate::macrogems::Gem>) {
        self.macro_names.clear();
        for (&slot, g) in gems {
            let Ok(n) = usize::try_from(slot) else { continue };
            let e = match n {
                0..=19 => self.defs[BAR_MENUS[n / 5]].entries.get_mut(n % 5),
                20..=39 => self.pc_defs[(n - 20) / 10].entries.get_mut((n - 20) % 10),
                _ => None,
            };
            if let Some(e) = e
                && e.msg == 0
            {
                let plate = Plate::of(g);
                *e = macro_entry(slot, plate.icon);
                self.macro_names.insert(slot, plate);
            }
        }
    }

    /// The slot of the selection on the bar up, where ○ (E) puts a held macro
    /// gem (`macrogems`): an ability bar's five (bar n's 5n to 5n + 4), not
    /// the first bar's packed 252-255, the items or the sets.
    /// The stacked bars' cells as the screen has them, for the d-pad
    /// (`nav_step`): `f` takes a cell of the spell rows (0), the equipment (1)
    /// or the item bars (2) from its piece's place to the frame. Call it after
    /// the bars are drawn; `forget_nav` where they are not.
    pub fn note_nav(&mut self, f: impl Fn(u8, [i32; 4]) -> [f32; 4]) {
        self.nav.clear();
        let lists: [(u8, &Vec<(usize, i32, [i32; 4])>); 3] = [(0, &self.stacked_hits), (1, &self.equipment_hits), (2, &self.utility_hits)];
        for (kind, hits) in lists {
            for &(m, n, c) in hits {
                // a cell drawn faint (its bar not the server's) is not stood on
                if kind == 0 && self.stacked_off.contains(&m) {
                    continue;
                }
                if !self.nav.iter().any(|h| h.0 == m && h.1 == n) {
                    self.nav.push((m, n, f(kind, c)));
                }
            }
        }
        // a third or fourth row's cell no longer drawn (fewer rows, another
        // interface) is stood on no more
        if self.pad_cell.is_some_and(|c| !self.nav.iter().any(|h| (h.0, h.1) == c)) {
            self.pad_cell = None;
        }
    }

    /// The bars not stacked (the carousel): the d-pad as the disc has it.
    pub fn forget_nav(&mut self) {
        self.nav.clear();
        self.pad_cell = None;
    }

    /// The cell the d-pad stands on.
    fn lit_cell(&self) -> (usize, i32) {
        self.pad_cell.unwrap_or((self.up(), self.menus[self.up()].sel))
    }

    /// The cell `key` goes to from the one stood on, by where the cells are on
    /// the screen: the nearest that way, one in line before one aside; past
    /// the last, round to the first in line. None where the cells' places are
    /// not known (the carousel, or before the bars are first drawn).
    fn nav_step(&self, key: Key) -> Option<(usize, i32)> {
        let (dx, dy): (f32, f32) = match key {
            Key::Left => (-1.0, 0.0),
            Key::Right => (1.0, 0.0),
            Key::Up => (0.0, -1.0),
            Key::Down => (0.0, 1.0),
            Key::Use => return None,
        };
        let cur = self.lit_cell();
        let mid = |c: [f32; 4]| [(c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0];
        let c = self.nav.iter().find(|h| (h.0, h.1) == cur)?.2;
        let (at, half) = (mid(c), [(c[2] - c[0]) / 2.0, (c[3] - c[1]) / 2.0]);
        // how far along the way a cell is, and how far aside of it
        let split = |h: &(usize, i32, [f32; 4])| {
            let m = mid(h.2);
            let d = [m[0] - at[0], m[1] - at[1]];
            (d[0] * dx + d[1] * dy, (d[0] * dy.abs() + d[1] * dx.abs()).abs())
        };
        let others = || self.nav.iter().filter(|h| (h.0, h.1) != cur);
        let cmp = |a: f32, b: f32| a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal);
        let ahead = others()
            .filter(|h| {
                let (along, aside) = split(h);
                along > 1.0 && aside <= along * 2.0
            })
            .min_by(|a, b| {
                let (a, b) = (split(a), split(b));
                cmp(a.0 + a.1 * 4.0, b.0 + b.1 * 4.0)
            });
        let side = if dx != 0.0 { half[1] } else { half[0] };
        ahead
            .or_else(|| {
                others()
                    .filter(|h| {
                        let (along, aside) = split(h);
                        along < -1.0 && aside < side
                    })
                    .min_by(|a, b| cmp(split(a).0, split(b).0))
            })
            .map(|h| (h.0, h.1))
    }

    pub fn selected_slot(&self) -> Option<i64> {
        if let Some((m, n)) = self.pad_cell {
            return (m >= MENUS && (0..10).contains(&n)).then(|| 20 + (m - MENUS) as i64 * 10 + i64::from(n));
        }
        let k = self.up();
        let bar = BAR_MENUS.iter().position(|&m| m == k)?;
        let n = self.menus[k].sel;
        (0..5).contains(&n).then_some(bar as i64 * 5 + i64::from(n))
    }

    /// A macro gem held for a slot (`macrogems`): `text` by the bars, kept
    /// within `screen` as `draw_name` is: stacked, a line above where the
    /// selection's name goes over the block; the carousel (at the screen's
    /// top), under its frame.
    pub fn draw_held(&self, vui: &Vui, r: &mut dyn Raster, text: &[u16], screen: Option<[i32; 2]>) {
        let (cx, y) = if self.stacked && !self.stacked_hits.is_empty() {
            let x0 = self.stacked_hits.iter().map(|h| h.2[0]).min().unwrap_or(0);
            let x1 = self.stacked_hits.iter().map(|h| h.2[2]).max().unwrap_or(0);
            let top = self.stacked_hits.iter().map(|h| h.2[1]).min().unwrap_or(0);
            ((x0 + x1) / 2, top - r.point_size() * 3 / 2 - 6)
        } else {
            // `draw_list`'s frame: to 159 under the title bar, 31 more a row
            // past five
            let k = self.up();
            let at = self.menus[k].pos;
            let grown = (self.defs[k].count - 5).max(0) * 31;
            (at[0] + 81, at[1] + 159 + grown + r.point_size() / 2 + 8)
        };
        let half = r.string_width(text) / 2;
        let mut x = cx;
        if let Some([lo, hi]) = screen {
            x = x.min(hi - half).max(lo + half);
        }
        vui.draw_centered_string_ex(r, text, x, y, [1.0, 0.88, 0.45, 1.0], 0, true);
    }
    /// `UpdateQuickBars`' HUD menus, and the client's bars as menu 1 is
    /// built, from the ability list (in its map's order: by id), the
    /// inventory and the weapon sets; a menu no longer in the carousel (the
    /// Extended page's Ability Bars turned down, a server without sets) is
    /// not left up.
    pub fn build(&mut self, abilities: &BTreeMap<i64, Ability>, inventory: &ItemList, gear: &Gear, bars: Bars) {
        self.live = bars.gear;
        // BuildAbilityMenu0
        let m0 = &mut self.defs[0];
        for e in &mut m0.entries {
            *e = Entry::default();
        }
        let (mut n1, mut n2) = (0, 0);
        let item = Entry::spell;
        for a in abilities.values() {
            if a.valid == 0 {
                continue;
            }
            let mut slot = a.slot;
            if slot >= 9 {
                if !(252..256).contains(&slot) {
                    continue;
                }
                slot = n2 + 5;
                n2 += 1;
            } else {
                if slot >= 5 {
                    continue;
                }
                n1 += 1;
            }
            if (0..9).contains(&slot) {
                m0.entries[slot as usize] = item(a);
            }
        }
        for e in &mut m0.entries {
            if e.icon2 == -1 {
                *e = Entry::default();
            }
        }
        let n1 = n1.clamp(0, 5);
        m0.count = if n2 > 0 { (n2 + 5).min(9) } else { n1.max(5) } as i32;
        // BuildAbilityMenu1, and bars 3 and 4 as it
        for k in [1, 4, 5] {
            let first = first_slot(k);
            let m = &mut self.defs[k];
            for e in &mut m.entries {
                *e = Entry::default();
            }
            let mut n = 0;
            for a in abilities.values() {
                if a.valid != 0 && (first..first + 5).contains(&a.slot) {
                    n += 1;
                    m.entries[(a.slot - first) as usize] = item(a);
                }
            }
            m.count = n.clamp(0, 5).max(5);
        }
        // BuildQuickMenu; the live client's SetQuickMenuItem takes only a
        // potion or a gem (type 2 or 7)
        let m2 = &mut self.defs[2];
        for e in &mut m2.entries {
            *e = Entry::default();
        }
        for (k, it) in inventory.items.iter().enumerate() {
            let q = it.quick_slot;
            if (0..4).contains(&q) && (!bars.gear || matches!(it.item.p4c, 2 | 7)) {
                // (the count, `m_number`, is not drawn by the stack)
                // (the count, `m_number`, is not drawn by the stack; the
                // client's own Bar Counts draws the pack's, `barcounts`)
                m2.entries[q as usize] = Entry { icon2: -1, x08: -1, msg: 0x2030000, id: k as i64, count: crate::barcounts::item(inventory, k).unwrap_or(-1), ..Entry::default() };
            }
        }
        // the live client's BuildGearMenu (0x01359FD0) and SetGearMenuItem
        // (0x0135A0C8): a set not empty, then bare hands, each its icon and
        // badge, using it UseGearSet's message
        let m3 = &mut self.defs[GEAR];
        for e in &mut m3.entries {
            *e = Entry::default();
        }
        for k in 0..crate::gear::ENTRIES as i64 {
            if k == crate::gear::BARE_HANDS || !gear.empty(k) {
                m3.entries[k as usize] = Entry { icon2: gear.icon(k, inventory), x08: gear.badge(k, inventory), msg: crate::gear::MSG, id: k, count: gear.ammo(k, inventory).unwrap_or(-1), ..Entry::default() };
            }
        }
        if !shown(self.up(), bars) {
            self.sel = 0;
        }
    }

    /// The menu up.
    fn up(&self) -> usize {
        self.sel.clamp(0, MENUS as i32 - 1) as usize
    }

    /// The menu up, drawn.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, now: i64, name: &dyn Fn(u32, i64) -> Vec<u16>) {
        let k = self.up();
        let def = self.defs[k].clone();
        let live = self.live;
        self.menus[k].draw(vui, r, &def, now, name, live, &self.auto, &self.cooldowns, &self.macro_names);
    }

    /// Stacked Spell Bars (the module's doc): every bar shown (the second
    /// with the expansion's second bar, the third and fourth with Ability
    /// Bars) as a row of its slots, laid out as `layout` says
    /// (`stacked_grid`), each a slot's frame scaled `STACKED_SCALE` with its
    /// icon, lock badge and auto mark, the lowest rows standing on `chat_top`
    /// (the chat box's top at its full height, frame points, as it is drawn)
    /// from its left at `left`, a second column as far right of the first as
    /// its widest bar and `COLUMN_GAP`; the menu up's selection outlined; no
    /// title bar. The cells are noted for the pointer (`stacked_at`).
    pub fn draw_stacked(&mut self, vui: &Vui, r: &mut dyn Raster, chat_top: i32, left: i32, bars: Bars, layout: Layout) {
        self.draw_stacked_inner(vui, r, chat_top, left, bars, layout, None);
    }

    /// Computer profile: pair the real five-slot menus into ten-wide rows.
    pub fn draw_pc_bars(&mut self, vui: &Vui, r: &mut dyn Raster, bottom: i32, left: i32, bars: Bars, rows: usize) {
        self.draw_stacked_inner(vui, r, bottom, left, bars, Layout::Stacked, Some(rows.clamp(1, 4)));
    }

    fn draw_stacked_inner(&mut self, vui: &Vui, r: &mut dyn Raster, chat_top: i32, left: i32, bars: Bars, layout: Layout, pc_rows: Option<usize>) {
        let pc = pc_rows.is_some();
        self.stacked_hits.clear();
        self.stacked_off.clear();
        let frame = vui.entry(29);
        let s = stacked_px;
        let (cw, ch) = (s(CELL[0]), s(CELL[1]));
        let (grid, per) = if let Some(rows) = pc_rows {
            let n = (rows * 2).min(BAR_MENUS.len());
            let mut grid: Vec<_> = BAR_MENUS[..n].iter().enumerate().map(|(i, &m)| (m, i % 2, i / 2)).collect();
            for row in 2..rows { grid.push((MENUS + row - 2, 0, row)); }
            (grid, rows)
        } else { stacked_grid(bars, layout) };
        // each column from the one before it: as wide as its widest bar (the
        // first bar's packed 252-255 make it up to nine), then the gap
        let width = |menu: usize| (self.defs[menu].count.max(0) as f32 * CELL[0] as f32 * STACKED_SCALE).round() as i32;
        let columns = grid.iter().map(|g| g.1).max().unwrap_or(0) + 1;
        let column_x: Vec<i32> = (0..columns)
            .scan(left, |x, c| {
                let at = *x;
                *x += if pc { cw * 5 } else { grid.iter().filter(|g| g.1 == c).map(|g| width(g.0)).max().unwrap_or(0) + s(COLUMN_GAP) };
                Some(at)
            })
            .collect();
        let up = self.up();
        // Spell Bar Opacity (ticket 1953): the cells' frames, not the icons;
        // drawn at 0 too, unseen, so the piece moved is the whole block
        let opacity = frame_alpha(crate::settings::client().spell_bar_opacity);
        for &(menu, column, row) in &grid {
            let y = chat_top - STACKED_GAP - ch * if pc { (row + 1) as i32 } else { (per - row) as i32 };
            let def = if menu < MENUS { &self.defs[menu] } else { &self.pc_defs[menu - MENUS] };
            // In PC mode the selected row count controls slots beyond 9;
            // the legacy five-slot Ability Bars setting is independent. A
            // non-expansion server still supports only the first five.
            let unavailable = pc && bars.abilities < 2 && menu != 0;
            if unavailable {
                self.stacked_off.push(menu);
            }
            for n in 0..def.count.max(0) {
                // Packed special slots 252–255 remain reachable in their own
                // short row above the normal ten-wide block.
                let (x, y) = if pc && menu == 0 && n >= 5 {
                    (left + (n - 5) * cw, chat_top - STACKED_GAP - ch * (per as i32 + 1))
                } else {
                    (column_x[column] + if pc { n * cw } else { (n as f32 * CELL[0] as f32 * STACKED_SCALE).round() as i32 }, y)
                };
                let at = [x, y];
                r.stretch_blit(vui.entry_id(&frame), 0, at, [cw, ch], frame.uv0, frame.uv1, 3, if unavailable { opacity * 0.35 } else { opacity });
                let e = if unavailable { Entry::default() } else { def.entries.get(n as usize).copied().unwrap_or_default() };
                let icon = draw_stacked_icon(vui, r, e, at, pc);
                draw_count(r, &e, [x, y, x + cw, y + ch], 1.0);
                // a macro gem (`macrogems`): over the cell's inside on a
                // computer's bars (its key's label over it), else the icon's
                if e.msg == crate::macrogems::MSG && let Some(m) = self.macro_names.get(&e.id) {
                    let rect = if pc { [x + 2, y + 2, cw - 4, ch - 4] } else { [icon[0], icon[1], s(22), s(22)] };
                    draw_macro_gem(r, rect, m, 1.0, pc);
                }
                if e.msg == 0x8060000 && e.icon2 != -1 && self.auto.contains(&e.id) {
                    draw_auto_mark(r, icon, 1.0);
                }
                // Spell Cooldowns (petition 2946): over the cell's inside on
                // a computer's bars (the gem's art fills it), else the icon
                if e.msg == 0x8060000 && e.icon2 != -1 && let Some(left) = self.cooldowns.left(e.id) {
                    let rect = if pc { [x + 2, y + 2, cw - 4, ch - 4] } else { [icon[0], icon[1], s(22), s(22)] };
                    draw_cooldown(vui, r, rect, left);
                }
                if e.msg == 0x8060000 && self.next == Some(e.id) {
                    let rect = if pc { [x + 1, y + 1, x + cw - 2, y + ch - 2] } else { [icon[0] - 2, icon[1] - 2, icon[0] + s(22) + 1, icon[1] + s(22) + 1] };
                    draw_next_mark(r, rect);
                }
                let stood = match self.pad_cell {
                    Some(cell) => cell == (menu, n),
                    None => menu < MENUS && menu == up && n == self.menus[menu].sel,
                };
                if stood {
                    let rect = if pc { [x + 1, y + 1, x + cw - 2, y + ch - 2] } else { [icon[0] - 2, icon[1] - 2, icon[0] + s(22) + 1, icon[1] + s(22) + 1] };
                    outline(r, rect, slot_highlight());
                }
                if pc && self.hover == Some((menu, n)) {
                    outline(r, [x, y, x + cw - 1, y + ch - 1], [1.0, 1.0, 1.0, 1.0]);
                }
                if pc && (n < 5 || menu >= MENUS) {
                    let row = if menu >= MENUS { Some(format!("pcbar{}_slot{}", menu - MENUS + 3, n + 1)) }
                        else { BAR_MENUS.iter().position(|&m| m == menu).map(|bar| format!("bar{}_slot{}", bar + 1, n + 1)) };
                    if let Some(row) = row {
                        let key = crate::binds::row_named(&row).and_then(|i| crate::settings::with_binds(|b| b.profile_key(i, true).filter(|k| !k.is_empty()).map(str::to_string)));
                        if let Some((at, scale, label)) = key.and_then(|key| shortcut_label(r, [x, y, x + cw, y + ch], &key, crate::settings::hotkey_label_scale())) {
                            let shadow = shortcut_shadow(scale);
                            r.draw_string_scaled([at[0] + shadow, at[1] + shadow], [0.0, 0.0, 0.0, 1.0], &label, scale);
                            r.draw_string_scaled(at, [1.0; 4], &label, scale);
                        }
                    }
                }
                self.stacked_hits.push((menu, n, [x, y, x + cw, y + ch]));
            }
        }
    }

    /// The name of what the selection of the menu up holds (`name`: an
    /// ability's, an item's, a set's), over the stacked bars (`utility`: the
    /// Utility Bars) where the menu up is one of theirs, as they were last
    /// drawn: centred over the selected cell, a line above the block's top,
    /// with a shadow; only while the bars are played with a controller
    /// (`named`) and the menu is lit by a key (20 s, as the carousel's title
    /// bar shows it bright). Draw it in the bars' own place (their piece),
    /// not counted in it (`hudlayout::seal`), and kept within `screen` (its
    /// left and right in the piece's frame pixels, `hudlayout::screen_x`):
    /// against the screen's edge the name moves, the bars do not (petition
    /// 2547).
    pub fn draw_name(&self, vui: &Vui, r: &mut dyn Raster, now: i64, utility: bool, screen: Option<[i32; 2]>, name: &dyn Fn(u32, i64) -> Vec<u16>) {
        let up = self.up();
        let m = &self.menus[up];
        if !self.named || m.lit <= 0 || m.time < now {
            return;
        }
        // (a PC row past the second the d-pad stands on is named as the others are, from its own cells)
        if self.pad_cell.is_some() && utility {
            return;
        }
        let hits = if utility { &self.utility_hits } else { &self.stacked_hits };
        let (at, sel) = self.pad_cell.unwrap_or((up, m.sel));
        let Some(&(_, _, c)) = hits.iter().find(|&&(menu, n, _)| menu == at && n == sel) else { return };
        let e = match self.pad_cell {
            Some((pm, pn)) => self.pc_defs.get(pm - MENUS).and_then(|d| d.entries.get(pn.max(0) as usize)).copied().unwrap_or_default(),
            None => self.defs[up].entries.get(m.sel.max(0) as usize).copied().unwrap_or_default(),
        };
        if e.msg == 0 || e.id < 0 {
            return;
        }
        let s = name(e.msg, e.id);
        if s.is_empty() {
            return;
        }
        let top = hits.iter().map(|h| h.2[1]).min().unwrap_or(c[1]);
        let left = hits.iter().map(|h| h.2[0]).min().unwrap_or(c[0]);
        let half = r.string_width(&s) / 2;
        let mut x = ((c[0] + c[2]) / 2).max(left + half);
        if let Some([lo, hi]) = screen {
            x = x.min(hi - half).max(lo + half);
        }
        let y = top - r.point_size() / 2 - 4;
        vui.draw_centered_string_ex(r, &s, x, y, [1.0, 1.0, 1.0, 1.0], 0, true);
    }

    /// The stacked bars' cell at frame point `p` (in the chat box's place, as
    /// `draw_stacked` drew it): its menu and entry.
    pub fn stacked_at(&self, p: [f32; 2]) -> Option<(usize, i32)> {
        let (x, y) = (p[0] as i32, p[1] as i32);
        self.stacked_hits.iter().find(|(_, _, c)| (c[0]..c[2]).contains(&x) && (c[1]..c[3]).contains(&y)).map(|&(m, n, _)| (m, n))
    }

    /// The regular PC cells map to assignable server slots.
    pub fn pc_slot_at(&self, p: [f32; 2]) -> Option<i64> {
        let (menu, n) = self.stacked_at(p)?;
        if menu >= MENUS {
            return (n < 10).then_some(20 + (menu - MENUS) as i64 * 10 + i64::from(n));
        }
        let bar = BAR_MENUS.iter().position(|&m| m == menu)?;
        (n < 5).then_some(bar as i64 * 5 + i64::from(n))
    }

    pub fn pc_entry(&self, menu: usize, n: i32) -> Option<Entry> {
        let def = if menu < MENUS { self.defs.get(menu)? } else { self.pc_defs.get(menu - MENUS)? };
        def.entries.get(usize::try_from(n).ok()?).copied()
    }

    pub fn hover_stacked(&mut self, p: Option<[f32; 2]>) {
        self.hover = p.and_then(|p| self.stacked_at(p));
    }

    /// Show the hovered ability's actual name, using the same lookup as the
    /// controller's selected-slot label.
    pub fn draw_hover_name(&self, vui: &Vui, r: &mut dyn Raster, screen: Option<[i32; 2]>, name: &dyn Fn(u32, i64) -> Vec<u16>) {
        let Some((menu, n)) = self.hover else { return };
        let Some(&(_, _, c)) = self.stacked_hits.iter().find(|&&(m, i, _)| m == menu && i == n) else { return };
        let def = if menu < MENUS { &self.defs[menu] } else { &self.pc_defs[menu - MENUS] };
        let Some(e) = def.entries.get(n as usize) else { return };
        let mut text = if e.msg == 0 || e.id < 0 { Vec::new() } else { name(e.msg, e.id) };
        let row = if menu >= MENUS { Some(format!("pcbar{}_slot{}", menu - MENUS + 3, n + 1)) }
            else { BAR_MENUS.iter().position(|&m| m == menu).filter(|_| n < 5).map(|bar| format!("bar{}_slot{}", bar + 1, n + 1)) };
        if let Some(row) = row {
            let key = crate::binds::row_named(&row).and_then(|i| crate::settings::with_binds(|b| b.profile_key(i, true).filter(|k| !k.is_empty()).map(crate::binds::display)));
            if let Some(key) = key {
                text = if text.is_empty() { crate::ui::wide(&key) } else { crate::ui::wide(&format!("{} ({key})", String::from_utf16_lossy(&text))) };
            }
        }
        if menu >= MENUS && text.is_empty() { text = crate::ui::wide("Empty spell slot"); }
        if text.is_empty() { return; }
        let half = r.string_width(&text) / 2;
        let mut x = (c[0] + c[2]) / 2;
        if let Some([lo, hi]) = screen { x = x.min(hi - half).max(lo + half); }
        let y = c[1] - r.point_size() / 2 - 4;
        vui.draw_centered_string_ex(r, &text, x, y, [1.0, 1.0, 1.0, 1.0], 0, true);
    }

    /// The Utility Bars' cells (the module's doc, `UtilityLayout`): the item
    /// quick slots' bar, and the weapon sets' with them (`bars.gear`), each
    /// cell a stacked bar's size. Upper Left: a column a bar from `at` (their
    /// top left), side by side `COLUMN_GAP` apart; Below: a row a bar, the
    /// items over the sets, the lower standing on `at` (their bottom left, the
    /// chat box's top as the stacked bars stand on it). (menu, entry,
    /// rectangle), in frame points.
    fn utility_cells(&self, bars: Bars, layout: UtilityLayout, at: [i32; 2]) -> Vec<(usize, i32, [i32; 4])> {
        let s = |v: i32| (v as f32 * STACKED_SCALE).round() as i32;
        let (cw, ch) = (s(CELL[0]), s(CELL[1]));
        let menus = [Some(ITEMS), bars.second_item_bar.then_some(SECOND_ITEMS), bars.gear.then_some(GEAR)];
        let rows = menus.iter().flatten().count();
        let mut cells = Vec::new();
        for (k, menu) in menus.into_iter().flatten().enumerate() {
            for n in 0..self.defs[menu].count.max(0) {
                let (x, y) = match layout {
                    UtilityLayout::UpperLeft => (at[0] + k as i32 * (cw + s(COLUMN_GAP)), at[1] + n * ch),
                    UtilityLayout::Below => (at[0] + (n as f32 * CELL[0] as f32 * STACKED_SCALE).round() as i32, at[1] - STACKED_GAP - ch * (rows - k) as i32),
                };
                cells.push((menu, n, [x, y, x + cw, y + ch]));
            }
        }
        cells
    }

    /// How far the Utility Bars below lift the stacked bars standing on them
    /// (Below's rows and a gap; nothing for Upper Left), frame pixels.
    pub fn utility_height(bars: Bars, layout: UtilityLayout) -> i32 {
        let s = |v: i32| (v as f32 * STACKED_SCALE).round() as i32;
        match layout {
            UtilityLayout::UpperLeft => 0,
            UtilityLayout::Below => s(CELL[1]) * (1 + i32::from(bars.gear) + i32::from(bars.second_item_bar)) + s(COLUMN_GAP),
        }
    }

    /// The Utility Bars (`utility_cells`): each cell a slot's frame at Spell
    /// Bar Opacity, an item slot's icon the game's for that slot (the
    /// carousel's stack draws the same, `SLOT_ICONS`), whole while it holds
    /// an item and faint while empty; with Item Slot Icons at Item (petitions
    /// 2926, 2928), a slot holding an item shows the item's own (`draw_art`:
    /// the middle of its inventory banner); a set's badge and icon as the live
    /// client's `DrawGear` has them; the menu up's selection outlined; no name
    /// but the mouse's (`draw_utility_hover_name`). The cells are noted for
    /// the pointer (`utility_at`).
    pub fn draw_utility(&mut self, vui: &Vui, r: &mut dyn Raster, bars: Bars, layout: UtilityLayout, at: [i32; 2]) {
        self.draw_utility_subset(vui, r, bars, layout, at, false);
    }

    pub fn draw_equipment(&mut self, vui: &Vui, r: &mut dyn Raster, bars: Bars, at: [i32; 2]) {
        self.draw_utility_subset(vui, r, bars, UtilityLayout::Below, at, true);
    }

    fn draw_utility_subset(&mut self, vui: &Vui, r: &mut dyn Raster, bars: Bars, layout: UtilityLayout, at: [i32; 2], equipment: bool) {
        let cells: Vec<_> = self.utility_cells(bars, layout, at).into_iter().filter(|c| !equipment || c.0 == GEAR).collect();
        let frame = vui.entry(29);
        let s = |v: i32| (v as f32 * STACKED_SCALE).round() as i32;
        let opacity = frame_alpha(crate::settings::client().spell_bar_opacity);
        let icons = if self.live { SLOT_ICONS_LIVE } else { SLOT_ICONS };
        let up = self.up();
        for &(menu, n, c) in &cells {
            r.stretch_blit(vui.entry_id(&frame), 0, [c[0], c[1]], [c[2] - c[0], c[3] - c[1]], frame.uv0, frame.uv1, 3, opacity);
            let e = self.defs[menu].entries.get(n as usize).copied().unwrap_or_default();
            let icon = [c[0] + s(7), c[1] + s(2)];
            if matches!(menu, ITEMS | SECOND_ITEMS) {
                // Item Slot Icons at Item (petitions 2926, 2928): the item's
                // own icon, square in the cell as a spell's; else the slot's
                let mid = [(c[0] + c[2]) / 2, (c[1] + c[3]) / 2];
                if !(crate::settings::item_icons() && e.msg != 0 && draw_art(r, e.art, mid, [s(ART_SIZE[0]), s(ART_SIZE[1])], 1.0)) {
                    let id = icons[(n.max(0) as usize).min(3)];
                    let size = vui.entry(id).uv1;
                    let size = [s(size[0]), s(size[1])];
                    let centre = [c[0] + (c[2] - c[0] - size[0]) / 2, c[1] + (c[3] - c[1] - size[1]) / 2];
                    vui.blit_ex_size(r, id, centre, size, 3, if e.msg != 0 { 1.0 } else { 0.35 }, 0);
                }
            } else {
                for id in [e.x08, e.icon2] {
                    if id != -1 {
                        r.stretch_blit(id as u32, 0, icon, [s(22), s(22)], [0, 0], [22, 22], 3, 1.0);
                    }
                }
            }
            draw_count(r, &e, c, 1.0);
            // (not while the d-pad stands on a PC row past the second: that cell has the frame)
            if self.pad_cell.is_none() && menu == up && n == self.menus[menu].sel {
                outline(r, [icon[0] - 2, icon[1] - 2, icon[0] + s(22) + 1, icon[1] + s(22) + 1], slot_highlight());
            }
        }
        if equipment { self.equipment_hits = cells; } else { self.utility_hits = cells; }
    }

    pub fn point_equipment(&mut self, p: [f32; 2]) -> Option<Key> {
        let (x, y) = (p[0] as i32, p[1] as i32);
        let &(menu, n, _) = self.equipment_hits.iter().find(|(_, _, c)| (c[0]..c[2]).contains(&x) && (c[1]..c[3]).contains(&y))?;
        self.pad_cell = None;
        self.sel = menu as i32;
        self.menus[menu].sel = n;
        Some(Key::Use)
    }

    pub fn hover_equipment(&mut self, p: Option<[f32; 2]>) {
        self.equipment_hover = p.and_then(|p| {
            let (x, y) = (p[0] as i32, p[1] as i32);
            self.equipment_hits.iter().find(|(_, _, c)| (c[0]..c[2]).contains(&x) && (c[1]..c[3]).contains(&y)).map(|(_, n, _)| *n)
        });
    }

    pub fn hide_equipment(&mut self) {
        self.equipment_hits.clear();
        self.equipment_hover = None;
    }

    /// Names the independent equipment cell under the pointer or pad focus.
    pub fn draw_equipment_name(&self, vui: &Vui, r: &mut dyn Raster, now: i64, screen: Option<[i32; 2]>, name: &dyn Fn(u32, i64) -> Vec<u16>) {
        let n = self.equipment_hover.or_else(|| {
            let m = &self.menus[GEAR];
            (self.named && self.pad_cell.is_none() && self.up() == GEAR && m.lit > 0 && m.time >= now).then_some(m.sel)
        });
        let Some(n) = n else { return };
        let Some(&(_, _, c)) = self.equipment_hits.iter().find(|(_, i, _)| *i == n) else { return };
        let Some(e) = self.defs[GEAR].entries.get(n as usize) else { return };
        let text = name(e.msg, e.id);
        if text.is_empty() { return; }
        let half = r.string_width(&text) / 2;
        let mut x = (c[0] + c[2]) / 2;
        if let Some([lo, hi]) = screen { x = x.min(hi - half).max(lo + half); }
        let y = c[1] - r.point_size() / 2 - 4;
        vui.draw_centered_string_ex(r, &text, x, y, [1.0; 4], 0, true);
    }

    /// The mouse at frame point `p` in the Utility Bars' place (none: off the
    /// window, or the bars not up): the cell under it, named over the bars
    /// (`draw_utility_hover_name`; petitions 2926, 2928: "it doesnt tell you
    /// which one it is when you mouse over them").
    pub fn hover_utility(&mut self, p: Option<[f32; 2]>) {
        self.utility_hover = p.and_then(|p| self.utility_at(p));
    }

    /// The Utility Bars' cell under the mouse (`hover_utility`) named over it
    /// as the equipment bar's is: an item slot's item, a weapon set's name, an
    /// empty item slot "Empty item slot"; kept on `screen` (its left and right).
    pub fn draw_utility_hover_name(&self, vui: &Vui, r: &mut dyn Raster, screen: Option<[i32; 2]>, name: &dyn Fn(u32, i64) -> Vec<u16>) {
        let Some((menu, n)) = self.utility_hover else { return };
        let Some(&(_, _, c)) = self.utility_hits.iter().find(|&&(m, i, _)| m == menu && i == n) else { return };
        let e = self.defs[menu].entries.get(n.max(0) as usize).copied().unwrap_or_default();
        let mut text = if e.msg == 0 || e.id < 0 { Vec::new() } else { name(e.msg, e.id) };
        if text.is_empty() && matches!(menu, ITEMS | SECOND_ITEMS) {
            text = crate::ui::wide("Empty item slot");
        }
        if text.is_empty() {
            return;
        }
        let half = r.string_width(&text) / 2;
        let mut x = (c[0] + c[2]) / 2;
        if let Some([lo, hi]) = screen {
            x = x.min(hi - half).max(lo + half);
        }
        let y = c[1] - r.point_size() / 2 - 4;
        vui.draw_centered_string_ex(r, &text, x, y, [1.0; 4], 0, true);
    }

    /// Each item quick slot's item's own icon (`Entry::art`) out of the
    /// inventory, as `build` put the items on the slots: `VIClient::ItemIcon`
    /// with the expansion's `flags` (`inventory::item_icon`).
    pub fn set_item_art(&mut self, inventory: &ItemList, flags: u32) {
        for e in &mut self.defs[ITEMS].entries {
            e.art = if e.msg == 0x2030000 { inventory.items.get(e.id.max(0) as usize).map_or(-1, |it| crate::inventory::item_icon(it, flags) as i32) } else { -1 };
        }
    }

    pub fn set_second_item_entries(&mut self, inventory: &ItemList, slots: [Option<usize>; crate::itemquickbar::SLOTS], flags: u32) {
        for (slot, (entry, index)) in self.defs[SECOND_ITEMS].entries.iter_mut().zip(slots).enumerate() {
            *entry = index.and_then(|i| inventory.items.get(i)).map_or_else(Entry::default, |item| Entry {
                msg: crate::itemquickbar::USE,
                id: slot as i64,
                art: crate::inventory::item_icon(item, flags) as i32,
                count: index.and_then(|i| crate::barcounts::item(inventory, i)).unwrap_or(-1),
                ..Entry::default()
            });
        }
    }

    /// The Utility Bars' cell at frame point `p` (in their own place, as
    /// `draw_utility` drew them): its menu and entry.
    pub fn utility_at(&self, p: [f32; 2]) -> Option<(usize, i32)> {
        let (x, y) = (p[0] as i32, p[1] as i32);
        self.utility_hits.iter().find(|(_, _, c)| (c[0]..c[2]).contains(&x) && (c[1]..c[3]).contains(&y)).map(|&(m, n, _)| (m, n))
    }

    /// A pointer on the Utility Bars at `p` (their place): a cell makes its
    /// bar the one up and its entry the selection, and is used, as a stacked
    /// bar's cell is (`point`).
    pub fn point_utility(&mut self, p: [f32; 2]) -> Option<Key> {
        if !self.stacked {
            return None;
        }
        let (menu, n) = self.utility_at(p)?;
        self.pad_cell = None;
        self.sel = menu as i32;
        self.menus[menu].sel = n;
        Some(Key::Use)
    }

    /// The Utility Bars are not drawn (the stacked bars are not): their
    /// cells forgotten, so no pointer finds them.
    pub fn hide_utility(&mut self) {
        self.utility_hits.clear();
        self.utility_hover = None;
        self.equipment_hits.clear();
        self.equipment_hover = None;
    }

    /// The entry a key's bar's slot shows (`binds::bar_slot`, `key_menu`: the
    /// ability bars, bar 0 menu 0, bar 1 menu 1, bars 2 and 3 menus 4 and 5;
    /// then the item quick slots and the weapon sets), when it holds something
    /// to use.
    pub fn slot_entry(&self, bar: usize, slot: usize) -> Option<(u32, i64)> {
        let menu = key_menu(bar)?;
        let e = self.defs[menu].entries.get(slot).copied()?;
        e.usable().then_some((e.msg, e.id))
    }

    /// What is on slot `slot` of a key's bar (`Play::bar_slot_key`'s count, a
    /// computer's rows three and four too): none past the bar's end.
    pub fn bar_entry(&self, bar: usize, slot: usize) -> Option<Entry> {
        let def = match bar.checked_sub(PC_ACTION_BAR) {
            Some(row) if row < self.pc_defs.len() => &self.pc_defs[row],
            _ => &self.defs[key_menu(bar)?],
        };
        def.entries.get(slot).copied()
    }

    /// The headset's spell ring (`vr::ring`): `page`'s slots round `mid`, each
    /// as its bar draws it with its name under it, `pick` outlined and named
    /// whole at the foot, the page's title in the middle. Nothing is noted for
    /// the pointer.
    pub fn draw_ring(&self, vui: &Vui, r: &mut dyn Raster, mid: [i32; 2], page: &crate::vr::ring::Page, pick: Option<usize>, name: &dyn Fn(u32, i64) -> Vec<u16>) {
        use crate::vr::ring::{OUT, SLOTS, slot_at};
        // a dark disc, so it reads against snow and sky
        const PARTS: usize = 48;
        let rim = |k: usize| {
            let (s, c) = (k as f32 / PARTS as f32 * std::f32::consts::TAU).sin_cos();
            [mid[0] + (OUT * s).round() as i32, mid[1] - (OUT * c).round() as i32]
        };
        for k in (0..PARTS).step_by(2) {
            r.fill_fan([0.02, 0.03, 0.06, 0.55], [mid, rim(k), rim(k + 1), rim(k + 2)]);
        }
        let frame = vui.entry(29);
        let s = stacked_px;
        let (cw, ch) = (s(CELL[0]), s(CELL[1]));
        for n in 0..SLOTS {
            let Some(e) = self.bar_entry(page.bar, page.first + n) else { continue };
            let [dx, dy] = slot_at(n);
            let at = [mid[0] + dx - cw / 2, mid[1] + dy - ch / 2];
            let cell = [at[0], at[1], at[0] + cw, at[1] + ch];
            let inside = [at[0] + 2, at[1] + 2, cw - 4, ch - 4];
            r.stretch_blit(vui.entry_id(&frame), 0, at, [cw, ch], frame.uv0, frame.uv1, 3, if e.usable() { 1.0 } else { 0.4 });
            if e.usable() {
                if matches!(e.msg, 0x2030000 | crate::itemquickbar::USE) {
                    if !draw_art(r, e.art, [at[0] + cw / 2, at[1] + ch / 2], [s(ART_SIZE[0]), s(ART_SIZE[1])], 1.0) {
                        let icons = if self.live { SLOT_ICONS_LIVE } else { SLOT_ICONS };
                        let size = vui.entry(icons[n.min(3)]).uv1.map(s);
                        vui.blit_ex_size(r, icons[n.min(3)], [at[0] + (cw - size[0]) / 2, at[1] + (ch - size[1]) / 2], size, 3, 1.0, 0);
                    }
                } else if e.msg == crate::gear::MSG {
                    for id in [e.x08, e.icon2] {
                        if id != -1 {
                            r.stretch_blit(id as u32, 0, [at[0] + s(7), at[1] + s(2)], [s(22), s(22)], [0, 0], [22, 22], 3, 1.0);
                        }
                    }
                } else {
                    let icon = draw_stacked_icon(vui, r, e, at, true);
                    if let Some(m) = self.macro_names.get(&e.id).filter(|_| e.msg == crate::macrogems::MSG) {
                        draw_macro_gem(r, inside, m, 1.0, false);
                    }
                    if e.msg == 0x8060000 {
                        if self.auto.contains(&e.id) {
                            draw_auto_mark(r, icon, 1.0);
                        }
                        if let Some(left) = self.cooldowns.left(e.id) {
                            draw_cooldown(vui, r, inside, left);
                        }
                    }
                }
                draw_count(r, &e, cell, 1.0);
                ring_text(r, &name(e.msg, e.id), [mid[0] + dx, cell[3] + 1], 0.5, if n == 0 { 100 } else { 65 }, if pick == Some(n) { [1.0, 0.85, 0.3, 1.0] } else { [1.0; 4] });
            }
            if pick == Some(n) {
                for k in 0..2 {
                    outline(r, [cell[0] - k, cell[1] - k, cell[2] + k, cell[3] + k], slot_highlight());
                }
            }
        }
        ring_text(r, &crate::ui::wide(page.title), [mid[0], mid[1] - 6], 0.62, 60, [0.75, 0.85, 1.0, 1.0]);
        let whole = pick.and_then(|n| self.bar_entry(page.bar, page.first + n)).filter(Entry::usable).map(|e| name(e.msg, e.id));
        if let Some(whole) = whole {
            ring_text(r, &whole, [mid[0], mid[1] + OUT as i32 + 3], 0.8, 260, [1.0, 0.85, 0.3, 1.0]);
        }
    }

    /// A pointer at frame point `p`, in the menu's own place (before a wide
    /// window moves it out to the right, or a tall one up to its top; the
    /// client's own, as the game takes the pad and the keyboard): on an
    /// entry of the menu up, that entry selected and the key that uses it;
    /// on the title bar, the next menu (as the d-pad's right). With the bars
    /// stacked (`stacked`), `p` is in the chat box's place: a slot's cell
    /// makes its bar the one up and its entry the selection, and is used.
    pub fn point(&mut self, p: [f32; 2]) -> Option<Key> {
        if self.stacked {
            let (menu, n) = self.stacked_at(p)?;
            if menu >= MENUS { return None; }
            self.pad_cell = None;
            self.sel = menu as i32;
            self.menus[menu].sel = n;
            return Some(Key::Use);
        }
        let k = self.up();
        let at = self.menus[k].pos;
        let (x, y) = (p[0] as i32, p[1] as i32);
        if (at[0]..at[0] + 162).contains(&x) && (at[1]..at[1] + 28).contains(&y) {
            return Some(Key::Right);
        }
        let n = self.row_at(p)?;
        self.menus[k].sel = n;
        Some(Key::Use)
    }

    /// The entry of the menu up under frame point `p` (as `point` reads it),
    /// its index in the menu; the selection left as it is.
    fn row_at(&self, p: [f32; 2]) -> Option<i32> {
        let k = self.up();
        let count = self.defs[k].count;
        let m = &self.menus[k];
        let at = m.pos;
        let (x, y) = (p[0] as i32, p[1] as i32);
        // the carousel from the selection down: a list's (a bar's) rows 31
        // apart from (+163, -4), the stack's slots and the sets 32 apart from
        // (+169, +3)
        let (x0, y0, w, step) = if matches!(k, ITEMS | SECOND_ITEMS | GEAR) { (at[0] + 169, at[1] + 3, 28, 32) } else { (at[0] + 163, at[1] - 4, 36, 31) };
        let row = (y - y0).div_euclid(step);
        if count <= 0 || !(x0..x0 + w).contains(&x) || !(0..count).contains(&row) {
            return None;
        }
        Some((m.sel + row).rem_euclid(count))
    }

    /// The ability under frame point `p` on a bar (`point`'s place), its id:
    /// what a right click or a long press makes auto (`autocast`).
    pub fn ability_at(&self, p: [f32; 2]) -> Option<i64> {
        let (menu, n) = if self.stacked { self.stacked_at(p)? } else { (self.up(), self.row_at(p)?) };
        let def = if menu < MENUS { &self.defs[menu] } else { &self.pc_defs[menu - MENUS] };
        let e = def.entries.get(n as usize).copied()?;
        (e.msg == 0x8060000 && e.icon2 != -1).then_some(e.id)
    }

    /// The ability selected on the bar up, its id (○ or E held on it: `autocast`).
    pub fn selected_ability(&self) -> Option<i64> {
        // the third and fourth rows' cell the d-pad stands on, as `key` uses it
        if let Some((m, n)) = self.pad_cell {
            let e = self.pc_defs.get(m.wrapping_sub(MENUS)).and_then(|d| d.entries.get(n.max(0) as usize)).copied()?;
            return (e.msg == 0x8060000 && e.icon2 != -1).then_some(e.id);
        }
        let k = self.up();
        let e = self.defs[k].entries.get(self.menus[k].sel.max(0) as usize).copied()?;
        (e.msg == 0x8060000 && e.icon2 != -1).then_some(e.id)
    }

    /// A key in play: the menu up takes up, down and use (lit for 20 s);
    /// left and right switch menus round the carousel (menu 1 only with the
    /// second bar, menus 4 and 5 with bars 3 and 4, menu 3 only with the
    /// sets). Returns what was used:
    /// (message, id). `switch`: left and right go round the menus
    /// (`VIWndGame::Interact` and `Attack`, play's alone); without it they
    /// only light the menu up. Stacked (`stacked`, the module's doc) the bars
    /// lie across: left and right walk the bar up as up and down walk the
    /// carousel's, and up and down go round the menus (up the one before, the
    /// bar above), or only light it, as left and right do the carousel's.
    pub fn key(&mut self, key: Key, now: i64, bars: Bars, switch: bool, cues: &mut Vec<crate::sound::Cue>) -> Option<(u32, i64)> {
        // Stacked, with the cells' places known (`note_nav`): the d-pad goes
        // to the cell that lies that way on the screen, wherever Move HUD put
        // each bar, the PC interface's third and fourth rows too. Up and down
        // (a bar to another) as `switch` has the carousel's left and right.
        if self.stacked && key != Key::Use {
            let along = matches!(key, Key::Left | Key::Right);
            if let Some((m, n)) = self.nav_step(key).filter(|_| along || switch) {
                cues.push(crate::sound::Cue::Ui(11));
                if m < MENUS {
                    self.pad_cell = None;
                    self.sel = m as i32;
                    self.menus[m].sel = n;
                } else {
                    self.pad_cell = Some((m, n));
                }
                self.relight(now);
                self.menus[self.up()].alpha = 1.0;
                return None;
            }
            self.pad_cell = None;
        }
        if key == Key::Use && let Some((m, n)) = self.pad_cell {
            let e = self.pc_defs.get(m.wrapping_sub(MENUS)).and_then(|d| d.entries.get(n.max(0) as usize)).copied().unwrap_or_default();
            let up = self.up();
            (self.menus[up].lit, self.menus[up].time) = (1, now + 20000);
            return (e.msg != 0 && e.id >= 0).then_some((e.msg, e.id));
        }
        let key = if self.stacked { across(key) } else { key };
        let k = self.up();
        let def = self.defs[k].clone();
        let m = &mut self.menus[k];
        let mut used = None;
        match key {
            Key::Use => {
                let e = def.entries.get(m.sel.max(0) as usize).copied().unwrap_or_default();
                if e.msg != 0 && e.id >= 0 {
                    used = Some((e.msg, e.id));
                }
            }
            Key::Up => m.step(&def, -1, cues),
            Key::Down => m.step(&def, 1, cues),
            Key::Right | Key::Left => {}
        }
        m.lit = 1;
        m.time = now + 20000;
        match key {
            _ if !switch => {}
            // VIWndGame::Interact: the next menu round
            Key::Right => {
                self.sel = self.round(1, bars) as i32;
                self.relight(now);
            }
            // VIWndGame::Attack: the one before
            Key::Left => {
                self.sel = self.round(-1, bars) as i32;
                self.relight(now);
            }
            _ => {}
        }
        used
    }

    /// Whether `key` walks the bar up, not the round of the bars (`key`): the
    /// directions Hold to Scroll keeps going.
    pub fn walks(&self, key: Key) -> bool {
        matches!(if self.stacked { across(key) } else { key }, Key::Up | Key::Down)
    }

    /// The menu `d` (1, -1) round the carousel from the one up, past those
    /// not shown: the disc's 0, 1, 2 with the second bar, 0 and 2 without
    /// (`Interact`'s and `Attack`'s switches), the live client's sets after
    /// the items (its `Interact` 0x0135E680: 0, 1 or 2, 2, 3, 0; its `Attack`
    /// the other way round), and the client's bars 3 and 4 between bar 2 and
    /// the items.
    fn round(&self, d: i32, bars: Bars) -> usize {
        let n = ORDER.len() as i32;
        let at = ORDER.iter().position(|&k| k == self.up()).unwrap_or(0) as i32;
        (1..n).map(|i| ORDER[(at + d * i).rem_euclid(n) as usize]).find(|&k| shown(k, bars)).unwrap_or(0)
    }

    /// The focus passing from one HUD menu to another relights it
    /// (`VIWndHUDMenu::OnMessage` 295).
    fn relight(&mut self, now: i64) {
        let m = &mut self.menus[self.up()];
        m.lit = 1;
        m.alpha = 0.3;
        m.time = now + 20000;
    }
}

/// A key on the stacked bars, which lie across (`HudMenus::key`; petition
/// 2457), as the carousel's column takes it: left and right walk the bar
/// (the column's up and down), up and down go round the bars (its left and
/// right).
fn across(key: Key) -> Key {
    match key {
        Key::Left => Key::Up,
        Key::Right => Key::Down,
        Key::Up => Key::Left,
        Key::Down => Key::Right,
        Key::Use => Key::Use,
    }
}

/// Spell Bar Opacity's percent (ticket 1953) as the stacked bars' frames'
/// alpha: 100 the frames as before, 0 none drawn.
pub fn frame_alpha(percent: u8) -> f32 {
    percent.min(100) as f32 / 100.0
}

#[cfg(test)]
mod tests {
    #[test]
    fn pc_gems_draw_the_server_back_then_front_within_each_cell() {
        use vi::ui::Raster;
        #[derive(Default)]
        struct Rec(Vec<(u32, [i32; 2], [i32; 2], [i32; 2])>, Option<u32>);
        impl Raster for Rec {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, id: u32, _: u32, at: [i32; 2], size: [i32; 2], _: [i32; 2], uv: [i32; 2], _: i32, _: f32) { self.0.push((id, at, size, uv)); }
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
            fn string_width(&self, s: &[u16]) -> i32 { s.len() as i32 * 8 }
            fn point_size(&self) -> i32 { 16 }
            fn viewport(&self) -> [i32; 4] { [0, 0, 640, 448] }
            fn set_viewport(&mut self, _: [i32; 4]) {}
            fn has(&self, id: u32) -> bool { self.1 != Some(id) }
        }
        let vui = crate::pointer::testing::vui();
        let mut h = super::HudMenus::default();
        let mut abilities = std::collections::BTreeMap::new();
        for (id, slot, back, front) in [(1, 0, 0x12345678, 0x22345678), (2, 20, 0x12345679, 0x22345679), (3, 1, -1, 0x2234567a), (4, 2, 0, 0x2234567b)] {
            abilities.insert(id, net::dump::Ability { id, slot, valid: 1, icon_back: back, icon_front: front, ..Default::default() });
        }
        let bars = super::Bars { abilities: 4, gear: false, second_item_bar: false };
        h.build(&abilities, &Default::default(), &Default::default(), bars);
        h.sync_pc_slots(&abilities, None);
        let mut r = Rec::default();
        h.draw_pc_bars(&vui, &mut r, 440, 150, bars, 4);
        for (menu, slot, back, front) in [(0, 0, 0x12345678, 0x22345678), (super::MENUS, 0, 0x12345679, 0x22345679)] {
            let b = r.0.iter().position(|v| v.0 == back).expect("server gem back");
            let f = r.0.iter().position(|v| v.0 == front).expect("server front icon");
            assert!(b < f, "back must be drawn before front");
            assert_eq!(r.0[b].3, [46, 34]);
            assert_eq!(r.0[f].3, [22, 22]);
            let cell = h.stacked_hits.iter().find(|&&(m, n, _)| m == menu && n == slot).unwrap().2;
            for (_, at, size, _) in [r.0[b], r.0[f]] {
                assert!(at[0] >= cell[0] && at[1] >= cell[1] && at[0] + size[0] <= cell[2] && at[1] + size[1] <= cell[3]);
            }
        }
        assert!(r.0.iter().any(|v| v.0 == 0x2234567a && v.2 == [21, 21]), "a missing back keeps the original full front size");
        assert!(r.0.iter().any(|v| v.0 == 0x2234567b && v.2 == [21, 21]), "a zero back keeps the original full front size");
        r.0.clear();
        r.1 = Some(0x12345678);
        h.draw_pc_bars(&vui, &mut r, 440, 150, bars, 4);
        assert!(!r.0.iter().any(|v| v.0 == 0x12345678), "an unloaded back is not drawn");
        assert!(r.0.iter().any(|v| v.0 == 0x22345678 && v.2 == [21, 21]), "an unloaded back restores the full-size front");
        r.1 = None;
        r.0.clear();
        h.draw_stacked(&vui, &mut r, 320, 200, bars, super::Layout::Stacked);
        assert!(!r.0.iter().any(|v| v.0 == 0x12345678 || v.0 == 0x12345679), "controller bar drawing stays unchanged");
        r.0.clear();
        h.sync_pc_slots(&abilities, Some(1));
        h.draw_pc_bars(&vui, &mut r, 440, 150, bars, 4);
        assert!(!r.0.iter().any(|v| v.0 == 0x12345678 || v.0 == 0x22345678), "pickup clears the source art");
        r.0.clear();
        super::draw_cursor_gem(&vui, &mut r, &abilities[&1], [638.0, 446.0], [0.0, 0.0, 640.0, 448.0]);
        assert_eq!(r.0.iter().map(|v| v.0).collect::<Vec<_>>(), [0x12345678, 0x22345678]);
        assert!(r.0.iter().all(|(_, at, size, _)| at[0] + size[0] < 638 && at[1] + size[1] < 446), "the gem stays visible at the pointer near the edge");
    }
    /// A slot's key label and its shadow stay in the cell's top half at any
    /// Hotkey Label Size, and it always has its key: Shift+1's 1 was cut off
    /// ("S.."). Only a key itself too long is cut.
    #[test]
    fn pc_key_labels_stay_in_the_top_half_and_keep_their_key() {
        use vi::ui::Raster;
        let r = crate::pointer::testing::NullRaster;
        let text = |s: &[u16]| String::from_utf16_lossy(s);
        for cell in [[150, 390, 184, 419], [456, 419, 490, 448]] {
            for most in [1.0, 0.6, 0.4] {
                for (key, want) in [("1", "1"), ("f12", "F12"), ("shift+1", "Shift+1"), ("ctrl+0", "Ctrl+0"), ("ctrl+shift+9", "C+S+9"), ("alt+shift+f12", "A+S+F12"), ("ctrl++", "Ctrl++"), ("ctrl+alt+shift+f12", "C+A+S+F12"), ("ctrl+alt+shift+pagedown", "CASPgDn"), ("shift+pagedown", "S+PgDn"), ("ctrl+shift+pagedown", "C+S+PgDn"), ("shift+mouse4", "S+M4"), ("backspace", "Backspace")] {
                    let (at, scale, s) = super::shortcut_label(&r, cell, key, most).expect("a label fits");
                    assert_eq!(text(&s), want, "{key} at {most}");
                    assert!(scale <= most && scale >= 0.4, "{key}: {scale}");
                    let end = super::shortcut_shadow(scale);
                    assert!(at[0] >= cell[0] as f32 && at[1] >= cell[1] as f32);
                    assert!(at[0] + r.string_width(&s) as f32 * scale + end <= cell[2] as f32);
                    assert!(at[1] + r.point_size() as f32 * scale + end <= (cell[1] + cell[3]) as f32 / 2.0 + 0.01, "{key} at {most} runs under the half");
                }
            }
        }
        let (_, scale, s) = super::shortcut_label(&r, [0, 0, 34, 29], "ctrl+alt+shift+unheardof", 1.0).unwrap();
        assert!(text(&s).starts_with("CASUNH") && text(&s).ends_with("..") && scale == 0.4, "{:?}", text(&s));
        assert!(r.string_width(&s) as f32 * scale <= 29.0);
        assert!(super::shortcut_label(&r, [0, 0, 5, 29], "1", 1.0).is_none(), "no room across");
        assert!(super::shortcut_label(&r, [0, 0, 34, 2], "1", 1.0).is_none(), "nor down");
    }
    /// Spell Cooldowns (petition 2946): a lockout counts down from when it
    /// came, is gone at its end and at the server's 0, and only while shown;
    /// the seconds round up; the swipe covers the whole icon at the start,
    /// half of it half way (the left half: the hand has swept the right
    /// clear), none at the end. The control: a lockout from the clock's
    /// future (a wrap) shows nothing.
    #[test]
    fn cooldowns_count_down_and_sweep() {
        let mut c = super::Cooldowns { now: 1000, shown: true, ..Default::default() };
        c.set(7, 10_000, 1000);
        assert_eq!(c.left(7), Some((1.0, 10_000)));
        c.now = 6000;
        assert_eq!(c.left(7), Some((0.5, 5000)));
        c.shown = false;
        assert_eq!(c.left(7), None, "Spell Cooldowns off");
        c.shown = true;
        c.now = 11_000;
        assert_eq!(c.left(7), None, "its time up");
        c.now = 2000;
        c.set(7, 0, 2000);
        assert_eq!(c.left(7), None, "the server's end");
        c.set(8, 3000, 5000);
        assert_eq!(c.left(8), None, "the control: from the future");
        assert_eq!((super::cooldown_text(4001), super::cooldown_text(1), super::cooldown_text(89_000), super::cooldown_text(150_000), super::cooldown_text(7_200_000)), ("5".into(), "1".into(), "89".into(), "3m".into(), "2h".into()));
        let area = |t: &[[[f32; 2]; 3]]| t.iter().map(|[m, a, b]| ((a[0] - m[0]) * (b[1] - m[1]) - (b[0] - m[0]) * (a[1] - m[1])).abs() / 2.0).sum::<f32>();
        let rect = [10, 20, 22, 22];
        assert!((area(&super::swipe_triangles(rect, 1.0)) - 484.0).abs() < 0.5, "the whole icon");
        let half = super::swipe_triangles(rect, 0.5);
        assert!((area(&half) - 242.0).abs() < 0.5, "half");
        assert!(half.iter().flatten().all(|p| p[0] <= 21.0 + 0.01), "the left half dark");
        assert!(area(&super::swipe_triangles(rect, 0.0)) < 0.01, "none");
    }

    /// Heirloom petition 3012: a press that cast again as its lockout came
    /// ready, the server's end of the old lockout (on its tick after) comes
    /// after the new one and is kept out: the badge and the sweep stay; the
    /// new lockout's own end, at its time, clears them. The control: an end
    /// at its time, and one with no lockout kept, are taken.
    #[test]
    fn a_stale_lockout_end_keeps_the_new_one() {
        let mut c = super::Cooldowns { now: 0, shown: true, ..Default::default() };
        let mut held = 0;
        assert!(c.came(7, &mut held, 5000, 0));
        assert!(c.came(7, &mut held, 0, 5050), "its own end, a trip late");
        assert_eq!(held, 0);
        // pressed fast as it came ready: cast again before the old one's end
        assert!(c.came(7, &mut held, 5000, 5000));
        assert!(!c.came(7, &mut held, 0, 5040), "the old one's end, after the new");
        c.now = 5100;
        assert_eq!((held, c.left(7).map(|l| l.1)), (5000, Some(4900)), "badge and sweep kept");
        assert!(c.came(7, &mut held, 0, 9600), "the new one's end, near its time");
        c.now = 9600;
        assert_eq!((held, c.left(7)), (0, None));
        assert!(c.came(8, &mut held, 0, 100), "the control: nothing kept");
        let mut h8 = 4000;
        assert!(c.came(8, &mut h8, 0, 100), "the control: a lockout with no timer kept");
    }

    /// Heirloom petition 3821: a swallowed end clears at its own time. A
    /// lockout whose start came late (here 2 s) has its own end kept out as
    /// stale (3012's guard, unchanged), and no other end follows: a second
    /// past its kept time it is let go, the badge with it. The 3012 case
    /// keeps its badge until then; the controls: none let go before the
    /// second is up, one already ended is not named, and a lockout begun
    /// before the session's clock wrapped is counted round the wrap.
    #[test]
    fn a_swallowed_end_clears_at_its_own_time() {
        let mut c = super::Cooldowns { now: 0, shown: true, ..Default::default() };
        let mut held = 0;
        // the start held back 2 s: kept from 2000 to 7000; the server's end at 5000
        assert!(c.came(7, &mut held, 5000, 2000));
        assert!(!c.came(7, &mut held, 0, 5000), "3012's guard: kept out");
        assert_eq!(held, 5000);
        assert!(c.overdue(7000).is_empty(), "its kept time just up");
        assert!(c.overdue(8000).is_empty(), "the second's margin");
        assert_eq!(c.overdue(8001), vec![7], "a second past its own time");
        c.now = 8001;
        assert_eq!(c.left(7), None);
        assert!(c.overdue(9000).is_empty(), "named once");
        // the 3012 case: the new lockout's badge kept to its own end
        let mut h9 = 0;
        assert!(c.came(9, &mut h9, 5000, 10_000));
        assert!(!c.came(9, &mut h9, 0, 10_040));
        assert!(c.overdue(14_000).is_empty(), "the new lockout still running");
        assert!(c.came(9, &mut h9, 0, 15_050), "its own end");
        assert!(c.overdue(20_000).is_empty(), "an ended lockout is not named");
        // begun just before the clock wrapped (u32), 3 s gone after it
        let wrap = 1_i64 << 32;
        let mut h10 = 0;
        assert!(c.came(10, &mut h10, 1000, wrap - 1000));
        assert!(c.overdue(500).is_empty(), "1.5 s gone");
        assert_eq!(c.overdue(2001), vec![10]);
    }

    /// Hotkey Label Size % (petition 2945): it is the most a label is drawn
    /// at, so a smaller one shrinks it, and 100 leaves it filling its half.
    #[test]
    fn hotkey_labels_shrink_with_their_size() {
        let r = crate::pointer::testing::NullRaster;
        let at = |most| super::shortcut_label(&r, [150, 390, 184, 419], "1", most).unwrap().1;
        assert!(at(1.0) > 0.6 && at(1.0) < 1.0);
        assert_eq!((at(0.5), at(0.4)), (0.5, 0.4));
    }
    #[test]
    fn pc_pairs_real_menus_and_keeps_packed_slots_accessible() {
        let vui = crate::pointer::testing::vui();
        let mut r = crate::pointer::testing::NullRaster;
        let mut h = super::HudMenus::default();
        h.defs[0].count = 7;
        h.stacked = true;
        h.draw_pc_bars(&vui, &mut r, 440, 150, super::Bars { abilities: 4, gear: false, second_item_bar: false }, 2);
        assert_eq!(h.stacked_hits.len(), 22);
        let cell = |m, n| h.stacked_hits.iter().find(|&&(menu, slot, _)| menu == m && slot == n).unwrap().2;
        let (a, b, c, d, packed) = (cell(0, 0), cell(1, 0), cell(4, 0), cell(5, 0), cell(0, 5));
        assert_eq!(a[1], b[1]);
        assert_eq!(c[1], d[1]);
        assert_eq!(b[0] - a[0], 5 * (a[2] - a[0]));
        assert!(packed[1] < c[1] && c[1] < a[1]);
        assert_eq!(h.stacked_at([(b[0] + 1) as f32, (b[1] + 1) as f32]), Some((1, 0)));
        h.defs[0].count = 5;
        h.draw_pc_bars(&vui, &mut r, 440, 150, super::Bars { abilities: 1, gear: false, second_item_bar: false }, 4);
        assert_eq!(h.stacked_hits.len(), 40, "even a five-gem server has four aligned ten-cell rows");
        let primary_four = h.stacked_hits.iter().find(|c| c.0 == 0 && c.1 == 0).unwrap().2;
        h.draw_pc_bars(&vui, &mut r, 440, 150, super::Bars { abilities: 1, gear: false, second_item_bar: false }, 1);
        let primary_one = h.stacked_hits.iter().find(|c| c.0 == 0 && c.1 == 0).unwrap().2;
        assert_eq!(primary_one, primary_four, "primary gem stays in place as rows are added");
        h.draw_pc_bars(&vui, &mut r, 440, 150, super::Bars { abilities: 1, gear: false, second_item_bar: false }, 4);
        for menu in [0, 1, 4, 5, super::MENUS, super::MENUS + 1] {
            let expected = if menu >= super::MENUS { 10 } else { 5 };
            assert_eq!(h.stacked_hits.iter().filter(|c| c.0 == menu).count(), expected);
        }
    }

    #[test]
    fn pc_slots_show_only_confirmed_equipped_spells() {
        let mut h = super::HudMenus::default();
        let mut abilities = std::collections::BTreeMap::new();
        for slot in [19, 20, 29, 30, 39, 40] {
            abilities.insert(slot, net::dump::Ability { id: slot, slot, valid: 1, icon_front: 5, ..Default::default() });
        }
        abilities.get_mut(&29).unwrap().lockout = 1;
        abilities.get_mut(&30).unwrap().valid = 0;
        h.sync_pc_slots(&abilities, None);
        assert_eq!(h.pc_defs[0].entries[0].id, 20);
        assert_eq!(h.pc_defs[0].entries[9].id, 29);
        assert_eq!(h.pc_defs[0].entries[9].x08, 61, "the server lockout badge is retained");
        assert_eq!(h.pc_defs[1].entries[0].msg, 0, "unconfirmed slot is empty");
        assert_eq!(h.pc_defs[1].entries[9].id, 39);
        abilities.get_mut(&20).unwrap().valid = 0;
        abilities.get_mut(&30).unwrap().valid = 1;
        h.sync_pc_slots(&abilities, None);
        assert_eq!(h.pc_defs[0].entries[0].msg, 0, "unmemorization clears the old cell");
        assert_eq!(h.pc_defs[1].entries[0].id, 30, "the acknowledgement fills the new cell");
    }

    #[test]
    fn equipment_hover_and_pad_focus_name_the_separate_set() {
        let vui = crate::pointer::testing::vui();
        let mut r = crate::pointer::testing::Said::default();
        let mut h = super::HudMenus::default();
        h.stacked = true;
        h.defs[super::GEAR].entries[1] = super::Entry { msg: crate::gear::MSG, id: 1, icon2: 42, x08: -1, ..super::Entry::default() };
        h.draw_equipment(&vui, &mut r, super::Bars { abilities: 4, gear: true, second_item_bar: false }, [469, 306]);
        let cell = h.equipment_hits.iter().find(|(_, n, _)| *n == 1).unwrap().2;
        let point = [(cell[0] + 1) as f32, (cell[1] + 1) as f32];
        let name = |msg, id| if msg == crate::gear::MSG && id == 1 { crate::ui::wide("Shield Set") } else { Vec::new() };
        h.hover_equipment(Some(point));
        h.draw_equipment_name(&vui, &mut r, 10, None, &name);
        assert!(r.0.iter().any(|s| s == "Shield Set"));
        h.hover_equipment(None);
        h.named = true;
        h.sel = super::GEAR as i32;
        h.menus[super::GEAR].sel = 1;
        h.menus[super::GEAR].lit = 1;
        h.menus[super::GEAR].time = 100;
        r.0.clear();
        h.draw_equipment_name(&vui, &mut r, 10, None, &name);
        assert!(r.0.iter().any(|s| s == "Shield Set"), "pad focus names the same actual set");
        assert_eq!(h.point_equipment(point), Some(super::Key::Use));
    }
    use super::*;
    use crate::gear::{BARE_HANDS, MSG};
    use net::dump::{Item, NetItem};

    const DISC: Bars = Bars { abilities: 2, gear: false, second_item_bar: false };
    const LIVE: Bars = Bars { abilities: 2, gear: true, second_item_bar: false };

    /// The auto mark (`autocast`): an "A" drawn on an auto ability's row
    /// alone, none without the mark; a right click's row read without
    /// moving the selection.
    #[test]
    fn auto_abilities_are_marked_and_found_under_the_pointer() {
        struct Texts(Vec<Vec<u16>>);
        impl Raster for Texts {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16]) {
                self.0.push(s.to_vec());
            }
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16], _: u32) {
                self.0.push(s.to_vec());
            }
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
        let vui = crate::pointer::testing::vui();
        let mut h = HudMenus::default();
        let ab = |id: i64| Entry { icon2: 5, x08: -1, msg: 0x8060000, id, ..Entry::default() };
        h.defs[0] = MenuDef { count: 5, entries: vec![ab(11), ab(12), ab(13), Entry::default(), Entry::default()] };
        let name = |_: u32, _: i64| Vec::new();
        let marks = |h: &mut HudMenus| {
            let mut r = Texts(Vec::new());
            h.draw(&vui, &mut r, 0, &name);
            r.0.iter().filter(|t| t.as_slice() == [b'A' as u16]).count()
        };
        assert_eq!(marks(&mut h), 0, "control: none auto, no mark");
        h.auto = vec![12, 99];
        assert_eq!(marks(&mut h), 1, "the one auto on the bar marked");
        let at = h.menus[0].pos;
        h.menus[0].sel = 1;
        let row = |n: i32| [(at[0] + 170) as f32, (at[1] - 4 + 31 * n + 10) as f32];
        assert_eq!(h.ability_at(row(0)), Some(12), "the selection's row");
        assert_eq!(h.ability_at(row(1)), Some(13));
        assert_eq!(h.ability_at(row(2)), None, "an empty slot");
        assert_eq!(h.ability_at([(at[0] + 50) as f32, (at[1] + 10) as f32]), None, "the title bar");
        assert_eq!(h.menus[0].sel, 1, "the selection not moved");
        assert_eq!(h.selected_ability(), Some(12));
    }

    /// Stacked Spell Bars (ticket 1913): two rows of five cells, the first bar
    /// over the second, standing on the chat box's top, each 95% of a slot's
    /// frame, and no name drawn (the carousel's title, the control, draws the
    /// selection's); a click on a cell makes its bar the one up and uses its
    /// entry; a right click finds its ability; a bar's slot key finds its
    /// entry; with one bar, one row.
    #[test]
    fn the_stacked_bars_are_two_rows_with_no_name() {
        struct Rec(Vec<Vec<u16>>, Vec<([i32; 2], [i32; 2])>);
        impl Raster for Rec {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, at: [i32; 2], size: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {
                self.1.push((at, size));
            }
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16]) {
                self.0.push(s.to_vec());
            }
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16], _: u32) {
                self.0.push(s.to_vec());
            }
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
        let vui = crate::pointer::testing::vui();
        let mut h = HudMenus::default();
        let ab = |id: i64| Entry { icon2: 5, x08: -1, msg: 0x8060000, id, ..Entry::default() };
        h.defs[0] = MenuDef { count: 5, entries: vec![ab(11), ab(12), ab(13), Entry::default(), Entry::default()] };
        h.defs[1] = MenuDef { count: 5, entries: vec![Entry::default(), ab(22), Entry::default(), Entry::default(), ab(25)] };
        let name = |_: u32, _: i64| crate::ui::wide("Fire Bolt");
        let mut r = Rec(Vec::new(), Vec::new());
        h.draw(&vui, &mut r, 0, &name);
        assert!(!r.0.is_empty(), "the control: the carousel's title draws the name");
        let mut r = Rec(Vec::new(), Vec::new());
        h.stacked = true;
        h.draw_stacked(&vui, &mut r, 320, 216, DISC, Layout::Stacked);
        assert!(r.0.is_empty(), "no name popped up: {:?}", r.0);
        assert_eq!(h.stacked_hits.len(), 10);
        let hits = h.stacked_hits.clone();
        let cell = |m: usize, n: i32| hits.iter().find(|c| c.0 == m && c.1 == n).unwrap().2;
        let (a, b) = (cell(0, 0), cell(1, 0));
        let s = |v: i32| (v as f32 * STACKED_SCALE).round() as i32;
        assert_eq!([a[2] - a[0], a[3] - a[1]], [s(CELL[0]), s(CELL[1])], "95% of a slot's cell");
        assert!(a[3] <= b[1] && b[3] == 320 - STACKED_GAP, "the first bar over the second, on the chat box's panel: {a:?} {b:?}");
        assert_eq!((a[0], b[0]), (216, 216), "evenly, from the chat box's left");
        assert_eq!(cell(0, 4)[1], a[1], "a row");
        // icons drawn 21 for 22
        assert!(r.1.iter().any(|&(_, size)| size == [21, 21]));
        let mid = |c: [i32; 4]| [(c[0] + c[2]) as f32 / 2.0, (c[1] + c[3]) as f32 / 2.0];
        assert_eq!(h.point(mid(cell(1, 4))), Some(Key::Use));
        assert_eq!((h.sel, h.menus[1].sel), (1, 4), "bar 2 up, its fifth selected");
        assert_eq!(h.ability_at(mid(cell(0, 2))), Some(13));
        assert_eq!(h.ability_at(mid(cell(1, 0))), None, "an empty slot");
        assert_eq!(h.point([0.0, 0.0]), None);
        assert_eq!((h.slot_entry(0, 1), h.slot_entry(1, 4), h.slot_entry(1, 0), h.slot_entry(2, 0)), (Some((0x8060000, 12)), Some((0x8060000, 25)), None, None));
        h.draw_stacked(&vui, &mut r, 320, 216, Bars { abilities: 1, gear: false, second_item_bar: false }, Layout::Stacked);
        assert_eq!(h.stacked_hits.len(), 5, "one bar, one row");
        h.draw_stacked(&vui, &mut r, 320, 216, DISC, Layout::Columns);
        assert_eq!(h.stacked_hits, hits, "two bars: 2 Columns is one column of two, as Stacked");
    }

    /// Petition 2457: on the stacked bars, which lie across, left and right
    /// walk the bar up (round its five) and up and down go to the bar above
    /// and below, without the switch only lighting it; and played with a
    /// controller (`named`) the selection's name is drawn over the bars, at
    /// the selected cell, while the bar is lit, none past its 20 s or with a
    /// key or the mouse last. The controls: the carousel (not stacked) walks
    /// up and down and switches with left and right, as the game's.
    #[test]
    fn stacked_bars_walk_across_and_name_the_selection_for_a_controller() {
        struct Rec(Vec<([i32; 2], Vec<u16>)>);
        impl Raster for Rec {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, at: [i32; 2], _: [f32; 4], s: &[u16]) {
                self.0.push((at, s.to_vec()));
            }
            fn draw_centered_string(&mut self, at: [i32; 2], _: [f32; 4], s: &[u16], _: u32) {
                self.0.push((at, s.to_vec()));
            }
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
        let walk = |stacked: bool, keys: &[Key], switch: bool| {
            let mut h = HudMenus { stacked, ..Default::default() };
            for &k in keys {
                h.key(k, 0, DISC, switch, &mut Vec::new());
            }
            (h.sel, h.menus[0].sel, h.menus[1].sel)
        };
        // stacked: along the bar, then down to bar 2 (its own selection kept)
        assert_eq!(walk(true, &[Key::Right, Key::Right], true), (0, 2, 0), "right walks the bar");
        assert_eq!(walk(true, &[Key::Left], true), (0, 4, 0), "left from the first goes round to the fifth");
        assert_eq!(walk(true, &[Key::Down], true), (1, 0, 0), "down: the bar below");
        assert_eq!(walk(true, &[Key::Down, Key::Up], true), (0, 0, 0), "up: the bar above");
        assert_eq!(walk(true, &[Key::Down, Key::Right], true), (1, 0, 1), "along bar 2");
        assert_eq!(walk(true, &[Key::Down, Key::Up], false), (0, 0, 0), "without the switch up and down only light");
        assert_eq!(walk(true, &[Key::Right], false), (0, 1, 0), "and left and right still walk");
        // the controls: the carousel, the game's keys
        assert_eq!(walk(false, &[Key::Down, Key::Down], true), (0, 2, 0), "the carousel: down walks");
        assert_eq!(walk(false, &[Key::Right], true), (1, 0, 0), "the carousel: right switches");
        // the name, over the bars, at the selected cell
        let vui = crate::pointer::testing::vui();
        let ab = |id: i64| Entry { icon2: 5, x08: -1, msg: 0x8060000, id, ..Entry::default() };
        let named_in = |pad: bool, at: i64, screen: Option<[i32; 2]>| {
            let mut h = HudMenus { stacked: true, named: pad, ..Default::default() };
            h.defs[0] = MenuDef { count: 5, entries: vec![ab(11), ab(12), ab(13), Entry::default(), Entry::default()] };
            h.defs[1] = MenuDef { count: 5, entries: vec![ab(21), Entry::default(), Entry::default(), Entry::default(), Entry::default()] };
            h.key(Key::Right, 100, DISC, true, &mut Vec::new());
            let mut r = Rec(Vec::new());
            h.draw_stacked(&vui, &mut r, 320, 216, DISC, Layout::Stacked);
            assert!(r.0.is_empty(), "the bars draw no name themselves");
            let name = |msg: u32, id: i64| crate::ui::wide(&format!("{msg:x} {id}"));
            h.draw_name(&vui, &mut r, at, false, screen, &name);
            let cell = h.stacked_hits.iter().find(|c| c.0 == 0 && c.1 == 1).unwrap().2;
            let top = h.stacked_hits.iter().map(|c| c.2[1]).min().unwrap();
            (r.0, cell, top)
        };
        let named = |pad: bool, at: i64| named_in(pad, at, None);
        let (drawn, cell, top) = named(true, 5000);
        assert_eq!(drawn.len(), 2, "the name and its shadow: {drawn:?}");
        let (at, s) = &drawn[1];
        assert_eq!(String::from_utf16_lossy(s), "8060000 12", "the second slot's ability");
        assert!(at[1] < top && at[0] >= cell[0] && at[0] <= cell[2], "over the bars at the cell: {at:?} {cell:?} top {top}");
        assert!(named(true, 100 + 20001).0.is_empty(), "past the bar's 20 s lit: none");
        assert!(named(false, 5000).0.is_empty(), "a key or the mouse last: none (ticket 1913)");
        // petition 2547: the bars against the screen's right edge, the name
        // (the piece does not count it, so the bars stay) kept on the screen
        let half = "8060000 12".len() as i32 * 8 / 2;
        let mid = (cell[0] + cell[2]) / 2;
        let edge = mid + 10;
        let (drawn, _, _) = named_in(true, 5000, Some([0, edge]));
        assert_eq!(drawn[1].0[0], edge - half, "pulled in to end at the screen's edge: {drawn:?}");
        let (drawn, _, _) = named_in(true, 5000, Some([0, 4000]));
        assert_eq!(drawn[1].0[0], mid, "the control: room on the screen, over the cell");
    }

    /// The server owner's "stack 4 spell bars, or 2 columns of 2, side by
    /// side" (2026-11-18): with four bars, Stacked is four rows of five, bar
    /// 1 on top and bar 4 on the chat box, all from its left; 2 Columns is
    /// bars 1 and 2 at the left and bars 3 and 4 to their right past the gap,
    /// bar 3 level with bar 1, the lower rows on the chat box. A click on a
    /// third or fourth bar's cell makes that bar the one up and uses it; their
    /// slots' keys find their entries (`slot_entry`); three bars in columns
    /// leave bar 3 beside bar 1. Every cell's frame is drawn, at Spell Bar
    /// Opacity 0 too (unseen), so the moved piece is the whole block.
    #[test]
    fn four_bars_stack_or_stand_in_two_columns() {
        struct Rec(Vec<([i32; 2], [i32; 2], f32)>);
        impl Raster for Rec {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, at: [i32; 2], size: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, alpha: f32) {
                self.0.push((at, size, alpha));
            }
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
        crate::settings::testing::reset(false);
        let vui = crate::pointer::testing::vui();
        let mut h = HudMenus::default();
        let ab = |id: i64| Entry { icon2: 5, x08: -1, msg: 0x8060000, id, ..Entry::default() };
        let bar = |first: i64| MenuDef { count: 5, entries: (0..5).map(|n| if n == 2 { Entry::default() } else { ab(first + n) }).collect() };
        for (k, &menu) in BAR_MENUS.iter().enumerate() {
            h.defs[menu] = bar(10 * (k as i64 + 1));
        }
        h.stacked = true;
        let four = Bars { abilities: 4, gear: false, second_item_bar: false };
        let s = |v: i32| (v as f32 * STACKED_SCALE).round() as i32;
        let (cw, ch) = (s(CELL[0]), s(CELL[1]));
        let bottom = 320 - STACKED_GAP;

        let mut r = Rec(Vec::new());
        h.draw_stacked(&vui, &mut r, 320, 216, four, Layout::Stacked);
        assert_eq!(h.stacked_hits.len(), 20, "four bars of five");
        let hits = h.stacked_hits.clone();
        let cell = |hits: &[(usize, i32, [i32; 4])], m: usize, n: i32| hits.iter().find(|c| c.0 == m && c.1 == n).unwrap().2;
        for (k, &menu) in BAR_MENUS.iter().enumerate() {
            let c = cell(&hits, menu, 0);
            assert_eq!([c[0], c[1]], [216, bottom - ch * (4 - k as i32)], "bar {} in its row from the chat box's left", k + 1);
        }
        assert_eq!(cell(&hits, 5, 4)[3], bottom, "bar 4 on the chat box");
        assert_eq!(r.0.iter().filter(|&&(_, size, _)| size == [cw, ch]).count(), 20, "every cell's frame");

        let mut r = Rec(Vec::new());
        h.draw_stacked(&vui, &mut r, 320, 216, four, Layout::Columns);
        assert_eq!(h.stacked_hits.len(), 20);
        let hits = h.stacked_hits.clone();
        let right = 216 + (5.0 * CELL[0] as f32 * STACKED_SCALE).round() as i32 + s(COLUMN_GAP);
        let at = |m: usize| {
            let c = cell(&hits, m, 0);
            [c[0], c[1]]
        };
        assert_eq!((at(0), at(1)), ([216, bottom - 2 * ch], [216, bottom - ch]), "bars 1 and 2 at the left");
        assert_eq!((at(4), at(5)), ([right, bottom - 2 * ch], [right, bottom - ch]), "bars 3 and 4 beside them");
        assert!(cell(&hits, 0, 4)[2] < right, "the columns apart");
        let mid = |c: [i32; 4]| [(c[0] + c[2]) as f32 / 2.0, (c[1] + c[3]) as f32 / 2.0];
        assert_eq!(h.point(mid(cell(&hits, 5, 3))), Some(Key::Use));
        assert_eq!((h.sel, h.menus[5].sel), (5, 3), "bar 4 up, its fourth selected");
        assert_eq!(h.key(Key::Use, 0, four, false, &mut Vec::new()), Some((0x8060000, 43)));
        assert_eq!(h.ability_at(mid(cell(&hits, 4, 1))), Some(31));
        assert_eq!((h.slot_entry(2, 0), h.slot_entry(3, 4), h.slot_entry(3, 2), h.slot_entry(6, 0)), (Some((0x8060000, 30)), Some((0x8060000, 44)), None, None));

        // three bars in columns: bar 3 beside bar 1, nothing beside bar 2
        h.draw_stacked(&vui, &mut r, 320, 216, Bars { abilities: 3, gear: false, second_item_bar: false }, Layout::Columns);
        assert_eq!(h.stacked_hits.len(), 15);
        let c = cell(&h.stacked_hits, 4, 0);
        assert_eq!([c[0], c[1]], [right, bottom - 2 * ch]);
        assert!(!h.stacked_hits.iter().any(|c| c.0 == 5), "no fourth bar");

        // Spell Bar Opacity 0: the frames drawn unseen, the block whole
        crate::settings::set_client(crate::settings::ClientOptions { spell_bar_opacity: 0, ..crate::settings::client() });
        let mut r = Rec(Vec::new());
        h.draw_stacked(&vui, &mut r, 320, 216, four, Layout::Columns);
        let frames: Vec<f32> = r.0.iter().filter(|&&(_, size, _)| size == [cw, ch]).map(|f| f.2).collect();
        assert!(frames.len() == 20 && frames.iter().all(|&a| a == 0.0), "{frames:?}");
        crate::settings::testing::reset(false);
    }

    /// Slot Highlight (petition 7366): the chosen slot of the stacked bars and
    /// of the Utility Bars is outlined in the colour picked, one outline of
    /// four strips each; the gold until one is.
    #[test]
    fn the_chosen_slot_is_outlined_in_the_colour_picked() {
        struct Rec(Vec<[f32; 4]>);
        impl Raster for Rec {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn fill_fan(&mut self, c: [f32; 4], _: [[i32; 2]; 4]) {
                self.0.push(c);
            }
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
        crate::settings::testing::reset(false);
        let vui = crate::pointer::testing::vui();
        let bars = Bars { abilities: 1, gear: false, second_item_bar: false };
        let mut h = HudMenus::default();
        h.defs[0] = MenuDef { count: 5, entries: Vec::new() };
        h.defs[ITEMS] = MenuDef { count: 4, entries: Vec::new() };
        let drawn = |h: &mut HudMenus, menu: usize| {
            h.sel = menu as i32;
            let mut r = Rec(Vec::new());
            if menu == ITEMS {
                h.draw_utility(&vui, &mut r, bars, UtilityLayout::Below, [216, 320]);
            } else {
                h.draw_stacked(&vui, &mut r, 320, 216, bars, Layout::Stacked);
            }
            r.0
        };
        assert_eq!((drawn(&mut h, 0), drawn(&mut h, ITEMS)), (vec![SLOT_GOLD; 4], vec![SLOT_GOLD; 4]), "the gold");
        let cyan = crate::numcolor::from_key("cyan").unwrap();
        crate::settings::set_client(crate::settings::ClientOptions { slot_highlight: cyan, ..crate::settings::client() });
        let c = crate::numcolor::swatch(cyan).unwrap();
        assert_eq!((drawn(&mut h, 0), drawn(&mut h, ITEMS)), (vec![c; 4], vec![c; 4]), "the colour picked");
        crate::settings::testing::reset(false);
    }

    /// The Utility Bars (the server owner's "upper left, side by side
    /// vertical, or down below", 2026-11-18): with a server's weapon sets,
    /// Upper Left is the items' column of four and the sets' of five beside
    /// it from `UPPER_LEFT_AT`; Below is the items' row over the sets', the
    /// sets' standing on the chat box, and lifts the spell bars by both rows
    /// and the gap. A slot holding an item is drawn whole, an empty one faint.
    /// A click on a cell makes its bar the one up and uses its entry (an
    /// item, a set); the keys' bars find their entries. The controls: with
    /// the bars not stacked a click finds nothing; without the sets, the
    /// items alone, and Below lifts the spell bars one row.
    #[test]
    fn the_utility_bars_stand_upper_left_or_below() {
        struct Rec(Vec<f32>);
        impl Raster for Rec {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, alpha: f32) {
                self.0.push(alpha);
            }
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, alpha: f32) {
                self.0.push(alpha);
            }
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
        crate::settings::testing::reset(false);
        let vui = crate::pointer::testing::vui();
        let mut h = HudMenus::default();
        let item = |k: i64| Entry { icon2: -1, x08: -1, msg: 0x2030000, id: k, ..Entry::default() };
        h.defs[ITEMS] = MenuDef { count: 4, entries: vec![item(3), Entry::default(), item(5), Entry::default()] };
        let set = |k: i64| Entry { icon2: 7, x08: -1, msg: crate::gear::MSG, id: k, ..Entry::default() };
        h.defs[GEAR] = MenuDef { count: 5, entries: vec![set(0), Entry::default(), Entry::default(), Entry::default(), set(BARE_HANDS)] };
        let s = |v: i32| (v as f32 * STACKED_SCALE).round() as i32;
        let (cw, ch) = (s(CELL[0]), s(CELL[1]));
        let cell = |h: &HudMenus, m: usize, n: i32| h.utility_hits.iter().find(|c| c.0 == m && c.1 == n).unwrap().2;
        let mid = |c: [i32; 4]| [(c[0] + c[2]) as f32 / 2.0, (c[1] + c[3]) as f32 / 2.0];

        let mut r = Rec(Vec::new());
        h.draw_utility(&vui, &mut r, LIVE, UtilityLayout::UpperLeft, UPPER_LEFT_AT);
        assert_eq!(h.utility_hits.len(), 9, "four items and five sets");
        let [x, y] = UPPER_LEFT_AT;
        assert_eq!((cell(&h, ITEMS, 0), cell(&h, ITEMS, 3)[1]), ([x, y, x + cw, y + ch], y + 3 * ch), "the items' column");
        assert_eq!(cell(&h, GEAR, 4)[..2], [x + cw + s(COLUMN_GAP), y + 4 * ch], "the sets' column beside it");
        assert_eq!(r.0.iter().filter(|&&a| a == 0.35).count(), 2, "two empty item slots faint: {:?}", r.0);
        assert_eq!(HudMenus::utility_height(LIVE, UtilityLayout::UpperLeft), 0, "the spell bars where they were");

        assert_eq!(h.point_utility(mid(cell(&h, ITEMS, 2))), None, "the control: not stacked");
        h.stacked = true;
        assert_eq!(h.point_utility(mid(cell(&h, ITEMS, 2))), Some(Key::Use));
        assert_eq!((h.sel, h.menus[ITEMS].sel), (ITEMS as i32, 2));
        assert_eq!(h.key(Key::Use, 0, LIVE, false, &mut Vec::new()), Some((0x2030000, 5)), "the third slot's item");
        assert_eq!(h.point_utility(mid(cell(&h, GEAR, 4))), Some(Key::Use));
        assert_eq!(h.key(Key::Use, 0, LIVE, false, &mut Vec::new()), Some((MSG, BARE_HANDS)), "bare hands");
        assert_eq!(h.point_utility([0.0, 0.0]), None);
        assert_eq!(
            (h.slot_entry(ITEMS_BAR, 0), h.slot_entry(ITEMS_BAR, 1), h.slot_entry(SETS_BAR, 4), h.slot_entry(SETS_BAR, 2)),
            (Some((0x2030000, 3)), None, Some((MSG, BARE_HANDS)), None)
        );

        let bottom = 320 - STACKED_GAP;
        h.draw_utility(&vui, &mut r, LIVE, UtilityLayout::Below, [216, 320]);
        assert_eq!(h.utility_hits.len(), 9);
        assert_eq!(cell(&h, ITEMS, 0)[..2], [216, bottom - 2 * ch], "the items' row over");
        assert_eq!(cell(&h, GEAR, 0)[..2], [216, bottom - ch], "the sets' row on the chat box");
        assert_eq!(cell(&h, GEAR, 4)[0], 216 + (4.0 * CELL[0] as f32 * STACKED_SCALE).round() as i32);
        assert_eq!(HudMenus::utility_height(LIVE, UtilityLayout::Below), 2 * ch + s(COLUMN_GAP), "the spell bars over both rows");

        let two_item_bars = Bars { second_item_bar: true, ..LIVE };
        h.draw_utility(&vui, &mut r, two_item_bars, UtilityLayout::Below, [216, 320]);
        assert_eq!(h.utility_hits.len(), 13);
        assert_eq!(cell(&h, SECOND_ITEMS, 0)[..2], [216, bottom - 2 * ch]);
        assert_eq!(cell(&h, GEAR, 0)[..2], [216, bottom - ch]);
        assert_eq!(HudMenus::utility_height(two_item_bars, UtilityLayout::Below), 3 * ch + s(COLUMN_GAP));
        h.draw_utility(&vui, &mut r, two_item_bars, UtilityLayout::UpperLeft, UPPER_LEFT_AT);
        assert_eq!(cell(&h, SECOND_ITEMS, 0)[..2], [x + cw + s(COLUMN_GAP), y]);
        assert_eq!(cell(&h, GEAR, 0)[..2], [x + 2 * (cw + s(COLUMN_GAP)), y]);

        h.draw_utility(&vui, &mut r, DISC, UtilityLayout::Below, [216, 320]);
        assert_eq!(h.utility_hits.len(), 4, "no sets: the items alone");
        assert_eq!(cell(&h, ITEMS, 0)[..2], [216, bottom - ch]);
        assert_eq!(HudMenus::utility_height(DISC, UtilityLayout::Below), ch + s(COLUMN_GAP));
        h.hide_utility();
        assert_eq!(h.point_utility(mid([216, bottom - ch, 216 + cw, bottom])), None, "hidden: nothing found");
    }

    #[test]
    fn the_second_item_bar_moves_with_utility_bars_and_remains_clickable() {
        use crate::hudlayout::{self, Beyond, Piece, Press};
        use crate::pointer::testing::{vui, NullRaster};

        crate::settings::testing::reset(false);
        hudlayout::testing_reset();
        crate::settings::set_ui_mode(true).unwrap();
        let mut h = HudMenus::default();
        h.stacked = true;
        let bars = Bars { second_item_bar: true, ..DISC };
        let inv = ItemList { items: vec![net::dump::NetItem::default()], ..Default::default() };
        h.set_second_item_entries(&inv, [Some(0), None, None, None], 0);
        let vui = vui();
        let b = Beyond::of((640, 480));
        let piece = Piece::UtilityBars;
        let draw = |h: &mut HudMenus| {
            hudlayout::frame_begin();
            h.draw_utility(&vui, &mut NullRaster, bars, UtilityLayout::Below, [469, 270]);
            for &(_, _, [left, top, right, bottom]) in &h.utility_hits {
                let [l, t] = hudlayout::frame_point(piece, [left as f32, top as f32], b);
                let [r, bot] = hudlayout::frame_point(piece, [right as f32, bottom as f32], b);
                hudlayout::note(piece, [l, t, r, bot], hudlayout::shift(piece, b));
            }
            hudlayout::frame_end();
        };
        draw(&mut h);
        let center = |menu| {
            let [l, t, r, b] = h.utility_hits.iter().find(|&&(m, slot, _)| m == menu && slot == 0).unwrap().2;
            [(l + r) as f32 / 2.0, (t + b) as f32 / 2.0]
        };
        let first = center(ITEMS);
        let second = center(SECOND_ITEMS);
        let first_before = hudlayout::frame_point(piece, first, b);
        let second_before = hudlayout::frame_point(piece, second, b);
        let move_by = |[x, y]: [f32; 2]| [x - 140.0, y - 80.0];

        hudlayout::command("");
        assert_eq!(hudlayout::press(second_before, b), Press::Piece(piece));
        hudlayout::drag_to(move_by(second_before), b);
        assert!(hudlayout::release());
        hudlayout::command("lock");
        draw(&mut h);

        for (slot, before) in [(first, first_before), (second, second_before)] {
            let [x, y] = hudlayout::frame_point(piece, slot, b);
            let [expected_x, expected_y] = move_by(before);
            assert!((x - expected_x).abs() < 0.1 && (y - expected_y).abs() < 0.1);
        }
        assert!(crate::settings::hud_layout().contains("utilitybars "));
        assert_eq!(h.point_utility(hudlayout::local_point(piece, second_before, b)), None);
        let click = h.point_utility(hudlayout::local_point(piece, move_by(second_before), b)).unwrap();
        assert_eq!(h.key(click, 0, bars, false, &mut Vec::new()), Some((crate::itemquickbar::USE, 0)));
    }

    /// Without Stacked Spell Bars the second item bar (petition 7313) is a
    /// page of the carousel after the items, drawn as the stack of the items
    /// is and its slots used by a key, the pad or a pointer. Without it the
    /// carousel is the disc's.
    #[test]
    fn the_second_item_bar_is_a_page_of_the_carousel() {
        use crate::pointer::testing::vui;

        #[derive(Default)]
        struct Counting(u32);
        impl crate::ui::Layout for Counting {}
        impl Raster for Counting {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {
                self.0 += 1;
            }
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {
                self.0 += 1;
            }
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {
                self.0 += 1;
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

        crate::settings::testing::reset(false);
        let two = Bars { second_item_bar: true, ..DISC };
        let walk = |bars: Bars| {
            let mut h = HudMenus::default();
            (0..5)
                .map(|_| {
                    h.key(Key::Right, 0, bars, true, &mut Vec::new());
                    h.sel as usize
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(walk(two), [1, ITEMS, SECOND_ITEMS, 0, 1]);
        assert_eq!(walk(DISC), [1, ITEMS, 0, 1, ITEMS], "the control: without it, the disc's");

        let mut h = HudMenus::default();
        let inv = ItemList { items: vec![net::dump::NetItem::default()], ..Default::default() };
        h.set_second_item_entries(&inv, [None, Some(0), None, None], 0);
        h.sel = SECOND_ITEMS as i32;
        let vui = vui();
        let drawn = |h: &mut HudMenus, k: usize| {
            h.sel = k as i32;
            let mut r = Counting::default();
            h.draw(&vui, &mut r, 0, &|_, _| Vec::new());
            r.0
        };
        let (items, second) = (drawn(&mut h, ITEMS), drawn(&mut h, SECOND_ITEMS));
        assert_eq!(second, items, "drawn as the items' stack is");
        assert_ne!(drawn(&mut h, 0), items, "the control: a bar's list draws otherwise");
        h.sel = SECOND_ITEMS as i32;
        let at = h.menus[SECOND_ITEMS].pos;
        // the stack's second row
        assert_eq!(h.point([(at[0] + 180) as f32, (at[1] + 3 + 32 + 4) as f32]), Some(Key::Use));
        assert_eq!(h.menus[SECOND_ITEMS].sel, 1);
        assert_eq!(h.key(Key::Use, 0, two, false, &mut Vec::new()), Some((crate::itemquickbar::USE, 1)));
    }

    /// An item's art on a slot (petition 2956): taller than a spell icon's 22
    /// and the 3 to 2 strip it was (30 by 20), its crop the size's shape (no
    /// stretch), centred where the items stand (54 of 114), all their height
    /// and a potion's width. The control: the old size fails the bound.
    #[test]
    fn item_art_is_near_square_and_unstretched() {
        let ([x, y, w, h], [sw, sh]) = (ART_CROP, ART_SIZE);
        let square = |sw: i32, sh: i32| (sw * 100 / sh) <= 140 && sh >= 23;
        assert!(square(sw, sh), "{sw}x{sh}");
        assert!(!square(30, 20), "the control: the old strip");
        assert!(((w * sh) - (h * sw)).abs() * 100 <= w * sh * 3, "crop {w}x{h} drawn {sw}x{sh} keeps its shape");
        assert_eq!((x + w / 2, y + h / 2), (54, 22), "where the items stand");
        assert!(y <= 4 && y + h >= 40 && x <= 27 && x + w >= 82, "their whole height, a potion's whole width");
    }

    /// Item Slot Icons (petitions 2926, 2928): each quick slot's item's own
    /// icon (the expansion's where there is one, `inventory::item_icon`),
    /// drawn as the middle of its banner on the Utility Bars and in the
    /// carousel's stack; the mouse over a cell names what is on it, "Empty
    /// item slot" for none. The controls: at Slot, and for a surface the
    /// raster lacks, the slot's own icon; off a cell, or hidden, no name.
    #[test]
    fn item_slots_show_their_items_and_name_them_under_the_mouse() {
        struct Rec(Vec<(u32, [i32; 2], [i32; 2], [i32; 2], [i32; 2])>, Vec<String>);
        impl Raster for Rec {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, id: u32, _: u32, at: [i32; 2], size: [i32; 2], a: [i32; 2], b: [i32; 2], _: i32, _: f32) {
                self.0.push((id, at, size, a, b));
            }
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16]) {
                self.1.push(String::from_utf16_lossy(s));
            }
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16], _: u32) {
                self.1.push(String::from_utf16_lossy(s));
            }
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
            fn has(&self, id: u32) -> bool {
                id != 0x4444
            }
        }
        crate::settings::testing::reset(false);
        let vui = crate::pointer::testing::vui();
        let stone = |q: i64, icon: i64, icon2: i64, name: &str| NetItem { quick_slot: q, equip_slot: -1, item: Item { icon, icon2, p4c: 7, name: name.into(), ..Default::default() }, ..Default::default() };
        let inv = ItemList { items: vec![stone(0, 0x1111, 0x2222, "Spirit of Wolf Stone"), stone(2, 0x3333, 0, "Freeport Travel Stone"), stone(3, 0x4444, 0, "Lost Stone")], ..Default::default() };
        let mut h = HudMenus::default();
        h.build(&BTreeMap::new(), &inv, &Gear::default(), DISC);
        h.set_item_art(&inv, 0);
        let art = |h: &HudMenus| h.defs[ITEMS].entries.iter().map(|e| e.art).collect::<Vec<_>>();
        assert_eq!(art(&h), vec![0x1111, -1, 0x3333, 0x4444], "each slot's item's icon, none on the empty one");
        h.set_item_art(&inv, 2);
        assert_eq!(art(&h)[0], 0x2222, "the expansion's icon");
        let name = |msg: u32, id: i64| if msg == 0x2030000 { inv.items.get(id as usize).map(|it| crate::ui::wide(&it.item.name)).unwrap_or_default() } else { Vec::new() };
        let s = |v: i32| (v as f32 * STACKED_SCALE).round() as i32;
        let arts = |r: &Rec| r.0.iter().filter(|b| b.3 == [ART_CROP[0], ART_CROP[1]] && b.4 == [ART_CROP[2], ART_CROP[3]]).map(|b| (b.0, b.1, b.2)).collect::<Vec<_>>();
        let mut r = Rec(Vec::new(), Vec::new());
        h.draw_utility(&vui, &mut r, DISC, UtilityLayout::UpperLeft, UPPER_LEFT_AT);
        let cell = |h: &HudMenus, n: i32| h.utility_hits.iter().find(|c| c.0 == ITEMS && c.1 == n).unwrap().2;
        let c0 = cell(&h, 0);
        let size = [s(ART_SIZE[0]), s(ART_SIZE[1])];
        let at = [(c0[0] + c0[2]) / 2 - size[0] / 2, (c0[1] + c0[3]) / 2 - size[1] / 2];
        assert_eq!(arts(&r), vec![(0x2222, at, size), (0x3333, [at[0], at[1] + (c0[3] - c0[1]) * 2], size)], "two items drawn as themselves, mid-cell; the lost surface not");
        crate::settings::set_client(crate::settings::ClientOptions { item_icons: false, ..crate::settings::client() });
        let mut r = Rec(Vec::new(), Vec::new());
        h.draw_utility(&vui, &mut r, DISC, UtilityLayout::UpperLeft, UPPER_LEFT_AT);
        assert!(arts(&r).is_empty(), "the control: Slot, the slots' own icons");
        let mut r = Rec(Vec::new(), Vec::new());
        h.menus[ITEMS].draw_stack(&vui, &mut r, &h.defs[ITEMS].clone(), &name, false);
        assert!(arts(&r).is_empty(), "nor in the carousel");
        crate::settings::set_client(crate::settings::ClientOptions { item_icons: true, ..crate::settings::client() });
        let mut r = Rec(Vec::new(), Vec::new());
        h.menus[ITEMS].draw_stack(&vui, &mut r, &h.defs[ITEMS].clone(), &name, false);
        assert_eq!(arts(&r).iter().map(|a| (a.0, a.2)).collect::<Vec<_>>(), vec![(0x2222, ART_SIZE), (0x3333, ART_SIZE)], "the carousel's stack too");
        // the mouse
        let mid = |c: [i32; 4]| [(c[0] + c[2]) as f32 / 2.0, (c[1] + c[3]) as f32 / 2.0];
        let said = |h: &HudMenus| {
            let mut r = Rec(Vec::new(), Vec::new());
            h.draw_utility_hover_name(&vui, &mut r, None, &name);
            // its shadow, then the words
            let mut said = r.1;
            said.dedup();
            said
        };
        assert!(said(&h).is_empty(), "no mouse: no name");
        h.hover_utility(Some(mid(cell(&h, 2))));
        assert_eq!(said(&h), vec!["Freeport Travel Stone".to_string()], "the third slot's");
        h.hover_utility(Some(mid(cell(&h, 0))));
        assert_eq!(said(&h), vec!["Spirit of Wolf Stone".to_string()], "the first's");
        h.hover_utility(Some(mid(cell(&h, 1))));
        assert_eq!(said(&h), vec!["Empty item slot".to_string()]);
        h.hover_utility(Some([0.0, 0.0]));
        assert!(said(&h).is_empty(), "off the bars");
        h.hover_utility(Some(mid(cell(&h, 2))));
        h.hide_utility();
        assert!(said(&h).is_empty(), "hidden");
        crate::settings::testing::reset(false);
    }

    /// The stacked bars' d-pad by where the cells are on the screen.
    #[test]
    fn the_dpad_goes_where_the_cells_are_on_the_screen() {
        let mut h = HudMenus::default();
        h.stacked = true;
        // the PC interface's rows: bars 1 and 2 in a line, a third row over
        // them, and a column of items put left of them
        let cell = |x: f32, y: f32| [x, y, x + 20.0, y + 20.0];
        for n in 0..5 { h.nav.push((0, n, cell(100.0 + 20.0 * n as f32, 300.0))); }
        for n in 0..5 { h.nav.push((1, n, cell(200.0 + 20.0 * n as f32, 300.0))); }
        for n in 0..10 { h.nav.push((MENUS, n, cell(100.0 + 20.0 * n as f32, 260.0))); }
        for n in 0..4 { h.nav.push((ITEMS, n, cell(60.0, 300.0 - 20.0 * n as f32))); }
        h.sel = 0;
        h.menus[0].sel = 2;
        assert_eq!(h.nav_step(Key::Right), Some((0, 3)));
        assert_eq!(h.nav_step(Key::Up), Some((MENUS, 2)), "the row over, the cell over");
        h.menus[0].sel = 4;
        assert_eq!(h.nav_step(Key::Right), Some((1, 0)), "on along the line into the next bar");
        h.menus[0].sel = 0;
        assert_eq!(h.nav_step(Key::Left), Some((ITEMS, 0)), "the items lie left");
        // the keys themselves: up to the third row and a use of its gem, then
        // back down; without `switch` (the manual camera) no bar to another
        let bars = Bars { abilities: 2, second_item_bar: false, gear: false };
        let mut cues = Vec::new();
        h.menus[0].sel = 2;
        h.pc_defs[0].entries[2] = Entry { msg: 0x8060000, id: 77, ..Default::default() };
        assert_eq!(h.key(Key::Up, 0, bars, false, &mut cues), None);
        assert_eq!(h.pad_cell, None, "no bar to another without the switch");
        assert_eq!(h.key(Key::Up, 0, bars, true, &mut cues), None);
        assert_eq!(h.pad_cell, Some((MENUS, 2)));
        assert_eq!(h.selected_slot(), Some(22));
        assert_eq!(h.key(Key::Use, 0, bars, true, &mut cues), Some((0x8060000, 77)));
        assert_eq!(h.key(Key::Down, 0, bars, true, &mut cues), None);
        assert_eq!((h.pad_cell, h.up(), h.menus[0].sel), (None, 0, 2));
        // the ability stood on is the one named to hold ○ on, on either kind of row
        h.defs[0].entries[2] = Entry { icon2: 1, msg: 0x8060000, id: 12, ..Default::default() };
        h.pc_defs[0].entries[2].icon2 = 1;
        assert_eq!(h.selected_ability(), Some(12));
        h.key(Key::Up, 0, bars, true, &mut cues);
        assert_eq!((h.pad_cell, h.selected_ability()), (Some((MENUS, 2)), Some(77)));
        // that row no longer drawn: back on the bar
        h.stacked_hits = (0..5).map(|n| (0, n, [100 + 20 * n, 300, 120 + 20 * n, 320])).collect();
        h.note_nav(|_, c| c.map(|v| v as f32));
        assert_eq!((h.pad_cell, h.selected_ability()), (None, Some(12)));
        // a bar drawn faint is not gone to; the control: the same one not faint
        h.stacked_hits.extend((0..5).map(|n| (1, n, [200 + 20 * n, 300, 220 + 20 * n, 320])));
        h.menus[0].sel = 4;
        h.stacked_off = vec![1];
        h.note_nav(|_, c| c.map(|v| v as f32));
        assert_eq!(h.nav_step(Key::Right), Some((0, 0)), "round to the first");
        h.stacked_off.clear();
        h.note_nav(|_, c| c.map(|v| v as f32));
        assert_eq!(h.nav_step(Key::Right), Some((1, 0)));
        // the places not known (the carousel): the keys as before
        h.forget_nav();
        assert_eq!(h.nav_step(Key::Right), None);
    }

    /// A pointer on the quick menu up: the title bar is the next menu, a
    /// row of the carousel (counted from the selection) is selected and
    /// used, anything else is nothing.
    #[test]
    fn a_pointer_selects_and_uses_the_row_under_it() {
        let mut h = HudMenus::default();
        h.defs[0] = MenuDef { count: 4, entries: vec![Entry::default(); 4] };
        h.menus[0].sel = 3;
        let at = h.menus[0].pos;
        assert_eq!(h.point([(at[0] + 50) as f32, (at[1] + 10) as f32]), Some(Key::Right));
        // the third row down from the selection (3): entry (3 + 2) % 4
        assert_eq!(h.point([(at[0] + 180) as f32, (at[1] - 4 + 2 * 31 + 15) as f32]), Some(Key::Use));
        assert_eq!(h.menus[0].sel, 1);
        assert_eq!(h.point([(at[0] + 180) as f32, (at[1] - 4 + 4 * 31 + 15) as f32]), None, "past the last row");
        assert_eq!(h.point([(at[0] + 120) as f32, (at[1] + 60) as f32]), None, "beside the rows");
        // an empty menu takes nothing but its title
        h.defs[0].count = 0;
        assert_eq!(h.point([(at[0] + 180) as f32, (at[1] + 11) as f32]), None);
        // the sets' rows are the stack's: 32 apart from (+169, +3)
        h.sel = 3;
        h.menus[3].sel = 0;
        assert_eq!(h.point([(at[0] + 180) as f32, (at[1] + 3 + 4 * 32 + 10) as f32]), Some(Key::Use));
        assert_eq!(h.menus[3].sel, 4, "the fifth row: bare hands");
        // the client's bar 3 (menu 4) has a list's rows, past the items' and
        // the sets' place in the array: its first row starts above the
        // stack's first slot
        h.sel = 4;
        assert_eq!(h.point([(at[0] + 180) as f32, (at[1] + 1) as f32]), Some(Key::Use), "bar 3's first row");
        h.sel = 3;
        assert_eq!(h.point([(at[0] + 180) as f32, (at[1] + 1) as f32]), None, "the sets' first slot starts lower (control)");
    }

    /// The carousel (`VIWndGame::Interact` right, `Attack` left): without
    /// the sets the disc's switches as CLIENT has them (right: 0 to 1, or 2
    /// without the second bar, 1 to 2, 2 to 0; left: 0 to 2, 1 to 0, 2 to
    /// 1, or 0 without), with them the live client's (right 0, 1 or 2, 2, 3,
    /// 0; left 0, 3, 2, 1 or 0), and with three or four bars the client's
    /// between bar 2 and the items, each only with as many bars.
    #[test]
    fn the_carousel_is_the_discs_the_live_clients_and_goes_through_more_bars() {
        let go = |sel: i32, key: Key, bars: Bars| {
            let mut h = HudMenus { sel, ..Default::default() };
            h.key(key, 0, bars, true, &mut Vec::new());
            h.sel
        };
        for second in [false, true] {
            let bars = Bars { abilities: 1 + second as i32, gear: false, second_item_bar: false };
            assert_eq!(go(0, Key::Right, bars), if second { 1 } else { 2 });
            assert_eq!(go(1, Key::Right, bars), 2);
            assert_eq!(go(2, Key::Right, bars), 0);
            assert_eq!(go(0, Key::Left, bars), 2);
            assert_eq!(go(1, Key::Left, bars), 0);
            assert_eq!(go(2, Key::Left, bars), second as i32);
            let bars = Bars { abilities: 1 + second as i32, gear: true, second_item_bar: false };
            assert_eq!(go(0, Key::Right, bars), if second { 1 } else { 2 }, "live Interact: 0");
            assert_eq!(go(1, Key::Right, bars), 2, "live Interact: 1");
            assert_eq!(go(2, Key::Right, bars), 3, "live Interact: 2, on to the sets");
            assert_eq!(go(3, Key::Right, bars), 0, "live Interact: 3");
            assert_eq!(go(0, Key::Left, bars), 3, "live Attack: 0, back to the sets");
            assert_eq!(go(3, Key::Left, bars), 2, "live Attack: 3");
            assert_eq!(go(2, Key::Left, bars), second as i32, "live Attack: 2");
            assert_eq!(go(1, Key::Left, bars), 0, "live Attack: 1");
        }
        let walk = |bars: Bars, key: Key| {
            let mut h = HudMenus::default();
            (0..6)
                .map(|_| {
                    h.key(key, 0, bars, true, &mut Vec::new());
                    h.sel
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(walk(DISC, Key::Right), [1, 2, 0, 1, 2, 0], "the disc's two bars");
        assert_eq!(walk(LIVE, Key::Right), [1, 2, 3, 0, 1, 2]);
        assert_eq!(walk(LIVE, Key::Left), [3, 2, 1, 0, 3, 2]);
        let bars = |abilities, gear| Bars { abilities, gear, second_item_bar: false };
        assert_eq!(walk(bars(3, false), Key::Right), [1, 4, 2, 0, 1, 4], "bar 3 after bar 2");
        assert_eq!(walk(bars(4, false), Key::Right), [1, 4, 5, 2, 0, 1], "bars 3 and 4, then the items");
        assert_eq!(walk(bars(4, false), Key::Left), [2, 5, 4, 1, 0, 2]);
        assert_eq!(walk(bars(4, true), Key::Right), [1, 4, 5, 2, 3, 0], "the sets after the items still");
        assert_eq!(walk(bars(4, true), Key::Left), [3, 2, 5, 4, 1, 0]);
        assert_eq!(walk(bars(3, true), Key::Right), [1, 4, 2, 3, 0, 1]);
    }

    /// The manual camera (mode 38) gives the menu the keys as play does, but
    /// `VIWndGame::Interact` and `Attack` are play's: left and right light
    /// the menu up and switch nothing. The control: with the switch, they go
    /// round.
    #[test]
    fn left_and_right_only_light_the_menu_without_the_switch() {
        for key in [Key::Left, Key::Right] {
            let mut h = HudMenus { sel: 1, ..Default::default() };
            h.menus[1].lit = 0;
            h.key(key, 5, DISC, false, &mut Vec::new());
            assert_eq!((h.sel, h.menus[1].lit, h.menus[1].time), (1, 1, 20005), "{key:?}: lit, not switched");
            let mut h = HudMenus { sel: 1, ..Default::default() };
            h.key(key, 5, DISC, true, &mut Vec::new());
            assert_ne!(h.sel, 1, "{key:?}: the control");
        }
    }

    fn net(id: i64, wear: i64, p4c: i64, quick: i64) -> NetItem {
        NetItem { equip_slot: -1, quick_slot: quick, item: Item { id, wear_slot: wear, p4c, attack_type: 1, ..Default::default() }, ..Default::default() }
    }

    /// The bars' menus from the abilities' slots: bar 1 its 0-4 and the
    /// 252-255 ones after them, bar 2 its 5-9, and the client's bars 3 and 4
    /// their 10-14 and 15-19, each entry at its slot's place, using sending
    /// the ability; the game's menus take nothing from 10-19, as CLIENT's do
    /// not (the control). A bar up when Ability Bars is turned down goes
    /// back to the first; the sets' menu keeps its own place beside them.
    #[test]
    fn each_bar_holds_its_own_five_slots() {
        let list: BTreeMap<i64, Ability> = [(1, 0), (2, 4), (3, 7), (4, 10), (5, 14), (6, 16), (7, 252), (8, 19)]
            .into_iter()
            .map(|(id, slot)| (id, Ability { id, slot, valid: 1, icon_front: 100 + id, ..Default::default() }))
            .collect();
        let none = ItemList::default();
        let four = Bars { abilities: 4, gear: true, second_item_bar: false };
        let three = Bars { abilities: 3, gear: true, second_item_bar: false };
        let mut h = HudMenus::default();
        h.build(&list, &none, &Gear::default(), four);
        let ids = |h: &HudMenus, k: usize| h.defs[k].entries.iter().map(|e| if e.icon2 == -1 { 0 } else { e.id }).collect::<Vec<_>>();
        assert_eq!(ids(&h, 0), [1, 0, 0, 0, 2, 7, 0, 0, 0], "slots 0-4, then 252-255");
        assert_eq!(ids(&h, 1), [0, 0, 3, 0, 0]);
        assert_eq!(ids(&h, 4), [4, 0, 0, 0, 5], "bar 3: slots 10-14");
        assert_eq!(ids(&h, 5), [0, 6, 0, 0, 8], "bar 4: slots 15-19");
        assert_eq!(h.defs[4].count, 5);
        assert_eq!((h.defs[3].entries[4].msg, h.defs[3].entries[4].id), (MSG, BARE_HANDS), "the sets' menu where it was");
        h.sel = 1;
        h.menus[1].sel = 2;
        assert_eq!(h.key(Key::Use, 0, four, true, &mut Vec::new()), Some((0x8060000, 3)), "slot 7's ability used");
        h.sel = 5;
        h.menus[5].sel = 4;
        assert_eq!(h.key(Key::Use, 0, four, true, &mut Vec::new()), Some((0x8060000, 8)), "slot 19's ability used");
        h.build(&list, &none, &Gear::default(), three);
        assert_eq!(h.sel, 0, "bar 4 gone: the first bar up");
        h.sel = 4;
        h.build(&list, &none, &Gear::default(), three);
        assert_eq!(h.sel, 4, "bar 3 stays with three");
        h.sel = 1;
        h.build(&list, &none, &Gear::default(), Bars::default());
        assert_eq!(h.sel, 0, "bar 2 gone: the first bar up");
    }

    /// The items' stack: every item on a quick slot with the disc's layout,
    /// only potions and gems with the live client's (its SetQuickMenuItem);
    /// its slot icons a weapon's on 3 or a gem's.
    #[test]
    fn the_live_items_menu_shows_potions_and_gems() {
        let inv = ItemList { items: vec![net(1, -1, 2, 0), net(2, 14, 0, 3), net(3, -1, 7, 2)], ..Default::default() };
        let mut h = HudMenus::default();
        let used = |h: &HudMenus| h.defs[2].entries.iter().map(|e| e.msg != 0).collect::<Vec<_>>();
        h.build(&BTreeMap::new(), &inv, &Gear::default(), DISC);
        assert_eq!(used(&h), [true, false, true, true], "the disc's: the weapon on 3 too");
        assert!(!h.live);
        h.build(&BTreeMap::new(), &inv, &Gear::default(), LIVE);
        assert_eq!(used(&h), [true, false, true, false], "the live client's: not the weapon");
        assert!(h.live);
        assert_eq!((SLOT_ICONS[3], SLOT_ICONS_LIVE[3]), (2, 3));
    }

    /// The sets' menu (`BuildGearMenu`): a set that is not empty at its
    /// place with its icon and badge, bare hands last always, each used as
    /// UseGearSet's message with its number; an empty set's entry is empty.
    #[test]
    fn the_sets_menu_holds_the_sets_and_bare_hands() {
        let inv = ItemList { items: vec![net(10, 12, 0, -1), net(11, 13, 0, -1)], ..Default::default() };
        let mut g = Gear::default();
        g.set(1, "Tank".into(), 10, 11);
        let mut h = HudMenus::default();
        h.build(&BTreeMap::new(), &inv, &g, LIVE);
        let m = &h.defs[3];
        assert_eq!(m.count, 5);
        assert_eq!(m.entries[0].msg, 0, "set 0 is empty");
        assert_eq!((m.entries[1].msg, m.entries[1].id), (MSG, 1));
        assert_eq!(m.entries[1].icon2, vi::ui::icon_id("sword") as i32);
        assert_eq!(m.entries[1].x08, vi::ui::icon_id("defence_active") as i32, "a shield in the off hand");
        assert_eq!((m.entries[4].msg, m.entries[4].id, m.entries[4].icon2), (MSG, BARE_HANDS, vi::ui::icon_id("Fist") as i32));
        h.sel = 3;
        h.menus[3].sel = 1;
        assert_eq!(h.key(Key::Use, 0, LIVE, true, &mut Vec::new()), Some((MSG, 1)), "set 1 taken up");
        h.build(&BTreeMap::new(), &inv, &g, DISC);
        assert_eq!(h.sel, 0, "no sets on this server: the first bar up");
    }
}
