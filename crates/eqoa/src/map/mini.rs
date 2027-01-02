//! The minimap (F3 pass 18, the user: "a minimap next to spellbar top right,
//! but under the name plate, should fit nicely"; the client's own, as the
//! map is). In play it sits under the HUD's quick menu's name plate and left
//! of its column of icons (`FRAME`), out at a wide window's right and up a
//! tall one's top as the quick menus go. It shows the map's own pictures
//! round the player: the overview, and the tiles of the cells it shows, kept
//! on the GPU beside the map's (`Map::take_pictures`).
//!
//! North is up, as the map has it. The compass beside the portrait already
//! turns with the camera, and a map that stays put keeps the waypoint, the
//! camps and the roads where the big map shows them. On it:
//! - the player's dart in the middle;
//! - the group in its compass colours;
//! - the creatures and players in view, in their names' colours;
//! - the target, ringed;
//! - the waypoint, on the rim while it is farther than the minimap shows, and
//!   the group's (`group_waypoint`, orange) the same way;
//! - the map's XP camps and coaches (`markers`, with Map Markers on), as the
//!   map marks them, smaller: not its coach routes (a line between two towns
//!   thousands of units apart crosses 600 units of picture saying nothing of
//!   where it goes) nor its town names (a name is as wide as the minimap);
//! - marks of other kinds it is given (`Mark`, `MiniView::marks`: the
//!   quests'), a quest's over the rest: a quest to take ("!") where it lies,
//!   a step of the player's own ("?") there or on the rim while farther.
//!
//! Every mark is a `Mark` (a kind, a world, a place, its card's lines): the
//! one under the pointer shows its card beside the minimap or where placed in /hud.
//!
//! Its border is the quick menu's scroll (`draw_scroll`, Extended's Minimap
//! Scroll Frame, on by default; the owner, 2026-11-13: "make the minimap have
//! the borders like the spell bar the scroll, with the rollers on top and
//! bottom"): the bar's parchment round the pictures and its roller across the
//! top and, turned over, across the bottom, as `hudmenu`'s `DrawList` draws
//! the spell bar's column. Off, a window's frame, as it was.
//!
//! A click or a tap on it opens the map (`hud::Pick::Minimap`); the wheel over
//! it zooms it (`Map::mini_wheel`, between `SCALE_LIMITS`). It is shown where
//! the quick menus are (in play, no window up, no player search), only with
//! Extended's Minimap on (`settings::ClientOptions::minimap`, on by default),
//! and never with the map up, under Hide UI or behind the loading screen. Its
//! pass goes between the names and the HUD's quads
//! (`render::Renderer::draw_text_around`), so the HUD's pieces over it (the
//! breath gauge, under water) and every window stay on top.

use super::{Context, Map, NOT_DRAWN, OUTLINE, OUTSIDE, WAYPOINT, hidden, view};
use render::map::MapQuad;
use render::ui::{Anchor, Quad, Ui, Vertical, frame_from_window, window_from_frame};
use render::wgpu;

/// The minimap's frame in the HUD's 640x448 frame (`Anchor::Right`,
/// `Vertical::Top`, as the quick menus): under the quick menu's name plate
/// (its title bar, x 430..592 from y 25, its art 19 high: to 44,
/// `hudmenu::HudMenu`) and left of its column of icons (from x 589). It is
/// clear of the breath gauge's word and bar under water (x 430..~500 and y
/// 50..80) but for its top left corner, which the gauge, drawn after it,
/// stays over.
pub const FRAME: [i32; 4] = [474, 50, 586, 162];

/// The quick menu's name plate in the HUD's frame (`hudmenu::HudMenu`'s
/// title bar, placed as `FRAME` is). Automatic cards leave space for the
/// stock title, independently of the player's Quick Bars layout.
pub const PLATE: [i32; 4] = [430, 25, 592, 44];

/// The frame art's border (`vi::ui::frame_sets`' first, a window's), the
/// pictures inside it.
pub const INSET: i32 = 6;

/// The quick menu's scroll (`hudmenu::HudMenu::draw_list`, the spell bar):
/// its parchment, a slot's frame (`SCROLL_CELL`, 36 by 31), and its roller
/// (`SCROLL_ROLLER`, 44 by 9: a brass knob 4 texels wide at each end, the
/// rod between them shaded across only), drawn as is above the column and
/// turned over (flag 2, the atlas's own entry 31) below it.
pub const SCROLL_CELL: i32 = 29;
pub const SCROLL_ROLLER: i32 = 30;
/// The roller's knobs, texels at each end: kept at their size while the rod
/// between them stretches to the frame's width.
const ROLLER_KNOB: i32 = 4;
/// The parchment's border, texels from each edge of the slot's frame:
/// drawn at `INSET`, the pictures' own inset, so nothing of it is over them.
const CELL_EDGE: i32 = 6;
/// How far the rollers reach past the parchment's sides (the spell bar's are
/// 4 past its 36: here 3, so the right knob ends at the quick menus' column
/// of icons, x 589, and not on it).
pub const ROLLER_OVER: i32 = 3;
/// How far the rollers lie over the parchment's top and bottom edges (the
/// spell bar's bottom one 4), and so past them (the roller is 9 high): the
/// top one clear of the name plate (to y 44), the bottom one of the quest
/// tracker (from y 168).
pub const ROLLER_ON: i32 = 4;
/// The roller's height, SUPPORT's atlas's (entry 30's 9), for where the
/// minimap reaches before the atlas is read (`drawn`).
pub const ROLLER_HEIGHT: i32 = 9;

/// What the minimap draws in the HUD's frame: `FRAME`, and with the scroll
/// (`settings::minimap_scroll`) its rollers past its sides, top and bottom.
/// The HUD notes it as the minimap's place (`hud`, `hudlayout`).
pub fn drawn(scroll: bool) -> [i32; 4] {
    if !scroll {
        return FRAME;
    }
    let h = ROLLER_HEIGHT;
    [FRAME[0] - ROLLER_OVER, FRAME[1] + ROLLER_ON - h, FRAME[2] + ROLLER_OVER, FRAME[3] - ROLLER_ON + h]
}

/// The minimap's border as the quick menu's scroll, round the HUD frame
/// rectangle `f` (`FRAME`): the slot's frame's edges as the parchment, `INSET`
/// wide (its middle, where the pictures are, not drawn: this layer goes over
/// them), and the roller across the top and, turned over, across the bottom,
/// its knobs at their size and its rod stretched between them.
pub fn draw_scroll(vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster, f: [i32; 4]) {
    let (cell, roller) = (vui.entry(SCROLL_CELL), vui.entry(SCROLL_ROLLER));
    // the parchment: the slot frame's nine pieces less its middle, each
    // texel edge `CELL_EDGE` drawn `INSET` wide
    let (id, [u, v], [cw, ch]) = (vui.entry_id(&cell), cell.uv0, cell.uv1);
    let e = CELL_EDGE.min(cw / 2).min(ch / 2);
    let (w, h) = (f[2] - f[0], f[3] - f[1]);
    let cols = [(0, e, f[0], INSET), (e, cw - 2 * e, f[0] + INSET, w - 2 * INSET), (cw - e, e, f[2] - INSET, INSET)];
    let rows = [(0, e, f[1], INSET), (e, ch - 2 * e, f[1] + INSET, h - 2 * INSET), (ch - e, e, f[3] - INSET, INSET)];
    for (j, &(ty, th, y, dh)) in rows.iter().enumerate() {
        for (i, &(tx, tw, x, dw)) in cols.iter().enumerate() {
            if i == 1 && j == 1 {
                continue;
            }
            r.stretch_blit(id, 0, [x, y], [dw, dh], [u + tx, v + ty], [tw, th], 3, 1.0);
        }
    }
    // the rollers: knob, rod, knob; the top one as it is, the bottom one
    // turned over (its shadow towards the parchment, as the spell bar's)
    let (id, [u, v], [rw, rh]) = (vui.entry_id(&roller), roller.uv0, roller.uv1);
    let k = ROLLER_KNOB.min(rw / 2);
    let (x0, x1) = (f[0] - ROLLER_OVER, f[2] + ROLLER_OVER);
    for (y, flags) in [(f[1] + ROLLER_ON - rh, 0), (f[3] - ROLLER_ON, 2)] {
        r.stretch_blit(id, flags, [x0, y], [k, rh], [u, v], [k, rh], 3, 1.0);
        r.stretch_blit(id, flags, [x0 + k, y], [x1 - x0 - 2 * k, rh], [u + k, v], [rw - 2 * k, rh], 3, 1.0);
        r.stretch_blit(id, flags, [x1 - k, y], [k, rh], [u + rw - k, v], [k, rh], 3, 1.0);
    }
}

/// The corner piece's border, thinner than the minimap's own.
pub const CORNER_EDGE: i32 = 3;

/// A corner piece on the minimap's frame at its bottom left, `w` by `h`
/// inside, in the HUD frame: flush with the outer edge of all the minimap
/// draws (`drawn`), so most of it is on the border and little on the map.
pub fn corner(w: i32, h: i32, scroll: bool) -> [i32; 4] {
    let [x, _, _, y] = drawn(scroll);
    [x, y - h - 2 * CORNER_EDGE, x + w + 2 * CORNER_EDGE, y]
}

/// Inside a corner piece's border.
pub fn corner_inner(p: [i32; 4]) -> [i32; 4] {
    let e = CORNER_EDGE;
    [p[0] + e, p[1] + e, p[2] - e, p[3] - e]
}

/// A corner piece's border, in the parchment (or, `scroll` off, the window
/// frame's edges) the minimap wears.
pub fn draw_corner(vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster, p: [i32; 4], scroll: bool) {
    let i = corner_inner(p);
    let d = CORNER_EDGE;
    let xs = [(p[0], d), (i[0], i[2] - i[0]), (i[2], d)];
    let ys = [(p[1], d), (i[1], i[3] - i[1]), (i[3], d)];
    let mut put = |entry: i32, flags: u32, (col, row): (usize, usize), from: [i32; 2], of: [i32; 2]| {
        let e = vui.entry(entry);
        r.stretch_blit(vui.entry_id(&e), flags, [xs[col].0, ys[row].0], [xs[col].1, ys[row].1], [e.uv0[0] + from[0], e.uv0[1] + from[1]], of, 3, 1.0);
    };
    if scroll {
        let [cw, ch] = vui.entry(SCROLL_CELL).uv1;
        let e = CELL_EDGE.min(cw / 2).min(ch / 2);
        let (us, vs) = ([(0, e), (e, cw - 2 * e), (cw - e, e)], [(0, e), (e, ch - 2 * e), (ch - e, e)]);
        for at in (0..9).filter(|&k| k != 4).map(|k| (k % 3, k / 3)) {
            put(SCROLL_CELL, 0, at, [us[at.0].0, vs[at.1].0], [us[at.0].1, vs[at.1].1]);
        }
    } else {
        let f = &vi::ui::frame_sets()[0];
        for (part, at) in [(f.tl, (0, 0)), (f.top, (1, 0)), (f.tr, (2, 0)), (f.left, (0, 1)), (f.right, (2, 1)), (f.bl, (0, 2)), (f.bottom, (1, 2)), (f.br, (2, 2))] {
            put(part.0, part.1, at, [0, 0], vui.entry(part.0).uv1);
        }
    }
}

/// World units a frame pixel at first: the pictures' 100 frame pixels across
/// show 600 units, a couple of camps' worth round the player. The wheel's
/// limits (`Map::mini_wheel`): 200 to 2,500 units across.
pub const SCALE: f32 = 6.0;
pub const SCALE_LIMITS: (f32, f32) = (2.0, 25.0);
/// A wheel's notch.
const ZOOM_STEP: f32 = 1.25;

/// The minimap's own state, kept by the map.
#[derive(Clone, Debug)]
pub struct Mini {
    /// world units a frame pixel (`SCALE`, the wheel's)
    pub scale: f32,
    /// drawn this frame (`Map::mini_frame` made its quads)
    pub up: bool,
    /// where its frame is in the window, pixels (`Map::mini_contains`)
    pub frame_px: [f32; 4],
    /// the tiles it shows, by zone: kept on the GPU (`Map::take_pictures`)
    pub wanted: Vec<usize>,
    /// the mouse's pointer, window pixels, while it is over the window
    /// (`Map::mini_hover`): a mark under it shows its card
    pub cursor: Option<[f32; 2]>,
    /// the map's own markers as marks, a world's (`map_marks`): made once
    /// a world, their cards with them
    pub map_marks: Option<(i32, Vec<Mark>)>,
    /// what it showed last frame each way from the player, world units (the
    /// inside picture's size, `Map::indoor_draw`)
    pub half: f32,
}

impl Default for Mini {
    fn default() -> Self {
        Mini { scale: SCALE, up: false, frame_px: [0.0; 4], wanted: Vec::new(), cursor: None, map_marks: None, half: 0.0 }
    }
}

/// N (`binds`' "minimap"): the minimap shown or hidden, kept (Extended's
/// Minimap).
pub fn toggle() {
    let on = !crate::settings::client().minimap;
    if let Err(e) = crate::settings::set_minimap(on) {
        crate::say(&format!("minimap {}, not kept: {e}", if on { "shown" } else { "hidden" }));
    }
    crate::say(&format!("minimap {}", if on { "shown" } else { "hidden" }));
}

/// The map's own marks to draw in world `world` out of the minimap's
/// (`Mini::map_marks`): that world's, none with Map Markers off (`on`, the
/// map's toggle, X there and Extended's World page).
fn own_marks(made: &Option<(i32, Vec<Mark>)>, world: i32, on: bool) -> &[Mark] {
    match made {
        Some((w, marks)) if *w == world && on => marks,
        _ => &[],
    }
}

/// The map's markers of world `world` (`markers::of_world`: its coaches and
/// XP camps) as the minimap's marks, each with its card for a tooltip.
pub fn map_marks(world: i32) -> Vec<Mark> {
    super::markers::of_world(world)
        .map(|m| {
            let kind = match m {
                super::markers::Marker::Camp(i) => MarkKind::Camp(i),
                super::markers::Marker::Coach(_) => MarkKind::Coach,
                super::markers::Marker::Port(i) => MarkKind::Port(i),
            };
            Mark { kind, world: m.world(), at: m.at(), tip: m.card(), later: false, repeat: false }
        })
        .collect()
}

/// Whether the map's switches (`panel`) show a mark: the camps, the coaches
/// and ports and the quests to take; whatever else it is, always.
fn switched(kind: MarkKind, show: super::markers::Show) -> bool {
    match kind {
        MarkKind::Camp(i) => show.has(super::markers::Marker::Camp(i)),
        MarkKind::Coach | MarkKind::Port(_) => show.travel,
        MarkKind::QuestOffer => super::panel::Kind::New.on(),
        _ => true,
    }
}

/// What a mark on the minimap is, which is how it is drawn: the hook other
/// parts of the client fill (`MiniView::marks`) without touching the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    /// a camp (its index): its levels on cream, as the map marks it
    Camp(usize),
    /// a coach: the little horse the map marks it with
    Coach,
    /// where wizards' and druids' ports land (`ports`, its index): the
    /// map's badge
    Port(usize),
    /// a quest to take there: "!" in gold, over the other marks, where it
    /// lies on the pictures alone (a level 60 may take dozens of quests
    /// across the world: on the rim they would ring it)
    QuestOffer,
    /// a quest's step to do there: "?" in gold, over a "!", and kept on the
    /// rim while it is farther than the minimap shows
    QuestStep,
    /// where a quest's creatures are to be hunted: two crossed swords,
    /// otherwise as a step to do
    QuestHunt,
    /// a step that cannot be done yet (a hand-in not all held): a grey "?",
    /// otherwise as a step to do
    QuestWait,
    /// a seller of what a step asks: a coin bag, otherwise as a step to do
    QuestSeller,
}

impl MarkKind {
    /// Whether it is a quest's: drawn over the other marks.
    pub fn quest(self) -> bool {
        matches!(self, MarkKind::QuestOffer | MarkKind::QuestStep | MarkKind::QuestHunt | MarkKind::QuestWait | MarkKind::QuestSeller)
    }

    /// Whether it is kept on the rim while it lies farther than the minimap
    /// shows, pointing the way: a step of the player's own quests.
    pub fn on_rim(self) -> bool {
        matches!(self, MarkKind::QuestStep | MarkKind::QuestHunt | MarkKind::QuestWait | MarkKind::QuestSeller)
    }
}

/// A mark on the minimap: its kind, its world (`gWorldInfo`'s index: only
/// the world played in shows its marks), its place (x, z) and its tooltip's
/// lines in their colours, shown while the mouse's pointer is over it (a
/// line wider than the tooltip goes on over the next, `wrap`).
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub kind: MarkKind,
    pub world: i32,
    pub at: [f32; 2],
    pub tip: Vec<(String, [f32; 4])>,
    /// a quest's mark whose quests are all for later (a filter's): faded
    /// (`quests::LATER`)
    pub later: bool,
    /// quests to take that may all be done again: a blue "!" (`quests::REPEAT`)
    pub repeat: bool,
}

impl Mark {
    /// A mark whose tooltip is `text`, its lines apart by '\n': the first
    /// in a title's colour (`TIP_TITLE`), the rest in `TIP_TEXT`.
    pub fn text(kind: MarkKind, world: i32, at: [f32; 2], text: &str) -> Mark {
        let tip = text.lines().enumerate().map(|(i, l)| (l.to_string(), if i == 0 { TIP_TITLE } else { TIP_TEXT })).collect();
        Mark { kind, world, at, tip, later: false, repeat: false }
    }
}

/// A tooltip's title and its other lines, as the map's cards have them.
pub const TIP_TITLE: [f32; 4] = [1.0, 0.86, 0.45, 1.0];
pub const TIP_TEXT: [f32; 4] = [0.95, 0.93, 0.86, 1.0];

/// What the minimap is given each frame besides what the map keeps.
#[derive(Clone, Debug, Default)]
pub struct MiniView {
    /// the creatures and players in view: (x, z) and their names' colour
    pub dots: Vec<([f32; 2], [f32; 4], Option<crate::minimapcolor::Role>)>,
    /// the target's place (x, z), when it is in view
    pub target: Option<[f32; 2]>,
    /// marks of every kind (`Mark`): the XP camps and coach stops, the
    /// quests' (`Play::mini_view` gathers them)
    pub marks: Vec<Mark>,
    /// the friendly NPCs' dots' names and roles (an empty line for none),
    /// (x, z) first: the tooltip under the mouse's pointer where no mark is
    /// (Heirloom petition 3093: "mouse-over a friendly NPC square ... shows
    /// its name")
    pub names: Vec<([f32; 2], String, String)>,
    /// Move HUD is on. Keep the sample steady even when dragging across a mark.
    pub sizing_tip: bool,
}

thread_local! {
    /// Where the minimap's tooltip was drawn last (frame pixels), for the
    /// HUD's frame to note it (`tip_drawn`).
    static TIP_DRAWN: std::cell::Cell<Option<[f32; 4]>> = const { std::cell::Cell::new(None) };
}

/// Where the minimap's tooltip (or Move HUD's sample of it) was drawn in its
/// last frame, frame pixels: none while it is not shown. The HUD notes it as
/// `hudlayout::Piece::MapTooltip`, so Move HUD outlines it with its grips.
pub fn tip_drawn() -> Option<[f32; 4]> {
    TIP_DRAWN.with(|t| t.get())
}

/// The tooltip's size (`hudlayout::Piece::MapTooltip`'s, 50 to 200%): the
/// whole card, its text and its box, scaled about its corner by the minimap.
fn tip_scale() -> f32 {
    f32::from(crate::hudlayout::piece_scale_percent(crate::hudlayout::Piece::MapTooltip)) / 100.0
}

/// Move HUD's sample of the tooltip, sized as a card is. Move HUD names the
/// piece over it ("Map Tooltip"), so the card has no title of its own.
const TIP_SAMPLE: &str = "Map details appear here.\nDrag to move or drag a corner to resize.";

/// A saved card uses its top left regardless of the mark or the size of its
/// text. Clamp against this card's actual bounds, even on the first hover.
fn tip_rect(b: crate::hudlayout::Beyond, frame: [f32; 2], mark_y: f32, [w, h]: [f32; 2]) -> [f32; 4] {
    use crate::hudlayout::{self, Piece};
    let [left, top, right, _] = b.screen();
    let shift = match hudlayout::layout().get(Piece::MapTooltip) {
        Some(place) => place.shift(Piece::MapTooltip, b),
        None => {
            let x = tip_x(frame, w, [left, right]);
            let clearance = PLATE[3] as f32 * f32::from(crate::settings::hud_scale_percent()) / 100.0;
            [x - left, (mark_y - h / 2.0 - top).max(clearance)]
        }
    };
    let [dx, dy] = hudlayout::clamp(shift, [left, top, left + w, top + h], b);
    [left + dx, top + dy, left + dx + w, top + dy + h]
}

/// A quest's mark's gold.
const QUEST: [f32; 4] = [1.0, 0.82, 0.12, 1.0];
/// A card's backing under the game's panel, as the map's (`markers`).
const CARD_BACK: [f32; 4] = [0.05, 0.06, 0.08, 0.9];
/// A coach's horse from its middle to an edge, a camp's badge's letters'
/// size (of the map font's), and how far from its place a mark is found or
/// still drawn, in the frame's lines.
const HORSE: f32 = 4.5;
const BADGE_TEXT: f32 = 0.6;
const MARK_REACH: f32 = 6.0;

/// The pictures' rectangle in the HUD's frame: `FRAME` less the border.
pub fn inner() -> [i32; 4] {
    [FRAME[0] + INSET, FRAME[1] + INSET, FRAME[2] - INSET, FRAME[3] - INSET]
}

/// HUD frame rectangle `r` (x0, y0, x1, y1) placed as the HUD's right side
/// places it (`Anchor::Right`, `Vertical::Top`), in a `size` window's
/// pixels.
pub fn window_rect(size: (u32, u32), r: [i32; 4]) -> [f32; 4] {
    window_rect_moved(size, r, [0.0; 2])
}

/// `window_rect` moved `shift` frame pixels: the minimap where the player put
/// it (`hudlayout`).
pub fn window_rect_moved(size: (u32, u32), r: [i32; 4], shift: [f32; 2]) -> [f32; 4] {
    let (side, top) = (render::ui::side(size), render::ui::top(size));
    let a = window_from_frame(size, [Anchor::Right.place(r[0] as f32, side) + shift[0], Vertical::Top.place(r[1] as f32, top) + shift[1]]);
    let b = window_from_frame(size, [Anchor::Right.place(r[2] as f32, side) + shift[0], Vertical::Top.place(r[3] as f32, top) + shift[1]]);
    [a[0], a[1], b[0], b[1]]
}

/// The part of world rectangle `r` (x0, z0, x1, z1) inside `shown`: where it
/// goes in the window (`to_px`) and the share of `r` it is, as a texture's
/// coordinates over `r` (u east, v south, as the map lays its pictures).
fn clip(r: [f32; 4], shown: [f32; 4], to_px: impl Fn([f32; 2]) -> [f32; 2]) -> Option<([f32; 4], [f32; 4])> {
    let (x0, z0, x1, z1) = (r[0].max(shown[0]), r[1].max(shown[1]), r[2].min(shown[2]), r[3].min(shown[3]));
    if x0 >= x1 || z0 >= z1 {
        return None;
    }
    let (a, b) = (to_px([x0, z0]), to_px([x1, z1]));
    let (w, h) = ((r[2] - r[0]).max(1e-6), (r[3] - r[1]).max(1e-6));
    Some(([a[0], a[1], b[0], b[1]], [(x0 - r[0]) / w, (z0 - r[1]) / h, (x1 - r[0]) / w, (z1 - r[1]) / h]))
}

/// Window pixel `q`, outside rectangle `r`, brought in along the line from
/// `mid` to the rectangle's edge: where something farther than the minimap
/// shows is marked on its rim.
fn to_rim(mid: [f32; 2], q: [f32; 2], r: [f32; 4]) -> [f32; 2] {
    let d = [q[0] - mid[0], q[1] - mid[1]];
    let half = [(r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0];
    let k = (d[0].abs() / half[0].max(1e-6)).max(d[1].abs() / half[1].max(1e-6));
    if k <= 1.0 {
        return q;
    }
    [mid[0] + d[0] / k, mid[1] + d[1] / k]
}

/// The corners of rectangle `r` (x0, y0, x1, y1), clockwise from its top
/// left.
fn corners(r: [f32; 4]) -> [[f32; 2]; 4] {
    [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]
}

/// A square `r` either side of `q`.
fn square(q: [f32; 2], r: f32) -> [[f32; 2]; 4] {
    corners([q[0] - r, q[1] - r, q[0] + r, q[1] + r])
}

/// A diamond `r` either side of `q`: its points up, right, down and left.
fn diamond(q: [f32; 2], r: f32) -> [[f32; 2]; 4] {
    [[q[0], q[1] - r], [q[0] + r, q[1]], [q[0], q[1] + r], [q[0] - r, q[1]]]
}

/// A plain quad at frame points `pos`, cut to `cut`, pushed as it is (the
/// minimap's points are the window's, `frame_from_window`).
fn plain(ui: &mut Ui, white: usize, pos: [[f32; 2]; 4], color: [f32; 4], cut: Option<[i32; 4]>) {
    ui.quads.push(Quad { tex: white, blend: 3, pos, uv: [[0.5, 0.5]; 4], color, clip: cut });
}

/// A square dot at frame point `p`, `r` frame pixels from its middle to an
/// edge, outlined `o` more.
fn square_dot(ui: &mut Ui, white: usize, cut: Option<[i32; 4]>, p: [f32; 2], r: f32, o: f32, color: [f32; 4]) {
    plain(ui, white, square(p, r + o), OUTLINE, cut);
    plain(ui, white, square(p, r), color, cut);
}

/// The same role the tooltip names. Keep the outline, shape and initial
/// together under the minimap clip, including the outermost dots.
fn role_dot(ui: &mut Ui, white: usize, font: Option<usize>, p: [f32;2], role: crate::minimapcolor::Role, color: [f32;4]) {
    use crate::minimapcolor::Role::*;
    let mark = match role {
        Spells => "S", Smiths => "F", Merchants => "M", Bankers => "B",
        Trainers => "T", Coachmen => "C", QuestGivers => "!",
    };
    let [x,y] = p;
    let fill = [0.015,0.02,0.03,1.0];
    for (r,c) in [(7.0,color),(5.8,fill)] {
        let shape = match role {
            Bankers => [[x,y-1.35*r],[x+1.35*r,y],[x,y+1.35*r],[x-1.35*r,y]],
            QuestGivers => [[x,y-1.45*r],[x+1.25*r,y+r],[x-1.25*r,y+r],[x,y-1.45*r]],
            _ => square(p,r),
        };
        plain(ui,white,shape,c,None);
    }
    if let Some(f) = font {
        let label = vi::ui::wide(mark);
        let scale = 10.0 / ui.fonts[f].height.max(1) as f32;
        let w = ui.fonts[f].string_width(&label) as f32 * scale;
        ui.text_scaled(f,x-w*0.5,y-5.0,scale,[1.0;4],&label);
    }
}

/// A badge at frame point `p`, a camp's ("XP" in gold on red) or a port's:
/// `label` in `text` on `fill`, outlined, as the map's (`markers::draw_badges`,
/// `draw_ports`), its letters `BADGE_TEXT` of the font's.
fn badge(ui: &mut Ui, white: usize, font: Option<usize>, p: [f32; 2], label: &str, fill: [f32; 4], text: [f32; 4]) {
    let label = vi::ui::wide(label);
    let (h, tw) = font.map_or((14.0, 20.0), |fo| (ui.fonts[fo].height as f32, ui.fonts[fo].string_width(&label) as f32));
    let (h, tw) = (h * BADGE_TEXT, tw * BADGE_TEXT);
    let (hw, hh) = (tw / 2.0 + 2.0, h / 2.0);
    plain(ui, white, corners([p[0] - hw - 1.0, p[1] - hh - 1.0, p[0] + hw + 1.0, p[1] + hh + 1.0]), OUTLINE, None);
    plain(ui, white, corners([p[0] - hw, p[1] - hh, p[0] + hw, p[1] + hh]), fill, None);
    if let Some(fo) = font {
        ui.text_scaled(fo, p[0] - tw / 2.0, p[1] - h / 2.0, BADGE_TEXT, text, &label);
    }
}

/// A tooltip's most lines and its widest, frame pixels (a line wider goes
/// on over the next).
const TIP_LINES: usize = 14;
const TIP_WIDTH: i32 = 260;

/// `line` cut at its spaces into lines no wider than `most` (by `width`): a
/// word wider than that alone on its line.
fn wrap(line: &str, most: i32, width: impl Fn(&[u16]) -> i32) -> Vec<Vec<u16>> {
    if let Some(rows) = crate::language::wrap(line, most, |s| width(&vi::ui::wide(s))) {
        return rows.iter().map(|r| vi::ui::wide(r)).collect();
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in line.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && width(&vi::ui::wide(&next)) > most {
            lines.push(vi::ui::wide(&cur));
            cur = word.to_string();
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(vi::ui::wide(&cur));
    }
    lines
}

/// Where `marks` go on a minimap whose pictures fill window rectangle
/// `inside` (`to_px` places a world point, `mid` its middle): only world
/// `world`'s; a camp, a coach stop or a quest to take where it lies, while it
/// is on the pictures (`r` its half-width); a step's where it lies or on the
/// rim of `edge` while farther, pointing the way. The quests' come after the
/// others and a step's last, so drawn over them.
fn place_marks<'a>(marks: &[&'a Mark], world: i32, to_px: &dyn Fn([f32; 2]) -> [f32; 2], inside: [f32; 4], r: f32, mid: [f32; 2], edge: [f32; 4]) -> Vec<([f32; 2], &'a Mark)> {
    let here = || marks.iter().copied().filter(move |m| m.world == world);
    let lies = |kinds: &dyn Fn(MarkKind) -> bool| -> Vec<([f32; 2], &'a Mark)> {
        here()
            .filter(|m| kinds(m.kind))
            .map(|m| (to_px(m.at), m))
            .filter(|(q, _)| q[0] >= inside[0] - r && q[0] <= inside[2] + r && q[1] >= inside[1] - r && q[1] <= inside[3] + r)
            .collect()
    };
    let mut placed = lies(&|k| !k.quest());
    placed.extend(lies(&|k| k.quest() && !k.on_rim()));
    placed.extend(here().filter(|m| m.kind.on_rim()).map(|m| (to_rim(mid, to_px(m.at), edge), m)));
    placed
}

/// The friendly NPC whose square is nearest window pixel `c`, within `reach`
/// of it: its place on the minimap (window pixels by `to_px`), name and role.
fn npc_under<'a>(names: &'a [([f32; 2], String, String)], to_px: &impl Fn([f32; 2]) -> [f32; 2], c: [f32; 2], reach: f32) -> Option<([f32; 2], &'a String, &'a String)> {
    names
        .iter()
        .map(|(at, n, r)| (to_px(*at), n, r))
        .map(|(q, n, r)| ((q[0] - c[0]).hypot(q[1] - c[1]), q, n, r))
        .filter(|(d, ..)| *d <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, q, n, r)| (q, n, r))
}

/// The mark whose tooltip shows with the mouse's pointer at window pixel
/// `c`: the topmost (the last placed) within `reach` of it.
fn mark_under<'a>(placed: &[([f32; 2], &'a Mark)], c: [f32; 2], reach: f32) -> Option<([f32; 2], &'a Mark)> {
    placed.iter().rev().find(|(q, _)| (q[0] - c[0]).hypot(q[1] - c[1]) <= reach).copied()
}

impl Map {
    /// Whether window pixel `p` is on the minimap, drawn this frame (the
    /// wheel's there: `mini_wheel`).
    pub fn mini_contains(&self, p: [f32; 2]) -> bool {
        let r = self.mini.frame_px;
        self.mini.up && !self.open && p[0] >= r[0] && p[0] < r[2] && p[1] >= r[1] && p[1] < r[3]
    }

    /// The wheel's `lines` over the minimap (up positive: in).
    pub fn mini_wheel(&mut self, lines: f32) {
        // inside, its own zoom (`indoor`)
        if self.indoor.inside() {
            let (lo, hi) = super::indoor::SCALE_LIMITS;
            self.indoor.scale = Some((self.indoor.scale() * ZOOM_STEP.powf(-lines)).clamp(lo, hi));
            return;
        }
        self.mini.scale = (self.mini.scale * ZOOM_STEP.powf(-lines)).clamp(SCALE_LIMITS.0, SCALE_LIMITS.1);
    }

    /// The minimap's picture inside drawn again when stale (`indoor`): the
    /// zones `items` through the game's `renderer` into the map's layer,
    /// before the frame's own draw. Nothing outside, nor while the minimap is
    /// not drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn indoor_draw(&mut self, renderer: &render::Renderer, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, items: &[render::Draw], player: [f32; 3]) {
        let (true, false, Some(l)) = (self.mini.up, self.open, self.layers.as_mut()) else { return };
        self.indoor.draw(&mut l.map, renderer, device, queue, format, items, player, self.mini.half);
    }

    /// The mouse's pointer moved to window pixel `at` (none: it left the
    /// window): a mark under it on the minimap says its tooltip.
    pub fn mini_hover(&mut self, at: Option<[f32; 2]>) {
        self.mini.cursor = at;
    }

    /// Not drawn this frame (Minimap off, a window up, Hide UI, the map up):
    /// nothing composed, its tiles no longer kept for it.
    pub fn mini_off(&mut self) {
        self.mini.up = false;
        TIP_DRAWN.with(|t| t.set(None));
        self.mini.wanted.clear();
    }

    /// Not drawn this frame where circle `c` (its middle and how far out, in
    /// the window's pixels) comes into it: the headset's spell ring is there.
    /// It is back the next, its tiles kept.
    pub fn mini_covered(&mut self, c: ([f32; 2], f32)) {
        if self.mini.up && crate::vr::ring::meets(self.mini.frame_px, c) {
            self.mini.up = false;
        }
    }

    /// The minimap's frame, after `frame`: its pictures, the marks on them
    /// and its border composed into the map's layers (the map is not up), the
    /// tiles it shows asked of the cache and kept. Nothing while the world
    /// mapped is not the player's (a teleport's first frames).
    pub fn mini_frame(&mut self, cx: &Context, mv: &MiniView) {
        self.mini.up = false;
        TIP_DRAWN.with(|t| t.set(None));
        if self.mini.map_marks.as_ref().is_none_or(|(world, _)| *world != cx.world) {
            self.mini.map_marks = Some((cx.world, map_marks(cx.world)));
        }
        let Some((p, heading)) = cx.player.filter(|_| !self.open) else {
            self.mini.wanted.clear();
            return;
        };
        let frame = self.frame;
        let waypoint = self.waypoints.get(&cx.world).copied();
        let group_waypoint = self.group_waypoint(cx.world);
        let (Some(w), Some(l)) = (self.world.as_mut(), self.layers.as_mut()) else {
            self.mini.wanted.clear();
            return;
        };
        if w.index != cx.world {
            self.mini.wanted.clear();
            return;
        }
        let size = cx.size;
        // where the player put it (`hudlayout`), the HUD's last frame keeping it on the screen
        let moved = crate::hudlayout::shift(crate::hudlayout::Piece::Minimap, crate::hudlayout::Beyond::of(size));
        // This layer is composed in already moved coordinates. Scale the tiles,
        // symbols, frame and hover targets together about the moved HUD corner.
        let mut scale = crate::hudlayout::scale(crate::hudlayout::Piece::Minimap, crate::hudlayout::Beyond::of(size));
        scale.origin = [scale.origin[0] + moved[0], scale.origin[1] + moved[1]];
        let pixels = render::ui::HudScale { origin: window_from_frame(size, scale.origin), ..scale };
        // all it draws, the scroll's rollers too: where a pointer finds it
        // and what its cards keep left of
        let outer = window_rect_moved(size, drawn(crate::settings::minimap_scroll()), moved);
        let inside = window_rect_moved(size, inner(), moved);
        let across = (inner()[2] - inner()[0]) as f32;
        let k = (inside[2] - inside[0]) / across;
        if k <= 0.0 {
            return;
        }
        // world units a window pixel; the player at the middle, north up;
        // inside at its own zoom (`indoor`)
        let indoors = self.indoor.inside();
        // in an area the map does not show (`hidden`: Night 4's false
        // floors), no picture, no marks, the frame and its words alone
        let hide = hidden::at(cx.world, p[0], p[2]);
        let s = if indoors { self.indoor.scale() } else { self.mini.scale } / k;
        let mid = [(inside[0] + inside[2]) / 2.0, (inside[1] + inside[3]) / 2.0];
        let c = [p[0], p[2]];
        let to_px = |q: [f32; 2]| [mid[0] + (q[0] - c[0]) / s, mid[1] + (q[1] - c[1]) / s];
        let shown = [c[0] - (mid[0] - inside[0]) * s, c[1] - (mid[1] - inside[1]) * s, c[0] + (inside[2] - mid[0]) * s, c[1] + (inside[3] - mid[1]) * s];

        // the pictures: outside the world, a cell not drawn yet, the
        // overview, the tiles over it where they are on the GPU
        let full = [0.0, 0.0, 1.0, 1.0];
        self.mini.half = ((shown[2] - shown[0]).max(shown[3] - shown[1])) / 2.0;
        let quads = &mut l.map.quads;
        quads.clear();
        quads.push(MapQuad::rect(l.white, inside, full, OUTSIDE));
        // inside, the floors under the ceiling (`indoor`) once drawn, in
        // place of the map's pictures
        let picture = self.indoor.picture().filter(|_| indoors && !hide);
        if let Some((tex, rect)) = picture
            && let Some((r, uv)) = clip(rect, shown, to_px)
        {
            quads.push(MapQuad::rect(tex, r, uv, [1.0; 4]));
        }
        // the cells it shows that hold a zone: (zone, its rectangle), of the
        // plane the player is on alone (`planes`)
        let plane = cx.player.and_then(|(p, _)| super::planes::at(cx.world, [p[0], p[2]]));
        let shows = |at: [f32; 2]| super::planes::shows(plane, at);
        let cells = &w.builder.cells;
        let extent = cells.extent();
        let showing: Vec<(usize, [f32; 4])> = (0..cells.len())
            .filter_map(|cell| {
                let r = cells.rect(cell);
                let on = !hide && picture.is_none() && r[0] < shown[2] && r[2] > shown[0] && r[1] < shown[3] && r[3] > shown[1]
                    && shows([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]);
                Some((cells.zone_at[cell].filter(|_| on)?, r))
            })
            .collect();
        for &(_, rect) in &showing {
            if let Some((r, _)) = clip(rect, shown, to_px) {
                quads.push(MapQuad::rect(l.white, r, full, NOT_DRAWN));
            }
        }
        // the overview, cut to the plane: the part of it over `held`
        let held = plane.unwrap_or(extent);
        if let Some((r, uv)) = w.overview.filter(|_| picture.is_none() && !hide).and_then(|_| clip(held, shown, to_px)) {
            let (ew, eh) = (extent[2] - extent[0], extent[3] - extent[1]);
            let (u0, v0) = ((held[0] - extent[0]) / ew, (held[1] - extent[1]) / eh);
            let (du, dv) = ((held[2] - held[0]) / ew, (held[3] - held[1]) / eh);
            let uv = [u0 + uv[0] * du, v0 + uv[1] * dv, u0 + uv[2] * du, v0 + uv[3] * dv];
            quads.push(MapQuad::rect(w.overview.unwrap_or_default(), r, uv, [1.0; 4]));
        }
        let mut wanted = Vec::new();
        for &(zi, rect) in &showing {
            wanted.push(zi);
            match w.tiles.get_mut(&zi) {
                Some(t) => {
                    t.1 = frame;
                    if let Some((r, uv)) = clip(rect, shown, to_px) {
                        quads.push(MapQuad::rect(t.0, r, uv, [1.0; 4]));
                    }
                }
                None => {
                    w.builder.want_tile(zi);
                }
            }
        }
        // over them, a plain square on such an area in view from off it
        if picture.is_none() && !hide {
            for rect in hidden::covers(cx.world, shown) {
                if let Some((r, _)) = clip(rect, shown, to_px) {
                    quads.push(MapQuad::rect(l.white, r, full, hidden::COVER));
                }
            }
        }

        // the marks, cut to the pictures, in the layer's frame units
        let ui = &mut l.ui;
        ui.begin(size);
        let Some(white) = l.assets.white else { return };
        let f = |q: [f32; 2]| frame_from_window(size, q);
        let (a, b) = (f([inside[0], inside[1]]), f([inside[2], inside[3]]));
        let cut = Some([a[0].floor() as i32, a[1].floor() as i32, b[0].ceil() as i32, b[1].ceil() as i32]);
        let px_line = window_from_frame(size, [0.0, 1.0])[1] - window_from_frame(size, [0.0, 0.0])[1];
        let (dot, dot_o) = dot_radius(size);
        let font = l.assets.font;
        // where the marks go: the map's own camps and coaches (Map Markers),
        // then the rest it is given; the quests' steps on the rim while
        // farther, a glyph's half height in from it
        let half = font.map_or(8.0, |fo| ui.fonts[fo].height as f32 / 2.0) * px_line;
        let edge = [inside[0] + half * 0.6, inside[1] + half, inside[2] - half * 0.6, inside[3] - half];
        let show = super::panel::show(cx.level, self.camp_level);
        let own = own_marks(&self.mini.map_marks, cx.world, crate::settings::map_markers());
        let all: Vec<&Mark> = if hide { Vec::new() } else { own.iter().chain(&mv.marks).filter(|m| shows(m.at) && switched(m.kind, show)).collect() };
        let placed = place_marks(&all, cx.world, &to_px, inside, MARK_REACH * px_line, mid, edge);
        let on = |q: [f32; 2], m: f32| q[0] >= inside[0] - m && q[0] <= inside[2] + m && q[1] >= inside[1] - m && q[1] <= inside[3] + m;
        // the coaches (the map's little horse), then
        // the camps' XP badges over them, as the map draws them, smaller;
        // the creatures and players over those (a camp's own among them)
        let from = ui.quads.len();
        for &(q, m) in &placed {
            if m.kind == MarkKind::Coach {
                super::markers::draw_horse(ui, white, self.horse, f(q), HORSE, 1.0);
            }
        }
        for &(q, m) in &placed {
            if let MarkKind::Camp(i) = m.kind {
                badge(ui, white, font, f(q), &super::markers::levels_of(&[i]), super::markers::BADGE, super::markers::BADGE_TEXT);
            }
            if matches!(m.kind, MarkKind::Port(_)) {
                super::markers::draw_port(ui, white, f(q), HORSE * 0.85);
            }
        }
        for q in &mut ui.quads[from..] {
            q.clip = cut;
        }
        for &(at, color, role) in mv.dots.iter().filter(|_| !hide) {
            let q = to_px(at);
            if on(q, dot + dot_o) {
                if let Some(role) = role {
                    let start = ui.quads.len();
                    role_dot(ui, white, font, f(q), role, color);
                    for quad in &mut ui.quads[start..] { quad.clip = cut; }
                } else {
                    square_dot(ui, white, cut, f(q), dot / px_line, dot_o / px_line, color);
                }
            }
        }
        // the target: a white ring round its dot
        if let Some(t) = mv.target.filter(|&t| !hide && shows(t)) {
            let q = to_px(t);
            let (r, o) = (dot * 2.4, dot_o.max(0.75));
            if on(q, r + o) {
                for (rr, color) in [(r + o, OUTLINE), (r, [1.0; 4])] {
                    let t = o.max(1.0);
                    for e in [[q[0] - rr, q[1] - rr, q[0] + rr, q[1] - rr + t], [q[0] - rr, q[1] + rr - t, q[0] + rr, q[1] + rr], [q[0] - rr, q[1] - rr, q[0] - rr + t, q[1] + rr], [q[0] + rr - t, q[1] - rr, q[0] + rr, q[1] + rr]] {
                        plain(ui, white, corners(e).map(f), color, cut);
                    }
                }
            }
        }
        // the group's members, their compass colours, as the map has them
        for (pos, index) in cx.group.iter().filter(|(p, _)| !hide && shows([p[0], p[2]])) {
            let q = to_px([pos[0], pos[2]]);
            let (r, o) = view::member_radius(size);
            if on(q, r + o) {
                square_dot(ui, white, cut, f(q), r / px_line, o / px_line, super::member_color(*index));
            }
        }
        // the waypoints, on the rim while farther than the minimap shows: the
        // group's (`group_waypoint`) under the player's own
        for (at, color) in [(group_waypoint, super::group_waypoint::COLOR), (waypoint, WAYPOINT)] {
            let Some(at) = at.filter(|&at| !hide && shows(at)) else { continue };
            let (r, o) = view::waypoint_radius(size);
            let (r, o) = (r * 0.8, o);
            let edge = [inside[0] + r + o, inside[1] + r + o, inside[2] - r - o, inside[3] - r - o];
            let q = to_rim(mid, to_px(at), edge);
            for (rr, color) in [(r + o * 1.5, OUTLINE), (r, color)] {
                plain(ui, white, diamond(q, rr).map(f), color, cut);
            }
        }
        let mut r = l.assets.raster(ui);
        if let Some(vui) = cx.vui {
            // the border, a window's frame round it, placed as the HUD's right side is
            r.ui.anchor = Anchor::Right;
            r.ui.vertical = Vertical::Top;
            r.ui.shift = moved;
            if crate::settings::minimap_scroll() {
                draw_scroll(vui, &mut r, FRAME);
            } else {
                vui.blit_frame(&mut r, [FRAME[0], FRAME[1]], [FRAME[2] - FRAME[0], FRAME[3] - FRAME[1]], &vi::ui::frame_sets()[0], 3, 1.0, true);
            }
            // north, up: the compass turns with the camera, the minimap does not
            let i = inner();
            let h = vui.font_height(&r);
            vui.draw_centered_string_ex(&mut r, &vi::ui::wide("N"), (i[0] + i[2]) / 2, i[1] + h / 2, [1.0, 1.0, 1.0, 0.85], 3, true);
            // in an area the map does not show, its words in the middle
            if hide {
                let lines = wrap(hidden::WORDS, i[2] - i[0] - 8, |s| vui.string_width(&r, s));
                let _keep = lang::keep();
                let line = h - 1;
                let top = (i[1] + i[3]) / 2 - line * lines.len() as i32 / 2 + line / 2;
                for (k, words) in lines.iter().enumerate() {
                    vui.draw_centered_string_ex(&mut r, words, (i[0] + i[2]) / 2, top + k as i32 * line, [0.85, 0.85, 0.9, 0.9], 3, true);
                }
            }
            r.ui.shift = [0.0; 2];
            // the quests' "!" and "?" over the other marks, where they were
            // placed in the window (cut to the pictures as the marks are)
            r.ui.anchor = Anchor::Middle;
            r.ui.vertical = Vertical::Middle;
            let from = r.ui.quads.len();
            // the pictures first, so that no letter is under one
            for &(q, m) in placed.iter().filter(|(_, m)| matches!(m.kind, MarkKind::QuestHunt | MarkKind::QuestSeller)) {
                super::quests::draw_picture(r.ui, white, if m.kind == MarkKind::QuestHunt { 3 } else { 6 }, f(q), 6.0);
            }
            for &(q, m) in placed.iter().filter(|(_, m)| matches!(m.kind, MarkKind::QuestOffer | MarkKind::QuestStep | MarkKind::QuestWait)) {
                let s = if m.kind == MarkKind::QuestOffer { "!" } else { "?" };
                let p = f(q);
                let color = if m.later {
                    super::quests::LATER
                } else if m.kind == MarkKind::QuestWait {
                    super::quests::WAIT
                } else if m.repeat {
                    super::quests::REPEAT
                } else {
                    QUEST
                };
                vui.draw_centered_string_ex(&mut r, &vi::ui::wide(s), p[0].round() as i32, p[1].round() as i32, color, 3, true);
            }
            for q in &mut r.ui.quads[from..] {
                q.clip = cut;
            }
        }
        // the player's dart in the middle, over every mark, a little smaller
        // than the map's
        let (dr, o) = view::marker_radius(size);
        for (rr, color) in [(dr * 0.85 + o, OUTLINE), (dr * 0.85, super::MARKER)].into_iter().filter(|_| !hide) {
            plain(r.ui, white, view::dart(mid, heading, rr).map(f), color, cut);
        }
        // the card of the mark under the mouse's pointer, left of the frame,
        // drawn as the map's cards are
        if scale.factor != 1.0 {
            for quad in quads {
                quad.pos = quad.pos.map(|p| pixels.point(p));
            }
            for quad in &mut r.ui.quads {
                scale.quad(quad);
            }
        }
        let a = pixels.point([outer[0], outer[1]]);
        let b = pixels.point([outer[2], outer[3]]);
        let outer = [a[0], a[1], b[0], b[1]];
        let reach = (MARK_REACH * px_line).max(half) + px_line;
        // a mark's card, else the name of the friendly NPC whose square is
        // under the pointer
        let named: Option<([f32; 2], Mark)> = self.mini.cursor.filter(|_| !hide).and_then(|c| npc_under(&mv.names, &to_px, pixels.inverse(c), dot * 2.0 + dot_o + px_line)).map(|(q, n, r)| {
            let text = if r.is_empty() { n.clone() } else { format!("{n}\n{r}") };
            (q, Mark::text(MarkKind::Camp(0), cx.world, [0.0; 2], &text))
        });
        let hovered = self.mini.cursor.and_then(|c| mark_under(&placed, pixels.inverse(c), reach)).or_else(|| named.as_ref().map(|(q, m)| (*q, m)));
        // Keep the edit target stable as the cursor crosses the minimap.
        let sample = Mark::text(MarkKind::Camp(0), cx.world, [0.0; 2], TIP_SAMPLE);
        let middle = pixels.inverse([0.0, (outer[1] + outer[3]) / 2.0]);
        let hovered = if mv.sizing_tip { Some((middle, &sample)) } else { hovered };
        if let (Some(vui), Some((q, m))) = (cx.vui, hovered) {
            r.ui.anchor = Anchor::Middle;
            r.ui.vertical = Vertical::Middle;
            let lines: Vec<(Vec<u16>, [f32; 4])> = m
                .tip
                .iter()
                .flat_map(|(l, c)| wrap(l, TIP_WIDTH, |s| vui.string_width(&r, s)).into_iter().map(move |l| (l, *c)))
                .take(TIP_LINES)
                .collect();
            let _keep = lang::keep();
            if !lines.is_empty() {
                // the map's card, closer set: it is over the game
                let line = vui.font_height(&r) - 1;
                let (pad, wide) = (6.0, lines.iter().map(|(l, _)| vui.string_width(&r, l)).max().unwrap_or(0) as f32);
                let (w, hgt) = (wide + pad * 2.0, lines.len() as f32 * line as f32 + pad * 2.0);
                // Include the outline in the scaled bounds used by Move HUD.
                let k = tip_scale();
                let at = f([outer[0], pixels.point(q)[1]]);
                let frame = [at[0], f([outer[2], 0.0])[0]];
                let rect = tip_rect(crate::hudlayout::Beyond::of(size), frame, at[1], [(w + 2.0) * k, (hgt + 2.0) * k]);
                let (x, y) = (rect[0] + 1.0, rect[1] + 1.0);
                let from = r.ui.quads.len();
                plain(r.ui, white, corners([x - 1.0, y - 1.0, x + w + 1.0, y + hgt + 1.0]), OUTLINE, None);
                plain(r.ui, white, corners([x, y, x + w, y + hgt]), CARD_BACK, None);
                vui.stretch_blit_ex(&mut r, 61, [x.round() as i32, y.round() as i32], [w.round() as i32, hgt.round() as i32], 3, 0.75);
                for (n, (l, c)) in lines.iter().enumerate() {
                    vui.draw_string_ex(&mut r, l, (x + pad).round() as i32, (y + pad).round() as i32 + n as i32 * line, *c, true);
                }
                // laid out at the card's own size from its corner, then
                // scaled about it: the box, its border and its text together
                let grow = render::ui::HudScale { origin: [rect[0], rect[1]], factor: k };
                for q in &mut r.ui.quads[from..] {
                    grow.quad(q);
                    q.clip = Some(render::ui::WHOLE);
                }
                TIP_DRAWN.with(|t| t.set(Some(rect)));
            }
        }
        self.mini.wanted = wanted;
        self.mini.frame_px = outer;
        self.mini.up = true;
    }

    /// The minimap over the frame, when it was composed this frame: its own
    /// pass into `target` (`depth` its depth buffer), between the names and
    /// the HUD (`render::Renderer::draw_text_around`), laid out on a `window`
    /// window and drawn into a `size` target (the window's, or the Render
    /// Scale's frame).
    pub fn draw_mini(&self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, window: (u32, u32), size: (u32, u32)) {
        let (true, false, Some(l)) = (self.mini.up, self.open, self.layers.as_ref()) else { return };
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("minimap"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        l.map.draw(device, &mut pass, window);
        l.ui.draw(device, &mut pass, size);
    }
}

/// Where a tooltip `w` wide starts across: beside the minimap's frame (`frame`,
/// its left and right), never over it (Heirloom petition 3148: "the box
/// covers a large part of the minimap"). Left of it where it fits in the
/// window (`window`, its first and last column), else right of it where it
/// fits there, else on the side with more room, kept in the window.
fn tip_x(frame: [f32; 2], w: f32, window: [f32; 2]) -> f32 {
    let (left, right) = (frame[0] - 6.0 - w, frame[1] + 6.0);
    let x = if left >= window[0] {
        left
    } else if right + w <= window[1] {
        right
    } else if frame[0] - window[0] >= window[1] - frame[1] {
        left
    } else {
        right
    };
    x.min(window[1] - w).max(window[0])
}

/// A creature's or a player's dot on the minimap, its half-width and its
/// outline's, in window pixels: 1.2 and 0.4 of the frame's lines, half a
/// group member's (`view::member_radius`, 2.5).
pub fn dot_radius(size: (u32, u32)) -> (f32, f32) {
    let line = window_from_frame(size, [0.0, 1.0])[1] - window_from_frame(size, [0.0, 0.0])[1];
    (1.2 * line, 0.4 * line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_tooltip_uses_its_own_place_and_clamps_each_hover_card() {
        use crate::hudlayout::{self as hud, Beyond, Piece, Press};
        crate::settings::testing::reset(false);
        hud::testing_reset();
        let b = Beyond::default();
        let piece = Piece::MapTooltip;
        for pc in [false, true] {
            crate::settings::set_ui_mode(pc).unwrap();
            crate::settings::save_hud_layout("size maptip 150\n");
            hud::testing_reset();
            hud::set_unlocked(true);
            assert_eq!(tip_scale(), 1.5);
            let card = || tip_rect(b, [474., 586.], 150., [120., 60.]);
            let auto = card();
            assert_eq!(auto, [348., 120., 468., 180.]);
            let drag = |r: [f32; 4], x: f32, y: f32| {
                hud::frame_begin();
                hud::note(piece, r, [r[0], r[1]]);
                hud::frame_end();
                assert_eq!(hud::press([r[0] + 10., r[1] + 10.], b), Press::Piece(piece));
                hud::drag_to([x + 10., y + 10.], b);
                assert!(hud::release());
            };
            drag(auto, 500., 350.);
            hud::testing_reset();
            hud::set_unlocked(true);
            assert_eq!(card(), [500., 350., 620., 410.]);
            assert_eq!(tip_rect(b, [10., 122.], 22., [70., 30.]), [500., 350., 570., 380.]);
            assert_eq!(tip_rect(b, [10., 122.], 22., [240., 120.]), [400., 328., 640., 448.]);
            drag(card(), 0., 0.);
            assert_eq!(card(), [0., 0., 120., 60.]);
            hud::reset();
            assert_eq!(card(), auto);
            assert_eq!(tip_scale(), 1.);
        }
    }

    /// The frame sits under the quick menu's name plate (to y 53) and left of
    /// its column of icons (from x 589), in the HUD's right half, and clear
    /// of the compass and the portrait at the left; the pictures inside it.
    /// The control: a frame reaching the column.
    #[test]
    fn the_minimap_fits_under_the_name_plate_beside_the_icons() {
        // the quick menu's title bar: at (430, 25), 162 across, its art 19 high
        let plate = PLATE;
        let column_x = 589;
        assert!(FRAME[1] > plate[3], "below the name plate");
        assert!(FRAME[2] < column_x, "left of the column of icons");
        assert!(FRAME[0] >= plate[0] && FRAME[2] <= plate[2], "under the plate, not past its ends");
        assert!(FRAME[0] > 320, "in the HUD's right half, nowhere near the compass (x 17..61)");
        let i = inner();
        assert!(i[0] > FRAME[0] && i[2] < FRAME[2] && i[1] > FRAME[1] && i[3] < FRAME[3]);
        assert_eq!((i[2] - i[0], i[3] - i[1]), (100, 100), "the pictures square");
        let reaching = [FRAME[0], FRAME[1], column_x + 2, FRAME[3]];
        assert!(reaching[2] >= column_x, "the control: a frame on the column");
    }

    /// The scroll frame: the parchment's eight pieces in the `INSET` ring
    /// round the pictures and none on them, the two rollers (knob, rod,
    /// knob) across the top and the bottom, the bottom one turned over, all
    /// inside `drawn`, which keeps clear of the name plate, the quick menus'
    /// column of icons (from x 589) and the quest tracker (from y 168). The
    /// control: with the scroll off, `drawn` is the frame.
    #[test]
    fn the_scroll_frames_the_pictures_with_a_roller_top_and_bottom() {
        struct Rec(Vec<(u32, u32, [i32; 4], [i32; 2], [i32; 2])>);
        impl vi::ui::Raster for Rec {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, id: u32, flags: u32, at: [i32; 2], size: [i32; 2], a: [i32; 2], b: [i32; 2], _: i32, _: f32) {
                self.0.push((id, flags, [at[0], at[1], at[0] + size[0], at[1] + size[1]], a, b));
            }
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
            fn string_width(&self, _: &[u16]) -> i32 {
                0
            }
            fn point_size(&self) -> i32 {
                0
            }
            fn viewport(&self) -> [i32; 4] {
                [0; 4]
            }
            fn set_viewport(&mut self, _: [i32; 4]) {}
        }
        // SUPPORT's entries: the slot's frame at (4, 300), 36 by 31; the roller at (0, 290), 44 by 9
        let mut atlas = vec![vi::ui::UiTexEntry::default(); 32];
        atlas[SCROLL_CELL as usize] = vi::ui::UiTexEntry { x00: 29, row: 1, uv0: [4, 300], uv1: [36, 31], ..Default::default() };
        atlas[SCROLL_ROLLER as usize] = vi::ui::UiTexEntry { x00: 30, row: 1, uv0: [0, 290], uv1: [44, ROLLER_HEIGHT], ..Default::default() };
        let vui = vi::ui::Vui::new(Default::default(), Default::default(), atlas);
        let mut rec = Rec(Vec::new());
        draw_scroll(&vui, &mut rec, FRAME);
        let (parchment, rollers) = rec.0.split_at(8);
        assert_eq!(rollers.len(), 6, "two rollers of three pieces");
        let i = inner();
        let overlaps = |a: [i32; 4], b: [i32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
        // the parchment: in the frame, off the pictures, and covering the ring
        let area: i32 = parchment.iter().map(|p| (p.2[2] - p.2[0]) * (p.2[3] - p.2[1])).sum();
        assert_eq!(area, 112 * 112 - 100 * 100, "the ring round the pictures, each pixel once");
        for p in parchment {
            assert!(!overlaps(p.2, i), "parchment on the pictures: {p:?}");
            assert!(p.2[0] >= FRAME[0] && p.2[2] <= FRAME[2] && p.2[1] >= FRAME[1] && p.2[3] <= FRAME[3], "{p:?}");
            assert!(p.3[0] >= 4 && p.3[0] + p.4[0] <= 40 && p.3[1] >= 300 && p.3[1] + p.4[1] <= 331, "the slot's texels: {p:?}");
            assert_eq!(p.1, 0);
        }
        // the rollers: the knobs at their size, the rod stretched, the top
        // one as it is, the bottom one turned over, over the frame's edges
        // only, never the pictures
        for (k, row) in rollers.chunks(3).enumerate() {
            let flags = if k == 0 { 0 } else { 2 };
            assert!(row.iter().all(|p| p.1 == flags), "{k}: flags {flags}");
            assert_eq!((row[0].2[2] - row[0].2[0], row[0].4), (4, [4, 9]), "the left knob as it is");
            assert_eq!((row[2].2[2] - row[2].2[0], row[2].3[0], row[2].4), (4, 40, [4, 9]), "the right knob as it is");
            assert_eq!((row[1].2[0], row[1].2[2], row[1].3[0], row[1].4[0]), (row[0].2[2], row[2].2[0], 4, 36), "the rod between");
            assert_eq!((row[0].2[0], row[2].2[2]), (FRAME[0] - ROLLER_OVER, FRAME[2] + ROLLER_OVER), "past the sides");
            for p in row {
                assert!(!overlaps(p.2, i), "a roller on the pictures: {p:?}");
            }
        }
        assert_eq!((rollers[0].2[1], rollers[0].2[3]), (FRAME[1] + ROLLER_ON - 9, FRAME[1] + ROLLER_ON), "over the top edge");
        assert_eq!((rollers[3].2[1], rollers[3].2[3]), (FRAME[3] - ROLLER_ON, FRAME[3] - ROLLER_ON + 9), "over the bottom edge");
        // all of it inside `drawn`, and `drawn` clear of its neighbours
        let d = drawn(true);
        for p in &rec.0 {
            assert!(p.2[0] >= d[0] && p.2[2] <= d[2] && p.2[1] >= d[1] && p.2[3] <= d[3], "{p:?} past {d:?}");
        }
        assert_eq!([rec.0.iter().map(|p| p.2[0]).min().unwrap(), rec.0.iter().map(|p| p.2[1]).min().unwrap(), rec.0.iter().map(|p| p.2[2]).max().unwrap(), rec.0.iter().map(|p| p.2[3]).max().unwrap()], d, "drawn is all of it");
        assert!(d[1] > PLATE[3], "below the name plate: {d:?}");
        assert!(d[2] <= 589, "the knob ends where the column of icons starts: {d:?}");
        assert!(d[3] <= crate::tracker::COLUMN[1], "above the quest tracker: {d:?}");
        assert_eq!(drawn(false), FRAME, "the control: the window's frame is the frame");
    }

    /// The frame is placed as the HUD's right side places the quick menus: in
    /// a 4:3 window where the frame is, in a wide one out at the window's
    /// right by the same amount the menus go, and up a tall one's top. The
    /// control: placed with the frame (no anchor), a wide window's minimap
    /// would stay over the picture's middle.
    #[test]
    fn it_goes_out_with_the_huds_right_side() {
        // 640x480 is 4:3: the frame's place, scaled to the window's height
        let four = window_rect((640, 480), FRAME);
        let k = 480.0 / 448.0;
        assert!((four[0] - FRAME[0] as f32).abs() < 1e-3 && (four[2] - FRAME[2] as f32).abs() < 1e-3, "{four:?}");
        assert!((four[1] - FRAME[1] as f32 * k).abs() < 1e-3 && (four[3] - FRAME[3] as f32 * k).abs() < 1e-3, "{four:?}");
        // 16:9: 1280x720 shows a frame 4/3 of 720 = 960 wide, 160 pixels a side (106 frame pixels)
        let wide = window_rect((1280, 720), FRAME);
        let side = render::ui::side((1280, 720));
        let unplaced = window_from_frame((1280, 720), [FRAME[0] as f32, FRAME[1] as f32]);
        assert!(side > 100.0 && wide[0] > unplaced[0] + 100.0, "out at the right: {wide:?} {unplaced:?}");
        assert!(wide[2] <= 1280.0, "inside the window");
        // tall: 798x828 shows 85 frame pixels above the frame: up with the top
        let tall = window_rect((798, 828), FRAME);
        let unplaced = window_from_frame((798, 828), [FRAME[0] as f32, FRAME[1] as f32]);
        assert!(tall[1] < unplaced[1] - 50.0 && tall[1] >= 0.0, "up with the top: {tall:?} {unplaced:?}");
    }

    /// The marks go where they lie, the world's own only: a camp or a quest
    /// to take past the pictures is not drawn, a step's is kept on the rim
    /// along its way, and the quests' come after the rest, a step's last
    /// (drawn over them). The controls: another world's mark, a quest to take
    /// on the pictures and a step on them, which stay where they lie.
    #[test]
    fn the_quests_steps_point_the_way_from_the_rim() {
        let mark = |kind, world, at: [f32; 2]| Mark { kind, world, at, tip: Vec::new(), later: false, repeat: false };
        let marks = [
            mark(MarkKind::QuestStep, 0, [1000.0, 0.0]),
            mark(MarkKind::QuestOffer, 0, [-1000.0, 0.0]),
            mark(MarkKind::Camp(0), 0, [10.0, 20.0]),
            mark(MarkKind::Camp(0), 0, [1000.0, 0.0]),
            mark(MarkKind::Coach, 1, [0.0, 0.0]),
            mark(MarkKind::QuestHunt, 0, [-20.0, -30.0]),
            mark(MarkKind::QuestOffer, 0, [5.0, 6.0]),
        ];
        // 100 pixels round (0, 0), a world unit a pixel
        let (inside, mid) = ([0.0, 0.0, 100.0, 100.0], [50.0, 50.0]);
        let to_px = |q: [f32; 2]| [mid[0] + q[0], mid[1] + q[1]];
        let marks: Vec<&Mark> = marks.iter().collect();
        let placed = place_marks(&marks, 0, &to_px, inside, 3.0, mid, [5.0, 8.0, 95.0, 92.0]);
        let kinds: Vec<MarkKind> = placed.iter().map(|(_, m)| m.kind).collect();
        assert_eq!(kinds, [MarkKind::Camp(0), MarkKind::QuestOffer, MarkKind::QuestStep, MarkKind::QuestHunt], "the far quest to take left out");
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
        assert!(near(placed[0].0, [60.0, 70.0]), "the camp where it lies: {:?}", placed[0].0);
        assert!(near(placed[1].0, [55.0, 56.0]), "the near quest to take where it lies: {:?}", placed[1].0);
        assert!(near(placed[2].0, [95.0, 50.0]), "the far step on the east rim: {:?}", placed[2].0);
        assert!(near(placed[3].0, [30.0, 20.0]), "the near one where it lies: {:?}", placed[3].0);
        assert!(place_marks(&marks, 2, &to_px, inside, 3.0, mid, [5.0, 8.0, 95.0, 92.0]).is_empty(), "no marks of world 2");
    }

    /// The map's camps and coaches come in as marks of their kinds, a
    /// world's only, each with its card (the title first); none with Map
    /// Markers off, nor for another world than the one they were made for.
    #[test]
    fn the_maps_camps_and_coaches_are_its_marks() {
        let marks = map_marks(0);
        let camps = marks.iter().filter(|m| matches!(m.kind, MarkKind::Camp(_))).count();
        let coaches = marks.iter().filter(|m| m.kind == MarkKind::Coach).count();
        assert_eq!(camps, super::super::markers::of_world(0).filter(|m| matches!(m, super::super::markers::Marker::Camp(_))).count());
        assert!(camps > 0 && coaches > 0, "Tunaria has both: {camps} camps, {coaches} coaches");
        assert!(marks.iter().all(|m| m.world == 0 && !m.tip.is_empty() && m.tip[0].1 == super::super::markers::TITLE));
        let freeport = marks.iter().find(|m| m.kind == MarkKind::Coach && m.tip.iter().any(|(l, _)| l.contains("Ronks"))).expect("Coachman Ronks's coach");
        assert!((freeport.at[0] - 25274.0).abs() < 100.0 && (freeport.at[1] - 15719.0).abs() < 100.0, "{:?}", freeport.at);
        let made = Some((0, marks));
        assert!(!own_marks(&made, 0, true).is_empty());
        assert!(own_marks(&made, 0, false).is_empty(), "Map Markers off");
        assert!(own_marks(&made, 2, true).is_empty(), "made for another world");
        assert!(own_marks(&None, 0, true).is_empty());
    }

    /// A friendly NPC's square under the pointer gives its name and role (Heirloom
    /// petition 3093): the nearest within the reach; none past it (the control).
    #[test]
    fn an_npcs_square_under_the_pointer_names_it() {
        let names = vec![([10.0, 0.0], "Banker Lars".to_string(), "Banker".to_string()), ([14.0, 0.0], "Merchant Perry".to_string(), "Merchant".to_string())];
        let to_px = |q: [f32; 2]| [q[0] * 2.0, q[1] * 2.0];
        let got = npc_under(&names, &to_px, [21.0, 1.0], 4.0).map(|(q, n, r)| (q, n.clone(), r.clone()));
        assert_eq!(got, Some(([20.0, 0.0], "Banker Lars".to_string(), "Banker".to_string())));
        assert_eq!(npc_under(&names, &to_px, [27.0, 0.0], 4.0).map(|(_, n, _)| n.as_str()), Some("Merchant Perry"), "the nearest");
        assert!(npc_under(&names, &to_px, [60.0, 0.0], 4.0).is_none(), "none past the reach");
    }

    /// A tooltip goes beside the minimap, never over it (Heirloom petition
    /// 3148): left of it where it fits, else right of it (a minimap moved to
    /// the window's left), else the roomier side, in the window.
    #[test]
    fn the_tooltip_goes_beside_the_minimap_never_over_it() {
        let window = [0.0, 640.0];
        assert_eq!(tip_x([474.0, 586.0], 100.0, window), 368.0, "the game's place: left of it");
        assert_eq!(tip_x([10.0, 122.0], 100.0, window), 128.0, "at the window's left: right of it");
        assert_eq!(tip_x([10.0, 122.0], 100.0, [-80.0, 560.0]), 128.0, "a wide window's frame");
        // a minimap across most of the window: the roomier side, inside it
        assert_eq!(tip_x([60.0, 600.0], 100.0, window), 0.0);
        assert_eq!(tip_x([20.0, 560.0], 100.0, window), 540.0);
        for (l, r) in [(474.0, 586.0), (10.0, 122.0), (300.0, 412.0)] {
            let x = tip_x([l, r], 100.0, window);
            assert!(x + 100.0 <= l || x >= r, "{l}..{r}: {x} overlaps it");
        }
    }

    /// The tooltip is the topmost mark's under the pointer: a quest's over a
    /// camp's at the same place, the camp's alone. The control: the pointer
    /// away from both.
    #[test]
    fn the_tooltip_is_the_topmost_marks_under_the_pointer() {
        let camp = Mark::text(MarkKind::Camp(0), 0, [0.0; 2], "Orc camp\nLevels 10-14");
        let quest = Mark::text(MarkKind::QuestOffer, 0, [0.0; 2], "A quest");
        assert_eq!(camp.tip, [("Orc camp".to_string(), TIP_TITLE), ("Levels 10-14".to_string(), TIP_TEXT)], "the title's colour, then the text's");
        let placed = [([50.0, 50.0], &camp), ([52.0, 50.0], &quest)];
        assert_eq!(mark_under(&placed, [51.0, 51.0], 4.0).map(|(_, m)| m.kind), Some(MarkKind::QuestOffer));
        assert_eq!(mark_under(&placed[..1], [51.0, 51.0], 4.0).map(|(_, m)| m.kind), Some(MarkKind::Camp(0)));
        assert_eq!(mark_under(&placed, [60.0, 50.0], 4.0), None, "the control: away from both");
    }

    /// A tooltip's line wider than it goes on over the next, cut at its
    /// spaces; a word wider than it alone. The control: a line that fits
    /// stays one.
    #[test]
    fn a_long_tooltip_line_wraps_at_its_spaces() {
        let width = |s: &[u16]| s.len() as i32 * 8;
        let text = |ls: Vec<Vec<u16>>| ls.iter().map(|l| String::from_utf16_lossy(l)).collect::<Vec<_>>();
        assert_eq!(text(wrap("Two camps of orcs by the river", 80, width)), ["Two camps", "of orcs by", "the river"]);
        assert_eq!(text(wrap("Kerran-Village-Elders here", 80, width)), ["Kerran-Village-Elders", "here"]);
        assert_eq!(text(wrap("Fits well", 80, width)), ["Fits well"], "the control");
    }

    /// The wheel over it zooms it between its limits (up: in); it is found
    /// only where it was drawn, while it is up and the map is not. The
    /// control: not drawn this frame, nothing is there.
    #[test]
    fn the_wheel_zooms_it_between_its_limits() {
        let mut m = Map::default();
        assert_eq!(m.mini.scale, SCALE);
        m.mini_wheel(1.0);
        assert!(m.mini.scale < SCALE, "up: in");
        for _ in 0..40 {
            m.mini_wheel(1.0);
        }
        assert_eq!(m.mini.scale, SCALE_LIMITS.0);
        for _ in 0..40 {
            m.mini_wheel(-1.0);
        }
        assert_eq!(m.mini.scale, SCALE_LIMITS.1);
        m.mini.frame_px = [10.0, 10.0, 20.0, 20.0];
        assert!(!m.mini_contains([15.0, 15.0]), "the control: not drawn this frame");
        m.mini.up = true;
        assert!(m.mini_contains([15.0, 15.0]) && !m.mini_contains([25.0, 15.0]));
        m.open = true;
        assert!(!m.mini_contains([15.0, 15.0]), "the map up covers it");
        m.open = false;
        m.mini_off();
        assert!(!m.mini_contains([15.0, 15.0]) && m.mini.wanted.is_empty(), "off: gone, its tiles no longer kept");
    }

    /// What lies past the pictures' edge is marked on the rim, along its
    /// way from the middle; what is inside stays put.
    #[test]
    fn a_far_waypoint_goes_on_the_rim() {
        let r = [0.0, 0.0, 100.0, 100.0];
        let mid = [50.0, 50.0];
        assert_eq!(to_rim(mid, [60.0, 40.0], r), [60.0, 40.0]);
        assert_eq!(to_rim(mid, [250.0, 50.0], r), [100.0, 50.0]);
        let q = to_rim(mid, [50.0 + 300.0, 50.0 - 150.0], r);
        assert!((q[0] - 100.0).abs() < 1e-3 && (q[1] - 25.0).abs() < 1e-3, "{q:?}");
    }

    /// A world rectangle cut to what the minimap shows: its window place and
    /// its share as a texture's coordinates; nothing when it is all outside.
    #[test]
    fn a_picture_is_cut_to_what_is_shown() {
        let shown = [1000.0, 1000.0, 1500.0, 1500.0];
        let to_px = |q: [f32; 2]| [q[0] - 1000.0, q[1] - 1000.0];
        let (r, uv) = clip([0.0, 0.0, 2000.0, 2000.0], shown, to_px).unwrap();
        assert_eq!(r, [0.0, 0.0, 500.0, 500.0]);
        assert_eq!(uv, [0.5, 0.5, 0.75, 0.75]);
        assert!(clip([2000.0, 0.0, 4000.0, 2000.0], shown, to_px).is_none(), "the control: a cell beside it");
    }
}
