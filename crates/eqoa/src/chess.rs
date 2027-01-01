//! The chess tables of Muniel's Tea Garden (jibrish, 2026-12-31: "create a chess game
//! in muniels tea garden, players should play against each other"), on a server that has
//! them (go-eqoa-server's `net::session::OP_CHESS`; how a table stands and what is asked
//! of it by `OP_CHESS_DATA`). The client's own: the game has no such thing.
//!
//! The board is at the left, the player's own side at the bottom. At the right are the
//! two players and their clocks, the bet, the moves and what can be done. The server
//! keeps the game: it says which moves may be made, so nothing here knows the rules.
//!
//! Keys: the arrows go over the board and, past its right edge, over the buttons; ✕
//! picks a piece up, puts it down and presses a button; ○ is the leaderboard and back;
//! △ puts a piece back, or closes the window. A game goes on with its window closed.
//! A pointer clicks a piece, then where it goes. The keys that open the chat line in play
//! (Enter, `/`, T, R; a pad's R3) open one over the board; ✕ is E and Space.

use crate::editbox::{EditBox, EditUp};
use crate::pointer::{Hits, MOVED, key};
use net::stream::{Reader, Writer};
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// The picture of the pieces in the HUD's layer (`pieces`): the client's own.
pub const PIECES: u32 = 0x7EE5_0001;
/// A piece's cell in it.
const CELL: i32 = 96;

/// The bets a player may pick.
const BETS: [u32; 14] = [0, 100, 250, 500, 1000, 2500, 5000, 10000, 15000, 25000, 50000, 75000, 90000, 100000];

const WHITE: u8 = 0;

/// How a table stands (`protocol/opcodes_chess.go`'s phases).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Free,
    Waiting,
    Playing,
    Over,
    Shut,
}

/// One side of the table: White, or the one waiting; then Black.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    pub name: String,
    pub rating: u16,
    /// what the game moved it by
    pub moved: i16,
    pub ms: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub name: String,
    pub phase: Phase,
    /// the player's side, 0 White; none for one who watches
    pub side: Option<u8>,
    /// it is the player who waits
    pub waiting: bool,
    pub rated: bool,
    pub check: bool,
    /// the game may still be called off
    pub off: bool,
    /// the clocks stand still
    pub held: bool,
    pub most: u32,
    pub bet: u32,
    pub offer: u32,
    pub sides: [Side; 2],
    pub turn: u8,
    /// the side that offers a draw
    pub draw: Option<u8>,
    pub board: [u8; 64],
    pub last: [u8; 2],
    pub made: u16,
    pub moves: Vec<String>,
    pub result: String,
    pub legal: Vec<[u8; 3]>,
}

impl Default for Table {
    fn default() -> Self {
        Table { name: String::new(), phase: Phase::Free, side: None, waiting: false, rated: true, check: false, off: false, held: false, most: 0, bet: 0, offer: 0, sides: Default::default(), turn: 0, draw: None, board: [0; 64], last: [255; 2], made: 0, moves: Vec::new(), result: String::new(), legal: Vec::new() }
    }
}

/// A player's record on the leaderboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leader {
    pub name: String,
    pub rating: u16,
    pub won: u16,
    pub lost: u16,
    pub drawn: u16,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leaders {
    /// how many rated games it takes to be on it
    pub games: u8,
    pub top: Vec<Leader>,
    /// the player's own place, 0 for none, and record
    pub place: u16,
    pub mine: Leader,
}

/// What a message of the server's was.
#[derive(Debug, PartialEq)]
pub enum Told {
    /// the table, and whether its window is to open
    Table(Box<Table>, bool),
    Leaders(Leaders),
}

/// `OP_CHESS_DATA`'s body. `None` for another version, a kind not known or one cut
/// short.
pub fn recv(data: &[u8]) -> Option<Told> {
    let mut r = Reader::new(data);
    if r.u8() != 1 {
        return None;
    }
    let text = |r: &mut Reader| String::from_utf8_lossy(&r.string(1024)).into_owned();
    let record = |r: &mut Reader| Leader { name: String::new(), rating: r.u16(), won: r.u16(), lost: r.u16(), drawn: r.u16() };
    match r.u8() {
        1 => {
            let flags = r.u8();
            let mut t = Table { rated: flags & 2 != 0, check: flags & 4 != 0, off: flags & 8 != 0, held: flags & 16 != 0, name: text(&mut r), ..Default::default() };
            t.phase = match r.u8() {
                0 => Phase::Free,
                1 => Phase::Waiting,
                2 => Phase::Playing,
                3 => Phase::Over,
                _ => Phase::Shut,
            };
            let you = r.u8();
            (t.side, t.waiting) = (matches!(you, 1 | 2).then(|| you - 1), you == 3);
            (t.most, t.bet, t.offer) = (r.u32(), r.u32(), r.u32());
            for s in &mut t.sides {
                s.name = text(&mut r);
                (s.rating, s.moved, s.ms) = (r.u16(), r.u16() as i16, r.u32());
            }
            t.turn = r.u8() & 1;
            t.draw = r.u8().checked_sub(1).filter(|d| *d < 2);
            for q in &mut t.board {
                *q = r.u8().min(12);
            }
            t.last = [r.u8(), r.u8()];
            t.made = r.u16();
            t.moves = text(&mut r).split_whitespace().map(str::to_string).collect();
            t.result = text(&mut r);
            for _ in 0..r.u8() {
                t.legal.push([r.u8() & 63, r.u8() & 63, r.u8()]);
            }
            (!r.error).then(|| Told::Table(Box::new(t), flags & 1 != 0))
        }
        2 => {
            let mut l = Leaders { games: r.u8(), ..Default::default() };
            for _ in 0..r.u8() {
                let name = text(&mut r);
                l.top.push(Leader { name, ..record(&mut r) });
                if r.error {
                    return None;
                }
            }
            l.place = r.u16();
            l.mine = record(&mut r);
            (!r.error).then_some(Told::Leaders(l))
        }
        _ => None,
    }
}

/// What the window asks of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum ChessUp {
    Close,
    Sit(u32),
    Rise,
    Play(u32),
    Move([u8; 3], u16),
    Resign,
    /// the game called off, never a resignation
    CallOff,
    Draw,
    /// the draw offered taken
    Accept,
    NoDraw,
    Leaders,
    /// a line of chat typed over the board
    Chat(String),
}

/// The window closed on a table the player has no part in: no more is sent of it.
pub fn ask_close(table: &str) -> Vec<u8> {
    ask(1, |w| {
        w.wide(table);
    })
}

fn ask(kind: u8, body: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::op(net::session::OP_CHESS_DATA);
    w.u8(kind);
    body(&mut w);
    w.data
}

impl ChessUp {
    /// The ask it sends, `None` for the client's own.
    pub fn ask(&self) -> Option<Vec<u8>> {
        let num = |kind, n: u32| {
            ask(kind, |w| {
                w.u32(n);
            })
        };
        Some(match self {
            ChessUp::Close | ChessUp::Chat(_) => return None,
            ChessUp::Sit(bet) => num(2, *bet),
            ChessUp::Rise => ask(3, |_| {}),
            ChessUp::Play(offer) => num(4, *offer),
            ChessUp::Move(m, made) => ask(5, |w| {
                w.u8(m[0]).u8(m[1]).u8(m[2]).u16(*made);
            }),
            ChessUp::Resign => ask(6, |_| {}),
            ChessUp::Draw => ask(7, |_| {}),
            ChessUp::NoDraw => ask(8, |_| {}),
            ChessUp::Leaders => ask(9, |_| {}),
            ChessUp::CallOff => ask(10, |_| {}),
            ChessUp::Accept => ask(11, |_| {}),
        })
    }
}

/// A square of the board, in frame pixels.
const SQ: i32 = 38;
const BOARD: i32 = 8 * SQ;
/// The page's width, and the window's rows.
const PAGE: i32 = 570;
const ROWS: i32 = 19;
/// The panel right of the board: where it starts, and its width.
const PANEL: i32 = BOARD + 16;
const PANEL_W: i32 = PAGE - PANEL;
/// The leaderboard's players shown at once.
const LEADER_ROWS: usize = 10;
/// How long "Resign?" waits for its second press (ms).
const SURE_MS: i64 = 4000;
/// How long after the table turned to something else its buttons do nothing (ms): a press
/// was meant for what was there before.
const SETTLE_MS: i64 = 600;
/// A clock with less than this left is red (ms).
const LOW_MS: i64 = 60_000;

/// The hits: a square is its own number, a button of the panel `BUTTON` and its place.
const BUTTON: i32 = 100;
const PROMO: i32 = 200;
const CLOSE: i32 = 300;
const LESS: i32 = 301;
const MORE: i32 = 302;
const PAGE_UP: i32 = 303;
const PAGE_DOWN: i32 = 304;

const EDGE: [f32; 4] = [0.35, 0.29, 0.20, 1.0];
const SOFT: [f32; 4] = [0.75, 0.70, 0.58, 1.0];
const PLATE: [f32; 4] = [0.83, 0.78, 0.66, 1.0];
const PICKED: [f32; 4] = [0.95, 0.91, 0.80, 1.0];
const GOLD: [f32; 4] = [0.90, 0.72, 0.30, 1.0];
const LIGHT: [f32; 4] = [0.93, 0.87, 0.74, 1.0];
const DARK: [f32; 4] = [0.58, 0.42, 0.28, 1.0];
const LIGHT_LAST: [f32; 4] = [0.93, 0.85, 0.48, 1.0];
const DARK_LAST: [f32; 4] = [0.76, 0.62, 0.27, 1.0];
const HELD: [f32; 4] = [0.55, 0.70, 0.40, 1.0];
const CHECK: [f32; 4] = [0.85, 0.36, 0.28, 1.0];
const CURSOR: [f32; 4] = [0.12, 0.35, 0.70, 1.0];
const HINT: [f32; 4] = [0.30, 0.48, 0.22, 1.0];
/// Words of less weight than the rest.
const FAINT: [f32; 4] = [0.33, 0.29, 0.23, 1.0];
const RED: [f32; 4] = [0.70, 0.08, 0.05, 1.0];

/// A button of the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Bet,
    Sit,
    Rise,
    Play,
    Draw,
    Accept,
    NoDraw,
    Resign,
    CallOff,
    Leaders,
}

/// What was clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Clicked {
    Square(u8),
    Button(Does),
    /// a bet a step higher, or lower
    Bet(bool),
}

#[derive(Default)]
pub struct ChessWnd {
    pub table: Table,
    leaders: Option<Leaders>,
    /// the leaderboard is up, from this place on
    board_of: Option<usize>,
    /// when the table was told (`Vui::time`): its clocks run from then
    told: i64,
    window: Window,
    hits: Hits,
    /// the square the keys are on, or with `panel` the button
    cursor: u8,
    panel: Option<usize>,
    /// squares and buttons clicked, each waiting for its ✕: two in one frame are two
    clicked: std::collections::VecDeque<Clicked>,
    /// when what the buttons do last changed under the player
    turned: Option<i64>,
    /// the chat line over the board, while it is typed in
    chat: EditBox,
    chatting: bool,
    /// the piece picked up
    held: Option<u8>,
    /// a pawn's last step, which waits for the piece it becomes
    promo: Option<[u8; 2]>,
    promo_sel: usize,
    bet: usize,
    /// "Resign?" pressed once, when
    sure: Option<i64>,
    /// a move sent that the server has yet to answer: the moves made before it
    sent: Option<u16>,
}

/// The place of side `side`'s square `sq` on the board as drawn: column and row, the
/// player's own side at the bottom.
fn place(sq: u8, flip: bool) -> [i32; 2] {
    let (f, r) = ((sq % 8) as i32, (sq / 8) as i32);
    if flip { [7 - f, r] } else { [f, 7 - r] }
}

fn square(at: [i32; 2], flip: bool) -> u8 {
    (if flip { at[1] * 8 + 7 - at[0] } else { (7 - at[1]) * 8 + at[0] }) as u8
}

/// A clock's words: "9:58".
fn clock(ms: i64) -> String {
    let s = (ms.max(0) + 999) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// An amount as "10,000".
pub fn amount(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl ChessWnd {
    /// Opened, or, `up` already, turned to what its table begins: a line half typed stays.
    pub fn open(&mut self, vui: &Vui, r: &dyn Raster, up: bool) {
        // high, so that the chat box shows under it
        self.window.init(vui, r, [320, 196], 620, ROWS, 0);
        self.window.open(true);
        (self.board_of, self.held, self.promo, self.sure) = (None, None, None, None);
        self.clicked.clear();
        self.chatting &= up;
        self.panel = Some(0);
        if self.table.phase == Phase::Playing && self.table.side.is_some() {
            self.at_board();
        }
    }

    /// The keys on the board: on the player's king's pawn.
    fn at_board(&mut self) {
        self.panel = None;
        self.cursor = if self.table.side == Some(1) { 52 } else { 12 };
    }

    /// When the table last taken came, by the clock the window is drawn by.
    pub fn came(&mut self, at: i64) {
        if self.turned == Some(self.told) {
            self.turned = Some(at);
        }
        self.told = at;
    }

    /// The table as the server has it now. What it makes a sound of (`sound::Cue::Ui`).
    pub fn take(&mut self, t: Table, now: i64) -> Option<i32> {
        let buttons = self.buttons();
        let was = std::mem::replace(&mut self.table, t);
        if !was.name.is_empty() && (was.name != self.table.name || buttons != self.buttons() || was.offer != self.table.offer) {
            self.turned = Some(now);
        }
        let t = &self.table;
        self.told = now;
        self.sent = None;
        let begun = t.phase == Phase::Playing && (was.phase != Phase::Playing || was.name != t.name);
        if was.phase != t.phase || was.made != t.made || was.name != t.name {
            (self.held, self.promo) = (None, None);
        }
        if was.phase != t.phase || was.name != t.name {
            (self.sure, self.panel) = (None, Some(0));
            if t.phase == Phase::Over {
                // the same again, for one who played: a watcher picks its own
                self.bet = t.side.and_then(|_| BETS.iter().rposition(|b| *b <= t.bet)).unwrap_or(0);
            }
            if begun && t.side.is_some() {
                self.at_board();
            }
        }
        let n = self.buttons().len();
        self.panel = self.panel.map(|p| p.min(n.saturating_sub(1)));
        let t = &self.table;
        if begun || t.phase == Phase::Over && was.phase == Phase::Playing || t.draw.is_some() && t.draw != was.draw {
            return Some(15);
        }
        (t.made != was.made).then_some(11)
    }

    pub fn take_leaders(&mut self, l: Leaders) {
        self.leaders = Some(l);
    }

    /// The middle of a square as drawn last (tests).
    #[cfg(test)]
    pub fn square_at(&self, sq: i32) -> [f32; 2] {
        self.hits.middle_of(sq).unwrap()
    }

    /// The player's turn, in a game of its own.
    pub fn my_turn(&self) -> bool {
        self.table.phase == Phase::Playing && self.table.side == Some(self.table.turn) && self.table.result.is_empty()
    }

    /// Whether the player has a part in what goes on at the table.
    pub fn taking_part(&self) -> bool {
        self.table.waiting || self.table.phase == Phase::Playing && self.table.side.is_some()
    }

    fn flip(&self) -> bool {
        self.table.side == Some(1)
    }

    /// What is left on a side's clock.
    fn left(&self, side: u8, now: i64) -> i64 {
        let ms = self.table.sides[side as usize].ms as i64;
        let runs = self.table.phase == Phase::Playing && !self.table.held && self.table.turn == side;
        (ms - if runs { (now - self.told).max(0) } else { 0 }).max(0)
    }

    fn bets(&self) -> usize {
        BETS.iter().filter(|b| **b <= self.table.most).count().max(1)
    }

    fn buttons(&self) -> Vec<Does> {
        let t = &self.table;
        let mut out = match t.phase {
            Phase::Free | Phase::Over => vec![Does::Sit, Does::Bet],
            Phase::Waiting if t.waiting => vec![Does::Rise],
            Phase::Waiting => vec![Does::Play],
            Phase::Playing if t.side.is_some() && t.result.is_empty() => {
                let end = if t.off { Does::CallOff } else { Does::Resign };
                match t.draw {
                    Some(d) if Some(d) != t.side => vec![Does::Accept, Does::NoDraw, end],
                    _ => vec![Does::Draw, end],
                }
            }
            _ => Vec::new(),
        };
        out.push(Does::Leaders);
        out
    }

    fn may_move(&self, sq: u8) -> bool {
        self.table.legal.iter().any(|m| m[0] == sq)
    }

    /// The board pressed at `sq`: a piece picked up, put down or let go.
    fn press_square(&mut self, sq: u8, cues: &mut Vec<i32>) -> Option<ChessUp> {
        if self.sent.is_some() {
            return None;
        }
        if let Some(from) = self.held {
            let to: Vec<[u8; 3]> = self.table.legal.iter().filter(|m| m[0] == from && m[1] == sq).copied().collect();
            if to.len() > 1 {
                (self.promo, self.promo_sel) = (Some([from, sq]), 0);
                cues.push(11);
                return None;
            }
            if let Some(m) = to.first() {
                return self.play(*m, cues);
            }
        }
        self.held = (self.held != Some(sq) && self.may_move(sq)).then_some(sq);
        cues.push(if self.held.is_some() { 11 } else { 9 });
        None
    }

    fn play(&mut self, m: [u8; 3], cues: &mut Vec<i32>) -> Option<ChessUp> {
        cues.push(11);
        (self.held, self.promo) = (None, None);
        self.sent = Some(self.table.made);
        Some(ChessUp::Move(m, self.table.made))
    }

    fn press_button(&mut self, d: Does, now: i64, cues: &mut Vec<i32>) -> Option<ChessUp> {
        if d != Does::Leaders && self.turned.is_some_and(|at| (0..SETTLE_MS).contains(&(now - at))) {
            cues.push(9);
            return None;
        }
        cues.push(11);
        let sure = self.sure.take();
        match d {
            Does::Bet => {
                self.bet = (self.bet + 1) % self.bets();
                None
            }
            Does::Sit => Some(ChessUp::Sit(BETS[self.bet.min(self.bets() - 1)])),
            Does::Rise => Some(ChessUp::Rise),
            Does::Play => Some(ChessUp::Play(self.table.offer)),
            Does::Draw => Some(ChessUp::Draw),
            Does::Accept => Some(ChessUp::Accept),
            Does::NoDraw => Some(ChessUp::NoDraw),
            Does::CallOff => Some(ChessUp::CallOff),
            Does::Resign => {
                if sure.is_some_and(|at| (0..SURE_MS).contains(&(now - at))) {
                    return Some(ChessUp::Resign);
                }
                self.sure = Some(now);
                None
            }
            Does::Leaders => {
                self.board_of = Some(0);
                Some(ChessUp::Leaders)
            }
        }
    }

    fn by_page(&mut self, down: bool) -> bool {
        let n = self.leaders.as_ref().map_or(0, |l| l.top.len());
        let Some(at) = &mut self.board_of else { return false };
        let to = if down { (*at + LEADER_ROWS).min(n.saturating_sub(LEADER_ROWS)).max(*at) } else { at.saturating_sub(LEADER_ROWS) };
        let turned = to != *at;
        *at = to;
        turned
    }

    fn more_bet(&mut self, more: bool, cues: &mut Vec<i32>) {
        let to = if more { (self.bet + 1).min(self.bets() - 1) } else { self.bet.min(self.bets() - 1).saturating_sub(1) };
        cues.push(if to == self.bet { 9 } else { 11 });
        self.bet = to;
    }

    /// A pointer at frame point `p`: the keys to press.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        if self.chatting {
            return self.chat.point(p).flatten().into_iter().collect();
        }
        let hit = self.hits.at(p);
        if self.promo.is_some() {
            return match hit {
                Some(h @ PROMO..CLOSE) => {
                    self.promo_sel = (h - PROMO) as usize;
                    vec![key::CROSS]
                }
                _ => vec![key::TRIANGLE],
            };
        }
        match hit {
            Some(sq @ 0..64) => {
                if self.table.legal.is_empty() {
                    (self.panel, self.cursor) = (None, sq as u8);
                    return vec![MOVED];
                }
                self.clicked.push_back(Clicked::Square(sq as u8));
                vec![key::CROSS]
            }
            Some(CLOSE) => vec![if self.board_of.is_some() { key::CIRCLE } else { key::TRIANGLE }],
            Some(h @ (LESS | MORE)) => {
                self.clicked.push_back(Clicked::Bet(h == MORE));
                vec![key::CROSS]
            }
            Some(PAGE_UP) => vec![key::UP],
            Some(PAGE_DOWN) => vec![key::DOWN],
            Some(h @ BUTTON..PROMO) => {
                match self.buttons().get((h - BUTTON) as usize) {
                    Some(d) => {
                        self.clicked.push_back(Clicked::Button(*d));
                        vec![key::CROSS]
                    }
                    None => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    /// The chat line has the keys.
    pub fn chatting(&self) -> bool {
        self.chatting
    }

    /// The chat line opened over the board, begun with `text`.
    pub fn begin_chat(&mut self, text: &str, now: i64) {
        if !self.chatting {
            crate::gram::edit_field(&mut self.chat, 2, false, 128, [320, 210], &wide(text), now);
            self.chatting = true;
            self.clicked.clear();
        }
    }

    /// A key of the chat line's.
    pub fn chat_key(&mut self, vui: &Vui, r: &mut dyn Raster, k: i32, down: bool, cues: &mut Vec<i32>) -> Option<ChessUp> {
        if !down {
            self.chat.key_up(k);
            return None;
        }
        match self.chat.key(vui, r, k, vui.time, cues) {
            EditUp::Done(_) => {
                self.chatting = false;
                let line = String::from_utf16_lossy(&self.chat.text).trim().to_string();
                return (!line.is_empty()).then_some(ChessUp::Chat(line));
            }
            EditUp::Cancel => self.chatting = false,
            EditUp::None => {}
        }
        None
    }

    /// A key pressed.
    pub fn key(&mut self, k: i32, now: i64, cues: &mut Vec<i32>) -> Option<ChessUp> {
        let k = match k {
            17 => key::LEFT,
            18 => key::RIGHT,
            19 => key::UP,
            20 => key::DOWN,
            13 => key::CROSS,
            27 => key::TRIANGLE,
            k => k,
        };
        // whose click this ✕ is; one made on what is under a box now up is no press of it
        let clicked = if k == key::CROSS { self.clicked.pop_front() } else { None };
        if clicked.is_some() && (self.board_of.is_some() || self.promo.is_some()) {
            return None;
        }
        if self.board_of.is_some() {
            match k {
                key::UP | key::DOWN => {
                    let turned = self.by_page(k == key::DOWN);
                    cues.push(if turned { 11 } else { 9 });
                }
                key::CIRCLE | key::TRIANGLE | key::CROSS => {
                    cues.push(8);
                    self.board_of = None;
                }
                _ => {}
            }
            return None;
        }
        if let Some([from, to]) = self.promo {
            match k {
                key::LEFT | key::RIGHT => {
                    self.promo_sel = (self.promo_sel + if k == key::LEFT { 3 } else { 1 }) % 4;
                    cues.push(11);
                }
                key::CROSS => return self.play([from, to, 5 - self.promo_sel as u8], cues),
                key::TRIANGLE | key::CIRCLE => {
                    cues.push(8);
                    (self.promo, self.held) = (None, None);
                }
                _ => {}
            }
            return None;
        }
        let buttons = self.buttons();
        match clicked {
            Some(Clicked::Square(sq)) => (self.panel, self.cursor) = (None, sq),
            Some(Clicked::Button(d)) => match buttons.iter().position(|b| *b == d) {
                Some(i) => self.panel = Some(i),
                None => return None, // gone since
            },
            Some(Clicked::Bet(more)) => {
                if let Some(i) = buttons.iter().position(|b| *b == Does::Bet) {
                    self.panel = Some(i);
                    self.more_bet(more, cues);
                }
                return None;
            }
            None => {}
        }
        match (k, self.panel) {
            (key::TRIANGLE, _) => {
                cues.push(8);
                if self.held.take().is_some() {
                    return None;
                }
                Some(ChessUp::Close)
            }
            (key::CIRCLE, _) => self.press_button(Does::Leaders, now, cues),
            (key::CROSS, None) => self.press_square(self.cursor, cues),
            (key::CROSS, Some(i)) => buttons.get(i).copied().and_then(|d| self.press_button(d, now, cues)),
            (key::LEFT | key::RIGHT, Some(i)) if buttons.get(i) == Some(&Does::Bet) => {
                self.more_bet(k == key::RIGHT, cues);
                None
            }
            (key::LEFT, Some(_)) => {
                self.panel = None;
                self.cursor = square([7, place(self.cursor, self.flip())[1]], self.flip());
                cues.push(11);
                None
            }
            (key::UP | key::DOWN, Some(i)) => {
                let to = if k == key::UP { i.saturating_sub(1) } else { (i + 1).min(buttons.len() - 1) };
                cues.push(if to == i { 9 } else { 11 });
                self.panel = Some(to);
                None
            }
            (key::LEFT | key::RIGHT | key::UP | key::DOWN, None) => {
                let [x, y] = place(self.cursor, self.flip());
                let to = match k {
                    key::LEFT => [x - 1, y],
                    key::RIGHT => [x + 1, y],
                    key::UP => [x, y - 1],
                    _ => [x, y + 1],
                };
                if to[0] > 7 {
                    self.panel = Some(0);
                    cues.push(11);
                } else if to.iter().all(|v| (0..8).contains(v)) {
                    self.cursor = square(to, self.flip());
                    cues.push(11);
                } else {
                    cues.push(9);
                }
                None
            }
            _ => None,
        }
    }

    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, cues: &mut Vec<i32>) {
        self.hits.clear();
        let title = if self.board_of.is_some() { lang::text("Chess Leaderboard").into_owned() } else { self.table.name.clone() };
        self.window.set_title(Some(&wide(&title)));
        crate::ui::window_backdrop(vui, r, 642);
        self.window.draw(vui, r);
        let [x0, y0] = [self.window.top_left()[0] + (620 - PAGE) / 2, self.window.row_center(vui, r, 0)[1] - 8];
        if self.board_of.is_some() {
            self.draw_leaders(vui, r, [x0, y0]);
        } else {
            self.draw_board(vui, r, [x0, y0]);
            self.draw_panel(vui, r, [x0 + PANEL, y0]);
        }
        let y = self.window.row_center(vui, r, ROWS - 1)[1] + 2;
        if crate::settings::pc_mode() {
            let s = if self.board_of.is_some() { "Back" } else { "Close" };
            self.button(vui, r, &lang::text(s), [x0 + PAGE - 110, y - 12, x0 + PAGE, y + 12], CLOSE, false);
        } else {
            let does = if self.board_of.is_some() {
                format!("|t{}", lang::text("Back"))
            } else {
                format!("|x{}   |c{}   |t{}", lang::text("Select"), lang::text("Leaderboard"), lang::text("Close"))
            };
            lang::plain(|| self.window.text_box(vui, r, &wide(&does), (620 - PAGE) / 2, ROWS - 1, PAGE, 1, UI_COLORS[0], 2));
        }
        if self.chatting {
            self.chat.draw(vui, r, vui.time, cues);
        }
    }

    fn draw_board(&mut self, vui: &Vui, r: &mut dyn Raster, [x0, y0]: [i32; 2]) {
        let (t, flip) = (&self.table, self.flip());
        vui.fill_rectangle(r, [[x0 - 3, y0 - 3], [x0 + BOARD + 3, y0 + BOARD + 3]], EDGE);
        let shown = t.phase == Phase::Playing || t.phase == Phase::Over;
        for sq in 0..64u8 {
            let [c, w] = place(sq, flip);
            let (x, y) = (x0 + c * SQ, y0 + w * SQ);
            let light = (c + w) % 2 == 0;
            let q = t.board[sq as usize];
            let king = q == 6 + 6 * t.turn;
            let ground = if self.held == Some(sq) {
                HELD
            } else if shown && t.check && king {
                CHECK
            } else if shown && t.last.contains(&sq) {
                if light { LIGHT_LAST } else { DARK_LAST }
            } else if light {
                LIGHT
            } else {
                DARK
            };
            vui.fill_rectangle(r, [[x, y], [x + SQ, y + SQ]], ground);
            if q > 0 {
                draw_piece(r, q, [x + 1, y + 1], SQ - 2);
            }
            if self.held.is_some_and(|from| t.legal.iter().any(|m| m[0] == from && m[1] == sq)) {
                if q > 0 {
                    frame(vui, r, [x, y, x + SQ, y + SQ], 3, HINT); // it can be taken
                } else {
                    let m = SQ / 2;
                    for (dx, dy) in [(5, 3), (3, 5)] {
                        vui.fill_rectangle(r, [[x + m - dx, y + m - dy], [x + m + dx, y + m + dy]], HINT);
                    }
                }
            }
            if self.panel.is_none() && self.cursor == sq && !crate::settings::pc_mode() {
                frame(vui, r, [x, y, x + SQ, y + SQ], 3, CURSOR);
            }
            self.hits.push([x, y, x + SQ, y + SQ], sq as i32);
        }
        // the files' letters and the ranks' numbers, in the squares' corners
        for i in 0..8 {
            let file = if flip { 7 - i } else { i };
            let rank = if flip { i + 1 } else { 8 - i };
            let ink = |light: bool| if light { DARK } else { LIGHT };
            let s = ((b'a' + file as u8) as char).to_string();
            r.draw_string_scaled([(x0 + i * SQ + SQ - 8) as f32, (y0 + BOARD - 12) as f32], ink((i + 7) % 2 == 0), &wide(&s), 0.6);
            r.draw_string_scaled([(x0 + 2) as f32, (y0 + i * SQ + 1) as f32], ink(i % 2 == 0), &wide(&rank.to_string()), 0.6);
        }
        if self.promo.is_some() {
            let (x, y) = (x0 + (BOARD - 4 * 56) / 2, y0 + (BOARD - 56) / 2);
            vui.fill_rectangle(r, [[x - 6, y - 6], [x + 4 * 56 + 6, y + 62]], EDGE);
            for i in 0..4 {
                let a = [x + 56 * i + 2, y + 2, x + 56 * i + 54, y + 54];
                vui.fill_rectangle(r, [[a[0], a[1]], [a[2], a[3]]], if self.promo_sel == i as usize { GOLD } else { LIGHT });
                draw_piece(r, 5 - i as u8 + 6 * self.table.turn, [a[0] + 2, a[1] + 2], 48);
                self.hits.push(a, PROMO + i);
            }
        }
    }

    fn button(&mut self, vui: &Vui, r: &mut dyn Raster, s: &str, a: [i32; 4], hit: i32, on: bool) {
        vui.fill_rectangle(r, [[a[0], a[1]], [a[2], a[3]]], EDGE);
        vui.fill_rectangle(r, [[a[0] + 1, a[1] + 1], [a[2] - 1, a[3] - 1]], if on { GOLD } else { PLATE });
        say(vui, r, s, [a[0] + 2, (a[1] + a[3]) / 2], a[2] - a[0] - 4, UI_COLORS[0], true);
        self.hits.push(a, hit);
    }

    /// A player's plate: its name and rating, and its clock, gold on its turn.
    fn plate(&mut self, vui: &Vui, r: &mut dyn Raster, side: u8, [x, y]: [i32; 2], now: i64) {
        let t = &self.table;
        let s = &t.sides[side as usize];
        let turn = t.phase == Phase::Playing && t.turn == side && t.result.is_empty();
        vui.fill_rectangle(r, [[x, y], [x + PANEL_W, y + 40]], EDGE);
        vui.fill_rectangle(r, [[x + 1, y + 1], [x + PANEL_W - 1, y + 39]], if turn { GOLD } else { SOFT });
        draw_piece(r, 1 + 6 * side, [x + 2, y + 4], 32);
        say(vui, r, &s.name, [x + 38, y + 12], PANEL_W - 104, UI_COLORS[0], false);
        let rating = if s.moved != 0 { format!("{} ({:+})", s.rating, s.moved) } else { s.rating.to_string() };
        say(vui, r, &rating, [x + 38, y + 28], PANEL_W - 104, FAINT, false);
        let left = self.left(side, now);
        vui.fill_rectangle(r, [[x + PANEL_W - 62, y + 6], [x + PANEL_W - 5, y + 34]], PICKED);
        say(vui, r, &clock(left), [x + PANEL_W - 62, y + 20], 57, if left < LOW_MS { RED } else { UI_COLORS[0] }, true);
    }

    fn draw_panel(&mut self, vui: &Vui, r: &mut dyn Raster, [x, y0]: [i32; 2]) {
        let now = vui.time;
        let t = self.table.clone();
        let bet = if t.bet > 0 { lang::fill("Bet: {} tunar each", &[&amount(t.bet)]) } else { lang::text("No bet").into_owned() };
        let mut lines: Vec<(String, [f32; 4])> = Vec::new();
        let mut line = |s: String, c: [f32; 4]| lines.push((s, c));
        match t.phase {
            Phase::Playing | Phase::Over => {
                let below = t.side.unwrap_or(WHITE);
                self.plate(vui, r, 1 - below, [x, y0], now);
                self.plate(vui, r, below, [x, y0 + BOARD - 40], now);
                let bet = if t.rated { bet } else { format!("{bet}, {}", lang::text("unrated")) };
                say(vui, r, &bet, [x, y0 + 52], PANEL_W, FAINT, true);
                self.draw_moves(vui, r, &t, [x, y0 + 64], if t.phase == Phase::Over { 3 } else { 4 });
                let y = y0 + if t.phase == Phase::Over { 122 } else { 139 };
                let status = if !t.result.is_empty() {
                    t.result.clone()
                } else if t.held {
                    lang::text("Waiting for both players to come back.").into_owned()
                } else if t.draw.is_some() && t.draw == t.side {
                    lang::text("You offered a draw.").into_owned()
                } else if let Some(d) = t.draw {
                    lang::fill("{} offers a draw.", &[&t.sides[d as usize].name])
                } else if t.side == Some(t.turn) {
                    lang::text(if t.check { "Check! Your move." } else { "Your move." }).into_owned()
                } else {
                    lang::fill("{} to move.", &[&t.sides[t.turn as usize].name])
                };
                paragraph(vui, r, &status, [x, y + 8], PANEL_W, if self.my_turn() { UI_COLORS[0] } else { FAINT });
            }
            Phase::Waiting if t.waiting => {
                line(lang::text("Waiting for a player...").into_owned(), UI_COLORS[0]);
                line(bet, FAINT);
                line(lang::text("You can close this window. Stay near the table and it opens again when someone plays.").into_owned(), FAINT);
            }
            Phase::Waiting => {
                line(lang::fill("{} ({}) wants to play.", &[&t.sides[0].name, &t.sides[0].rating.to_string()]), UI_COLORS[0]);
                line(bet, UI_COLORS[0]);
                if t.bet > 0 {
                    line(lang::fill("The winner gets {} tunar.", &[&amount(2 * t.bet)]), FAINT);
                }
                line(lang::text("10 minutes each for all your moves.").into_owned(), FAINT);
            }
            Phase::Free => {
                line(lang::text("No one is playing here.").into_owned(), UI_COLORS[0]);
                line(lang::text("Choose a bet, then wait for another player. 10 minutes each for all your moves. The winner gets both bets.").into_owned(), FAINT);
            }
            Phase::Shut => line(lang::text("This table is closed.").into_owned(), UI_COLORS[0]),
        }
        let mut y = y0 + 14;
        for (s, c) in lines {
            y = paragraph(vui, r, &s, [x, y], PANEL_W, c) + 8;
        }
        // the buttons, from the bottom up; a game's are over the player's own plate
        let buttons = self.buttons();
        let floor = y0 + BOARD - if matches!(t.phase, Phase::Playing | Phase::Over) { 46 } else { 0 };
        let two = |d: Does| matches!(d, Does::Accept | Does::NoDraw);
        let paired = buttons.contains(&Does::NoDraw);
        let rows = buttons.len() as i32 - paired as i32;
        let mut top = floor - 28 * rows;
        let sure = self.sure.is_some_and(|at| (0..SURE_MS).contains(&(now - at)));
        for (i, d) in buttons.into_iter().enumerate() {
            let mut a = [x, top, x + PANEL_W, top + 24];
            if paired && two(d) {
                if d == Does::Accept { a[2] = x + PANEL_W / 2 - 2 } else { a[0] = x + PANEL_W / 2 + 2 }
            }
            let s = match d {
                Does::Bet => {
                    let bet = BETS[self.bet.min(self.bets() - 1)];
                    let s = if bet > 0 { lang::fill("Bet: {}", &[&amount(bet)]) } else { lang::text("No bet").into_owned() };
                    self.button(vui, r, "-", [x, top, x + 30, top + 24], LESS, false);
                    self.button(vui, r, "+", [x + PANEL_W - 30, top, x + PANEL_W, top + 24], MORE, false);
                    a = [x + 34, top, x + PANEL_W - 34, top + 24];
                    s
                }
                Does::Sit => lang::text(if t.phase == Phase::Over && t.side.is_some() { "Play again" } else { "Wait for a player" }).into_owned(),
                Does::Rise => lang::text("Stop waiting").into_owned(),
                Does::Play if t.bet > 0 => lang::fill("Play for {}", &[&amount(t.bet)]),
                Does::Play => lang::text("Play").into_owned(),
                Does::Draw => lang::text("Offer draw").into_owned(),
                Does::Accept => lang::text("Accept draw").into_owned(),
                Does::NoDraw => lang::text("Decline").into_owned(),
                Does::CallOff => lang::text("Call the game off").into_owned(),
                Does::Resign => lang::text(if sure { "Press again to resign" } else { "Resign" }).into_owned(),
                Does::Leaders => lang::text("Leaderboard").into_owned(),
            };
            self.button(vui, r, &s, a, BUTTON + i as i32, matches!(d, Does::Sit | Does::Play) || d == Does::Resign && sure);
            if self.panel == Some(i) && !crate::settings::pc_mode() {
                frame(vui, r, a, 3, CURSOR);
            }
            if d != Does::Accept {
                top += 28;
            }
        }
    }

    /// The last moves, a line a move of both sides'.
    fn draw_moves(&self, vui: &Vui, r: &mut dyn Raster, t: &Table, [x, y]: [i32; 2], rows: usize) {
        let first = t.made as usize - t.moves.len().min(t.made as usize);
        let lines = (t.made as usize).div_ceil(2);
        for (k, n) in (lines.saturating_sub(rows)..lines).enumerate() {
            let at = |i: usize| i.checked_sub(first).and_then(|i| t.moves.get(i)).map_or("", String::as_str);
            let y = y + 8 + 17 * k as i32;
            say(vui, r, &format!("{}.", n + 1), [x + 8, y], 40, FAINT, false);
            say(vui, r, at(2 * n), [x + 50, y], 90, UI_COLORS[0], false);
            say(vui, r, at(2 * n + 1), [x + 146, y], 90, UI_COLORS[0], false);
        }
    }

    fn draw_leaders(&mut self, vui: &Vui, r: &mut dyn Raster, [x0, y0]: [i32; 2]) {
        const COLS: [(i32, &str); 6] = [(8, "#"), (50, "Name"), (270, "Rating"), (360, "Won"), (430, "Lost"), (500, "Drawn")];
        let row = |r: &mut dyn Raster, y: i32, place: &str, l: &Leader, ground: [f32; 4]| {
            vui.fill_rectangle(r, [[x0, y], [x0 + PAGE - 36, y + 20]], ground);
            let cells = [place.to_string(), l.name.clone(), l.rating.to_string(), l.won.to_string(), l.lost.to_string(), l.drawn.to_string()];
            for ((x, _), s) in COLS.iter().zip(cells) {
                say(vui, r, &s, [x0 + x, y + 10], if *x == 50 { 210 } else { 66 }, UI_COLORS[0], false);
            }
        };
        let Some(l) = self.leaders.clone() else {
            say(vui, r, &lang::text("Looking..."), [x0, y0 + 120], PAGE, UI_COLORS[0], true);
            return;
        };
        for (x, s) in COLS {
            say(vui, r, &lang::text(s), [x0 + x, y0 + 6], 80, FAINT, false);
        }
        let from = self.board_of.unwrap_or(0);
        for (k, p) in l.top.iter().skip(from).take(LEADER_ROWS).enumerate() {
            let place = from + k + 1;
            let ground = if place == l.place as usize { GOLD } else if k % 2 == 0 { SOFT } else { PLATE };
            row(r, y0 + 20 + 22 * k as i32, &place.to_string(), p, ground);
        }
        if l.top.is_empty() {
            say(vui, r, &lang::text("No one is ranked yet."), [x0, y0 + 110], PAGE, UI_COLORS[0], true);
        }
        let end = y0 + 20 + 22 * LEADER_ROWS as i32;
        for (hit, s, more) in [(PAGE_UP, "^", from > 0), (PAGE_DOWN, "v", from + LEADER_ROWS < l.top.len())] {
            if more {
                let y = if hit == PAGE_UP { y0 + 20 } else { end - 62 };
                self.button(vui, r, s, [x0 + PAGE - 30, y, x0 + PAGE, y + 60], hit, false);
            }
        }
        let mine = Leader { name: lang::text("You").into_owned(), ..l.mine.clone() };
        let place = if l.place > 0 { l.place.to_string() } else { "-".into() };
        row(r, end + 8, &place, &mine, PICKED);
        if l.place == 0 {
            let s = lang::fill("Finish {} rated games to be ranked. Everyone starts at 1200.", &[&l.games.to_string()]);
            say(vui, r, &s, [x0, end + 42], PAGE, FAINT, true);
        }
    }
}

/// A frame `w` thick inside `a`.
fn frame(vui: &Vui, r: &mut dyn Raster, a: [i32; 4], w: i32, c: [f32; 4]) {
    for [x0, y0, x1, y1] in [[a[0], a[1], a[2], a[1] + w], [a[0], a[3] - w, a[2], a[3]], [a[0], a[1], a[0] + w, a[3]], [a[2] - w, a[1], a[2], a[3]]] {
        vui.fill_rectangle(r, [[x0, y0], [x1, y1]], c);
    }
}

/// One line of text from `at` over `w`, its middle at `at`'s height, cut to fit.
fn say(vui: &Vui, r: &mut dyn Raster, s: &str, at: [i32; 2], w: i32, c: [f32; 4], middle: bool) {
    let mut t = wide(s);
    if vui.string_width(r, &t) > w {
        let dots = wide("...");
        while !t.is_empty() && vui.string_width(r, &t) + vui.string_width(r, &dots) > w {
            t.pop();
        }
        t.extend(dots);
    }
    let x = if middle { at[0] + (w - vui.string_width(r, &t)) / 2 } else { at[0] };
    lang::plain(|| vui.draw_centered_string_ex(r, &t, x, at[1], c, 1, false));
}

/// `s` in lines of `w`, the first one's middle at `at`; where the next would be.
fn paragraph(vui: &Vui, r: &mut dyn Raster, s: &str, at: [i32; 2], w: i32, c: [f32; 4]) -> i32 {
    let mut lines: Vec<String> = Vec::new();
    for word in s.split_whitespace() {
        match lines.last_mut() {
            Some(l) if vui.string_width(r, &wide(&format!("{l} {word}"))) <= w => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    let mut y = at[1];
    for l in lines {
        say(vui, r, &l, [at[0], y], w, c, false);
        y += 17;
    }
    y
}

/// Piece `q` (1 to 12) `size` big at `at`.
fn draw_piece(r: &mut dyn Raster, q: u8, at: [i32; 2], size: i32) {
    let i = q as i32 - 1;
    r.stretch_blit(PIECES, 0, at, [size; 2], [i % 6 * CELL, i / 6 * CELL], [CELL; 2], 3, 1.0);
}

// --- the pieces' picture ---

/// A shape's distance from its edge at a point, less than 0 inside it. A piece is a
/// shape of these in a square 1 wide, 0 its middle across and its foot down.
enum Shape {
    Poly(&'static [[f32; 2]]),
    Ball([f32; 2], f32),
}

impl Shape {
    fn at(&self, p: [f32; 2]) -> f32 {
        match self {
            Shape::Ball(c, r) => (p[0] - c[0]).hypot(p[1] - c[1]) - r,
            Shape::Poly(v) => {
                let (mut near, mut inside) = (f32::MAX, false);
                for i in 0..v.len() {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    let (e, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                    let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
                    near = near.min((w[0] - e[0] * t).hypot(w[1] - e[1] * t));
                    if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < e[0] * (p[1] - a[1]) / e[1] + a[0] {
                        inside = !inside;
                    }
                }
                if inside { -near } else { near }
            }
        }
    }
}

use Shape::{Ball, Poly};

const FOOT: [Shape; 2] = [Poly(&[[-0.33, 0.06], [0.33, 0.06], [0.31, 0.16], [-0.31, 0.16]]), Poly(&[[-0.25, 0.14], [0.25, 0.14], [0.20, 0.25], [-0.20, 0.25]])];

/// Each kind's shapes over its foot, and the lines drawn in it.
fn shapes(kind: usize) -> (Vec<Shape>, Vec<Shape>) {
    let mut s: Vec<Shape> = Vec::from(FOOT);
    let mut lines = vec![Poly(&[[-0.29, 0.15], [0.29, 0.15], [0.29, 0.17], [-0.29, 0.17]])];
    match kind {
        0 => s.extend([Poly(&[[-0.18, 0.22], [0.18, 0.22], [0.07, 0.52], [-0.07, 0.52]]), Poly(&[[-0.15, 0.47], [0.15, 0.47], [0.11, 0.54], [-0.11, 0.54]]), Ball([0.0, 0.65], 0.145)]),
        1 => {
            s.push(Poly(&[[-0.21, 0.22], [0.25, 0.22], [0.28, 0.42], [0.24, 0.62], [0.13, 0.78], [0.02, 0.84], [-0.02, 0.94], [-0.09, 0.83], [-0.17, 0.74], [-0.23, 0.62], [-0.33, 0.50], [-0.31, 0.41], [-0.22, 0.38], [-0.12, 0.47], [-0.01, 0.49], [-0.05, 0.40], [-0.16, 0.32]]));
            lines.push(Ball([-0.10, 0.68], 0.028));
            lines.push(Poly(&[[0.10, 0.70], [0.17, 0.56], [0.19, 0.38], [0.21, 0.38], [0.20, 0.57], [0.12, 0.72]]));
        }
        2 => {
            s.extend([Poly(&[[-0.18, 0.22], [0.18, 0.22], [0.08, 0.46], [-0.08, 0.46]]), Poly(&[[-0.16, 0.42], [0.16, 0.42], [0.12, 0.49], [-0.12, 0.49]]), Ball([0.0, 0.89], 0.05)]);
            s.push(Poly(&[[-0.10, 0.48], [0.10, 0.48], [0.155, 0.57], [0.15, 0.66], [0.09, 0.77], [0.0, 0.86], [-0.09, 0.77], [-0.15, 0.66], [-0.155, 0.57]]));
            lines.push(Poly(&[[0.01, 0.58], [0.035, 0.57], [0.10, 0.72], [0.08, 0.74]]));
        }
        3 => {
            s.extend([Poly(&[[-0.20, 0.22], [0.20, 0.22], [0.16, 0.62], [-0.16, 0.62]]), Poly(&[[-0.25, 0.60], [0.25, 0.60], [0.25, 0.74], [-0.25, 0.74]])]);
            s.extend([Poly(&[[-0.25, 0.72], [-0.13, 0.72], [-0.13, 0.84], [-0.25, 0.84]]), Poly(&[[-0.06, 0.72], [0.06, 0.72], [0.06, 0.84], [-0.06, 0.84]]), Poly(&[[0.13, 0.72], [0.25, 0.72], [0.25, 0.84], [0.13, 0.84]])]);
            lines.push(Poly(&[[-0.18, 0.60], [0.18, 0.60], [0.18, 0.62], [-0.18, 0.62]]));
        }
        4 => {
            s.push(Poly(&[[-0.21, 0.22], [0.21, 0.22], [0.16, 0.48], [0.33, 0.80], [0.17, 0.64], [0.11, 0.87], [0.0, 0.65], [-0.11, 0.87], [-0.17, 0.64], [-0.33, 0.80], [-0.16, 0.48]]));
            s.extend([Ball([-0.33, 0.82], 0.045), Ball([-0.11, 0.89], 0.045), Ball([0.11, 0.89], 0.045), Ball([0.33, 0.82], 0.045)]);
            lines.push(Poly(&[[-0.165, 0.46], [0.165, 0.46], [0.165, 0.48], [-0.165, 0.48]]));
        }
        _ => {
            s.push(Poly(&[[-0.21, 0.22], [0.21, 0.22], [0.16, 0.44], [0.29, 0.58], [0.29, 0.69], [0.20, 0.75], [0.10, 0.73], [0.0, 0.66], [-0.10, 0.73], [-0.20, 0.75], [-0.29, 0.69], [-0.29, 0.58], [-0.16, 0.44]]));
            s.extend([Poly(&[[-0.035, 0.64], [0.035, 0.64], [0.035, 0.96], [-0.035, 0.96]]), Poly(&[[-0.11, 0.81], [0.11, 0.81], [0.11, 0.88], [-0.11, 0.88]])]);
            lines.push(Poly(&[[-0.165, 0.42], [0.165, 0.42], [0.165, 0.44], [-0.165, 0.44]]));
        }
    }
    (s, lines)
}

/// The twelve pieces, `CELL` big each, White's over Black's: width, height, RGBA.
pub fn pieces() -> (u32, u32, Vec<u8>) {
    let (w, h) = (6 * CELL as usize, 2 * CELL as usize);
    let mut out = vec![0u8; w * h * 4];
    let px = 1.0 / CELL as f32;
    let cover = |d: f32| (0.5 - d / px).clamp(0.0, 1.0);
    for kind in 0..6 {
        let (body, lines) = shapes(kind);
        for y in 0..CELL as usize {
            for x in 0..CELL as usize {
                let p = [(x as f32 + 0.5) * px - 0.5, 1.0 - (y as f32 + 0.5) * px];
                let near = |v: &[Shape]| v.iter().map(|s| s.at(p)).fold(f32::MAX, f32::min);
                let d = near(&body);
                let edge = 0.028;
                let a = cover(d - edge);
                if a <= 0.0 {
                    continue;
                }
                // its edge, and what is drawn in it, over its own colour
                let ink = (1.0 - cover(d)).max(cover(near(&lines)));
                let lit = 1.0 - 0.18 * (p[0] + 0.3).clamp(0.0, 0.7);
                for (side, (fill, line)) in [([250.0, 243.0, 226.0], [44.0, 30.0, 20.0]), ([62.0, 50.0, 46.0], [226.0, 206.0, 170.0])].into_iter().enumerate() {
                    // Black's edge stays dark round it, its inner lines light
                    let line: [f32; 3] = if side == 1 && 1.0 - cover(d) > 0.0 { [18.0, 12.0, 10.0] } else { line };
                    let at = ((side * CELL as usize + y) * w + kind * CELL as usize + x) * 4;
                    for c in 0..3 {
                        out[at + c] = (fill[c] * lit * (1.0 - ink) + line[c] * ink) as u8;
                    }
                    out[at + 3] = (a * 255.0) as u8;
                }
            }
        }
    }
    (w as u32, h as u32, out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, Said, vui};

    /// go-eqoa-server's own bytes for White before the first move (`TestChessWire`).
    pub const FIRST: &str = "01010b0f0000004368657373205461626c65204f6e650201a0860100000000000000000003000000416e6eb0040000c027090003000000426f62b0040000c0270900000004020305060302040101010101010101000000000000000000000000000000000000000000000000000000000000000007070707070707070a08090b0c09080affff00000000000000000000140112000110000617000615000810000818000911000919000a12000a1a000b13000b1b000c14000c1c000d15000d1d000e16000e1e000f17000f1f00";

    pub fn bytes(hex: &str) -> Vec<u8> {
        (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect()
    }

    pub fn first() -> Table {
        match recv(&bytes(FIRST)) {
            Some(Told::Table(t, true)) => *t,
            o => panic!("{o:?}"),
        }
    }

    fn wnd(t: Table) -> ChessWnd {
        let mut w = ChessWnd::default();
        w.take(t, 0);
        w.open(&vui(), &NullRaster, false);
        w.draw(&vui(), &mut NullRaster, &mut Vec::new());
        w
    }

    #[test]
    fn the_servers_own_bytes() {
        let t = first();
        assert_eq!((t.name.as_str(), t.phase, t.side, t.rated, t.off, t.held), ("Chess Table One", Phase::Playing, Some(0), true, true, false));
        assert_eq!((t.most, t.bet, t.sides[1].name.as_str(), t.sides[0].rating, t.sides[0].ms), (100000, 0, "Bob", 1200, 600_000));
        assert_eq!((t.board[4], t.board[60], t.board[12], t.legal.len(), t.last), (6, 12, 1, 20, [255; 2]));
        let whole = bytes(FIRST);
        for n in 0..whole.len() {
            assert_eq!(recv(&whole[..n]), None, "cut at {n}");
        }
    }

    /// Bytes of any kind read or refused, and drawn, without a fault.
    #[test]
    fn any_bytes() {
        let mut x = 7u32;
        let mut next = || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 16) as u8
        };
        for _ in 0..3000 {
            let mut b = bytes(FIRST);
            for _ in 0..4 {
                let i = next() as usize * 256 + next() as usize;
                let n = b.len();
                b[2 + i % (n - 2)] = next();
            }
            if let Some(Told::Table(t, _)) = recv(&b) {
                let mut w = wnd(*t);
                for _ in 0..12 {
                    w.key([key::CROSS, key::UP, key::DOWN, key::LEFT, key::RIGHT, key::CIRCLE, key::TRIANGLE][next() as usize % 7], 0, &mut Vec::new());
                    w.point([next() as f32 * 2.5, next() as f32 * 1.8]);
                    w.draw(&vui(), &mut NullRaster, &mut Vec::new());
                }
            }
        }
    }

    fn press(w: &mut ChessWnd, what: i32) -> Option<ChessUp> {
        let p = w.hits.middle_of(what).unwrap_or_else(|| panic!("{what} is not drawn"));
        let up = w.point(p).into_iter().filter(|k| *k != MOVED).find_map(|k| w.key(k, 0, &mut Vec::new()));
        w.draw(&vui(), &mut NullRaster, &mut Vec::new());
        up
    }

    /// A pointer plays e2e4: a click on the piece, one on where it goes. The controls:
    /// the other's piece, and a square it cannot reach, send nothing; nor does a second
    /// move before the server has answered.
    #[test]
    fn a_click_moves_a_piece() {
        let mut w = wnd(first());
        assert_eq!(press(&mut w, 52), None);
        assert_eq!((press(&mut w, 12), w.held), (None, Some(12)));
        assert_eq!((press(&mut w, 40), w.held), (None, None));
        press(&mut w, 12);
        assert_eq!(press(&mut w, 28), Some(ChessUp::Move([12, 28, 0], 0)));
        press(&mut w, 11);
        assert_eq!((press(&mut w, 27), w.held), (None, None));
        w.take(first(), 0); // refused: the table as it was
        press(&mut w, 11);
        assert_eq!(press(&mut w, 27), Some(ChessUp::Move([11, 27, 0], 0)));
        assert_eq!(ChessUp::Move([12, 28, 0], 258).ask().unwrap()[2..], [5, 12, 28, 0, 2, 1]);
    }

    /// Two clicks in one frame, a slow one, are the two squares clicked.
    #[test]
    fn two_clicks_in_a_frame() {
        let mut w = wnd(first());
        let keys: Vec<i32> = [12, 28].iter().flat_map(|&sq| { let at = w.square_at(sq); w.point(at) }).collect();
        assert_eq!(keys.iter().find_map(|k| w.key(*k, 0, &mut Vec::new())), Some(ChessUp::Move([12, 28, 0], 0)));
    }

    /// The keys do the same, and reach every button.
    #[test]
    fn the_keys_move_a_piece() {
        let mut w = wnd(first());
        let mut keys = |ks: &[i32]| ks.iter().find_map(|k| w.key(*k, 0, &mut Vec::new()));
        assert_eq!(keys(&[key::CROSS, key::UP, key::UP, key::CROSS]), Some(ChessUp::Move([12, 28, 0], 0)));
        assert_eq!(keys(&[key::RIGHT, key::RIGHT, key::RIGHT, key::RIGHT, key::CROSS]), Some(ChessUp::Draw));
        assert_eq!(keys(&[key::DOWN, key::CROSS]), Some(ChessUp::CallOff), "no one has moved");
        assert_eq!(keys(&[key::DOWN, key::CROSS]), Some(ChessUp::Leaders));
        assert_eq!(keys(&[key::TRIANGLE]), None, "back from the leaderboard");
        assert_eq!(keys(&[key::LEFT, key::TRIANGLE]), Some(ChessUp::Close));
    }

    #[test]
    fn black_sits_at_the_bottom() {
        for flip in [false, true] {
            for sq in 0..64 {
                assert_eq!(square(place(sq, flip), flip), sq);
            }
        }
        let black = |s| wnd(Table { side: s, ..first() });
        let y = |w: &ChessWnd, sq| w.hits.middle_of(sq).unwrap()[1];
        assert!(y(&black(Some(1)), 60) > y(&black(Some(1)), 4) && y(&black(None), 60) < y(&black(None), 4));
    }

    #[test]
    fn a_pawn_becomes_what_is_picked() {
        let mut t = first();
        t.board = [0; 64];
        t.board[52] = 1;
        t.legal = [5, 4, 3, 2].map(|k| [52, 60, k]).to_vec();
        let mut w = wnd(t);
        press(&mut w, 52);
        assert_eq!(press(&mut w, 60), None);
        assert_eq!(press(&mut w, PROMO + 3), Some(ChessUp::Move([52, 60, 2], 0)));
    }

    #[test]
    fn resign_asks_twice() {
        let mut w = wnd(Table { off: false, made: 2, ..first() });
        let at = |w: &ChessWnd| BUTTON + w.buttons().iter().position(|d| *d == Does::Resign).unwrap() as i32;
        let b = at(&w);
        assert_eq!(press(&mut w, b), None);
        assert_eq!(press(&mut w, b), Some(ChessUp::Resign));
        press(&mut w, b);
        w.panel = Some((b - BUTTON) as usize);
        assert_eq!(w.key(key::CROSS, SURE_MS, &mut Vec::new()), None, "too long ago");
    }

    /// Bets by the buttons beside them, never past the table's most.
    #[test]
    fn a_bet_is_picked() {
        let mut w = wnd(Table { phase: Phase::Free, side: None, most: 6000, legal: Vec::new(), ..first() });
        assert_eq!(press(&mut w, BUTTON), Some(ChessUp::Sit(0)));
        for _ in 0..3 {
            press(&mut w, MORE);
        }
        press(&mut w, LESS);
        assert_eq!(press(&mut w, BUTTON), Some(ChessUp::Sit(250)));
        for _ in 0..30 {
            press(&mut w, MORE);
        }
        assert_eq!(press(&mut w, BUTTON), Some(ChessUp::Sit(5000)));
        let w2 = wnd(Table { most: 100000, ..w.table.clone() });
        assert_eq!(BETS[w2.bets() - 1], 100000);
        let mut w = wnd(Table { phase: Phase::Waiting, side: None, offer: 77, bet: 5000, legal: Vec::new(), ..first() });
        assert_eq!(press(&mut w, BUTTON), Some(ChessUp::Play(77)));
    }

    #[test]
    fn the_clocks_run_down() {
        let mut w = wnd(first());
        assert_eq!((clock(w.left(0, 2_000)), clock(w.left(1, 2_000))), ("9:58".into(), "10:00".into()));
        assert_eq!(w.left(0, 700_000), 0);
        w.table.held = true;
        assert_eq!(w.left(0, 2_000), 600_000);
        assert_eq!((amount(5), amount(100000), amount(1234567)), ("5".into(), "100,000".into(), "1,234,567".into()));
    }

    #[test]
    fn the_leaderboard() {
        let mut b = vec![1, 2, 5, 1, 3, 0, 0, 0, b'A', b'n', b'n'];
        for n in [1260u16, 7, 2, 1, 3, 1190, 2, 4, 0] {
            b.extend(n.to_le_bytes());
        }
        let Some(Told::Leaders(l)) = recv(&b) else { panic!() };
        assert_eq!((l.games, l.place, l.top[0].name.as_str(), l.top[0].won, l.mine.rating), (5, 3, "Ann", 7, 1190));
        for n in 0..b.len() {
            assert_eq!(recv(&b[..n]), None);
        }
        let mut w = wnd(first());
        assert_eq!(w.key(key::CIRCLE, 0, &mut Vec::new()), Some(ChessUp::Leaders));
        w.take_leaders(l);
        let mut said = Said::default();
        w.draw(&vui(), &mut said, &mut Vec::new());
        assert!(said.0.iter().any(|s| s == "1260"), "{:?}", said.0);
    }

    /// A button that turned to another under the player does nothing for a moment: "Play
    /// again" is no yes to the bet of one who sat down first. A click on one that is gone
    /// presses nothing in its place.
    #[test]
    fn a_button_that_turned() {
        let over = Table { phase: Phase::Over, legal: Vec::new(), ..first() };
        let theirs = Table { phase: Phase::Waiting, side: None, bet: 100_000, offer: 9, legal: Vec::new(), ..first() };
        let mut w = wnd(over.clone());
        w.take(theirs.clone(), 1000);
        w.panel = Some(0);
        assert_eq!(w.key(key::CROSS, 1000 + SETTLE_MS - 1, &mut Vec::new()), None);
        assert_eq!(w.key(key::CROSS, 1000 + SETTLE_MS, &mut Vec::new()), Some(ChessUp::Play(9)), "the control");
        let mut w = wnd(over);
        let at = w.hits.middle_of(BUTTON).unwrap();
        assert_eq!(w.point(at), [key::CROSS]);
        w.take(theirs, 1000);
        assert_eq!(w.key(key::CROSS, 1000 + SETTLE_MS, &mut Vec::new()), None);
    }

    /// Both have moved as "Call the game off" is pressed: what is sent is never a
    /// resignation. A draw taken is not one offered.
    #[test]
    fn what_a_button_says_is_what_is_sent() {
        let mut w = wnd(first());
        let end = |w: &ChessWnd| BUTTON + w.buttons().len() as i32 - 2;
        let b = end(&w);
        assert_eq!(press(&mut w, b), Some(ChessUp::CallOff));
        assert_eq!((ChessUp::CallOff.ask().unwrap()[2], ChessUp::Resign.ask().unwrap()[2], ChessUp::Accept.ask().unwrap()[2], ChessUp::Draw.ask().unwrap()[2]), (10, 6, 11, 7));
        let mut w = wnd(Table { draw: Some(1), off: false, ..first() });
        assert_eq!(press(&mut w, BUTTON), Some(ChessUp::Accept));
    }

    /// A double click in a slow frame on what opens a box leaves nothing behind: the box is
    /// not pressed, and the next click is its own.
    #[test]
    fn a_double_click_is_not_left_over() {
        let mut t = first();
        t.board = [0; 64];
        t.board[52] = 1;
        t.legal = [5, 4, 3, 2].map(|k| [52, 60, k]).to_vec();
        t.legal.push([12, 28, 0]);
        let mut w = wnd(t);
        press(&mut w, 52);
        let at = w.square_at(60);
        let keys: Vec<i32> = (0..2).flat_map(|_| w.point(at)).collect();
        assert_eq!(keys.iter().find_map(|k| w.key(*k, 0, &mut Vec::new())), None);
        assert!(w.promo.is_some() && w.clicked.is_empty());
        w.key(key::TRIANGLE, 0, &mut Vec::new());
        w.draw(&vui(), &mut NullRaster, &mut Vec::new());
        press(&mut w, 12);
        assert_eq!(press(&mut w, 28), Some(ChessUp::Move([12, 28, 0], 0)));
    }

    /// Several clicks in a slow frame on the bet's "+" and one on "Wait for a player" are
    /// each their own.
    #[test]
    fn bet_clicks_in_a_frame() {
        let mut w = wnd(Table { phase: Phase::Free, side: None, most: 100_000, legal: Vec::new(), ..first() });
        let at = |w: &ChessWnd, h: i32| w.hits.middle_of(h).unwrap();
        let mut keys: Vec<i32> = Vec::new();
        for h in [MORE, MORE, MORE, LESS, BUTTON] {
            let p = at(&w, h);
            keys.extend(w.point(p));
        }
        let ups: Vec<_> = keys.iter().filter_map(|k| w.key(*k, 0, &mut Vec::new())).collect();
        assert_eq!(ups, [ChessUp::Sit(BETS[2])]);
    }

    /// A line typed over the board is sent, and nothing of it reaches the board; Escape
    /// takes the line away and not the board.
    #[test]
    fn chat_over_the_board() {
        let (v, mut r) = (vui(), NullRaster);
        let mut w = wnd(first());
        w.begin_chat("/tell ", 0);
        assert!(w.chatting());
        let mut up = None;
        for k in "Bob gg".chars().map(|c| c as i32).chain([13]) {
            assert!(up.is_none());
            up = w.chat_key(&v, &mut r, k, true, &mut Vec::new());
            w.draw(&v, &mut r, &mut Vec::new());
        }
        assert_eq!((up, w.chatting()), (Some(ChessUp::Chat("/tell Bob gg".into())), false));
        w.begin_chat("", 0);
        assert_eq!((w.chat_key(&v, &mut r, 27, true, &mut Vec::new()), w.chatting()), (None, false));
    }

    /// The clocks run from when the table came, not from the last frame drawn before it.
    #[test]
    fn the_clocks_run_from_when_it_came() {
        let mut w = ChessWnd::default();
        w.take(first(), 1_000); // the last frame drawn, a minute ago
        w.came(60_000);
        assert_eq!(w.left(0, 61_000), 599_000);
    }

    /// One who watched is not offered the players' bet; one who played is.
    #[test]
    fn a_watcher_picks_its_own_bet() {
        for (side, bet) in [(None, 0), (Some(0), 25_000)] {
            let mut w = wnd(Table { side, bet: 25_000, legal: Vec::new(), ..first() });
            w.take(Table { phase: Phase::Over, side, bet: 25_000, legal: Vec::new(), ..first() }, 0);
            assert_eq!(BETS[w.bet], bet);
        }
    }

    /// A game that begins as a line is typed leaves the line; another table's buttons
    /// wait as one's own do.
    #[test]
    fn a_line_stays_as_a_game_begins() {
        let mut w = wnd(Table { phase: Phase::Waiting, legal: Vec::new(), ..first() });
        w.begin_chat("he", 0);
        w.take(first(), 0);
        w.open(&vui(), &NullRaster, true);
        assert!(w.chatting());
        w.open(&vui(), &NullRaster, false);
        assert!(!w.chatting());
        w.take(Table { name: "Chess Table Two".into(), phase: Phase::Waiting, side: None, offer: 3, legal: Vec::new(), ..first() }, 5_000);
        w.panel = Some(0);
        assert_eq!(w.key(key::CROSS, 5_100, &mut Vec::new()), None);
        assert_eq!(w.key(key::CROSS, 5_000 + SETTLE_MS, &mut Vec::new()), Some(ChessUp::Play(3)));
    }

    /// Every piece is drawn, White's light and Black's dark, inside its cell.
    #[test]
    fn the_pieces_are_drawn() {
        let (w, h, px) = pieces();
        assert_eq!((w, h, px.len()), (576, 192, 576 * 192 * 4));
        for q in 0..12 {
            let (mut n, mut light, mut rim) = (0, 0u64, 0);
            for y in 0..96 {
                for x in 0..96 {
                    let p = &px[((q / 6 * 96 + y) * 576 + q % 6 * 96 + x) * 4..][..4];
                    if p[3] > 128 {
                        n += 1;
                        light += p[0] as u64;
                    }
                    rim += (p[3] > 0 && (x == 0 || y == 0 || x == 95 || y == 95)) as i32;
                }
            }
            assert!(n > 1800 && rim == 0, "{q}: {n} {rim}");
            assert_eq!(light / n > 128, q < 6, "{q}");
        }
    }
}
