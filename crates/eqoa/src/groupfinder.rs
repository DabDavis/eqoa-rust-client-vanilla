//! The group finder (jibrish, 2026-12-27: "a new LFG tool entirely, that ideally
//! has an icon attached to the corner of the mini map"), on a server that offers
//! it (go-eqoa-server's `net::session::OP_GROUP_FINDER`; what it tells and what
//! is asked of it by `OP_GROUP_FINDER_DATA`). The client's own: the game has no
//! such list. A click on the icon at the minimap's corner opens the window, and
//! Community > Group Finder.
//!
//! Three pages, ○ (or a click on its name) turns to the next. Whatever can be done
//! is a button that does it at once: no menus.
//! - Find a Group: Look for group puts the player on the list of those looking, with
//!   auto join or not; then every group looking for players, by level, the lowest or the
//!   highest first (◄ ► or its button): each its leader, its levels, its note, and Join
//!   or Ask, or why it would not take the player.
//! - Players: those looking for a group, the nearest in level first, and Invite.
//! - My Group: three seats to fill, each a role or any classes (`Picker`), a note, the
//!   levels, auto join, and List my group. Listed, those who want to join, Yes or No.
//!
//! Auto join on both sides, and the server puts a player looking in a group that wants
//! it (go-eqoa-server's `entity/groupfinderlook.go`).
//!
//! What a page shows is kept to its one job (jibrish, 2026-12-27: "still overwhelming
//! to players - information overload"): what each group holds, needs and where it is
//! stays with the server's word on who fits.
//!
//! The server keeps the lists and judges every ask; what it says of a refusal is
//! in the chat. A change to a group listed already goes out as it is made.

use crate::editbox::{EditBox, EditUp};
use crate::gram::edit_field;
use crate::pointer::{Hits, MOVED, key};
use crate::startmenu::KeyFlash;
use crate::wholist::step;
use net::stream::{Reader, Writer};
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// The window's title and the start menu's entry.
pub const TITLE: &str = "Group Finder";

/// The start menu's message for the entry (`startmenu::StartData::set_group_finder`):
/// the client's own.
pub const MSG_GROUP_FINDER: u32 = 0x7EDB_0001;

/// The seats a listing fills: a group's, but its leader's.
pub const SEATS: usize = 3;
/// The longest note, in characters (the server's).
const NOTE_MOST: usize = 50;
/// The rows of a list shown at once.
const LIST_ROWS: i32 = 4;

/// A seat's classes, `1 << class`: the roles the picker offers.
const ANY: u32 = (1 << 15) - 1;
const TANK: u32 = 1 << 0 | 1 << 2 | 1 << 3;
const HEALER: u32 = 1 << 7 | 1 << 8 | 1 << 9;
const MELEE: u32 = 1 << 1 | 1 << 4 | 1 << 5 | 1 << 6;
const CASTER: u32 = 1 << 10 | 1 << 11 | 1 << 12 | 1 << 13 | 1 << 14;
/// Each with its word and its icon, one of the HUD's atlas's own.
const ROLES: [(u32, &str, i32); 7] =
    [(ANY, "Anyone", 10), (TANK, "Tank", 220), (HEALER, "Healer", 5), (MELEE | CASTER, "Damage", 2), (MELEE, "Melee", 221), (CASTER, "Caster", 4), (0, "No one", 110)];

/// A group looking for players.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub id: u32,
    pub name: String,
    pub min: u8,
    pub max: u8,
    /// one who fits joins at once
    pub at_once: bool,
    /// this player has asked to join
    pub asked: bool,
    /// it would take this player
    pub fits: bool,
    pub note: String,
}

/// One in this player's group, and the seat it takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mate {
    pub name: String,
    pub class: u8,
    pub level: u8,
    pub seat: u8,
}

/// One asking to join it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asker {
    pub id: u32,
    pub name: String,
    pub class: u8,
    pub level: u8,
}

/// A player looking for a group.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looker {
    pub id: u32,
    pub name: String,
    pub class: u8,
    pub level: u8,
    /// a group with auto join takes it in at once
    pub auto: bool,
    /// this player's invitation is up for it
    pub invited: bool,
    /// it said no to that a short while ago
    pub refused: bool,
}

/// What a group is listed with.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub at_once: bool,
    pub min: u8,
    pub max: u8,
    pub seats: [u32; SEATS],
    pub note: String,
}

impl Default for Listing {
    fn default() -> Self {
        Listing { at_once: true, min: 1, max: 60, seats: [ANY; SEATS], note: String::new() }
    }
}

/// This player's own standing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    /// its group's listing while it has one
    pub listed: Option<Listing>,
    /// it may list one
    pub may: bool,
    pub mates: Vec<Mate>,
    pub asking: Vec<Asker>,
    /// it is on the list of those looking for a group: with auto join or not
    pub looking: Option<bool>,
}

impl Standing {
    /// Grouped with no one and not looking for players, so it may look for a group.
    pub fn alone(&self) -> bool {
        self.may && self.mates.is_empty() && self.listed.is_none() || self.looking.is_some()
    }
}

/// What a message of the server's changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    Standing,
    List,
    /// the player is in a group, its roster to come
    Grouped,
}

/// The lists as the server sent them.
#[derive(Default)]
pub struct Finder {
    pub standing: Standing,
    pub groups: Vec<Group>,
    parts: Vec<Group>,
    /// those looking for a group, the longest first
    pub players: Vec<Looker>,
    player_parts: Vec<Looker>,
    /// the list has not come since the window opened
    pub waiting: bool,
}

fn text(r: &mut Reader) -> String {
    String::from_utf8_lossy(&r.string(1024)).into_owned()
}

impl Finder {
    /// `OP_GROUP_FINDER_DATA`'s body (go-eqoa-server's
    /// `protocol/opcodes_groupfinder.go` has it). `None` for another version, a
    /// kind not known or one cut short, which change nothing.
    pub fn recv(&mut self, data: &[u8]) -> Option<Told> {
        let mut r = Reader::new(data);
        if r.u8() != 1 {
            return None;
        }
        match r.u8() {
            1 => {
                let flags = r.u8();
                let (min, max) = (r.u8(), r.u8());
                let seats = std::array::from_fn(|_| r.u32());
                let note = text(&mut r);
                let looking = (flags & 8 != 0).then_some(flags & 16 != 0);
                let mut s = Standing { may: flags & 4 != 0, looking, ..Default::default() };
                s.listed = (flags & 1 != 0).then_some(Listing { at_once: flags & 2 != 0, min, max, seats, note });
                for _ in 0..r.u8() {
                    let name = text(&mut r);
                    s.mates.push(Mate { name, class: r.u8(), level: r.u8(), seat: r.u8() });
                }
                for _ in 0..r.u8() {
                    let id = r.u32();
                    let name = text(&mut r);
                    s.asking.push(Asker { id, name, class: r.u8(), level: r.u8() });
                }
                if r.error {
                    return None;
                }
                self.standing = s;
                Some(Told::Standing)
            }
            2 => {
                let flags = r.u8();
                let mut rows = Vec::new();
                for _ in 0..r.u8() {
                    let id = r.u32();
                    let name = text(&mut r);
                    let (min, max, f) = (r.u8(), r.u8(), r.u8());
                    let note = text(&mut r);
                    rows.push(Group { id, name, min, max, at_once: f & 1 != 0, asked: f & 2 != 0, fits: f & 4 != 0, note });
                    if r.error {
                        return None;
                    }
                }
                if r.error {
                    return None;
                }
                if flags & 1 != 0 {
                    self.parts.clear();
                }
                self.parts.append(&mut rows);
                if flags & 2 != 0 {
                    // those shown already keep their places, the new ones after them: a list
                    // that turned under a click would join another group
                    let mut new = std::mem::take(&mut self.parts);
                    if !self.waiting {
                        let was = |g: &Group| self.groups.iter().position(|o| o.id == g.id).unwrap_or(usize::MAX);
                        new.sort_by_key(was);
                    }
                    self.groups = new;
                    self.waiting = false;
                }
                Some(Told::List)
            }
            3 if !r.error => Some(Told::Grouped),
            4 => {
                let flags = r.u8();
                let mut rows = Vec::new();
                for _ in 0..r.u8() {
                    let id = r.u32();
                    let name = text(&mut r);
                    let (class, level, f) = (r.u8(), r.u8(), r.u8());
                    rows.push(Looker { id, name, class, level, auto: f & 1 != 0, invited: f & 2 != 0, refused: f & 4 != 0 });
                    if r.error {
                        return None;
                    }
                }
                if r.error {
                    return None;
                }
                if flags & 1 != 0 {
                    self.player_parts.clear();
                }
                self.player_parts.append(&mut rows);
                if flags & 2 != 0 {
                    self.players = std::mem::take(&mut self.player_parts);
                }
                Some(Told::List)
            }
            _ => None,
        }
    }

    /// Every group, by level: the lowest it takes first, or (`high`) the highest. Those
    /// alike stay in the server's order (the newest first).
    fn shown(&self, high: bool) -> Vec<&Group> {
        let mut out: Vec<&Group> = self.groups.iter().collect();
        if high {
            out.sort_by_key(|g| std::cmp::Reverse((g.max, g.min)));
        } else {
            out.sort_by_key(|g| (g.min, g.max));
        }
        out
    }

    /// Those looking for a group, the nearest to `level` first.
    fn near(&self, level: i32) -> Vec<&Looker> {
        let mut out: Vec<&Looker> = self.players.iter().collect();
        out.sort_by_key(|l| (l.level as i32 - level).abs());
        out
    }
}

/// What the window asks of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum FinderUp {
    Close,
    List(Listing),
    Unlist,
    Join(u32),
    TakeBack(u32),
    LetIn(u32),
    TurnDown(u32),
    /// on the list of those looking, with auto join or not
    Look(bool),
    LookOff,
    Invite(u32),
}

fn ask(kind: u8, body: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::op(net::session::OP_GROUP_FINDER_DATA);
    w.u8(kind);
    body(&mut w);
    w.data
}

/// The window opened or closed, told: the list comes while it is open.
pub fn ask_open(open: bool) -> Vec<u8> {
    ask(1, |w| {
        w.u8(open as u8);
    })
}

impl FinderUp {
    /// The ask it sends, `None` for what is the client's own.
    pub fn ask(&self) -> Option<Vec<u8>> {
        let id = |kind, id: u32| {
            ask(kind, |w| {
                w.u32(id);
            })
        };
        Some(match self {
            FinderUp::Close => return None,
            FinderUp::List(l) => ask(2, |w| {
                w.u8(l.at_once as u8).u8(l.min).u8(l.max);
                for s in l.seats {
                    w.u32(s);
                }
                w.wide(&l.note);
            }),
            FinderUp::Unlist => ask(3, |_| {}),
            FinderUp::Join(g) => id(4, *g),
            FinderUp::TakeBack(g) => id(5, *g),
            FinderUp::LetIn(p) => id(6, *p),
            FinderUp::TurnDown(p) => id(7, *p),
            FinderUp::Look(auto) => ask(8, |w| {
                w.u8(*auto as u8);
            }),
            FinderUp::LookOff => ask(9, |_| {}),
            FinderUp::Invite(p) => id(10, *p),
        })
    }
}

/// What the window reads of the player.
#[derive(Clone, Copy)]
pub struct View {
    pub now: i64,
    pub level: i32,
    /// the levels it could hunt with (`groupsearch::level_range`)
    pub range: (i32, i32),
}

/// Find a Group's rows: looking for one, its auto join, the order, then the groups.
const LOOK_ROW: i32 = 0;
const LOOK_AUTO_ROW: i32 = 1;
const SORT_ROW: i32 = 2;
const GROUPS: i32 = 3;
/// My Group's as it is set up.
const SEAT_ROW: i32 = 0;
const NOTE_ROW: i32 = 1;
const LEVEL_ROW: i32 = 2;
const AUTO_ROW: i32 = 3;
const GO_ROW: i32 = 4;
/// And as it is listed: nothing to press, the button that ends it, its auto join, then
/// those asking.
const REST_ROW: i32 = 0;
const STOP_ROW: i32 = 1;
const LISTED_AUTO_ROW: i32 = 2;
const ASKERS: i32 = 3;

/// The hits that are no row of the page's (its rows are their own numbers).
const FIND_TAB: i32 = 1000;
const PLAYERS_TAB: i32 = 1001;
const MINE_TAB: i32 = 1002;
const CLOSE: i32 = 1005;
/// A longer list's rows above and below those shown.
const ABOVE: i32 = 1006;
const BELOW: i32 = 1007;
const SEAT: i32 = 1010;
/// The welcome's buttons: the next card (the last one's: the finder), and away.
const ON: i32 = 1020;
const LATER: i32 = 1021;
/// A row's own buttons: a group's Join (or Yes to one asking), and No.
const YES: i32 = 2000;
const NO: i32 = 3000;

/// The seat picker over the window: the roles most want, then (`more`) the classes
/// and the rest of the roles.
struct Picker {
    seat: usize,
    more: bool,
    sel: i32,
    window: Window,
    hits: Hits,
}

/// What a cell of the picker did.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Picked {
    Stay,
    More,
    Done,
}

/// The first page's cells: four roles, then the classes' button. The second's: the
/// classes by five, then three roles and Done.
const PICK_COLS: i32 = 5;
const PICK_MORE: i32 = 4;
const PICK_DONE: i32 = 18;
const PICK_WIDE: i32 = 580;
/// Where the class columns start, wide enough for the longest name in each.
const PICK_X: [i32; 6] = [0, 106, 234, 342, 474, PICK_WIDE];

impl Picker {
    /// The cell `key` moves to from `sel`.
    fn moved(more: bool, sel: i32, k: i32) -> i32 {
        if !more {
            return match (k, sel) {
                (key::DOWN, _) => PICK_MORE,
                (key::UP, PICK_MORE) => 0,
                (key::LEFT, 1..PICK_MORE) => sel - 1,
                (key::RIGHT, 0..3) => sel + 1,
                _ => sel,
            };
        }
        let col = sel % PICK_COLS;
        match k {
            key::LEFT if col > 0 => sel - 1,
            key::RIGHT if col < PICK_COLS - 1 && sel < PICK_DONE => sel + 1,
            key::UP if sel >= PICK_COLS => sel - PICK_COLS,
            key::DOWN if sel < 15 => (sel + PICK_COLS).min(PICK_DONE),
            _ => sel,
        }
    }

    /// `mask` with cell `sel` pressed: a role is the whole of it; a class joins or
    /// leaves the classes picked, the first one in place of a role.
    fn press(more: bool, mask: u32, sel: i32) -> (u32, Picked) {
        match (more, sel) {
            (false, PICK_MORE) => (mask, Picked::More),
            (false, _) => (ROLES[sel.clamp(0, 3) as usize].0, Picked::Done),
            (true, PICK_DONE) => (mask, Picked::Done),
            (true, 15..PICK_DONE) => (ROLES[sel as usize - 11].0, Picked::Done),
            _ => {
                let c = 1 << sel;
                if ROLES.iter().any(|r| r.0 == mask) {
                    return (c, Picked::Stay);
                }
                // the last one out: anyone, never closed unasked
                (if mask == c { ANY } else { mask ^ c }, Picked::Stay)
            }
        }
    }

    /// The page `more` opened, on the seat's own when it is there.
    fn turn(&mut self, vui: &Vui, r: &dyn Raster, mask: u32, more: bool) {
        self.more = more;
        let role = ROLES.iter().position(|r| r.0 == mask).map(|i| i as i32);
        self.sel = match (more, role) {
            (false, Some(i @ 0..4)) => i,
            (false, _) => 0,
            (true, Some(i @ 4..)) => i + 11,
            (true, Some(_)) => 0,
            (true, None) => mask.trailing_zeros().min(14) as i32,
        };
        self.window.init(vui, r, [320, 200], 624, if more { 16 } else { 10 }, 0);
        self.window.set_title(Some(&wide(if more { "Pick one or more" } else { "Who do you want?" })));
        self.window.open(true);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Page {
    #[default]
    Find,
    Players,
    Mine,
}

/// The window.
#[derive(Default)]
pub struct FinderWnd {
    page: Page,
    /// auto join, as the player last set it for itself: on, till it is turned off
    auto: bool,
    /// and as it is on the list of those looking, which another way there (the group search's
    /// Register, `/lfg on`) may have left off: no choice of the player's to keep
    live: Option<bool>,
    /// the welcome's card that is up (`finderwelcome`)
    welcome: Option<usize>,
    /// the list on the page: its first row, and how many it has
    list: (i32, i32),
    /// whose rows they are, whose is picked out, and those shown last
    ids: Vec<u32>,
    picked: Option<u32>,
    shown: Option<Vec<u32>>,
    /// when the rows shown last moved, but for the player's own turning them
    moved: Option<i64>,
    /// the seat of each of the group's players
    seats: Vec<usize>,
    sel: i32,
    top: i32,
    /// the seat My Group's first row is on
    seat: usize,
    /// the groups of the highest levels first, as the player last set it
    high: bool,
    draft: Listing,
    window: Window,
    picker: Option<Picker>,
    flash: KeyFlash,
    hits: Hits,
    edit: EditBox,
    editing: bool,
    now: i64,
    /// it was open before: what was set then stays
    opened: bool,
}

fn class_name(vui: &Vui, c: i32) -> String {
    vui.words.get(165 + c.clamp(0, 14), vui.language).to_string()
}

/// A seat's words: its role's, its class's, or how many classes.
fn seat_name(vui: &Vui, mask: u32) -> String {
    if let Some(r) = ROLES.iter().find(|r| r.0 == mask) {
        return lang::text(r.1).into_owned();
    }
    if mask.count_ones() == 1 {
        return class_name(vui, mask.trailing_zeros() as i32);
    }
    lang::fill("{} classes", &[&mask.count_ones().to_string()])
}

/// The crests a seat shows: its classes', at most three; a role has its word alone.
fn seat_classes(mask: u32) -> Vec<i32> {
    if ROLES.iter().any(|r| r.0 == mask) || mask.count_ones() > 3 {
        return Vec::new();
    }
    (0..15).filter(|c| mask & 1 << c != 0).collect()
}

/// Atlas entry `id` in its own shape, as large as fits the box of `size` at `at`,
/// in its middle.
fn fitted(vui: &Vui, r: &mut dyn Raster, id: i32, at: [i32; 2], size: [i32; 2]) {
    let e = vui.entry(id);
    let [w, h] = e.uv1.map(|v| v.max(1));
    // the wider side to the box's, never larger than it is
    let s = if w * size[1] > h * size[0] { [size[0], h * size[0] / w] } else { [w * size[1] / h, size[1]] };
    let s = if s[0] > w { [w, h] } else { s };
    r.stretch_blit(vui.entry_id(&e), e.flags, [at[0] + (size[0] - s[0]) / 2, at[1] + (size[1] - s[1]) / 2], s, e.uv0, e.uv1, 3, 1.0);
}

/// The icons a seat shows: its role's, else its classes' crests.
fn seat_icons(mask: u32) -> Vec<i32> {
    match ROLES.iter().find(|r| r.0 == mask) {
        Some(r) => vec![r.2],
        None => seat_classes(mask).into_iter().filter_map(|c| crate::startmenu::CLASS_ICONS.iter().find(|i| i.0 == c)).map(|i| i.1).collect(),
    }
}

/// Each player's seat, by the classes the seats want (the server's `finderSeating`): the
/// most that fit, the choosiest seats first; one that fits none, a closed seat, then the
/// one that wants the most.
fn seating(seats: [u32; SEATS], classes: &[u8]) -> Vec<usize> {
    fn go(seats: [u32; SEATS], classes: &[u8], at: &mut Vec<usize>, cost: u32, best: &mut (u32, Vec<usize>)) {
        let Some(&c) = classes.get(at.len()) else {
            if cost < best.0 {
                *best = (cost, at.clone());
            }
            return;
        };
        for (s, m) in seats.into_iter().enumerate() {
            if at.contains(&s) {
                continue;
            }
            let n = m.count_ones();
            let more = if m >> c.min(31) & 1 != 0 { n } else { 1032 - if n == 0 { 32 } else { n } };
            at.push(s);
            go(seats, classes, at, cost + more, best);
            at.pop();
        }
    }
    let mut best = (u32::MAX, Vec::new());
    go(seats, &classes[..classes.len().min(SEATS)], &mut Vec::new(), 0, &mut best);
    best.1
}

/// How long after a list's rows moved a press on them does nothing (ms): it was meant for
/// what was there before.
const SETTLE_MS: i64 = 400;

/// Every level, as a listing has it.
const EVERY: (u8, u8) = (1, 60);

/// The levels a group takes, in words.
fn levels(min: u8, max: u8) -> String {
    if (min, max) == EVERY {
        return lang::text("Levels: Any").into_owned();
    }
    lang::fill("Levels: {} to {}", &[&min.to_string(), &max.to_string()])
}

impl Listing {
    fn every_level(&self) -> bool {
        (self.min, self.max) == EVERY
    }
}

impl FinderWnd {
    /// The window opened: on those asking to join when there are any, else on the
    /// groups. What the player last set for its own group stays.
    pub fn open(&mut self, vui: &Vui, r: &dyn Raster, f: &Finder, v: &View) {
        // its own group first when it has one
        let asked = !f.standing.asking.is_empty();
        let mine = asked || f.standing.listed.is_some() || !f.standing.mates.is_empty();
        // a first opening's levels are near the player's own
        let draft = if !self.opened { Listing { max: 0, ..Default::default() } } else { std::mem::take(&mut self.draft) };
        let (page, sel) = if mine { (Page::Mine, if asked { ASKERS } else { 0 }) } else { (Page::Find, GROUPS) };
        *self = FinderWnd { page, high: self.high, draft, sel, auto: self.auto || !self.opened, opened: true, ..Default::default() };
        self.window.init(vui, r, [320, 218], 600, ROWS, 0);
        self.window.set_title(Some(&wide(TITLE)));
        self.window.open(true);
        self.take(f, v);
    }

    /// The window opened by `/lfg`: always on Find a Group, on Look for group
    /// for one who can press it.
    pub fn open_looking(&mut self, vui: &Vui, r: &dyn Raster, f: &Finder, v: &View) {
        self.open(vui, r, f, v);
        self.page = Page::Find;
        self.sel = if f.standing.alone() && f.standing.looking.is_none() { LOOK_ROW } else { GROUPS };
    }

    /// The window opened by the welcome: its cards, then the finder as `/lfg` opens it.
    pub fn open_welcome(&mut self, vui: &Vui, r: &dyn Raster, f: &Finder, v: &View) {
        self.open_looking(vui, r, f, v);
        self.welcome = Some(0);
    }

    pub fn welcoming(&self) -> bool {
        self.welcome.is_some()
    }

    /// Auto join as the page has it: the list's, while the player is on it.
    fn joins(&self) -> bool {
        self.live.unwrap_or(self.auto)
    }

    /// The listing the server keeps is the one shown, but while a seat is chosen.
    pub fn take(&mut self, f: &Finder, v: &View) {
        self.live = f.standing.looking;
        if self.picker.is_some() {
            return;
        }
        if let Some(l) = &f.standing.listed {
            self.draft = l.clone();
        } else if !self.draft.every_level() {
            (self.draft.min, self.draft.max) = (v.range.0 as u8, v.range.1 as u8);
        }
        let classes: Vec<u8> = f.standing.mates.iter().map(|m| m.class).collect();
        self.seats = seating(self.draft.seats, &classes);
    }

    /// Who has seat `i`.
    fn mate<'a>(&self, f: &'a Finder, i: usize) -> Option<&'a Mate> {
        self.seats.iter().position(|&s| s == i).and_then(|k| f.standing.mates.get(k))
    }

    /// Nothing over the page: no picker, no note being written.
    pub fn idle(&self) -> bool {
        self.picker.is_none() && !self.editing
    }

    /// The edit box is up.
    pub fn typing(&self) -> bool {
        self.editing
    }

    fn turn(&mut self) {
        (self.page, self.sel) = match self.page {
            Page::Find => (Page::Players, 0),
            Page::Players => (Page::Mine, 0),
            Page::Mine => (Page::Find, GROUPS),
        };
        self.turned();
        self.top = 0;
        self.window.reset_tick_pulse(self.now);
    }

    /// Another list, or another part of it, by the player's own press.
    fn turned(&mut self) {
        (self.picked, self.shown) = (None, None);
        self.ids.clear();
    }

    /// The rows of the list drawn next, `ids`' from row `first` on; the one picked out
    /// is still picked out where it is now.
    fn rows(&mut self, ids: Vec<u32>, first: i32) {
        if let Some(id) = self.picked.take()
            && self.sel >= first
            && let Some(i) = ids.iter().position(|&o| o == id)
        {
            self.sel = first + i as i32;
        }
        self.list = (first, ids.len() as i32);
        self.ids = ids;
    }

    /// Whose row is picked out, as it was drawn.
    fn chosen(&self) -> Option<u32> {
        usize::try_from(self.sel - self.list.0).ok().and_then(|i| self.ids.get(i)).copied()
    }

    /// The player's change to its listing: sent at once when it is up.
    fn change(&self, f: &Finder) -> Option<FinderUp> {
        f.standing.listed.is_some().then(|| FinderUp::List(self.draft.clone()))
    }

    /// A pointer at frame point `p`: the keys to press. What is a button does what it
    /// says at once; the rest of a row selects it.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        if self.editing {
            return self.edit.point(p).flatten().into_iter().collect();
        }
        if let Some(k) = &mut self.picker {
            return match k.hits.at(p) {
                None => vec![key::TRIANGLE],
                Some(-1) => Vec::new(),
                Some(i) => {
                    k.sel = i;
                    vec![key::CROSS]
                }
            };
        }
        let Some(hit) = self.hits.at(p) else { return Vec::new() };
        if self.welcome.is_some() {
            return vec![if hit == LATER { key::TRIANGLE } else { key::CROSS }];
        }
        self.picked = None;
        match hit {
            FIND_TAB..=MINE_TAB => vec![key::CIRCLE; (hit - FIND_TAB - self.page as i32).rem_euclid(3) as usize],
            ABOVE | BELOW => {
                self.shown = None;
                let (first, n) = self.list;
                self.sel = first + if hit == ABOVE { (self.top - LIST_ROWS).max(0) } else { (self.top + 2 * LIST_ROWS).min(n) - 1 };
                vec![MOVED]
            }
            CLOSE => vec![key::TRIANGLE],
            NO.. => {
                self.sel = hit - NO;
                vec![key::SQUARE]
            }
            YES.. => {
                self.sel = hit - YES;
                vec![key::CROSS]
            }
            SEAT.. => {
                self.sel = SEAT_ROW;
                self.seat = (hit - SEAT) as usize;
                vec![key::CROSS]
            }
            _ => {
                self.sel = hit;
                self.window.reset_tick_pulse(self.now);
                vec![MOVED]
            }
        }
    }

    /// A key: the edit box's, the picker's, or the page's.
    pub fn key(&mut self, vui: &Vui, r: &mut dyn Raster, f: &Finder, v: &View, k: i32, down: bool, cues: &mut Vec<i32>) -> Option<FinderUp> {
        let now = v.now;
        if self.editing {
            if !down {
                self.edit.key_up(k);
                return None;
            }
            match self.edit.key(vui, r, k, now, cues) {
                EditUp::Done(_) => {
                    self.editing = false;
                    self.draft.note = String::from_utf16_lossy(&self.edit.text).trim().to_string();
                    return self.change(f);
                }
                EditUp::Cancel => self.editing = false,
                EditUp::None => {}
            }
            return None;
        }
        let k = match k {
            17 => key::LEFT,
            18 => key::RIGHT,
            19 => key::UP,
            20 => key::DOWN,
            13 => key::CROSS,
            27 => key::TRIANGLE,
            81 | 113 => key::SQUARE,
            k => k,
        };
        if let Some(card) = self.welcome {
            if !down {
                return None;
            }
            let last = crate::finderwelcome::CARDS.len() - 1;
            self.welcome = match k {
                key::TRIANGLE => {
                    cues.push(8);
                    self.welcome = None;
                    return Some(FinderUp::Close);
                }
                key::CROSS if card == last => {
                    self.moved = Some(now); // a second press is not Look for group's
                    None
                }
                key::CROSS | key::RIGHT => Some((card + 1).min(last)),
                key::LEFT => Some(card.saturating_sub(1)),
                _ => return None,
            };
            cues.push(if self.welcome == Some(card) { 9 } else { 11 });
            return None;
        }
        if let Some(p) = &mut self.picker {
            if !down {
                return None;
            }
            let mut done = false;
            match k {
                key::LEFT | key::RIGHT | key::UP | key::DOWN => {
                    let to = Picker::moved(p.more, p.sel, k);
                    cues.push(if to == p.sel { 9 } else { 11 });
                    p.sel = to;
                }
                key::CROSS => {
                    cues.push(11);
                    let seat = &mut self.draft.seats[p.seat];
                    let next;
                    (*seat, next) = Picker::press(p.more, *seat, p.sel);
                    let mask = *seat;
                    done = next == Picked::Done;
                    if next == Picked::More {
                        p.turn(vui, r, mask, true);
                    }
                }
                key::TRIANGLE | key::CIRCLE => {
                    cues.push(8);
                    done = true;
                }
                _ => {}
            }
            if done {
                self.picker = None;
                return self.change(f).filter(|u| *u != FinderUp::List(f.standing.listed.clone().unwrap_or_default()));
            }
            return None;
        }
        // a setting's other side: turned, never held
        if self.page == Page::Mine && self.setup(f) && matches!(self.sel, LEVEL_ROW | AUTO_ROW) && matches!(k, key::LEFT | key::RIGHT) {
            return if down { self.press_mine(vui, r, f, v, true, cues) } else { None };
        }
        if self.page == Page::Find && matches!(k, key::LEFT | key::RIGHT) {
            if down {
                self.sort(cues);
            }
            return None;
        }
        if matches!(k, key::LEFT | key::RIGHT | key::UP | key::DOWN) {
            if down { self.flash.press(k as u8) } else { self.flash.release(k as u8) }
            return None;
        }
        if !down {
            return None;
        }
        if matches!(k, key::CROSS | key::SQUARE) && self.moved.is_some_and(|at| (0..SETTLE_MS).contains(&(now - at))) {
            return None;
        }
        match k {
            key::TRIANGLE => {
                cues.push(8);
                return Some(FinderUp::Close);
            }
            key::CIRCLE => {
                cues.push(11);
                self.turn();
            }
            key::CROSS | key::SQUARE if self.page == Page::Mine => return self.press_mine(vui, r, f, v, k == key::CROSS, cues),
            key::CROSS => {
                if self.page == Page::Find && self.sel == SORT_ROW {
                    self.sort(cues);
                    return None;
                }
                let looking = f.standing.looking.is_some();
                let up = match (self.page, self.sel) {
                    (Page::Players, _) => self.chosen().and_then(|id| f.players.iter().find(|l| l.id == id)).filter(|l| f.standing.may && !l.invited && !l.refused).map(|l| FinderUp::Invite(l.id)),
                    (_, LOOK_ROW) if f.standing.alone() => Some(if looking { FinderUp::LookOff } else { FinderUp::Look(self.joins()) }),
                    (_, LOOK_AUTO_ROW) if f.standing.alone() => {
                        self.auto = !self.joins();
                        self.live = looking.then_some(self.auto);
                        cues.push(11);
                        return looking.then_some(FinderUp::Look(self.auto));
                    }
                    _ if !f.standing.mates.is_empty() => None,
                    _ => self.chosen().and_then(|id| f.groups.iter().find(|g| g.id == id)).and_then(action).map(|a| a.1),
                };
                cues.push(if up.is_some() { 11 } else { 9 });
                return up;
            }
            _ => {}
        }
        None
    }

    /// ✕ on My Group, or □ (`yes` false), which only turns down one asking.
    fn press_mine(&mut self, vui: &Vui, r: &dyn Raster, f: &Finder, v: &View, yes: bool, cues: &mut Vec<i32>) -> Option<FinderUp> {
        if !self.may(f) {
            cues.push(9);
            return None;
        }
        if !self.setup(f) {
            let asker = self.chosen().and_then(|id| f.standing.asking.iter().find(|a| a.id == id));
            let up = match (asker, self.sel) {
                (Some(a), _) => Some(if yes { FinderUp::LetIn(a.id) } else { FinderUp::TurnDown(a.id) }),
                (_, STOP_ROW) if yes => Some(FinderUp::Unlist),
                (_, LISTED_AUTO_ROW) if yes => {
                    self.draft.at_once = !self.draft.at_once;
                    self.change(f)
                }
                _ => None,
            };
            cues.push(if up.is_some() { 11 } else { 9 });
            return up;
        }
        if !yes {
            cues.push(9);
            return None;
        }
        match self.sel {
            SEAT_ROW => {
                if self.mate(f, self.seat).is_some() {
                    cues.push(9); // taken
                    return None;
                }
                let mask = self.draft.seats[self.seat];
                let mut p = Picker { seat: self.seat, more: false, sel: 0, window: Window::default(), hits: Hits::default() };
                p.turn(vui, r, mask, false);
                self.picker = Some(p);
                self.flash.reset(); // a held arrow's release goes to it
            }
            LEVEL_ROW => (self.draft.min, self.draft.max) = if self.draft.every_level() { (v.range.0 as u8, v.range.1 as u8) } else { EVERY },
            AUTO_ROW => self.draft.at_once = !self.draft.at_once,
            NOTE_ROW => {
                edit_field(&mut self.edit, 2, false, NOTE_MOST, [320, 190], &wide(&self.draft.note), v.now);
                self.editing = true;
                self.flash.reset();
            }
            GO_ROW => {
                cues.push(11);
                (self.sel, self.top) = (REST_ROW, 0);
                self.turned();
                return Some(FinderUp::List(self.draft.clone()));
            }
            _ => return None,
        }
        cues.push(11);
        None
    }

    /// My Group is being set up, not listed.
    fn setup(&self, f: &Finder) -> bool {
        f.standing.listed.is_none()
    }

    fn may(&self, f: &Finder) -> bool {
        f.standing.may || f.standing.listed.is_some()
    }

    /// The groups the other way round, from the top; on the order's own row, it stays there.
    fn sort(&mut self, cues: &mut Vec<i32>) {
        self.high = !self.high;
        self.sel = self.sel.min(GROUPS);
        self.top = 0;
        self.turned();
        cues.push(11);
    }

    /// ◄ ► as they are held: the seat.
    fn sideways(&mut self, f: &Finder, cues: &mut Vec<i32>) {
        for (k, by) in [(key::LEFT, -1), (key::RIGHT, 1)] {
            if !self.flash.pulse(k as u8) {
                continue;
            }
            let was = self.seat;
            if self.page == Page::Mine && self.may(f) && self.setup(f) && self.sel == SEAT_ROW {
                self.seat = (self.seat as i32 + by).clamp(0, SEATS as i32 - 1) as usize;
            }
            cues.push(if self.seat == was { 9 } else { 11 });
        }
    }

    /// The window: the pages' names, the page, what the buttons do; then the picker
    /// or the edit box.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, f: &Finder, v: &View, cues: &mut Vec<i32>) {
        self.now = v.now;
        self.hits.clear();
        crate::ui::window_backdrop(vui, r, 642);
        self.window.draw(vui, r);
        if let Some(card) = self.welcome {
            return self.draw_welcome(vui, r, card);
        }
        let [x0, y0] = origin(&self.window, vui, r);
        let n = f.standing.asking.len();
        let players = f.players.len();
        let players = if players > 0 { lang::fill("Players ({})", &[&players.to_string()]) } else { lang::text("Players").into_owned() };
        let mine = if n > 0 { lang::fill("My Group ({})", &[&n.to_string()]) } else { lang::text("My Group").into_owned() };
        for (i, (page, name)) in [(Page::Find, lang::text("Find a Group").into_owned()), (Page::Players, players), (Page::Mine, mine)].into_iter().enumerate() {
            let x = x0 + 182 * i as i32;
            self.button(vui, r, &name, [x, y0, x + 176, y0 + 24], FIND_TAB + i as i32, self.page == page);
        }
        let (count, does) = if self.page == Page::Find {
            self.draw_groups(vui, r, f, v)
        } else if self.page == Page::Players {
            self.draw_players(vui, r, f, v)
        } else if !self.may(f) {
            let line = if f.standing.mates.len() >= SEATS { "Your group is full." } else { "You're in a group. Its leader can list it here." };
            say(vui, r, &lang::text(line), [x0, y0 + 130], WIDE, UI_COLORS[0], 1);
            (0, Vec::new())
        } else if self.setup(f) {
            self.draw_setup(vui, r, f, v)
        } else {
            self.draw_listed(vui, r, f, v)
        };
        if crate::settings::pc_mode() {
            // a mouse has the buttons themselves
            let y = self.window.row_center(vui, r, ROWS - 1)[1] + 2;
            self.button(vui, r, &lang::text("Close"), [x0 + WIDE - 110, y - 13, x0 + WIDE, y + 13], CLOSE, false);
        } else {
            let does: String = does.iter().map(|(glyph, s)| format!("|{glyph}{}   ", lang::text(s))).collect();
            let does = wide(&format!("{does}|c{}   |t{}", lang::text("Next page"), lang::text("Close")));
            lang::plain(|| self.window.text_box(vui, r, &does, 30, ROWS - 1, WIDE, 1, UI_COLORS[0], 2));
        }
        if let Some(p) = &mut self.picker {
            draw_picker(vui, r, p, self.draft.seats[p.seat]);
        }
        if self.editing {
            self.edit.draw(vui, r, v.now, cues);
        }
        self.sideways(f, cues);
        let was = self.sel;
        step(&mut self.flash, &mut self.sel, count, &mut self.window, v.now, cues);
        if self.sel != was {
            self.shown = None; // turned by the player
        }
        if self.page == Page::Find && !f.standing.alone() {
            self.sel = self.sel.max(SORT_ROW); // the rows over them are not shown
        }
        self.picked = self.chosen();
        if f.waiting {
            self.shown = None; // the first list moves nothing
        }
    }

    /// The welcome's card `card`: the picture, its headline, its words, which of them it is,
    /// and the buttons.
    fn draw_welcome(&mut self, vui: &Vui, r: &mut dyn Raster, card: usize) {
        use crate::finderwelcome::{CARDS, SIZE, WHERE};
        let [x0, y0] = origin(&self.window, vui, r);
        let (c, last) = (&CARDS[card], card + 1 == CARDS.len());
        let [w, h] = [WIDE, WIDE * SIZE[1] / SIZE[0]];
        vui.fill_rectangle(r, [[x0 - 2, y0 - 2], [x0 + w + 2, y0 + h + 2]], EDGE);
        r.stretch_blit(c.id, 0, [x0, y0], [w, h], [0, 0], SIZE, 3, 1.0);
        // the headline, larger where the language leaves it room
        let title = wide(&lang::text(c.title));
        let wide_as = vui.string_width(r, &title).max(1);
        let scale = (WIDE as f32 / wide_as as f32).clamp(0.6, 1.5);
        let at = [x0 as f32 + (WIDE as f32 - wide_as as f32 * scale) / 2.0, (y0 + h + 10) as f32];
        r.draw_string_scaled(at, UI_COLORS[0], &title, scale);
        say(vui, r, &lang::text(c.words), [x0, y0 + h + 48], WIDE, UI_COLORS[0], 1);
        if last {
            say(vui, r, &lang::text(WHERE), [x0, y0 + h + 68], WIDE, UI_COLORS[0], 1);
        }
        let y = self.window.row_center(vui, r, ROWS - 1)[1] - 2;
        for i in 0..CARDS.len() as i32 {
            let x = x0 + 14 + 20 * i;
            cell(vui, r, [x, y - 5, x + 11, y + 6], if i == card as i32 { GOLD } else { SOFT });
        }
        let on = [x0 + WIDE - 190, y - 15, x0 + WIDE, y + 15];
        self.button(vui, r, &lang::text(if last { "Open Group Finder" } else { "Next" }), on, ON, true);
        outline(vui, r, on);
        self.button(vui, r, &lang::text("Not now"), [x0 + WIDE - 300, y - 15, x0 + WIDE - 198, y + 15], LATER, false);
    }

    /// A button: its words in the middle of a plate, gold when `on`.
    fn button(&mut self, vui: &Vui, r: &mut dyn Raster, s: &str, a: [i32; 4], hit: i32, on: bool) {
        cell(vui, r, a, if on { GOLD } else { PLATE });
        say(vui, r, s, [a[0] + 2, (a[1] + a[3]) / 2], a[2] - a[0] - 4, UI_COLORS[0], 1);
        self.hits.push(a, hit);
    }

    /// A setting that is on or off, gold when it is on.
    fn switch(&mut self, vui: &Vui, r: &mut dyn Raster, on: bool, a: [i32; 4], line: i32) {
        self.button(vui, r, &lang::text(if on { "Auto join: On" } else { "Auto join: Off" }), a, YES + line, on);
        if self.sel == line {
            outline(vui, r, a);
        }
    }

    /// A list of `n` at `at`, its rows from `first` on: the rows shown kept round the one
    /// picked out, and what shows there are more: the game's bar, or in the PC interface,
    /// which has none, a button at each end there is more past. Its rows' width.
    fn listed(&mut self, vui: &Vui, r: &mut dyn Raster, [x0, y]: [i32; 2], n: i32, first: i32) -> i32 {
        self.top = self.top.clamp(0, (n - LIST_ROWS).max(0));
        let at = self.sel - first;
        if (0..n).contains(&at) {
            self.top = self.top.clamp((at - LIST_ROWS + 1).max(0), at);
        }
        let shown: Vec<u32> = self.ids.iter().skip(self.top as usize).take(LIST_ROWS as usize).copied().collect();
        if self.shown.as_ref().is_some_and(|s| *s != shown) {
            self.moved = Some(self.now);
        }
        self.shown = Some(shown);
        if n <= LIST_ROWS {
            return WIDE;
        }
        let high = LIST_ROWS * ROW_H - 4;
        if r.native_list_scrollbars() {
            self.window.draw_vscroll(vui, r, [x0 + WIDE - 12, y], high, self.top as f32 / (n - LIST_ROWS) as f32);
            return WIDE - 20;
        }
        for (hit, up, left) in [(ABOVE, true, self.top), (BELOW, false, n - LIST_ROWS - self.top)] {
            if left > 0 {
                let top = if up { y } else { y + high - 88 };
                let a = [x0 + WIDE - 28, top, x0 + WIDE, top + 88];
                self.button(vui, r, "", a, hit, false);
                arrow(vui, r, [(a[0] + a[2]) / 2, top + if up { 26 } else { 62 }], up);
                say(vui, r, &format!("+{left}"), [a[0], top + if up { 54 } else { 32 }], 28, UI_COLORS[0], 2);
            }
        }
        WIDE - 34
    }

    /// A player's row: its class, its name, its level, and room at the right for buttons.
    fn person(&mut self, vui: &Vui, r: &mut dyn Raster, a: [i32; 4], line: i32, class: u8, name: &str, under: &str) {
        row(vui, r, a, self.sel == line);
        self.hits.push(a, line);
        icons(vui, r, &[class_icon(class as i32)], [a[0] + 4, a[1] + 5, a[0] + 84, a[3] - 5]);
        say(vui, r, name, [a[0] + 90, a[1] + 12], 240, UI_COLORS[0], 0);
        say(vui, r, under, [a[0] + 90, a[1] + 29], 280, UI_COLORS[2], 0);
    }

    /// Looking for a group, then the groups: a line a group's leader, its note under it,
    /// and the button.
    fn draw_groups(&mut self, vui: &Vui, r: &mut dyn Raster, f: &Finder, v: &View) -> (i32, Vec<(char, &'static str)>) {
        let [x0, y0] = origin(&self.window, vui, r);
        let groups = f.shown(self.high);
        let n = groups.len() as i32;
        let alone = f.standing.alone();
        self.rows(groups.iter().map(|g| g.id).collect(), GROUPS);
        // the last row gone, the one before it; none left, what is over them
        if self.sel >= GROUPS + n {
            self.sel = if n > 0 { GROUPS + n - 1 } else if alone && !f.waiting { LOOK_ROW } else { GROUPS };
        }
        if !alone && self.sel < SORT_ROW {
            self.sel = GROUPS;
        }
        let mut y = y0 + 38;
        let looking = f.standing.looking.is_some();
        if alone {
            let a = [x0, y, x0 + 358, y + 28];
            self.button(vui, r, &lang::text(if looking { "Stop looking" } else { "Look for group" }), a, YES + LOOK_ROW, !looking);
            if self.sel == LOOK_ROW {
                outline(vui, r, a);
            }
            self.switch(vui, r, self.joins(), [x0 + 364, y, x0 + WIDE, y + 28], LOOK_AUTO_ROW);
            y += 38;
        }
        // one in a group may look, and join none till it leaves its own
        let grouped = !f.standing.mates.is_empty();
        if grouped {
            say(vui, r, &lang::text("You're in a group. Leave it to join another."), [x0 + 4, y + 11], WIDE - 8, UI_COLORS[2], 0);
            y += 28;
        }
        say(vui, r, &lang::text("Groups looking for players"), [x0 + 4, y + 11], 340, UI_COLORS[0], 0);
        let a = [x0 + 364, y, x0 + WIDE, y + 22];
        self.button(vui, r, &lang::text(if self.high { "Level: High to Low" } else { "Level: Low to High" }), a, YES + SORT_ROW, false);
        if self.sel == SORT_ROW {
            outline(vui, r, a);
        }
        let y = y + 28;
        let end = self.listed(vui, r, [x0, y], n, GROUPS);
        let mut does = match self.sel {
            LOOK_ROW => vec![('x', if looking { "Stop looking" } else { "Look for group" })],
            LOOK_AUTO_ROW => vec![('x', "Auto join")],
            SORT_ROW => vec![('x', "Sort")],
            _ => Vec::new(),
        };
        if n == 0 {
            let s = if f.waiting {
                "Looking..."
            } else if looking && self.joins() {
                "You're on the list. You'll join the first group that fits."
            } else if looking {
                "You're on the list. Groups can invite you."
            } else {
                "No groups are looking for players right now."
            };
            say(vui, r, &lang::text(s), [x0, y + 60], WIDE, UI_COLORS[0], 1);
            if !f.waiting && !looking && !grouped {
                self.button(vui, r, &lang::text("Start my own group"), [x0 + 150, y + 86, x0 + 390, y + 116], MINE_TAB, false);
            }
        }
        for (k, i) in (self.top..n.min(self.top + LIST_ROWS)).enumerate() {
            let (g, top) = (groups[i as usize], y + k as i32 * ROW_H);
            let line = GROUPS + i;
            row(vui, r, [x0, top, x0 + end, top + ROW_H - 4], line == self.sel);
            self.hits.push([x0, top, x0 + end, top + ROW_H - 4], line);
            let act = action(g).filter(|_| !grouped);
            let w = end - if act.is_some() { 108 } else if grouped { 20 } else { 152 };
            let mid = top + if g.note.is_empty() { 20 } else { 12 };
            say(vui, r, &g.name, [x0 + 10, mid], 200, UI_COLORS[0], 0);
            say(vui, r, &levels(g.min, g.max), [x0 + 216, mid], w - 206, UI_COLORS[0], 0);
            say(vui, r, &g.note, [x0 + 10, top + 29], w, UI_COLORS[2], 0);
            if let Some((s, _)) = act {
                self.button(vui, r, &lang::text(s), [x0 + end - 90, top + 6, x0 + end - 6, top + ROW_H - 10], YES + line, !g.asked);
                if line == self.sel {
                    does.push(('x', s));
                }
            } else if !grouped {
                let why = if (g.min as i32..=g.max as i32).contains(&v.level) { "Not your class" } else { "Not your level" };
                say(vui, r, &lang::text(why), [x0 + end - 136, top + 20], 128, UI_COLORS[2], 1);
            }
        }
        (GROUPS + n.max(1), does)
    }

    /// The players looking for a group, and Invite.
    fn draw_players(&mut self, vui: &Vui, r: &mut dyn Raster, f: &Finder, v: &View) -> (i32, Vec<(char, &'static str)>) {
        let [x0, y0] = origin(&self.window, vui, r);
        let players = f.near(v.level);
        let n = players.len() as i32;
        self.rows(players.iter().map(|l| l.id).collect(), 0);
        self.sel = self.sel.min(n - 1).max(0);
        say(vui, r, &lang::text("Looking for a group"), [x0 + 4, y0 + 43], 400, UI_COLORS[0], 0);
        let y = y0 + 62;
        let end = self.listed(vui, r, [x0, y], n, 0);
        if n == 0 {
            say(vui, r, &lang::text(if f.waiting { "Looking..." } else { "No one else is looking for a group." }), [x0, y + 70], WIDE, UI_COLORS[0], 1);
        }
        if !f.standing.may {
            let s = if f.standing.mates.len() >= SEATS { "Your group is full. You can invite once a spot opens." } else { "Only your group's leader can invite." };
            say(vui, r, &lang::text(s), [x0, y + LIST_ROWS * ROW_H + 8], WIDE, UI_COLORS[2], 1);
        }
        let mut does = Vec::new();
        for (k, i) in (self.top..n.min(self.top + LIST_ROWS)).enumerate() {
            let (l, top) = (players[i as usize], y + k as i32 * ROW_H);
            let under = lang::fill("Level {} {}", &[&l.level.to_string(), &class_name(vui, l.class as i32)]);
            let under = if l.auto { format!("{under}, {}", lang::text("auto join")) } else { under };
            self.person(vui, r, [x0, top, x0 + end, top + ROW_H - 4], i, l.class, &l.name, &under);
            let a = [x0 + end - 102, top + 6, x0 + end - 6, top + ROW_H - 10];
            if l.invited || l.refused {
                say(vui, r, &lang::text(if l.invited { "Invited" } else { "Said no" }), [a[0], (a[1] + a[3]) / 2], 96, UI_COLORS[2], 1);
            } else if f.standing.may {
                self.button(vui, r, &lang::text("Invite"), a, YES + i, true);
                if i == self.sel {
                    does.push(('x', "Invite"));
                }
            }
        }
        (n, does)
    }

    /// My Group being set up: who it wants, a note, and the button that lists it.
    fn draw_setup(&mut self, vui: &Vui, r: &mut dyn Raster, f: &Finder, _: &View) -> (i32, Vec<(char, &'static str)>) {
        let [x0, y0] = origin(&self.window, vui, r);
        self.sel = self.sel.clamp(0, GO_ROW);
        say(vui, r, &lang::text("Who do you want?"), [x0, y0 + 43], WIDE, UI_COLORS[0], 1);
        for i in 0..SEATS {
            let a = [x0 + 182 * i as i32, y0 + 58, x0 + 182 * i as i32 + 176, y0 + 116];
            let mate = self.mate(f, i);
            let on = self.sel == SEAT_ROW && self.seat == i;
            let mask = self.draft.seats[i];
            let (icon, name) = match mate {
                Some(m) => (class_icon(m.class as i32), m.name.clone()),
                None => (seat_icons(mask), seat_name(vui, mask)),
            };
            if mate.is_some() {
                row(vui, r, a, false);
            } else {
                cell(vui, r, a, if on { GOLD } else { PLATE });
            }
            icons(vui, r, &[icon], [a[0] + 40, a[1] + 5, a[2] - 40, a[1] + 33]);
            say(vui, r, &name, [a[0] + 4, a[1] + 43], 168, UI_COLORS[0], 1);
            self.hits.push(a, SEAT + i as i32);
        }
        // the note, a box to write in
        let a = [x0, y0 + 126, x0 + WIDE, y0 + 152];
        cell(vui, r, a, PICKED);
        if self.sel == NOTE_ROW {
            outline(vui, r, a);
        }
        let (s, ink) = if self.draft.note.is_empty() { (lang::text("Add a note (optional)").into_owned(), UI_COLORS[2]) } else { (self.draft.note.clone(), UI_COLORS[0]) };
        say(vui, r, &s, [a[0] + 10, y0 + 139], WIDE - 20, ink, 0);
        self.hits.push(a, YES + NOTE_ROW);
        // the levels taken, and auto join
        let d = &self.draft;
        let level = levels(d.min, d.max);
        let a = [x0, y0 + 162, x0 + 268, y0 + 188];
        self.button(vui, r, &level, a, YES + LEVEL_ROW, false);
        if self.sel == LEVEL_ROW {
            outline(vui, r, a);
        }
        self.switch(vui, r, self.draft.at_once, [x0 + 272, y0 + 162, x0 + WIDE, y0 + 188], AUTO_ROW);
        let go = [x0 + 150, y0 + 206, x0 + 390, y0 + 238];
        self.button(vui, r, &lang::text("List my group"), go, YES + GO_ROW, true);
        if self.sel == GO_ROW {
            outline(vui, r, go);
        }
        let s = if self.draft.at_once { "Auto join: players who fit join without asking." } else { "You'll say yes or no to each player who asks." };
        say(vui, r, &lang::text(s), [x0, y0 + 254], WIDE, UI_COLORS[2], 1);
        (GO_ROW + 1, vec![('x', "Select")])
    }

    /// My Group while it is listed: those who want to join, and the button that ends
    /// it.
    fn draw_listed(&mut self, vui: &Vui, r: &mut dyn Raster, f: &Finder, _: &View) -> (i32, Vec<(char, &'static str)>) {
        let [x0, y0] = origin(&self.window, vui, r);
        let asking = &f.standing.asking;
        let n = asking.len() as i32;
        self.rows(asking.iter().map(|a| a.id).collect(), ASKERS);
        // the last one answered: never on to Stop looking, which the next press would do
        if self.sel >= ASKERS + n {
            self.sel = if n > 0 { ASKERS + n - 1 } else { REST_ROW };
        }
        let y = y0 + 32;
        say(vui, r, &lang::text(if n > 0 { "They want to join" } else { "Your group is listed" }), [x0 + 4, y + 13], 230, UI_COLORS[0], 0);
        self.switch(vui, r, self.draft.at_once, [x0 + WIDE - 304, y, x0 + WIDE - 154, y + 26], LISTED_AUTO_ROW);
        let stop = [x0 + WIDE - 150, y, x0 + WIDE, y + 26];
        self.button(vui, r, &lang::text("Stop listing"), stop, YES + STOP_ROW, false);
        if self.sel == STOP_ROW {
            outline(vui, r, stop);
        }
        let y = y + 34;
        if n == 0 {
            let s = if self.draft.at_once { "Players who fit will join without asking." } else { "You'll see players here when they ask to join." };
            say(vui, r, &lang::text(s), [x0, y + 70], WIDE, UI_COLORS[0], 1);
            // alike told once: "Healer x2, Anyone"
            let mut wanted: Vec<(u32, i32)> = Vec::new();
            for m in (0..SEATS).filter(|&i| self.draft.seats[i] != 0 && self.mate(f, i).is_none()).map(|i| self.draft.seats[i]) {
                match wanted.iter_mut().find(|w| w.0 == m) {
                    Some(w) => w.1 += 1,
                    None => wanted.push((m, 1)),
                }
            }
            let open: Vec<String> = wanted.iter().map(|&(m, n)| if n > 1 && m != ANY { format!("{} x{n}", seat_name(vui, m)) } else { seat_name(vui, m) }).collect();
            say(vui, r, &lang::fill("Wanted: {}", &[&open.join(", ")]), [x0, y + 94], WIDE, UI_COLORS[2], 1);
        }
        let end = self.listed(vui, r, [x0, y], n, ASKERS);
        for (k, i) in (self.top..n.min(self.top + LIST_ROWS)).enumerate() {
            let (a, top) = (&asking[i as usize], y + k as i32 * ROW_H);
            let under = lang::fill("Level {} {}", &[&a.level.to_string(), &class_name(vui, a.class as i32)]);
            self.person(vui, r, [x0, top, x0 + end, top + ROW_H - 4], ASKERS + i, a.class, &a.name, &under);
            self.button(vui, r, &lang::text("Yes"), [x0 + end - 176, top + 6, x0 + end - 94, top + ROW_H - 10], YES + ASKERS + i, true);
            self.button(vui, r, &lang::text("No"), [x0 + end - 88, top + 6, x0 + end - 6, top + ROW_H - 10], NO + ASKERS + i, false);
        }
        let does = match self.sel {
            REST_ROW => Vec::new(),
            STOP_ROW => vec![('x', "Stop listing")],
            LISTED_AUTO_ROW => vec![('x', "Auto join")],
            _ => vec![('x', "Yes"), ('s', "No")],
        };
        (ASKERS + n, does)
    }
}

/// The page's top left inside the frame.
fn origin(w: &Window, vui: &Vui, r: &dyn Raster) -> [i32; 2] {
    [w.top_left()[0] + 30, w.row_center(vui, r, 0)[1] - 11]
}

/// A cell of a table, or a button: an edge, and `c` in it. Cells side by side share
/// their edge.
fn cell(vui: &Vui, r: &mut dyn Raster, a: [i32; 4], c: [f32; 4]) {
    vui.fill_rectangle(r, [[a[0], a[1]], [a[2], a[3]]], EDGE);
    vui.fill_rectangle(r, [[a[0] + 1, a[1] + 1], [a[2] - 1, a[3] - 1]], c);
}

/// A second edge inside a button's: the keys are on it.
fn outline(vui: &Vui, r: &mut dyn Raster, a: [i32; 4]) {
    for [x0, y0, x1, y1] in [[a[0], a[1], a[2], a[1] + 3], [a[0], a[3] - 3, a[2], a[3]], [a[0], a[1], a[0] + 3, a[3]], [a[2] - 3, a[1], a[2], a[3]]] {
        vui.fill_rectangle(r, [[x0, y0], [x1, y1]], EDGE);
    }
}

/// A row of a list: a soft ground, brighter when it is picked out.
fn row(vui: &Vui, r: &mut dyn Raster, a: [i32; 4], on: bool) {
    vui.fill_rectangle(r, [[a[0], a[1]], [a[2], a[3]]], if on { PICKED } else { SOFT });
}

/// `s` as much of it as fits `w`, ended in "..." when it does not.
fn fit(vui: &Vui, r: &dyn Raster, s: &str, w: i32) -> Vec<u16> {
    let mut t = wide(s);
    if vui.string_width(r, &t) > w {
        let dots = wide("...");
        while !t.is_empty() && vui.string_width(r, &t) + vui.string_width(r, &dots) > w {
            t.pop();
        }
        t.extend(dots);
    }
    t
}

/// One line of text, as it is, its middle at `at`'s height, from `at` over `w`: 0 at
/// its left, 1 in its middle, 2 in its middle and never cut.
fn say(vui: &Vui, r: &mut dyn Raster, s: &str, at: [i32; 2], w: i32, c: [f32; 4], place: u32) {
    let t = if place == 2 { wide(s) } else { fit(vui, r, s, w) };
    let x = if place > 0 { at[0] + (w - vui.string_width(r, &t)) / 2 } else { at[0] };
    lang::plain(|| vui.draw_centered_string_ex(r, &t, x, at[1], c, 1, false));
}

/// The icon of a class.
fn class_icon(class: i32) -> Vec<i32> {
    crate::startmenu::CLASS_ICONS.iter().filter(|k| k.0 == class).map(|k| k.1).collect()
}

/// Icons side by side in the middle of `a`.
fn icons(vui: &Vui, r: &mut dyn Raster, seats: &[Vec<i32>], a: [i32; 4]) {
    let ids: Vec<i32> = seats.iter().flatten().copied().collect();
    let each = ((a[2] - a[0]) / ids.len().max(1) as i32).min(56);
    let x = (a[0] + a[2] - each * ids.len() as i32) / 2;
    for (k, &id) in ids.iter().enumerate() {
        fitted(vui, r, id, [x + each * k as i32 + 1, a[1]], [each - 2, a[3] - a[1]]);
    }
}

/// What ✕ and its button do with a group: nothing for one that would not take the
/// player.
fn action(g: &Group) -> Option<(&'static str, FinderUp)> {
    if g.asked {
        Some(("Cancel", FinderUp::TakeBack(g.id)))
    } else if g.fits {
        Some((if g.at_once { "Join" } else { "Ask" }, FinderUp::Join(g.id)))
    } else {
        None
    }
}

/// The page's width, the window's rows, and a list's row's height.
const WIDE: i32 = 540;
const ROWS: i32 = 19;
const ROW_H: i32 = 46;
/// The fills (opaque, whatever their alpha): edges, a row, a button, a row picked
/// out, and what is on or to be pressed first.
const EDGE: [f32; 4] = [0.35, 0.29, 0.20, 1.0];
const SOFT: [f32; 4] = [0.75, 0.70, 0.58, 1.0];
const PLATE: [f32; 4] = [0.83, 0.78, 0.66, 1.0];
const PICKED: [f32; 4] = [0.95, 0.91, 0.80, 1.0];
const GOLD: [f32; 4] = [0.90, 0.72, 0.30, 1.0];

/// A small arrow up or down, its middle at `at`.
fn arrow(vui: &Vui, r: &mut dyn Raster, at: [i32; 2], up: bool) {
    for i in 0..6 {
        let y = at[1] - 6 + 2 * if up { i } else { 5 - i };
        vui.fill_rectangle(r, [[at[0] - 1 - i, y], [at[0] + 1 + i, y + 2]], EDGE);
    }
}

fn draw_picker(vui: &Vui, r: &mut dyn Raster, p: &mut Picker, mask: u32) {
    p.hits.clear();
    p.window.draw(vui, r);
    let [left, top] = p.window.top_left();
    p.hits.push([left, top, left + p.window.size[0], top + p.window.size[1]], -1);
    let y0 = origin(&p.window, vui, r)[1];
    let x0 = left + (p.window.size[0] - PICK_WIDE) / 2;
    let role = ROLES.iter().any(|x| x.0 == mask);
    let mut put = |r: &mut dyn Raster, i: i32, a: [i32; 4], icon: Vec<i32>, name: &str, picked: bool| {
        cell(vui, r, a, if picked { GOLD } else { PLATE });
        // a language's longer name is cut at its cell
        let place = if lang::on() { 1 } else { 2 };
        if icon.is_empty() {
            say(vui, r, name, [a[0], (a[1] + a[3]) / 2], a[2] - a[0], UI_COLORS[0], place);
        } else {
            icons(vui, r, &[icon], [a[0], a[1] + 5, a[2], a[3] - 22]);
            say(vui, r, name, [a[0], a[3] - 12], a[2] - a[0], UI_COLORS[0], place);
        }
        if i == p.sel {
            outline(vui, r, a);
        }
        p.hits.push(a, i);
    };
    if !p.more {
        for i in 0..4 {
            let (m, name, icon) = ROLES[i as usize];
            put(r, i, [x0 + 146 * i, y0 + 8, x0 + 146 * i + 142, y0 + 80], vec![icon], &lang::text(name), m == mask);
        }
        put(r, PICK_MORE, [x0 + 180, y0 + 100, x0 + 400, y0 + 130], Vec::new(), &lang::text("Pick a class..."), !ROLES[..4].iter().any(|x| x.0 == mask));
        return;
    }
    let h = 58;
    let at = |col: i32, end: i32, y: i32, h: i32| [x0 + PICK_X[col as usize] + 2, y, x0 + PICK_X[end as usize] - 2, y + h];
    for i in 0..15 {
        let (col, y) = (i % PICK_COLS, y0 + 2 + i / PICK_COLS * (h + 4));
        put(r, i, at(col, col + 1, y, h), class_icon(i), &class_name(vui, i), !role && mask & 1 << i != 0);
    }
    let y = y0 + 2 + 3 * (h + 4) + 8;
    for i in 15..PICK_DONE {
        let (m, name, _) = ROLES[i as usize - 11];
        put(r, i, at(i - 15, i - 14, y, 28), Vec::new(), &lang::text(name), m == mask);
    }
    put(r, PICK_DONE, at(3, 5, y, 28), Vec::new(), &lang::text("Done"), true);
}

/// What the icon at the minimap's corner says: the player's group is listed, and
/// how many ask to join it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Icon {
    pub listed: bool,
    pub asking: usize,
}

/// The icon's place: the corner piece of the minimap's frame, bottom left.
pub fn icon_rect(scroll: bool) -> [i32; 4] {
    crate::map::mini::corner(PEOPLE[0].len() as i32 + 2, PEOPLE.len() as i32 + 2, scroll)
}

/// Three people, a pixel a letter: `#` the outline, `o` the one in front, `d`
/// those behind.
const PEOPLE: [&str; 13] = [
    ".......####.......",
    "..###.#oooo#.###..",
    ".#ddd##oooo##ddd#.",
    ".#ddd##oooo##ddd#.",
    ".#ddd##oooo##ddd#.",
    "..###..#oo#..###..",
    ".#dddd######dddd#.",
    "#dddd#oooooo#dddd#",
    "#ddd#oooooooo#ddd#",
    "#ddd#oooooooo#ddd#",
    "#ddd#oooooooo#ddd#",
    "#####oooooooo#####",
    "....##########....",
];

/// The icon: three people on the minimap's corner, in its parchment's
/// colors (gold while the group is listed), and how many ask to join.
pub fn draw_icon(vui: &Vui, r: &mut dyn Raster, icon: Icon) {
    use crate::map::mini;
    let scroll = crate::settings::minimap_scroll();
    let p = icon_rect(scroll);
    let [x, y, x1, y1] = mini::corner_inner(p);
    let on = icon.listed || icon.asking > 0;
    vui.fill_rectangle(r, [[x, y], [x1, y1]], if on { [0.34, 0.22, 0.07, 1.0] } else { [0.17, 0.14, 0.11, 1.0] });
    let (front, behind) = if on { ([1.0, 0.86, 0.42, 1.0], [0.80, 0.60, 0.25, 1.0]) } else { ([0.87, 0.80, 0.68, 1.0], [0.60, 0.52, 0.42, 1.0]) };
    let at = [x + 1, y + 1];
    for (row, line) in PEOPLE.iter().enumerate() {
        let line = line.as_bytes();
        let mut from = 0;
        for run in line.chunk_by(|a, b| a == b) {
            let to = from + run.len() as i32;
            let c = match run[0] {
                b'#' => [0.07, 0.05, 0.04, 1.0],
                b'o' => front,
                b'd' => behind,
                _ => {
                    from = to;
                    continue;
                }
            };
            let y = at[1] + row as i32;
            vui.fill_rectangle(r, [[at[0] + from, y], [at[0] + to, y + 1]], c);
            from = to;
        }
    }
    mini::draw_corner(vui, r, p, scroll);
    if icon.asking > 0 {
        vui.draw_centered_string_ex(r, &wide(&icon.asking.to_string()), p[2] - 2, p[1], [1.0, 0.85, 0.2, 1.0], 3, true);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, Said, vui};

    /// go-eqoa-server's bytes for a standing (`finderStandingLocked`), the opcode
    /// taken off.
    pub(crate) fn standing(s: &Standing) -> Vec<u8> {
        let l = s.listed.clone().unwrap_or(Listing { min: 0, max: 0, seats: [0; 3], ..Default::default() });
        let mut w = Writer::default();
        w.u8(1).u8(1).u8(s.listed.is_some() as u8 | (l.at_once as u8) << 1 | (s.may as u8) << 2 | (s.looking.is_some() as u8) << 3 | (s.looking.unwrap_or(false) as u8) << 4).u8(l.min).u8(l.max);
        for m in l.seats {
            w.u32(m);
        }
        w.string(l.note.as_bytes()).u8(s.mates.len() as u8);
        for m in &s.mates {
            w.string(m.name.as_bytes()).u8(m.class).u8(m.level).u8(m.seat);
        }
        w.u8(s.asking.len() as u8);
        for a in &s.asking {
            w.u32(a.id).string(a.name.as_bytes()).u8(a.class).u8(a.level);
        }
        w.data
    }

    /// And for a part of the list (`finderListPartsLocked`).
    pub(crate) fn list(flags: u8, groups: &[Group]) -> Vec<u8> {
        let mut w = Writer::default();
        w.u8(1).u8(2).u8(flags).u8(groups.len() as u8);
        for g in groups {
            w.u32(g.id).string(g.name.as_bytes()).u8(g.min).u8(g.max);
            w.u8(g.at_once as u8 | (g.asked as u8) << 1 | (g.fits as u8) << 2);
            w.string(g.note.as_bytes());
        }
        w.data
    }

    /// And for a part of those looking (`finderPlayerPartsLocked`).
    pub(crate) fn players(flags: u8, players: &[Looker]) -> Vec<u8> {
        let mut w = Writer::default();
        w.u8(1).u8(4).u8(flags).u8(players.len() as u8);
        for p in players {
            w.u32(p.id).string(p.name.as_bytes()).u8(p.class).u8(p.level).u8(p.auto as u8 | (p.invited as u8) << 1 | (p.refused as u8) << 2);
        }
        w.data
    }

    pub(crate) fn looker(id: u32, name: &str, class: u8, level: u8) -> Looker {
        Looker { id, name: name.into(), class, level, ..Default::default() }
    }

    pub(crate) fn group(id: u32, name: &str, levels: (u8, u8), note: &str) -> Group {
        Group { id, name: name.into(), min: levels.0, max: levels.1, fits: true, note: note.into(), ..Default::default() }
    }

    const VIEW: View = View { now: 0, level: 20, range: (15, 27) };

    struct Rig {
        w: FinderWnd,
        f: Finder,
        now: i64,
    }

    impl Rig {
        fn new(f: Finder) -> Self {
            let mut w = FinderWnd::default();
            w.open(&vui(), &NullRaster, &f, &VIEW);
            let mut r = Rig { w, f, now: 0 };
            r.draw();
            r
        }
        fn draw(&mut self) -> Vec<String> {
            let mut r = Said::default();
            self.w.draw(&vui(), &mut r, &self.f, &View { now: self.now, ..VIEW }, &mut Vec::new());
            r.0
        }
        fn press(&mut self, k: i32) -> Option<FinderUp> {
            self.now += 1000;
            let v = View { now: self.now, ..VIEW };
            let up = self.w.key(&vui(), &mut NullRaster, &self.f, &v, k, true, &mut Vec::new());
            self.w.key(&vui(), &mut NullRaster, &self.f, &v, k, false, &mut Vec::new());
            self.draw();
            up
        }
        fn click(&mut self, hit: i32) -> Option<FinderUp> {
            let hits = self.w.picker.as_ref().map_or(&self.w.hits, |p| &p.hits);
            let p = hits.middle_of(hit).expect("drawn");
            let mut up = None;
            for k in self.w.point(p) {
                if k != MOVED {
                    up = self.press(k).or(up);
                }
            }
            up
        }
    }

    /// The server's messages read back as they were; the list whole at its last
    /// part, the one before kept till then. The controls: cut short anywhere, or
    /// of another version, nothing changes.
    #[test]
    fn the_servers_messages_are_read() {
        let s = Standing {
            listed: Some(Listing { at_once: true, min: 10, max: 30, seats: [HEALER, 1 << 11, 0], note: "Guk".into() }),
            may: true,
            mates: vec![Mate { name: "Bo".into(), class: 9, level: 21, seat: 0 }],
            asking: vec![Asker { id: 7, name: "Cy".into(), class: 11, level: 19 }],
            looking: Some(true),
        };
        let mut f = Finder { waiting: true, ..Default::default() };
        let whole = standing(&s);
        for n in 0..whole.len() {
            assert_eq!(f.recv(&whole[..n]), None, "cut at {n}");
        }
        assert_eq!(f.standing, Standing::default());
        assert_eq!(f.recv(&whole), Some(Told::Standing));
        assert_eq!(f.standing, s);
        let g = [Group { at_once: true, asked: true, ..group(1, "Ann", (10, 30), "x") }, group(2, "Bea", (1, 60), "")];
        assert_eq!(f.recv(&list(1, &g[..1])), Some(Told::List));
        assert!(f.groups.is_empty() && f.waiting);
        assert_eq!(f.recv(&list(2, &g[1..])), Some(Told::List));
        assert!(f.groups == g && !f.waiting);
        let whole = list(3, &g);
        for n in 0..whole.len() {
            assert_eq!(f.recv(&whole[..n]), None, "cut at {n}");
        }
        assert_eq!(f.groups, g);
        let p = [Looker { auto: true, ..looker(5, "Di", 7, 20) }, Looker { invited: true, refused: true, ..looker(6, "Ed", 3, 24) }];
        assert_eq!(f.recv(&players(1, &p[..1])), Some(Told::List));
        assert!(f.players.is_empty());
        assert_eq!(f.recv(&players(2, &p[1..])), Some(Told::List));
        assert_eq!(f.players, p);
        let whole = players(3, &p);
        for n in 0..whole.len() {
            assert_eq!(f.recv(&whole[..n]), None, "cut at {n}");
        }
        assert_eq!((f.recv(&[1, 3]), &f.groups[..]), (Some(Told::Grouped), &g[..]));
        assert_eq!((f.recv(&[2, 3]), f.recv(&[1, 9])), (None, None));
    }

    /// The server's own bytes (go-eqoa-server's TestFinderWire makes and holds the same).
    #[test]
    fn the_servers_own_bytes() {
        let bytes = |h: &str| (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect::<Vec<_>>();
        let mut f = Finder::default();
        assert_eq!(f.recv(&bytes("0101050a1e8003000000180000000000000300000047756b0103000000426f6209140001d30700000300000043616c0b14")), Some(Told::Standing));
        let l = Listing { at_once: false, min: 10, max: 30, seats: [HEALER, 1 << 11 | 1 << 12, 0], note: "Guk".into() };
        let bob = Mate { name: "Bob".into(), class: 9, level: 20, seat: 0 };
        assert_eq!(f.standing, Standing { listed: Some(l), may: true, mates: vec![bob], asking: vec![Asker { id: 2003, name: "Cal".into(), class: 11, level: 20 }], looking: None });
        assert_eq!(f.recv(&bytes("01020301d107000003000000416e6e0a1e060300000047756b")), Some(Told::List));
        let g = Group { asked: true, ..group(2001, "Ann", (10, 30), "Guk") };
        assert_eq!(f.groups, [g]);
        // TestFinderLookWire's
        assert_eq!(f.recv(&bytes("01011c0000000000000000000000000000000000000000")), Some(Told::Standing));
        assert_eq!(f.standing, Standing { may: true, looking: Some(true), ..Default::default() });
        assert_eq!(f.recv(&bytes("01040302d207000003000000426f62091401d30700000300000043616c0b1402")), Some(Told::List));
        assert_eq!(f.players, [Looker { auto: true, ..looker(2002, "Bob", 9, 20) }, Looker { invited: true, ..looker(2003, "Cal", 11, 20) }]);
    }

    /// The asks, as the server reads them.
    #[test]
    fn the_asks_are_the_servers() {
        assert_eq!(ask_open(true), [0xDB, 0x7E, 1, 1]);
        let l = Listing { at_once: true, min: 10, max: 30, seats: [ANY, 1 << 11, 0], note: "Hi".into() };
        assert_eq!(FinderUp::List(l).ask().unwrap(), [0xDB, 0x7E, 2, 1, 10, 30, 0xFF, 0x7F, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, b'H', 0, b'i', 0]);
        assert_eq!(FinderUp::Unlist.ask().unwrap(), [0xDB, 0x7E, 3]);
        for (up, k) in [(FinderUp::Join(258), 4), (FinderUp::TakeBack(258), 5), (FinderUp::LetIn(258), 6), (FinderUp::TurnDown(258), 7), (FinderUp::Invite(258), 10)] {
            assert_eq!(up.ask().unwrap(), [0xDB, 0x7E, k, 2, 1, 0, 0]);
        }
        assert_eq!((FinderUp::Look(true).ask().unwrap(), FinderUp::LookOff.ask().unwrap()), (vec![0xDB, 0x7E, 8, 1], vec![0xDB, 0x7E, 9]));
        assert_eq!(FinderUp::Close.ask(), None);
    }

    /// Every group is shown, by level, the lowest first or the highest, with its levels,
    /// and no button on one that would not take the player. ✕ and the button join, ask or
    /// take the asking back at once.
    #[test]
    fn every_group_is_shown_by_level_and_joined() {
        let mut no = group(1, "Ann", (15, 25), "");
        no.fits = false;
        let mut at_once = group(2, "Bea", (10, 20), "Guk");
        at_once.at_once = true;
        let mut asked = group(3, "Cat", (20, 40), "");
        asked.asked = true;
        let mut far = group(4, "Dee", (50, 60), "Far off");
        far.fits = false;
        let twin = group(5, "Eve", (10, 20), "");
        let mut r = Rig::new(Finder { groups: vec![no, at_once, asked, far, twin], ..Default::default() });
        let names = |r: &Rig| r.f.shown(r.w.high).iter().map(|g| g.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&r), ["Bea", "Eve", "Ann", "Cat", "Dee"], "those alike as the server has them");
        let said = r.draw();
        for s in ["Guk", "Levels: 10 to 20", "Not your class", "Level: Low to High"] {
            assert!(said.iter().any(|t| t == s), "{s}");
        }
        assert_eq!(r.w.sel, GROUPS);
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Join(2)));
        assert_eq!(r.click(GROUPS + 1), None, "a click beside the button only selects");
        assert_eq!(r.w.sel, GROUPS + 1);
        // the other way: by ◄ ►, by its button, and by ✕ on its row
        r.press(key::RIGHT);
        assert_eq!(names(&r), ["Dee", "Cat", "Ann", "Bea", "Eve"]);
        assert_eq!((r.w.sel, r.w.top), (GROUPS, 0), "from the top");
        let said = r.draw();
        for s in ["Far off", "Levels: 50 to 60", "Not your level", "Level: High to Low"] {
            assert!(said.iter().any(|t| t == s), "{s}");
        }
        assert_eq!(r.press(key::CROSS), None, "Dee would not take him");
        assert!(r.w.hits.middle_of(YES + GROUPS).is_none(), "nor has she a button");
        r.press(key::DOWN);
        assert_eq!(r.press(key::CROSS), Some(FinderUp::TakeBack(3)));
        assert_eq!(r.click(YES + GROUPS + 3), Some(FinderUp::Join(2)), "by its button at once");
        assert_eq!(r.click(YES + SORT_ROW), None);
        assert_eq!((r.w.high, r.w.sel), (false, SORT_ROW));
        assert_eq!(r.press(key::CROSS), None);
        assert!(r.w.high);
        r.w.open(&vui(), &NullRaster, &r.f, &VIEW);
        assert!(r.w.high, "it stays as it was set");
        assert_eq!(r.press(key::TRIANGLE), Some(FinderUp::Close));
    }

    /// No group: the button goes to the player's own.
    #[test]
    fn no_group_offers_ones_own() {
        let mut r = Rig::new(Finder { standing: Standing { may: true, ..Default::default() }, ..Default::default() });
        assert!(r.draw().iter().any(|s| s == "Start my own group"));
        r.click(MINE_TAB);
        assert_eq!(r.w.page, Page::Mine);
    }

    /// Looking for a group: on the list by one press, with auto join on
    /// unless it was turned off before; on it, auto join goes out as it is turned, and the next press takes it
    /// off. The control: one grouped has neither button, by a click or by the keys.
    #[test]
    fn a_player_looks_for_a_group() {
        let mut r = Rig::new(Finder { standing: Standing { may: true, ..Default::default() }, ..Default::default() });
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Look(true)), "as it opens, with no group there");
        assert_eq!(r.click(YES + LOOK_AUTO_ROW), None, "set, not on the list yet");
        r.w.open(&vui(), &NullRaster, &r.f, &VIEW);
        r.draw();
        assert_eq!(r.click(YES + LOOK_ROW), Some(FinderUp::Look(false)), "turned off, it stays off");
        assert_eq!(r.click(YES + LOOK_AUTO_ROW), None);
        assert_eq!(r.click(YES + LOOK_ROW), Some(FinderUp::Look(true)));
        r.f.standing.looking = Some(true);
        r.w.take(&r.f, &VIEW);
        assert!(r.draw().iter().any(|s| s.contains("on the list")));
        assert_eq!(r.click(YES + LOOK_AUTO_ROW), Some(FinderUp::Look(false)));
        r.w.open(&vui(), &NullRaster, &r.f, &VIEW);
        assert!(r.w.joins(), "the server's word");
        r.draw();
        assert_eq!(r.click(YES + LOOK_ROW), Some(FinderUp::LookOff));
        let mates = vec![Mate { name: "Bo".into(), class: 9, level: 21, seat: 0 }];
        r.f.standing = Standing { may: true, mates, ..Default::default() };
        r.f.groups = vec![group(1, "Ann", (15, 25), "")];
        r.w.sel = GROUPS;
        let said = r.draw();
        assert!(said.iter().any(|s| s == "Ann") && said.iter().any(|s| s.contains("Leave it to join another")), "it may look");
        assert!(r.w.hits.middle_of(YES + LOOK_ROW).is_none() && r.w.hits.middle_of(YES + GROUPS).is_none());
        assert_eq!(r.press(key::CROSS), None);
        for _ in 0..3 {
            r.press(key::UP);
        }
        assert_eq!(r.w.sel, SORT_ROW, "the rows over it are not there");
    }

    /// On the list without auto join by another way (the old Register, `/lfg on`), the page
    /// says so; off it again, Look for group has auto join as the player keeps it. The
    /// control: turned off by the player there, it stays off.
    #[test]
    fn another_ways_auto_join_is_not_the_players_choice() {
        let mut r = Rig::new(Finder { standing: Standing { may: true, looking: Some(false), ..Default::default() }, ..Default::default() });
        assert!(r.draw().iter().any(|s| s == "Auto join: Off"));
        r.f.standing.looking = None;
        r.w.take(&r.f, &VIEW);
        assert!(r.draw().iter().any(|s| s == "Auto join: On"));
        assert_eq!(r.click(YES + LOOK_ROW), Some(FinderUp::Look(true)));
        r.f.standing.looking = Some(true);
        r.w.take(&r.f, &VIEW);
        r.draw();
        assert_eq!(r.click(YES + LOOK_AUTO_ROW), Some(FinderUp::Look(false)));
        r.f.standing.looking = None;
        r.w.take(&r.f, &VIEW);
        r.draw();
        assert_eq!(r.click(YES + LOOK_ROW), Some(FinderUp::Look(false)), "the control");
    }

    /// The welcome's cards by the keys and by a click, back and on, the last one's button on
    /// to Look for group; Not now closes. The control: opened the usual way there is none.
    #[test]
    fn the_welcome_leads_to_the_finder() {
        let mut r = Rig::new(Finder { standing: Standing { may: true, ..Default::default() }, ..Default::default() });
        assert!(!r.w.welcoming());
        r.w.open_welcome(&vui(), &NullRaster, &r.f, &VIEW);
        for (i, c) in crate::finderwelcome::CARDS.iter().enumerate() {
            assert!(r.w.welcome == Some(i) && r.draw().iter().any(|s| s == c.words), "card {i}");
            assert_eq!(if i == 0 { r.press(key::CROSS) } else { r.click(ON) }, None);
        }
        assert!(!r.w.welcoming() && r.draw().iter().any(|s| s == "Look for group"));
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Look(true)));
        r.w.open_welcome(&vui(), &NullRaster, &r.f, &VIEW);
        r.draw();
        r.press(key::RIGHT);
        r.press(key::LEFT);
        r.press(key::LEFT);
        assert_eq!(r.w.welcome, Some(0));
        assert_eq!(r.click(LATER), Some(FinderUp::Close));
    }

    /// `/lfg` opens on Look for group, whatever else waits. The controls: opened by
    /// the icon, it is on one's own group when that is listed, and with groups there
    /// the first press is not Look for group.
    #[test]
    fn slash_lfg_opens_on_look_for_group() {
        let groups = vec![group(1, "Ann", (15, 25), "")];
        let mut r = Rig::new(Finder { standing: Standing { may: true, ..Default::default() }, groups, ..Default::default() });
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Join(1)), "the control");
        r.w.open_looking(&vui(), &NullRaster, &r.f, &VIEW);
        r.draw();
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Look(true)));
        r.f.standing.looking = Some(false);
        r.w.open_looking(&vui(), &NullRaster, &r.f, &VIEW);
        r.draw();
        assert_eq!(r.w.sel, GROUPS, "on the list already: a press does not take it off");
        r.f.standing = Standing { may: true, listed: Some(Listing::default()), ..Default::default() };
        r.w.open(&vui(), &NullRaster, &r.f, &VIEW);
        assert_eq!(r.w.page, Page::Mine, "the control");
        r.w.open_looking(&vui(), &NullRaster, &r.f, &VIEW);
        r.draw();
        assert_eq!(r.w.page, Page::Find);
    }

    /// Those looking, the nearest in level first, and invited by a press; one invited
    /// already, or by one who may not invite, is not. A longer list turns by its buttons
    /// where the interface has no bar.
    #[test]
    fn players_looking_are_invited() {
        let mut ps: Vec<_> = (0..6u8).map(|i| looker(70 + i as u32, &format!("P{i}"), i, 40 - 4 * i)).collect();
        ps[5].invited = true;
        ps[4].auto = true;
        let mut r = Rig::new(Finder { standing: Standing { may: true, ..Default::default() }, players: ps, ..Default::default() });
        r.click(PLAYERS_TAB);
        assert_eq!(r.w.page, Page::Players);
        assert_eq!(r.press(key::CROSS), None, "P5, level 20: invited already");
        r.f.players[5].invited = false;
        r.f.players[5].refused = true;
        assert!(r.draw().iter().any(|s| s == "Said no"));
        assert_eq!(r.press(key::CROSS), None, "it said no");
        assert!(r.draw().iter().any(|s| s.contains("auto join")));
        assert_eq!(r.click(YES + 1), Some(FinderUp::Invite(74)));
        r.w.hits.push([0, 0, 4, 4], BELOW);
        assert_eq!(r.click(BELOW), None);
        r.draw();
        assert_eq!((r.w.sel, r.w.top), (5, 2), "the last two");
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Invite(70)), "the farthest, level 40");
        // a full group's leader sees them, and may invite once a place is free
        let mate = |n: &str| Mate { name: n.into(), class: 9, level: 21, seat: 0 };
        (r.f.standing.may, r.f.standing.mates) = (false, vec![mate("Bo"), mate("Cy"), mate("Di")]);
        assert!(r.draw().iter().any(|s| s.contains("once a spot opens")));
        assert_eq!(r.press(key::CROSS), None);
        assert!(r.w.hits.middle_of(YES + 5).is_none());
        r.f.standing.mates.pop();
        assert!(r.draw().iter().any(|s| s.contains("leader can invite")));
        r.f.standing.may = true;
        assert!(!r.draw().iter().any(|s| s.contains("can invite")));
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Invite(70)));
        r.click(FIND_TAB);
        assert_eq!(r.w.page, Page::Find);
    }

    /// A list that changes: those shown keep their places and a new group comes last; the
    /// one picked out stays picked out; and a press just as the rows moved does nothing.
    /// The control: the same press once they have settled.
    #[test]
    fn a_list_does_not_turn_under_a_press() {
        let g = |id: u32| group(id, &format!("G{id}"), (1, 60), "");
        let mut f = Finder { waiting: true, ..Default::default() };
        f.recv(&list(3, &[g(1), g(2), g(3)]));
        let mut r = Rig::new(f);
        r.press(key::DOWN);
        r.f.recv(&list(3, &[g(9), g(1), g(2), g(3)]));
        assert_eq!(r.f.groups.iter().map(|g| g.id).collect::<Vec<_>>(), [1, 2, 3, 9]);
        r.draw();
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Join(2)));
        r.f.recv(&list(3, &[g(9), g(2), g(3)]));
        r.draw();
        let v = View { now: r.now + 100, ..VIEW };
        assert_eq!(r.w.key(&vui(), &mut NullRaster, &r.f, &v, key::CROSS, true, &mut Vec::new()), None, "G1 went from over it");
        assert_eq!(r.press(key::CROSS), Some(FinderUp::Join(2)));
        // the one picked out goes: the press meant for it is no one else's
        r.f.recv(&list(3, &[g(9), g(3)]));
        r.draw();
        let v = View { now: r.now + 100, ..VIEW };
        assert_eq!(r.w.key(&vui(), &mut NullRaster, &r.f, &v, key::CROSS, true, &mut Vec::new()), None);
    }

    /// Stopped to be changed, a group's players stay in the seats that want them.
    #[test]
    fn players_keep_the_seats_that_want_them() {
        assert_eq!(seating([TANK, HEALER, ANY], &[9]), [1]);
        assert_eq!(seating([ANY, 1 << 11, 0], &[11]), [1]);
        assert_eq!(seating([1 << 11 | 1 << 12, 1 << 12 | 1 << 13, 0], &[12, 11]), [1, 0]);
        assert_eq!(seating([HEALER, 0, TANK], &[6]), [1], "none wants it: the closed one");
        assert_eq!(seating([1 << 11, HEALER, 1 << 11], &[6]), [1], "none closed: the widest");
        let mates = vec![Mate { name: "Bo".into(), class: 9, level: 21, seat: 1 }];
        let l = Listing { min: 15, max: 27, seats: [TANK, HEALER, ANY], ..Default::default() };
        let mut r = Rig::new(Finder { standing: Standing { listed: Some(l), may: true, mates, ..Default::default() }, ..Default::default() });
        assert_eq!(r.w.page, Page::Mine, "its own group first");
        assert!(r.draw().iter().any(|s| s == "Wanted: Tank, Anyone"));
        r.w.draft.seats = [TANK, HEALER, TANK];
        assert!(r.draw().iter().any(|s| s == "Wanted: Tank x2"));
        r.w.draft.seats = [TANK, HEALER, ANY];
        r.f.standing.listed = None;
        r.f.standing.mates[0].seat = 0; // the server's, with nothing listed
        r.w.take(&r.f, &VIEW);
        r.draw();
        r.click(SEAT + 1);
        assert!(r.w.picker.is_none(), "Bo's");
        r.click(SEAT);
        assert!(r.w.picker.is_some());
    }

    /// An arrow held as the picker opens is let go in it, and is not held after.
    #[test]
    fn a_held_arrow_is_let_go() {
        let mut r = Rig::new(Finder { standing: Standing { may: true, ..Default::default() }, ..Default::default() });
        r.click(MINE_TAB);
        r.w.key(&vui(), &mut NullRaster, &r.f, &VIEW, key::RIGHT, true, &mut Vec::new());
        r.draw();
        let at = r.w.seat;
        r.press(key::CROSS);
        r.w.key(&vui(), &mut NullRaster, &r.f, &VIEW, key::RIGHT, false, &mut Vec::new());
        r.press(key::TRIANGLE);
        for _ in 0..60 {
            r.draw();
        }
        assert_eq!(r.w.seat, at);
    }

    /// A role is the whole of a seat, a class joins the classes picked; the last
    /// taken out leaves anyone. The keys stay on the cells and reach each of them.
    #[test]
    fn a_seat_takes_a_role_or_classes() {
        assert_eq!(Picker::press(false, ANY, 1), (TANK, Picked::Done));
        assert_eq!(Picker::press(false, ANY, PICK_MORE), (ANY, Picked::More));
        assert_eq!(Picker::press(true, TANK, 11), (1 << 11, Picked::Stay), "a class in a role's place");
        assert_eq!(Picker::press(true, 1 << 11, 12), (1 << 11 | 1 << 12, Picked::Stay));
        assert_eq!(Picker::press(true, 1 << 11 | 1 << 12, 11), (1 << 12, Picked::Stay));
        assert_eq!(Picker::press(true, 1 << 12, 12), (ANY, Picked::Stay));
        assert_eq!([15, 16, 17].map(|i| Picker::press(true, ANY, i)), [(MELEE, Picked::Done), (CASTER, Picked::Done), (0, Picked::Done)]);
        assert_eq!(Picker::press(true, 1 << 12, PICK_DONE), (1 << 12, Picked::Done));
        for (more, n) in [(false, PICK_MORE + 1), (true, PICK_DONE + 1)] {
            let mut reached = vec![0];
            let mut at = 0;
            while at < reached.len() {
                for k in [key::LEFT, key::RIGHT, key::UP, key::DOWN] {
                    let to = Picker::moved(more, reached[at], k);
                    assert!((0..n).contains(&to));
                    if !reached.contains(&to) {
                        reached.push(to);
                    }
                }
                at += 1;
            }
            assert_eq!(reached.len(), n as usize);
        }
        assert_eq!(ROLES[3].0 | ROLES[1].0 | ROLES[2].0, ANY, "every class has a role");
        assert_eq!(TANK & HEALER | TANK & MELEE | HEALER & CASTER | MELEE & CASTER, 0, "and one alone");
    }

    /// My Group before it is listed: nothing goes out until Start looking; then what
    /// was set does. A seat by a click, the settings by their buttons, the note typed.
    #[test]
    fn a_group_is_set_up_and_listed() {
        let mut r = Rig::new(Finder { standing: Standing { may: true, ..Default::default() }, ..Default::default() });
        r.click(MINE_TAB);
        assert_eq!((r.w.draft.min, r.w.draft.max), (15, 27), "near the player's own");
        r.click(SEAT);
        r.click(2);
        assert!(r.w.picker.is_none(), "a role is done at once");
        r.click(SEAT + 1);
        r.click(PICK_MORE);
        r.click(11);
        r.click(12);
        r.click(PICK_DONE);
        r.click(YES + LEVEL_ROW);
        assert_eq!((r.w.draft.min, r.w.draft.max), (1, 60));
        r.click(YES + LEVEL_ROW);
        assert_eq!((r.w.draft.min, r.w.draft.max), (15, 27));
        r.click(YES + AUTO_ROW);
        r.click(YES + NOTE_ROW);
        assert!(r.w.typing());
        for c in "Guk".chars() {
            r.press(c as i32);
        }
        assert_eq!(r.press(key::R2), None, "not listed: nothing sent");
        let want = Listing { at_once: false, min: 15, max: 27, seats: [HEALER, 1 << 11 | 1 << 12, ANY], note: "Guk".into() };
        assert_eq!(r.click(YES + GO_ROW), Some(FinderUp::List(want.clone())));
        // opened again, what was set is there still
        r.w.open(&vui(), &NullRaster, &r.f, &VIEW);
        assert_eq!(r.w.draft, want);
    }

    /// The keys alone list a group as it comes: down to Start looking, ✕.
    #[test]
    fn the_keys_list_a_group() {
        let mut r = Rig::new(Finder { standing: Standing { may: true, ..Default::default() }, ..Default::default() });
        r.press(key::CIRCLE);
        r.press(key::CIRCLE);
        for _ in 0..4 {
            r.press(key::DOWN);
        }
        assert_eq!(r.w.sel, GO_ROW);
        assert_eq!(r.press(key::CROSS), Some(FinderUp::List(Listing { min: 15, max: 27, ..Default::default() })));
    }

    /// A group with a member: its seat is taken and cannot be changed. Listed, there is
    /// only Stop looking to press, never the row it opens on. One who may not list has
    /// no rows.
    #[test]
    fn a_listed_group_can_be_stopped() {
        let mates = vec![Mate { name: "Bo".into(), class: 9, level: 21, seat: 0 }];
        let mut r = Rig::new(Finder { standing: Standing { may: true, mates, ..Default::default() }, ..Default::default() });
        r.click(MINE_TAB);
        r.click(SEAT);
        assert!(r.w.picker.is_none(), "taken");
        let Some(FinderUp::List(l)) = r.click(YES + GO_ROW) else { panic!("not listed") };
        r.f.standing.listed = Some(l.clone());
        r.draw();
        assert_eq!(r.press(key::CROSS), None, "pressed twice, it is not stopped");
        assert!(r.w.hits.middle_of(SEAT + 1).is_none());
        assert_eq!(r.click(YES + LISTED_AUTO_ROW), Some(FinderUp::List(Listing { at_once: false, ..l })), "auto join turned off while listed");
        assert_eq!(r.click(YES + STOP_ROW), Some(FinderUp::Unlist));
        r.f.standing = Standing::default();
        assert!(r.draw().iter().any(|s| s.contains("leader can")));
        assert_eq!(r.press(key::CROSS), None);
    }

    /// The people are drawn square to their button.
    #[test]
    fn the_icon_fits_its_button() {
        for scroll in [true, false] {
            let (p, map) = (icon_rect(scroll), crate::map::mini::drawn(scroll));
            let [x, y, x1, y1] = crate::map::mini::corner_inner(p);
            assert!(PEOPLE.iter().all(|l| l.len() as i32 + 2 == x1 - x) && PEOPLE.len() as i32 + 2 == y1 - y);
            assert!((p[0], p[3]) == (map[0], map[3]), "flush with the frame's outer corner");
            let edge = if scroll { crate::map::mini::INSET } else { 11 };
            let on_map = (p[2] - crate::map::mini::FRAME[0] - edge) * (crate::map::mini::FRAME[3] - edge - p[1]);
            assert!(on_map * 3 < (p[2] - p[0]) * (p[3] - p[1]), "mostly on the border: {on_map}");
        }
    }

    /// Someone asking: the window opens on them; Yes and No, or ✕ and □, answer at
    /// once.
    #[test]
    fn those_asking_are_answered() {
        let asking = (0..7).map(|i| Asker { id: 70 + i, name: format!("Asker{i}"), class: 1, level: 20 }).collect();
        let mut r = Rig::new(Finder { standing: Standing { listed: Some(Listing::default()), may: true, asking, ..Default::default() }, ..Default::default() });
        assert!(r.w.page == Page::Mine && r.w.sel == ASKERS);
        assert!(r.draw().iter().any(|s| s == "Asker0"));
        assert_eq!(r.press(key::CROSS), Some(FinderUp::LetIn(70)));
        assert_eq!(r.click(NO + ASKERS + 1), Some(FinderUp::TurnDown(71)));
        assert_eq!(r.click(YES + ASKERS + 2), Some(FinderUp::LetIn(72)));
        for _ in 0..4 {
            r.press(key::DOWN);
        }
        assert!(r.draw().iter().any(|s| s == "Asker6"), "scrolled");
        assert_eq!(r.press(key::SQUARE), Some(FinderUp::TurnDown(76)));
        r.f.standing.asking.clear();
        r.draw();
        assert_eq!(r.w.sel, REST_ROW, "the last one answered: not on Stop looking");
        r.w.sel = STOP_ROW;
        assert_eq!(r.press(key::SQUARE), None, "□ is no answer elsewhere");
    }
}
