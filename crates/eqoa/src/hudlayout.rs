//! The HUD's pieces where the player put them (the server owner, 2026-11-11:
//! "lets add click to drag HUD UI elements and also reset button"). The
//! client's own: the game lays its HUD out once, for a 4:3 picture, and a
//! wider or a taller window keeps each piece at its own side (`render::ui::
//! Anchor`, `Vertical`); here each piece can also be moved, and is drawn
//! moved by `Ui::shift` from where the game puts it. Nothing moved, every
//! quad is where it was, byte for byte.
//!
//! - Moving is a mode, Move HUD (Extended > HUD Layout, or `/hud`): while it
//!   is on and the world is up with no window over it, every piece drawn has
//!   an outline and its name, a bar at the top says so with Lock and Reset,
//!   and a press (the mouse's left button, or a finger) on a piece drags it.
//!   Locked, a click on the HUD is what it always was (targeting from the
//!   frame and the bars, the minimap's map, the tracker's journal, the
//!   chat box's lines and its selection, the meter's buttons), and a drag
//!   anywhere is the camera's: a modifier on the mouse would leave a touch
//!   screen without a way, and a press that both clicks and drags would
//!   target the player each time it picked up the frame. In Controller mode
//!   L3 toggles the editing cursor (hudpad).
//! - A piece is kept as a distance from the side of the screen nearest it,
//!   across and up and down (`Place`: the left, the middle or the right, the
//!   top, the middle or the bottom, by where its middle lies in thirds of the
//!   screen), so a piece put at the right stays at the right when the window
//!   is made wider, and one at the middle stays in the middle. Drawn, it is
//!   kept on the screen (`clamp`): a window made smaller brings it in.
//! - Kept the moment a drag ends, for this window (`hud.opt`, window n's
//!   `hud-<n>.opt`, `settings::hud_layout`; in a page the origin's storage),
//!   and read at the next start. Reset HUD (Extended, the bar's Reset, `/hud
//!   reset`) puts every piece back at once and keeps that.
//! - Each shape of screen keeps a layout of its own (`Shapes`, Live petition
//!   7668): what is moved in full screen stays in full screen, and the
//!   window's comes back with the window. A shape nothing was moved on has
//!   the layout made on the one nearest it. A named layout (`/hud save`) is
//!   one of them, and put on the screen it is loaded on.
//! - Every piece has corner grips in Move HUD. The PC and Controller
//!   interfaces keep their positions, pins and sizes separately.

use render::ui::{HudScale, SCREEN_H, SCREEN_W, Ui};
use std::cell::RefCell;

/// The HUD's pieces that move, in the order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// the portrait's frame, the compass, the health, power and experience gauges
    Player,
    /// the group's bars, or a raid's list
    Group,
    /// the pet's bar and its effects' row
    Pet,
    /// the target's bar
    Target,
    /// the health bar for the selected target's target
    TargetOfTarget,
    /// the minimap (`map::mini`)
    Minimap,
    /// the quest tracker (`tracker`)
    Quests,
    /// the DPS meter (`dpsmeter`)
    Meter,
    /// the faction tracker (`factiontrack`)
    Faction,
    /// the player's effects (`influence`)
    Effects,
    /// the chat box (`chat`)
    Chat,
    Chat1,
    Chat2,
    Chat3,
    Chat4,
    Settings,
    /// the breath gauge, under water
    Breath,
    /// the quick menus (`hudmenu`)
    QuickMenus,
    /// the Stacked Spell Bars (`hudmenu::draw_stacked`): over the chat box
    /// unmoved, but a piece of their own (a GM's petition 5229: they moved
    /// with the chat box)
    SpellBars,
    /// the Utility Bars (`hudmenu::HudMenus::draw_utility`: the item quick
    /// slots and the weapon sets, while the spell bars are stacked), at the
    /// upper left or on the chat box as Utility Bar Layout has them
    UtilityBars,
    /// The PC weapon-set bar, with its own placement and pin.
    EquipmentBar,
    /// The details window opened by inspecting a target.
    TargetInfo,
    /// Loot rolls and ready checks share a stack of non-modal raid prompts.
    RaidPrompts,
    /// The Stat Window (`statwnd`), at the left.
    Stats,
    /// The focus target's window (`focus`), above the target box.
    Focus,
    /// The minimap's hover card. It follows the mark until placed in Move HUD.
    MapTooltip,
    /// A spell's description under the mouse on the bars (`spellgems`; jibrish,
    /// 2026-12-28: "make sure spell tooltips are moveable with /hud on both
    /// ui's"). It goes by its bar until placed. Move HUD shows a sample.
    SpellTooltip,
    /// Combat Text's left row, the player's hits (`damage`, Split Rows;
    /// jibrish, 2026-12-11: "make sure these are moveable in /hud"): its
    /// column is noted whether or not a number is up, so it is outlined and
    /// picked up while the HUD moves; a click there in play goes through
    /// (`clicks_through`).
    HitRow,
    /// Combat Text's right row, what lands on the player.
    TakenRow,
    /// The mail icon (`mailicon`), at the lowest free spot of the right edge
    /// until placed (`stack_mail`); a click there in play goes through.
    Mail,
    /// One-Handed Mode's button strip (`onehand`)
    OneHand,
}

/// Each piece, in `Piece`'s order.
pub const PIECES: [Piece; 31] = [
    Piece::Player, Piece::Group, Piece::Pet, Piece::Target, Piece::TargetOfTarget, Piece::Minimap, Piece::Quests,
    Piece::Meter, Piece::Faction, Piece::Effects, Piece::Chat, Piece::Chat1, Piece::Chat2, Piece::Chat3, Piece::Chat4,
    Piece::Settings, Piece::Breath, Piece::QuickMenus, Piece::SpellBars, Piece::UtilityBars,
    Piece::EquipmentBar, Piece::TargetInfo, Piece::RaidPrompts, Piece::Stats, Piece::Focus, Piece::MapTooltip, Piece::SpellTooltip,
    Piece::HitRow, Piece::TakenRow, Piece::Mail, Piece::OneHand,
];
const N: usize = PIECES.len();

/// Where on an axis a piece is measured from: the screen's left (top), its
/// middle, its right (bottom).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    Middle,
    End,
}

impl Edge {
    /// How far the screen's `self` is from the frame's, in frame pixels,
    /// `beyond` whole frame pixels showing past each of the frame's sides
    /// (`render::ui::side`, `top`).
    fn reference(self, beyond: f32) -> f32 {
        match self {
            Edge::Start => -beyond,
            Edge::Middle => 0.0,
            Edge::End => beyond,
        }
    }

    fn key(self, across: bool) -> &'static str {
        match (self, across) {
            (Edge::Start, true) => "l",
            (Edge::End, true) => "r",
            (Edge::Start, false) => "t",
            (Edge::End, false) => "b",
            (Edge::Middle, _) => "m",
        }
    }

    fn from_key(s: &str, across: bool) -> Option<Edge> {
        Some(match (s, across) {
            ("l", true) | ("t", false) => Edge::Start,
            ("r", true) | ("b", false) => Edge::End,
            ("m", _) => Edge::Middle,
            _ => return None,
        })
    }
}

impl Piece {
    fn chat_tab(self) -> Option<usize> {
        match self {
            Piece::Chat => Some(0),
            Piece::Chat1 => Some(1),
            Piece::Chat2 => Some(2),
            Piece::Chat3 => Some(3),
            Piece::Chat4 => Some(4),
            _ => None,
        }
    }

    /// A piece that is only drawn over the world, never clicked: a click on
    /// it in play is the world's (Combat Text's rows, the mail icon).
    pub fn clicks_through(self) -> bool {
        matches!(self, Piece::HitRow | Piece::TakenRow | Piece::Mail)
    }

    fn index(self) -> usize {
        PIECES.iter().position(|&p| p == self).expect("every piece is listed")
    }

    /// Its name in `hud.opt`.
    pub fn key(self) -> &'static str {
        match self {
            Piece::Player => "player",
            Piece::Group => "group",
            Piece::Pet => "pet",
            Piece::Target => "target",
            Piece::TargetOfTarget => "target-of-target",
            Piece::Minimap => "minimap",
            Piece::Quests => "quests",
            Piece::Meter => "dps",
            Piece::Faction => "faction",
            Piece::Effects => "effects",
            Piece::Chat => "chat",
            Piece::Chat1 => "chat1",
            Piece::Chat2 => "chat2",
            Piece::Chat3 => "chat3",
            Piece::Chat4 => "chat4",
            Piece::Settings => "settings",
            Piece::Breath => "breath",
            Piece::QuickMenus => "quickbars",
            Piece::SpellBars => "spellbars",
            Piece::UtilityBars => "utilitybars",
            Piece::EquipmentBar => "equipment",
            Piece::TargetInfo => "targetinfo",
            Piece::RaidPrompts => "raidprompts",
            Piece::Stats => "stats",
            Piece::Focus => "focus",
            Piece::MapTooltip => "maptip",
            Piece::SpellTooltip => "spelltip",
            Piece::HitRow => "combat-out",
            Piece::TakenRow => "combat-in",
            Piece::Mail => "mail",
            Piece::OneHand => "onehand",
        }
    }

    /// Its name on its outline while the HUD moves.
    pub fn label(self) -> &'static str {
        match self {
            Piece::Player => "Character",
            Piece::Group => "Group",
            Piece::Pet => "Pet",
            Piece::Target => "Target",
            Piece::TargetOfTarget => "Target of Target",
            Piece::Minimap => "Minimap",
            Piece::Quests => "Quest Tracker",
            Piece::Meter => "DPS Meter",
            Piece::Faction => "Faction Tracker",
            Piece::Effects => "Effects",
            Piece::Chat => "Chat",
            Piece::Chat1 => "Chat Tab 1",
            Piece::Chat2 => "Chat Tab 2",
            Piece::Chat3 => "Chat Tab 3",
            Piece::Chat4 => "Chat Tab 4",
            Piece::Settings => "EQOA Button",
            Piece::Breath => "Breath",
            Piece::QuickMenus => "Quick Bars",
            Piece::SpellBars => "Spell Bars",
            Piece::UtilityBars => "Utility Bars",
            Piece::EquipmentBar => "Equipment Switch",
            Piece::TargetInfo => "Target Details",
            Piece::RaidPrompts => "Raid Prompts",
            Piece::Stats => "Stat Window",
            Piece::Focus => "Focus Target",
            Piece::MapTooltip => "Map Tooltip",
            Piece::SpellTooltip => "Spell Tooltip",
            Piece::HitRow => "Your Hits",
            Piece::TakenRow => "Hits on You",
            Piece::Mail => "Mail",
            Piece::OneHand => "One-Handed Buttons",
        }
    }

    /// The sides the game keeps it at (`Hud::draw`, `Play::draw_hud`):
    /// across a wider window and up or down a taller one.
    pub fn own(self) -> (Edge, Edge) {
        match self {
            Piece::Player | Piece::Group | Piece::Pet | Piece::Effects | Piece::MapTooltip | Piece::SpellTooltip => (Edge::Start, Edge::Start),
            Piece::Target | Piece::TargetOfTarget | Piece::Focus => (Edge::Start, Edge::End),
            Piece::Stats => (Edge::Start, Edge::Middle),
            Piece::TargetInfo => (Edge::End, Edge::Middle),
            // the side the hand is on (`onehand::Layout::left`)
            Piece::OneHand => (if crate::onehand::current().layout.left() { Edge::Start } else { Edge::End }, Edge::Middle),
            Piece::RaidPrompts | Piece::HitRow | Piece::TakenRow => (Edge::Middle, Edge::Middle),
            Piece::Chat | Piece::Chat1 | Piece::Chat2 | Piece::Chat3 | Piece::Chat4 | Piece::Settings | Piece::SpellBars | Piece::EquipmentBar | Piece::Mail => (Edge::End, Edge::End),
            Piece::Minimap | Piece::Quests | Piece::Meter | Piece::Faction | Piece::Breath | Piece::QuickMenus => (Edge::End, Edge::Start),
            // the side Utility Bar Layout draws them at (`Play::draw_hud`)
            Piece::UtilityBars => match crate::settings::utility_layout() {
                crate::hudmenu::UtilityLayout::UpperLeft => (Edge::Start, Edge::Start),
                crate::hudmenu::UtilityLayout::Below => (Edge::End, Edge::End),
            },
        }
    }
}

/// Where a moved piece is: across, `dx` frame pixels from where the game would
/// put it were it kept at the screen's `h` (rather than its own side); up and
/// down the same by `v` and `dy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub h: Edge,
    pub dx: f32,
    pub v: Edge,
    pub dy: f32,
}

/// The screen beyond the frame: whole frame pixels past each side, above and
/// below (`render::ui::side`, `top`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beyond {
    pub side: f32,
    pub top: f32,
}

impl Beyond {
    pub fn of(size: (u32, u32)) -> Beyond {
        Beyond { side: render::ui::side(size), top: render::ui::top(size) }
    }

    /// The screen, in frame pixels.
    pub fn screen(self) -> [f32; 4] {
        [-self.side, -self.top, SCREEN_W + self.side, SCREEN_H + self.top]
    }

    /// How far another screen's shape is from this one's (frame pixels).
    fn apart(self, other: Beyond) -> f32 {
        (self.side - other.side).abs().max((self.top - other.top).abs())
    }
}

impl Place {
    /// How far `piece` placed here goes from where the game puts it, on a
    /// screen `b`.
    pub fn shift(self, piece: Piece, b: Beyond) -> [f32; 2] {
        let (h, v) = piece.own();
        [self.dx + self.h.reference(b.side) - h.reference(b.side), self.dy + self.v.reference(b.top) - v.reference(b.top)]
    }

    /// The place of `piece` moved `shift` on screen `b`, where it covers
    /// `rect` (frame pixels, as drawn there): measured from the screen's side
    /// nearest its middle, in thirds.
    pub fn of(piece: Piece, shift: [f32; 2], rect: [f32; 4], b: Beyond) -> Place {
        let s = b.screen();
        let third = |lo: f32, hi: f32, mid: f32| {
            let w = (hi - lo) / 3.0;
            if mid < lo + w {
                Edge::Start
            } else if mid > hi - w {
                Edge::End
            } else {
                Edge::Middle
            }
        };
        let h = third(s[0], s[2], (rect[0] + rect[2]) / 2.0);
        let v = third(s[1], s[3], (rect[1] + rect[3]) / 2.0);
        let (oh, ov) = piece.own();
        Place { h, dx: shift[0] - h.reference(b.side) + oh.reference(b.side), v, dy: shift[1] - v.reference(b.top) + ov.reference(b.top) }
    }
}

/// `shift` brought in so that `natural` (a piece's rectangle where the game
/// puts it) moved by it stays on screen `b`, in whole frame pixels; a piece
/// larger than the screen keeps its left and top on it.
pub fn clamp(shift: [f32; 2], natural: [f32; 4], b: Beyond) -> [f32; 2] {
    let s = b.screen();
    let axis = |d: f32, lo: f32, hi: f32, slo: f32, shi: f32| {
        let d = d.min(shi - hi);
        d.max(slo - lo).round()
    };
    [axis(shift[0], natural[0], natural[2], s[0], s[2]), axis(shift[1], natural[1], natural[3], s[1], s[3])]
}

/// Every moved piece's place (none for one where the game puts it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub places: [Option<Place>; N],
    pinned: [bool; N],
    percent: [u16; N],
    // PC chat dimensions are also edited in Options. Keep the Controller
    // box in its own HUD file, independent of those existing preferences.
    chat_size: Option<(u8, u8)>,
}

impl Default for Layout {
    fn default() -> Self {
        Self { places: [None; N], pinned: [false; N], percent: [100; N], chat_size: None }
    }
}

fn size_step(percent: u16) -> u16 {
    (percent.clamp(50, 200) + 2) / 5 * 5
}

impl Layout {
    fn pane_size(&self, tab: usize) -> (u8, u8) {
        if tab == 0 && !crate::settings::pc_mode() && let Some(size) = self.chat_size {
            return size;
        }
        crate::settings::chat_pane_size(tab)
    }

    pub fn get(&self, p: Piece) -> Option<Place> {
        self.places[p.index()]
    }

    pub fn set(&mut self, p: Piece, place: Option<Place>) {
        self.places[p.index()] = place;
    }

    /// As `hud.opt` keeps it: a line a moved piece, `<piece> <h> <dx> <v> <dy>`.
    pub fn to_text(self) -> String {
        let mut s = String::new();
        if let Some((width, rows)) = self.chat_size {
            s.push_str(&format!("chat-size {width} {rows}\n"));
        }
        for p in PIECES {
            if self.pinned[p.index()] { s.push_str(&format!("pin {}\n", p.key())); }
            if self.percent[p.index()] != 100 {
                s.push_str(&format!("size {} {}\n", p.key(), self.percent[p.index()]));
            }
            if let Some(at) = self.get(p) {
                s.push_str(&format!("{} {} {} {} {}\n", p.key(), at.h.key(true), at.dx, at.v.key(false), at.dy));
            }
        }
        s
    }

    /// `to_text` read back; a line that does not read is left out, its piece
    /// where the game puts it.
    pub fn from_text(s: &str) -> Layout {
        let mut l = Layout::default();
        for line in s.lines() {
            let mut it = line.split_whitespace();
            if it.clone().next() == Some("chat-size") {
                it.next();
                if let (Some(w), Some(h), None) = (it.next(), it.next(), it.next())
                    && let (Ok(width @ 50..=125), Ok(rows @ 3..=12)) = (w.parse(), h.parse())
                {
                    l.chat_size = Some((width, rows));
                }
                continue;
            }
            if it.clone().next() == Some("size") {
                it.next();
                if let (Some(name), Some(value), None) = (it.next(), it.next(), it.next())
                    && let Some(piece) = PIECES.into_iter().find(|p| p.key() == name)
                    && let Ok(percent @ 50..=200) = value.parse::<u16>()
                {
                    l.percent[piece.index()] = size_step(percent);
                }
                continue;
            }
            if it.clone().next() == Some("pin") {
                it.next();
                if let Some(name) = it.next() && it.next().is_none()
                    && let Some(piece) = PIECES.into_iter().find(|p| p.key() == name) {
                    l.pinned[piece.index()] = true;
                }
                continue;
            }
            let parsed = (|| {
                let name = it.next()?;
                let p = PIECES.into_iter().find(|p| p.key() == name)?;
                let h = Edge::from_key(it.next()?, true)?;
                let dx: f32 = it.next()?.parse().ok()?;
                let v = Edge::from_key(it.next()?, false)?;
                let dy: f32 = it.next()?.parse().ok()?;
                // far past any screen: nothing a drag made
                let sane = |d: f32| d.is_finite() && d.abs() < 10_000.0;
                (it.next().is_none() && sane(dx) && sane(dy)).then_some((p, Place { h, dx, v, dy }))
            })();
            if let Some((p, at)) = parsed {
                l.set(p, Some(at));
            }
        }
        l
    }
}

/// Screens less than this apart (`Beyond::apart`) are one shape: under what a
/// title bar and a taskbar take from full screen on the largest monitors (15).
const SAME_SHAPE: f32 = 12.0;

/// The shapes' layouts kept at most: past it, the one changed longest ago goes.
const SHAPES_MOST: usize = 6;

/// The layouts kept, one for each shape of screen the HUD was arranged on,
/// the one changed last first (Live petition 7668: full screen and a window
/// had one between them, and what was moved in the one lay over other pieces
/// in the other). One with no shape is a file's from before shapes were kept,
/// and is the first screen's it is drawn on.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shapes(Vec<(Option<Beyond>, Layout)>);

impl Shapes {
    /// `to_text` read back; a line that does not read is left out.
    fn from_text(s: &str) -> Shapes {
        let mut shape = None;
        let mut others: Vec<(Beyond, String)> = Vec::new();
        for line in s.lines() {
            let mut words = line.split_whitespace();
            let kind = words.next();
            if !matches!(kind, Some("shape" | "own")) {
                continue;
            }
            let mut number = || words.next()?.parse::<f32>().ok().filter(|n| (0.0..10_000.0).contains(n));
            let (Some(side), Some(top)) = (number(), number()) else { continue };
            let b = Beyond { side, top };
            if kind == Some("shape") {
                shape = Some(b);
                continue;
            }
            let rest = words.collect::<Vec<_>>().join(" ") + "\n";
            match others.iter_mut().find(|(o, _)| *o == b) {
                Some((_, text)) => text.push_str(&rest),
                None => others.push((b, rest)),
            }
        }
        let last = Layout::from_text(s);
        let mut kept = Shapes(Vec::new());
        if last != Layout::default() || shape.is_some() || !others.is_empty() {
            kept.0.push((shape, last));
        }
        kept.0.extend(others.into_iter().map(|(b, text)| (Some(b), Layout::from_text(&text))));
        kept.0.truncate(SHAPES_MOST);
        kept
    }

    /// As `hud.opt` keeps them: the layout changed last as `Layout` writes it
    /// (what a client from before shapes reads, the other lines passed over)
    /// and its shape, `shape <side> <top>`; then the others', each line after
    /// `own <side> <top>`, that alone for one with nothing moved. Nothing with
    /// nothing moved on any.
    fn to_text(&self) -> String {
        let mut s = String::new();
        for (i, (shape, l)) in self.0.iter().enumerate() {
            let text = l.to_text();
            if i == 0 {
                s.push_str(&text);
            }
            let Some(b) = shape else { continue };
            if i == 0 {
                s.push_str(&format!("shape {} {}\n", b.side, b.top));
            } else if text.is_empty() {
                s.push_str(&format!("own {} {}\n", b.side, b.top));
            } else {
                text.lines().for_each(|line| s.push_str(&format!("own {} {} {line}\n", b.side, b.top)));
            }
        }
        s
    }

    /// Where the layout is of the shape nearest `b`.
    fn nearest(&self, b: Beyond) -> Option<usize> {
        let far = |i: usize| self.0[i].0.map_or(f32::MAX, |s| s.apart(b));
        (0..self.0.len()).min_by(|&i, &j| far(i).total_cmp(&far(j)))
    }

    /// The layout on screen `b`: its shape's, or while it has none the one
    /// made on the shape nearest it.
    fn on(&mut self, b: Beyond) -> Layout {
        for (shape, _) in &mut self.0 {
            shape.get_or_insert(b);
        }
        self.nearest(b).map_or_else(Layout::default, |i| self.0[i].1)
    }

    /// `l` is the layout on screen `b` (before a first frame has said which,
    /// the one read first), kept as its shape's own unless it is what the
    /// shape has without one.
    fn put(&mut self, b: Option<Beyond>, l: Layout) {
        let near = b.map_or_else(|| (!self.0.is_empty()).then_some(0), |b| self.nearest(b));
        let own = near.filter(|&i| b.is_none_or(|b| self.0[i].0.is_some_and(|s| s.apart(b) < SAME_SHAPE)));
        if own.is_some() || near.is_none_or(|i| self.0[i].1 != l) {
            let shape = own.map_or(b, |i| self.0.remove(i).0);
            self.0.insert(0, (shape, l));
            self.0.truncate(SHAPES_MOST);
        }
        if self.0.iter().all(|(_, l)| *l == Layout::default()) {
            self.0.clear();
        }
    }
}

/// A kept layout's text with only what reads (`settings::transfer`'s, from
/// another device or a player's code).
pub fn clean_text(s: &str) -> String {
    Shapes::from_text(s).to_text()
}

/// A drag under way: the piece, where the press was and how far the piece
/// was moved then (frame pixels).
#[derive(Clone, Copy, Debug)]
struct Drag {
    piece: Piece,
    from: [f32; 2],
    shift: [f32; 2],
    kind: DragKind,
}

#[derive(Clone, Copy, Debug)]
enum DragKind {
    Move,
    Chat(ChatResize),
    Scale { rect: [f32; 4], direction: [f32; 2], percent: u16, place: Option<Place> },
}

#[derive(Clone, Copy)]
struct ScaleGrip {
    piece: Piece,
    rect: [f32; 4],
    direction: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
struct ChatResize {
    initial: [u8; 2],
    next: [u8; 2],
    /// Screen distance per percentage point of width and per row of height.
    unit: [f32; 2],
    /// A resize by the upper-left handle holds the opposite corner still,
    /// even when the PC preset originally aligned the box to the left edge.
    place: Option<Place>,
}

impl ChatResize {
    fn delta(self) -> [f32; 2] {
        std::array::from_fn(|i| (self.next[i] as f32 - self.initial[i] as f32) * self.unit[i])
    }

    fn update(&mut self, dx: f32, dy: f32) {
        let width = self.initial[0] as f32 + dx / self.unit[0];
        self.next = [(width / 5.0).round().clamp(10.0, 25.0) as u8 * 5,
            (self.initial[1] as f32 + dy / self.unit[1]).round().clamp(3.0, 12.0) as u8];
    }
}

/// What the bar at the top while the HUD moves has: its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Lock,
    Reset,
    Pin(Piece),
}

#[derive(Default)]
struct State {
    /// the window's place the layout was read for (`multibox`)
    read_for: Option<(usize, bool)>,
    /// the layout on the screen now, the layouts kept, and that screen (none
    /// before a first frame: `on_screen`)
    layout: Layout,
    shapes: Shapes,
    on: Option<Beyond>,
    unlocked: bool,
    /// each piece's rectangle as drawn in the last HUD frame (frame pixels,
    /// moved), and where the game put it (unmoved); those of the frame being
    /// made
    drawn: [Option<[f32; 4]>; N],
    natural: [Option<[f32; 4]>; N],
    making: [Option<[f32; 4]>; N],
    making_natural: [Option<[f32; 4]>; N],
    drag: Option<Drag>,
    /// a press Move HUD took, not let go yet
    pressed: bool,
    /// the bar's buttons where they were drawn
    buttons: Vec<([f32; 4], Button)>,
    /// Visible chat resize handles and the screen height of one row.
    chat_grips: Vec<(Piece, [f32; 4], f32)>,
    scale_grips: Vec<ScaleGrip>,
    /// How far the Controller's unplaced pet bar is down for the group over it
    /// (`stack_pet`), screen pixels.
    pet_stack: f32,
    /// How far the unplaced mail icon goes from the corner (`stack_mail`),
    /// screen pixels.
    mail_stack: [f32; 2],
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let me = crate::settings::hud_cache_key();
        if s.read_for != Some(me) {
            let shapes = Shapes::from_text(&crate::settings::hud_layout());
            let layout = shapes.0.first().map_or_else(Layout::default, |(_, l)| *l);
            *s = State { read_for: Some(me), layout, shapes, ..State::default() };
        }
        f(&mut s)
    })
}

/// The layout now.
pub fn layout() -> Layout {
    with(|s| s.layout)
}

pub fn chat_pane_size(tab: usize) -> (u8, u8) {
    with(|s| s.layout.pane_size(tab))
}

/// Whether Move HUD is on.
pub fn unlocked() -> bool {
    with(|s| s.unlocked)
}

/// A piece's size in the current interface, relative to its usual scale.
pub fn piece_scale_percent(piece: Piece) -> u16 {
    with(|s| s.layout.percent[piece.index()])
}

/// Used by the Spell Bar Size option. Its center stays put across edits even
/// for a manually placed bar, which is drawn from the retail bottom-right corner.
pub fn set_piece_scale_percent(piece: Piece, percent: u16) {
    let changed = with(|s| {
        let i = piece.index();
        let next = size_step(percent);
        if s.layout.percent[i] == next { return false; }
        if piece == Piece::SpellBars && let Some(pos) = s.layout.places[i].as_mut() {
            let global = crate::settings::client().display_ui().hud_scale as f32 / 100.0;
            pos.dx += (SCREEN_W / 2.0) * global * (f32::from(next) - f32::from(s.layout.percent[i])) / 100.0;
        }
        s.layout.percent[i] = next;
        s.natural[i] = None;
        true
    });
    if changed { keep(); }
}

/// Move HUD on or off; off ends a drag (keeping where it got to).
pub fn set_unlocked(on: bool) {
    let ended = with(|s| {
        s.unlocked = on;
        if on { None } else { s.drag.take() }
    });
    finish_drag(ended);
}

/// The HUD is drawn next on screen `b`: one of another shape than the last
/// frame's brings its own layout (`Shapes`). A drag under way ends where it
/// got to, kept for the screen it was made on.
pub fn on_screen(b: Beyond) {
    let Some(drag) = with(|s| (s.on != Some(b)).then(|| s.drag.take())) else { return };
    finish_drag(drag);
    with(|s| {
        s.layout = s.shapes.on(b);
        // measured on the last one: by it a piece would be brought in from
        // where it is not for a frame
        s.natural = [None; N];
        s.on = Some(b);
    });
}

/// Every piece where the game puts it on this shape of screen, kept so.
pub fn reset() {
    with(|s| {
        s.layout = Layout::default();
        s.drag = None;
    });
    keep();
}

/// One piece where the game (or the client, for its own) puts it, kept so:
/// Utility Bar Layout turned puts the Utility Bars where it has them, on every
/// shape of screen.
pub fn reset_piece(piece: Piece) {
    with(|s| {
        s.layout.set(piece, None);
        s.shapes.0.iter_mut().for_each(|(_, l)| l.set(piece, None));
        if s.drag.is_some_and(|d| d.piece == piece) {
            s.drag = None;
        }
    });
    keep();
}

/// The layout kept for this window (`settings::save_hud_layout`), as its
/// screen's shape has it.
fn keep() {
    let text = with(|s| {
        s.shapes.put(s.on, s.layout);
        s.shapes.to_text()
    });
    crate::settings::save_hud_layout(&text);
}

/// The Controller's pet bar, at `pet` (drawing coordinates) alone, goes `down`
/// under what the group's piece draws at `group` (as it lies on the screen).
/// Only while the player has not placed it: the stacking was in the bar's own
/// place once, and pushed a placed one down with every member (Heirloom
/// petition 4717). A group moved clear of it does not push it either.
pub fn stack_pet(down: i32, pet: [i32; 4], group: [f32; 4], b: Beyond) {
    let (_, offset) = anchor(Piece::Pet, b);
    let k = scale(Piece::Pet, b);
    let at = |x: i32, y: i32| k.point([x as f32 + offset[0], y as f32 + offset[1]]);
    let (a, z) = (at(pet[0], pet[1]), at(pet[2], pet[3]));
    with(|s| {
        let clear = a[0] >= group[2] || z[0] <= group[0] || a[1] >= group[3] || z[1] <= group[1];
        let moved = s.layout.get(Piece::Group).is_some();
        s.pet_stack = if moved && clear { 0.0 } else { down as f32 * k.factor };
    });
}

/// What the mail icon keeps off: the pieces that stand in play. Not the ones
/// that come and go over them (a window, a tooltip, Combat Text's numbers).
const MAIL_KEEPS_OFF: [Piece; 22] = [
    Piece::Player, Piece::Group, Piece::Pet, Piece::Target, Piece::TargetOfTarget, Piece::Minimap, Piece::Quests,
    Piece::Meter, Piece::Faction, Piece::Effects, Piece::Chat, Piece::Chat1, Piece::Chat2, Piece::Chat3, Piece::Chat4,
    Piece::Settings, Piece::Breath, Piece::QuickMenus, Piece::SpellBars, Piece::UtilityBars,
    Piece::EquipmentBar, Piece::Stats,
];

/// Where the mail icon goes while the player has not placed it: from
/// `natural`, its corner (drawing coordinates), to the lowest spot clear of
/// the pieces as the last frame drew them and of `pads` (the touch screen's
/// controls, frame pixels), on screen `b`.
pub fn stack_mail(natural: [i32; 4], b: Beyond, pads: &[[f32; 4]]) {
    let (_, offset) = anchor(Piece::Mail, b);
    let k = scale(Piece::Mail, b);
    let at = |x: i32, y: i32| k.point([x as f32 + offset[0], y as f32 + offset[1]]);
    let (a, z) = (at(natural[0], natural[1]), at(natural[2], natural[3]));
    with(|s| {
        let taken: Vec<[f32; 4]> = MAIL_KEEPS_OFF.iter().filter_map(|p| s.drawn[p.index()]).chain(pads.iter().copied()).collect();
        s.mail_stack = free_spot([a[0], a[1], z[0], z[1]], &taken, b.screen());
    });
}

/// How far `r` moves to be clear of `taken`: up its column past what covers
/// it, and a column further left where that column is taken up to the
/// screen's middle. Nowhere free, it stays.
fn free_spot(r: [f32; 4], taken: &[[f32; 4]], screen: [f32; 4]) -> [f32; 2] {
    const GAP: f32 = 4.0;
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let middle = (screen[1] + screen[3]) * 0.5;
    let mut x = r[0];
    while w > 0.0 && x >= screen[0] {
        let mut y = r[1];
        while y >= middle {
            // the highest top of what meets it here
            let over = taken.iter().filter(|o| o[0] < x + w + GAP && o[2] > x - GAP && o[1] < y + h + GAP && o[3] > y - GAP).map(|o| o[1]).reduce(f32::min);
            match over {
                None => return [(x - r[0]).round(), (y - r[1]).round()],
                // always up: a sum rounded back onto the top would not end
                Some(top) => y = (top - GAP - h).min(y - 1.0),
            }
        }
        x -= w + GAP;
    }
    [0.0; 2]
}

/// How far `piece` is drawn from where the game puts it now, on screen `b`:
/// its place's, kept on the screen by where it was last drawn.
pub fn shift(piece: Piece, b: Beyond) -> [f32; 2] {
    with(|s| shift_in(s, piece, b))
}

fn shift_in(s: &State, piece: Piece, b: Beyond) -> [f32; 2] {
    let raw = match s.layout.get(piece) {
        Some(at) => at.shift(piece, b),
        // Over what is at the bottom right, on either interface (`stack_mail`).
        None if piece == Piece::Mail => return s.mail_stack,
        None if s.read_for.is_some_and(|(_, pc)| pc) => match pc_offset(piece, b, &s.layout) {
            Some(offset) => offset,
            None if s.layout.percent[piece.index()] != 100 => [0.0; 2],
            None => return [0.0; 2],
        },
        // At the original Controller positions the minimap's roller ends
        // exactly where the carousel's vertical frame starts (x = 589).
        // Keep that gap when the bars move so the map and its card stay put.
        None if piece == Piece::Minimap && crate::settings::minimap_scroll()
            && s.drawn[Piece::QuickMenus.index()].is_some() => [-4.0, 0.0],
        // Under the group's bars (`stack_pet`) until the player places it.
        None if piece == Piece::Pet && s.pet_stack != 0.0 => return [0.0, s.pet_stack],
        // Spell Bar Size can enlarge an unplaced stack without a drag.
        None if s.layout.percent[piece.index()] != 100 => [0.0; 2],
        None => return [0.0; 2],
    };
    match s.natural[piece.index()] {
        Some(n) if s.read_for.is_some_and(|(_, pc)| pc) && s.layout.get(piece).is_none() && matches!(piece, Piece::Chat1 | Piece::Chat2 | Piece::Chat3 | Piece::Chat4) => {
            place_detached(s, piece, b, n, raw)
        }
        Some(n) => clamp(raw, n, b),
        None => [raw[0].round(), raw[1].round()],
    }
}

/// An unplaced pane keeps its preferred corner when there is room. Otherwise
/// try the edges of the visible HUD pieces. Earlier detached panes take
/// priority so two panes never keep stepping around each other across frames.
fn place_detached(s: &State, piece: Piece, b: Beyond, n: [f32; 4], preferred: [f32; 2]) -> [f32; 2] {
    let mut obstacles = s.drawn;
    for p in [Piece::Chat1, Piece::Chat2, Piece::Chat3, Piece::Chat4] {
        if p == piece || (p.index() > piece.index() && s.layout.get(p).is_none()) {
            obstacles[p.index()] = None;
        }
    }
    let gap = 4.0;
    let covered = |[x, y]: [f32; 2]| -> f32 { obstacles.iter().flatten().map(|r| {
        let w = (n[2] + x).min(r[2] + gap) - (n[0] + x).max(r[0] - gap);
        let h = (n[3] + y).min(r[3] + gap) - (n[1] + y).max(r[1] - gap);
        w.max(0.0) * h.max(0.0)
    }).sum() };
    let wanted = clamp(preferred, n, b);
    let mut cover = covered(wanted);
    if cover == 0.0 { return wanted; }
    let screen = b.screen();
    let mut best = wanted;
    let mut distance = 0.0;
    for r in obstacles.iter().flatten() {
        for x in [wanted[0], screen[0] - n[0] + gap, screen[2] - n[2] - gap, r[2] - n[0] + gap + 1.0, r[0] - n[2] - gap - 1.0] {
            for y in [wanted[1], r[3] - n[1] + gap + 1.0, r[1] - n[3] - gap - 1.0] {
                let at = clamp([x, y], n, b);
                let d = (at[0] - wanted[0]).abs() + (at[1] - wanted[1]).abs();
                if cover == 0.0 && d >= distance { continue; }
                let overlap = covered(at);
                if overlap < cover || (overlap == cover && d < distance) {
                    best = at;
                    cover = overlap;
                    distance = d;
                }
            }
        }
    }
    best
}

/// The PC action bars are centered, the target above them and chat in two
/// columns at the sides. Lift main chat clear of the bars on narrower displays.
fn pc_offset(piece: Piece, b: Beyond, layout: &Layout) -> Option<[f32; 2]> {
    let c = crate::settings::client();
    let k = c.hud_scale as f32 * 0.01;
    let factor = |p: Piece| k * f32::from(layout.percent[p.index()]) / 100.0;
    let spell = factor(Piece::SpellBars);
    let chat = factor(Piece::Chat);
    let width = SCREEN_W + 2.0 * b.side;
    let chat_width = (crate::chat::ChatSize::BASE_WIDTH as f32 * c.chat_width as f32 / 100.0 * chat).min(width);
    let side_room = (width - 340.0 * spell) * 0.5;
    // Reserve one extra row for a character's packed special abilities.
    let spell_height = (29.0 * (c.pc_action_rows.clamp(1, 4) as f32 + 1.0) + 8.0) * spell;
    let main_y = if chat_width + 10.0 > side_room { -spell_height } else { -4.0 };
    let left = -width + chat_width - 25.0 * chat + 8.0;
    // a chat row: Chat Text Size less 4 (17 at the game's)
    let row = f32::from(c.chat_text_size.clamp(crate::settings::CHAT_TEXT_MIN, crate::settings::CHAT_TEXT_MAX)) - 4.0;
    let pane_height = (c.chat_rows as f32 * row + 76.0) * chat;
    let tab_height = |i: usize, p| (c.chat_pane_sizes[i].map_or(c.chat_rows, |s| s[1]) as f32 * row + 76.0) * factor(p);
    let gear_lift = if 171.0 * factor(Piece::EquipmentBar) + 8.0 > side_room { (spell_height - 40.0 * k).max(0.0) } else { 0.0 };
    let right_y = -122.0 * k - gear_lift;
    Some(match piece {
        // Beside the group, with room for two raid columns at the default size.
        Piece::Pet => [212.0 * k, 0.0],
        Piece::SpellBars => [-b.side - 320.0 * (1.0 - spell), -3.0],
        Piece::Target => [320.0 + b.side - 107.0 * factor(piece), 18.0 - SCREEN_H - 2.0 * b.top + 100.0 * factor(piece)],
        Piece::TargetOfTarget => {
            let [x, y] = crate::hud::TARGET_OF_TARGET_AT;
            let center = x + crate::hud::TARGET_OF_TARGET_WIDTH / 2.0;
            let below_target = y - crate::hud::TARGET_AT[1] as f32;
            // Center below the PC target's default spot, allowing for its scale.
            [320.0 + b.side - center * factor(piece),
                18.0 - SCREEN_H - 2.0 * b.top + below_target * factor(Piece::Target) + (SCREEN_H - y) * factor(piece)]
        }
        Piece::Chat => [left, main_y],
        Piece::Chat1 => {
            let [pane_width, rows] = c.chat_pane_sizes[0].unwrap_or([c.chat_width, c.chat_rows]);
            let height = (rows as f32 * row + 76.0) * factor(piece);
            // Main chat rises above four spell bars at 4:3. When that leaves
            // too little space below the player frame, use the other column.
            if SCREEN_H + 2.0 * b.top + main_y - pane_height - height < 90.0 * k {
                return Some([-8.0, right_y]);
            }
            let dx = (crate::chat::ChatSize::BASE_WIDTH as f32 * pane_width as f32 / 100.0 * factor(piece)).min(width) - chat_width;
            [left + dx, main_y - pane_height]
        }
        Piece::Chat2 => [-8.0, right_y],
        Piece::Chat3 => [-8.0, right_y - tab_height(1, Piece::Chat2)],
        Piece::Chat4 => [-8.0, right_y - tab_height(1, Piece::Chat2) - tab_height(2, Piece::Chat3)],
        Piece::EquipmentBar => [-8.0, 94.0 * factor(piece) - gear_lift],
        Piece::UtilityBars if c.utility_layout == crate::hudmenu::UtilityLayout::Below => [-8.0, 94.0 * factor(piece) - gear_lift],
        _ => return None,
    })
}

/// The piece's frame corner and how far widescreen or portrait moves that corner.
fn anchor(piece: Piece, b: Beyond) -> ([f32; 2], [f32; 2]) {
    let (h, v) = piece.own();
    let edge = |e, span| match e { Edge::Start => 0.0, Edge::Middle => span * 0.5, Edge::End => span };
    ([edge(h, SCREEN_W), edge(v, SCREEN_H)], [h.reference(b.side), v.reference(b.top)])
}

/// Scale about the piece's own corner for both drawing and hit testing.
/// Controller raid prompts and target details retain their original window
/// size at 100%, independent of the global HUD Size setting.
pub fn scale(piece: Piece, b: Beyond) -> HudScale {
    let (corner, offset) = anchor(piece, b);
    let windowed = matches!(piece, Piece::RaidPrompts | Piece::TargetInfo) && !crate::settings::pc_mode();
    let global = if windowed { 1.0 } else { crate::settings::client().display_ui().hud_scale as f32 / 100.0 };
    // On-Screen Button Size
    let global = if piece == Piece::OneHand { global * f32::from(crate::onehand::current().size) / 100.0 } else { global };
    HudScale { origin: [corner[0] + offset[0], corner[1] + offset[1]], factor: global * (f32::from(piece_scale_percent(piece)) / 100.0) }
}

/// A pointer in frame pixels, expressed in the piece's original drawing coordinates.
pub fn local_point(piece: Piece, p: [f32; 2], b: Beyond) -> [f32; 2] {
    let moved = shift(piece, b);
    let (_, offset) = anchor(piece, b);
    let q = scale(piece, b).inverse([p[0] - moved[0], p[1] - moved[1]]);
    [q[0] - offset[0], q[1] - offset[1]]
}

/// Where a piece's drawing coordinates land, including its saved move. Used by
/// layers drawn outside the main HUD pass.
pub fn frame_point(piece: Piece, p: [f32; 2], b: Beyond) -> [f32; 2] {
    let moved = shift(piece, b);
    let (_, offset) = anchor(piece, b);
    let q = scale(piece, b).point([p[0] + offset[0], p[1] + offset[1]]);
    [q[0] + moved[0], q[1] + moved[1]]
}

/// A piece begun on `ui` (`end`): what it draws is scaled and moved together.
pub struct Mark {
    piece: Piece,
    from: usize,
    shift: [f32; 2],
    before: [f32; 2],
    before_scale: HudScale,
}

/// `piece` is drawn next on `ui`, moved where the player put it.
pub fn begin(ui: &mut Ui, piece: Piece) -> Mark {
    let b = Beyond { side: ui.side(), top: ui.top() };
    let shift = shift(piece, b);
    let before = std::mem::replace(&mut ui.shift, shift);
    let before_scale = std::mem::replace(&mut ui.hud_scale, scale(piece, b));
    Mark { piece, from: ui.quads.len(), shift, before, before_scale }
}

/// The piece `m` drawn: the rectangle its quads cover noted (beside what the
/// frame noted of it already) and `ui`'s shift as it was.
pub fn end(ui: &mut Ui, m: Mark) {
    ui.shift = m.before;
    ui.hud_scale = m.before_scale;
    if let Some(r) = covered(&ui.quads[m.from.min(ui.quads.len())..]) {
        note(m.piece, r, m.shift);
    }
}

/// The piece `m` drawn so far noted as `end` notes it, and the mark for what
/// follows: drawn at the piece's shift but not counted in it, as the name over
/// the stacked bars, which may run past the screen's side. Counted, `clamp`
/// moved the whole block in from the edge it was placed against while such a
/// name showed (petition 2547, "UI Stacked shifting when placed against the
/// edge - Shifts when you select a spell that would show its name off the
/// screen"). End the mark it gives with `end`.
pub fn seal(ui: &mut Ui, m: Mark) -> Mark {
    if let Some(r) = covered(&ui.quads[m.from.min(ui.quads.len())..]) {
        note(m.piece, r, m.shift);
    }
    Mark { from: usize::MAX, ..m }
}

/// The screen's left and right as the piece of `m` draws (its frame pixels
/// before its shift), whole pixels within it.
pub fn screen_x(ui: &Ui, m: &Mark) -> [i32; 2] {
    let b = Beyond { side: ui.side(), top: ui.top() };
    let s = b.screen();
    [local_point(m.piece, [s[0], 0.0], b)[0].ceil() as i32, local_point(m.piece, [s[2], 0.0], b)[0].floor() as i32]
}

/// The screen as the piece of `m` draws (`screen_x`, and its top and
/// bottom): left, top, right, bottom, whole pixels within it.
pub fn screen_rect(ui: &Ui, m: &Mark) -> [i32; 4] {
    let b = Beyond { side: ui.side(), top: ui.top() };
    let s = b.screen();
    let (a, z) = (local_point(m.piece, [s[0], s[1]], b), local_point(m.piece, [s[2], s[3]], b));
    [a[0].ceil() as i32, a[1].ceil() as i32, z[0].floor() as i32, z[1].floor() as i32]
}

/// The frame rectangle `quads` show: each one's bounds within its cut, a quad
/// cut to nothing left out. A name scrolled in its box (`TextScroll`: the quick
/// bar's selected ability, 158 pixels wide) is drawn whole and cut to the box;
/// its whole length counted, a long name ran the piece off the screen's side
/// and `clamp` moved the bar with every step of the scroll (the server owner's
/// skeleton shadow knight, 2026-11-11: "a long spell name is making the spell
/// bar move from left to right across the screen").
fn covered(quads: &[render::ui::Quad]) -> Option<[f32; 4]> {
    let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for q in quads {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in &q.pos {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
        if let Some([x0, y0, x1, y1]) = q.clip {
            b = [b[0].max(x0 as f32), b[1].max(y0 as f32), b[2].min(x1 as f32), b[3].min(y1 as f32)];
        }
        if b[0] <= b[2] && b[1] <= b[3] {
            r = [r[0].min(b[0]), r[1].min(b[1]), r[2].max(b[2]), r[3].max(b[3])];
        }
    }
    (r[0] <= r[2]).then_some(r)
}

/// `piece` covers frame rectangle `r` as drawn this frame, moved `shift`
/// (what it draws elsewhere: the minimap's own layer).
pub fn note(piece: Piece, r: [f32; 4], shift: [f32; 2]) {
    with(|s| {
        let i = piece.index();
        let join = |a: Option<[f32; 4]>, b: [f32; 4]| Some(a.map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]));
        s.making[i] = join(s.making[i], r);
        s.making_natural[i] = join(s.making_natural[i], [r[0] - shift[0], r[1] - shift[1], r[2] - shift[0], r[3] - shift[1]]);
    });
}

/// A HUD frame begun: nothing drawn of it yet.
pub fn frame_begin() {
    with(|s| {
        s.making = [None; N];
        s.making_natural = [None; N];
    });
}

/// A HUD frame made: what it drew is where the pieces are (`at`), and where
/// the game put them keeps the next frame's on the screen (`shift`). A piece
/// being dragged keeps where it was last seen, if it is not drawn now.
pub fn frame_end() {
    with(|s| {
        for i in 0..N {
            let dragged = s.drag.is_some_and(|d| d.piece.index() == i);
            if s.making[i].is_some() || !dragged {
                s.drawn[i] = s.making[i];
                s.natural[i] = s.making_natural[i].or(if dragged { s.natural[i] } else { None });
            }
        }
    });
}

/// Where `piece` was drawn in the last HUD frame (frame pixels).
pub fn drawn(piece: Piece) -> Option<[f32; 4]> {
    with(|s| s.drawn[piece.index()])
}

/// The pieces drawn in the last HUD frame and where.
pub fn drawn_all() -> Vec<(Piece, [f32; 4])> {
    with(|s| PIECES.iter().filter_map(|&p| s.drawn[p.index()].map(|r| (p, r))).collect())
}

/// How near a piece a press picks it up (frame pixels): a thin one (the
/// breath gauge) is still easy to take.
const REACH: f32 = 3.0;

/// The piece at frame point `p` while the HUD moves: of those drawn there
/// the smallest (the pet's bar inside a raid list's reach).
fn piece_at_in(s: &State, p: [f32; 2]) -> Option<Piece> {
    let inside = |r: [f32; 4]| p[0] >= r[0] - REACH && p[0] <= r[2] + REACH && p[1] >= r[1] - REACH && p[1] <= r[3] + REACH;
    PIECES
        .iter()
        .filter_map(|&k| s.drawn[k.index()].filter(|&r| inside(r)).map(|r| (k, (r[2] - r[0]) * (r[3] - r[1]))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// A detached pane can acquire a new automatic position as neighboring pieces
/// change. Start an edit at the position the player actually saw and clicked.
fn drawn_shift(s: &State, piece: Piece, b: Beyond) -> [f32; 2] {
    let i = piece.index();
    match (s.drawn[i], s.natural[i]) {
        (Some(rect), Some(natural)) => [rect[0] - natural[0], rect[1] - natural[1]],
        _ => shift_in(s, piece, b),
    }
}

/// What a press at frame point `p` on screen `b` took while the HUD moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// nothing: the press is the world's as ever
    None,
    /// a piece, now dragged
    Piece(Piece),
    /// a button of the bar's, done
    Button(Button),
}

/// A press at frame point `p` while the HUD moves: a button of the bar's is
/// done at once (Lock, Reset), a piece is picked up.
pub fn press(p: [f32; 2], b: Beyond) -> Press {
    let hit = with(|s| {
        if !s.unlocked {
            return Press::None;
        }
        if let Some(&(_, k)) = s.buttons.iter().rev().find(|(r, _)| p[0] >= r[0] && p[0] <= r[2] && p[1] >= r[1] && p[1] <= r[3]) {
            return Press::Button(k);
        }
        if let Some(&(piece, _, row)) = s.chat_grips.iter().rev().find(|(piece, r, _)| !s.layout.pinned[piece.index()]
            && p[0] >= r[0] && p[0] < r[2] && p[1] >= r[1] && p[1] < r[3])
            && let Some(tab) = piece.chat_tab()
        {
            let c = crate::settings::client().display_ui();
            let (w, h) = s.layout.pane_size(tab);
            let initial = [w, h];
            let width = crate::chat::ChatSize::BASE_WIDTH as f32 * c.hud_scale as f32 / 10_000.0
                * (f32::from(s.layout.percent[piece.index()]) / 100.0);
            let place = s.drawn[piece.index()].map(|rect| Place::of(piece, drawn_shift(s, piece, b), rect, b));
            let resize = ChatResize { initial, next: initial, unit: [width, row], place };
            s.drag = Some(Drag { piece, from: p, shift: [0.0; 2], kind: DragKind::Chat(resize) });
            return Press::Piece(piece);
        }
        if let Some(&grip) = s.scale_grips.iter().rev().find(|g| {
            let [l, t, r, b] = g.rect;
            !s.layout.pinned[g.piece.index()] && l <= p[0] && p[0] < r && t <= p[1] && p[1] < b
        }) && let Some(rect) = s.drawn[grip.piece.index()] {
            let piece = grip.piece;
            let kind = DragKind::Scale { rect, direction: grip.direction, percent: s.layout.percent[piece.index()], place: s.layout.get(piece) };
            s.drag = Some(Drag { piece, from: p, shift: drawn_shift(s, piece, b), kind });
            return Press::Piece(piece);
        }
        let Some(piece) = piece_at_in(s, p) else { return Press::None };
        if s.layout.pinned[piece.index()] { return Press::Piece(piece); }
        let shift = drawn_shift(s, piece, b);
        s.drag = Some(Drag { piece, from: p, shift, kind: DragKind::Move });
        Press::Piece(piece)
    });
    if hit != Press::None {
        with(|s| s.pressed = true);
    }
    match hit {
        Press::Button(Button::Lock) => set_unlocked(false),
        Press::Button(Button::Reset) => reset(),
        Press::Button(Button::Pin(p)) => {
            with(|s| {
                let pin = !s.layout.pinned[p.index()];
                if pin && s.layout.get(p).is_none() && let Some(rect) = s.drawn[p.index()] {
                    let at = Place::of(p, drawn_shift(s, p, b), rect, b);
                    s.layout.set(p, Some(at));
                }
                s.layout.pinned[p.index()] = pin;
            });
            keep();
        }
        _ => {}
    }
    hit
}

/// Whether a piece is being dragged.
pub fn dragging() -> bool {
    with(|s| s.drag.is_some())
}

/// The pointer at frame point `p` on screen `b`: the piece dragged goes
/// with it, kept on the screen.
pub fn drag_to(p: [f32; 2], b: Beyond) {
    with(|s| {
        let Some(d) = s.drag else { return };
        let i = d.piece.index();
        match d.kind {
            DragKind::Chat(mut resize) => {
                resize.update(d.from[0] - p[0], d.from[1] - p[1]);
                s.drag = Some(Drag { kind: DragKind::Chat(resize), ..d });
                return;
            }
            DragKind::Scale { rect, direction, percent, place } => {
                let deltas: [f32; 2] = std::array::from_fn(|a| {
                    direction[a] * (p[a] - d.from[a]) / (rect[a+2] - rect[a]).max(32.0)
                });
                let delta = if deltas[0].abs() >= deltas[1].abs() { deltas[0] } else { deltas[1] };
                let next = size_step((f32::from(percent) * (1.0 + delta)).round() as u16);
                if s.layout.percent[i] == next { return; }
                s.layout.percent[i] = next;
                // Reproject the original bounds, not the last mouse event, so
                // rounding never accumulates. Keep the opposite corner stationary.
                let (corner, offset) = anchor(d.piece, b);
                let ratio = f32::from(next) / f32::from(percent);
                let natural: [f32; 4] = std::array::from_fn(|j| {
                    let a = j % 2;
                    let origin = corner[a] + offset[a];
                    origin + (rect[j] - d.shift[a] - origin) * ratio
                });
                s.natural[i] = Some(natural);
                if next == percent { s.layout.set(d.piece, place); return; }
                let want = std::array::from_fn(|a| {
                    let fixed = if direction[a] > 0.0 { a } else { a + 2 };
                    rect[fixed] - natural[fixed]
                });
                let to = clamp(want, natural, b);
                let drawn = std::array::from_fn(|j| natural[j] + to[j % 2]);
                s.layout.set(d.piece, Some(Place::of(d.piece, to, drawn, b)));
                return;
            }
            DragKind::Move => {}
        }
        let want = [d.shift[0] + p[0] - d.from[0], d.shift[1] + p[1] - d.from[1]];
        let Some(n) = s.natural[i] else { return };
        let to = clamp(want, n, b);
        let rect = [n[0] + to[0], n[1] + to[1], n[2] + to[0], n[3] + to[1]];
        // A tooltip's zero is the screen corner. None follows the minimap or
        // the spell's bar.
        // Nor the pet's while it is under the group: none goes back there. Nor
        // the mail icon's while it is up off the corner, the same way.
        let kept = matches!(d.piece, Piece::MapTooltip | Piece::SpellTooltip) || (d.piece == Piece::Pet && s.pet_stack != 0.0)
            || (d.piece == Piece::Mail && s.mail_stack != [0.0; 2]);
        let place = (to != [0.0; 2] || kept).then(|| Place::of(d.piece, to, rect, b));
        s.layout.set(d.piece, place);
    });
}

/// The press let go: a piece dragged stays where it is, kept. False when
/// Move HUD took no press (the release is the world's).
pub fn release() -> bool {
    let (pressed, drag) = with(|s| (std::mem::take(&mut s.pressed), s.drag.take()));
    finish_drag(drag);
    pressed || drag.is_some()
}

fn finish_drag(drag: Option<Drag>) {
    let Some(d) = drag else { return };
    if let DragKind::Chat(size) = d.kind {
        if size.initial != size.next {
            let controller = !crate::settings::pc_mode();
            with(|s| {
                if let Some(place) = size.place { s.layout.set(d.piece, Some(place)); }
                if controller { s.layout.chat_size = Some(size.next.into()); }
            });
            if controller || size.place.is_some() { keep(); }
            if !controller && let Some(tab) = d.piece.chat_tab() {
                crate::settings::keep_chat_pane_size(tab, size.next[0], size.next[1]);
            }
        }
    } else {
        keep();
    }
}

/// The bar's buttons drawn over `r` (frame pixels) this frame, for `press`.
pub fn set_buttons(b: Vec<([f32; 4], Button)>) {
    with(|s| s.buttons = b);
}

/// The piece being dragged, if any.
pub fn dragged() -> Option<Piece> {
    with(|s| s.drag.map(|d| d.piece))
}

/// `/hud`: Move HUD turned (no word), on (`move`, `unlock`), off (`lock`), or
/// every piece back (`reset`); the line said in the chat box.
pub fn command(arg: &str) -> String {
    // the profiles (petition 2947): /hud save|load|delete <name>, /hud list
    let (word, name) = arg.trim().split_once(char::is_whitespace).map_or((arg.trim(), ""), |(w, n)| (w, n.trim()));
    match word.to_ascii_lowercase().as_str() {
        "save" => return save_profile(name),
        "load" => return load_profile(name),
        "delete" | "remove" => return delete_profile(name),
        "list" | "profiles" => return list_profiles(),
        _ => {}
    }
    command_word(arg).to_string()
}

/// `/hud`'s words that are not a profile's.
fn command_word(arg: &str) -> &'static str {
    match arg.trim().to_ascii_lowercase().as_str() {
        "" => {
            let on = !unlocked();
            set_unlocked(on);
            if on { MOVING } else { LOCKED }
        }
        "move" | "unlock" | "on" => {
            set_unlocked(true);
            MOVING
        }
        "lock" | "off" | "done" => {
            set_unlocked(false);
            LOCKED
        }
        "reset" => {
            reset();
            "The HUD is back where the game puts it."
        }
        _ => "Type /hud to move the HUD's pieces (drag them; /hud again to lock them), /hud reset to put them back; /hud save, load or delete <name> and /hud list for named layouts.",
    }
}

// ---- named layouts (Heirloom petition 2947) --------------------------------

/// Named layouts at most, and a name's longest (characters).
pub const PROFILES_MOST: usize = 20;
const PROFILE_NAME_MOST: usize = 24;

/// The profiles file read (`settings::hud_profiles`): each `profile <name>`
/// line, then the layout's lines (`Layout::to_text`, and `hudscale <n>`) up
/// to the next; in the order they were first saved.
fn profiles() -> Vec<(String, String)> {
    profiles_in(&crate::settings::hud_profiles())
}

/// A profiles file's text read (`profiles`).
fn profiles_in(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("profile ") {
            out.push((name.trim().to_string(), String::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    out
}

/// A profiles file's text (`keep_profiles`).
fn profiles_text(list: &[(String, String)]) -> String {
    list.iter().map(|(n, b)| format!("profile {n}\n{b}")).collect()
}

fn keep_profiles(list: &[(String, String)]) -> bool {
    crate::settings::save_hud_profiles(&profiles_text(list))
}

/// The layouts now as `hud.opt` keeps them (`Shapes::to_text`), this screen's
/// first (what a client from before shapes reads): a set's of Settings
/// Transfer (`settings::transfer`).
pub fn layout_text() -> String {
    with(|s| {
        let mut shapes = s.shapes.clone();
        shapes.put(s.on, s.layout);
        shapes.to_text()
    })
}

/// Settings Transfer's named layouts (`settings::transfer::load`): a set's
/// profiles file (`incoming`) merged into this device's (`kept`), the text to
/// keep. Each of the set's whose name reads (`profile_name`) goes in, its
/// layout as `Layout` reads it and its HUD Scale where it is one, over one of
/// the name (any case) where it stands; the device's others stay, in their
/// order, and the set's new ones follow them.
pub fn merge_profiles(kept: &str, incoming: &str) -> String {
    let mut list = profiles_in(kept);
    for (name, body) in profiles_in(incoming) {
        let Some(name) = profile_name(&name) else { continue };
        let scale = body.lines().find_map(|l| l.strip_prefix("hudscale ")).and_then(|v| v.trim().parse::<u8>().ok()).filter(|v| (crate::settings::HUD_SCALE_MIN..=crate::settings::HUD_SCALE_MAX).contains(v));
        let body = format!("{}{}", Layout::from_text(&body).to_text(), scale.map_or_else(String::new, |v| format!("hudscale {v}\n")));
        match find(&list, &name) {
            Some(i) => list[i] = (name, body),
            None => list.push((name, body)),
        }
    }
    profiles_text(&list)
}

/// A profile's name as typed: its words, one space between, letters,
/// digits, `-` and `_`; none when empty, too long or holding anything else.
fn profile_name(name: &str) -> Option<String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let ok = !n.is_empty() && n.chars().count() <= PROFILE_NAME_MOST && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    ok.then_some(n)
}

/// The profile of `name` (any case) in `list`.
fn find(list: &[(String, String)], name: &str) -> Option<usize> {
    list.iter().position(|(n, _)| n.eq_ignore_ascii_case(name))
}

/// The names kept, for the options' list.
pub fn profile_names() -> Vec<String> {
    profiles().into_iter().map(|(n, _)| n).collect()
}

/// The HUD as it is now (every piece's place and size, and the interface's
/// HUD Scale) kept under `name`, over one of the name.
pub fn save_profile(name: &str) -> String {
    let Some(name) = profile_name(name) else {
        return format!("Name the layout: /hud save <name> (letters, digits, - and _, {PROFILE_NAME_MOST} at most).");
    };
    let body = format!("{}hudscale {}\n", with(|s| s.layout.to_text()), crate::settings::hud_scale_percent());
    let mut list = profiles();
    match find(&list, &name) {
        Some(i) => list[i] = (name.clone(), body),
        None if list.len() >= PROFILES_MOST => return format!("There are {PROFILES_MOST} HUD layouts already: /hud delete one first."),
        None => list.push((name.clone(), body)),
    }
    if keep_profiles(&list) { format!("HUD layout \"{name}\" saved: /hud load {name} puts it back.") } else { "The HUD layout could not be saved.".to_string() }
}

/// The profile `name` put on the HUD: its places, sizes and HUD Scale,
/// kept as this window's layout (as a drag keeps one).
pub fn load_profile(name: &str) -> String {
    let list = profiles();
    let Some(i) = find(&list, name.trim()) else {
        return if name.trim().is_empty() { "Which layout? /hud load <name> (/hud list names them).".to_string() } else { format!("No HUD layout is named \"{}\" (/hud list names them).", name.trim()) };
    };
    let (name, body) = &list[i];
    with(|s| {
        s.layout = Layout::from_text(body);
        s.drag = None;
        s.natural = [None; N];
    });
    keep();
    if let Some(v) = body.lines().find_map(|l| l.strip_prefix("hudscale ")).and_then(|v| v.trim().parse::<u8>().ok()) {
        crate::settings::set_hud_scale_percent(v);
    }
    format!("HUD layout \"{name}\" loaded.")
}

/// The profile `name` let go.
pub fn delete_profile(name: &str) -> String {
    let mut list = profiles();
    let Some(i) = find(&list, name.trim()) else {
        return format!("No HUD layout is named \"{}\".", name.trim());
    };
    let (gone, _) = list.remove(i);
    if keep_profiles(&list) { format!("HUD layout \"{gone}\" deleted.") } else { "The HUD layouts could not be saved.".to_string() }
}

thread_local! {
    /// The profile Extended's HUD Layouts row shows (an index of `profile_names`).
    static PICKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Extended's HUD Layouts row moved `d` through the profiles' names.
pub fn step_picked(d: i32) {
    let n = profile_names().len();
    if n > 0 {
        PICKED.with(|p| p.set((p.get() as i64 + i64::from(d.signum())).rem_euclid(n as i64) as usize));
    }
}

/// The profile Extended's HUD Layouts row shows: none with none saved.
pub fn picked() -> Option<String> {
    let names = profile_names();
    let i = PICKED.with(|p| p.get());
    names.get(i).or(names.first()).cloned()
}

thread_local! {
    /// What Extended's Save HUD Layout row saves over: 0 a new layout, else
    /// the `profile_names` entry before it (Heirloom petition 3266).
    static SAVE_PICK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Extended's Save HUD Layout row moved `d` round a new layout and the
/// profiles' names.
pub fn step_save_pick(d: i32) {
    let n = profile_names().len() as i64 + 1;
    SAVE_PICK.with(|p| p.set((p.get() as i64 + i64::from(d.signum())).rem_euclid(n) as usize));
}

/// The profile Save HUD Layout saves over: none for a new one.
pub fn save_target() -> Option<String> {
    let i = SAVE_PICK.with(|p| p.get());
    profile_names().get(i.checked_sub(1)?).cloned()
}

/// A new profile's name: the first "Layout N" (from 1) no profile has.
pub fn new_profile_name() -> String {
    let list = profiles();
    (1..).map(|n| format!("Layout {n}")).find(|n| find(&list, n).is_none()).unwrap_or_default()
}

/// Save HUD Layout's ✕ (Heirloom petition 3266: "save and load the HUD
/// layout from the options menu instead of typing a chat command"): the HUD
/// as it is now kept under the row's name (`save_target`, else
/// `new_profile_name`), as `/hud save` keeps it; then both rows name it, so
/// Load HUD Layout puts it back. Whether it was kept, and what to say.
pub fn save_picked() -> (bool, String) {
    let name = save_target().unwrap_or_else(new_profile_name);
    let said = save_profile(&name);
    // `save_profile`'s own words when it kept it
    let kept = said.contains("\" saved");
    match find(&profiles(), &name).filter(|_| kept) {
        Some(i) => {
            SAVE_PICK.with(|p| p.set(i + 1));
            PICKED.with(|p| p.set(i));
            (true, format!("Saved as {name}"))
        }
        None => (false, said),
    }
}

/// The profiles' names in a line.
fn list_profiles() -> String {
    let names = profile_names();
    if names.is_empty() { "No HUD layouts saved: /hud save <name> keeps the HUD as it is now.".to_string() } else { format!("HUD layouts: {} (/hud load <name>)", names.join(", ")) }
}

const MOVING: &str = "Move HUD: drag the HUD's pieces where you want them; /hud or Lock at the top when done.";
const LOCKED: &str = "The HUD is locked.";

/// The words' height on the outlines and the bar (frame pixels).
const TEXT_H: f32 = 11.0;
const FILL: [f32; 4] = [1.0, 0.85, 0.25, 0.10];
const FILL_HELD: [f32; 4] = [1.0, 0.85, 0.25, 0.25];
const EDGE: [f32; 4] = [1.0, 0.85, 0.25, 0.9];
const WORDS: [f32; 4] = [1.0, 0.95, 0.7, 1.0];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
const BAR: [f32; 4] = [0.0, 0.0, 0.0, 0.7];
const BUTTON: [f32; 4] = [0.35, 0.3, 0.12, 0.95];

/// The bar's words.
const BAR_TEXT: &str = "Move HUD: drag a piece or resize from a corner";

/// Diagonal grips face the screen's center and its opposite corner, so even a
/// piece flush against two edges has room to grow. Keep clear of title controls.
fn grips(piece: Piece, r: [f32; 4], b: Beyond) -> [ScaleGrip; 2] {
    const W: f32 = 11.0;
    let screen = b.screen();
    let inward: [f32; 2] = std::array::from_fn(|a| {
        if r[a] + r[a+2] <= screen[a] + screen[a+2] { 1.0 } else { -1.0 }
    });
    [inward, [-inward[0], -inward[1]]].map(|direction| {
        let x = if direction[0] < 0.0 { r[0] } else { r[2] - W };
        let y = if direction[1] < 0.0 { r[1] - W } else { r[3] - 2.0 };
        let x = x.clamp(screen[0], screen[2] - W);
        let y = y.clamp(screen[1], screen[3] - W);
        ScaleGrip { piece, rect: [x, y, x + W, y + W], direction }
    })
}

#[cfg(test)]
pub(crate) fn scale_grips(piece: Piece) -> Vec<([f32; 4], [f32; 2])> {
    with(|s| s.scale_grips.iter().filter(|g| g.piece == piece).map(|g| (g.rect, g.direction)).collect())
}

/// Move HUD's look, over the HUD drawn this frame (`frame_end` first): each
/// piece's outline, a light fill (the one held fuller) and its name, and at
/// the top of the screen the bar with its two buttons, noted for `press`.
/// Placed and cut to the whole screen, past the frame's sides and above and
/// below it.
pub fn draw_moving(r: &mut crate::ui::UiRaster) {
    let (Some(white), Some(font)) = (r.assets.white, r.assets.font) else { return };
    let ui = &mut *r.ui;
    let (anchor, vertical, shift) = (ui.anchor, ui.vertical, ui.shift);
    ui.anchor = render::ui::Anchor::Middle;
    ui.vertical = render::ui::Vertical::Middle;
    ui.shift = [0.0; 2];
    let b = Beyond { side: ui.side(), top: ui.top() };
    let held = dragged();
    let fill = |ui: &mut Ui, r: [f32; 4], color: [f32; 4]| {
        ui.push_whole(render::ui::Quad { tex: white, blend: 3, pos: [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]], uv: [[0.5, 0.5]; 4], color, clip: None });
    };
    let scale = TEXT_H / ui.fonts[font].height.max(1) as f32;
    let width = |ui: &Ui, s: &str| ui.fonts[font].string_width(&crate::ui::wide(s)) as f32 * scale;
    let words = |ui: &mut Ui, x: f32, y: f32, s: &str, color: [f32; 4]| {
        let w = crate::ui::wide(s);
        let from = ui.quads.len();
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            ui.text_scaled(font, x + dx, y + dy, scale, BLACK, &w);
        }
        ui.text_scaled(font, x, y, scale, color, &w);
        for q in &mut ui.quads[from..] {
            q.clip = Some(render::ui::WHOLE);
        }
    };
    let drag = with(|s| s.drag);
    let mut chat_grips = Vec::new();
    let mut scale_grips = Vec::new();
    let mut buttons = Vec::new();
    let pins = with(|s| s.layout.pinned);
    for (piece, mut at) in drawn_all() {
        if held == Some(piece) && let Some(Drag { kind: DragKind::Chat(size), .. }) = drag {
            let [dx, dy] = size.delta();
            at[0] -= dx;
            at[1] -= dy;
        }
        fill(ui, at, if held == Some(piece) { FILL_HELD } else { FILL });
        for e in [[at[0], at[1], at[2], at[1] + 1.0], [at[0], at[3] - 1.0, at[2], at[3]], [at[0], at[1], at[0] + 1.0, at[3]], [at[2] - 1.0, at[1], at[2], at[3]]] {
            fill(ui, e, EDGE);
        }
        // Keep the edit handles readable over a pane's tabs and the
        // action bar's own icons while the player is arranging the HUD.
        fill(ui, [at[0] + 1.0, at[1] + 1.0, at[2] - 1.0, (at[1] + TEXT_H + 5.0).min(at[3])], [0.075, 0.065, 0.04, 0.97]);
        let mut x = at[0] + 3.0;
        if piece.chat_tab().is_some() && !pins[piece.index()] {
            let right = x + width(ui, "Resize") + 6.0;
            let grip = [at[0], at[1], right, at[1] + TEXT_H + 5.0];
            fill(ui, grip, BUTTON);
            words(ui, x, at[1] + 2.0, "Resize", [1.0; 4]);
            // a row of the pane's, at Chat Text Size (`ui::TextScale`)
            let h = (ui.fonts[font].height as f32 * crate::settings::chat_text_scale()).round();
            let row = (h - 4.0).max(1.0) * crate::hudlayout::scale(piece, b).factor;
            chat_grips.push((piece, grip, row));
            x = right + 3.0;
        }
        words(ui, x, at[1] + 2.0, piece.label(), WORDS);
        let label = if pins[piece.index()] { "Unpin" } else { "Pin" };
        let w = width(ui, label) + 8.0;
        let left = (at[2] - w).max(x + width(ui, piece.label()) + 3.0).clamp(-b.side, SCREEN_W + b.side - w);
        // the mail icon is smaller than its Pin, which would cover it: its own
        // goes over it
        let over = if piece == Piece::Mail { TEXT_H + 5.0 } else { 0.0 };
        let top = (at[1] - over).clamp(-b.top, SCREEN_H + b.top - TEXT_H - 5.0);
        let rect = [left, top, left + w, top + TEXT_H + 5.0];
        fill(ui, rect, BUTTON);
        words(ui, left + 4.0, top + 2.0, label, [1.0; 4]);
        buttons.push((rect, Button::Pin(piece)));
        if !pins[piece.index()] {
            for grip in grips(piece, at, b) {
                let [l, t, r, bottom] = grip.rect;
                let [dx, dy] = grip.direction;
                let (cx, cy) = ((l + r) * 0.5, (t + bottom) * 0.5);
                // On a short piece at the display edge, keep Pin and the
                // chat reflow grip exposed; the opposite corner still works.
                if buttons.iter().any(|(btn, _)| btn[0] <= cx && cx < btn[2] && btn[1] <= cy && cy < btn[3])
                    || chat_grips.iter().any(|(_, btn, _)| btn[0] <= cx && cx < btn[2] && btn[1] <= cy && cy < btn[3]) { continue; }
                fill(ui, grip.rect, BUTTON);
                for step in [-2.5, -0.5, 1.5] {
                    let (x, y) = (cx + dx * step, cy + dy * step);
                    fill(ui, [x - 1., y - 1., x + 1., y + 1.], WORDS);
                }
                let (x, y) = (cx + dx * 3., cy + dy * 3.);
                fill(ui, [x.min(cx) - 0.8, y - 0.8, x.max(cx) + 0.8, y + 0.8], WORDS);
                fill(ui, [x - 0.8, y.min(cy) - 0.8, x + 0.8, y.max(cy) + 0.8], WORDS);
                scale_grips.push(grip);
            }
        }
    }
    with(|s| { s.chat_grips = chat_grips; s.scale_grips = scale_grips; });
    // the bar: its words, Reset and Lock, in the middle of the screen's top
    let pad = 4.0;
    let (lock_w, reset_w) = (width(ui, "Lock") + pad * 4.0, width(ui, "Reset") + pad * 4.0);
    let size_label;
    let title = if let Some(Drag { piece, kind: DragKind::Scale { .. }, .. }) = drag {
        size_label = format!("{}  {}%", piece.label(), piece_scale_percent(piece));
        size_label.as_str()
    } else if crate::settings::pc_mode() { BAR_TEXT } else { "Move HUD   L3 cursor   Hold X to drag or resize" };
    let text_w = width(ui, title);
    let w = pad * 3.0 + text_w + pad * 2.0 + reset_w + pad + lock_w;
    let h = TEXT_H + pad * 2.0;
    let (x0, y0) = (320.0 - w / 2.0, -b.top + 4.0);
    fill(ui, [x0, y0, x0 + w, y0 + h], BAR);
    words(ui, x0 + pad * 3.0, y0 + pad, title, WORDS);
    let mut x = x0 + pad * 3.0 + text_w + pad * 2.0;
    for (label, bw, k) in [("Reset", reset_w, Button::Reset), ("Lock", lock_w, Button::Lock)] {
        let rr = [x, y0 + 2.0, x + bw, y0 + h - 2.0];
        fill(ui, rr, BUTTON);
        words(ui, x + pad * 2.0, y0 + pad, label, [1.0; 4]);
        buttons.push((rr, k));
        x += bw + pad;
    }
    set_buttons(buttons);
    ui.anchor = anchor;
    ui.vertical = vertical;
    ui.shift = shift;
}

#[cfg(test)]
pub(crate) fn testing_reset() {
    STATE.with(|s| *s.borrow_mut() = State::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: Beyond = Beyond { side: 106.0, top: 0.0 };
    const TALL: Beyond = Beyond { side: 0.0, top: 85.0 };
    const FOUR: Beyond = Beyond { side: 0.0, top: 0.0 };

    #[test]
    fn corner_drags_size_each_piece_keep_the_far_corner_and_restore_the_saved_profile() {
        testing_reset();
        crate::settings::testing::reset(false);
        for pc in [false, true] {
            crate::settings::set_ui_mode(pc).unwrap();
            size_every_piece();
            crate::settings::set_ui_mode(!pc).unwrap();
            assert!(PIECES.into_iter().all(|p| piece_scale_percent(p) == 100));
            crate::settings::set_ui_mode(pc).unwrap();
            assert!(PIECES.into_iter().all(|p| piece_scale_percent(p) == 125));
            reset();
            testing_reset();
            assert_eq!(layout(), Layout::default());
        }
    }

    fn size_every_piece() {
        set_unlocked(true);
        for piece in PIECES {
            let rect = [230.0, 150.0, 330.0, 214.0];
            // Put the piece in clear space so the screen edge does not limit its growth.
            with(|s| s.layout.set(piece, Some(Place::of(piece, [0.0; 2], rect, WIDE))));
            frame_begin();
            note(piece, rect, [0.0; 2]);
            frame_end();
            let grip = grips(piece, rect, WIDE)[0];
            with(|s| s.scale_grips = vec![grip]);
            let start = [(grip.rect[0] + grip.rect[2]) * 0.5, (grip.rect[1] + grip.rect[3]) * 0.5];
            let far = std::array::from_fn(|a| rect[if grip.direction[a] > 0.0 { a } else { a + 2 }]);
            let fixed = local_point(piece, far, WIDE);
            assert_eq!(press(start, WIDE), Press::Piece(piece));
            drag_to([start[0] + 25.0 * grip.direction[0], start[1] + 16.0 * grip.direction[1]], WIDE);
            assert!(release());
            assert_eq!(piece_scale_percent(piece), 125, "{piece:?}");
            let after = frame_point(piece, fixed, WIDE);
            assert!((far[0] - after[0]).abs() <= 0.51 && (far[1] - after[1]).abs() <= 0.51, "{piece:?}: {far:?} -> {after:?}");
        }
    }

    /// Heirloom ticket 3949: the Controller interface's Target Details card
    /// (drawn through `begin` there too, `Play`'s frame) is picked up and
    /// moved by Move HUD as the PC's is, and kept moved, at its native size
    /// whatever the Controller's HUD Scale (a window there, `scale`).
    #[test]
    fn controller_target_details_card_moves() {
        testing_reset();
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(false).unwrap();
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: false, controller_hud_scale: 50, ..crate::settings::client() });
        set_unlocked(true);
        let piece = Piece::TargetInfo;
        let local = [520.0, 250.0];
        for b in [FOUR, WIDE, TALL] {
            let rect = [frame_point(piece, [500.0, 235.0], b), frame_point(piece, [695.0, 320.0], b)];
            frame_begin();
            note(piece, [rect[0][0], rect[0][1], rect[1][0], rect[1][1]], shift(piece, b));
            frame_end();
            let before = frame_point(piece, local, b);
            assert_eq!(press(before, b), Press::Piece(piece), "{b:?}");
            drag_to([before[0] - 120.0, before[1] + 40.0], b);
            assert!(release());
            let after = frame_point(piece, local, b);
            assert!((after[0] - (before[0] - 120.0)).abs() <= 0.51 && (after[1] - (before[1] + 40.0)).abs() <= 0.51, "{b:?}: {before:?} -> {after:?}");
            assert_eq!(scale(piece, b).factor, 1.0, "the Controller's card keeps its size");
            reset();
        }
        crate::settings::testing::reset(false);
        testing_reset();
    }

    /// The mail icon unplaced (`stack_mail`): in the corner with nothing
    /// there, up past the chat box and a touch pad's control, a column left
    /// where its own is taken to the screen's middle; placed, it stays put.
    #[test]
    fn the_unplaced_mail_icon_keeps_off_what_is_under_it() {
        testing_reset();
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(false).unwrap();
        let natural = crate::mailicon::natural();
        let at = |b: Beyond| {
            let [dx, dy] = shift(Piece::Mail, b);
            let n = natural.map(|v| v as f32);
            [n[0] + b.side + dx, n[1] + b.top + dy, n[2] + b.side + dx, n[3] + b.top + dy]
        };
        let drawn = |piece, r| {
            frame_begin();
            note(piece, r, [0.0; 2]);
            frame_end();
        };
        for b in [FOUR, WIDE, TALL] {
            stack_mail(natural, b, &[]);
            assert_eq!(shift(Piece::Mail, b), [0.0; 2], "{b:?}: the corner");
        }
        let chat = [201.0, 331.0, 643.0, 449.0];
        drawn(Piece::Chat, chat);
        stack_mail(natural, FOUR, &[]);
        let r = at(FOUR);
        assert!(r[0] == natural[0] as f32 && r[3] <= chat[1] && r[3] > chat[1] - 8.0, "over the chat box: {r:?}");
        let pad = [590.0, 270.0, 640.0, 330.0];
        stack_mail(natural, FOUR, &[pad]);
        let r = at(FOUR);
        assert!(r[3] <= pad[1] && r[3] > pad[1] - 8.0, "and over the pad: {r:?}");
        drawn(Piece::Chat, [600.0, 200.0, 640.0, 448.0]);
        stack_mail(natural, FOUR, &[]);
        let r = at(FOUR);
        assert!(r[1] == natural[1] as f32 && r[2] <= 600.0 && r[2] > 560.0, "a column left: {r:?}");
        // a window over it and Combat Text's numbers do not move it
        for p in [Piece::TargetInfo, Piece::HitRow, Piece::MapTooltip, Piece::SpellTooltip] {
            drawn(p, [0.0, 0.0, 640.0, 448.0]);
            stack_mail(natural, FOUR, &[]);
            assert_eq!(shift(Piece::Mail, FOUR), [0.0; 2], "{p:?}");
        }
        with(|s| s.layout.set(Piece::Mail, Some(Place { h: Edge::Middle, v: Edge::Middle, dx: 0.0, dy: 0.0 })));
        let before = shift(Piece::Mail, FOUR);
        drawn(Piece::Chat, chat);
        stack_mail(natural, FOUR, &[pad]);
        assert_eq!(shift(Piece::Mail, FOUR), before, "placed by the player");
        testing_reset();
    }

    #[test]
    fn size_records_can_be_added_to_old_placements_without_losing_valid_records() {
        let old = "pin target\ntarget l 5 b -8\n";
        let before = Layout::from_text(old);
        assert_eq!(before.percent, [100; N]);
        let mut expected = before;
        expected.percent[Piece::Target.index()] = 135;
        let config = format!("{old}size target 136\nsize target 500\nsize typo 150\nsize chat -5\nsize minimap 55 extra\n");
        assert_eq!(Layout::from_text(&config), expected);
        assert_eq!(Layout::from_text(&expected.to_text()), expected);
    }

    #[test]
    fn scaled_hud_pointers_follow_each_piece_and_its_saved_move() {
        testing_reset();
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, hud_scale: 75, ..Default::default() });
        let local = [400.0, 360.0];
        for b in [FOUR, WIDE, TALL] {
            for piece in PIECES {
                with(|s| s.layout.set(piece, Some(Place { h: Edge::Middle, v: Edge::Middle, dx: 12.0, dy: -20.0 })));
                let shown = frame_point(piece, local, b);
                assert_eq!(local_point(piece, shown, b), local, "{piece:?}, {b:?}");
            }
        }
        with(|s| {
            s.layout = Layout::default();
            s.layout.set(Piece::Chat, Some(Place { h: Edge::End, v: Edge::End, dx: 0.0, dy: 0.0 }));
        });
        assert_eq!(frame_point(Piece::Chat, local, WIDE), [566.0, 382.0]);
        assert_eq!(frame_point(Piece::Player, [40.0, 20.0], TALL), [30.0, -70.0]);
    }

    /// The Controller interface's HUD Scale (petition 2912): every HUD piece
    /// scaled about its own corner and pointed at through the same scale,
    /// but the raid prompts and the target info, which it draws as windows;
    /// an older file's `hud_scale` (the PC's) does not reach it. The control:
    /// at its default the game's HUD, every point where it was.
    #[test]
    fn controller_hud_scale_sizes_and_points_at_every_piece() {
        testing_reset();
        crate::settings::testing::reset(false);
        // (One-Handed Mode's strip has a size of its own over this one)
        let onehand = crate::onehand::Settings { size: 100, ..Default::default() };
        let legacy = crate::settings::ClientOptions { pc_mode: false, hud_scale: 75, onehand, ..Default::default() };
        crate::settings::set_client(legacy);
        let local = [40.0, 20.0];
        for b in [FOUR, WIDE, TALL] {
            for piece in PIECES {
                assert_eq!(scale(piece, b).factor, 1.0, "{piece:?}: the PC's 75 is not the Controller's");
                assert_eq!(frame_point(piece, local, b), [local[0] + anchor(piece, b).1[0], local[1] + anchor(piece, b).1[1]], "{piece:?}: where it was");
            }
        }
        crate::settings::set_client(crate::settings::ClientOptions { controller_hud_scale: 50, ..legacy });
        for b in [FOUR, WIDE, TALL] {
            for piece in PIECES {
                let windowed = matches!(piece, Piece::RaidPrompts | Piece::TargetInfo);
                assert_eq!(scale(piece, b).factor, if windowed { 1.0 } else { 0.5 }, "{piece:?}, {b:?}");
                let shown = frame_point(piece, [400.0, 360.0], b);
                assert_eq!(local_point(piece, shown, b), [400.0, 360.0], "{piece:?}, {b:?}: pointed at where drawn");
            }
        }
        // the player's frame, at the top left, half its distance from there
        assert_eq!(frame_point(Piece::Player, local, FOUR), [20.0, 10.0]);
        // the PC interface keeps its own scale
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, controller_hud_scale: 50, ..legacy });
        assert_eq!(scale(Piece::Player, FOUR).factor, 0.75);
        crate::settings::testing::reset(false);
    }

    #[test]
    fn controller_chat_reflows_without_changing_pc_preferences() {
        use crate::settings;
        settings::testing::reset(false);
        testing_reset();
        settings::set_ui_mode(true).unwrap();
        settings::keep_chat_pane_size(0, 85, 8);
        settings::set_ui_mode(false).unwrap();
        set_unlocked(true);
        assert_eq!(chat_pane_size(0), (100, 5));
        with(|s| s.chat_grips.push((Piece::Chat, [200.0, 330.0, 245.0, 347.0], 17.0)));
        assert_eq!(press([210.0, 338.0], FOUR), Press::Piece(Piece::Chat));
        drag_to([325.5, 304.0], FOUR);
        assert_eq!(chat_pane_size(0), (100, 5));
        assert!(release());
        assert_eq!(chat_pane_size(0), (75, 7));
        settings::set_ui_mode(true).unwrap();
        assert_eq!(chat_pane_size(0), (85, 8));
        settings::set_ui_mode(false).unwrap();
        assert_eq!(chat_pane_size(0), (75, 7));
        reset();
        assert_eq!(chat_pane_size(0), (100, 5));
        for bad in ["chat-size 49 5", "chat-size 100 13", "chat-size 100 4 extra"] {
            assert_eq!(Layout::from_text(bad), Layout::default());
        }
    }

    #[test]
    fn chat_grip_resizes_on_release_and_keeps_only_its_settings() {
        testing_reset();
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, nameplate_scale: 150, ..Default::default() });
        set_unlocked(true);
        with(|s| s.chat_grips.push((Piece::Chat, [200.0, 330.0, 245.0, 347.0], 17.0)));
        assert_eq!(press([210.0, 338.0], FOUR), Press::Piece(Piece::Chat));
        drag_to([325.5, 304.0], FOUR);
        assert_eq!(crate::settings::client().chat_width, 100, "reflow on release");
        assert!(release());
        let c = crate::settings::client();
        assert_eq!((c.chat_width, c.chat_rows, c.nameplate_scale), (75, 7, 150));
        let saved = String::from_utf8(crate::settings::testing::kept("client.opt").unwrap()).unwrap();
        assert!(saved.contains("chat_width=75") && saved.contains("chat_rows=7"));
        assert!(!saved.contains("nameplate_scale"), "other unsaved changes stay pending");
        assert_eq!(layout(), Layout::default());
        with(|s| s.chat_grips.push((Piece::Chat2, [165.0, 220.0, 210.0, 236.0], 17.0)));
        assert_eq!(press([170.0, 228.0], FOUR), Press::Piece(Piece::Chat2));
        drag_to([245.0, 262.0], FOUR);
        assert!(release());
        assert_eq!(crate::settings::chat_pane_size(2), (60, 5));
        assert_eq!(crate::settings::chat_pane_size(0), (75, 7));
    }

    #[test]
    fn controller_minimap_keeps_its_gutter_when_the_carousel_moves() {
        crate::settings::testing::reset(false);
        testing_reset();
        assert_eq!(shift(Piece::Minimap, WIDE), [0.0; 2]);
        with(|s| s.drawn[Piece::QuickMenus.index()] = Some([536.0, 13.0, 741.0, 186.0]));
        assert_eq!(shift(Piece::Minimap, WIDE), [-4.0, 0.0]);
        let moved = Place { h: Edge::End, v: Edge::Start, dx: -62.0, dy: 12.0 };
        with(|s| s.layout.set(Piece::Minimap, Some(moved)));
        assert_eq!(shift(Piece::Minimap, WIDE), [-62.0, 12.0]);
        with(|s| {
            s.layout = Layout::default();
            s.layout.set(Piece::QuickMenus, Some(moved));
        });
        assert_eq!(shift(Piece::Minimap, WIDE), [-4.0, 0.0]);
    }

    #[test]
    fn a_detached_pc_pane_clears_the_player_frame_at_four_by_three() {
        testing_reset();
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(true).unwrap();
        crate::settings::set_chat_detached(1, true).unwrap();
        crate::settings::keep_chat_pane_size(1, 70, 5);
        // The 640x480 renderer's measured frame rectangles, with four spell rows.
        let fixed = [
            (Piece::Player, [8.5, 12.75, 109.65, 71.4]), (Piece::Target, [246.0, 18.0, 393.9, 69.85]),
            (Piece::Minimap, [496.35, 38.25, 596.65, 141.95]), (Piece::Chat, [6.55, 164.15, 244.55, 318.85]),
            (Piece::SpellBars, [175.5, 346.4, 464.5, 445.0]), (Piece::UtilityBars, [486.65, 358.85, 603.1, 383.5]),
            (Piece::EquipmentBar, [486.65, 389.45, 632.0, 414.1]), (Piece::Settings, [551.6, 418.25, 631.5, 440.35]),
        ];
        let natural = [385.0, 323.05, 642.55, 448.85];
        let bounds = |[x, y]: [f32; 2]| [natural[0] + x, natural[1] + y, natural[2] + x, natural[3] + y];
        let clear = |a: [f32; 4], b: [f32; 4]| a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
        let first = bounds(shift(Piece::Chat1, FOUR));
        assert!(fixed.iter().all(|(_, r)| clear(first, *r)), "clear on the first draw, before the renderer measures the pane");
        with(|s| {
            for (p, r) in fixed { s.drawn[p.index()] = Some(r); }
            s.natural[Piece::Chat1.index()] = Some(natural);
            s.natural[Piece::Chat2.index()] = Some(natural);
        });
        let pane = bounds(shift(Piece::Chat1, FOUR));
        assert!(pane[0] > 300.0 && pane[2] <= 640.0);
        assert!(fixed.iter().all(|(_, r)| clear(pane, *r)));
        with(|s| s.drawn[Piece::Chat1.index()] = Some(pane));
        let second = bounds(shift(Piece::Chat2, FOUR));
        assert_ne!(second, pane, "another detached tab finds a separate place");
        set_unlocked(true);
        set_buttons(vec![([2.0, 2.0, 24.0, 20.0], Button::Pin(Piece::Chat1))]);
        press([8.0, 8.0], FOUR);
        release();
        assert!(layout().get(Piece::Chat1).is_some(), "pin captures the automatically chosen location");
        with(|s| s.drawn[Piece::Minimap.index()] = Some(pane));
        assert_eq!(bounds(shift(Piece::Chat1, FOUR)), pane, "new obstacles do not move a pinned pane");
        assert!(pc_offset(Piece::Chat1, WIDE, &layout()).unwrap()[0] < -100.0, "a wide display keeps Tells above Main on the left");
        crate::settings::testing::reset(false);
        testing_reset();
    }

    #[test]
    fn pc_pins_and_placements_survive_mode_switches() {
        crate::settings::testing::reset(false);
        testing_reset();
        crate::settings::set_ui_mode(true).unwrap();
        let piece = Piece::Chat1;
        for b in [FOUR, WIDE, TALL] {
            let mid = frame_point(Piece::SpellBars, [320.0, 400.0], b);
            assert!((mid[0] - 320.0).abs() <= 0.51);
            let main = frame_point(Piece::Chat, [400.0, 400.0], b);
            let above = frame_point(piece, [400.0, 400.0], b);
            if b == FOUR {
                assert!(above[0] > main[0] + 100.0, "the narrow layout uses the right column");
            } else {
                assert!(above[1] < main[1] - 90.0 && (above[0] - main[0]).abs() < 0.1);
            }
        }
        let place = Place { h: Edge::Start, dx: -130.0, v: Edge::Start, dy: -40.0 };
        with(|s| s.layout.set(piece, Some(place)));
        let button = [4.0, 4.0, 26.0, 22.0];
        set_unlocked(true);
        set_buttons(vec![(button, Button::Pin(piece))]);
        assert_eq!(press([10.0; 2], FOUR), Press::Button(Button::Pin(piece)));
        release();
        with(|s| s.drawn[piece.index()] = Some([30.0, 30.0, 120.0, 100.0]));
        assert_eq!(press([80.0; 2], FOUR), Press::Piece(piece));
        assert!(!dragging());
        release();
        crate::settings::set_ui_mode(false).unwrap();
        assert!(!unlocked() && !layout().pinned[piece.index()] && layout().get(piece).is_none());
        crate::settings::set_ui_mode(true).unwrap();
        assert_eq!(layout().get(piece), Some(place));
        assert!(layout().pinned[piece.index()]);
        set_unlocked(true);
        set_buttons(vec![(button, Button::Pin(piece))]);
        press([10.0; 2], FOUR);
        release();
        with(|s| s.drawn[piece.index()] = Some([30.0, 30.0, 120.0, 100.0]));
        press([80.0; 2], FOUR);
        assert!(dragging());
        release();
    }

    /// A place keeps the distance from the side it was measured from: the
    /// chat box (the right's) put at the left of a wide screen is measured
    /// from the left, so a wider screen leaves it as far from the left, where
    /// a shift kept from its own side would carry it into the middle. The
    /// control: on the screen it was placed on, the shift is the drag's.
    #[test]
    fn a_place_keeps_its_distance_from_the_side_nearest_it() {
        let chat_natural = [200.0 + WIDE.side, 331.0, 640.0 + WIDE.side, 448.0];
        let to = [-400.0, -100.0];
        let rect = [chat_natural[0] + to[0], chat_natural[1] + to[1], chat_natural[2] + to[0], chat_natural[3] + to[1]];
        let at = Place::of(Piece::Chat, to, rect, WIDE);
        assert_eq!((at.h, at.v), (Edge::Start, Edge::Middle), "its middle is in the left third, the middle third");
        assert_eq!(at.shift(Piece::Chat, WIDE), to, "the control: where it was dropped");
        // a wider screen: the chat's own side (the right) went 50 out, the
        // piece stays as far from the left (50 out the other way)
        let wider = Beyond { side: 156.0, top: 0.0 };
        let s = at.shift(Piece::Chat, wider);
        let left = chat_natural[0] + 50.0 + s[0];
        assert_eq!(left - (-wider.side), rect[0] - (-WIDE.side), "as far from the left");
        // a piece of the left's at its own side: no matter the width, its shift is the drag's
        let p = Place::of(Piece::Player, [5.0, 5.0], [0.0, 20.0, 190.0, 80.0], WIDE);
        assert_eq!(p.h, Edge::Start);
        assert_eq!(p.shift(Piece::Player, wider), [5.0, 5.0]);
        assert_eq!(p.shift(Piece::Player, TALL), [5.0, 5.0]);
    }

    /// A piece is kept on the screen, whole pixels; a window made smaller
    /// brings it in. The control: one already on the screen is left alone.
    #[test]
    fn a_piece_is_kept_on_the_screen() {
        let n = [10.0, 15.0, 200.0, 80.0];
        assert_eq!(clamp([20.4, 30.6], n, FOUR), [20.0, 31.0], "the control: on the screen");
        assert_eq!(clamp([600.0, 0.0], n, FOUR), [440.0, 0.0], "its right at the screen's");
        assert_eq!(clamp([-50.0, -40.0], n, FOUR), [-10.0, -15.0], "its left and top at the screen's");
        assert_eq!(clamp([-200.0, 0.0], n, WIDE), [-116.0, 0.0], "a wide screen's left is past the frame's");
        assert_eq!(clamp([0.0, 500.0], n, TALL), [0.0, 448.0 + 85.0 - 80.0], "a tall screen's bottom");
        // larger than the screen: its left and top on it
        assert_eq!(clamp([30.0, 0.0], [0.0, 0.0, 700.0, 10.0], FOUR), [0.0, 0.0]);
    }

    /// What `hud.opt` keeps reads back the same; a line that does not read
    /// leaves its piece where the game puts it. The control: an empty file is
    /// every piece unmoved.
    #[test]
    fn the_layout_reads_back_what_it_kept() {
        assert_eq!(Layout::from_text(""), Layout::default(), "the control");
        let mut l = Layout::default();
        l.set(Piece::Chat, Some(Place { h: Edge::Start, dx: -12.5, v: Edge::Middle, dy: 40.0 }));
        l.set(Piece::Minimap, Some(Place { h: Edge::End, dx: 3.0, v: Edge::End, dy: -7.0 }));
        let text = l.to_text();
        assert_eq!(text, "minimap r 3 b -7\nchat l -12.5 m 40\n");
        assert_eq!(Layout::from_text(&text), l);
        let odd = "chat l -12.5 m 40\nnothing r 1 t 1\npet x 1 t 1\npet l 1 t\npet l nan t 1\npet l 1e9 t 1\ngroup l 1 t 1 more\n";
        let back = Layout::from_text(odd);
        assert_eq!(back.get(Piece::Chat), l.get(Piece::Chat));
        assert!(PIECES.iter().filter(|&&p| p != Piece::Chat).all(|&p| back.get(p).is_none()), "the rest unmoved: {back:?}");
    }

    /// The pet's bar on screen `b` as a frame draws it, moved as the player
    /// has it there: the rectangle it covers.
    fn pet_drawn(b: Beyond) -> [f32; 4] {
        on_screen(b);
        frame_begin();
        let s = shift(Piece::Pet, b);
        note(Piece::Pet, [20.0 - b.side + s[0], 20.0 - b.top + s[1], 194.0 - b.side + s[0], 66.0 - b.top + s[1]], s);
        frame_end();
        drawn(Piece::Pet).unwrap()
    }

    /// The pet's bar picked up as last drawn and moved `by`, not let go.
    fn pet_dragged(b: Beyond, by: [f32; 2]) {
        set_unlocked(true);
        let r = drawn(Piece::Pet).unwrap();
        let at = [(r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5];
        assert_eq!(press(at, b), Press::Piece(Piece::Pet));
        drag_to([at[0] + by[0], at[1] + by[1]], b);
    }

    fn pet_moved(b: Beyond, by: [f32; 2]) {
        pet_dragged(b, by);
        assert!(release());
        set_unlocked(false);
    }

    /// A 1920x1080 monitor's full screen, its maximized window (1920x1017) and
    /// a phone held up.
    const FULL: Beyond = Beyond { side: 78.0, top: 0.0 };
    const WINDOW: Beyond = Beyond { side: 102.0, top: 0.0 };
    const PHONE: Beyond = Beyond { side: 0.0, top: 468.0 };

    /// Live petition 7668: full screen and the window each keep their own
    /// layout, over a restart too. A shape nothing was moved on has the one
    /// made on the shape nearest it; one near enough is that shape, and what
    /// is moved there is moved on it. Reset is the shape's own.
    #[test]
    fn each_shape_of_screen_keeps_its_own_layout() {
        testing_reset();
        crate::settings::testing::reset(false);
        assert_eq!(pet_drawn(WINDOW)[..2], [-82.0, 20.0], "where the game puts it");
        pet_moved(WINDOW, [60.0, 40.0]);
        assert_eq!(pet_drawn(WINDOW)[..2], [-22.0, 60.0]);
        assert_eq!(pet_drawn(FULL)[..2], [2.0, 60.0], "not arranged there: the window's, as far from its side");
        assert!(!crate::settings::hud_layout().contains("own "), "a look at a shape keeps nothing");
        pet_moved(FULL, [0.0, 50.0]);
        assert_eq!(pet_drawn(FULL)[..2], [2.0, 110.0]);
        assert_eq!(pet_drawn(WINDOW)[..2], [-22.0, 60.0], "the window's comes back with the window");
        assert_eq!(pet_drawn(FULL)[..2], [2.0, 110.0], "and full screen's with it");
        assert_eq!(crate::settings::hud_layout(), "pet l 60 t 90\nshape 78 0\nown 102 0 pet l 60 t 40\n");
        for (b, y) in [(WINDOW, 60.0), (FULL, 110.0), (WINDOW, 60.0)] {
            testing_reset();
            assert_eq!(pet_drawn(b)[1], y, "the next start on {b:?}");
        }
        // between them, by the nearest; 6 from full screen's is full screen's
        assert_eq!(pet_drawn(Beyond { side: 95.0, top: 0.0 })[1], 60.0);
        assert_eq!(pet_drawn(PHONE)[1], 110.0 - PHONE.top);
        let near = Beyond { side: 84.0, top: 0.0 };
        assert_eq!(pet_drawn(near)[1], 110.0);
        pet_moved(near, [0.0, 10.0]);
        assert_eq!((pet_drawn(FULL)[1], pet_drawn(WINDOW)[1]), (120.0, 60.0));
        // Reset on the one leaves the other
        on_screen(FULL);
        reset();
        assert_eq!((pet_drawn(FULL)[1], pet_drawn(WINDOW)[1]), (20.0, 60.0));
        testing_reset();
        assert_eq!((pet_drawn(FULL)[1], pet_drawn(WINDOW)[1]), (20.0, 60.0), "kept so");
        reset();
        assert_eq!(crate::settings::hud_layout(), "", "nothing moved on any");
        testing_reset();
    }

    /// A file from before shapes were kept is the first screen's it is drawn
    /// on; a client from before them reads the layout changed last out of a
    /// file with them. A drag under way as the shape changes (full screen by
    /// its key) ends there, kept for the screen it was made on. A named layout
    /// goes on the screen it is loaded on alone; Utility Bar Layout's turn
    /// puts its bars back on every one.
    #[test]
    fn a_layout_from_before_shapes_and_what_changes_with_them() {
        testing_reset();
        crate::settings::testing::reset(false);
        assert!(crate::settings::save_hud_layout("pet l 60 t 40\nutilitybars l 5 t 5\n"));
        assert_eq!(pet_drawn(WINDOW)[..2], [-22.0, 60.0]);
        assert_eq!(pet_drawn(FULL)[..2], [2.0, 60.0]);
        pet_dragged(FULL, [0.0, 50.0]);
        assert_eq!(pet_drawn(WINDOW)[..2], [-22.0, 60.0], "the window's, no drag of it");
        assert!(!dragging() && release() && !release(), "the press is still Move HUD's to let go");
        set_unlocked(false);
        let text = crate::settings::hud_layout();
        assert_eq!(text, "pet l 60 t 90\nutilitybars l 5 t 5\nshape 78 0\nown 102 0 pet l 60 t 40\nown 102 0 utilitybars l 5 t 5\n");
        assert_eq!(Layout::from_text(&text).to_text(), "pet l 60 t 90\nutilitybars l 5 t 5\n", "an earlier client's");
        assert_eq!(layout_text(), "pet l 60 t 40\nutilitybars l 5 t 5\nshape 102 0\nown 78 0 pet l 60 t 90\nown 78 0 utilitybars l 5 t 5\n",
            "Settings Transfer's holds them all, the one in view first");
        assert_eq!(clean_text(&text), text);
        // a named layout, made of the window's, put on full screen
        assert!(save_profile("Window").contains("saved"));
        pet_drawn(FULL);
        reset_piece(Piece::UtilityBars);
        assert!(!crate::settings::hud_layout().contains("utilitybars"), "back on both: {:?}", crate::settings::hud_layout());
        assert!(load_profile("window").contains("loaded"));
        assert_eq!((pet_drawn(FULL)[1], pet_drawn(WINDOW)[1]), (60.0, 60.0));
        assert!(layout().get(Piece::UtilityBars).is_none(), "the window's as it was");
        pet_moved(WINDOW, [0.0, 30.0]);
        assert_eq!((pet_drawn(FULL)[1], pet_drawn(WINDOW)[1]), (60.0, 90.0));
        testing_reset();
    }

    /// Lines of the shapes' that do not read are left out, and past the most
    /// kept the one changed longest ago goes. The control: what was written
    /// reads back.
    #[test]
    fn the_shapes_read_back_what_was_kept() {
        let pet = |dy: f32| {
            let mut l = Layout::default();
            l.set(Piece::Pet, Some(Place { h: Edge::Start, dx: 1.0, v: Edge::Start, dy }));
            l
        };
        let mut kept = Shapes::default();
        for i in 0..SHAPES_MOST + 2 {
            kept.put(Some(Beyond { side: 20.0 * i as f32, top: 0.0 }), pet(i as f32));
        }
        kept.put(Some(PHONE), Layout::default());
        assert_eq!(kept.0.iter().map(|(b, _)| b.unwrap().side).collect::<Vec<_>>(), [0.0, 140.0, 120.0, 100.0, 80.0, 60.0]);
        assert_eq!(Shapes::from_text(&kept.to_text()), kept, "the control: {}", kept.to_text());
        let odd = "pet l 1 t 3\nshape 78 -1\nshape 78\nown 1e9 0 pet l 1 t 1\nown nan 0 pet l 1 t 1\nown 20 0 nothing l 1 t 1\nown 40 0 pet l 1 t 4\n";
        let read = Shapes::from_text(odd);
        assert_eq!(read.0, [(None, pet(3.0)), (Some(Beyond { side: 20.0, top: 0.0 }), Layout::default()), (Some(Beyond { side: 40.0, top: 0.0 }), pet(4.0))]);
        assert_eq!(Shapes::from_text(""), Shapes::default());
    }

    /// Move HUD on: a press on a piece drawn picks it up (the smallest under
    /// it), the drag moves it (kept on the screen), the release keeps it; the
    /// next frame draws it there. Reset puts it back. Locked, a press is the
    /// world's. The control: a press off every piece takes nothing.
    #[test]
    fn a_piece_is_dragged_kept_and_reset() {
        testing_reset();
        crate::settings::testing::reset(false);
        let frame = |shift_of: &dyn Fn(Piece) -> [f32; 2]| {
            frame_begin();
            for (p, r) in [(Piece::Player, [10.0, 15.0, 200.0, 80.0]), (Piece::Chat, [200.0, 331.0, 640.0, 448.0]), (Piece::Pet, [20.0, 60.0, 194.0, 106.0])] {
                let s = shift_of(p);
                note(p, [r[0] + s[0], r[1] + s[1], r[2] + s[0], r[3] + s[1]], s);
            }
            frame_end();
        };
        frame(&|_| [0.0; 2]);
        assert_eq!(press([100.0, 40.0], FOUR), Press::None, "locked: the world's");
        set_unlocked(true);
        assert_eq!(press([5.0, 300.0], FOUR), Press::None, "the control: off every piece");
        assert_eq!(press([100.0, 70.0], FOUR), Press::Piece(Piece::Pet), "the pet's bar over the frame: the smaller");
        assert!(release());
        assert_eq!(press([300.0, 400.0], FOUR), Press::Piece(Piece::Chat));
        drag_to([100.0, 300.0], FOUR);
        assert_eq!(shift(Piece::Chat, FOUR), [-200.0, -100.0]);
        // past the screen's left: kept on it
        drag_to([-500.0, 300.0], FOUR);
        assert_eq!(shift(Piece::Chat, FOUR), [-200.0, -100.0]);
        drag_to([0.0, 600.0], FOUR);
        assert_eq!(shift(Piece::Chat, FOUR), [-200.0, 0.0], "its bottom at the screen's");
        assert!(release());
        assert!(!dragging() && !release());
        assert!(crate::settings::hud_layout().starts_with("chat "), "kept: {:?}", crate::settings::hud_layout());
        // read again (the next start): the same place
        testing_reset();
        assert_eq!(shift(Piece::Chat, FOUR), [-200.0, 0.0], "read back");
        frame(&|p| shift(p, FOUR));
        assert_eq!(drawn(Piece::Chat), Some([0.0, 331.0, 440.0, 448.0]), "drawn there");
        // the bar's Reset
        set_unlocked(true);
        set_buttons(vec![([270.0, 2.0, 320.0, 16.0], Button::Lock), ([330.0, 2.0, 380.0, 16.0], Button::Reset)]);
        assert_eq!(press([350.0, 8.0], FOUR), Press::Button(Button::Reset));
        assert_eq!(layout(), Layout::default());
        assert_eq!(crate::settings::hud_layout(), "", "kept so");
        assert_eq!(press([300.0, 8.0], FOUR), Press::Button(Button::Lock));
        assert!(!unlocked());
    }

    /// Petition 5229: the Stacked Spell Bars are a piece of their own. Drawn
    /// just over the chat box, a press on them picks them up (the smaller),
    /// and dragged they move alone: the chat box stays; the chat box dragged
    /// leaves them. The control: a press on the chat box below them is the
    /// chat box's.
    #[test]
    fn the_stacked_spell_bars_move_apart_from_the_chat_box() {
        testing_reset();
        crate::settings::testing::reset(false);
        let frame = || {
            frame_begin();
            for (p, r) in [(Piece::Chat, [200.0, 331.0, 640.0, 448.0]), (Piece::SpellBars, [400.0, 260.0, 640.0, 330.0])] {
                let s = shift(p, FOUR);
                note(p, [r[0] + s[0], r[1] + s[1], r[2] + s[0], r[3] + s[1]], s);
            }
            frame_end();
        };
        frame();
        set_unlocked(true);
        assert_eq!(press([300.0, 400.0], FOUR), Press::Piece(Piece::Chat), "the control: the chat box");
        assert!(release());
        assert_eq!(press([500.0, 300.0], FOUR), Press::Piece(Piece::SpellBars));
        drag_to([300.0, 200.0], FOUR);
        assert!(release());
        assert_eq!(shift(Piece::SpellBars, FOUR), [-200.0, -100.0]);
        assert_eq!(shift(Piece::Chat, FOUR), [0.0, 0.0], "the chat box stays");
        frame();
        assert_eq!(press([300.0, 400.0], FOUR), Press::Piece(Piece::Chat));
        drag_to([250.0, 380.0], FOUR);
        assert!(release());
        assert_eq!(shift(Piece::Chat, FOUR), [-50.0, -20.0]);
        assert_eq!(shift(Piece::SpellBars, FOUR), [-200.0, -100.0], "the bars stay");
        assert!(crate::settings::hud_layout().contains("spellbars "), "kept: {:?}", crate::settings::hud_layout());
        set_unlocked(false);
        reset();
    }

    /// The Utility Bars (2026-11-18, "free move these in freemove mode like
    /// the others"): a piece of their own, picked up and moved apart from the
    /// spell bars, to the screen's left for one, and kept; their side is
    /// Utility Bar Layout's (the upper left's, or the chat box's below);
    /// `reset_piece` puts them back alone, the spell bars where they were put
    /// (the control).
    #[test]
    fn the_utility_bars_move_on_their_own() {
        use crate::hudmenu::UtilityLayout;
        testing_reset();
        crate::settings::testing::reset(false);
        assert_eq!(Piece::UtilityBars.own(), (Edge::Start, Edge::Start), "upper left");
        crate::settings::set_client(crate::settings::ClientOptions { utility_layout: UtilityLayout::Below, ..crate::settings::client() });
        assert_eq!(Piece::UtilityBars.own(), (Edge::End, Edge::End), "below, on the chat box");
        let frame = || {
            frame_begin();
            for (p, r) in [(Piece::SpellBars, [216.0, 230.0, 390.0, 290.0]), (Piece::UtilityBars, [216.0, 292.0, 390.0, 330.0])] {
                let s = shift(p, FOUR);
                note(p, [r[0] + s[0], r[1] + s[1], r[2] + s[0], r[3] + s[1]], s);
            }
            frame_end();
        };
        frame();
        set_unlocked(true);
        assert_eq!(press([300.0, 250.0], FOUR), Press::Piece(Piece::SpellBars), "the control: the spell bars");
        drag_to([300.0, 200.0], FOUR);
        assert!(release());
        frame();
        assert_eq!(press([300.0, 310.0], FOUR), Press::Piece(Piece::UtilityBars));
        drag_to([100.0, 110.0], FOUR);
        assert!(release());
        assert_eq!(shift(Piece::UtilityBars, FOUR), [-200.0, -200.0], "to the screen's left");
        assert_eq!(shift(Piece::SpellBars, FOUR), [0.0, -50.0], "the spell bars stay");
        assert!(crate::settings::hud_layout().contains("utilitybars "), "kept: {:?}", crate::settings::hud_layout());
        reset_piece(Piece::UtilityBars);
        assert_eq!(shift(Piece::UtilityBars, FOUR), [0.0, 0.0], "back where their layout puts them");
        assert_eq!(shift(Piece::SpellBars, FOUR), [0.0, -50.0], "the spell bars where they were put");
        set_unlocked(false);
        reset();
        crate::settings::testing::reset(false);
    }

    /// The quick bar moved, its selected ability's name scrolled in its box
    /// (`HudMenu::draw`: 158 wide, centred at 511): the bar stays where it was put, the
    /// name however long and wherever the scroll has it. The name's quads are
    /// drawn whole and cut to the box; counted whole, a long name ran the bar
    /// off the screen's right and `clamp` carried it left and back with the
    /// scroll (the control: the same quads uncut). A quad cut to nothing is
    /// not counted.
    #[test]
    fn a_long_name_scrolled_in_its_box_leaves_the_quick_bar_where_it_is() {
        use render::ui::Quad;
        let quad = |x0: f32, x1: f32, y0: f32, y1: f32, clip: Option<[i32; 4]>| Quad { tex: 0, blend: 3, pos: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], uv: [[0.0; 2]; 4], color: [1.0; 4], clip };
        let bar = [430.0, 25.0, 640.0, 120.0];
        let to = [0.0, 60.0];
        let frame = |offset: f32, tw: f32, cut: bool| -> [f32; 2] {
            testing_reset();
            with(|s| s.layout.set(Piece::QuickMenus, Some(Place::of(Piece::QuickMenus, to, bar, FOUR))));
            let mut sh = [0.0; 2];
            for _ in 0..3 {
                sh = shift(Piece::QuickMenus, FOUR);
                let mv = |r: [f32; 4]| [r[0] + sh[0], r[1] + sh[1], r[2] + sh[0], r[3] + sh[1]];
                let b = mv(bar);
                let clip = [432 + sh[0] as i32, 30 + sh[1] as i32, 591 + sh[0] as i32, 45 + sh[1] as i32];
                let name = mv([442.0 + offset, 32.0, 442.0 + offset + tw, 44.0]);
                let quads = [quad(b[0], b[2], b[1], b[3], None), quad(name[0], name[2], name[1], name[3], cut.then_some(clip))];
                frame_begin();
                if let Some(r) = covered(&quads) {
                    note(Piece::QuickMenus, r, sh);
                }
                frame_end();
            }
            sh
        };
        let short = frame(0.0, 80.0, true);
        assert_eq!(short, to, "the control: a short name, where it was put");
        for offset in [0.0, -40.0, -142.0] {
            assert_eq!(frame(offset, 300.0, true), to, "a long name scrolled {offset}: the bar stays");
        }
        assert_ne!(frame(0.0, 300.0, false), frame(-142.0, 300.0, false), "the control: counted uncut, the bar moves with the scroll");
        let gone = quad(700.0, 900.0, 32.0, 44.0, Some([432, 30, 591, 45]));
        assert_eq!(covered(&[gone]), None, "cut to nothing");
        assert_eq!(covered(&[quad(400.0, 900.0, 32.0, 44.0, Some([432, 30, 591, 45]))]), Some([432.0, 32.0, 591.0, 44.0]));
    }

    /// `/hud`'s words.
    #[test]
    fn the_hud_command() {
        testing_reset();
        crate::settings::testing::reset(false);
        command("");
        assert!(unlocked(), "turned on");
        command("");
        assert!(!unlocked(), "and off");
        command("move");
        assert!(unlocked());
        command("LOCK");
        assert!(!unlocked());
        let mut l = Layout::default();
        l.set(Piece::Pet, Some(Place { h: Edge::Start, dx: 1.0, v: Edge::Start, dy: 1.0 }));
        with(|s| s.layout = l);
        command("reset");
        assert_eq!(layout(), Layout::default());
        assert!(command("what").starts_with("Type /hud"));
    }

    /// Named layouts (petition 2947): saved with the HUD Scale, listed,
    /// loaded back over another layout (any case), saved again over the
    /// same name, deleted; a bad or missing name refused. The control: a
    /// load of a name never saved changes nothing.
    #[test]
    fn hud_profiles_save_load_delete() {
        testing_reset();
        crate::settings::testing::reset(false);
        let mut wide = Layout::default();
        wide.set(Piece::Pet, Some(Place { h: Edge::Start, dx: 40.0, v: Edge::Start, dy: 7.0 }));
        wide.percent[Piece::SpellBars.index()] = 80;
        with(|s| s.layout = wide);
        crate::settings::set_hud_scale_percent(70);
        assert!(command("save Ultra Wide").contains("saved"));
        with(|s| s.layout = Layout::default());
        crate::settings::set_hud_scale_percent(100);
        assert!(command("save dualbox").contains("saved"));
        assert_eq!(profile_names(), ["Ultra Wide", "dualbox"]);
        assert!(command("list").contains("Ultra Wide, dualbox"));
        assert!(command("load nothing").starts_with("No HUD layout"));
        assert_eq!(layout(), Layout::default(), "the control: nothing loaded");
        assert!(command("load ultra wide").contains("loaded"));
        assert_eq!(layout(), wide);
        assert_eq!(crate::settings::hud_scale_percent(), 70);
        assert_eq!(Layout::from_text(&crate::settings::hud_layout()), wide, "kept as the window's layout");
        assert!(command("load DUALBOX").contains("loaded"));
        assert_eq!((layout(), crate::settings::hud_scale_percent()), (Layout::default(), 100));
        assert!(command("save dualbox").contains("saved"));
        assert_eq!(profile_names().len(), 2, "saved over its own name");
        assert!(command("delete ultra wide").contains("deleted"));
        assert_eq!(profile_names(), ["dualbox"]);
        assert!(command("save").starts_with("Name the layout"));
        assert!(command("save a|b").starts_with("Name the layout"));
        assert!(command("load").starts_with("Which layout"));
    }

    /// Save HUD Layout (petition 3266): a new layout by default, named the
    /// first free "Layout N"; saved, both rows name it and Load puts it back;
    /// stepped to a kept name, ✕ saves over it; the control: with 20 kept a
    /// new one is refused and nothing changes.
    #[test]
    fn the_options_save_a_layout() {
        testing_reset();
        crate::settings::testing::reset(false);
        SAVE_PICK.with(|p| p.set(0));
        PICKED.with(|p| p.set(0));
        assert_eq!(save_target(), None, "a new layout");
        assert_eq!(new_profile_name(), "Layout 1");
        let mut moved = Layout::default();
        moved.set(Piece::Chat, Some(Place { h: Edge::Start, dx: 12.0, v: Edge::End, dy: 30.0 }));
        with(|s| s.layout = moved);
        assert_eq!(save_picked(), (true, "Saved as Layout 1".to_string()));
        assert_eq!((save_target().as_deref(), picked().as_deref()), (Some("Layout 1"), Some("Layout 1")), "both rows name it");
        with(|s| s.layout = Layout::default());
        assert!(load_profile(&picked().unwrap()).contains("loaded"));
        assert_eq!(layout(), moved, "Load puts it back");
        // a second, new
        step_save_pick(1);
        assert_eq!(save_target(), None, "round to a new one");
        assert_eq!(save_picked().1, "Saved as Layout 2");
        assert_eq!(profile_names(), ["Layout 1", "Layout 2"]);
        // over Layout 1: the row names Layout 2, just saved; one back
        step_save_pick(-1);
        assert_eq!(save_target().as_deref(), Some("Layout 1"));
        with(|s| s.layout = Layout::default());
        assert!(save_picked().0);
        assert_eq!(profile_names().len(), 2, "saved over, not added");
        assert!(load_profile("Layout 1").contains("loaded"));
        assert_eq!(layout(), Layout::default());
        // the control: the most kept, a new one refused
        for n in 3..=PROFILES_MOST {
            assert!(save_profile(&format!("Layout {n}")).contains("saved"));
        }
        SAVE_PICK.with(|p| p.set(0));
        let (ok, said) = save_picked();
        assert!(!ok && said.contains("already"), "{said}");
        assert_eq!(profile_names().len(), PROFILES_MOST);
    }
}
