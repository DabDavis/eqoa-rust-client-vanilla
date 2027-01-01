//! The Board of Memories' window, "Find old friends": who the players were on
//! servers before this one, on a server that has the board (go-eqoa-server's
//! offer, `net::session::OP_MEMORY_BOARD`). The client's own: the game has no such
//! list. The board's box (Find old friends) has the server send the whole list
//! and open the window; registering has a form of its own (`memoryform`).
//!
//! It is the who list (`wholist`): its ten rows and their scrolling (`scroll`,
//! `step`), its headings that sort, its popup (`OptionList`). The columns are the
//! old name, guild and server, and the character here its player chose to show.
//! ○ (C on the keyboard), or a click on a heading, sorts by another column, and
//! rows alike in it stay in the order they had, so two sorts give both (by guild
//! within each server). □ (Q) or a click on the line under the rows looks for
//! part of a name, a guild and a server, any of them together.
//!
//! A row's popup writes to its player, in the mail's compose window (`mail`). The
//! letter names the row alone (`Grams::send_friend`) and the server sends it to
//! the player's characters, so nothing here knows who the player is. A character
//! two or more accounts claim is in red, with how many.

use crate::editbox::{EditBox, EditUp};
use crate::gram::edit_field;
use crate::pointer::{Hits, MOVED, key, rows_rect};
use crate::startmenu::KeyFlash;
use crate::wholist::{OptionList, SORT, scroll, step};
use net::stream::{Reader, Writer};
use std::cmp::Ordering;
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// `VIWndGame`'s mode for this window: none of the game's (0-44), nor the client's
/// other windows'.
pub const MODE: i32 = 67;

/// The window's title.
pub const TITLE: &str = "Find old friends";

/// The subject a letter begins with.
pub const SUBJECT: &str = "Old friends";

/// The flags of a part of the list: its first, its last, the window to open.
const FIRST: u8 = 1;
const LAST: u8 = 2;
const OPEN: u8 = 4;

/// The colour of a character several accounts claim.
const WARY: [f32; 4] = [0.75, 0.05, 0.05, 1.0];

/// A row: a character an account says it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub id: i64,
    /// the row it is an alt of, 0 none
    pub main: i64,
    /// this player's own
    pub mine: bool,
    /// how many accounts claim this character on this server
    pub claims: u8,
    pub name: String,
    pub guild: String,
    pub server: String,
    /// the character here its player shows, "" hidden
    pub here: String,
}

/// The list as the server sent it.
#[derive(Default)]
pub struct Board {
    pub list: Vec<Entry>,
    /// the parts come so far of one still coming
    parts: Vec<Entry>,
    /// the first list asked for has not come yet
    pub waiting: bool,
}

impl Board {
    /// `OP_MEMORY_BOARD_DATA`'s body, a part: a u8 version (1), a u8 of flags, a
    /// zigzag count, then each row: its zigzag id and main's, a u8 (1 this
    /// player's), a u8 of its claims, and its name, guild, server and character
    /// here, each a u32 count and bytes. Whether the window is to open; `None`
    /// for another version or a part cut short, which changes nothing.
    pub fn recv(&mut self, data: &[u8]) -> Option<bool> {
        let mut r = Reader::new(data);
        if r.u8() != 1 {
            return None;
        }
        let flags = r.u8();
        let n = r.signed();
        let mut rows = Vec::new();
        for _ in 0..n.clamp(0, 4096) {
            let (id, main, mine, claims) = (r.signed(), r.signed(), r.u8() != 0, r.u8());
            let mut s = || String::from_utf8_lossy(&r.string(256)).into_owned();
            let (name, guild, server, here) = (s(), s(), s(), s());
            if r.error {
                break;
            }
            rows.push(Entry { id, main, mine, claims, name, guild, server, here });
        }
        if r.error {
            return None;
        }
        if flags & FIRST != 0 {
            self.parts.clear();
        }
        self.parts.append(&mut rows);
        let open = flags & OPEN != 0;
        if open {
            self.list.clear();
        }
        self.waiting = (self.waiting || open) && flags & LAST == 0;
        if flags & LAST != 0 {
            self.list = std::mem::take(&mut self.parts);
        }
        Some(open)
    }

    /// What is known of `e` past its own columns, each a line: who it was whole
    /// (a column may be cut), who it is here and its main or alts, and how many
    /// claim it (empty when no one else does).
    fn details(&self, e: &Entry) -> [String; 3] {
        let mut who = lang::fill("{} of {}", &[&e.name, &e.server]);
        if !e.guild.is_empty() {
            who += &lang::text(&format!(", guild {}", e.guild));
        }
        let mut more = lang::text(&format!("Here: {}.", if e.here.is_empty() { "hidden" } else { &e.here })).into_owned();
        if let Some(main) = self.list.iter().find(|m| e.main != 0 && m.id == e.main) {
            more += &lang::text(&format!(" An alt of {}.", main.name));
        }
        let alts: Vec<&str> = self.list.iter().filter(|a| a.main == e.id).map(|a| a.name.as_str()).collect();
        if !alts.is_empty() {
            more += &lang::text(&format!(" Alts: {}.", alts.join(", ")));
        }
        let wary = if e.claims > 1 { format!("{} accounts claim this character, so be wary.", e.claims) } else { String::new() };
        [who, more, wary]
    }
}

/// The ask for the list again.
pub fn ask() -> Vec<u8> {
    let mut w = Writer::op(net::session::OP_MEMORY_BOARD_DATA);
    w.u8(1);
    w.data
}

/// A column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Name,
    Guild,
    Server,
    Here,
}

impl Column {
    /// The columns from the left, as ○ goes round them; the first three are
    /// looked in.
    const ALL: [Column; 4] = [Column::Name, Column::Guild, Column::Server, Column::Here];

    fn title(self) -> &'static str {
        ["Name", "Guild", "Server", "Here"][self as usize]
    }

    fn of(self, e: &Entry) -> &str {
        match self {
            Column::Name => &e.name,
            Column::Guild => &e.guild,
            Column::Server => &e.server,
            Column::Here => &e.here,
        }
    }
}

/// The most that is typed to look for: a guild's or a server's longest name.
const LOOK_MOST: usize = 41;

/// What a popup's line does.
#[derive(Clone, Debug, PartialEq)]
enum Choice {
    Mail(i64, String),
    /// this column's, as the row has it, and nothing else
    Only(usize, String),
    /// part of this column typed
    Look(usize),
    Everyone,
    Refresh,
}

/// What the window asks of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum BoardUp {
    Close,
    /// the list again
    Refresh,
    /// a letter to a row, and who it was
    Mail(i64, String),
}

/// The hit of a column's heading (`HEADING - column`), and of the line under the
/// rows.
const HEADING: i32 = -10;
const LOOKING: i32 = -2;

/// The window.
pub struct BoardWnd {
    sel: i32,
    top: i32,
    window: Window,
    options: OptionList,
    choices: Vec<Choice>,
    flash: KeyFlash,
    hits: Hits,
    now: i64,
    /// what is looked for in the name, the guild and the server, "" any
    look: [String; 3],
    /// the columns, the one sorted by first and then those before it
    sort: [Column; 4],
    /// the rows shown, in order, as last drawn (indices into the list)
    view: Vec<usize>,
    /// the row (an index into the list) to keep selected over a sort
    keep: Option<usize>,
    edit: EditBox,
    /// the column being typed for
    editing: Option<usize>,
}

impl Default for BoardWnd {
    fn default() -> Self {
        BoardWnd { sel: 0, top: 0, window: Window::default(), options: OptionList::default(), choices: Vec::new(), flash: KeyFlash::default(), hits: Hits::default(), now: 0, look: Default::default(), sort: Column::ALL, view: Vec::new(), keep: None, edit: EditBox::default(), editing: None }
    }
}

impl BoardWnd {
    /// The window opened on everyone, by name.
    pub fn open(&mut self, vui: &Vui, r: &dyn Raster) {
        *self = BoardWnd::default();
        self.window.init(vui, r, [320, 190], 600, 16, 0);
        self.window.set_title(Some(&wide(TITLE)));
        self.window.open(true);
    }

    /// An edit box is up.
    pub fn typing(&self) -> bool {
        self.editing.is_some()
    }

    /// The rows of `list` looked for, sorted: by a column from A to Z in any
    /// case, those with nothing in it last, rows alike in it by the column
    /// sorted by before it, and so on.
    fn rows(&self, list: &[Entry]) -> Vec<usize> {
        let look: Vec<String> = self.look.iter().map(|s| s.to_lowercase()).collect();
        let mut v: Vec<usize> = (0..list.len()).filter(|&i| look.iter().zip(Column::ALL).all(|(s, c)| c.of(&list[i]).to_lowercase().contains(s.as_str()))).collect();
        let by = |c: Column, i: usize| {
            let s = c.of(&list[i]).to_lowercase();
            (s.is_empty(), s)
        };
        v.sort_by(|&a, &b| self.sort.iter().map(|&c| by(c, a).cmp(&by(c, b))).find(|o| *o != Ordering::Equal).unwrap_or(a.cmp(&b)));
        v
    }

    /// The rows as they are now, the one kept over a sort selected again.
    fn refresh(&mut self, board: &Board) {
        self.view = self.rows(&board.list);
        if let Some(at) = self.keep.take().and_then(|k| self.view.iter().position(|&i| i == k)) {
            self.sel = at as i32;
        }
    }

    /// The row selected.
    fn selected<'a>(&self, board: &'a Board) -> Option<&'a Entry> {
        board.list.get(*self.view.get(self.sel.max(0) as usize)?)
    }

    /// Sorted by `c`, then as before, the selected row kept.
    fn sort_by(&mut self, c: Column) {
        self.keep = self.view.get(self.sel.max(0) as usize).copied();
        let before: Vec<Column> = self.sort.into_iter().filter(|&o| o != c).collect();
        self.sort = [c, before[0], before[1], before[2]];
    }

    /// `choices` asked for in the popup, under `title`.
    fn choose(&mut self, vui: &Vui, r: &dyn Raster, title: &str, choices: Vec<(String, Choice)>) {
        let (lines, choices): (Vec<_>, Vec<_>) = choices.into_iter().map(|(s, c)| (wide(&s), c)).unzip();
        self.choices = choices;
        self.options.setup(vui, r, &wide(title), lines, [320, 190], 300);
        self.options.visible = true;
        self.options.focus(vui, r);
    }

    /// A pointer at frame point `p`, where the keys go: the edit box's soft
    /// keyboard; the popup's choice taken, or off it the popup closed (△); else
    /// as on the who list, a heading sorts by its column, a row is selected and
    /// the selected one's popup opened (✕), and the line under the rows is □.
    /// The keys to press.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        if self.editing.is_some() {
            return self.edit.point(p).flatten().into_iter().collect();
        }
        if self.options.visible {
            return self.options.point(p).map_or(vec![key::TRIANGLE], |k| k.into_iter().collect());
        }
        match self.hits.at(p) {
            Some(LOOKING) => vec![key::SQUARE],
            Some(h) if h <= HEADING => {
                self.sort_by(Column::ALL[(HEADING - h) as usize]);
                vec![MOVED]
            }
            Some(row) if row == self.sel => vec![key::CROSS],
            Some(row) => {
                self.sel = row;
                self.window.reset_tick_pulse(self.now);
                vec![MOVED]
            }
            None => Vec::new(),
        }
    }

    /// A key: the edit box's, the popup's, or the list's, on the rows as they are
    /// now (the who list's keys ask for their order too): not as last drawn, which
    /// may be before a search or a sort, or another list.
    pub fn key(&mut self, vui: &Vui, r: &mut dyn Raster, board: &Board, key: i32, down: bool, now: i64, cues: &mut Vec<i32>) -> Option<BoardUp> {
        self.refresh(board);
        if let Some(column) = self.editing {
            if !down {
                self.edit.key_up(key);
                return None;
            }
            match self.edit.key(vui, r, key, now, cues) {
                EditUp::Done(_) => {
                    self.look[column] = String::from_utf16_lossy(&self.edit.text).trim().to_string();
                    self.editing = None;
                    (self.sel, self.top) = (0, 0);
                }
                EditUp::Cancel => self.editing = None,
                EditUp::None => {}
            }
            return None;
        }
        if self.options.visible {
            if !down {
                return None;
            }
            let (at, taken) = self.options.key(key, now, cues)?;
            if !taken {
                return None;
            }
            match self.choices.get(at.max(0) as usize)?.clone() {
                Choice::Mail(id, name) => return Some(BoardUp::Mail(id, name)),
                Choice::Only(column, s) => {
                    self.look = Default::default();
                    self.look[column] = s;
                    (self.sel, self.top) = (0, 0);
                }
                Choice::Look(column) => {
                    edit_field(&mut self.edit, 1, false, LOOK_MOST, [320, 190], &wide(&self.look[column]), now);
                    self.editing = Some(column);
                }
                Choice::Everyone => {
                    self.look = Default::default();
                    (self.sel, self.top) = (0, 0);
                }
                Choice::Refresh => return Some(BoardUp::Refresh),
            }
            return None;
        }
        if !down {
            match key {
                19 | key::UP => self.flash.release(key::UP as u8),
                20 | key::DOWN => self.flash.release(key::DOWN as u8),
                _ => {}
            }
            return None;
        }
        match key {
            19 | key::UP => self.flash.press(key::UP as u8),
            20 | key::DOWN => self.flash.press(key::DOWN as u8),
            27 | key::TRIANGLE => {
                cues.push(8);
                return Some(BoardUp::Close);
            }
            13 | key::CROSS => {
                let e = self.selected(board)?.clone();
                cues.push(11);
                let mut choices = Vec::new();
                if !e.mine {
                    choices.push(("Mail them".to_string(), Choice::Mail(e.id, e.name.clone())));
                }
                if !e.guild.is_empty() {
                    choices.push(("Show this guild".to_string(), Choice::Only(1, e.guild.clone())));
                }
                choices.push(("Show this server".to_string(), Choice::Only(2, e.server.clone())));
                self.choose(vui, r, &e.name, choices);
            }
            81 | 113 | key::SQUARE => {
                cues.push(11);
                let mut choices: Vec<(String, Choice)> = (0..3).map(|c| (format!("{}: {}", lang::text(Column::ALL[c].title()), if self.look[c].is_empty() { lang::text("any") } else { self.look[c].as_str().into() }), Choice::Look(c))).collect();
                choices.push(("Show everyone".to_string(), Choice::Everyone));
                choices.push(("Read the board again".to_string(), Choice::Refresh));
                self.choose(vui, r, "Look for", choices);
            }
            key::CIRCLE => {
                let next = (self.sort[0] as usize + 1) % Column::ALL.len();
                self.sort_by(Column::ALL[next]);
                self.window.reset_tick_pulse(now);
                cues.push(11);
            }
            _ => {}
        }
        None
    }

    /// The line under the rows: how many there are, and what is looked for.
    fn looking(&self, n: usize, all: usize) -> String {
        let look: Vec<String> = self.look.iter().zip(Column::ALL).filter(|(s, _)| !s.is_empty()).map(|(s, c)| format!("{} {s}", lang::text(c.title()).to_lowercase())).collect();
        if look.is_empty() { if lang::on() { lang::fill("Characters: {}", &[&all.to_string()]) } else { format!("{all} characters") } } else { format!("{}: {}", lang::fill("{} of {}", &[&n.to_string(), &all.to_string()]), look.join(", ")) }
    }

    /// The window: the headings (the one sorted by in the selection's colour),
    /// ten rows, what is looked for, the selection's details and the legend; then
    /// the popup or the edit box.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, board: &Board, now: i64, cues: &mut Vec<i32>) {
        self.now = now;
        self.hits.clear();
        self.refresh(board);
        let n = self.view.len() as i32;
        let t = scroll(&mut self.sel, &mut self.top, n);
        crate::ui::window_backdrop(vui, r, 642);
        self.window.draw(vui, r);
        let width = self.window.size[0];
        self.window.draw_frame_vscroll(vui, r, 30, 1, width - 65, 10, t);
        // each of the game's own servers fits whole, and a character of the other
        // server, "s." before it, most often
        let x = [50, 160, 280, 455, width - 40];
        for (k, c) in Column::ALL.into_iter().enumerate() {
            self.window.text_box(vui, r, &wide(c.title()), x[k], 0, x[k + 1] - x[k], 1, UI_COLORS[(c == self.sort[0]) as usize], 0);
            self.hits.push(rows_rect(&self.window, vui, r, x[k], 0, x[k + 1] - x[k], 1), HEADING - k as i32);
        }
        if n == 0 {
            let s = match (board.waiting, board.list.is_empty()) {
                (true, _) => "Reading the board...",
                (_, true) => "No one is here yet. Be the first: register at the board.",
                _ => "No one here matches.",
            };
            self.window.text_box(vui, r, &wide(s), x[0], 1, x[4] - x[0], 1, UI_COLORS[0], 0);
        }
        let up = self.options.visible || self.editing.is_some();
        for (row, i) in (1..11).zip(self.top..n) {
            let e = &board.list[self.view[i as usize]];
            let c = UI_COLORS[(i == self.sel) as usize];
            let name = if e.claims > 1 { format!("{} ({})", e.name, e.claims) } else { e.name.clone() };
            lang::plain(|| self.window.text_box(vui, r, &wide(&name), x[0], row, x[1] - x[0] - 5, 1, if e.claims > 1 { WARY } else { c }, 2));
            for (k, col) in Column::ALL.into_iter().enumerate().skip(1) {
                let s = if col == Column::Here && e.here.is_empty() { "hidden" } else { col.of(e) };
                let c = if col == Column::Here && e.here.is_empty() { UI_COLORS[2] } else { c };
                // a guild, a server: names, but for the client's "hidden"
                let _keep = (s != "hidden").then(lang::keep);
                self.window.text_box(vui, r, &wide(s), x[k], row, x[k + 1] - x[k] - 5, 1, c, 2);
            }
            self.hits.push(rows_rect(&self.window, vui, r, x[0], row, x[4] - x[0], 1), i);
            if i == self.sel {
                self.window.tick_r(vui, r, 46, row, !up);
            }
        }
        self.window.text_box(vui, r, &wide(&self.looking(self.view.len(), board.list.len())), 30, 11, width - 60, 1, UI_COLORS[1], 2);
        self.hits.push(rows_rect(&self.window, vui, r, 30, 11, width - 60, 1), LOOKING);
        if let Some(e) = self.selected(board) {
            for (row, (s, c)) in (12..).zip(board.details(e).iter().zip([UI_COLORS[0], UI_COLORS[0], WARY])) {
                self.window.text_box(vui, r, &wide(s), 30, row, width - 60, 1, c, 2);
            }
        }
        let word = |id: i32| vui.words.get(id, vui.language).to_string();
        let legend = format!("|x{}   |t{}   |sLook for   |c{SORT}: {}", word(212), word(161), self.sort[0].title());
        self.window.text_box(vui, r, &wide(&legend), 30, 15, width - 60, 1, UI_COLORS[0], 0);
        if self.options.visible {
            self.options.draw(vui, r);
        }
        if self.editing.is_some() {
            self.edit.draw(vui, r, now, cues);
        }
        step(&mut self.flash, &mut self.sel, n, &mut self.window, now, cues);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, mid, vui};

    pub(crate) fn row(id: i64, main: i64, claims: u8, words: [&str; 4]) -> Entry {
        let [name, guild, server, here] = words.map(String::from);
        Entry { id, main, mine: false, claims, name, guild, server, here }
    }

    /// 0x7ED9's body as go-eqoa-server writes it.
    pub(crate) fn part(flags: u8, rows: &[Entry]) -> Vec<u8> {
        let mut w = Writer::default();
        w.u8(1).u8(flags).signed(rows.len() as i64);
        for e in rows {
            w.signed(e.id).signed(e.main).u8(e.mine as u8).u8(e.claims);
            for s in [&e.name, &e.guild, &e.server, &e.here] {
                w.string(s.as_bytes());
            }
        }
        w.data
    }

    /// Rows with alts, claims, no guild and a shown character.
    pub(crate) fn rows() -> Vec<Entry> {
        let mut v = vec![
            row(1, 0, 2, ["Xanadu", "Old Guard", "Hodstock", ""]),
            row(2, 1, 1, ["Xanalt", "", "Marr's Fist", ""]),
            row(3, 0, 2, ["Xanadu", "", "hodstock", "Bob"]),
            row(4, 0, 1, ["abel", "beta", "Hodstock", ""]),
            row(5, 0, 1, ["Mine", "Beta", "Diren Hold", ""]),
        ];
        v[4].mine = true;
        v
    }

    /// The list is kept once its last part comes, the one before shown until
    /// then (but by a window opened, which waits); a new first part drops one
    /// half come. The controls: another version, and a part cut short anywhere,
    /// change nothing.
    #[test]
    fn the_parts_make_the_list() {
        let (all, mut b) = (rows(), Board::default());
        assert_eq!(b.recv(&part(FIRST | OPEN, &all[..2])), Some(true));
        assert!(b.list.is_empty() && b.waiting);
        assert_eq!(b.recv(&part(0, &all[2..3])), Some(false));
        assert_eq!(b.recv(&part(LAST, &all[3..])), Some(false));
        assert!(b.list == all && !b.waiting);
        assert_eq!(b.recv(&part(FIRST, &all[..1])), Some(false));
        assert!(b.list == all && !b.waiting, "shown until the new one is whole");
        assert_eq!(b.recv(&part(FIRST | LAST, &all[1..2])), Some(false));
        assert_eq!(b.list, all[1..2]);
        let whole = part(FIRST | LAST | OPEN, &all);
        for n in 0..whole.len() {
            assert_eq!(b.recv(&whole[..n]), None, "cut at {n}");
        }
        let mut other = whole.clone();
        other[0] = 2;
        assert_eq!(b.recv(&other), None);
        assert_eq!(b.list, all[1..2]);
        assert_eq!(b.recv(&whole), Some(true));
        assert!(b.list == all && !b.waiting, "whole in one part");
        assert_eq!(ask(), [0xD9, 0x7E, 1]);
    }

    /// Looked for in any case, in one column or several; sorted by a column,
    /// then by those sorted by before it, those with nothing in it last.
    #[test]
    fn rows_are_found_and_sorted() {
        let (list, mut w) = (rows(), BoardWnd::default());
        let ids = |w: &BoardWnd| w.rows(&list).iter().map(|&i| list[i].id).collect::<Vec<_>>();
        assert_eq!(ids(&w), [4, 5, 1, 3, 2], "by name, then guild: one without last");
        w.sort_by(Column::Guild);
        assert_eq!(ids(&w), [4, 5, 1, 3, 2], "beta twice by name, then Old Guard, then none by name");
        w.sort_by(Column::Server);
        assert_eq!(ids(&w), [5, 4, 1, 3, 2], "by server, by guild within each");
        w.sort_by(Column::Here);
        assert_eq!(ids(&w), [3, 5, 4, 1, 2], "the one shown first");
        assert_eq!(w.sort, [Column::Here, Column::Server, Column::Guild, Column::Name]);
        w.look[0] = "XAN".into();
        assert_eq!(ids(&w), [3, 1, 2]);
        w.look[2] = "hod".into();
        assert_eq!(ids(&w), [3, 1]);
        w.look[1] = "guard".into();
        assert_eq!(ids(&w), [1], "all three together");
        assert_eq!(w.looking(1, 5), "1 of 5: name XAN, guild guard, server hod");
        w.look[1] = "nobody".into();
        assert!(ids(&w).is_empty());
        assert_eq!(BoardWnd::default().looking(5, 5), "5 characters");
    }

    /// The details: who it was, who it is here, its main or its alts, and the
    /// warning of a character claimed twice alone.
    #[test]
    fn the_details_warn_of_a_second_claim() {
        let b = Board { list: rows(), ..Default::default() };
        let of = |i: usize| b.details(&b.list[i]);
        assert_eq!(of(0), ["Xanadu of Hodstock, guild Old Guard", "Here: hidden. Alts: Xanalt.", "2 accounts claim this character, so be wary."]);
        assert_eq!(of(1), ["Xanalt of Marr's Fist", "Here: hidden. An alt of Xanadu.", ""]);
        assert_eq!(of(2)[1], "Here: Bob.");
        assert_eq!(of(4)[1], "Here: hidden.");
    }

    /// By the keys: a row's popup writes to its player, or shows its guild or
    /// server; one's own row has no Mail, one with no guild no guild to show; □
    /// looks for what is typed, shows everyone again, or reads the board again;
    /// ○ sorts by the next column with the row kept; △ closes. With no row ✕
    /// does nothing.
    #[test]
    fn the_keys_write_look_and_sort() {
        let (vui, mut r) = (vui(), NullRaster);
        let (mut w, b, mut cues) = (BoardWnd::default(), Board { list: rows(), ..Default::default() }, Vec::new());
        w.open(&vui, &r);
        let press = |w: &mut BoardWnd, r: &mut NullRaster, cues: &mut Vec<i32>, k: i32| {
            let up = w.key(&vui, r, &b, k, true, 0, cues);
            w.key(&vui, r, &b, k, false, 0, cues);
            w.draw(&vui, r, &b, 0, cues);
            up
        };
        w.draw(&vui, &mut r, &b, 0, &mut cues);
        let name = |w: &BoardWnd| w.selected(&b).map(|e| e.id);
        assert_eq!(name(&w), Some(4), "abel");
        press(&mut w, &mut r, &mut cues, key::CROSS);
        assert_eq!(w.choices.len(), 3);
        assert_eq!(press(&mut w, &mut r, &mut cues, key::CROSS), Some(BoardUp::Mail(4, "abel".into())));
        assert!(!w.options.visible);
        for _ in 0..2 {
            press(&mut w, &mut r, &mut cues, key::DOWN);
        }
        assert_eq!(name(&w), Some(1), "the second row down");
        press(&mut w, &mut r, &mut cues, key::CIRCLE);
        assert_eq!((w.sort[0], name(&w)), (Column::Guild, Some(1)), "the row kept");
        press(&mut w, &mut r, &mut cues, key::UP);
        assert_eq!(name(&w), Some(5), "mine");
        press(&mut w, &mut r, &mut cues, key::CROSS);
        assert_eq!(w.choices, [Choice::Only(1, "Beta".into()), Choice::Only(2, "Diren Hold".into())], "no letter to oneself");
        assert_eq!(press(&mut w, &mut r, &mut cues, key::TRIANGLE), None, "the popup alone closed");
        press(&mut w, &mut r, &mut cues, key::CROSS);
        press(&mut w, &mut r, &mut cues, key::CROSS);
        assert_eq!((w.look[1].as_str(), w.view.len()), ("Beta", 2), "its guild alone");
        press(&mut w, &mut r, &mut cues, key::SQUARE);
        press(&mut w, &mut r, &mut cues, key::CROSS);
        assert!(w.typing(), "Name: typed");
        for c in "abe".chars() {
            press(&mut w, &mut r, &mut cues, c as i32);
        }
        assert_eq!(press(&mut w, &mut r, &mut cues, key::R2), None);
        assert!(!w.typing());
        assert_eq!((w.look[0].as_str(), name(&w), w.view.len()), ("abe", Some(4), 1), "a name in a guild");
        for (downs, want) in [(4, Some(BoardUp::Refresh)), (3, None)] {
            press(&mut w, &mut r, &mut cues, key::SQUARE);
            for _ in 0..downs {
                press(&mut w, &mut r, &mut cues, key::DOWN);
            }
            assert_eq!(press(&mut w, &mut r, &mut cues, key::CROSS), want);
        }
        assert_eq!(w.view.len(), 5, "everyone again");
        assert_eq!(press(&mut w, &mut r, &mut cues, key::TRIANGLE), Some(BoardUp::Close));
        // keys with no frame drawn between them: on the rows as they are, never
        // as last drawn (a letter to someone else)
        w.open(&vui, &r);
        let mut key_only = |w: &mut BoardWnd, b: &Board, k: i32| w.key(&vui, &mut r, b, k, true, 0, &mut cues);
        key_only(&mut w, &b, key::CROSS);
        assert_eq!(key_only(&mut w, &b, key::CROSS), Some(BoardUp::Mail(4, "abel".into())), "before any frame");
        w.look[0] = "xanalt".into();
        key_only(&mut w, &b, key::CROSS);
        assert_eq!(key_only(&mut w, &b, key::CROSS), Some(BoardUp::Mail(2, "Xanalt".into())), "looked for since");
        let other = Board { list: vec![row(9, 0, 1, ["Xanalt", "", "Elsewhere", ""])], ..Default::default() };
        key_only(&mut w, &other, key::CROSS);
        assert_eq!(key_only(&mut w, &other, key::CROSS), Some(BoardUp::Mail(9, "Xanalt".into())), "another list since");
        w.look = Default::default();
        (w.sel, w.sort) = (2, Column::ALL);
        key_only(&mut w, &b, key::CIRCLE);
        key_only(&mut w, &b, key::CIRCLE);
        key_only(&mut w, &b, key::CIRCLE);
        key_only(&mut w, &b, key::CROSS);
        assert_eq!((w.sort[0], key_only(&mut w, &b, key::CROSS)), (Column::Here, Some(BoardUp::Mail(1, "Xanadu".into()))), "the row kept over three sorts");
        let empty = Board::default();
        w.draw(&vui, &mut r, &empty, 0, &mut cues);
        assert_eq!(w.key(&vui, &mut r, &empty, key::CROSS, true, 0, &mut cues), None);
        assert!(!w.options.visible, "no row, no popup");
    }

    /// By the pointer, as on the who list: a row selected, then its popup opened;
    /// a popup's line taken at once, off it closed; a heading sorts by its column;
    /// the line under the rows is □; elsewhere nothing.
    #[test]
    fn a_pointer_selects_sorts_and_looks() {
        let (vui, mut r) = (vui(), NullRaster);
        let (mut w, b, mut cues) = (BoardWnd::default(), Board { list: rows(), ..Default::default() }, Vec::new());
        w.open(&vui, &r);
        w.draw(&vui, &mut r, &b, 0, &mut cues);
        let at = |w: &BoardWnd, x: i32, row: i32| mid(rows_rect(&w.window, &vui, &NullRaster, x, row, 60, 1));
        let p = at(&w, 50, 2);
        assert_eq!(w.point(p), [MOVED]);
        assert_eq!((w.sel, w.point(p)), (1, vec![key::CROSS]));
        let p = at(&w, 50, 7);
        assert!(w.point(p).is_empty(), "past the rows");
        assert!(w.point([5.0, 5.0]).is_empty(), "off the window");
        let p = at(&w, 310, 0);
        assert_eq!((w.sel, w.selected(&b).map(|e| e.id)), (1, Some(5)));
        assert_eq!((w.point(p), w.sort[0]), (vec![MOVED], Column::Server));
        w.key(&vui, &mut r, &b, key::CROSS, true, 0, &mut cues);
        assert_eq!((w.sel, w.selected(&b).map(|e| e.id)), (0, Some(5)), "the row kept, its popup opened before any frame");
        w.options.visible = false;
        let p = at(&w, 60, 11);
        assert_eq!(w.point(p), [key::SQUARE]);
        w.key(&vui, &mut r, &b, key::SQUARE, true, 0, &mut cues);
        w.draw(&vui, &mut r, &b, 0, &mut cues);
        assert!(w.options.visible);
        assert_eq!(w.point([5.0, 5.0]), [key::TRIANGLE], "off the popup");
        assert_eq!(w.point([320.0, 190.0]), [key::CROSS], "on its middle line");
    }
}
