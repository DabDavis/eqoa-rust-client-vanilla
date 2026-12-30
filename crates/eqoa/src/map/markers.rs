//! The map's markers (F3 pass 18, the user: "mark popular xp camps on map with
//! an XP icon and hover tooltip with level range, rare items, etc.", "also add
//! all coaches to the map", "let the coaches have a horseshoe icon like they
//! have on the stables"): EQOA-Data's XP camps and every coach, each where it
//! is in its world (`markers_data`, written by `tools/gen_map_markers.py`:
//! EQOA-Data's map guide, github.com/Jadiction/EQOA-Data, MIT, at the places
//! go-eqoa-server gives the camps and its coachmen stand).
//!
//! A camp is a red badge with "XP" in gold; a coach the horseshoe the game's
//! stable signs carry (`ICON`, off the player's own disc: `Icon`), or one of
//! ours drawn the same way until the disc's is to hand. A marker's card (what
//! it is: a camp's levels, the guide's note, the rare creatures near it and
//! notable drops; a coach's town, coachman and where it runs) shows for the
//! one under the mouse, the one a finger tapped (tapped again, the waypoint
//! goes on it; a click puts it there at once), and the one under the pad's
//! middle cross once the map is panned. Map Markers (Extended's World page,
//! and the map's own X or ○) hides them all.
//!
//! Under them the coach routes (the user: "add coach routes as lines on the
//! map too"), EQOA-Data's coach map: a line between the two towns each joins
//! (a coach's place, else the town's), dashed, the hovered or tapped coach's
//! own drawn whole and brighter; hidden with the markers. Over them the towns'
//! names ("add town names to the map too", EQOA-Data's towns), on a plate in
//! their side's colour, smaller zoomed out, the bigger town's first where
//! they crowd, clear of the player's arrow and of the map's own names (a town
//! the map names itself is left to it); the map's T or Select hides them.

use super::markers_data::{CAMPS, COACHES, ROUTES, TOWNS};
use super::ports::{self, PORTS};
use super::view::{self, View};

/// An XP camp, as `markers_data` lists it: one of EQOA-Data's XP-camp guide
/// (`guide`), or one of the other camps its map marks that go-eqoa-server has
/// (the owner's of 2026-11-13, "lets add more xp camps to the map"), which the
/// map draws darker and leaves out far out (`Marker::shown_at`).
#[derive(Clone, Copy, Debug)]
pub struct Camp {
    /// EQOA-Data's name for it (an other camp's with its zone, and a side,
    /// where the name alone would not tell it apart: "Goblins (Guardian
    /// Forest)")
    pub name: &'static str,
    /// go-eqoa-server's words for where it is (its `#tele` list's; an other
    /// camp's zone on EQOA-Data's map)
    pub place: &'static str,
    /// `gWorldInfo`'s index
    pub world: i32,
    /// (x, z), game units
    pub at: [f32; 2],
    /// its creatures' levels on the server, lowest and highest (a lone boss
    /// above them left out), the guide's range only where none stand there
    pub levels: (u8, u8),
    /// the guide's note ("" for an other camp)
    pub note: &'static str,
    /// the rare and raid creatures EQOA-Data's map marks near it
    pub rare: &'static [&'static str],
    /// what those name as their own drops
    pub own: &'static [&'static str],
    /// its zone's biome loot table ("" in Odus, whose zones name none)
    pub table: &'static str,
    /// that table's notable items at its levels, the highest first
    pub drops: &'static [&'static str],
    /// one of the guide's XP camps (the popular ones); else one of the map's
    /// other camps
    pub guide: bool,
}

/// A coach, as `markers_data` lists it: its coachman where it stands.
#[derive(Clone, Copy, Debug)]
pub struct Coach {
    pub coachman: &'static str,
    /// the town the coach menus name ("" for a coach in none)
    pub town: &'static str,
    pub world: i32,
    pub at: [f32; 2],
    /// the towns it runs to
    pub to: &'static [&'static str],
}

/// A town's side, as EQOA-Data gives it: its name's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Good,
    Evil,
    Neutral,
}

/// A town, as `markers_data` lists it: the biggest first (by the spawns
/// about it), the order names give way in where they crowd.
#[derive(Clone, Copy, Debug)]
pub struct Town {
    pub name: &'static str,
    pub world: i32,
    pub at: [f32; 2],
    pub side: Side,
}

/// A coach route, as `markers_data` lists it: the two towns it joins, each
/// at its coach's place (the town's where it has none), of one world.
#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub from: &'static str,
    pub to: &'static str,
    pub world: i32,
    pub a: [f32; 2],
    pub b: [f32; 2],
}

impl Route {
    /// Whether it is marker `m`'s: a coach of either of its towns.
    pub fn of(&self, m: Option<Marker>) -> bool {
        match m {
            Some(Marker::Coach(i)) => {
                let c = &COACHES[i];
                c.world == self.world && !c.town.is_empty() && (c.town == self.from || c.town == self.to)
            }
            _ => false,
        }
    }
}

/// A marker on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Camp(usize),
    Coach(usize),
    /// where wizards' and druids' ports land (`ports`)
    Port(usize),
}

/// The stable sign's texture (record 0x1000's DictID): the horseshoe on the
/// board by Coachman Ronks in Freeport (TUNARIA.ESF zone 84, sprite
/// 0x75498C8D, 14 units from him), on no other file of the disc.
pub const ICON: i32 = 0x9BE5_7886_u32 as i32;
/// Where that sign stands (world 0, x and z), so the map can read its zone.
pub const ICON_AT: [f32; 2] = [25281.0, 15707.0];
/// The name the horseshoe is kept under in the map's cache (`store`'s "icons").
pub const ICON_FILE: &str = "horseshoe.png";

/// The card's colours: its title, its lines, a rare creature, the drops.
pub const TITLE: [f32; 4] = [1.0, 0.86, 0.45, 1.0];
pub const TEXT: [f32; 4] = [0.95, 0.93, 0.86, 1.0];
pub const RARE: [f32; 4] = [1.0, 0.62, 0.35, 1.0];
pub const DROPS: [f32; 4] = [0.72, 0.9, 1.0, 1.0];
/// The XP badge: its fill and its letters.
pub const BADGE: [f32; 4] = [0.6, 0.07, 0.07, 1.0];
pub const BADGE_TEXT: [f32; 4] = [1.0, 0.86, 0.3, 1.0];
/// An other camp's badge (not the guide's): darker, its letters paler.
pub const BADGE_OTHER: [f32; 4] = [0.33, 0.13, 0.1, 1.0];
pub const BADGE_OTHER_TEXT: [f32; 4] = [0.88, 0.78, 0.55, 1.0];

impl Marker {
    /// Where it is, (x, z).
    pub fn at(self) -> [f32; 2] {
        match self {
            Marker::Camp(i) => CAMPS[i].at,
            Marker::Coach(i) => COACHES[i].at,
            Marker::Port(i) => PORTS[i].at,
        }
    }

    pub fn world(self) -> i32 {
        match self {
            Marker::Camp(i) => CAMPS[i].world,
            Marker::Coach(i) => COACHES[i].world,
            Marker::Port(i) => PORTS[i].world,
        }
    }

    /// Whether it is drawn (and answers the pointer) at a zoom of `scale`,
    /// world units a window pixel: out past `OTHERS_FROM` the guide's camps
    /// and the coaches alone, so that the map's 150 other camps do not crowd
    /// it; in from there every one.
    pub fn shown_at(self, scale: f32) -> bool {
        match self {
            Marker::Camp(i) => CAMPS[i].guide || scale <= OTHERS_FROM,
            Marker::Coach(_) | Marker::Port(_) => true,
        }
    }

    /// The card: its lines and their colours, the title first (wrapped when
    /// drawn, `wrap`).
    pub fn card(self) -> Vec<(String, [f32; 4])> {
        let list = |v: &[&str]| v.join(", ");
        let mut out = Vec::new();
        match self {
            Marker::Camp(i) => {
                let c = &CAMPS[i];
                out.push((c.name.to_string(), TITLE));
                // where it is, when that says more than its name ("Undead":
                // Northern Ro's)
                let words = |s: &str| -> Vec<String> {
                    s.to_lowercase().split(|ch: char| !ch.is_alphanumeric() && ch != '\'').filter(|w| !w.is_empty() && !["the", "and", "of"].contains(w)).map(str::to_string).collect()
                };
                let named = words(c.name);
                if words(c.place).iter().any(|w| !named.contains(w)) {
                    let mut place = c.place.chars();
                    let first = place.next().map(|ch| ch.to_uppercase().collect::<String>()).unwrap_or_default();
                    out.push((first + place.as_str(), TEXT));
                }
                let what = if c.guide { "XP camp" } else { "Camp" };
                out.push((
                    match c.levels {
                        (lo, hi) if lo == hi => format!("{what}, level {lo}"),
                        (lo, hi) => format!("{what}, levels {lo}-{hi}"),
                    },
                    TEXT,
                ));
                if !c.note.is_empty() {
                    out.push((c.note.to_string(), TEXT));
                }
                if !c.rare.is_empty() {
                    out.push((format!("Rare: {}", list(c.rare)), RARE));
                }
                if !c.own.is_empty() {
                    out.push((format!("Their drops: {}", list(c.own)), RARE));
                }
                if !c.drops.is_empty() {
                    out.push((format!("Drops ({} table): {}", c.table, list(c.drops)), DROPS));
                }
            }
            Marker::Coach(i) => {
                let c = &COACHES[i];
                if c.town.is_empty() {
                    out.push((c.coachman.to_string(), TITLE));
                    out.push(("A coach on no route of the coach map".to_string(), TEXT));
                } else {
                    out.push((format!("Coach: {}", c.town), TITLE));
                    out.push((c.coachman.to_string(), TEXT));
                    out.push((lang::fill("To {}", &[&list(c.to)]), DROPS));
                }
                for p in ports::beside(i) {
                    out.extend(p.lines().into_iter().map(|l| (format!("Port here, {l}"), TEXT)));
                }
            }
            Marker::Port(i) => {
                out.push((format!("Port: {}", PORTS[i].place), TITLE));
                out.extend(PORTS[i].lines().into_iter().map(|l| (l, TEXT)));
            }
        }
        out
    }
}

/// Whether marker `m` is a camp whose levels hold creature level `level` (the
/// camp level filter, Heirloom petition 3889).
pub fn fits(m: Marker, level: u8) -> bool {
    matches!(m, Marker::Camp(i) if (CAMPS[i].levels.0..=CAMPS[i].levels.1).contains(&level))
}

/// The camp level filter's ring round a camp that fits, and how faded a
/// camp that does not is drawn.
pub const LIT: [f32; 4] = [1.0, 0.9, 0.2, 1.0];
pub const FADED: f32 = 0.3;

/// Every marker of world `world`: the coaches, the ports (but one beside a
/// coach, on its card: `ports`), then the camps (drawn in that order, so a
/// camp's badge is over a coach's horseshoe).
pub fn of_world(world: i32) -> impl Iterator<Item = Marker> {
    let coaches = (0..COACHES.len()).filter(move |&i| COACHES[i].world == world).map(Marker::Coach);
    let camps = (0..CAMPS.len()).filter(move |&i| CAMPS[i].world == world).map(Marker::Camp);
    let ports = (0..PORTS.len()).filter(move |&i| PORTS[i].world == world && PORTS[i].coach().is_none()).map(Marker::Port);
    coaches.chain(ports).chain(camps)
}

/// The coach routes of world `world`.
pub fn routes_of(world: i32) -> impl Iterator<Item = &'static Route> {
    ROUTES.iter().filter(move |r| r.world == world)
}

/// The towns of world `world` with their indices, the biggest first.
pub fn towns_of(world: i32) -> impl Iterator<Item = (usize, &'static Town)> {
    TOWNS.iter().enumerate().filter(move |(_, t)| t.world == world)
}

/// Whether the map's own name `area` names town `town` (Hazinak (Good) is
/// Hazinak's), case aside.
pub fn same_name(area: &str, town: &str) -> bool {
    let base = town.split(" (").next().unwrap_or(town);
    area.eq_ignore_ascii_case(town) || area.eq_ignore_ascii_case(base)
}

/// The colour the map's own name `area` takes in world `world` (Town Names
/// on) when it names a town: the town's side's, so a town the map names itself
/// in close keeps its colour (petition 7288). None when it names no town, or
/// towns of different sides (the two Hazinaks), which keep their own labels.
pub fn area_color(world: i32, area: &str) -> Option<[f32; 4]> {
    let mut sides = towns_of(world).filter(|(_, t)| same_name(area, t.name)).map(|(_, t)| t.side);
    let side = sides.next()?;
    sides.all(|s| s == side).then(|| side_color(side))
}

/// A town name's colour, by its side.
fn side_color(side: Side) -> [f32; 4] {
    match side {
        Side::Good => GOOD,
        Side::Evil => EVIL,
        Side::Neutral => NEUTRAL,
    }
}

/// Segment `a`..`b` (window points) cut to `clip` (x0, y0, x1, y1) in
/// dashes `on` long with `off` between, counted from `a` so that they keep
/// their places on the ground as the map pans; one piece when `off` is 0.
pub fn dashes(a: [f32; 2], b: [f32; 2], clip: [f32; 4], on: f32, off: f32) -> Vec<([f32; 2], [f32; 2])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0].hypot(d[1]);
    if len < 1e-3 {
        return Vec::new();
    }
    // the part inside (Liang-Barsky)
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-d[0], a[0] - clip[0]), (d[0], clip[2] - a[0]), (-d[1], a[1] - clip[1]), (d[1], clip[3] - a[1])] {
        if p == 0.0 {
            if q < 0.0 {
                return Vec::new();
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    if t0 >= t1 {
        return Vec::new();
    }
    let at = |s: f32| [a[0] + d[0] * s / len, a[1] + d[1] * s / len];
    let (s0, s1) = (t0 * len, t1 * len);
    if off <= 0.0 {
        return vec![(at(s0), at(s1))];
    }
    let period = on + off;
    let mut out = Vec::new();
    let mut s = (s0 / period).floor() * period;
    while s < s1 {
        let (from, to) = (s.max(s0), (s + on).min(s1));
        if from < to {
            out.push((at(from), at(to)));
        }
        s += period;
    }
    out
}

/// How big the towns' names are drawn at a zoom of `scale` (world units a
/// window pixel): the map's own names' size in close (to 2), two thirds of
/// it with a whole world in view (30 and out).
pub fn name_scale(scale: f32) -> f32 {
    let t = ((scale / 2.0).max(1.0).log2() / 15f32.log2()).min(1.0);
    1.0 - 0.35 * t
}

/// Where the towns' names go: each candidate (its index, its frame point,
/// its plate's size) above its point by `gap`, else below it, in the
/// candidates' order (the biggest town's first); one that would cross an
/// obstacle (the player's arrow, the chrome, the map's own names) or a name
/// placed already, or leave `bounds` (the window), either way is left out.
pub fn place_names(cands: &[(usize, [f32; 2], [f32; 2])], gap: f32, obstacles: &[[f32; 4]], bounds: [f32; 4]) -> Vec<(usize, [f32; 4])> {
    let cross = |a: &[f32; 4], b: &[f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let mut placed: Vec<(usize, [f32; 4])> = Vec::new();
    for &(i, p, [w, h]) in cands {
        let x0 = p[0] - w / 2.0;
        let above = [x0, p[1] - gap - h, x0 + w, p[1] - gap];
        let below = [x0, p[1] + gap, x0 + w, p[1] + gap + h];
        let inside = |r: &[f32; 4]| r[0] >= bounds[0] && r[1] >= bounds[1] && r[2] <= bounds[2] && r[3] <= bounds[3];
        let free = |r: &[f32; 4]| inside(r) && !obstacles.iter().any(|o| cross(r, o)) && !placed.iter().any(|(_, q)| cross(r, q));
        if let Some(r) = [above, below].into_iter().find(|r| free(r)) {
            placed.push((i, r));
        }
    }
    placed
}

/// The marker under window pixel `s` of view `v` in a `size` window, of world
/// `world`: the nearest drawn at the view's zoom (`Marker::shown_at`) within
/// reach of its middle (`view::marker_reach`, a finger's miss more), none
/// when none is.
pub fn under(world: i32, v: View, size: (u32, u32), s: [f32; 2], finger: bool) -> Option<Marker> {
    let reach = view::marker_reach(size, finger);
    of_world(world)
        .filter(|m| m.shown_at(v.scale))
        .map(|m| {
            let p = v.to_window(size, m.at());
            (m, (p[0] - s[0]).hypot(p[1] - s[1]))
        })
        .filter(|&(_, d)| d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(m, _)| m)
}

/// `text` broken at its spaces into lines no wider than `most` (the raster's
/// widths, frame pixels); a word wider than that alone on its line.
pub fn wrap(r: &dyn vi::ui::Raster, text: &str, most: i32) -> Vec<String> {
    let width = |s: &str| r.string_width(&vi::ui::wide(s));
    if let Some(rows) = crate::language::wrap(text, most, width) {
        return rows;
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && width(&next) > most {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        } else {
            line = next;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The stable's horseshoe: wanted, asked of the cache, read off the disc, on
/// the GPU (`Map::find_icon`).
#[derive(Default)]
pub struct Icon {
    /// the cache it is kept in (`store::open("icons")`), once asked
    pub store: Option<Box<dyn super::store::Store>>,
    /// the cache answered (with it or without)
    pub answered: bool,
    /// its zone asked of the map's builder (`Builder::peek`), once
    pub peeked: bool,
    /// RGBA, top row first, 64 across
    pub image: Option<(u32, u32, Vec<u8>)>,
    /// its texture on the map's layer (`Ui::add_texture`), made again with
    /// the layer
    pub tex: Option<usize>,
}

impl Icon {
    /// The horseshoe taken off the disc (a library's file holding it, or a
    /// zone the builder read), kept in the cache for the next time.
    pub fn take(&mut self, im: &esf::Image, how: &str) {
        if self.image.is_some() {
            return;
        }
        self.image = Some((im.width, im.height, im.rgba.clone()));
        crate::say(&format!("map: the stable sign's horseshoe ({}x{}) {how}", im.width, im.height));
        if let (Some(s), Some(png)) = (self.store.as_mut(), encode_png(im.width, im.height, &im.rgba)) {
            s.put(ICON_FILE, png);
        }
    }

    /// The cache's answer for `ICON_FILE`: the picture, when it is a PNG of
    /// the right shape.
    pub fn cached(&mut self, bytes: Option<Vec<u8>>) {
        self.answered = true;
        let Some(b) = bytes else { return };
        match decode_png(&b) {
            Some(im) if self.image.is_none() => {
                crate::say(&format!("map: the stable sign's horseshoe from the cache ({}x{})", im.0, im.1));
                self.image = Some(im);
            }
            Some(_) => {}
            None => crate::say("map: the horseshoe kept in the cache would not read; read off the disc again"),
        }
    }
}

// ---- drawing (frame points, over the map's picture) ----

use render::ui::{Quad, Ui};
use vi::ui::Raster as _;

/// Outlines, the stand-in horseshoe's board and its iron.
const OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
const BOARD: [f32; 4] = [0.42, 0.42, 0.4, 1.0];
const BRONZE: [f32; 4] = [0.86, 0.52, 0.2, 1.0];
/// The routes: pale gold, dashed, on a soft shadow; a hovered coach's whole
/// and brighter.
const ROUTE: [f32; 4] = [0.98, 0.9, 0.62, 0.8];
const ROUTE_LIT: [f32; 4] = [1.0, 0.84, 0.32, 1.0];
const ROUTE_SHADE: [f32; 4] = [0.0, 0.0, 0.0, 0.45];
/// The towns' names by side, on a dark plate.
const GOOD: [f32; 4] = [0.74, 0.87, 1.0, 1.0];
const EVIL: [f32; 4] = [1.0, 0.68, 0.6, 1.0];
const NEUTRAL: [f32; 4] = [1.0, 0.95, 0.82, 1.0];
const PLATE: [f32; 4] = [0.02, 0.03, 0.05, 0.6];
/// The card's backing (under the game's panel art, which a library without
/// SUPPORT's atlas, `mapshot`'s, lacks) and its widest line, frame pixels.
const CARD_BACK: [f32; 4] = [0.05, 0.06, 0.08, 0.9];
const CARD_WIDTH: i32 = 290;
/// How far in the map's camp names show, and how far out the markers are
/// drawn small (a red mark, a smaller horseshoe) so a whole world's do not
/// crowd it: world units a window pixel.
pub const NAMES_FROM: f32 = 2.0;
pub const COMPACT_FROM: f32 = 12.0;
/// How far in the map's other camps (not the guide's) are drawn: their badges
/// overlap one another past it (at 11, a dozen of Tunaria's pairs), so there
/// only the guide's camps and the coaches are, as before they came.
pub const OTHERS_FROM: f32 = 8.0;

fn fill(ui: &mut Ui, white: usize, pos: [[f32; 2]; 4], color: [f32; 4]) {
    ui.push(Quad { tex: white, blend: 3, pos, uv: [[0.5, 0.5]; 4], color, clip: None });
}

fn rect(ui: &mut Ui, white: usize, r: [f32; 4], color: [f32; 4]) {
    fill(ui, white, [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]], color);
}

/// A line from `a` to `b` (frame points), `half` of its width each side.
fn segment(ui: &mut Ui, white: usize, a: [f32; 2], b: [f32; 2], half: f32, color: [f32; 4]) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0].hypot(d[1]).max(1e-6);
    let n = [-d[1] / l * half, d[0] / l * half];
    fill(ui, white, [[a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]], [b[0] - n[0], b[1] - n[1]], [a[0] - n[0], a[1] - n[1]]], color);
}

/// The routes' pieces (frame points, and whether each is the hovered
/// coach's), `half` their width each side and `o` their shadow's more: the
/// shadows first, so none falls on a piece beside it.
pub fn draw_routes(ui: &mut Ui, white: usize, pieces: &[([f32; 2], [f32; 2], bool)], half: f32, o: f32) {
    let grow = |a: [f32; 2], b: [f32; 2], by: f32| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = d[0].hypot(d[1]).max(1e-6);
        let e = [d[0] / l * by, d[1] / l * by];
        ([a[0] - e[0], a[1] - e[1]], [b[0] + e[0], b[1] + e[1]])
    };
    for &(a, b, lit) in pieces {
        let (a, b) = grow(a, b, o);
        segment(ui, white, a, b, if lit { half * 1.4 } else { half } + o, ROUTE_SHADE);
    }
    for &(a, b, lit) in pieces {
        segment(ui, white, a, b, if lit { half * 1.4 } else { half }, if lit { ROUTE_LIT } else { ROUTE });
    }
}

/// The towns' names where `place_names` put them (frame rects), in font
/// `font` scaled `t`, `pad` frame pixels inside their plates.
pub fn draw_towns(ui: &mut Ui, white: usize, font: usize, placed: &[(usize, [f32; 4])], t: f32, pad: [f32; 2]) {
    for &(_, r) in placed {
        rect(ui, white, r, PLATE);
    }
    for &(i, r) in placed {
        let town = &TOWNS[i];
        ui.text_scaled(font, r[0] + pad[0], r[1] + pad[1], t, side_color(town.side), &vi::ui::wide(town.name));
    }
}

/// A coach at frame point `p`, `r` frame pixels from its middle to an edge
/// and `o` its outline: the stable sign off the disc (`icon`, the layer's
/// texture), else ours, a bronze horseshoe on a grey board, open at the foot
/// as the sign's is.
pub fn draw_horseshoe(ui: &mut Ui, white: usize, icon: Option<usize>, p: [f32; 2], r: f32, o: f32) {
    rect(ui, white, [p[0] - r - o, p[1] - r - o, p[0] + r + o, p[1] + r + o], OUTLINE);
    if let Some(t) = icon {
        let pos = [[p[0] - r, p[1] - r], [p[0] + r, p[1] - r], [p[0] + r, p[1] + r], [p[0] - r, p[1] + r]];
        ui.push(Quad { tex: t, blend: 3, pos, uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], color: [1.0; 4], clip: None });
        return;
    }
    rect(ui, white, [p[0] - r, p[1] - r, p[0] + r, p[1] + r], BOARD);
    for (half, color) in [(0.2 * r, OUTLINE), (0.12 * r, BRONZE)] {
        for (a, b) in horseshoe_arc() {
            let at = |t: f32, rr: f32| [p[0] + rr * t.cos(), p[1] + rr * t.sin()];
            let (inner, outer) = (0.55 * r - half, 0.55 * r + half);
            fill(ui, white, [at(a, inner), at(a, outer), at(b, outer), at(b, inner)], color);
        }
    }
}

/// The stand-in horseshoe's arc in pieces (radians, the window's y down):
/// from the foot's left round over the top to its right, 270 degrees.
fn horseshoe_arc() -> impl Iterator<Item = (f32, f32)> {
    let (from, to, n) = (135f32.to_radians(), 405f32.to_radians(), 9);
    (0..n).map(move |i| (from + (to - from) * i as f32 / n as f32, from + (to - from) * (i + 1) as f32 / n as f32))
}

/// The camps' badges at their frame points: "XP" in gold on red, outlined,
/// the size of the map's names (the font `font`: its height and index on
/// the layer), an other camp's darker (`BADGE_OTHER`), and each camp's name
/// under it once the map is in close (`scale`, world units a window pixel,
/// below `NAMES_FROM`). With the camp level filter (`level`, petition 3889)
/// a camp that fits is ringed in gold (`LIT`) and named at any zoom in close
/// enough for letters, one that does not faded (`FADED`), drawn first so the
/// lit ones are over it.
#[allow(clippy::too_many_arguments)]
pub fn draw_badges(ui: &mut Ui, assets: &crate::ui::UiAssets, vui: &vi::ui::Vui, white: usize, font: Option<(f32, usize)>, camps: &[(Marker, [f32; 2])], scale: f32, level: Option<u8>) {
    let label = vi::ui::wide("XP");
    let (h, tw) = font.map_or((14.0, 20.0), |(h, fo)| (h, ui.fonts[fo].string_width(&label) as f32));
    let lit = |m: Marker| level.is_some_and(|n| fits(m, n));
    let mut camps = camps.to_vec();
    camps.sort_by_key(|&(m, _)| lit(m));
    let look = |m: Marker| {
        let (fill, text) = badge(m);
        if level.is_some() && !lit(m) { (fade(fill), fade(text)) } else { (fill, text) }
    };
    if scale > COMPACT_FROM {
        // far out: a small red mark each, no letters
        for &(m, p) in &camps {
            if lit(m) {
                rect(ui, white, [p[0] - 7.0, p[1] - 7.0, p[0] + 7.0, p[1] + 7.0], LIT);
            }
            rect(ui, white, [p[0] - 4.5, p[1] - 4.5, p[0] + 4.5, p[1] + 4.5], if level.is_some() && !lit(m) { fade(OUTLINE) } else { OUTLINE });
            rect(ui, white, [p[0] - 3.5, p[1] - 3.5, p[0] + 3.5, p[1] + 3.5], look(m).0);
        }
        return;
    }
    let (hw, hh) = (tw / 2.0 + 4.0, h / 2.0);
    for &(m, p) in &camps {
        if lit(m) {
            rect(ui, white, [p[0] - hw - 4.0, p[1] - hh - 4.0, p[0] + hw + 4.0, p[1] + hh + 4.0], LIT);
        }
        rect(ui, white, [p[0] - hw - 1.5, p[1] - hh - 1.5, p[0] + hw + 1.5, p[1] + hh + 1.5], if level.is_some() && !lit(m) { fade(OUTLINE) } else { OUTLINE });
        rect(ui, white, [p[0] - hw, p[1] - hh, p[0] + hw, p[1] + hh], look(m).0);
    }
    let mut r = assets.raster(ui);
    for &(m, p) in &camps {
        vui.draw_centered_string_ex(&mut r, &label, p[0].round() as i32, p[1].round() as i32, look(m).1, 0, false);
        if let (true, Marker::Camp(i)) = (scale < NAMES_FROM || lit(m), m) {
            vui.draw_centered_string_ex(&mut r, &vi::ui::wide(CAMPS[i].name), p[0].round() as i32, (p[1] + hh + h * 0.75 + if lit(m) { 3.0 } else { 0.0 }).round() as i32, if lit(m) { LIT } else { super::chrome::NAME }, 0, true);
        }
    }
}

/// The ports' badges at their frame points (`ports`): "W", "D" or "WD" on
/// their class's colour, the camps' badges' height; far out a small mark of
/// the colour, as a camp's.
pub fn draw_ports(ui: &mut Ui, assets: &crate::ui::UiAssets, vui: &vi::ui::Vui, white: usize, font: Option<(f32, usize)>, marks: &[(Marker, [f32; 2])], scale: f32) {
    let ports: Vec<(&ports::Port, [f32; 2])> = marks.iter().filter_map(|&(m, p)| if let Marker::Port(i) = m { Some((&PORTS[i], p)) } else { None }).collect();
    let far = scale > COMPACT_FROM;
    for (port, p) in &ports {
        let (hw, hh, o) = match font {
            _ if far => (3.5, 3.5, 1.0),
            Some((h, fo)) => (ui.fonts[fo].string_width(&vi::ui::wide(port.letters())) as f32 / 2.0 + 4.0, h / 2.0, 1.5),
            None => (12.0, 7.0, 1.5),
        };
        rect(ui, white, [p[0] - hw - o, p[1] - hh - o, p[0] + hw + o, p[1] + hh + o], OUTLINE);
        rect(ui, white, [p[0] - hw, p[1] - hh, p[0] + hw, p[1] + hh], port.fill());
    }
    if far {
        return;
    }
    let mut r = assets.raster(ui);
    for (port, p) in &ports {
        vui.draw_centered_string_ex(&mut r, &vi::ui::wide(port.letters()), p[0].round() as i32, p[1].round() as i32, ports::LETTERS, 0, false);
    }
}

/// A colour faded for a camp the level filter leaves out.
fn fade(c: [f32; 4]) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * FADED]
}

/// A camp's badge's fill and letters: the guide's red and gold, an other
/// camp's darker.
fn badge(m: Marker) -> ([f32; 4], [f32; 4]) {
    match m {
        Marker::Camp(i) if !CAMPS[i].guide => (BADGE_OTHER, BADGE_OTHER_TEXT),
        _ => (BADGE, BADGE_TEXT),
    }
}

/// Marker `m`'s card beside its frame point `p`, kept inside the window's
/// frame corners `win`: its lines wrapped to `CARD_WIDTH` on a dark backing
/// under the game's panel (VIWndGoto's, as the map's chrome has it).
pub fn draw_card(ui: &mut Ui, assets: &crate::ui::UiAssets, vui: &vi::ui::Vui, white: usize, m: Marker, p: [f32; 2], win: [[f32; 2]; 2]) {
    draw_lines_card(ui, assets, vui, white, m.card(), p, win);
}

/// A card of `card`'s lines (a marker's, a quest mark's: `quests::card`)
/// beside frame point `p`, as `draw_card` draws a marker's.
pub fn draw_lines_card(ui: &mut Ui, assets: &crate::ui::UiAssets, vui: &vi::ui::Vui, white: usize, card: Vec<(String, [f32; 4])>, p: [f32; 2], win: [[f32; 2]; 2]) {
    let (lines, line, width) = {
        let r = assets.raster(ui);
        let mut lines: Vec<(String, [f32; 4])> = Vec::new();
        for (text, color) in card {
            lines.extend(wrap(&r, &text, CARD_WIDTH).into_iter().map(|l| (l, color)));
        }
        let width = lines.iter().map(|(l, _)| lang::plain(|| r.string_width(&vi::ui::wide(l)))).max().unwrap_or(0);
        (lines, r.point_size() + 3, width)
    };
    // clear of the marker (an XP badge's half width and more)
    let (pad, gap, edge) = (8.0, 26.0, 8.0);
    let (w, h) = (width as f32 + pad * 2.0, lines.len() as f32 * line as f32 + pad * 2.0 - 3.0);
    // right of the marker, else left of it; down from its middle, held inside
    let mut x = p[0] + gap;
    if x + w > win[1][0] - edge {
        x = p[0] - gap - w;
    }
    let x = x.clamp(win[0][0] + edge, (win[1][0] - edge - w).max(win[0][0] + edge));
    let y = (p[1] - h / 2.0).clamp(win[0][1] + edge, (win[1][1] - edge - h).max(win[0][1] + edge));
    rect(ui, white, [x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0], OUTLINE);
    rect(ui, white, [x, y, x + w, y + h], CARD_BACK);
    let mut r = assets.raster(ui);
    vui.stretch_blit_ex(&mut r, 61, [x.round() as i32, y.round() as i32], [w.round() as i32, h.round() as i32], 3, 0.75);
    for (k, (text, color)) in lines.iter().enumerate() {
        let at = [(x + pad).round() as i32, (y + pad + (k as i32 * line) as f32).round() as i32];
        lang::plain(|| vui.draw_string_ex(&mut r, &vi::ui::wide(text), at[0], at[1], *color, true));
    }
}

fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().ok()?.write_image_data(rgba).ok()?;
    }
    Some(out)
}

fn decode_png(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut r = png::Decoder::new(std::io::Cursor::new(b)).read_info().ok()?;
    let mut px = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut px).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight || info.width == 0 || info.width > 256 || info.height == 0 || info.height > 256 {
        return None;
    }
    px.truncate(info.buffer_size());
    Some((info.width, info.height, px))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Petition 3889: the camp level filter takes a camp whose levels hold the
    /// level, at its ends too, and no coach. The control: a level outside
    /// every camp's of the world takes none.
    #[test]
    fn the_camp_level_filter_takes_the_camps_whose_levels_hold_it() {
        let camp = (0..CAMPS.len()).find(|&i| CAMPS[i].levels == (41, 45)).map(Marker::Camp).expect("a camp of 41-45");
        assert!(fits(camp, 41) && fits(camp, 44) && fits(camp, 45));
        assert!(!fits(camp, 40) && !fits(camp, 46));
        assert!(!fits(Marker::Coach(0), 44), "a coach is no camp");
        let lit = |n: u8| of_world(0).filter(|&m| fits(m, n)).count();
        assert!(lit(20) > 0 && lit(20) < of_world(0).filter(|m| matches!(m, Marker::Camp(_))).count(), "some of Tunaria's camps, not all");
        assert_eq!(lit(crate::map::LEVEL_MAX), of_world(0).filter(|&m| matches!(m, Marker::Camp(i) if CAMPS[i].levels.1 >= crate::map::LEVEL_MAX)).count());
    }

    /// The towns are where the coach menus put them, each name once in its
    /// world, the biggest first (Qeynos before Kerplunk Outpost); Oggok is
    /// Rathe's (Frontiers' Tunaria has no zone where the sheet puts it), at
    /// Coachman Dilga; Odus's three by its fit, on Odus's ground. The routes
    /// join each pair once, end at the coach where the town has one (Freeport
    /// at Ronks) else at the town (Kerplunk Outpost), and every route a
    /// Tunaria coach's card names is drawn; the control: Oggok's, out of
    /// Rathe into Tunaria, is not.
    #[test]
    fn the_towns_and_routes_are_where_they_belong() {
        let town = |n: &str| TOWNS.iter().find(|t| t.name == n).unwrap_or_else(|| panic!("{n}"));
        assert_eq!((town("Freeport").world, town("Freeport").at, town("Freeport").side), (0, [25270.0, 15710.0], Side::Neutral));
        assert_eq!((town("Neriak").side, town("Fort Seriak").side, town("Klik'Anon").side), (Side::Evil, Side::Evil, Side::Neutral));
        let dilga = COACHES.iter().find(|c| c.coachman == "Coachman Dilga").unwrap();
        assert_eq!((town("Oggok").world, town("Oggok").at), (1, dilga.at));
        for n in ["Arcadin", "East Plateau", "Stone of Morathals (Good)", "Stone of Morathals (Evil)"] {
            let t = town(n);
            assert!(t.world == 2 && (0.0..16000.0).contains(&t.at[0]) && (0.0..16000.0).contains(&t.at[1]), "{n} on Odus: {t:?}");
        }
        for (i, a) in TOWNS.iter().enumerate() {
            assert!(!TOWNS[..i].iter().any(|b| b.name == a.name), "{} once", a.name);
            if a.world == 0 {
                assert!((0.0..26000.0).contains(&a.at[0]) && (0.0..34000.0).contains(&a.at[1]), "{} in Tunaria's grid", a.name);
            }
        }
        let rank = |n: &str| TOWNS.iter().position(|t| t.name == n).unwrap();
        assert!(rank("Qeynos") < rank("Freeport") && rank("Freeport") < rank("Kerplunk Outpost"), "the biggest first");
        for (i, r) in ROUTES.iter().enumerate() {
            assert!(r.from < r.to, "{r:?} in order");
            assert!(!ROUTES[..i].iter().any(|q| (q.from, q.to) == (r.from, r.to)), "{r:?} once");
            for (n, at) in [(r.from, r.a), (r.to, r.b)] {
                let want = COACHES.iter().find(|c| c.town == n && c.world == r.world).map_or_else(|| town(n).at, |c| c.at);
                assert_eq!(at, want, "{r:?}: {n} at its coach, else the town");
            }
        }
        let route = |a: &str, b: &str| ROUTES.iter().find(|r| (r.from, r.to) == (a.min(b), a.max(b)));
        let ronks = COACHES.iter().find(|c| c.coachman == "Coachman Ronks").unwrap();
        assert_eq!(route("Freeport", "Neriak").map(|r| r.a), Some(ronks.at));
        let saca = COACHES.iter().find(|c| c.coachman == "Coachman Saca").unwrap();
        assert_eq!(saca.town, "Kerplunk Outpost", "the outpost has its coach");
        assert_eq!(route("Grobb", "Kerplunk Outpost").map(|r| r.b), Some(saca.at));
        for c in COACHES.iter().filter(|c| c.world == 0) {
            // Oggok is in the Rathe: Saca runs there, but no line is drawn across worlds
            for t in c.to.iter().filter(|t| **t != "Oggok") {
                assert!(route(c.town, t).is_some(), "{} to {t}: its card's route drawn", c.town);
            }
        }
        assert!(route("Dark Solace", "Oggok").is_none(), "the control: Oggok's are out of Rathe");
        assert_eq!(routes_of(0).filter(|r| r.of(Some(Marker::Coach(COACHES.iter().position(|c| c.coachman == "Coachman Ronks").unwrap())))).count(), 4, "Ronks's four");
        assert_eq!(routes_of(0).filter(|r| r.of(Some(Marker::Camp(0)))).count(), 0, "a camp has none");
    }

    /// A route's dashes lie inside the window on its line, `on` long and
    /// `on + off` apart, counted from its start, so that panning the map
    /// carries them with the ground; lit, one piece. The controls: a route
    /// wholly outside has none, and one along the window's edge outside too.
    #[test]
    fn a_route_is_dashed_inside_the_window() {
        let clip = [0.0, 0.0, 200.0, 100.0];
        let d = dashes([-100.0, 50.0], [300.0, 50.0], clip, 8.0, 4.0);
        assert!(!d.is_empty());
        for (a, b) in &d {
            assert!(a[1] == 50.0 && b[1] == 50.0 && a[0] >= 0.0 && b[0] <= 200.0 && b[0] - a[0] <= 8.0 + 1e-3, "{a:?} {b:?}");
            assert!(((a[0] + 100.0) % 12.0).min(12.0 - (a[0] + 100.0) % 12.0) < 1e-3 || a[0] == 0.0, "from the start: {a:?}");
        }
        let total: f32 = d.iter().map(|(a, b)| b[0] - a[0]).sum();
        assert!((total - 200.0 * 8.0 / 12.0).abs() <= 8.0, "two thirds of it: {total}");
        let panned = dashes([-95.0, 50.0], [305.0, 50.0], clip, 8.0, 4.0);
        assert!(panned.iter().all(|(a, b)| d.iter().any(|(c, e)| (a[0] - c[0] - 5.0).abs() < 1e-3 || (b[0] - e[0] - 5.0).abs() < 1e-3 || a[0] == 0.0 || b[0] == 200.0)), "carried 5 along");
        assert_eq!(dashes([-100.0, 50.0], [300.0, 50.0], clip, 8.0, 0.0), vec![([0.0, 50.0], [200.0, 50.0])], "lit: whole");
        assert!(dashes([-100.0, 150.0], [300.0, 150.0], clip, 8.0, 4.0).is_empty(), "the control: below the window");
        assert!(dashes([250.0, -10.0], [250.0, 90.0], clip, 8.0, 4.0).is_empty(), "the control: right of it");
    }

    /// The map's own name of a town takes the town's side's colour, case
    /// aside (petition 7288); two towns of different sides (the Hazinaks),
    /// another world's town and no town at all keep the map's.
    #[test]
    fn a_town_the_map_names_keeps_its_colour() {
        assert_eq!(area_color(0, "qeynos"), Some(GOOD));
        assert_eq!(area_color(0, "Neriak"), Some(EVIL));
        assert_eq!(area_color(0, "Freeport"), Some(NEUTRAL));
        assert_eq!(area_color(0, "Hazinak"), None, "its two towns differ");
        assert_eq!(area_color(2, "Neriak"), None, "another world's");
        assert_eq!(area_color(0, "Nowhere"), None);
    }

    /// A town's name goes above its place, else below; the second at one
    /// place takes the other side, a third none (the bigger towns' first);
    /// the player's arrow above a place sends its name below, and one both
    /// ways leaves it out. The control: with nothing there, above.
    #[test]
    fn a_town_name_gives_way() {
        let bounds = [0.0, 0.0, 640.0, 448.0];
        let c = |i| (i, [320.0, 200.0], [60.0, 14.0]);
        let above = [290.0, 176.0, 350.0, 190.0];
        let below = [290.0, 210.0, 350.0, 224.0];
        assert_eq!(place_names(&[c(0)], 10.0, &[], bounds), vec![(0, above)], "the control: above");
        assert_eq!(place_names(&[c(0), c(1), c(2)], 10.0, &[], bounds), vec![(0, above), (1, below)], "crowded: the first two");
        let arrow = [312.0, 180.0, 328.0, 196.0];
        assert_eq!(place_names(&[c(0)], 10.0, &[arrow], bounds), vec![(0, below)], "clear of the arrow");
        assert_eq!(place_names(&[c(0)], 10.0, &[arrow, [312.0, 205.0, 328.0, 215.0]], bounds), vec![], "no room");
        assert_eq!(place_names(&[(0, [-200.0, 200.0], [60.0, 14.0])], 10.0, &[], bounds), vec![], "off the window");
        assert_eq!(place_names(&[(0, [320.0, 12.0], [60.0, 14.0])], 10.0, &[], bounds), vec![(0, [290.0, 22.0, 350.0, 36.0])], "at the top: below, not cut");
        assert!(name_scale(1.0) == 1.0 && name_scale(2.0) == 1.0 && (name_scale(30.0) - 0.65).abs() < 1e-4 && name_scale(8.0) < name_scale(4.0));
        assert!(same_name("Hazinak", "Hazinak (Good)") && same_name("freeport", "Freeport") && !same_name("Freeport Gate", "Freeport"));
    }

    /// Every marker is in its world and on its ground: Tunaria's inside its
    /// zones' grid (2,000 x 34,000), each camp's levels in order, each coach
    /// with a town and a route (Rathe's Coachman Dilga Oggok's), and every coach's town on
    /// another's route (the network is whole). The control: a coach of
    /// Tunaria put at Odus's places would be outside the grid.
    #[test]
    fn the_markers_lie_in_their_worlds() {
        let grid = |p: [f32; 2]| (2000.0..28000.0).contains(&p[0]) && (0.0..34000.0).contains(&p[1]);
        for c in CAMPS.iter() {
            assert!([0, 1, 2].contains(&c.world), "{}", c.name);
            assert!(c.levels.0 >= 1 && c.levels.0 <= c.levels.1 && c.levels.1 <= 70, "{}: {:?}", c.name, c.levels);
            if c.world == 0 {
                assert!(grid(c.at), "{} at {:?}", c.name, c.at);
            }
            assert_eq!(!c.note.is_empty(), c.guide, "{}: the guide's camps carry a note, the map's others none", c.name);
        }
        let towns: Vec<&str> = COACHES.iter().map(|c| c.town).filter(|t| !t.is_empty()).collect();
        for c in COACHES.iter() {
            match c.world {
                0 => {
                    assert!(grid(c.at), "{} at {:?}", c.coachman, c.at);
                    assert!(!c.town.is_empty() && !c.to.is_empty(), "{}", c.coachman);
                }
                1 => assert_eq!((c.coachman, c.town, c.to), ("Coachman Dilga", "Oggok", &["Dark Solace", "Kerplunk Outpost"][..]), "Rathe's one coach, Oggok's"),
                w => panic!("{} in world {w}", c.coachman),
            }
            for t in c.to {
                assert!(towns.contains(t), "{} runs to {t}, a town with no coachman here", c.coachman);
            }
        }
        let odus = CAMPS.iter().find(|c| c.world == 2).unwrap().at;
        assert!(!grid([odus[0] - 20000.0, odus[1] + 40000.0]), "the control: off the grid");
        assert_eq!(of_world(0).filter(|m| matches!(m, Marker::Coach(_))).count(), 31);
        // the Rathe: Dilga, the Cyclops Fortress hobgoblins and the server's census camps there (its gen_camp_teles.py CENSUS_CAMPS)
        assert_eq!(of_world(1).filter(|m| matches!(m, Marker::Coach(_))).count(), 1, "Dilga, the Rathe's one coach");
        assert!(of_world(1).filter(|m| matches!(m, Marker::Camp(_))).count() > 10, "the Rathe's camps");
        assert!(of_world(1).any(|m| matches!(m, Marker::Camp(i) if CAMPS[i].name == "Hobgoblins (Cyclops Fortress)" && CAMPS[i].levels == (46, 50))));
        // the FAQ's camps (go-eqoa-server's faq_camps_20261114.py), and its re-levelled camps at their creatures' levels in
        // the FAQ's box (Cracktooth's lone Biter Cracktooth, 30, left out)
        for (name, levels) in [("Frosteye Orcs (the excavation)", (54, 57)), ("Tae Ew Aggressors", (33, 37)), ("Desert Bandits", (60, 62)),
            ("Frogloks (Burial Mounds)", (60, 63)), ("Mossmouth Goblins", (33, 37)), ("Cracktooth Orcs", (21, 28)),
            ("Tae Ew (Brokenskull Rock)", (42, 47)), ("Gargoyle", (41, 50)), ("Tendora-Buki", (46, 50))]
        {
            assert!(CAMPS.iter().any(|c| c.name == name && c.levels == levels), "{name} {levels:?}");
        }
        assert!(!of_world(2).any(|m| matches!(m, Marker::Coach(_))), "Odus has camps and ports, no coach here");
    }

    /// A camp's levels are its creatures' on the server (tools/gen_map_markers.py reads them out of npcs), not the
    /// guide's range, and a lone boss above the camp is not its range (Overlord Xrag, 66). Live petition 5675: the Salt
    /// Mine's siloths were drawn 45-50, the guide's, while they stood at 39-41; the owner had them raised to the guide's
    /// (campguide_levels_20261127.py, raise only, 2026-11-27). The control: the DFC, whose guide (29-34) is under its
    /// creatures (none lowered), shows theirs; the guide's note is kept.
    #[test]
    fn a_camps_levels_are_its_creatures() {
        let camp = |name: &str| CAMPS.iter().find(|c| c.name == name && c.guide).unwrap();
        let siloths = camp("Siloths");
        assert_eq!(siloths.levels, (45, 50), "the siloths' levels on the server, raised to the guide's");
        assert_eq!(camp("Pariah of Xragg").levels, (60, 64), "his children's, Overlord Xrag's 66 left out");
        assert_eq!(camp("Deathfist Citadel (DFC)").levels, (31, 40), "the control: its creatures', not the guide's 29-34");
        // nor is one far under all the others (Live petition 7910: Sunnyvale's one villager of 20, drawn 20-32; Klick's
        // one pirate of 14)
        assert_eq!(camp("Pirates of Klick").levels, (31, 34));
        assert_eq!(camp("Slesher Gnoll Camp").levels, (15, 17));
        let sunnyvale = CAMPS.iter().find(|c| c.name == "Sunnyvale (Undead Village)").expect("under the name players know");
        assert_eq!((sunnyvale.levels, sunnyvale.place), ((24, 34), "Jared's Blight"), "its people, guards and pets; Darvar Manor's zone");
        assert!(siloths.note.contains("Valuable ring drops"), "the guide's note kept: {}", siloths.note);
    }

    /// Every camp's zone is the one the game itself names where it stands (the start menu's Location, `zones`, in the
    /// disc's words as the client spells them), not a neighbour's (Live petition 7910: Sunnyvale was "Alseop's Wall", and
    /// 55 more were off alike). Its card says it, unless its name does already. Needs `run/eqoa.iso`.
    #[test]
    fn a_camps_zone_is_the_games_own_there() {
        let sunnyvale = CAMPS.iter().position(|c| c.name == "Sunnyvale (Undead Village)").unwrap();
        assert_eq!(Marker::Camp(sunnyvale).card()[1].0, "Jared's Blight");
        let hama = CAMPS.iter().position(|c| c.name == "Hama Dryads (Abysmal Sea)").unwrap();
        assert!(Marker::Camp(hama).card()[1].0.starts_with("Camp, level"), "the control: its name says it");
        let Ok(mut iso) = iso::Iso::open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso")) else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let words = crate::spelling::words(&iso.read("WORDS.TXT").unwrap()).unwrap();
        for c in &CAMPS {
            let cell = |v: f32| (v / 2000.0) as i32 - 1;
            let zone = crate::zones::zone(c.world, cell(c.at[1]), cell(c.at[0])).unwrap_or(641);
            assert_eq!(c.place, words.get(i32::from(zone), 0), "{} at {:?} of world {}", c.name, c.at, c.world);
        }
    }

    /// Quintashi spawned at none of the Abysmal Sea's camps but his lair (Live petitions 5738-5740, jibrish
    /// 2026-11-30): the Kerran Priests', the Hama Dryads' and the south Kerrans' cards name no rare creature. The
    /// controls: his lair and the other camps EQOA-Data named him near still do.
    #[test]
    fn quintashi_is_rare_only_where_he_spawned() {
        let camp = |name: &str| CAMPS.iter().find(|c| c.name == name).unwrap();
        for name in ["Kerran Priests (Abysmal Sea)", "Hama Dryads (Abysmal Sea)", "Kerran (Abysmal Sea, south)"] {
            assert!(camp(name).rare.is_empty(), "{name}: {:?}", camp(name).rare);
        }
        assert_eq!(camp("Quintashi's Lair").rare, ["Quintashi"], "his lair");
        assert_eq!(camp("Kerran (Abysmal Sea, north)").rare, ["Quintashi"], "not asked about");
    }

    /// A camp's card: its name, its levels, the guide's note, its rare
    /// creatures and drops when it has them; a coach's: its town, coachman
    /// and route. The control: a camp with no rare creature has no Rare line.
    #[test]
    fn a_card_says_what_its_marker_is() {
        let dfc = CAMPS.iter().position(|c| c.name.starts_with("Deathfist Citadel")).unwrap();
        let card = Marker::Camp(dfc).card();
        assert_eq!(card[0].0, "Deathfist Citadel (DFC)");
        assert_eq!(card[1].0, "XP camp, levels 31-40", "its creatures' levels on the server, not the guide's 29-34");
        assert!(card[2].0.contains("best XP camps in the low 30s"), "{:?}", card[2]);
        assert!(card.iter().any(|l| l.0.starts_with("Drops (Desert table): ")), "{card:?}");
        assert!(!card.iter().any(|l| l.0.starts_with("Rare")), "the control: no rare creature at the DFC");
        let undead = CAMPS.iter().position(|c| c.name == "Undead").unwrap();
        assert_eq!(Marker::Camp(undead).card()[1].0, "Northern Ro", "the zone, its name saying too little");
        let vox = CAMPS.iter().position(|c| c.rare.iter().any(|r| r.starts_with("Lady Vox"))).unwrap();
        assert!(Marker::Camp(vox).card().iter().any(|l| l.0 == "Rare: Lady Vox (raid)" && l.1 == RARE));
        let ronks = COACHES.iter().position(|c| c.coachman == "Coachman Ronks").unwrap();
        let card = Marker::Coach(ronks).card();
        assert_eq!(card[0].0, "Coach: Freeport");
        assert_eq!(card[1].0, "Coachman Ronks");
        assert_eq!(card[2].0, "To Neriak, Bobble-by-Water, Highpass Hold, Muniel's Tea Garden");
    }

    /// The map's other camps beside the guide's 49: each name once in its world
    /// (the generic ones told apart by their zones: no two "Undead" in
    /// Tunaria), each drawn in close and left out past `OTHERS_FROM`, where the guide's
    /// and the coaches stay (and the pointer finds only what is drawn); an
    /// other camp's card says "Camp" and where it is, with no note. The
    /// controls: a guide camp is drawn at every zoom, and an other camp under
    /// the pointer in close is found there.
    #[test]
    fn the_maps_other_camps_give_way_far_out() {
        assert_eq!(CAMPS.iter().filter(|c| c.guide).count(), 49, "the guide's camps, as before");
        assert!(CAMPS.iter().filter(|c| !c.guide).count() >= 100);
        for (i, a) in CAMPS.iter().enumerate() {
            assert!(!CAMPS[..i].iter().any(|b| b.world == a.world && b.name == a.name && !(a.guide && b.guide)), "{} twice in world {}", a.name, a.world);
        }
        assert!(!CAMPS.iter().any(|c| !c.guide && c.name == "Undead"), "a generic name takes its zone");
        assert!(CAMPS.iter().any(|c| !c.guide && c.name.starts_with("Undead (")));
        let other = CAMPS.iter().position(|c| !c.guide && c.world == 0).unwrap();
        let guide = CAMPS.iter().position(|c| c.guide && c.world == 0).unwrap();
        for (scale, far) in [(1.0, false), (OTHERS_FROM, false), (OTHERS_FROM * 1.1, true), (COMPACT_FROM, true), (30.0, true)] {
            assert_eq!(Marker::Camp(other).shown_at(scale), !far, "an other camp at {scale}");
            assert!(Marker::Camp(guide).shown_at(scale), "the control: the guide's at {scale}");
            assert!(Marker::Coach(0).shown_at(scale));
        }
        let card = Marker::Camp(other).card();
        assert!(card.iter().any(|l| l.0.starts_with("Camp, level")) && !card.iter().any(|l| l.0.starts_with("XP camp")), "{card:?}");
        assert!(Marker::Camp(guide).card()[1..].iter().any(|l| l.0.starts_with("XP camp, level")));
        // the pointer: on the other camp in close it is found; far out not
        let size = (1280, 720);
        let at = CAMPS[other].at;
        let near = View { center: at, scale: 1.0 };
        let mid = [size.0 as f32 / 2.0, size.1 as f32 / 2.0];
        let found = under(0, near, size, mid, false);
        assert!(matches!(found, Some(Marker::Camp(i)) if CAMPS[i].at == at), "in close: {found:?}");
        let far = View { scale: 30.0, ..near };
        assert!(!matches!(under(0, far, size, mid, false), Some(Marker::Camp(i)) if !CAMPS[i].guide), "far out an other camp is not found");
    }

    /// A long line is broken at its spaces into lines that fit; one that fits
    /// stays whole. The control: the raster's widths decide (twice as wide a
    /// font, twice as many lines).
    #[test]
    fn a_card_line_wraps_to_fit() {
        use crate::pointer::testing::NullRaster;
        let note = CAMPS.iter().find(|c| c.name.starts_with("Deathfist Citadel")).unwrap().note;
        let r = NullRaster;
        let w = |s: &str| r.string_width(&vi::ui::wide(s));
        let lines = wrap(&r, note, 200);
        assert!(lines.len() > 1 && lines.iter().all(|l| w(l) <= 200), "{lines:?}");
        assert_eq!(lines.join(" "), note.split_whitespace().collect::<Vec<_>>().join(" "));
        assert_eq!(wrap(&r, "Coachman Ronks", 200), vec!["Coachman Ronks"]);
        let narrow = wrap(&r, note, 100);
        assert!(narrow.len() > lines.len(), "the control: narrower, more lines");
        use vi::ui::Raster;
    }

    /// The horseshoe kept in the cache comes back as it was taken; a file
    /// that is no PNG is passed over (read off the disc again).
    #[test]
    fn the_horseshoe_keeps_in_the_cache() {
        let im = esf::Image { width: 2, height: 2, rgba: (0..16).collect(), alpha: false };
        let png = encode_png(im.width, im.height, &im.rgba).unwrap();
        let mut i = Icon::default();
        i.cached(Some(png));
        assert_eq!(i.image, Some((2, 2, (0..16).collect())));
        let mut bad = Icon::default();
        bad.cached(Some(b"not a png".to_vec()));
        assert!(bad.answered && bad.image.is_none());
    }
}
