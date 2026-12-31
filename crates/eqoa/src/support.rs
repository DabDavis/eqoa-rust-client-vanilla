//! The blacksmith and the customer-service windows in play: `VIClient`'s
//! halves of them (0x0061 / 0x0063 and the repair 0x0062; the CS client on
//! 0x0AA1 / 0x07B0) and `VIWndGame`'s modes: 19 the blacksmith, 31 the CS
//! request form (Support's first entry), 32 the CS inbox (its second, with the
//! reader and the reader's reply form). The windows are `blacksmith` and
//! `cs`; this ties them to the session. A child of `play`, for `Play`'s
//! fields.

use super::Play;
use crate::blacksmith::{Blacksmith, RepairQuote, SmithOut};
use crate::cs::{CsClient, Inbox, InboxUp, Request, RequestUp};

const OP_REPAIR_ALL: u16 = 0x7ED3;

pub struct SupportWindows {
    /// `VIClient::m_p33950`
    pub cs: CsClient,
    request: Request,
    inbox: Inbox,
    /// `EQOA_CS_TEXT`: the playshot's text, typed into the next editor that
    /// opens: (character, typing seen)
    script: (usize, bool),
    smith: Blacksmith,
    /// `m_p22B78`: the smith's id from 0x0061; -1 after 0x0063 out
    smith_id: u32,
    /// the mode opened, set up with the next HUD frame
    opening: Option<i32>,
    /// F3's opening (`open_bug_report`): the request form set on Bug Report
    bug_preset: bool,
    /// with it, the subcategory picked (`/feature`'s Feature Request,
    /// `open_feature_request_typed`); none, the topics' picker open
    bug_sub: Option<i32>,
    /// `/bug`'s words (`open_bug_report_typed`), put in the form's text as it opens
    bug_text: Option<Vec<u16>>,
    keys: Vec<(i32, bool)>,
}

impl Default for SupportWindows {
    fn default() -> Self {
        SupportWindows { cs: CsClient::default(), request: Request::new(false), inbox: Inbox::default(), script: (0, false), smith: Blacksmith::default(), smith_id: 0, opening: None, bug_preset: false, bug_sub: None, bug_text: None, keys: Vec::new() }
    }
}

/// The modes these windows own.
pub fn owns(mode: i32) -> bool {
    matches!(mode, 19 | 31 | 32)
}

impl Play {
    /// A key for the blacksmith or the CS windows, handled with the next HUD
    /// frame.
    pub fn support_key(&mut self, key: i32, down: bool) {
        self.support.keys.push((key, down));
    }

    /// A pointer at frame point `f` on the blacksmith or the CS windows
    /// (`pointer`), to the window the keys go to: the smith's list, the
    /// request form, the inbox (and its reader, its options, the reply).
    /// What is under it selected, and the keys to press.
    pub fn support_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        let s = &mut self.support;
        match self.mode {
            19 => s.smith.point(f),
            31 if s.request.visible => s.request.point(f),
            32 => s.inbox.point(f),
            _ => Vec::new(),
        }
    }

    /// The mode is one of these windows'.
    pub fn support_owns(&self) -> bool {
        owns(self.mode)
    }

    /// An editor in the CS windows is up (it takes the keyboard).
    pub fn support_typing(&self) -> bool {
        match self.mode {
            31 => self.support.request.typing(),
            32 => self.support.inbox.typing(),
            _ => false,
        }
    }

    /// Support's entries: `OpenCSRequest` (31) and `OpenCSInbox` (32), the
    /// window with the next HUD frame.
    pub(super) fn open_support(&mut self, mode: i32) {
        self.mode = mode;
        self.support.opening = Some(mode);
        self.support.keys.clear();
        self.support.script = (0, false);
    }

    /// F3, on a server that offered bug reports (`Session::bug_reports`):
    /// Support's request form, from the world with no window up, set on the
    /// server's Bug Report (`cs::BUG_REPORT`) with its topics open. False
    /// (nothing done) elsewhere.
    pub fn open_bug_report(&mut self) -> bool {
        if !self.session.bug_reports || self.mode != 0 || self.typing.is_some() {
            return false;
        }
        self.open_support(31);
        self.support.bug_preset = true;
        self.support.bug_sub = None;
        self.support.bug_text = None;
        true
    }

    /// `/bug` typed (the user, 2026-11-08: "lets make /bug pop up the f3 bug
    /// report menu"): F3's form, from the chat line (mode 2) as from the world,
    /// with the words typed after it already in its text. False (nothing done)
    /// on a server that did not offer bug reports, or with another window up:
    /// the line then goes as typed, to a server's own /bug.
    pub fn open_bug_report_typed(&mut self, words: &str) -> bool {
        self.open_report_typed(words, None)
    }

    /// `/feature` typed (petition 1841, the owner's "add feature req"): as
    /// `/bug`, the form on Bug Report with its Feature Request topic
    /// (`cs::FEATURE_REQUEST`) already picked, the words in its text, so a
    /// request for something new goes apart from the bugs. A server whose
    /// lists lack the topic leaves the form on Bug Report's picker; one that
    /// made no offer (false here) is sent the line as typed, its own /feature.
    pub fn open_feature_request_typed(&mut self, words: &str) -> bool {
        self.open_report_typed(words, Some(crate::cs::FEATURE_REQUEST))
    }

    /// `/bug`'s or `/feature`'s form, `sub` the topic picked.
    fn open_report_typed(&mut self, words: &str, sub: Option<i32>) -> bool {
        if !self.session.bug_reports || !matches!(self.mode, 0 | 2) {
            return false;
        }
        self.open_support(31);
        self.support.bug_preset = true;
        self.support.bug_sub = sub;
        let w: Vec<u16> = words.trim().encode_utf16().take(self.session.petition_text).collect();
        self.support.bug_text = (!w.is_empty()).then_some(w);
        true
    }

    /// The pump's 0xFF: a new connection (`VICSClient::OnConnect`).
    pub(super) fn support_connect(&mut self) {
        self.support.cs.on_connect();
    }

    /// `EQOA_CS_TEXT=...`: typed into the next editor that opens, a
    /// character a frame, then done (Tab, 143).
    pub fn support_script_step(&mut self) {
        let Ok(text) = std::env::var("EQOA_CS_TEXT") else { return };
        let (c, was) = self.support.script;
        if !self.support_typing() {
            if was {
                self.support.script = (usize::MAX, false);
            }
            return;
        }
        if c == usize::MAX {
            return;
        }
        match text.chars().nth(c) {
            Some(ch) => self.support_key(ch as i32, true),
            None => self.support_key(143, true),
        }
        self.support.script = (c + 1, true);
    }

    /// The opcodes these windows read; true when handled.
    pub(super) fn support_opcode(&mut self, op: u16, data: &[u8]) -> bool {
        let mut r = net::stream::Reader::new(data);
        match op {
            0x0061 => {
                // Msg0061: only from play (IsLootable); the smith kept, sound
                // 15, mode 19
                let id = r.u32();
                if self.mode == 0 {
                    self.support.smith_id = id;
                    self.support.smith.repair_quote = None;
                    self.cues.push(crate::sound::Cue::Ui(15));
                    self.mode = 19;
                    self.support.opening = Some(19);
                    if self.support.smith.repair_all {
                        self.send_repair_all(None);
                    }
                }
            }
            OP_REPAIR_ALL if data.is_empty() => {
                self.support.smith.repair_all = true;
                // Accept quiet item HP updates before the first visit to a smith.
                // Older servers ignore this one-byte reply.
                let mut ack = net::stream::Writer::op(OP_REPAIR_ALL);
                ack.u8(1);
                self.session.send(&ack.data);
                if self.mode == 19 {
                    self.send_repair_all(None);
                }
            }
            OP_REPAIR_ALL => {
                if data.len() == 16 && self.mode == 19 && r.u32() == self.support.smith_id {
                    self.support.smith.repair_quote = Some(RepairQuote { count: r.u32(), total: r.u64() });
                }
            }
            // Msg0063: the window put away, the chat box live again
            0x0063 => self.smith_closed(),
            // VICSClient::Recv07B0
            0x07B0 => self.support.cs.recv(data),
            _ => return false,
        }
        true
    }

    fn send_repair_all(&mut self, quote: Option<u64>) {
        let mut w = net::stream::Writer::op(OP_REPAIR_ALL);
        w.u32(self.support.smith_id);
        if let Some(total) = quote {
            w.u64(total);
        }
        self.session.send(&w.data);
    }

    /// `CloseCSRequest` / `CloseCSInbox`: hidden, back to the start menu.
    fn close_cs(&mut self) {
        self.support.request.visible = false;
        self.mode = 0;
        if let Some(c) = self.wnd_chat.as_mut() {
            c.mode = 0;
        }
        self.open_start_menu(false);
    }

    /// `VIWndGame::Msg0063`.
    fn smith_closed(&mut self) {
        self.mode = 0;
        if let Some(c) = self.wnd_chat.as_mut() {
            c.mode = 0;
        }
        self.support.smith.visible = false;
        self.support.smith.repair_quote = None;
    }

    /// The windows' opening, keys, drawing and what they ask.
    pub(super) fn run_support(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let now = vui.time;
        // the request's and the reply's text as long as the server takes
        // (its bug report offer), else the disc's
        let most = self.session.petition_text + 1;
        self.support.request.most = most;
        self.support.inbox.read.request.most = most;
        // and that an AI reads tickets first, where the server takes reports
        self.support.request.ai_note = self.session.bug_reports;
        self.support.inbox.read.request.ai_note = self.session.bug_reports;
        if let Some(mode) = self.support.opening.take() {
            // UpdateMode 19, 31, 32: the chat box fixed, the window shown
            // (Open / Refresh), the focus (295)
            if let Some(c) = self.wnd_chat.as_mut() {
                c.mode = 1;
            }
            let s = &mut self.support;
            match mode {
                19 => s.smith.open(vui, r),
                31 => {
                    s.request.refresh(&mut s.cs);
                    s.request.visible = true;
                    s.request.focus(vui, r);
                    if std::mem::take(&mut s.bug_preset) {
                        match s.bug_sub.take() {
                            Some(sub) => s.request.preset_sub(crate::cs::BUG_REPORT, sub),
                            None => s.request.preset(crate::cs::BUG_REPORT),
                        }
                        s.request.text = s.bug_text.take().unwrap_or_default();
                    }
                }
                32 => s.inbox.open(vui, r, &mut s.cs, now),
                _ => {}
            }
        }
        let mut req_ups = Vec::new();
        let mut inbox_ups = Vec::new();
        let flags = net::session::EXPANSION_FLAGS;
        let attack_words = self.start.as_ref().map(|s| s.attack_words.clone()).unwrap_or_default();
        let pl = &self.dump.player;
        let (class, level) = (pl.class, pl.level);
        let mut cues = Vec::new();
        let mut smith_out = Vec::new();
        {
            let info = crate::infotext::Info {
                words: &vui.words,
                inv: &self.dump.inventory,
                hp: [self.stats.stat[7], self.stats.stat[8], self.stats.stat[9], self.stats.stat[10]],
                base: &self.stats.base,
                cur: Some(&self.stats.stat),
                class,
                level,
                attack_words: &attack_words,
            };
            let icon = |it: &net::dump::NetItem| crate::inventory::item_icon(it, flags) as i32;
            let view = crate::blacksmith::View { info: &info, coin: self.dump.player.p34 as i32, inv_icon: &icon };
            let s = &mut self.support;
            for (k, down) in std::mem::take(&mut s.keys) {
                match self.mode {
                    19 => s.smith.key(&view, k, down, &mut cues, &mut smith_out),
                    31 => req_ups.extend(s.request.key(vui, r, &mut s.cs, k, down, now, &mut cues)),
                    32 => inbox_ups.extend(s.inbox.key(vui, r, &mut s.cs, k, down, now, &mut cues)),
                    _ => {}
                }
            }
            match self.mode {
                19 => s.smith.draw(vui, r, &view, now, &mut cues),
                31 if s.request.visible => req_ups.extend(s.request.draw(vui, r, &mut s.cs, now, &mut cues)),
                32 => inbox_ups.extend(s.inbox.draw(vui, r, &mut s.cs, now, &mut cues)),
                _ => {}
            }
        }
        for msg in std::mem::take(&mut self.support.cs.out) {
            // a new request (0x0AA1, sub-op 0): the bug report's note first
            if msg.len() > 2 && msg[..3] == [0xA1, 0x0A, 0] {
                self.send_bug_note();
            }
            self.session.send(&msg);
        }
        for up in req_ups {
            match up {
                RequestUp::Close => self.close_cs(),
                RequestUp::Sent => {
                    self.show_word(864);
                    self.close_cs();
                }
                RequestUp::Full => {
                    self.warn(874);
                    self.close_cs();
                }
            }
        }
        for up in inbox_ups {
            match up {
                InboxUp::Close => self.close_cs(),
                InboxUp::Show(id) => self.show_word(id),
            }
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for o in smith_out {
            match o {
                SmithOut::Close => {
                    // Send0063, then Msg0063
                    self.support.smith_id = u32::MAX;
                    self.session.send_opcode(0x0063);
                    self.smith_closed();
                }
                SmithOut::Repair(i) => {
                    // Send0062: SendOpIntInt(98, the item's slot id, the smith)
                    if let Some(it) = self.dump.inventory.items.get(i.max(0) as usize) {
                        let mut w = net::stream::Writer::op(0x0062);
                        w.u32(it.inv_index).u32(self.support.smith_id);
                        self.session.send(&w.data);
                        if self.support.smith.repair_all {
                            self.send_repair_all(None);
                        }
                    }
                }
                SmithOut::RepairAll(total) if self.mode == 19 => self.send_repair_all(Some(total)),
                SmithOut::RepairAll(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::liveplay::tests::play;

    fn sent(p: &mut super::Play) -> Vec<Vec<u8>> {
        p.session.record.as_mut().map(std::mem::take).unwrap_or_default().into_iter().map(|(_, d)| d).collect()
    }

    #[test]
    fn blacksmith_accepts_quiet_wear_at_world_entry() {
        let mut p = play();
        assert!(sent(&mut p).is_empty());
        p.support_opcode(super::OP_REPAIR_ALL, &[]);
        assert_eq!(sent(&mut p), [vec![0xd3, 0x7e, 1]]);
        assert!(p.support.smith.repair_quote.is_none());
        assert_eq!(p.mode, 0);
    }

    #[test]
    fn blacksmith_repair_all_shows_and_sends_the_server_quote() {
        let mut p = play();
        let smith = 43u32;
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::Said::default());
        p.support_opcode(0x0061, &smith.to_le_bytes());
        p.run_support(&vui, &mut r);
        assert!(p.support_point([230.0, 332.0]).is_empty(), "an older server has no bulk button");
        assert!(sent(&mut p).is_empty());

        p.support_opcode(super::OP_REPAIR_ALL, &[]);
        let mut quote_request = net::stream::Writer::op(super::OP_REPAIR_ALL);
        quote_request.u32(smith);
        assert_eq!(sent(&mut p), [vec![0xd3, 0x7e, 1], quote_request.data.clone()]);

        let mut quote = net::stream::Writer::op(super::OP_REPAIR_ALL);
        quote.u32(smith).u32(2).u64(85);
        p.support_opcode(super::OP_REPAIR_ALL, &quote.data[2..]);
        p.run_support(&vui, &mut r);
        assert!(r.0.iter().any(|s| s.contains("Repair All (85")), "rendered text: {:?}", r.0);

        for key in p.support_point([230.0, 332.0]) {
            p.support_key(key, true);
        }
        p.run_support(&vui, &mut r);
        assert!(sent(&mut p).is_empty(), "no tunar, no repair request");

        p.dump.player.p34 = 85;
        for key in p.support_point([230.0, 332.0]) {
            p.support_key(key, true);
            p.support_key(key, true);
        }
        p.run_support(&vui, &mut r);
        quote_request.u64(85);
        assert_eq!(sent(&mut p), [quote_request.data], "only one request carries the displayed price");
    }

    /// F3 opens Support's request form only on a server that offered bug
    /// reports, from the world with no window up and not typing; a new
    /// request goes after the client's note, a typed /bug too, nothing else.
    /// The controls: no offer, no form and no note; a window up, nothing.
    #[test]
    fn f3_and_the_note_only_where_offered() {
        let mut p = play();
        assert!(!p.open_bug_report(), "no offer");
        assert_eq!(p.mode, 0);
        p.chat_line("/bug the gate is shut");
        assert!(sent(&mut p).iter().all(|m| m[..2] != [0x0F, 0x7E]), "no offer: no note");

        p.session.bug_reports = true;
        p.mode = 22;
        assert!(!p.open_bug_report(), "a window up");
        p.mode = 0;
        p.typing = Some(String::new());
        assert!(!p.open_bug_report(), "typing");
        p.typing = None;
        assert!(p.open_bug_report());
        assert_eq!((p.mode, p.support.opening, p.support.bug_preset), (31, Some(31), true));

        // a filing (0x0AA1 sub-op 0) goes after the note
        p.support.cs.submit_request(1, 13, &"the guard walks through walls".encode_utf16().collect::<Vec<u16>>());
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        p.run_support(&vui, &mut r);
        let m = sent(&mut p);
        let i = m.iter().position(|d| d[..2] == [0x0F, 0x7E]).expect("the note");
        let j = m.iter().position(|d| d[..3] == [0xA1, 0x0A, 0]).expect("the request");
        assert!(i < j, "the note first");
        let note = String::from_utf8(m[i][10..].to_vec()).unwrap();
        assert!(note.starts_with("build: ") && note.contains("\nplace: world "), "{note}");

        // a typed /bug opens the form, its words in it (the user, 2026-11-08:
        // "lets make /bug pop up the f3 bug report menu"), from the chat line
        // too; nothing goes until it is filed (the note first, as F3's)
        p.mode = 2;
        p.chat_line("/bug the gate is shut");
        assert!(sent(&mut p).is_empty(), "nothing goes before the form is filed");
        assert_eq!((p.mode, p.support.bug_preset, p.support.bug_text.clone()), (31, true, Some("the gate is shut".encode_utf16().collect())));
        p.run_support(&vui, &mut r);
        assert_eq!(String::from_utf16_lossy(&p.support.request.text), "the gate is shut");
        assert!(p.support.bug_text.is_none());
        // F3 after it: an empty form
        p.mode = 0;
        assert!(p.open_bug_report());
        assert!(p.support.bug_text.is_none());
        // the form's text as long as the server's offer said it takes: a PS2's
        // 511 (the disc's 512 with its end) when it said nothing; the reply
        // in the inbox's reader the same
        assert_eq!((p.support.request.most, p.support.inbox.read.request.most), (crate::cs::TEXT_DISC, crate::cs::TEXT_DISC));
        p.session.petition_text = net::session::PETITION_TEXT_MOST;
        p.run_support(&vui, &mut r);
        assert_eq!((p.support.request.most, p.support.inbox.read.request.most), (2048, 2048));
        // and says an AI reads tickets first, where the server takes reports alone
        assert!(p.support.request.ai_note && p.support.inbox.read.request.ai_note);
        p.session.bug_reports = false;
        p.run_support(&vui, &mut r);
        assert!(!p.support.request.ai_note && !p.support.inbox.read.request.ai_note);
        p.session.bug_reports = true;
        p.mode = 0;
        p.chat_line("hello there");
        assert!(sent(&mut p).iter().all(|d| d[..2] != [0x0F, 0x7E]), "plain chat: no note");
    }

    /// `/feature` (petition 1841): on a server that offered bug reports, the
    /// form on Bug Report with Feature Request (`cs::FEATURE_REQUEST`) picked
    /// once its lists are in, the words in its text, and the filing goes
    /// after the note as category 1, subcategory 100; `#feature` (a PS2's
    /// spelling) sends the note before its line too. The controls: `/bug`'s
    /// form still opens on the topics' picker; with no offer `/feature` goes
    /// as typed (0x000B, the server's own /feature), with no note.
    #[test]
    fn feature_request_opens_the_form_on_its_topic() {
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let lists = || {
            let sub = |id: i32, n: &str| crate::cs::Subcategory { id, hidden: false, name: n.encode_utf16().collect() };
            vec![crate::cs::Category { id: 1, hidden: false, name: "Bug Report".encode_utf16().collect(), subs: vec![sub(12, "Quest"), sub(18, "Game client"), sub(100, "Feature Request")] }]
        };
        // no offer: the line as typed, no form, no note
        let mut p = play();
        p.chat_line("/feature a bank in Qeynos");
        let m = sent(&mut p);
        assert_eq!(p.mode, 0);
        assert!(m.iter().all(|d| d[..2] != [0x0F, 0x7E]), "no offer: no note");
        assert!(m.iter().any(|d| d[..2] == [0x0B, 0x00] && String::from_utf16_lossy(&d[6..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).starts_with("/feature a bank in Qeynos")), "the line as typed");

        p.session.bug_reports = true;
        p.mode = 2;
        p.chat_line("/feature a bank in Qeynos");
        assert!(sent(&mut p).is_empty(), "nothing goes before the form is filed");
        assert_eq!((p.mode, p.support.bug_preset, p.support.bug_sub), (31, true, Some(crate::cs::FEATURE_REQUEST)));
        p.run_support(&vui, &mut r);
        assert_eq!(String::from_utf16_lossy(&p.support.request.text), "a bank in Qeynos");
        assert!(p.support.request.subcategory.is_empty(), "the lists not in yet");
        p.support.cs.categories = lists();
        p.support.cs.state = 0;
        p.run_support(&vui, &mut r);
        let q = &p.support.request;
        assert_eq!((q.category_id, q.subcategory_id, String::from_utf16_lossy(&q.subcategory), q.sel), (1, 100, "Feature Request".to_string(), 2));
        let (cat, sub, text) = (q.category_id, q.subcategory_id, q.text.clone());
        // filed: the note, then 0x0AA1 sub-op 0, Bug Report / Feature Request
        sent(&mut p);
        p.support.cs.submit_request(cat, sub, &text);
        p.run_support(&vui, &mut r);
        let m = sent(&mut p);
        let i = m.iter().position(|d| d[..2] == [0x0F, 0x7E]).expect("the note");
        let j = m.iter().position(|d| d[..3] == [0xA1, 0x0A, 0]).expect("the request");
        assert!(i < j, "the note first");
        assert_eq!(m[j][3..6], [2, 200, 1], "category 1, subcategory 100 (zigzag)");

        // the control: /bug's form opens on the picker, no topic picked
        p.mode = 0;
        p.chat_line("/bug the gate is shut");
        assert_eq!((p.mode, p.support.bug_sub), (31, None));
        p.run_support(&vui, &mut r);
        p.support.cs.categories = lists();
        p.support.cs.state = 0;
        p.run_support(&vui, &mut r);
        assert_eq!((p.support.request.category_id, p.support.request.subcategory_id, p.support.request.sel), (1, 0, 1));

        // #feature, a PS2's spelling: the note before the line
        p.mode = 0;
        sent(&mut p);
        p.chat_line("#feature more hair styles");
        let m = sent(&mut p);
        let i = m.iter().position(|d| d[..2] == [0x0F, 0x7E]).expect("#feature's note");
        assert!(i == 0 && m.len() > 1, "the note, then the line");
    }

    /// A controller's Square (133, `PadKeys`') backs in the bug report's text
    /// as it does in the chat line, on either face of the editor: a
    /// controller sees the compact one once a keyboard's key (F3) was
    /// pressed, where it did nothing (a player's report, 2026-11-12). Both
    /// by the pad's own route, `window_key`, to the window that has the keys.
    #[test]
    fn square_backs_in_the_bug_report_as_in_the_chat_line() {
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let word = |t: &str| t.encode_utf16().collect::<Vec<u16>>();
        for compact in [false, true] {
            let mut p = play();
            crate::editbox::set_pad_only(compact);
            // the chat line (mode 2, R3's)
            p.mode = 2;
            p.edit.set_text(&word("hail"));
            assert!(p.window_key(133, true));
            p.window_key(133, false);
            p.run_edit(&vui, &r);
            assert_eq!(String::from_utf16_lossy(&p.edit.text), "hai", "the chat line, compact {compact}");
            // F3's form, its text's editor up
            p.mode = 0;
            p.session.bug_reports = true;
            assert!(p.open_bug_report());
            p.run_support(&vui, &mut r);
            p.support.request.editing = true;
            p.support.request.edit.set_text(&word("the gate"));
            assert!(p.window_key(133, true));
            p.window_key(133, false);
            p.run_support(&vui, &mut r);
            assert_eq!(String::from_utf16_lossy(&p.support.request.edit.text), "the gat", "the bug report, compact {compact}");
        }
    }
}
