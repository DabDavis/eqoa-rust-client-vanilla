//! Mail and the tell forms in play: the gram client (`VIClient+0x2EFD0`,
//! answering 0x0D41) and `VIWndGame`'s modes for its windows: 23 the
//! compose window (Mail > Compose), 24 the inbox (Mail > Inbox, with its
//! reader and the reader's reply), 28 the tell form and 29 the reply form;
//! plus the buddy list's own compose window, which its menu's Mail opens over
//! the list (mode 18); and the Board of Memories (`memoryboard`, the client's
//! own mode), whose list's Mail opens a compose window of its own over it in
//! the same way, and its form (`memoryform`, the same mode). The windows are
//! `gram`'s, `memoryboard`'s and `memoryform`'s; this ties them to the session.
//! A child of `play`, for `Play`'s fields.

use super::Play;
use crate::gram::{Compose, ComposeUp, Grams, Inbox, InboxUp, Tell, TellUp};
use crate::memoryboard::{self, Board, BoardUp, BoardWnd};
use crate::memoryform::{self, FormAsk, FormUp, FormWnd};

pub struct MailWindows {
    pub grams: Grams,
    tell: Tell,
    reply: Tell,
    compose: Compose,
    inbox: Inbox,
    /// `VIWndBuddy::m_compose`: a reply-style compose over the buddy list, and
    /// `VIWndWhoList::m_compose`'s, over the who list
    buddy: Compose,
    /// the mode opened, set up with the next HUD frame
    opening: Option<i32>,
    /// the buddy compose's To, set up with the next HUD frame
    buddy_open: Option<String>,
    /// the Board of Memories as the server sent it, its window (to open with
    /// the next HUD frame) and the letter over it (its row and who it was,
    /// set up with the next HUD frame)
    board: Board,
    board_wnd: BoardWnd,
    board_open: bool,
    friend: Compose,
    friend_open: Option<(i64, String)>,
    /// its form, instead of the list while it is visible (laid out with the
    /// next HUD frame)
    form: FormWnd,
    form_open: bool,
    keys: Vec<(i32, bool)>,
    /// `EQOA_MAIL_TEXT`: the playshot's fields, typed one a field as each
    /// editor opens: (field, character)
    script: (usize, usize, bool),
    /// what the server said of the box, for the HUD's icon (`mailicon`)
    pub status: crate::mailicon::Status,
}

impl Default for MailWindows {
    fn default() -> Self {
        MailWindows { grams: Grams::default(), tell: Tell::new(false), reply: Tell::new(true), compose: Compose::new(false), inbox: Inbox::default(), buddy: Compose::new(true), opening: None, buddy_open: None, board: Board::default(), board_wnd: BoardWnd::default(), board_open: false, friend: Compose::new(true), friend_open: None, form: FormWnd::default(), form_open: false, keys: Vec::new(), script: (0, 0, false), status: Default::default() }
    }
}

impl MailWindows {
    /// The lists' 295, opened from outside: their compose is not up.
    pub(super) fn close_buddy(&mut self) {
        self.buddy.visible = false;
        self.buddy_open = None;
    }
}

impl Play {
    /// A key for the mail and tell windows, handled with the next HUD frame.
    pub fn mail_key(&mut self, key: i32, down: bool) {
        self.mail.keys.push((key, down));
    }

    /// A pointer at frame point `f` on the mail and tell windows
    /// (`pointer`), to the window the keys go to: the compose window, the
    /// inbox (and its reader, its options, the reply), the tell and reply
    /// forms, the buddy list's compose. What is under it selected, and the
    /// keys to press.
    pub fn mail_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        let m = &mut self.mail;
        match self.mode {
            23 if m.compose.visible => m.compose.point(f),
            24 => m.inbox.point(f),
            28 => m.tell.point(f),
            29 => m.reply.point(f),
            18 | 35 if m.buddy.visible => m.buddy.point(f),
            memoryboard::MODE if m.form.visible => m.form.point(f),
            memoryboard::MODE if m.friend.visible => m.friend.point(f),
            memoryboard::MODE => m.board_wnd.point(f),
            _ => Vec::new(),
        }
    }

    /// The mode is one of these windows', or the buddy list's or the who
    /// list's compose is up.
    pub fn mail_owns(&self) -> bool {
        matches!(self.mode, 23 | 24 | 28 | 29 | memoryboard::MODE) || (matches!(self.mode, 18 | 35) && (self.mail.buddy.visible || self.mail.buddy_open.is_some()))
    }

    /// An editor in them is up (it takes the keyboard).
    pub fn mail_typing(&self) -> bool {
        let m = &self.mail;
        match self.mode {
            23 => m.compose.typing(),
            24 => m.inbox.typing(),
            28 => m.tell.typing(),
            29 => m.reply.typing(),
            18 | 35 => m.buddy.visible && m.buddy.typing(),
            memoryboard::MODE if m.form.visible => m.form.typing(),
            memoryboard::MODE if m.friend.visible => m.friend.typing(),
            memoryboard::MODE => m.board_wnd.typing(),
            _ => false,
        }
    }

    /// `OpenComposeGram` (23), `OpenGramInbox` (24), `OpenTell` (28),
    /// `OpenReply` (29): the mode; the window with the next HUD frame.
    pub(super) fn open_mail(&mut self, mode: i32) {
        self.mode = mode;
        self.mail.opening = Some(mode);
        self.mail.keys.clear();
        self.mail.script = (0, 0, false);
    }

    /// The buddy list's Mail: its compose, addressed to the buddy; the who
    /// list's (`VIWndWhoList::Mail`), to the row's player. The buddy list's has
    /// a reply's title (`Init(1)`), the who list's a new letter's (`Init(2)`).
    pub(super) fn buddy_mail(&mut self, name: String) {
        self.mail.buddy.reply = self.mode == 18;
        self.mail.buddy_open = Some(name);
        self.mail.keys.clear();
    }

    /// The Board of Memories' (`OP_MEMORY_BOARD_DATA`): a part of its list, kept;
    /// its form opened, or answered.
    pub(super) fn memory_data(&mut self, data: &[u8]) {
        let read = match data.first() {
            Some(&memoryform::OPEN) => FormAsk::read(data).map(|ask| {
                if self.memory_open() {
                    self.mail.form.start(ask);
                    self.mail.form_open = true;
                }
            }),
            Some(&memoryform::ANSWER) => memoryform::read_answer(data).map(|why| self.memory_answer(&why)),
            _ => self.mail.board.recv(data).map(|open| {
                if open && self.memory_open() {
                    self.mail.board_open = true;
                }
            }),
        };
        if read.is_none() {
            eprintln!("play: a message of the Board of Memories of {} bytes not read", data.len());
        }
    }

    /// The Board of Memories' mode with none of its windows up, for the one to
    /// open: over play or the board's box just answered, and nothing else.
    fn memory_open(&mut self) -> bool {
        let over = matches!(self.mode, 0 | 7 | 9 | memoryboard::MODE);
        if over {
            self.mode = memoryboard::MODE;
            let m = &mut self.mail;
            (m.board_open, m.form_open, m.form.visible) = (false, false, false);
            m.friend.visible = false;
            m.friend_open = None;
            m.keys.clear();
        }
        over
    }

    /// The form's answer: one taken closes it, back to play for the board's next
    /// box; one refused says why in it, or in the chat when it was closed.
    fn memory_answer(&mut self, why: &str) {
        let mine = self.mail.form.answered(why);
        if mine && !self.mail.form.visible && self.mode == memoryboard::MODE {
            self.mode = 0;
        }
        if !why.is_empty() && !(mine && self.mode == memoryboard::MODE) {
            self.add_chat(why.to_string(), [1.0, 0.25, 0.25, 1.0]);
        }
    }

    /// The Board of Memories' window is up, neither its letter nor its form.
    pub fn memory_list_up(&self) -> bool {
        self.mode == memoryboard::MODE && !self.mail.friend.visible && !self.mail.form.visible
    }

    /// `Recv0D41`.
    pub(super) fn mail_recv(&mut self, data: &[u8]) {
        self.mail.grams.recv(data);
    }

    /// go-eqoa-server's offer of the live client's mail forms
    /// (`gram::OP_LIVE_MAIL`, a u32): taken and answered 1, the forms the
    /// live ones from then on; 0 back to the disc's. One with
    /// `gram::MAIL_REALMS` is answered with it, and names keep their server's
    /// mark. One cut short is not taken.
    pub(super) fn mail_offer(&mut self, data: &[u8]) {
        let mut r = net::stream::Reader::new(data);
        let v = r.u32();
        if r.error {
            return;
        }
        let realms = v & crate::gram::MAIL_REALMS;
        self.mail.grams.live = v != 0;
        self.mail.grams.realms = realms != 0;
        if v != 0 {
            self.session.send_op_int(crate::gram::OP_LIVE_MAIL, 1 | realms);
        }
        eprintln!("mail: the live client's forms {} (0x7E0A {v})", if v != 0 { "on" } else { "off" });
    }

    /// go-eqoa-server's mail attachments (`mailattach::OP_MAIL_ATTACH`): its
    /// offer taken and answered, the rest kept for the windows.
    pub(super) fn mail_attach(&mut self, data: &[u8]) {
        if self.mail.grams.attach.recv(data) {
            self.session.send(&crate::mailattach::answer());
            eprintln!("mail: the server's mail carries items and tunar ({:?})", self.mail.grams.attach.offer);
        }
    }

    /// go-eqoa-server's mail status (`mailicon::OP_MAIL_STATUS`): whether
    /// the HUD shows its icon. Kept over a world change, which is told
    /// nothing again.
    pub(super) fn mail_status(&mut self, data: &[u8]) {
        self.mail.status.recv(data);
    }

    /// The pump's 0xFF: a new connection (`OnConnect`).
    pub(super) fn mail_connect(&mut self) {
        self.mail.grams.on_connect();
    }

    /// `GetTargetPlayerName`: the target's name when it is a player.
    fn target_player_name(&self) -> String {
        self.entities.slots.iter().flatten().find(|e| e.id == self.target).and_then(|e| e.creature.as_ref()).filter(|c| c.p256 == 2).map(|c| c.name.clone()).unwrap_or_default()
    }

    /// `EQOA_MAIL_TEXT=a|b|c`: each field typed into the next editor that
    /// opens, a character a frame, then done (143).
    pub fn mail_script_step(&mut self) {
        let Ok(spec) = std::env::var("EQOA_MAIL_TEXT") else { return };
        let fields: Vec<&str> = spec.split('|').collect();
        let typing = self.mail_typing();
        let (f, c, was) = self.mail.script;
        if !typing {
            if was {
                self.mail.script = (f + 1, 0, false);
            }
            return;
        }
        let Some(text) = fields.get(f) else { return };
        match text.chars().nth(c) {
            Some(ch) => self.mail_key(ch as i32, true),
            None if c == text.chars().count() => self.mail_key(143, true),
            None => {}
        }
        self.mail.script = (f, c + 1, true);
    }

    /// The windows' opening, keys, drawing and what they ask.
    pub(super) fn run_mail(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let now = vui.time;
        // the pack's records a gram may carry, for a compose's Attach (`mailattach`)
        if self.mail.grams.attach.offer.is_some() && self.mail_owns() {
            self.mail.grams.attach.pack = self.dump.inventory.items.iter().filter(|it| crate::mailattach::mailable(it)).map(|it| crate::mailattach::PackItem { key: it.inv_index, name: it.item.name.clone(), quantity: it.quantity }).collect();
        }
        if let Some(mode) = self.mail.opening.take() {
            match mode {
                23 => {
                    // UpdateMode: Refresh, then the focus
                    self.mail.compose.refresh();
                    self.mail.compose.visible = true;
                    self.mail.compose.focus(vui, r);
                }
                24 => {
                    // Reply All's own name (`GetPlayer()+4`)
                    self.mail.inbox.read.me = self.dump.player.name.as_bytes().to_vec();
                    let m = &mut self.mail;
                    m.inbox.open(vui, r, &mut m.grams);
                }
                28 => {
                    let name = crate::ui::wide(&self.target_player_name());
                    self.mail.tell.open(vui, r, &name);
                }
                29 => {
                    let name = crate::ui::wide(&self.reply_name);
                    self.mail.reply.open(vui, r, &name);
                }
                _ => {}
            }
        }
        if let Some(name) = self.mail.buddy_open.take() {
            // VIWndBuddy 261, Mail: shown, the focus (295 empties it), Refresh,
            // then To
            let b = &mut self.mail.buddy;
            b.visible = true;
            b.focus(vui, r);
            b.refresh();
            b.set_to(&crate::ui::wide(&name));
        }
        if std::mem::take(&mut self.mail.board_open) {
            self.mail.board_wnd.open(vui, r);
        }
        if std::mem::take(&mut self.mail.form_open) {
            self.mail.form.open(vui, r);
        }
        if let Some((id, name)) = self.mail.friend_open.take() {
            // as the buddy list's Mail, its To the old name
            let f = &mut self.mail.friend;
            f.visible = true;
            f.friend = Some(id);
            f.focus(vui, r);
            f.set_to(&crate::ui::wide(&name));
            f.set_subject(&crate::ui::wide(memoryboard::SUBJECT));
        }
        let mut cues = Vec::new();
        let mut board_ups = Vec::new();
        let mut friend_ups = Vec::new();
        let mut form_ups = Vec::new();
        let mut tell_ups = Vec::new();
        let mut compose_ups = Vec::new();
        let mut buddy_ups = Vec::new();
        let mut inbox_ups = Vec::new();
        for (k, down) in std::mem::take(&mut self.mail.keys) {
            let m = &mut self.mail;
            match self.mode {
                23 => compose_ups.extend(m.compose.key(vui, r, &mut m.grams, k, down, now, &mut cues)),
                24 => inbox_ups.extend(m.inbox.key(vui, r, &mut m.grams, k, down, now, &mut cues)),
                28 => tell_ups.extend(m.tell.key(vui, r, k, down, now, &mut cues)),
                29 => tell_ups.extend(m.reply.key(vui, r, k, down, now, &mut cues)),
                18 | 35 if m.buddy.visible => buddy_ups.extend(m.buddy.key(vui, r, &mut m.grams, k, down, now, &mut cues)),
                memoryboard::MODE if m.form.visible => form_ups.extend(m.form.key(vui, r, k, down, now, &mut cues)),
                memoryboard::MODE if m.friend.visible => friend_ups.extend(m.friend.key(vui, r, &mut m.grams, k, down, now, &mut cues)),
                memoryboard::MODE => board_ups.extend(m.board_wnd.key(vui, r, &m.board, k, down, now, &mut cues)),
                _ => {}
            }
        }
        {
            let m = &mut self.mail;
            match self.mode {
                23 if m.compose.visible => compose_ups.extend(m.compose.draw(vui, r, &m.grams, now, &mut cues)),
                24 => m.inbox.draw(vui, r, &m.grams, true, now, &mut cues),
                28 => m.tell.draw(vui, r, now, &mut cues),
                29 => m.reply.draw(vui, r, now, &mut cues),
                18 | 35 if m.buddy.visible => buddy_ups.extend(m.buddy.draw(vui, r, &m.grams, now, &mut cues)),
                memoryboard::MODE if m.form.visible => m.form.draw(vui, r, now, &mut cues),
                memoryboard::MODE if m.friend.visible => friend_ups.extend(m.friend.draw(vui, r, &m.grams, now, &mut cues)),
                memoryboard::MODE => m.board_wnd.draw(vui, r, &m.board, now, &mut cues),
                _ => {}
            }
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for up in tell_ups {
            match up {
                // CloseTell / CloseReply: back to play
                TellUp::Close => self.mode = 0,
                TellUp::Send(line) => {
                    self.chat_line(&line);
                    self.mode = 0;
                }
            }
        }
        for up in compose_ups {
            match up {
                // ClosePanel6E0: CloseComposeGram, back to the start menu
                ComposeUp::Close | ComposeUp::Sent => {
                    self.mail.compose.visible = false;
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                ComposeUp::Warn(id) => self.warn(id),
            }
        }
        for up in buddy_ups {
            match up {
                // VIWndBuddy's and VIWndWhoList's 260 / 309: the compose put
                // away, the list again
                ComposeUp::Close | ComposeUp::Sent => self.mail.buddy.visible = false,
                ComposeUp::Warn(id) => self.warn(id),
            }
        }
        for up in friend_ups {
            match up {
                // as the buddy list's: the letter put away, the board's list again
                ComposeUp::Close | ComposeUp::Sent => self.mail.friend.visible = false,
                ComposeUp::Warn(id) => self.warn(id),
            }
        }
        for up in form_ups {
            match up {
                FormUp::Close => {
                    self.mail.form.visible = false;
                    self.mode = 0;
                }
                FormUp::Send(msg) => self.session.send(&msg),
            }
        }
        for up in board_ups {
            match up {
                BoardUp::Close => self.mode = 0,
                BoardUp::Refresh => self.session.send(&memoryboard::ask()),
                BoardUp::Mail(id, name) => self.mail.friend_open = Some((id, name)),
            }
        }
        for up in inbox_ups {
            match up {
                // ClosePanel6E4: CloseGramInbox, back to the start menu
                InboxUp::Close => {
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                InboxUp::Warn(id) => self.warn(id),
            }
        }
        for msg in std::mem::take(&mut self.mail.grams.out) {
            self.session.send(&msg);
        }
        for id in std::mem::take(&mut self.mail.grams.shown) {
            self.show_word(id);
        }
        // what the compose windows said (the live answers' lines)
        let m = &mut self.mail;
        let said: Vec<(String, [f32; 4])> = [&mut m.compose, &mut m.buddy, &mut m.friend, &mut m.inbox.read.compose].into_iter().flat_map(|c| std::mem::take(&mut c.said)).collect();
        for (line, color) in said {
            self.add_chat(line, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::play::Play;
    use net::session::{Player, Session};

    fn play() -> Play {
        struct Nowhere;
        impl net::session::Datagrams for Nowhere {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let mut s = Session::connect_with(Box::new(Nowhere), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        s.record = Some(Vec::new());
        Play::new(s, Player::default(), Default::default())
    }

    /// What the session sent since the last look.
    fn sent(p: &mut Play) -> Vec<Vec<u8>> {
        p.session.record.replace(Vec::new()).unwrap_or_default().into_iter().map(|(_, m)| m).collect()
    }

    /// go-eqoa-server's offer of the live mail forms (0x7E0A): one cut
    /// short is not taken; 1 is taken and answered 1, and the gram client
    /// speaks the live forms; 0 goes back to the disc's, unanswered. The
    /// control: before any offer the forms are the disc's.
    #[test]
    fn the_live_mail_offer() {
        let mut p = play();
        p.mail.grams.request_message(5);
        assert_eq!(p.mail.grams.out.pop().unwrap()[3..6], [0x06, 0x41, 0x0D], "no offer: the disc's envelope");
        p.mail_offer(&[1, 0, 0]);
        assert!(!p.mail.grams.live && sent(&mut p).is_empty(), "cut short");
        p.mail_offer(&[1, 0, 0, 0]);
        assert!(p.mail.grams.live);
        assert_eq!(sent(&mut p), [vec![0x0A, 0x7E, 1, 0, 0, 0]]);
        p.mail.grams.request_message(5);
        assert_eq!(p.mail.grams.out.pop().unwrap(), [0x01, 0x0D, 3, 10], "the live open");
        assert!(!p.mail.grams.realms, "1: no server's mark is kept");
        p.mail_offer(&[3, 0, 0, 0]);
        assert!(p.mail.grams.live && p.mail.grams.realms);
        assert_eq!(sent(&mut p), [vec![0x0A, 0x7E, 3, 0, 0, 0]], "3: the marks too");
        p.mail_offer(&[1, 0, 0, 0]);
        assert!(p.mail.grams.live && !p.mail.grams.realms && sent(&mut p).len() == 1, "another server's 1");
        p.mail_offer(&[0, 0, 0, 0]);
        assert!(!p.mail.grams.live && !p.mail.grams.realms && sent(&mut p).is_empty(), "0: the disc's, unanswered");
    }

    /// The Board of Memories' form: opened over play or the box just answered, in
    /// place of the list, not over another window (the control), it has the keys
    /// and the typing; filled in, it is sent. Refused, it stays with why and the
    /// chat says nothing; taken, play is back for the board's box. One refused
    /// after it was closed is said in the chat, and the next opens empty. The list
    /// opens in its place.
    #[test]
    fn the_memory_boards_form() {
        use crate::memoryboard::{self, tests::{part, rows}};
        use crate::memoryform::tests::{answer, ask, opening, sent as form};
        use crate::pointer::key;
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut p = play();
        sent(&mut p);
        let press = |p: &mut Play, r: &mut crate::pointer::testing::NullRaster, keys: &[i32]| {
            for &k in keys {
                p.mail_key(k, true);
                p.mail_key(k, false);
                p.run_mail(&vui, r);
            }
        };
        let x = key::CROSS;
        let fill = [x, x, x, 'A' as i32, 'n' as i32, 'n' as i32, 13, key::DOWN, x];
        let filled = form(0, "Ann", "Castle Lightwolf", "");
        p.mode = 13;
        p.memory_data(&opening(&ask()));
        assert!(p.mode == 13 && !p.mail_owns(), "over the start menu: not opened");
        for mode in [0, 7, 9, memoryboard::MODE] {
            p.mode = mode;
            p.memory_data(&opening(&ask())[..9]);
            assert_eq!(p.mode, mode, "cut short");
            p.memory_data(&opening(&ask()));
            assert!(p.mode == memoryboard::MODE && p.mail_owns() && !p.memory_list_up() && !p.mail_typing(), "from {mode}");
        }
        p.run_mail(&vui, &mut r);
        press(&mut p, &mut r, &fill[..3]);
        assert!(p.mail_typing());
        press(&mut p, &mut r, &fill[3..]);
        assert_eq!(sent(&mut p), [filled.clone()]);
        let lines = p.chat.len();
        p.memory_data(&answer("No."));
        assert!(p.mode == memoryboard::MODE && p.mail.form.visible && p.chat.len() == lines);
        press(&mut p, &mut r, &[x]);
        assert_eq!(sent(&mut p), [filled.clone()], "sent again");
        p.memory_data(&answer(""));
        assert!(p.mode == 0 && !p.mail_owns() && p.chat.len() == lines, "taken");

        p.memory_data(&opening(&ask()));
        p.run_mail(&vui, &mut r);
        press(&mut p, &mut r, &fill);
        assert_eq!(sent(&mut p), [filled], "from nothing again");
        press(&mut p, &mut r, &[key::TRIANGLE]);
        assert_eq!(p.mode, 0);
        p.memory_data(&answer("No."));
        assert!(p.mode == 0 && p.chat.len() == lines + 1, "closed: said in the chat");

        p.memory_data(&opening(&ask()));
        p.memory_data(&part(7, &rows()));
        p.run_mail(&vui, &mut r);
        assert!(p.memory_list_up(), "the list in its place");
    }

    /// The Board of Memories: its list opens its window over play or the box
    /// just answered, not over another window (the control); a row's Mail opens
    /// a letter to who it was, its To not typed in and nothing attached; it goes
    /// by the row's id with no name in it (0x7ED9, not the mail's 0x0D01). One
    /// refused stays with what was written; one sent closes, back to the list,
    /// with the server's line alone. The buddy list's letters go as they did.
    #[test]
    fn a_letter_by_the_memory_board() {
        use crate::memoryboard::{self, tests::{part, rows}};
        use crate::pointer::key;
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut p = play();
        p.mail_offer(&[1, 0, 0, 0]);
        sent(&mut p);
        p.mode = 13;
        p.memory_data(&part(7, &rows()));
        assert!(p.mode == 13 && !p.mail_owns(), "over the start menu: kept, not opened");
        p.mode = 7;
        p.memory_data(&part(3, &rows()));
        assert_eq!(p.mode, 7, "no open flag");
        p.memory_data(&part(7, &rows()));
        assert!(p.mode == memoryboard::MODE && p.mail_owns() && p.memory_list_up());
        let press = |p: &mut Play, r: &mut crate::pointer::testing::NullRaster, k: i32| {
            p.mail_key(k, true);
            p.mail_key(k, false);
            p.run_mail(&vui, r);
            p.run_mail(&vui, r);
        };
        p.run_mail(&vui, &mut r);
        press(&mut p, &mut r, key::CROSS);
        press(&mut p, &mut r, key::CROSS);
        let wide = crate::ui::wide;
        assert!(!p.memory_list_up() && p.mail.friend.visible);
        assert!(p.mail.friend.to == wide("abel") && p.mail.friend.subject == wide(memoryboard::SUBJECT));
        p.mail.friend.sel = 0;
        press(&mut p, &mut r, key::CROSS);
        assert!(!p.mail_typing(), "To is not typed in");
        p.mail.friend.set_body(&wide("Is it you?"));
        p.mail.friend.sel = 3;
        press(&mut p, &mut r, key::CROSS);
        let mut want = net::stream::Writer::op(0x7ED9);
        want.u8(2).signed(4).wide("Old friends").wide("Is it you?");
        assert_eq!(sent(&mut p), [want.data.clone()]);

        p.mail_recv(&[1, 12]);
        p.run_mail(&vui, &mut r);
        assert!(p.mail.friend.visible && p.mail.friend.body == wide("Is it you?"), "refused: kept");
        press(&mut p, &mut r, key::CROSS);
        press(&mut p, &mut r, key::CROSS);
        assert_eq!(sent(&mut p), [want.data], "the message closed, sent again");
        p.mail_recv(&[1, 1]);
        p.run_mail(&vui, &mut r);
        p.run_mail(&vui, &mut r);
        assert!(p.memory_list_up() && p.mail.friend.said.is_empty(), "sent: the list again");
        press(&mut p, &mut r, key::SQUARE);
        for _ in 0..4 {
            press(&mut p, &mut r, key::DOWN);
        }
        press(&mut p, &mut r, key::CROSS);
        assert_eq!(sent(&mut p), [memoryboard::ask()], "read again");
        press(&mut p, &mut r, key::TRIANGLE);
        assert_eq!(p.mode, 0);

        // the control: the buddy list's goes to its name, by the mail
        p.mode = 18;
        p.buddy_mail("Ann".into());
        p.run_mail(&vui, &mut r);
        p.mail.buddy.set_subject(&wide("s"));
        p.mail.buddy.set_body(&wide("t"));
        p.mail.buddy.sel = 3;
        press(&mut p, &mut r, key::CROSS);
        let out = sent(&mut p);
        assert!(out.len() == 1 && out[0][..2] == [0x01, 0x0D] && out[0].windows(3).any(|w| w == b"Ann"), "{out:?}");
    }

    /// `VIWndWhoList::Mail` (a player's ticket 7636: "Clicking that does
    /// nothing"): the popup's third choice opens a letter over the list,
    /// addressed to the row's player, its subject and body empty; the keys
    /// and the pointer are the letter's until it is put away, then the list's
    /// again; sent, it goes to that name by the mail. The controls: Tell opens
    /// the chat line and no letter, and a list opened again has none over it.
    #[test]
    fn the_who_lists_mail_writes_to_its_player() {
        use crate::pointer::key;
        let vui = crate::pointer::testing::vui();
        let mut r = crate::pointer::testing::NullRaster;
        let mut p = play();
        let press = |p: &mut Play, r: &mut crate::pointer::testing::NullRaster, keys: &[i32]| {
            for &k in keys {
                for down in [true, false] {
                    if p.mail_owns() { p.mail_key(k, down) } else { p.who_key(k, down) }
                }
                p.run_who(&vui, r);
                p.run_mail(&vui, r);
            }
        };
        let list = |p: &mut Play, r: &mut crate::pointer::testing::NullRaster| {
            p.who.list = ["Ann", "Bob"].map(|n| crate::wholist::WhoRow { name: n.into(), ..Default::default() }).to_vec();
            p.mode = 35;
            p.who_open = true;
            p.run_who(&vui, r);
            p.run_mail(&vui, r);
        };
        list(&mut p, &mut r);
        assert!(!p.mail_owns());
        // Bob's row, its popup, down to Mail
        press(&mut p, &mut r, &[key::DOWN, key::CROSS, key::DOWN, key::DOWN, key::CROSS]);
        let wide = crate::ui::wide;
        assert!(p.mode == 35 && p.mail_owns() && p.mail.buddy.visible);
        assert!(p.mail.buddy.to == wide("Bob") && p.mail.buddy.subject.is_empty() && p.mail.buddy.body.is_empty());
        assert!(p.mail.buddy.sel == 0 && !p.mail.buddy.reply, "a new letter's title, the cursor on the To");
        assert!(!p.mail_point([320.0, 180.0]).contains(&key::TRIANGLE));
        p.mail.buddy.set_subject(&wide("s"));
        p.mail.buddy.set_body(&wide("t"));
        p.mail.buddy.sel = 3;
        sent(&mut p);
        press(&mut p, &mut r, &[key::CROSS]);
        let out = sent(&mut p);
        assert!(out.len() == 1 && out[0][..2] == [0x01, 0x0D] && out[0].windows(3).any(|w| w == b"Bob"), "{out:?}");
        p.mail.buddy.visible = false;

        // put away: the list again, its keys its own
        press(&mut p, &mut r, &[key::CROSS, key::DOWN, key::DOWN, key::CROSS]);
        assert!(p.mail_owns());
        press(&mut p, &mut r, &[key::TRIANGLE]);
        assert!(p.mode == 35 && !p.mail_owns());

        // a letter left up as the mode went elsewhere: not over a list opened again
        press(&mut p, &mut r, &[key::CROSS, key::DOWN, key::DOWN, key::CROSS]);
        p.mode = 0;
        list(&mut p, &mut r);
        assert!(!p.mail_owns() && !p.mail.buddy.visible);

        // the buddy list's has a reply's title still
        p.mode = 18;
        p.buddy_mail("Ann".into());
        p.run_mail(&vui, &mut r);
        assert!(p.mail_owns() && p.mail.buddy.sel == 0 && p.mail.buddy.reply && p.mail.buddy.to == wide("Ann"));
        list(&mut p, &mut r);
        assert!(!p.mail_owns());

        // the control: Tell is the chat line's
        press(&mut p, &mut r, &[key::CROSS, key::CROSS]);
        assert!(p.mode == 2 && p.who_tell.as_deref() == Some("Ann") && !p.mail.buddy.visible);
    }
}
