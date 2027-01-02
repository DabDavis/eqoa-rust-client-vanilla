//! The list beside the map (Jibrish, 2027-01-01: "far more easy to read without
//! losing important data ... better filters ... Players need to be able to use
//! this map for a clean, quick way to determine where to go"; the mockup's
//! "List on the side" his pick): a switch for each kind of thing the map marks,
//! its icon, its name and how many there are, so that the switches say what the
//! icons mean; under them where to go, the player's own quests first, then what
//! is nearest, each with how far and which way. A row taken shows its place on
//! the map and puts the waypoint there.
//!
//! Three ways to work it ([`Way`]): a mouse has the switches, the list and a
//! search box; a pad a kind at a time (L1, R1), its list moved through by the
//! d-pad; a finger the switches and the list, bigger. The list of places
//! (`places`), the quest kinds (`quests::FilterList`) and what the buttons do
//! not show ([`MORE`]) open in the list's place. Nothing here hides a quest the
//! player has taken: its switch turns the quests to take alone.
//!
//! It is laid out and drawn through a [`Pen`], so the chrome knows where it goes
//! before it is drawn (`chrome::footprint`).

use super::markers::{self, Levels, Marker, Show};
use super::quests;

/// What is being used to work the map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Mouse,
    Pad,
    Touch,
}

impl Way {
    /// The panel's size against a mouse's: a pad is used from farther off, a
    /// finger on a small screen.
    pub fn size(self) -> f32 {
        match self {
            Way::Mouse => 1.0,
            Way::Pad => 1.15,
            Way::Touch => 1.5,
        }
    }
}

/// A kind of thing the map marks: a switch, and a pad's tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mine,
    New,
    Camps,
    Travel,
    Towns,
    Tips,
}

pub const KINDS: [Kind; 6] = [Kind::Mine, Kind::New, Kind::Camps, Kind::Travel, Kind::Towns, Kind::Tips];

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Mine => "Your quests",
            Kind::New => "New quests",
            Kind::Camps => "Camps",
            Kind::Travel => "Travel",
            Kind::Towns => "Towns",
            Kind::Tips => "Player tips",
        }
    }

    /// Whether it shows now.
    pub fn on(self) -> bool {
        let c = crate::settings::client();
        match self {
            Kind::Mine => c.quest_helper && c.quest_markers,
            Kind::New => c.quest_helper && c.quest_markers && c.map_new_quests,
            Kind::Camps => c.map_markers && c.map_camps,
            Kind::Travel => c.map_markers && c.map_travel,
            Kind::Towns => c.map_towns,
            Kind::Tips => c.map_markers && c.map_tips,
        }
    }

    /// Turned, and kept. The player's own quests only ever on. One turned on
    /// while Map Markers is off brings itself back alone.
    pub fn turn(self) {
        let on = !self.on();
        if self == Kind::Mine && !on {
            return;
        }
        let kept = crate::settings::set_map_part(|c| {
            match self {
                Kind::Mine | Kind::New if on => {
                    let hidden = !(c.quest_helper && c.quest_markers);
                    (c.quest_helper, c.quest_markers) = (true, true);
                    if self == Kind::New || hidden {
                        c.map_new_quests = true;
                    }
                }
                Kind::Mine => {}
                Kind::New => c.map_new_quests = false,
                Kind::Towns => c.map_towns = on,
                Kind::Camps | Kind::Travel | Kind::Tips => {
                    if !c.map_markers {
                        (c.map_markers, c.map_camps, c.map_travel, c.map_tips) = (true, false, false, false);
                    }
                    match self {
                        Kind::Camps => c.map_camps = on,
                        Kind::Travel => c.map_travel = on,
                        _ => c.map_tips = on,
                    }
                }
            }
        });
        let said = format!("map: {} {}", self.label(), if on { "shown" } else { "hidden" });
        match kept {
            Ok(()) => crate::say(&said),
            Err(e) => crate::say(&format!("{said}, not kept: {e}")),
        }
    }
}

/// Which camps and coaches the switches let through: `level` the player's
/// (none not known: every camp), `asked` a level asked for (petition 3889).
pub fn show(level: Option<u8>, asked: Option<u8>) -> Show {
    Show { camps: Kind::Camps.on().then(|| levels(level, asked)), travel: Kind::Travel.on() }
}

/// The camps' levels the switches ask for, the camps on or off.
pub fn levels(level: Option<u8>, asked: Option<u8>) -> Levels {
    match (asked, level) {
        (Some(n), _) => Levels::At(n),
        (None, Some(n)) if !crate::settings::client().map_all_levels => Levels::Near(n),
        _ => Levels::All,
    }
}

/// What the buttons do not show (Start on a pad, the More button).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    Find,
    Places,
    Level,
    Quests,
    Suggest,
    Group,
    Markers,
    List,
}

/// Each with its words, the keyboard's key and what it presses.
pub const MORE: [(More, &str, &str, i32); 8] = [
    (More::Find, "Find me", "Space", super::KEY_FIND),
    (More::Places, "Change map", "P", super::KEY_PLACES),
    (More::Level, "Camps for a level", "L", super::KEY_LEVEL),
    (More::Quests, "Kinds of quest", "J", super::KEY_QUESTS),
    (More::Suggest, "Suggest a marker", "N", crate::pointer::key::L3),
    (More::Group, "Mark it for your group", "O", super::KEY_GROUP),
    (More::Markers, "Hide or show all markers", "X", super::KEY_MARKERS),
    (More::List, "Hide or show this list", "H", super::KEY_LIST),
];

/// What a row of the list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Quest(usize),
    Marker(Marker),
    Town(usize),
    Tip(usize),
    /// a kind of quest a search named: taken, it alone is shown
    Filter(quests::Filter),
}

/// A row: what it is, where, its words and how far it is from the player.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: Id,
    pub kind: Kind,
    pub at: [f32; 2],
    pub name: String,
    pub sub: String,
    pub away: Option<f32>,
    pub icon: Icon,
    /// more a search finds it by, lower case
    pub more: String,
}

/// What stands for a kind, or a row, in the list: as the map draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum Icon {
    /// a glyph, its colour and how many quests it holds
    Quest(&'static str, [f32; 4], usize),
    /// a quest mark with a picture for its letter (`quests::pictured`), or none
    /// (`quests::drawn`): its kind, colour and quests
    QuestPicture(u8, [f32; 4], usize),
    Camp(String, bool),
    Coach,
    Port,
    Town,
    Tip(super::community::Kind),
}

/// The list's state on the map.
#[derive(Clone, Debug, Default)]
pub struct Panel {
    /// the pad's kind (`KINDS`)
    pub tab: usize,
    /// the row last taken or moved to
    pub sel: Option<(Id, [f32; 2])>,
    /// the first row shown, and how many were last frame
    pub top: usize,
    pub shown: usize,
    /// what is searched for, and whether the keyboard types it
    pub search: String,
    pub typing: bool,
    /// More is up, on a row of it
    pub more: Option<usize>,
    /// the rows as last drawn
    pub rows: Vec<Entry>,
}

impl Panel {
    /// The map shut: nothing typed, selected or up (the pad's kind stays).
    pub fn close(&mut self) {
        *self = Panel { tab: self.tab, ..Default::default() };
    }

    pub fn selected(&self) -> Option<usize> {
        let (id, at) = self.sel?;
        self.rows.iter().position(|e| e.id == id && e.at == at)
    }

    /// The first row kept so that row `i` is in view.
    pub fn reveal(&mut self, i: usize) {
        let n = self.shown.max(1);
        if i < self.top {
            self.top = i;
        } else if i >= self.top + n {
            self.top = i + 1 - n;
        }
    }

    /// The list moved `d` rows.
    pub fn scroll(&mut self, d: i32) {
        let most = self.rows.len().saturating_sub(self.shown.max(1)) as i32;
        self.top = (self.top as i32 + d).clamp(0, most) as usize;
    }
}

/// How far and which way `at` is from `from`: "1250 NW" (north is -z), "here"
/// beside it.
pub fn away(from: [f32; 2], at: [f32; 2]) -> String {
    let d = [at[0] - from[0], at[1] - from[1]];
    let far = d[0].hypot(d[1]);
    if far < 60.0 {
        return lang::text("here").into();
    }
    let turn = (d[0].atan2(-d[1]) / std::f32::consts::FRAC_PI_4).round() as i32;
    format!("{} {}", (far / 10.0).round() as i32 * 10, ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][turn.rem_euclid(8) as usize])
}

/// The rows: every thing of the world shown there is (`all`, each kind's),
/// for a pad its kind's alone, for a search those that answer it, else the
/// player's quests and then the nearest of what the switches show; and how
/// many of them are the player's quests.
pub fn rows(all: Vec<Entry>, way: Way, tab: Kind, search: &str) -> (Vec<Entry>, usize) {
    const NEAR: usize = 40;
    let words = search.trim().to_lowercase();
    let mut v: Vec<Entry> = all
        .into_iter()
        .filter(|e| {
            if !words.is_empty() {
                e.name.to_lowercase().contains(&words) || e.sub.to_lowercase().contains(&words) || e.more.contains(&words) || matches!(e.id, Id::Filter(f) if f.called(&words)) || matches!(e.id, Id::Marker(Marker::Camp(i)) if super::markers_data::CAMPS[i].rare.iter().chain(super::markers_data::CAMPS[i].drops).any(|r| r.to_lowercase().contains(&words)))
            } else if matches!(e.id, Id::Filter(_)) {
                false
            } else if way == Way::Pad {
                e.kind == tab
            } else {
                // the towns are found by the map and the search
                e.kind == Kind::Mine || (e.kind != Kind::Towns && e.kind.on())
            }
        })
        .collect();
    let mine_first = words.is_empty() && way != Way::Pad;
    v.sort_by(|a, b| {
        let mine = |e: &Entry| mine_first && e.kind != Kind::Mine;
        let found = |e: &Entry| !matches!(e.id, Id::Filter(_));
        found(a).cmp(&found(b)).then(mine(a).cmp(&mine(b))).then(a.away.unwrap_or(0.0).total_cmp(&b.away.unwrap_or(0.0)))
    });
    let mine = if mine_first { v.iter().filter(|e| e.kind == Kind::Mine).count() } else { 0 };
    if words.is_empty() {
        v.truncate(mine + NEAR);
    }
    (v, mine)
}

/// A quest mark's row: a quest taken by its name and what to do, one to take
/// by who gives it.
pub fn quest_entry(i: usize, m: &net::session::QuestMark, away: Option<f32>) -> Entry {
    let mine = m.kind != 1;
    let (glyph, color) = quests::look(m.kind, m.later(), m.repeat());
    let names = m.quests.iter().map(|q| lang::server(&q.name).into_owned()).collect::<Vec<_>>().join(", ");
    let who = lang::server(&m.npc).into_owned();
    let (name, sub) = match (mine, m.kind) {
        (true, 3) => (names, lang::fill("Hunt {}", &[&who])),
        // a travel NPC on the way: the trip, as no mark on the map has a card of it
        (true, 5) => match m.quests.first().map(|q| lang::server(&q.detail).into_owned()).filter(|d| !d.is_empty()) {
            Some(trip) => (names, trip),
            None => (names, who),
        },
        (true, _) => (names, who),
        _ => (who, names),
    };
    // a quest to take says whose it is before its name
    let side = quests::sides_words(m.quests.iter().map(|q| q.side)).map(|s| s.0);
    let sub = match &side {
        Some(s) if !mine => format!("{s}: {sub}"),
        _ => sub,
    };
    Entry { id: Id::Quest(i), kind: if mine { Kind::Mine } else { Kind::New }, at: [m.x, m.z], name, sub, away, icon: if quests::pictured(m.kind) || !quests::drawn(m.kind) { Icon::QuestPicture(m.kind, color, m.quests.len()) } else { Icon::Quest(glyph, color, m.quests.len()) }, more: m.quests.iter().map(|q| format!("{} {} {} quest ", q.line, q.detail, quests::side_words(q.side).map_or("", |s| s.0)).to_lowercase()).collect() }
}

/// A kind of quest's row, for a search.
pub fn filter_entry(f: quests::Filter) -> Entry {
    Entry { id: Id::Filter(f), kind: Kind::New, at: [0.0; 2], name: f.label().into(), sub: lang::text("Show only these new quests").into(), away: None, icon: Icon::Quest("!", quests::TAKE, 0), more: String::new() }
}

/// A camp's, coach's or port's row.
pub fn marker_entry(m: Marker, away: Option<f32>) -> Entry {
    let (kind, name, sub, icon) = match m {
        Marker::Camp(i) => {
            let c = &super::markers_data::CAMPS[i];
            let levels = markers::levels_words(c.levels.0, c.levels.1);
            let sub = lang::fill(if c.guide { "Level {}, popular" } else { "Level {}" }, &[&levels]);
            (Kind::Camps, c.name.to_string(), sub, Icon::Camp(levels, c.guide))
        }
        Marker::Coach(i) => {
            let c = &super::markers_data::COACHES[i];
            if c.town.is_empty() {
                (Kind::Travel, c.coachman.to_string(), String::new(), Icon::Coach)
            } else {
                (Kind::Travel, lang::fill("Coach: {}", &[c.town]), lang::fill("To {}", &[&c.to.join(", ")]), Icon::Coach)
            }
        }
        Marker::Port(i) => {
            let p = &super::ports::PORTS[i];
            let who = match p.letters() {
                "WD" => "Wizard and druid spells land here",
                "D" => "Druid spells land here",
                _ => "Wizard spells land here",
            };
            (Kind::Travel, lang::fill("Port: {}", &[p.place]), lang::text(who).into(), Icon::Port)
        }
    };
    Entry { id: Id::Marker(m), kind, at: m.at(), name, sub, away, icon, more: String::new() }
}

// ---- laying it out and drawing it (frame points) ----

/// What the panel is drawn with, or measured with.
pub trait Pen {
    fn rect(&mut self, r: [f32; 4], color: [f32; 4]);
    /// `s` from (x, y), `t` of the font's size.
    fn text(&mut self, at: [f32; 2], t: f32, color: [f32; 4], s: &str);
    fn width(&self, s: &str, t: f32) -> f32;
    /// The font's height.
    fn height(&self) -> f32;
    /// An icon about `p`, `t` of its size on the map.
    fn icon(&mut self, icon: &Icon, p: [f32; 2], t: f32);
    /// The atlas's glyph `g` (a pad's button), its left at x, its middle at y;
    /// how wide it is.
    fn glyph(&mut self, g: i32, at: [f32; 2]) -> f32;
}

/// `s` cut to `w` frame pixels, "..." at its end where it is.
pub fn fit(pen: &dyn Pen, s: &str, t: f32, w: f32) -> String {
    if pen.width(s, t) <= w {
        return s.to_string();
    }
    let s = lang::text(s);
    let mut cut: String = s.to_string();
    while cut.pop().is_some() {
        let said = format!("{}...", cut.trim_end());
        if pen.width(&said, t) <= w {
            return said;
        }
    }
    String::new()
}

/// A list up in the rows' place: its title, its rows (words, a note at the
/// right, whether it is what shows now), the one selected, the first shown,
/// what a row presses (its index past) and what closes it.
#[derive(Clone, Debug)]
pub struct Menu {
    pub title: &'static str,
    pub rows: Vec<(String, &'static str, bool)>,
    pub sel: usize,
    pub top: usize,
    pub row_key: i32,
    pub close_key: i32,
}

/// What the panel shows.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub way: Way,
    pub tab: usize,
    /// each kind's: whether it is on and how many
    pub kinds: Vec<(Kind, bool, usize)>,
    /// the player's level and the one asked for; every level shown
    pub level: Option<u8>,
    pub asked: Option<u8>,
    pub all_levels: bool,
    /// the quests' kinds, where the server takes one: each with its row
    /// (`quests::rows`), and the one shown
    pub quest_kinds: Vec<(quests::Filter, usize)>,
    pub quest_kind: quests::Filter,
    pub search: String,
    pub typing: bool,
    pub rows: Vec<Entry>,
    /// how many of them are the player's quests, first
    pub mine: usize,
    pub from: Option<[f32; 2]>,
    pub sel: Option<usize>,
    pub top: usize,
    pub menu: Option<Menu>,
}

const BACK: [f32; 4] = [0.035, 0.043, 0.063, 0.95];
const EDGE: [f32; 4] = [0.38, 0.35, 0.26, 1.0];
const LINE: [f32; 4] = [1.0, 1.0, 1.0, 0.07];
const BUTTON: [f32; 4] = [0.17, 0.18, 0.22, 1.0];
const WORDS: [f32; 4] = [0.95, 0.92, 0.83, 1.0];
const DIM: [f32; 4] = [0.66, 0.63, 0.55, 1.0];
const OFF: [f32; 4] = [0.45, 0.44, 0.4, 1.0];
const GOLD: [f32; 4] = [1.0, 0.82, 0.25, 1.0];
const FAR: [f32; 4] = [0.62, 0.86, 1.0, 1.0];
const CHOSEN: [f32; 4] = [0.26, 0.23, 0.12, 1.0];
const ON: [f32; 4] = [0.3, 0.61, 0.33, 1.0];

/// A box with its edge.
pub fn boxed(pen: &mut dyn Pen, r: [f32; 4], color: [f32; 4]) {
    pen.rect([r[0] - 0.6, r[1] - 0.6, r[2] + 0.6, r[3] + 0.6], EDGE);
    pen.rect(r, color);
}

/// A button, its words in its middle; its hit.
pub fn button(pen: &mut dyn Pen, r: [f32; 4], t: f32, words: &str, lit: bool, key: i32, hits: &mut Vec<super::chrome::Button>) {
    boxed(pen, r, if lit { markers::BADGE } else { BUTTON });
    let said = fit(pen, words, t, r[2] - r[0] - 3.0);
    let at = [(r[0] + r[2] - pen.width(&said, t)) / 2.0, (r[1] + r[3] - pen.height() * t) / 2.0];
    pen.text(at, t, if lit { markers::BADGE_TEXT } else { WORDS }, &said);
    hit(hits, r, key);
}

fn hit(hits: &mut Vec<super::chrome::Button>, r: [f32; 4], key: i32) {
    hits.push((r.map(|v| v.round() as i32), key));
}

/// How wide the panel is.
pub fn width(way: Way) -> f32 {
    // a finger's rows are taller, not so much wider
    196.0 * way.size().min(1.35)
}

/// An icon for a kind's switch.
fn kind_icon(s: &Sheet, k: Kind) -> Icon {
    match k {
        Kind::Mine => Icon::Quest("?", quests::STEP, 0),
        Kind::New => Icon::Quest("!", quests::TAKE, 0),
        Kind::Camps => {
            let n = s.asked.or(s.level).unwrap_or(20);
            Icon::Camp(markers::levels_words(n.saturating_sub(1).max(1), n + 1), false)
        }
        Kind::Travel => Icon::Coach,
        Kind::Towns => Icon::Town,
        Kind::Tips => Icon::Tip(super::community::Kind::Landmark),
    }
}

/// The panel in `r` (frame points) drawn by `pen`: its hits, and how many rows
/// of the list it had room for.
pub fn draw(pen: &mut dyn Pen, s: &Sheet, r: [f32; 4]) -> (Vec<super::chrome::Button>, usize) {
    let z = s.way.size();
    let mut hits = Vec::new();
    let (t, small, h) = (0.62 * z, 0.53 * z, pen.height());
    let (x0, x1) = (r[0], r[2]);
    let pad = 5.0 * z;
    let words_at = x0 + 40.0 * z;
    boxed(pen, r, BACK);
    // the panel itself: a click between its rows is not the map's
    hit(&mut hits, r, super::KEY_PANEL);
    let mut y = r[1] + 4.0;
    // centred in a row `rh` high from y
    let mid = |y: f32, rh: f32, t: f32| y + (rh - h * t) / 2.0;
    if s.way == Way::Mouse {
        let b = [x0 + pad, y, x1 - pad, y + 15.0];
        boxed(pen, b, [0.1, 0.11, 0.14, 1.0]);
        let (said, color) = if s.search.is_empty() && !s.typing { ("Search the map".to_string(), DIM) } else { (format!("{}{}", s.search, if s.typing { "_" } else { "" }), WORDS) };
        let said = fit(pen, &said, t, b[2] - b[0] - 22.0);
        pen.text([b[0] + 4.0, mid(y, 15.0, t)], t, color, &said);
        hit(&mut hits, b, super::KEY_SEARCH);
        if !s.search.is_empty() {
            button(pen, [b[2] - 15.0, y + 1.5, b[2] - 2.0, y + 13.5], t, "X", false, super::KEY_SEARCH_OFF, &mut hits);
        }
        y += 19.0;
    }
    if s.way == Way::Pad {
        // a tab a kind, between the shoulders' glyphs
        let g = pen.glyph(185, [x0 + 3.0, y + 10.0]) + 2.0;
        pen.glyph(187, [x1 - 1.0 - g, y + 10.0]);
        let left = x0 + 3.0 + g;
        let w = (x1 - 3.0 - g - left) / s.kinds.len().max(1) as f32;
        for (i, &(k, on, _)) in s.kinds.iter().enumerate() {
            let b = [left + w * i as f32 + 1.5, y, left + w * (i + 1) as f32 - 1.5, y + 20.0];
            if i == s.tab {
                boxed(pen, [b[0] - 1.0, b[1], b[2] + 1.0, b[3]], GOLD);
                pen.rect(b, CHOSEN);
            }
            let icon = match kind_icon(s, k) {
                Icon::Camp(..) => Icon::Camp(s.asked.or(s.level).map_or("XP".into(), |n| n.to_string()), false),
                i => i,
            };
            pen.icon(&icon, [(b[0] + b[2]) / 2.0, y + 10.0], 0.82);
            if !on {
                pen.rect([b[0], b[1] + 1.0, b[2], b[3] - 1.0], [BACK[0], BACK[1], BACK[2], 0.6]);
            }
            hit(&mut hits, b, super::KEY_TAB + i as i32);
        }
        y += 25.0;
    }
    // the switches
    let rh = 16.0 * z;
    for (i, &(k, on, n)) in s.kinds.iter().enumerate() {
        if s.way == Way::Pad && i != s.tab {
            continue;
        }
        pen.icon(&kind_icon(s, k), [x0 + 21.0 * z, y + rh / 2.0], 0.82 * z);
        pen.text([words_at, mid(y, rh, t)], t, if on { WORDS } else { OFF }, k.label());
        let sw = [x1 - pad - 18.0 * z, y + 3.5 * z, x1 - pad, y + rh - 3.5 * z];
        let count = n.to_string();
        let right = if k == Kind::Mine && on {
            let always = "always on";
            let w = pen.width(always, small);
            pen.text([x1 - pad - w, mid(y, rh, small)], small, DIM, always);
            x1 - pad - w
        } else {
            pen.rect(sw, if on { ON } else { [0.28, 0.29, 0.33, 1.0] });
            let k = sw[3] - sw[1] - 2.0;
            let kx = if on { sw[2] - 1.0 - k } else { sw[0] + 1.0 };
            pen.rect([kx, sw[1] + 1.0, kx + k, sw[3] - 1.0], [0.95, 0.95, 0.95, 1.0]);
            sw[0]
        };
        let w = pen.width(&count, small);
        pen.text([right - 6.0 - w, mid(y, rh, small)], small, DIM, &count);
        hit(&mut hits, [x0, y, x1, y + rh], super::KEY_KIND + i as i32);
        y += rh;
        // the camps' levels, the quests' kinds, under their switch
        let bh = 13.0 * z;
        if k == Kind::Camps && on {
            let mine = s.level.map_or("My level".to_string(), |n| format!("Level {n}"));
            let other = s.asked.map_or("Other".to_string(), |n| format!("Level {n}"));
            let picks = [(mine, s.asked.is_none() && !s.all_levels && s.level.is_some(), super::KEY_LEVEL_MINE), ("All".into(), s.asked.is_none() && (s.all_levels || s.level.is_none()), super::KEY_LEVEL_ALL), (other, s.asked.is_some(), super::KEY_LEVEL)];
            // (a finger's words are bigger: the whole width)
            let words_at = if s.way == Way::Touch { x0 + pad } else { words_at };
            let w = (x1 - pad - words_at) / 3.0;
            for (i, (said, lit, key)) in picks.into_iter().enumerate() {
                let bx = words_at + w * i as f32;
                button(pen, [bx, y, bx + w - 3.0, y + bh], small, &said, lit, key, &mut hits);
            }
            y += bh + 2.0;
        }
        if k == Kind::New && on && !s.quest_kinds.is_empty() {
            // as many to a line as their words let, each line filled
            let (gap, room) = (3.0, x1 - x0 - pad * 2.0);
            let mut line: Vec<(f32, quests::Filter, usize)> = Vec::new();
            let mut it = s.quest_kinds.iter().peekable();
            while let Some(&(f, row)) = it.next() {
                line.push((pen.width(f.label(), small) + 8.0, f, row));
                let used: f32 = line.iter().map(|l| l.0 + gap).sum::<f32>() - gap;
                if it.peek().is_some_and(|n| used + gap + pen.width(n.0.label(), small) + 8.0 <= room) {
                    continue;
                }
                let more = ((room - used) / line.len() as f32).max(0.0);
                let mut bx = x0 + pad;
                for (w, f, row) in line.drain(..) {
                    button(pen, [bx, y, bx + w + more, y + bh], small, f.label(), f == s.quest_kind, super::KEY_QUEST_ROW + row as i32, &mut hits);
                    bx += w + more + gap;
                }
                y += bh + 2.5;
            }
        }
        pen.rect([x0, y, x1, y + 0.6], LINE);
        y += 1.0;
    }
    y += 3.0;
    let head = |pen: &mut dyn Pen, y: f32, s: &str| pen.text([x0 + pad, y], t, GOLD, s);
    let hh = h * t + 3.0;
    let foot = r[3] - 3.0;
    // a list up in the rows' place
    if let Some(m) = &s.menu {
        head(pen, y + 1.0, m.title);
        let bw = pen.width("Back", small) + 10.0;
        button(pen, [x1 - pad - bw, y - 0.5, x1 - pad, y + hh - 0.5], small, "Back", false, m.close_key, &mut hits);
        y += hh + 2.0;
        let rh = 15.0 * z;
        let room = (((foot - y) / rh) as usize).max(1);
        let top = m.top.max((m.sel + 1).saturating_sub(room)).min(m.rows.len().saturating_sub(room));
        for (i, (said, note, now)) in m.rows.iter().enumerate().skip(top).take(room) {
            if i == m.sel && s.way != Way::Touch {
                pen.rect([x0, y, x1, y + rh], CHOSEN);
                pen.rect([x0, y, x0 + 2.0, y + rh], GOLD);
            }
            let nw = if s.way == Way::Mouse && !note.is_empty() { pen.width(note, small) + 6.0 } else { 0.0 };
            let said = fit(pen, said, t, x1 - x0 - pad * 2.0 - 4.0 - nw);
            pen.text([x0 + pad + 4.0, mid(y, rh, t)], t, if *now { FAR } else { WORDS }, &said);
            if nw > 0.0 {
                pen.text([x1 - pad - nw + 6.0, mid(y, rh, small)], small, DIM, note);
            }
            hit(&mut hits, [x0, y, x1, y + rh], m.row_key + i as i32);
            y += rh;
        }
        return (hits, 0);
    }
    // where to go
    let rh = h * (t + small) - 1.0;
    let searched = !s.search.trim().is_empty();
    let first = if searched { "Found" } else if s.mine > 0 && s.top < s.mine { "Go here for your quests" } else if s.way == Way::Pad { "Nearest first" } else { "Near you" };
    head(pen, y, first);
    y += hh;
    if s.rows.is_empty() {
        pen.text([x0 + pad, y + 2.0], t, DIM, "Nothing here");
        return (hits, 0);
    }
    let more = 13.0 * z;
    let heads = if s.mine > s.top && s.mine < s.rows.len() { hh } else { 0.0 };
    let all_fit = s.top == 0 && y + heads + s.rows.len() as f32 * rh <= foot;
    let foot = if all_fit { foot } else { foot - more };
    let mut shown = 0;
    for (i, e) in s.rows.iter().enumerate().skip(s.top) {
        if i == s.mine && i > s.top && i > 0 {
            if y + hh + rh > foot {
                break;
            }
            head(pen, y + 1.0, "Near you");
            y += hh;
        }
        if y + rh > foot {
            break;
        }
        if s.sel == Some(i) {
            pen.rect([x0, y, x1, y + rh], CHOSEN);
            pen.rect([x0, y, x0 + 2.0, y + rh], GOLD);
        }
        pen.icon(&e.icon, [x0 + 21.0 * z, y + rh / 2.0], 0.82 * z);
        let far = s.from.filter(|_| !matches!(e.id, Id::Filter(_))).map_or(String::new(), |p| away(p, e.at));
        let fw = pen.width(&far, small);
        pen.text([x1 - pad - fw, mid(y, rh, small)], small, FAR, &far);
        let room = x1 - pad - fw - 4.0 - words_at;
        if e.sub.is_empty() {
            let said = fit(pen, &e.name, t, room);
            pen.text([words_at, mid(y, rh, t)], t, WORDS, &said);
        } else {
            let said = fit(pen, &e.name, t, room);
            pen.text([words_at, y], t, WORDS, &said);
            let said = fit(pen, &e.sub, small, room);
            pen.text([words_at, y + rh - h * small - 0.5], small, DIM, &said);
        }
        hit(&mut hits, [x0, y, x1, y + rh], super::KEY_ROW + i as i32);
        y += rh;
        shown += 1;
    }
    if !all_fit {
        // the rest, up and down
        let (half, y) = ((x0 + x1) / 2.0, r[3] - more - 1.0);
        for (b, said, key, any) in [([x0 + pad, y, half - 1.5, y + more - 2.0], "Up", super::KEY_ROWS_UP, s.top > 0), ([half + 1.5, y, x1 - pad, y + more - 2.0], "Down", super::KEY_ROWS_DOWN, s.top + shown < s.rows.len())] {
            if any {
                button(pen, b, small, said, false, key, &mut hits);
            }
        }
    }
    (hits, shown)
}

/// The pen over the map's layer: `white` its plain texture, `font` the map's
/// (its height and index), `horse` the coaches' picture. The glyphs wait for
/// the raster (`glyphs`), which notes where a pointer finds them.
pub struct UiPen<'a> {
    pub ui: &'a mut render::ui::Ui,
    pub white: usize,
    pub font: (f32, usize),
    pub horse: Option<usize>,
    pub vui: &'a vi::ui::Vui,
    pub glyphs: Vec<(i32, [i32; 2])>,
}

impl Pen for UiPen<'_> {
    fn rect(&mut self, r: [f32; 4], color: [f32; 4]) {
        markers::rect(self.ui, self.white, r, color);
    }

    fn text(&mut self, at: [f32; 2], t: f32, color: [f32; 4], s: &str) {
        self.ui.text_scaled(self.font.1, at[0], at[1], t, color, &vi::ui::wide(s));
    }

    fn width(&self, s: &str, t: f32) -> f32 {
        self.ui.fonts[self.font.1].string_width(&vi::ui::wide(s)).max(0) as f32 * t
    }

    fn height(&self) -> f32 {
        self.font.0
    }

    fn icon(&mut self, icon: &Icon, p: [f32; 2], t: f32) {
        let (ui, white, font) = (&mut *self.ui, self.white, self.font);
        match icon {
            Icon::Quest(glyph, color, n) => {
                let r = 7.0 * t;
                for (grow, color) in [(2.0, [0.0, 0.0, 0.0, 0.85]), (1.0, *color), (0.0, [0.08, 0.07, 0.05, 1.0])] {
                    markers::rect(ui, white, [p[0] - r - grow, p[1] - r - grow, p[0] + r + grow, p[1] + r + grow], color);
                }
                let (g, size) = (vi::ui::wide(glyph), 0.85 * t);
                let w = ui.fonts[font.1].string_width(&g) as f32 * size;
                ui.text_scaled(font.1, p[0] - w / 2.0, p[1] - font.0 * size / 2.0, size, *color, &g);
                markers::draw_count(ui, white, font, [p[0] + r + 1.0, p[1] - r], *n);
            }
            // (a travel NPC on the way has none: its row says the trip)
            Icon::QuestPicture(kind, ..) if !quests::drawn(*kind) => {}
            Icon::QuestPicture(kind, color, n) => {
                let r = 7.0 * t;
                for (grow, color) in [(2.0, [0.0, 0.0, 0.0, 0.85]), (1.0, *color), (0.0, [0.08, 0.07, 0.05, 1.0])] {
                    markers::rect(ui, white, [p[0] - r - grow, p[1] - r - grow, p[0] + r + grow, p[1] + r + grow], color);
                }
                quests::draw_picture(ui, white, *kind, p, r * 0.88);
                markers::draw_count(ui, white, font, [p[0] + r + 1.0, p[1] - r], *n);
            }
            Icon::Camp(words, popular) => markers::draw_badge(ui, white, font, p, words, *popular, markers::BADGE_SIZE * t.min(1.15)),
            Icon::Coach => markers::draw_horse(ui, white, self.horse, p, 7.0 * t, 1.0),
            Icon::Port => markers::draw_port(ui, white, p, 6.0 * t),
            Icon::Town => {
                let (g, size) = (vi::ui::wide("Aa"), 0.7 * t);
                let w = ui.fonts[font.1].string_width(&g) as f32 * size;
                ui.text_scaled(font.1, p[0] - w / 2.0, p[1] - font.0 * size / 2.0, size, WORDS, &g);
            }
            Icon::Tip(kind) => super::community::draw_pins(ui, white, &[(*kind, [p[0], p[1] + 6.5 * t])], 4.5 * t, 1.0),
        }
    }

    fn glyph(&mut self, g: i32, at: [f32; 2]) -> f32 {
        let e = self.vui.entry(g);
        self.glyphs.push((g, [at[0].round() as i32, (at[1] - e.uv1[1] as f32 / 2.0).round() as i32]));
        e.uv1[0] as f32
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// A pen that keeps its words and where they went; letters 8 wide.
    #[derive(Default)]
    pub struct Words(pub Vec<([f32; 4], String)>);

    impl Pen for Words {
        fn rect(&mut self, _: [f32; 4], _: [f32; 4]) {}
        fn text(&mut self, at: [f32; 2], t: f32, _: [f32; 4], s: &str) {
            let w = self.width(s, t);
            self.0.push(([at[0], at[1], at[0] + w, at[1] + 16.0 * t], s.to_string()));
        }
        fn width(&self, s: &str, t: f32) -> f32 {
            s.chars().count() as f32 * 8.0 * t
        }
        fn height(&self) -> f32 {
            16.0
        }
        fn icon(&mut self, _: &Icon, _: [f32; 2], _: f32) {}
        fn glyph(&mut self, _: i32, _: [f32; 2]) -> f32 {
            16.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::Words;
    use super::*;

    fn entry(kind: Kind, name: &str, away: f32) -> Entry {
        Entry { id: Id::Town(away as usize), kind, at: [away, 0.0], name: name.into(), sub: "under it".into(), away: Some(away), icon: Icon::Town, more: String::new() }
    }

    /// The player's quests come first, whatever is nearer; a pad's list is its
    /// kind's alone; a search goes over every kind, a camp's rare creatures
    /// too.
    #[test]
    fn your_quests_come_first() {
        let all = || vec![entry(Kind::Camps, "Orcs", 10.0), entry(Kind::Mine, "Bandits", 900.0), entry(Kind::Mine, "Eels", 500.0), entry(Kind::Towns, "Freeport", 1.0)];
        let names = |v: &[Entry]| v.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
        let (v, mine) = rows(all(), Way::Mouse, Kind::Mine, "");
        assert_eq!((names(&v), mine), (vec!["Eels".to_string(), "Bandits".into(), "Orcs".into()], 2), "no towns: the map names them");
        assert_eq!(names(&rows(all(), Way::Pad, Kind::Towns, "").0), ["Freeport"]);
        assert_eq!(names(&rows(all(), Way::Mouse, Kind::Mine, " freep").0), ["Freeport"]);
        let i = super::super::markers_data::CAMPS.iter().position(|c| !c.rare.is_empty()).unwrap();
        let rare = super::super::markers_data::CAMPS[i].rare[0].to_lowercase();
        assert_eq!(rows(vec![marker_entry(Marker::Camp(i), None), entry(Kind::Camps, "Orcs", 1.0)], Way::Mouse, Kind::Mine, &rare).0.len(), 1);
    }

    #[test]
    fn a_place_is_so_far_and_that_way() {
        assert_eq!(away([0.0, 0.0], [0.0, -1000.0]), "1000 N");
        assert_eq!(away([0.0, 0.0], [704.0, 704.0]), "1000 SE");
        assert_eq!(away([0.0, 0.0], [-300.0, 0.0]), "300 W");
        assert_eq!(away([5.0, 5.0], [10.0, 5.0]), "here");
    }

    /// For a mouse, a pad and a finger: every word and hit is inside the panel,
    /// the rows do not run past its foot, and each kind has its switch (a pad's
    /// its tab).
    #[test]
    fn the_panel_keeps_inside_itself() {
        let long = "A very long name that no panel of this width could ever hold whole";
        let rows: Vec<Entry> = (0..40).map(|i| entry(Kind::Camps, long, i as f32 * 100.0)).collect();
        for way in [Way::Mouse, Way::Pad, Way::Touch] {
            let r = [-100.0, 28.0, -100.0 + width(way), 442.0];
            for top in [0, 5, 39] {
                let s = Sheet { way, tab: 2, kinds: KINDS.map(|k| (k, true, 337)).to_vec(), level: Some(20), quest_kinds: quests::Filter::LIST.into_iter().enumerate().map(|(i, f)| (f, i)).collect(), rows: rows.clone(), mine: 3, from: Some([0.0; 2]), top, ..Default::default() };
                let mut pen = Words::default();
                let (hits, shown) = draw(&mut pen, &s, r);
                assert!(shown >= 1 && (top != 0 || shown >= 4), "{way:?} {shown}");
                for (q, w) in &pen.0 {
                    assert!(q[0] >= r[0] && q[2] <= r[2] + 0.5 && q[1] >= r[1] && q[3] <= r[3], "{way:?} {w}: {q:?}");
                }
                for (q, k) in &hits {
                    assert!(q[0] as f32 >= r[0] - 1.0 && q[2] as f32 <= r[2] + 1.0 && q[3] as f32 <= r[3] + 1.0, "{k}: {q:?}");
                }
                for i in 0..6 {
                    let key = if way == Way::Pad { super::super::KEY_TAB } else { super::super::KEY_KIND } + i;
                    assert!(hits.iter().any(|h| h.1 == key), "{way:?} {i}");
                }
            }
        }
    }
}
