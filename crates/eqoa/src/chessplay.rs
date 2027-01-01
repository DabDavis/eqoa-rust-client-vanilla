//! The chess tables in play (`chess.rs`): the window the server opens as the player
//! talks to a table, or as a game it waited for begins, its asks and its keys (mode
//! [`MODE`], the client's own). A child of `play`, for `Play`'s fields.

use super::Play;
use crate::chess::{ChessUp, ChessWnd, Told, ask_close, recv};

/// `VIWndGame`'s mode for the window: none of the game's (0-44), nor the client's
/// other windows'.
pub const MODE: i32 = 76;

const GOLD: [f32; 4] = [1.0, 0.84, 0.35, 1.0];

#[derive(Default)]
pub struct Chess {
    pub wnd: ChessWnd,
    /// the window to open once play has no other window up
    open: bool,
    /// the server sends how a table stands
    at: bool,
    keys: Vec<(i32, bool)>,
    /// a chat line to open, begun so
    chat: Option<String>,
    /// `Vui::time` as the HUD last drew
    now: i64,
    /// when the last table came: the HUD may not have drawn for long (Hide UI, a loading
    /// screen), and the clocks run from then
    came: Option<web_time::Instant>,
}

impl Play {
    /// The mode is the chess window's.
    pub fn chess_owns(&self) -> bool {
        self.mode == MODE
    }

    /// A key for the window, handled with the next HUD frame.
    pub fn chess_key(&mut self, key: i32, down: bool) {
        // a pad's R3 opens the chat line, as in play
        if key == crate::pointer::key::R3 && !self.chess.wnd.chatting() {
            if down {
                self.chess.chat = Some(String::new());
            }
            return;
        }
        self.chess.keys.push((key, down));
    }

    /// The chat line over the board has the keyboard.
    pub fn chess_typing(&self) -> bool {
        self.chess.wnd.chatting() || self.chess.chat.is_some()
    }

    /// The chat line opened over the board, begun with `text`, by what opens it in play.
    pub fn chess_chat(&mut self, text: &str) {
        self.chess.chat = Some(text.to_string());
    }

    /// A pointer at frame point `f` on the window: the keys to press.
    pub fn chess_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        self.chess.wnd.point(f)
    }

    /// 0x7EE5: how the table stands, or the leaderboard. With the window shut, a turn
    /// come and a game's end are said in the chat.
    pub(super) fn chess_data(&mut self, data: &[u8]) {
        let (t, open) = match recv(data) {
            Some(Told::Table(t, open)) => (t, open),
            Some(Told::Leaders(l)) => return self.chess.wnd.take_leaders(l),
            None => {
                eprintln!("play: a chess message of {} bytes not read", data.len());
                return;
            }
        };
        let c = &mut self.chess;
        let (turn, part) = (c.wnd.my_turn(), c.wnd.taking_part());
        let cue = c.wnd.take(*t, c.now);
        c.came = Some(web_time::Instant::now());
        c.at = true;
        c.open |= open;
        let mut line = None;
        // one about to open says it itself; under another window it can not yet
        if self.mode != MODE && !(c.open && self.mode == 0) {
            if !turn && c.wnd.my_turn() {
                line = Some(lang::text("Chess: it's your move.").into_owned());
            } else if part && !c.wnd.table.result.is_empty() {
                line = Some(format!("Chess: {}", c.wnd.table.result));
            }
        }
        if let Some(cue) = cue.filter(|_| self.mode == MODE || open || line.is_some()) {
            self.cues.push(crate::sound::Cue::Ui(cue));
        }
        if let Some(line) = line {
            self.add_chat(line, GOLD);
        }
    }

    /// The window's open, keys and drawing, and what it asks. Its close goes back to
    /// play; the server is told once the player has no part in what goes on there.
    pub(super) fn run_chess(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let c = &mut self.chess;
        c.now = vui.time;
        if let Some(at) = c.came.take() {
            c.wnd.came(vui.time - at.elapsed().as_millis() as i64);
        }
        if c.open && (self.mode == 0 || self.mode == MODE) {
            c.open = false;
            c.keys.clear();
            c.wnd.open(vui, r, self.mode == MODE);
            self.mode = MODE;
        }
        // an invitation's box comes up over play alone: a board with no game of the
        // player's makes way for it, one being played does not
        if self.mode == MODE && !c.wnd.taking_part() && !c.wnd.chatting() && !self.group.in_group && !self.group.invites.is_empty() {
            self.mode = 0;
        }
        if self.mode != MODE {
            c.keys.clear();
            c.chat = None;
            if c.at && !c.open && !c.wnd.taking_part() {
                c.at = false;
                self.session.send(&ask_close(&c.wnd.table.name));
            }
            return;
        }
        let (mut ups, mut cues) = (Vec::new(), Vec::new());
        if let Some(text) = c.chat.take() {
            c.wnd.begin_chat(&text, vui.time);
        }
        for (k, down) in std::mem::take(&mut c.keys) {
            if c.wnd.chatting() {
                ups.extend(c.wnd.chat_key(vui, r, k, down, &mut cues));
            } else if down {
                ups.extend(c.wnd.key(k, vui.time, &mut cues));
            }
            if ups.contains(&ChessUp::Close) {
                break;
            }
        }
        c.wnd.draw(vui, r, &mut cues);
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for u in ups {
            match (u.ask(), u) {
                (Some(ask), _) => self.session.send(&ask),
                (None, ChessUp::Chat(line)) => self.chat_line(&line),
                (None, _) => self.mode = 0,
            }
        }
    }
}
