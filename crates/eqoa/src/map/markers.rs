//! The map's markers (F3 pass 18, the user: "mark popular xp camps on map with
//! an XP icon and hover tooltip with level range, rare items, etc.", "also add
//! all coaches to the map", "put a little horse for coachman"): EQOA-Data's XP camps and every coach, each where it
//! is in its world (`markers_data`, written by `tools/gen_map_markers.py`:
//! EQOA-Data's map guide, github.com/Jadiction/EQOA-Data, MIT, at the places
//! go-eqoa-server gives the camps and its coachmen stand).
//!
//! A camp is a cream badge with its levels, those near the player's level unless
//! asked for more (`Levels`), several that would cover one another one badge
//! with their number (`camp_groups`); a coach a little
//! horse (`horse`). A marker's card (what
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

/// The card's colours: its title, its lines, a rare creature, the drops.
pub const TITLE: [f32; 4] = [1.0, 0.86, 0.45, 1.0];
pub const TEXT: [f32; 4] = [0.95, 0.93, 0.86, 1.0];
pub const RARE: [f32; 4] = [1.0, 0.62, 0.35, 1.0];
pub const DROPS: [f32; 4] = [0.72, 0.9, 1.0, 1.0];
/// A camp's badge: dark letters on cream. Red is a hunt's (`quests::HUNT`),
/// and gold, green and blue are the quests' to take.
pub const BADGE: [f32; 4] = [0.93, 0.89, 0.78, 1.0];
pub const BADGE_TEXT: [f32; 4] = [0.11, 0.1, 0.07, 1.0];
/// The ring of one of the guide's popular camps.
const POPULAR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// A port's ring.
pub const PORT: [f32; 4] = [0.34, 0.84, 0.82, 1.0];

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

/// How far under and over the player's level a camp's creatures may be for the
/// map to show it unasked: what still pays, and what can be fought.
const UNDER: u8 = 3;
const OVER: u8 = 2;

/// Which camps the map shows (Jibrish, 2027-01-01: sixty "XP" boxes hid the
/// map under them): every one, those near the player's level, or those that
/// hold a level asked for (petition 3889).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Levels {
    #[default]
    All,
    Near(u8),
    At(u8),
}

impl Levels {
    pub fn has(self, c: &Camp) -> bool {
        let (lo, hi) = c.levels;
        match self {
            Levels::All => true,
            Levels::Near(n) => lo <= n.saturating_add(OVER) && hi >= n.saturating_sub(UNDER),
            Levels::At(n) => (lo..=hi).contains(&n),
        }
    }
}

/// What the map's switches let through: the camps (none: off) and the
/// coaches and ports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Show {
    pub camps: Option<Levels>,
    pub travel: bool,
}

impl Show {
    pub fn has(self, m: Marker) -> bool {
        match m {
            Marker::Camp(i) => self.camps.is_some_and(|l| l.has(&CAMPS[i])),
            _ => self.travel,
        }
    }
}

/// `points` (window pixels, the first the most important) put together where
/// their badges, `w` by `h`, would cover one another: each group's points, its
/// first the one it is drawn at. Zoomed in they come apart.
pub fn together(points: &[[f32; 2]], w: f32, h: f32) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        match out.iter_mut().find(|g| (points[g[0]][0] - p[0]).abs() < w && (points[g[0]][1] - p[1]).abs() < h) {
            Some(g) => g.push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

/// The camps of world `world` that `show` lets through, in their groups at
/// view `v` (`together`), the guide's popular camps first: a group stays as it
/// is while the map is panned.
pub fn camp_groups(world: i32, v: View, size: (u32, u32), show: Show) -> Vec<Vec<usize>> {
    let mut camps: Vec<usize> = (0..CAMPS.len()).filter(|&i| CAMPS[i].world == world && show.has(Marker::Camp(i))).collect();
    camps.sort_by_key(|&i| !CAMPS[i].guide);
    let points: Vec<[f32; 2]> = camps.iter().map(|&i| v.to_window(size, CAMPS[i].at)).collect();
    let (w, h) = view::badge_room(size);
    together(&points, w, h).into_iter().map(|g| g.into_iter().map(|k| camps[k]).collect()).collect()
}

/// A camp badge's words: the levels of its camps, lowest to highest.
pub fn levels_of(camps: &[usize]) -> String {
    let lo = camps.iter().map(|&i| CAMPS[i].levels.0).min().unwrap_or(0);
    let hi = camps.iter().map(|&i| CAMPS[i].levels.1).max().unwrap_or(0);
    levels_words(lo, hi)
}

pub fn levels_words(lo: u8, hi: u8) -> String {
    if lo == hi { lo.to_string() } else { format!("{lo}-{hi}") }
}

/// A group of camps' card: each one's levels and name.
pub fn group_card(camps: &[usize]) -> Vec<(String, [f32; 4])> {
    const MOST: usize = 8;
    let mut out = vec![(format!("{} camps close together", camps.len()), TITLE)];
    out.extend(camps.iter().take(MOST).map(|&i| (format!("{}  {}", levels_words(CAMPS[i].levels.0, CAMPS[i].levels.1), CAMPS[i].name), TEXT)));
    if camps.len() > MOST {
        out.push((format!("and {} more", camps.len() - MOST), TEXT));
    }
    out.push(("Zoom in to see each one".to_string(), DROPS));
    out
}

/// Every marker of world `world`: the coaches, the ports (but one beside a
/// coach, on its card: `ports`), then the camps (drawn in that order, so a
/// camp's badge is over a coach's horse).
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
/// its plate's size) above its point by `gap`, else below it, else beside it, in the
/// candidates' order (the biggest town's first); one that would cross an
/// obstacle (the player's arrow, the chrome, the map's own names) or a name
/// placed already, or leave `bounds` (the window), every way is left out.
/// Where it can it keeps clear of `soft` too (the camps' badges).
pub fn place_names(cands: &[(usize, [f32; 2], [f32; 2])], gap: f32, obstacles: &[[f32; 4]], soft: &[[f32; 4]], bounds: [f32; 4]) -> Vec<(usize, [f32; 4])> {
    let cross = |a: &[f32; 4], b: &[f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let mut placed: Vec<(usize, [f32; 4])> = Vec::new();
    for &(i, p, [w, h]) in cands {
        let x0 = p[0] - w / 2.0;
        let above = [x0, p[1] - gap - h, x0 + w, p[1] - gap];
        let below = [x0, p[1] + gap, x0 + w, p[1] + gap + h];
        let (left, right) = ([p[0] - gap - w, p[1] - h / 2.0, p[0] - gap, p[1] + h / 2.0], [p[0] + gap, p[1] - h / 2.0, p[0] + gap + w, p[1] + h / 2.0]);
        let inside = |r: &[f32; 4]| r[0] >= bounds[0] && r[1] >= bounds[1] && r[2] <= bounds[2] && r[3] <= bounds[3];
        let free = |r: &[f32; 4]| inside(r) && !obstacles.iter().any(|o| cross(r, o)) && !placed.iter().any(|(_, q)| cross(r, q));
        let spots = [above, below, left, right];
        if let Some(r) = spots.into_iter().find(|r| free(r) && !soft.iter().any(|o| cross(r, o))).or_else(|| spots.into_iter().find(|r| free(r))) {
            placed.push((i, r));
        }
    }
    placed
}

/// The marker under window pixel `s` of view `v` in a `size` window, of world
/// `world`: the nearest of those `show` lets through (a group of camps at its
/// first's) within reach of its middle (`view::marker_reach`, a finger's miss
/// more), none when none is.
pub fn under(world: i32, v: View, size: (u32, u32), s: [f32; 2], finger: bool, show: Show) -> Option<Marker> {
    let reach = view::marker_reach(size, finger);
    let camps = camp_groups(world, v, size, show).into_iter().map(|g| Marker::Camp(g[0]));
    of_world(world)
        .filter(|&m| !matches!(m, Marker::Camp(_)) && show.has(m))
        .chain(camps)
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

/// The coaches' horse, facing left, on a board `HORSE` across (x, y down).
pub const HORSE: u32 = 64;
const HORSE_SHAPE: [[f32; 2]; 27] = [
    [4.0, 20.0], [12.0, 11.0], [15.0, 5.0], [19.0, 10.0], [26.0, 16.0], [32.0, 25.0], [44.0, 25.0], [51.0, 24.0], [58.0, 29.0],
    [61.0, 42.0], [57.0, 47.0], [56.0, 36.0], [54.0, 34.0], [53.0, 42.0], [57.0, 59.0], [50.0, 59.0], [46.0, 44.0], [42.0, 40.0],
    [31.0, 41.0], [29.0, 46.0], [29.0, 59.0], [22.0, 59.0], [21.0, 42.0], [17.0, 35.0], [16.0, 25.0], [9.0, 27.0], [5.0, 25.0],
];

/// The coaches' picture, RGBA, top row first, `HORSE` a side: the horse in
/// cream on a brown board, its edges smoothed (16 looks a pixel).
pub fn horse() -> Vec<u8> {
    let inside = |x: f32, y: f32| {
        let mut a = HORSE_SHAPE[HORSE_SHAPE.len() - 1];
        let mut odd = false;
        for b in HORSE_SHAPE {
            if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
                odd = !odd;
            }
            a = b;
        }
        odd
    };
    let at = |p: u32, k: u32| p as f32 + (k as f32 + 0.5) / 4.0;
    let mut px = Vec::with_capacity((HORSE * HORSE * 4) as usize);
    for y in 0..HORSE {
        for x in 0..HORSE {
            let n = (0..16).filter(|k| inside(at(x, k % 4), at(y, k / 4))).count() as f32 / 16.0;
            px.extend([(70.0, 255.0), (48.0, 236.0), (30.0, 200.0)].map(|(board, ink): (f32, f32)| (board + (ink - board) * n).round() as u8));
            px.push(255);
        }
    }
    px
}

// ---- drawing (frame points, over the map's picture) ----

use render::ui::{Quad, Ui};
use vi::ui::Raster as _;

/// Outlines, and a coach's board where its picture is not to hand.
const OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
const BOARD: [f32; 4] = [0.27, 0.19, 0.12, 1.0];
/// The routes: pale gold, dashed, on a soft shadow; a hovered coach's whole
/// and brighter.
const ROUTE: [f32; 4] = [0.98, 0.9, 0.62, 0.8];
const ROUTE_LIT: [f32; 4] = [1.0, 0.84, 0.32, 1.0];
const ROUTE_SHADE: [f32; 4] = [0.0, 0.0, 0.0, 0.45];
/// The towns' names by side, on a dark plate.
pub const GOOD: [f32; 4] = [0.74, 0.87, 1.0, 1.0];
pub const EVIL: [f32; 4] = [1.0, 0.68, 0.6, 1.0];
pub const NEUTRAL: [f32; 4] = [1.0, 0.95, 0.82, 1.0];
const PLATE: [f32; 4] = [0.02, 0.03, 0.05, 0.6];
/// The card's backing (under the game's panel art, which a library without
/// SUPPORT's atlas, `mapshot`'s, lacks) and its widest line, frame pixels.
const CARD_BACK: [f32; 4] = [0.05, 0.06, 0.08, 0.9];
const CARD_WIDTH: i32 = 290;
/// A card's words' size of the font's.
const CARD_SIZE: f32 = 0.72;
/// How far in the map's camp names show, and how far out the markers are
/// drawn small (a red mark, a smaller horse) so a whole world's do not
/// crowd it: world units a window pixel.
pub const NAMES_FROM: f32 = 2.0;
pub const COMPACT_FROM: f32 = 12.0;
fn fill(ui: &mut Ui, white: usize, pos: [[f32; 2]; 4], color: [f32; 4]) {
    ui.push(Quad { tex: white, blend: 3, pos, uv: [[0.5, 0.5]; 4], color, clip: None });
}

pub fn rect(ui: &mut Ui, white: usize, r: [f32; 4], color: [f32; 4]) {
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
/// and `o` its outline: the little horse (`horse`, `tex` on the layer).
pub fn draw_horse(ui: &mut Ui, white: usize, tex: Option<usize>, p: [f32; 2], r: f32, o: f32) {
    rect(ui, white, [p[0] - r - o, p[1] - r - o, p[0] + r + o, p[1] + r + o], OUTLINE);
    let Some(t) = tex else { return rect(ui, white, [p[0] - r, p[1] - r, p[0] + r, p[1] + r], BOARD) };
    let pos = [[p[0] - r, p[1] - r], [p[0] + r, p[1] - r], [p[0] + r, p[1] + r], [p[0] - r, p[1] + r]];
    ui.push(Quad { tex: t, blend: 3, pos, uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], color: [1.0; 4], clip: None });
}

/// The size of a badge's letters of the map's font's.
pub const BADGE_SIZE: f32 = 0.62;

/// A rect with its corners cut, `c` frame pixels: a pill.
pub fn pill(ui: &mut Ui, white: usize, r: [f32; 4], c: f32, color: [f32; 4]) {
    rect(ui, white, [r[0] + c, r[1], r[2] - c, r[3]], color);
    let (y0, y1) = (r[1] + c, r[3] - c);
    fill(ui, white, [[r[0] + c, r[1]], [r[0] + c, r[3]], [r[0], y1], [r[0], y0]], color);
    fill(ui, white, [[r[2] - c, r[1]], [r[2], y0], [r[2], y1], [r[2] - c, r[3]]], color);
}

/// A camp's badge in the middle of frame point `p`: its levels (`words`) in the
/// map's font `font` (its height and index) at `t` of its size, ringed in
/// white for a popular camp.
pub fn draw_badge(ui: &mut Ui, white: usize, font: (f32, usize), p: [f32; 2], words: &str, popular: bool, t: f32) {
    let label = vi::ui::wide(words);
    let tw = lang::plain(|| ui.fonts[font.1].string_width(&label)) as f32 * t;
    let (hw, hh) = (tw / 2.0 + 5.0 * t, font.0 * t / 2.0 + 0.5);
    let grow = |e: f32| [p[0] - hw - e, p[1] - hh - e, p[0] + hw + e, p[1] + hh + e];
    if popular {
        pill(ui, white, grow(2.6), 4.5, OUTLINE);
        pill(ui, white, grow(1.8), 4.0, POPULAR);
    }
    pill(ui, white, grow(0.9), 3.5, [0.08, 0.07, 0.05, 1.0]);
    pill(ui, white, grow(0.0), 3.0, BADGE);
    lang::plain(|| ui.text_scaled(font.1, p[0] - tw / 2.0, p[1] - font.0 * t / 2.0, t, BADGE_TEXT, &label));
}

/// How many are at a badge, small at its corner `p` (none for one).
pub fn draw_count(ui: &mut Ui, white: usize, font: (f32, usize), p: [f32; 2], n: usize) {
    if n < 2 {
        return;
    }
    let (label, t) = (vi::ui::wide(&n.to_string()), 0.5);
    let tw = ui.fonts[font.1].string_width(&label) as f32 * t;
    let (hw, hh) = (tw / 2.0 + 2.0, font.0 * t / 2.0);
    pill(ui, white, [p[0] - hw, p[1] - hh, p[0] + hw, p[1] + hh], 2.0, [0.05, 0.05, 0.06, 1.0]);
    ui.text_scaled(font.1, p[0] - tw / 2.0, p[1] - font.0 * t / 2.0, t, [1.0; 4], &label);
}

/// How tall a mark's word is under it, of the font's height.
pub const WORD_SIZE: f32 = 0.55;

/// A word under a mark, its top's middle at `p`, on a plate: lower where it
/// would cover one of `taken` (`clear_of`), which it is then added to.
pub fn draw_word(ui: &mut Ui, white: usize, font: (f32, usize), p: [f32; 2], word: &str, color: [f32; 4], taken: &mut Vec<[f32; 4]>) {
    let (label, t) = (vi::ui::wide(word), WORD_SIZE);
    let w = lang::plain(|| ui.fonts[font.1].string_width(&label)) as f32 * t;
    let r = clear_of([p[0] - w / 2.0 - 2.0, p[1], p[0] + w / 2.0 + 2.0, p[1] + font.0 * t], taken);
    taken.push(r);
    rect(ui, white, r, [0.02, 0.03, 0.05, 0.8]);
    lang::plain(|| ui.text_scaled(font.1, p[0] - w / 2.0, r[1], t, color, &label));
}

/// `r` moved down until it covers none of `taken`.
fn clear_of(mut r: [f32; 4], taken: &[[f32; 4]]) -> [f32; 4] {
    // each move is past one of them for good, so there are no more than that
    for _ in 0..taken.len() {
        let Some(t) = taken.iter().find(|t| r[0] < t[2] && t[0] < r[2] && r[1] < t[3] && t[1] < r[3]) else { break };
        let h = r[3] - r[1];
        r[1] = t[3] + 1.0;
        r[3] = r[1] + h;
    }
    r
}

/// Where wizards' and druids' ports land, a ring at frame point `p`, `r` to
/// its edge.
pub fn draw_port(ui: &mut Ui, white: usize, p: [f32; 2], r: f32) {
    let n = 16;
    for (inner, outer, color) in [(0.0, r + 1.0, OUTLINE), (r * 0.5, r, PORT)] {
        for i in 0..n {
            let (a, b) = (i as f32 / n as f32 * std::f32::consts::TAU, (i + 1) as f32 / n as f32 * std::f32::consts::TAU);
            let at = |t: f32, rr: f32| [p[0] + rr * t.cos(), p[1] + rr * t.sin()];
            fill(ui, white, [at(a, inner), at(a, outer), at(b, outer), at(b, inner)], color);
        }
    }
}

/// The groups of camps at their frame points (`camp_groups`): each its levels
/// and how many it holds, and a lone camp's name under it once the map is in
/// close (`scale` below `NAMES_FROM`).
pub fn draw_camps(ui: &mut Ui, white: usize, font: (f32, usize), groups: &[(Vec<usize>, [f32; 2])], scale: f32) {
    for (g, p) in groups.iter().rev() {
        let words = levels_of(g);
        draw_badge(ui, white, font, *p, &words, g.iter().any(|&i| CAMPS[i].guide), BADGE_SIZE);
        let tw = ui.fonts[font.1].string_width(&vi::ui::wide(&words)) as f32 * BADGE_SIZE;
        draw_count(ui, white, font, [p[0] + tw / 2.0 + 5.0, p[1] - font.0 * BADGE_SIZE / 2.0 - 1.0], g.len());
        if scale < NAMES_FROM && g.len() == 1 {
            let (name, t) = (vi::ui::wide(CAMPS[g[0]].name), 0.7);
            let w = ui.fonts[font.1].string_width(&name) as f32 * t;
            let at = [p[0] - w / 2.0, p[1] + font.0 * BADGE_SIZE / 2.0 + 3.0];
            rect(ui, white, [at[0] - 2.0, at[1], at[0] + w + 2.0, at[1] + font.0 * t], PLATE);
            ui.text_scaled(font.1, at[0], at[1], t, super::chrome::NAME, &name);
        }
    }
}

/// A card of `card`'s lines (a marker's, a quest mark's: `quests::card`)
/// beside its frame point `p`, kept inside the window's frame corners `win`,
/// wrapped to `CARD_WIDTH` on a dark backing under the game's panel
/// (VIWndGoto's).
pub fn draw_lines_card(ui: &mut Ui, assets: &crate::ui::UiAssets, vui: &vi::ui::Vui, white: usize, card: Vec<(String, [f32; 4])>, p: [f32; 2], win: [[f32; 2]; 2]) {
    let Some(font) = assets.font else { return };
    let (lines, line, width) = {
        let r = assets.raster(ui);
        let mut lines: Vec<(String, [f32; 4])> = Vec::new();
        for (text, color) in card {
            lines.extend(wrap(&r, &text, CARD_WIDTH).into_iter().map(|l| (l, color)));
        }
        let width = lines.iter().map(|(l, _)| lang::plain(|| r.string_width(&vi::ui::wide(l)))).max().unwrap_or(0);
        (lines, (r.point_size() + 2) as f32 * CARD_SIZE, width as f32 * CARD_SIZE)
    };
    // clear of the marker (a camp's badge's half width and more)
    let (pad, gap, edge) = (6.0, 24.0, 8.0);
    let (w, h) = (width + pad * 2.0, lines.len() as f32 * line + pad * 2.0 - 2.0);
    // right of the marker, else left of it; down from its middle, held inside
    let mut x = p[0] + gap;
    if x + w > win[1][0] - edge {
        x = p[0] - gap - w;
    }
    let x = x.clamp(win[0][0] + edge, (win[1][0] - edge - w).max(win[0][0] + edge));
    let y = (p[1] - h / 2.0).clamp(win[0][1] + edge, (win[1][1] - edge - h).max(win[0][1] + edge));
    rect(ui, white, [x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0], OUTLINE);
    rect(ui, white, [x, y, x + w, y + h], CARD_BACK);
    vui.stretch_blit_ex(&mut assets.raster(ui), 61, [x.round() as i32, y.round() as i32], [w.round() as i32, h.round() as i32], 3, 0.75);
    for (k, (text, color)) in lines.iter().enumerate() {
        lang::plain(|| ui.text_scaled(font, x + pad, y + pad + k as f32 * line, CARD_SIZE, *color, &vi::ui::wide(text)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words under two marks close together (Freeport's "Neutral" twice) do
    /// not cover one another: the second goes under the first, a third under
    /// both. The control: one with room stays where it is.
    #[test]
    fn a_word_goes_under_the_one_it_would_cover() {
        let (a, b) = ([0.0, 10.0, 60.0, 20.0], [50.0, 15.0, 110.0, 25.0]);
        assert_eq!(clear_of(b, &[a]), [50.0, 21.0, 110.0, 31.0]);
        assert_eq!(clear_of([40.0, 12.0, 100.0, 22.0], &[a, [50.0, 21.0, 110.0, 31.0]]), [40.0, 32.0, 100.0, 42.0]);
        assert_eq!(clear_of([70.0, 10.0, 130.0, 20.0], &[a]), [70.0, 10.0, 130.0, 20.0], "the control");
    }

    /// Petition 3889: a level asked for takes the camps whose levels hold it, at
    /// its ends too; the player's own level those a little under and over too;
    /// every level every camp. The control: a level past every camp's takes none.
    #[test]
    fn the_levels_take_the_camps_that_hold_them() {
        let camp = CAMPS.iter().find(|c| c.levels == (41, 45)).expect("a camp of 41-45");
        let (at, near) = (|n| Levels::At(n).has(camp), |n| Levels::Near(n).has(camp));
        assert!(at(41) && at(44) && at(45) && !at(40) && !at(46));
        assert!(near(39) && near(48) && !near(38) && !near(49));
        assert!(Levels::All.has(camp));
        let show = Show { camps: Some(Levels::At(44)), travel: false };
        assert!(!show.has(Marker::Coach(0)), "the coaches are Travel's");
        assert!(CAMPS.iter().all(|c| !Levels::At(200).has(c)), "the control");
        for n in 1..=60 {
            assert!(CAMPS.iter().filter(|c| c.world == 0 && Levels::Near(n).has(c)).count() > 0, "somewhere to go at level {n}");
        }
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
        assert_eq!(place_names(&[c(0)], 10.0, &[], &[], bounds), vec![(0, above)], "the control: above");
        assert_eq!(place_names(&[c(0), c(1), c(2)], 10.0, &[], &[], bounds), vec![(0, above), (1, below), (2, [250.0, 193.0, 310.0, 207.0])], "crowded: above, below, then beside");
        assert_eq!(place_names(&[c(0)], 10.0, &[], &[above], bounds), vec![(0, below)], "clear of a camp's badge");
        assert_eq!(place_names(&[c(0)], 10.0, &[], &[[0.0, 0.0, 640.0, 448.0]], bounds), vec![(0, above)], "over the badges where there is no room but there");
        let arrow = [312.0, 180.0, 328.0, 196.0];
        assert_eq!(place_names(&[c(0)], 10.0, &[arrow], &[], bounds), vec![(0, below)], "clear of the arrow");
        assert_eq!(place_names(&[c(0)], 10.0, &[arrow, [250.0, 195.0, 390.0, 215.0]], &[], bounds), vec![], "no room");
        assert_eq!(place_names(&[(0, [-200.0, 200.0], [60.0, 14.0])], 10.0, &[], &[], bounds), vec![], "off the window");
        assert_eq!(place_names(&[(0, [320.0, 12.0], [60.0, 14.0])], 10.0, &[], &[], bounds), vec![(0, [290.0, 22.0, 350.0, 36.0])], "at the top: below, not cut");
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
    /// Tunaria); an other camp's card says "Camp" and where it is, with no note,
    /// a guide's "XP camp".
    #[test]
    fn the_maps_other_camps_are_told_apart() {
        assert_eq!(CAMPS.iter().filter(|c| c.guide).count(), 49, "the guide's camps, as before");
        assert!(CAMPS.iter().filter(|c| !c.guide).count() >= 100);
        for (i, a) in CAMPS.iter().enumerate() {
            assert!(!CAMPS[..i].iter().any(|b| b.world == a.world && b.name == a.name && !(a.guide && b.guide)), "{} twice in world {}", a.name, a.world);
        }
        assert!(!CAMPS.iter().any(|c| !c.guide && c.name == "Undead"), "a generic name takes its zone");
        assert!(CAMPS.iter().any(|c| !c.guide && c.name.starts_with("Undead (")));
        let other = CAMPS.iter().position(|c| !c.guide && c.world == 0).unwrap();
        let guide = CAMPS.iter().position(|c| c.guide && c.world == 0).unwrap();
        let card = Marker::Camp(other).card();
        assert!(card.iter().any(|l| l.0.starts_with("Camp, level")) && !card.iter().any(|l| l.0.starts_with("XP camp")), "{card:?}");
        assert!(Marker::Camp(guide).card()[1..].iter().any(|l| l.0.starts_with("XP camp, level")));
        // the pointer: on the other camp it is found, and with the camps off not
        let (size, at) = ((1280, 720), CAMPS[other].at);
        let near = View { center: at, scale: 1.0 };
        let found = |show| under(0, near, size, [640.0, 360.0], false, show);
        let all = Show { camps: Some(Levels::All), travel: true };
        assert!(matches!(found(all), Some(Marker::Camp(i)) if CAMPS[i].at == at));
        assert!(!matches!(found(Show { camps: None, ..all }), Some(Marker::Camp(_))), "the control");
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

    /// The coaches' picture is a horse on its board: cream in its body and
    /// legs, board between the legs and at the corners.
    #[test]
    fn the_coaches_picture_is_a_horse() {
        let px = horse();
        assert_eq!(px.len(), 64 * 64 * 4);
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&px[(y * 64 + x) * 4..][..4]).unwrap();
        let (ink, board) = ([255, 236, 200, 255], [70, 48, 30, 255]);
        assert!([[40, 32], [25, 50], [52, 54], [14, 16]].iter().all(|p| at(p[0], p[1]) == ink));
        assert!([[38, 50], [0, 0], [63, 0], [0, 63], [63, 63]].iter().all(|p| at(p[0], p[1]) == board), "the control");
    }
}
