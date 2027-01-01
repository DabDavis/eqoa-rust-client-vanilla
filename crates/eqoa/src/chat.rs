//! The chat box: `VIChatText`, the ring of lines it keeps, and
//! `VIWndChat::OnDrawSelf`, the window that slides up from the bottom of
//! the screen to show the lines added in the last 20 seconds (at most
//! five), or the last five lines in a fixed 85-pixel box while its mode is
//! set or it is being scrolled: R2 held (`VIWndGame` mode 33) scrolls the
//! history with up and down, which repeat while held.
//!
//! Selecting lines for the clipboard is the client's own (the user, 2026-11-07:
//! "yes lets add that"), with a mouse: a drag over the lines picks whole rows,
//! on past the box's edges through the kept history, and the Copy key takes them
//! as plain text (`copy_text`), or with none picked the newest line. The game's
//! drawing is untouched: `draw` notes where it put each row and the highlight
//! goes over them (`draw_selection`). A selection is by the lines' own numbers,
//! so it holds while the ring moves on under it, and it keeps the view it was
//! made in until it is cleared: Esc or a click anywhere else.
//!
//! Item links are the client's own too (`itemlink`): a line the server relayed
//! with links keeps where each lies through the wrap (`RowLink`), and the box
//! draws them in the links' purple (`show_links`), a click on one opening it
//! (`Let::Link`); with the history held (mode 33) left walks up through them and
//! right back down (`walk_older`, `walk_newer`), the one lit washed, and the
//! history let go forgets the walk.
//!
//! Chat Always Shown (Extended > UI > Chat, a player's ticket 1914: "allows your
//! chat box to stay fully visible without auto collapse") is the client's too
//! (`always`): the box stays open at its five rows as the fixed mode keeps it,
//! the last five lines in it whatever their age, with no backdrop strip (the
//! fixed mode's, a window's). Off, the game's box exactly.
//!
//! Chat Tabs are the client's too (a player's ticket 1951: "optional chat tabs
//! ... Up to 3. Each tab loads a new chat and can be set to filter all of a
//! certain type of chat to that tab. The tab should be nameable as well, up to
//! 8 characters"): each kind of line (`Kind`, told by `kind_of` from its words
//! and its colour, as the server sends them) goes to Main, the box's own, or to
//! one of four tabs (Extended > UI > Chat Tabs, `settings::ClientOptions::
//! chat_tabs`); a tab is there while a kind goes to it, each its own ring of
//! lines (`Tabs`), named by `/tabname` or after its first kind. With a tab the
//! box's open view shows the tabs' names over it, the one shown lit and one
//! with lines unread green, and a red dot on one with someone's tell unread
//! (the client's own: a tell was hard to see come in); a click shows another
//! (`click_tab`), as `/tab` does, and puts its dot out. With every kind Main's nothing is drawn or kept apart:
//! the game's box.
//!
//! LFG (jibrish, 2026-12-25: "create a new chat channel and expand chat tabs to
//! 4 instead of 3") is a channel heard as widely as a shout, spoken in with
//! `/l`, in the fourth tab by default. The tab always starts with `LFG_HINT`.
//! It closes by its [Close LFG], its Chat Tabs row or `/l off` (`LFG_CLOSED`
//! for its tab): its lines are then dropped, until `/l on` or the row opens it.
//! Plain text may go to it by default, as to Say or Shout (`LFG_MODE`): `/l`
//! alone, Community > Chat Modes, a quick chat choice's or a macro gem's
//! command, R2 Changes Channel.

use std::cell::RefCell;
use std::collections::VecDeque;
use vi::ui::{Raster, Vui, Window};

/// The ring's size. The game's is 32 (`VIChatText::m_lines`, 5,136 bytes of
/// the PS2's memory), holding the last 31 lines; the client's holds the last
/// 1,000 (F3 2026-10-21: lines went off the top of the history too soon),
/// about 180 KB, scrolled as the game scrolls its 31.
const LINES: usize = 1001;

/// The game's short forms use /s for Shout and /sa for Say.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Say, Group, Shout, Guild, Tell, Reply, Lfg,
}

impl Channel {
    pub fn command(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "/sa" | "/say" => Some(Self::Say),
            "/g" | "/group" => Some(Self::Group),
            "/s" | "/shout" => Some(Self::Shout),
            "/gu" | "/guild" => Some(Self::Guild),
            "/t" | "/tell" => Some(Self::Tell),
            "/r" | "/reply" => Some(Self::Reply),
            "/l" => Some(Self::Lfg),
            _ => None,
        }
    }

    pub fn mode(self) -> Option<u8> {
        match self {
            Self::Say => Some(0), Self::Group => Some(2), Self::Shout => Some(3), Self::Guild => Some(4),
            Self::Lfg => Some(LFG_MODE), Self::Tell | Self::Reply => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Say => "Say", Self::Group => "Group", Self::Shout => "Shout",
            Self::Guild => "Guild", Self::Tell => "Tell", Self::Reply => "Reply",
            Self::Lfg => "LFG",
        }
    }
}

/// Retain message boundaries and link offsets so a width change can rewrap
/// existing history, including tabs which are currently hidden.
#[derive(Clone, Debug)]
struct Message {
    channel: Kind,
    text: Vec<u16>,
    color: [f32; 4],
    time: u32,
    links: Vec<net::itemlink::ChatLink>,
    /// the speaker's name in it (`speaker`), where a click opens a tell
    name: Option<(u16, u16)>,
    end_seq: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ChatLine {
    // Kept separately from the UTF-16 text and from the age flag (kind).
    channel: Option<Kind>,
    pub text: Vec<u16>,
    pub color: [f32; 4],
    /// 1 while it is fresh (`Age` clears it after 20 s).
    pub kind: i32,
    pub time: u32,
    /// Its number, counting every line the box has been given (the client's: a
    /// selection's hold on it, where the ring's places get used again).
    seq: u64,
    /// The item links on this row (the client's, `itemlink`).
    pub links: Vec<RowLink>,
    /// The speaker's name on this row, a message's first (`speaker`): where it
    /// lies in the row's text (UTF-16 units), start and length.
    pub name: Option<(u16, u16)>,
}

/// An item link's part of a row: where it lies in the row's text (UTF-16 units),
/// the server's link id, and which link of all the box was given it is (one that
/// wrapped is on two rows, under one number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowLink {
    pub start: u16,
    pub len: u16,
    pub id: u32,
    pub inst: u64,
}

impl ChatLine {
    /// Whether the box draws it (`OnDrawSelf`'s test, its freshness aside).
    fn drawn(&self) -> bool {
        !self.text.is_empty() && self.text[0] != 0
    }
}

/// A row of the box as words: the game's `|` codes out (a colour's fade, a
/// button's picture; `Window::draw_text_internal`'s), `||` the bar it draws, a
/// carriage return or tab the space it comes to, any other control left out.
pub fn plain(s: &[u16]) -> String {
    let (bar, mut out, mut i) = (b'|' as u16, Vec::with_capacity(s.len()), 0);
    while i < s.len() && s[i] != 0 {
        if s[i] == bar {
            match s.get(i + 1) {
                None | Some(0) => break,
                Some(&n) if n == bar => out.push(bar),
                Some(_) => {}
            }
            i += 1;
        } else if s[i] == b'\r' as u16 || s[i] == b'\t' as u16 {
            out.push(b' ' as u16);
        } else if s[i] >= 32 && s[i] != 127 {
            out.push(s[i]);
        }
        i += 1;
    }
    String::from_utf16_lossy(&out).trim_end().to_string()
}

/// `VIChatText`.
#[derive(Clone, Debug)]
pub struct ChatText {
    width: i32,
    messages: VecDeque<Message>,
    lines: Vec<ChatLine>,
    head: usize,
    tail: usize,
    /// The number the next line finished takes (`ChatLine::seq`).
    seq: u64,
    /// While a line with links is added (`add_text_linked`): where in the
    /// line each character of the tail's row came from (`usize::MAX` for a
    /// continuation's space), and the links (start, end, id, number) in the
    /// line's units; the number the next link takes.
    src: Vec<usize>,
    spans: Vec<(usize, usize, u32, u64)>,
    link_inst: u64,
    /// While a line is added: its speaker's name (`speaker`), for its first row.
    name: Option<(u16, u16)>,
}

impl ChatText {
    /// `Init(app, width)`: lines wrap at `width - 30`.
    pub fn new(width: i32) -> Self {
        let mut t = ChatText { width: width - 30, messages: VecDeque::new(), lines: Vec::new(), head: 0, tail: 0, seq: 0, src: Vec::new(), spans: Vec::new(), link_inst: 0, name: None };
        t.reset();
        t
    }

    pub fn reset(&mut self) {
        self.messages.clear();
        self.lines = (0..LINES).map(|_| ChatLine { text: Vec::new(), color: [1.0; 4], kind: 0, time: 0, seq: 0, links: Vec::new(), name: None, channel: None }).collect();
        self.head = 0;
        self.tail = 0;
    }

    /// `Age`: lines older than 20 s are no longer shown.
    pub fn age(&mut self, now: u32) {
        for l in &mut self.lines {
            if now.wrapping_sub(l.time) as i32 > 20000 {
                l.kind = 0;
            }
        }
    }

    pub fn first(&self) -> usize {
        self.head
    }
    pub fn end(&self) -> usize {
        self.tail
    }
    pub fn next(i: usize) -> usize {
        if i == LINES - 1 { 0 } else { i + 1 }
    }
    pub fn prev(i: usize) -> usize {
        if i == 0 { LINES - 1 } else { i - 1 }
    }
    /// `Count`: the lines held (`LINES - 1` once the ring has gone round).
    pub fn count(&self) -> usize {
        if self.tail < self.head { LINES - 1 } else { self.tail - self.head }
    }
    /// `Index`: line `i`'s place counting from the oldest.
    pub fn index(&self, i: usize) -> usize {
        if i < self.head { LINES - self.head + i } else { i - self.head }
    }
    pub fn line(&self, i: usize) -> Option<&ChatLine> {
        self.lines.get(i)
    }

    /// `AddText`: wraps at the width, at most 63 characters a line, at the
    /// last space when there is one; a continuation line starts with a
    /// space. `width` measures a run of text in the font. (The game's lines
    /// all come through `add_channel`, links or none.)
    #[cfg(test)]
    pub fn add_text(&mut self, s: &[u16], c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32) {
        self.add_text_linked(s, c, now, width, &[]);
    }

    /// `add_text` for a line with item links (the client's, `itemlink`): each
    /// link's place in `s` (UTF-16 units) and the server's id. The rows are
    /// `AddText`'s, character for character; each row keeps the part of each
    /// link it holds (`ChatLine::links`).
    #[cfg(test)]
    pub fn add_text_linked(&mut self, s: &[u16], c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink]) {
        self.add_text_named(s, c, now, width, links, None);
    }

    /// `add_text_linked` for a line with its speaker's name (`speaker`, the
    /// client's): its place in `s` (UTF-16 units), kept on the line's first row
    /// (`ChatLine::name`) where the row holds it whole.
    #[cfg(test)]
    pub fn add_text_named(&mut self, s: &[u16], c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink], name: Option<(u16, u16)>) {
        self.add_channel(s, c, now, width, links, name, kind_of(&String::from_utf16_lossy(s), c));
    }

    fn add_channel(&mut self, s: &[u16], c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink], name: Option<(u16, u16)>, channel: Kind) {
        self.wrap(s, c, now, width, links, name, channel);
        self.remember(Message { text: s.to_vec(), color: c, time: now, links: links.to_vec(), name, channel, end_seq: self.seq });
    }

    fn remember(&mut self, message: Message) {
        let first = self.lines[self.head].seq;
        while self.messages.front().is_some_and(|m| m.end_seq <= first) {
            self.messages.pop_front();
        }
        self.messages.push_back(message);
    }

    fn rewrap(&mut self, width: i32, measure: &impl Fn(&[u16]) -> i32) {
        let messages = std::mem::take(&mut self.messages);
        self.reset();
        self.width = width - 30;
        for mut m in messages {
            self.wrap(&m.text, m.color, m.time, measure, &m.links, m.name, m.channel);
            m.end_seq = self.seq;
            self.remember(m);
        }
    }

    /// The messages of `kind` taken out, with `older` only those that long ago
    /// (ms): how many. The rows left keep their wrap, age and numbers, and
    /// close up from the ring's first place.
    fn remove(&mut self, kind: Kind, older: Option<u32>, now: u32) -> usize {
        let goes = |channel: Option<Kind>, time: u32| {
            channel == Some(kind) && older.is_none_or(|ms| now.wrapping_sub(time) as i32 > ms as i32)
        };
        let before = self.messages.len();
        self.messages.retain(|m| !goes(Some(m.channel), m.time));
        let removed = before - self.messages.len();
        if removed == 0 {
            return 0; // a view scrolled back holds the ring's places
        }
        let (mut kept, mut i) = (Vec::new(), self.head);
        while i != self.tail {
            let l = std::mem::take(&mut self.lines[i]);
            if !goes(l.channel, l.time) {
                kept.push(l);
            }
            i = Self::next(i);
        }
        self.head = 0;
        self.tail = kept.len();
        kept.resize_with(LINES, ChatLine::default);
        self.lines = kept;
        removed
    }

    /// `LFG_HINT` the first line kept (`on`), or gone.
    fn set_hint(&mut self, on: bool, now: u32, measure: &impl Fn(&[u16]) -> i32) {
        let hint = crate::ui::wide(&lang::text(LFG_HINT));
        self.messages.retain(|m| m.channel != Kind::Lfg || m.text != hint);
        if on {
            let time = self.messages.front().map_or(now, |m| m.time);
            self.messages.push_front(Message { text: hint, color: LFG_COLOR, time, links: Vec::new(), name: None, channel: Kind::Lfg, end_seq: 0 });
        }
        self.rewrap(self.width + 30, measure);
    }

    fn wrap(&mut self, s: &[u16], c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink], name: Option<(u16, u16)>, channel: Kind) {
        let _keep = lang::keep();
        self.src.clear();
        self.name = name;
        self.spans = links
            .iter()
            .map(|l| {
                self.link_inst += 1;
                (l.start as usize, l.start as usize + l.len as usize, l.id, self.link_inst)
            })
            .collect();
        let at = |s: &[u16], i: usize| s.get(i).copied().unwrap_or(0);
        let (mut w, mut space, mut pos, mut n) = (0, 0usize, 0usize, 0usize);
        while at(s, pos) != 0 {
            while w < self.width && n < 63 && self.tail < LINES && at(s, pos) != 0 {
                if at(s, pos) == b' ' as u16 {
                    space = n;
                }
                if at(s, pos) == b'\n' as u16 && at(s, pos + 1) != 0 {
                    pos += 1;
                    self.add_line(c, now, channel);
                    space = 0;
                    w = 0;
                    n = 1;
                    self.lines[self.tail].text = vec![b' ' as u16];
                    self.src = vec![usize::MAX];
                }
                if at(s, pos) != 0 {
                    let t = &mut self.lines[self.tail].text;
                    t.truncate(n);
                    t.push(at(s, pos));
                    self.src.truncate(n);
                    self.src.push(pos);
                    n += 1;
                    pos += 1;
                    w = width(&self.lines[self.tail].text);
                }
            }
            if at(s, pos) == 0 {
                break;
            }
            // (the client's: text that has no spaces, Japanese's and Chinese's,
            // breaks between its letters, not back at the last space before it;
            // no other line has such a place)
            let row = &self.lines[self.tail].text;
            let letter = (space + 1..=n.min(row.len())).rev().find(|&k| k > 1 && lang::breaks(row[k - 1], row.get(k).copied().unwrap_or(at(s, pos))));
            if let Some(k) = letter {
                self.lines[self.tail].text.truncate(k);
                self.src.truncate(k);
                pos -= n - k;
            } else if self.lines[self.tail].text.get(n - 1) != Some(&(b' ' as u16)) && space > 0 {
                self.lines[self.tail].text.truncate(space);
                self.src.truncate(space);
                pos -= n - space - 1;
            }
            self.add_line(c, now, channel);
            space = 0;
            n = 1;
            self.lines[self.tail].text = vec![b' ' as u16];
            self.src = vec![usize::MAX];
            w = 0;
        }
        self.add_line(c, now, channel);
        self.spans.clear();
        self.name = None;
    }

    /// `AddLine`: the line at the tail is finished; the ring moves on.
    fn add_line(&mut self, c: [f32; 4], now: u32, channel: Kind) {
        let links = self.row_links();
        // the speaker's name, on the line's first row, whole there
        let name = self.name.take().filter(|&(a, n)| n > 0 && a as usize + n as usize <= self.lines[self.tail].text.len());
        let l = &mut self.lines[self.tail];
        l.channel = Some(channel);
        l.name = name;
        l.color = c;
        l.kind = 1;
        l.time = now;
        l.seq = self.seq;
        l.links = links;
        self.seq += 1;
        if self.head == 0 && self.tail < LINES - 1 {
            self.tail += 1;
        } else {
            self.head = Self::next(self.head);
            self.tail = Self::next(self.tail);
        }
        // The new tail line starts empty (it is overwritten as it fills).
        self.lines[self.tail].text.clear();
        self.lines[self.tail].links.clear();
        self.lines[self.tail].name = None;
        self.src.clear();
    }

    /// The links' parts on the tail's row as it is finished: for each link, the
    /// row's characters that came from it (the row's characters come from the
    /// line in order, so they are one run).
    fn row_links(&self) -> Vec<RowLink> {
        let mut out = Vec::new();
        for &(a, b, id, inst) in &self.spans {
            let mut run = self.src.iter().enumerate().filter(|&(_, &p)| p != usize::MAX && (a..b).contains(&p)).map(|(i, _)| i);
            if let Some(first) = run.next() {
                let last = run.last().unwrap_or(first);
                out.push(RowLink { start: first as u16, len: (last + 1 - first) as u16, id, inst });
            }
        }
        out
    }

    /// The lines numbered `from..=to` still held, a row a line, oldest first.
    fn rows(&self, from: u64, to: u64) -> String {
        let (mut out, mut i) = (Vec::new(), self.first());
        while i != self.end() {
            let l = &self.lines[i];
            if (from..=to).contains(&l.seq) && l.drawn() {
                out.push(plain(&l.text));
            }
            i = Self::next(i);
        }
        out.join("\n")
    }

    /// The newest line as the sender wrote it: all its rows, where it wrapped (a
    /// continuation row starts with a space and was added with the row before).
    fn newest(&self) -> Option<String> {
        let (stop, mut i, mut from) = (Self::prev(self.first()), Self::prev(self.end()), None);
        while i != stop && self.count() > 0 {
            let l = &self.lines[i];
            if l.drawn() {
                if from.is_some_and(|(_, time)| time != l.time) {
                    break;
                }
                from = Some((l.seq, l.time));
                if l.text[0] != b' ' as u16 {
                    break;
                }
            }
            i = Self::prev(i);
        }
        let (seq, _) = from?;
        Some(self.rows(seq, u64::MAX)).filter(|s| !s.trim().is_empty())
    }
}

/// What the Copy key takes when no edit box is up, as the box drawn last left it
/// (the page's keys come in from outside the game, where only this is in reach).
#[derive(Default)]
struct ForCopy {
    /// when a box was last drawn (`clipboard::screen_time`)
    drawn: Option<f64>,
    text: Option<String>,
    /// taken since the frame last looked: its sound
    copied: bool,
}

thread_local! {
    static FOR_COPY: RefCell<ForCopy> = RefCell::default();
}

/// A chat box not drawn for this long is gone (`editbox::FIELD_GONE`'s reason).
const COPY_GONE: f64 = 0.5;

/// What the Copy key takes with no edit box up: the lines selected, or the newest
/// line; none with no chat box on the screen.
pub fn copy_text() -> Option<String> {
    let now = crate::clipboard::screen_time();
    FOR_COPY.with_borrow(|c| if c.drawn.is_some_and(|d| now - d < COPY_GONE) { c.text.clone() } else { None })
}

/// `copy_text`'s text has gone to the clipboard: the step's sound, which is all
/// that says so.
pub fn copied() {
    FOR_COPY.with_borrow_mut(|c| c.copied = true);
}

/// A row as the last frame drew it: its line, and its top and bottom in the frame
/// (before the right side's move, as `contains` takes a point).
#[derive(Clone, Copy, Debug)]
struct Shown {
    seq: u64,
    top: i32,
    bottom: i32,
}

/// The mouse's press on a line, until it lets go.
#[derive(Clone, Copy, Debug)]
struct Drag {
    /// the line pressed on
    from: u64,
    /// where, in the window's pixels
    press: (f64, f64),
    /// a selection was up as it came down: a click only clears that
    had: bool,
    /// gone past the slop: a drag, the selection under way
    moved: bool,
    /// the pointer now, as `contains` takes a point
    at: [f32; 2],
    /// the lines owed to the scroll past the box's edge
    owed: f32,
    /// where it came down, as `contains` takes a point (a link there opens)
    p0: [f32; 2],
}

/// An item link as the last frame drew it (`itemlink`): its place (as
/// `contains` takes a point, x0 y0 x1 y1), the server's id and which link it is.
#[derive(Clone, Debug)]
struct LinkHit {
    rect: [i32; 4],
    id: u32,
    inst: u64,
}

/// A speaker's name as the last frame drew it (`speaker`): its place (as
/// `contains` takes a point) and the name, its tags left out.
#[derive(Clone, Debug)]
struct NameHit {
    rect: [i32; 4],
    name: String,
}

/// The button let go (`WndChat::release`).
#[derive(Clone, Debug, PartialEq)]
pub enum Let {
    /// no press of the box's: the button is the game's
    NotHeld,
    /// a drag, or the click that cleared a selection
    Done,
    /// a click on a line with no selection up, as it is on the box: at this place
    Click(f64, f64),
    /// a click on an item link (`itemlink`): its id and its name as drawn
    Link(u32, String),
    /// a click on a speaker's name (`speaker`, `click_names`): the name, a
    /// tell's to it
    Name(String),
}

/// A speaker's name under the pointer (`speaker`): a light wash.
const NAME_LIT: [f32; 4] = [1.0, 1.0, 1.0, 0.25];

/// The highlight, over the rows: a wash the words read through.
const SELECTED: [f32; 4] = [0.30, 0.55, 1.0, 0.40];

/// A shout's colour, (63, 255, 63): 0x0A7B's three bytes as the reference server sends
/// a shout (`pcaps/ps2_sandstorm.pcap`, `eqoa_live_capture.pcap`) and
/// go-eqoa-server copies it.
pub const SHOUT_COLOR: [u8; 3] = [63, 255, 63];

/// Whether a line the server sent is someone else's shout: in the shout's
/// colour and "<name> shouts: <text>", the name holding no colon (so a say,
/// "<name>: ...", that quotes " shouts: " is not one), and the name not the
/// player's own (`own`: their own shout, as the server echoes it, is kept).
/// The game has no such test: the server stops sending shouts once told
/// (0x0C01 [1, 0]); a server that does not listen still has them dropped
/// while Ignore Shouts is kept (`settings::shouts`).
pub fn is_shout(text: &str, color: [f32; 4], own: &str) -> bool {
    let byte = |v: f32| (v * 255.0).round() as i32;
    if (0..3).any(|i| byte(color[i]) != SHOUT_COLOR[i] as i32) {
        return false;
    }
    let Some((name, _)) = text.split_once(" shouts: ") else { return false };
    !name.is_empty() && !name.contains(':') && !name.eq_ignore_ascii_case(own)
}

/// The chat tabs besides Main (ticket 1951).
pub const TABS: usize = 4;
/// A tab's name's most characters.
pub const TAB_NAME_MOST: usize = 8;
/// How many kinds of line there are (`Kind`).
pub const KINDS: usize = 12;
/// LFG's tab while the channel is closed (`settings::ClientOptions::chat_tabs`).
pub const LFG_CLOSED: u8 = u8::MAX;
/// The tab LFG opens in.
pub const LFG_TAB: u8 = 4;
/// Each kind's tab by default: LFG its own, the rest Main.
pub const ROUTES: [u8; KINDS] = {
    let mut r = [0; KINDS];
    r[Kind::Lfg as usize] = LFG_TAB;
    r
};
/// LFG as the channel plain text goes to (0x000E), after the game's five: the
/// server's `ChatModeLFG`.
pub const LFG_MODE: u8 = 5;
/// The menus' message for it (`Play::do_action`), beside the game's Say,
/// Group, Shout and Guild.
pub const MSG_LFG: u32 = 0x7E1F_0001;
/// The first line of LFG's tab.
pub const LFG_HINT: &str = "use /L or /l to type here";
/// LFG's colour, (120, 200, 255), as go-eqoa-server's `lfgRGB`.
pub const LFG_COLOR: [f32; 4] = [120.0 / 255.0, 200.0 / 255.0, 1.0, 1.0];

/// What a line in the chat box is, for the tabs (ticket 1951).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// someone's say, an NPC's words ("Name: text")
    Say,
    /// tells and whispers, to the player and from it
    Tells,
    /// the group's chat
    Group,
    Guild,
    Shouts,
    /// what hits, misses, resists and slays
    Combat,
    Loot,
    /// /roll's and the loot rolls'
    Rolls,
    Experience,
    /// the rest: the server's notices, the client's own lines
    System,
    Raid,
    /// the LFG channel's (`/l`)
    Lfg,
}

impl Kind {
    // One glyph in the row margin, even for a wrapped or linked line.
    fn marker(self) -> u16 {
        match self {
            Self::Say => b'S', Self::Tells => b'T', Self::Group => b'G',
            Self::Guild => b'U', Self::Shouts => b'!', Self::Combat => b'C',
            Self::Loot => b'L', Self::Rolls => b'#', Self::Experience => b'X',
            Self::System => b'*', Self::Raid => b'R', Self::Lfg => b'F',
        }.into()
    }
    pub const ALL: [Kind; KINDS] = [
        Kind::Say, Kind::Tells, Kind::Group, Kind::Guild, Kind::Shouts, Kind::Combat,
        Kind::Loot, Kind::Rolls, Kind::Experience, Kind::System, Kind::Raid,
        Kind::Lfg,
    ];

    /// Its name in client.opt (`chat_tab.<key>`).
    pub fn key(self) -> &'static str {
        match self {
            Kind::Say => "say",
            Kind::Tells => "tells",
            Kind::Group => "group",
            Kind::Guild => "guild",
            Kind::Shouts => "shouts",
            Kind::Combat => "combat",
            Kind::Loot => "loot",
            Kind::Rolls => "rolls",
            Kind::Experience => "experience",
            Kind::System => "system",
            Kind::Raid => "raid",
            Kind::Lfg => "lfg",
        }
    }

    /// Its name as the options' rows and a tab show it.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Say => "Say",
            Kind::Tells => "Tells",
            Kind::Group => "Group",
            Kind::Guild => "Guild",
            Kind::Shouts => "Shouts",
            Kind::Combat => "Combat",
            Kind::Loot => "Loot",
            Kind::Rolls => "Rolls",
            Kind::Experience => "Experience",
            Kind::System => "System",
            Kind::Raid => "Raid",
            Kind::Lfg => "LFG",
        }
    }

    pub fn index(self) -> usize {
        Kind::ALL.iter().position(|&k| k == self).unwrap_or(KINDS - 1)
    }
}

/// A tab's name as kept: its first `TAB_NAME_MOST` characters (control
/// characters out, spaces at its ends trimmed), NUL past its end.
pub fn tab_name(s: &str) -> [char; TAB_NAME_MOST] {
    let mut out = ['\0'; TAB_NAME_MOST];
    for (i, c) in s.trim().chars().filter(|c| !c.is_control()).take(TAB_NAME_MOST).enumerate() {
        out[i] = c;
    }
    out
}

/// A kept name as a string.
pub fn tab_name_text(n: &[char; TAB_NAME_MOST]) -> String {
    n.iter().take_while(|&&c| c != '\0').collect::<String>().trim_end().to_string()
}

/// A colour's three bytes.
fn rgb(c: [f32; 4]) -> [u8; 3] {
    [0, 1, 2].map(|i| (c[i].clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// What kind of line `text` in colour `color` is (`Kind`), as the server words
/// and colours them (go-eqoa-server's and the reference server's: a tell in (255, 127,
/// 255), the group's in (.5, .5, 1), the guild's in (.25, 1, .8), a shout
/// "<name> shouts: ", a roll "<name> rolls N (a to b)." in gold or orange; a
/// say "<name>: "). A raid line starts with its speaker and " tells the raid: ".
pub fn kind_of(text: &str, color: [f32; 4]) -> Kind {
    let low = text.to_lowercase();
    let spoken = |line: &str, says: &str| line.split_once(says).is_some_and(|(name, _)| {
        // The server can mask a speaker's name through its profanity filter.
        let name = plain_name(name);
        !name.is_empty() && !name.contains(|ch: char| ch == ':' || ch.is_whitespace())
    });
    if spoken(&low, RAID_SPEECH) {
        return Kind::Raid;
    }
    if spoken(text, LFG_SPEECH) {
        return Kind::Lfg;
    }
    let c = rgb(color);
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    // "Ann tells you: hi" and "You tell Ann: hi" as the original's servers
    // worded a tell (Live petition 7750), the quoted forms as ours did before
    let told = spoken(&low, TELL_SPEECH) || low.strip_prefix(OWN_TELL).is_some_and(|line| spoken(line, SAID));
    if c == [255, 127, 255] || told || has(&[" tells you, '", " whispers, '"]) || low.starts_with("you told ") || low.starts_with("you whisper to ") {
        return Kind::Tells;
    }
    if c == [128, 128, 255] || has(&[" tells the group"]) {
        return Kind::Group;
    }
    if c == [64, 255, 204] || has(&[" tells the guild"]) {
        return Kind::Guild;
    }
    if text.split_once(" shouts: ").is_some_and(|(n, _)| !n.is_empty() && !n.contains(':')) {
        return Kind::Shouts;
    }
    if c == [255, 215, 64] || c == [255, 140, 0] {
        return Kind::Rolls;
    }
    // a say before the words: what someone says ("Bob: incoming, mez
    // resisted", a quick chat's line) is theirs whatever words are in it
    // (petitions 2271 and 5262: says and the quick chat's lines with a
    // combat word in them went to the Combat tab)
    if c == [255, 255, 255]
        && let Some((name, _)) = text.split_once(": ")
        && !name.is_empty()
        && name.len() <= 40
        && name.split(' ').count() <= 4
        && name.chars().all(|ch| ch.is_alphabetic() || matches!(ch, ' ' | '\'' | '-' | '`' | '.'))
    {
        return Kind::Say;
    }
    if has(&[" rolls ", "you roll ", " roll for ", " need roll", " greed roll", " rolled "]) {
        return Kind::Rolls;
    }
    if has(&[" xp", "experience"]) {
        return Kind::Experience;
    }
    if has(&["loot", "you receive ", "you have received ", " receives "]) {
        return Kind::Loot;
    }
    if has(&[" hits you", "you hit ", " hit you", " hits ", "damage", " slain", " slays ", " misses", "you miss", "resist", "has died", " dies.", " critical", "stunned", "interrupted", "out of range", "too far away"]) {
        return Kind::Combat;
    }
    Kind::System
}

/// What `/clearrolls` was asked: all of them (`Some(None)`), those older than
/// that many ms, or no number of minutes (`None`).
pub fn rolls_older(arg: &str) -> Option<Option<u32>> {
    match arg.trim() {
        "" => Some(None),
        a => a.parse::<u32>().ok().filter(|m| (1..=1440).contains(m)).map(|m| Some(m * 60_000)),
    }
}

/// Whether a Tells line (`Kind::Tells`) is someone's tell or whisper to the
/// player, what lights its tab's red dot: not the player's own as the server
/// echoes it ("You tell Ann: ...", before it "You told Ann, '...'", "You whisper
/// to Ann, '...'") nor its automatic answer to one ("Automated reply: Ann has
/// flagged themselves AFK."), go-eqoa-server's `handlers/chat.go` and `afk.go`.
fn tell_to_player(text: &str) -> bool {
    let low = text.trim_start().to_lowercase();
    ![OWN_TELL, "you told ", "you whisper to ", "automated reply: "].iter().any(|own| low.starts_with(own))
}

/// The tags a drawn name may carry before it (go-eqoa-server's
/// `entity.nameTags`, and a raid line's leader's and helper's marks): a tell
/// goes to the name without them (`entity.PlainName`).
const NAME_TAGS: [&str; 8] = ["[GM]", "[Test]", "[OG]", "[HC]", "[Banner]", "[AFK]", "[L]", "[H]"];

/// What follows the speaker's name in a player's line, as go-eqoa-server words
/// them (`handlers/chat.go`): a tell and a whisper to the player, the group's,
/// the raid's, the guild's, a shout, and a say's or the guild handler's
/// "Name: " (`SAID`, which is held to more, as the server's own notices are
/// worded so too).
const RAID_SPEECH: &str = " tells the raid: ";
/// The LFG channel's (go-eqoa-server's `handlers/lfgchannel.go`).
const LFG_SPEECH: &str = " tells LFG: ";
/// A tell's, as the original's servers worded it (Live petition 7750: a player's
/// picture of one); " tells you, '" is ours from before.
const TELL_SPEECH: &str = " tells you: ";
/// What the player's own tell starts with there, in lower case ("You tell Ann: hi").
const OWN_TELL: &str = "you tell ";
const SPEECH: [&str; 10] = [LFG_SPEECH, TELL_SPEECH, " tells you, '", " whispers, '", " tells the group: ", RAID_SPEECH, " tells the guild: ", " shouts: ", " says, '", " says out of character, '"];
const SAID: &str = ": ";

/// Words a server's notice starts with as a say starts with its speaker's name
/// ("Usage: ...", "Note: ..."): never taken for one.
const NOT_NAMES: [&str; 48] = [
    "You", "Usage", "Note", "Error", "Warning", "Tip", "Hint", "Help", "Notice", "Info", "Server", "System",
    "Status", "Quest", "Quests", "Craft", "Loot", "Combat", "Group", "Raid", "Guild", "Trade", "Mail", "Auction",
    "Duel", "Pet", "Pets", "Spell", "Spells", "Mastery", "Target", "Tell", "Shout", "Welcome", "Announcement", "Death",
    "Corpse", "World", "Position", "Failed", "Bind", "Items", "Effects", "Faction", "Factions", "Weather", "Respawn",
    "Hardcore",
];

/// A drawn name without the tags before it (`NAME_TAGS`; "[GM] [OG] Bob",
/// "[OG][HC]Bob" are "Bob"), trimmed: go-eqoa-server's `entity.PlainName`.
pub fn plain_name(name: &str) -> &str {
    name[untagged(name)..].trim_end()
}

/// Where `s` starts past its leading spaces and the tags before a name.
fn untagged(s: &str) -> usize {
    let mut at = s.len() - s.trim_start().len();
    let mut again = true;
    while again {
        again = false;
        for t in NAME_TAGS {
            let rest = &s[at..];
            if rest.len() > t.len() && rest.is_char_boundary(t.len()) && rest[..t.len()].eq_ignore_ascii_case(t) {
                at += t.len();
                at += s[at..].len() - s[at..].trim_start().len();
                again = true;
            }
        }
    }
    at
}

/// Whether `name` could be a player's: an optional other shard's mark ("v.",
/// `shardchat.Realm.Name`) and 3 to 15 letters (the server's creation rule,
/// `isValidName`).
pub fn player_name(name: &str) -> bool {
    let own = match name.split_once('.') {
        Some((realm, own)) => {
            if realm.is_empty() || realm.len() > 7 || !realm.bytes().all(|b| b.is_ascii_lowercase()) {
                return false;
            }
            own
        }
        None => name,
    };
    (3..=15).contains(&own.len()) && own.bytes().all(|b| b.is_ascii_alphabetic())
}

/// The speaker of a player's line (the client's, Heirloom 3140: "Names are
/// clickable in the chat channels and if you click it it brings up a /tell
/// with their name populated"): where the name lies in `text` (UTF-16 units,
/// start and length), its tags before it left out (`plain_name`), for each line
/// form that starts with a player's name (`SPEECH`). A say's "Name: " is held
/// to more: a say's white or the guild's colour, a capital, not a notice's word
/// (`NOT_NAMES`). An NPC's say reads as a player's: what knows the creatures
/// (`Play::add_chat`) tells them apart.
pub fn speaker(text: &str, color: [f32; 4]) -> Option<(u16, u16)> {
    if text.starts_with(char::is_whitespace) {
        return None;
    }
    let name_at = untagged(text);
    let rest = &text[name_at..];
    let end = rest.find([' ', ':'])?;
    let (name, after) = rest.split_at(end);
    if !player_name(name) {
        return None;
    }
    let said = if SPEECH.iter().any(|w| after.starts_with(w)) {
        true
    } else if after.starts_with(SAID) {
        let c = rgb(color);
        let own = name.rsplit('.').next().unwrap_or(name);
        (c == [255, 255, 255] || c == [64, 255, 204])
            && own.starts_with(|ch: char| ch.is_ascii_uppercase())
            && !NOT_NAMES.iter().any(|w| w.eq_ignore_ascii_case(own))
    } else {
        false
    };
    if !said {
        return None;
    }
    let start = text[..name_at].encode_utf16().count();
    Some((start as u16, name.len() as u16))
}

/// The tabs: the rings of the tabs not shown (the one shown is `WndChat::text`),
/// which is shown, which have lines unread, which have a tell unread (`told`),
/// where the last frame drew each name.
struct Tabs {
    parked: Vec<Option<ChatText>>,
    active: usize,
    unread: [bool; TABS + 1],
    /// someone's tell or whisper to the player came in while the tab was not
    /// shown (`tell_to_player`): its red dot, until the tab is shown
    told: [bool; TABS + 1],
    hits: Vec<([i32; 4], usize)>,
    /// each kind's tab (0 Main) and the tabs' names, as the settings have them
    routes: [u8; KINDS],
    names: [[char; TAB_NAME_MOST]; TABS],
}

impl Default for Tabs {
    fn default() -> Self {
        Tabs { parked: (0..=TABS).map(|_| None).collect(), active: 0, unread: [false; TABS + 1], told: [false; TABS + 1], hits: Vec::new(), routes: [0; KINDS], names: [['\0'; TAB_NAME_MOST]; TABS] }
    }
}

impl Tabs {
    /// Whether tab `t` is there: Main always, another while a kind goes to it.
    fn exists(&self, t: usize) -> bool {
        t == 0 || self.routes.iter().any(|&r| r as usize == t)
    }

    /// The tabs there, in order, Main first.
    fn shown(&self) -> Vec<usize> {
        (0..=TABS).filter(|&t| self.exists(t)).collect()
    }

    /// Tab `t`'s name: Main; its own; else its first kind's.
    fn name(&self, t: usize) -> String {
        if t == 0 {
            return "Main".into();
        }
        let own = tab_name_text(&self.names[t - 1]);
        if !own.is_empty() {
            return own;
        }
        let first = self.routes.iter().position(|&r| r as usize == t).map_or("Tab", |k| Kind::ALL[k].label());
        first.chars().take(TAB_NAME_MOST).collect()
    }
}

/// The red dot's colour and its rim's.
const TELL_DOT: [f32; 4] = [1.0, 0.16, 0.12, 1.0];
const TELL_DOT_RIM: [f32; 4] = [0.08, 0.0, 0.0, 1.0];

/// How wide the red dot is beside a name `h` high: 6 at the game's 21, growing
/// with Chat Text Size.
fn tell_dot_size(h: i32) -> i32 {
    (h * 2 / 7).max(4)
}

/// An octagon `d` across from (`x`, `y`) as three quads (fan order): its top,
/// its middle, its bottom.
fn octagon(x: f32, y: f32, d: f32) -> [[[f32; 2]; 4]; 3] {
    let c = (d * 0.3).round();
    [
        [[x + c, y], [x + d - c, y], [x + d, y + c], [x, y + c]],
        [[x, y + c], [x + d, y + c], [x + d, y + d - c], [x, y + d - c]],
        [[x, y + d - c], [x + d, y + d - c], [x + d - c, y + d], [x + c, y + d]],
    ]
}

/// The step between the tabs' names and the most a name has, `room` from the
/// first name to the box's right edge: 14 and whole while they fit; else the
/// tabs side by side (8, their own margins), and if that is not enough the
/// longest names cut to one width, the shorter ones left whole.
fn tab_room(widths: &[i32], room: i32) -> (i32, i32) {
    let steps = widths.len().saturating_sub(1) as i32;
    if widths.iter().sum::<i32>() + 14 * steps <= room - 20 {
        return (14, i32::MAX);
    }
    let (mut left, mut n) = (room - 6 - 8 * steps, widths.len() as i32);
    let mut sorted = widths.to_vec();
    sorted.sort_unstable();
    for w in sorted {
        if w * n > left {
            return (8, (left / n).max(0));
        }
        left -= w;
        n -= 1;
    }
    (8, i32::MAX)
}

/// The dividers between the chat tabs' names: a light grey none of them has.
const TAB_DIVIDER: [f32; 4] = [0.85, 0.85, 0.85, 1.0];

/// The left and right edges of the divider before a tab's name at `x`, `gap`
/// after the last one: a pixel wide in the middle, clear of the last tab's red
/// dot, which ends 4 past its name.
fn tab_divider(x: i32, gap: i32) -> [i32; 2] {
    let l = x - gap / 2;
    [l, l + 1]
}

/// The red dot on a tab with a tell unread (the client's own: tells were hard
/// to see come in): a red octagon `d` across from (`x`, `y`) over a dark rim a
/// pixel wider all round, which keeps the strip between it and the tab's edges
/// black on a see-through backdrop and parts it from the name's last letter.
fn draw_tell_dot(ui: &mut dyn crate::ui::Layout, x: i32, y: i32, d: i32) {
    let (x, y, d) = (x as f32, y as f32, d as f32);
    for q in octagon(x - 1.0, y - 1.0, d + 2.0) {
        ui.solid(3, TELL_DOT_RIM, q);
    }
    for q in octagon(x, y, d) {
        ui.solid(3, TELL_DOT, q);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ChatSize {
    width: i32,
    rows: i32,
}

pub enum HistoryKey {
    NextTab,
    PageUp,
    PageDown,
}

/// Fade the complete pane, including opaque solid fills and their labels.
/// Blend-zero fills normally ignore their alpha, so use alpha blending while
/// fading and preserve their originally opaque appearance at the fade start.
pub fn fade_quads(quads: &mut [render::ui::Quad], alpha: f32) {
    if alpha >= 1.0 { return; }
    for q in quads {
        if q.blend == 0 { q.blend = 3; q.color[3] = alpha; }
        else { q.color[3] *= alpha; }
    }
}

impl ChatSize {
    pub const BASE_WIDTH: i32 = 462;
    pub const ORIGINAL: Self = Self { width: Self::BASE_WIDTH, rows: 5 };

    pub fn from_dimensions(opts: &crate::settings::ClientOptions, screen_width: f32, (width, rows): (u8, u8)) -> Self {
        let available = (screen_width * 100.0 / opts.hud_scale as f32).floor() as i32;
        Self { width: (Self::BASE_WIDTH * width as i32 / 100).min(available), rows: rows as i32 }
    }

    fn wrap_width(self) -> i32 {
        self.width - 45
    }

    fn init_window(self, w: &mut Window, vui: &Vui, ui: &dyn Raster, typing: bool, height: i32) {
        let rows = self.rows + i32::from(typing);
        let extra = (rows - 5) * (vui.font_height(ui) - 4);
        // Keep the original right edge and bottom text baseline as the box grows.
        let center = [653 - (self.width + 1) / 2, 475 + extra.div_euclid(2) - height];
        w.init(vui, ui, center, self.width, rows + 1, 1);
    }

    pub fn full_top_left(self, vui: &Vui, ui: &dyn Raster) -> [i32; 2] {
        let mut w = Window::default();
        self.init_window(&mut w, vui, ui, false, 85 + (self.rows - 5) * (vui.font_height(ui) - 4));
        let tl = w.top_left();
        [tl[0] + 25, tl[1]]
    }
}

/// `VIWndChat`.
pub struct WndChat {
    /// Nonzero: the fixed box, every line.
    pub mode: i32,
    height: i32,
    target: i32,
    lines: i32,
    pub text: ChatText,
    window: Window,
    /// `m_scroll`: 1 while scrolling (`SetScroll`)
    scroll: i32,
    /// the first line shown while scrolling, and the line after the last
    top: usize,
    bottom: usize,
    /// This pane has the keys while chat is expanded, even when following live chat.
    history_held: bool,
    /// the scroll key held (19, 20, 138, 139), and when it repeats
    held: i32,
    repeat: f32,
    /// `PlaySound`s to make (11 a step, 9 at an end)
    pub cues: Vec<i32>,
    /// The rows the last frame drew, the bottom one first.
    shown: Vec<Shown>,
    /// The lines selected: the one it began on and the one it has come to.
    sel: Option<(u64, u64)>,
    drag: Option<Drag>,
    /// The scroll bar the last frame drew, and how far down its knob the pointer
    /// holds it while a grab is on (`scrollbar`).
    bar: Option<vi::ui::VBar>,
    bar_grip: Option<f32>,
    /// What `FOR_COPY` was last told of (the lines' count, the selection).
    told: Option<(u64, Option<(u64, u64)>)>,
    /// The wheel's part of a line not yet stepped.
    wheel: f32,
    /// The history's view is on the newest lines, nothing having taken it back
    /// (`follow`).
    following: bool,
    /// Rows that came in under a scrolled-back view, and the seconds since the
    /// wheel last went down: a spin down counts the rows that arrive between its
    /// notches as passed (petition 5591: a busy detached Combat pane took a
    /// line or more a notch, as fast as the wheel gave them back, and the
    /// newest line was never reached).
    arrived: usize,
    down_gap: f32,
    /// The item links the last frame drew (`itemlink`), whether they are drawn as
    /// links (the Extended row Item Links: off, the line's plain words), and the
    /// one the history's walk has lit (its number).
    link_hits: Vec<LinkHit>,
    pub show_links: bool,
    walk: Option<u64>,
    /// The speakers' names the last frame drew (`speaker`), whether a click on
    /// one opens a tell to it (the PC interface's: Heirloom 3140), and the
    /// pointer over the box (the name under it washed).
    name_hits: Vec<NameHit>,
    pub click_names: bool,
    pointer: Option<[f32; 2]>,
    /// Chat Always Shown (the module's doc): open at five rows, every line.
    pub always: bool,
    pub size: ChatSize,
    pub opacity: u8,
    pub typing: bool,
    row_height: i32,
    /// Chat Text Size the rows were last wrapped at (`set_text_size`).
    text_size: u8,
    /// The chat tabs (the module's doc).
    tabs: Tabs,
    /// Detached tabs own their original history and their own interaction state.
    panes: [Option<Box<WndChat>>; TABS],
    pane_title: Option<String>,
    control_hit: Option<[i32; 4]>,
    /// [Close LFG], beside the pane control while LFG's tab is shown.
    close_hit: Option<[i32; 4]>,
    /// A detached pane that is LFG's (the main box knows by its tab).
    lfg_pane: bool,
    /// The tab that has `LFG_HINT`, 0 none.
    hinted: usize,
    last_activity: Option<u32>,
    hovered: bool,
    wake_on_message: bool,
    wake_any_tab: bool,
    /// PC mode: the tab strip sits against the painted frame. Controller mode
    /// keeps its tabs where they were (`draw_tabs`).
    pub pc_tabs: bool,
}

impl WndChat {
    /// An enabled PC fade replaces the legacy slide-away, even when the
    /// separate Always Shown option is off.
    pub fn hold_open(always: bool, moving: bool, pc: bool, seconds: u8) -> bool {
        always || moving || (pc && seconds > 0)
    }

    /// Whether frame point `p` is on the box while it shows (before the right
    /// side's move), for a pointer.
    pub fn contains(&self, p: [f32; 2]) -> bool {
        let (tl, br) = (self.window.top_left(), self.window.bottom_right());
        (self.window.is_open() || self.window.is_opening()) && p[0] >= tl[0] as f32 && p[0] < br[0] as f32 && p[1] >= tl[1] as f32 && p[1] < br[1] as f32
    }

    /// The box open at `center`, `size` (a test's, without drawing it).
    #[cfg(test)]
    pub fn test_place(&mut self, center: [i32; 2], size: [i32; 2]) {
        (self.window.center, self.window.size, self.window.open) = (center, size, 1.0);
    }

    /// `Init`: the window is 462 wide and lines wrap at its width less 45.
    pub fn new() -> Self {
        let size = ChatSize::ORIGINAL;
        WndChat { mode: 0, height: 0, target: 0, lines: 0, text: ChatText::new(size.wrap_width()), window: Window::default(), scroll: 0, top: 0, bottom: 0, history_held: false, held: 0, repeat: 0.0, cues: Vec::new(), shown: Vec::new(), sel: None, drag: None, bar: None, bar_grip: None, told: None, wheel: 0.0, following: false, arrived: 0, down_gap: f32::INFINITY, link_hits: Vec::new(), show_links: true, walk: None, name_hits: Vec::new(), click_names: false, pointer: None, always: false, size, opacity: 75, typing: false, row_height: 17, text_size: crate::settings::CHAT_TEXT_GAME, tabs: Tabs::default(), panes: std::array::from_fn(|_| None), pane_title: None, control_hit: None, close_hit: None, lfg_pane: false, hinted: 0, last_activity: None, hovered: false, wake_on_message: false, wake_any_tab: false, pc_tabs: false }
    }

    /// A pointer action or active interaction restores this pane without
    /// affecting the other detached panes.
    pub fn activity(&mut self, now: u32) { self.last_activity = Some(now); }

    /// Set once per frame before routing incoming messages, rather than
    /// consulting settings separately for every line in a busy channel.
    pub fn set_wake_on_message(&mut self, on: bool) { self.wake_on_message = on; }
    /// Wake on New Chat's Any Tab: a line for a tab not shown wakes Main too.
    pub fn set_wake_any_tab(&mut self, on: bool) { self.wake_any_tab = on; }

    /// Hover includes the pane's tab and detach/dock controls, even when its
    /// quads are fully transparent; hit testing is never removed by fading.
    pub fn hover(&mut self, p: Option<[f32; 2]>, now: u32) -> bool {
        let hovered = p.is_some_and(|p| self.contains(p) || self.control_at(p) || self.close_at(p)
            || self.tabs.hits.iter().any(|(r, _)| p[0] >= r[0] as f32 && p[0] < r[2] as f32 && p[1] >= r[1] as f32 && p[1] < r[3] as f32));
        if hovered || self.hovered { self.activity(now); }
        self.hovered = hovered;
        self.pointer = p.filter(|_| hovered);
        hovered
    }

    /// PC inactivity: full opacity for the chosen delay, then a one-second
    /// linear fade. Wrapping arithmetic keeps the session clock's rollover safe.
    pub fn fade_alpha(&mut self, now: u32, seconds: u8, pc: bool, editing: bool) -> f32 {
        if !pc || seconds == 0 || editing || self.hovered || self.typing || self.drag.is_some() || self.history_held || self.held != 0 {
            self.activity(now);
            return 1.0;
        }
        let start = *self.last_activity.get_or_insert(now);
        let elapsed = now.wrapping_sub(start);
        let delay = u32::from(seconds) * 1000;
        1.0 - (elapsed.saturating_sub(delay) as f32 / 1000.0).min(1.0)
    }

    pub fn resize(&mut self, size: ChatSize, measure: impl Fn(&[u16]) -> i32) {
        self.resize_with(size, &measure);
    }

    fn resize_with(&mut self, size: ChatSize, measure: &dyn Fn(&[u16]) -> i32) {
        // A reattached ring may have been wrapped to a different pane width
        // even when this window's own size has not changed.
        let changed = self.size != size || self.text.width != size.wrap_width() - 30;
        for ring in std::iter::once(&mut self.text).chain(self.tabs.parked.iter_mut().flatten()) {
            if ring.width != size.wrap_width() - 30 {
                ring.rewrap(size.wrap_width(), &measure);
            }
        }
        if !changed { return; }
        self.size = size;
        self.sel = None;
        self.drag = None;
        self.told = None;
        self.set_scroll(self.scroll);
    }

    /// Chat Text Size (`settings::chat_text_size`): a new size wraps every
    /// line kept again, the box's and its parked tabs', with `measure` (the
    /// raster's widths at that size, `ui::TextScale`), as a new width does.
    pub fn set_text_size(&mut self, size: u8, measure: impl Fn(&[u16]) -> i32) {
        if self.text_size == size { return; }
        self.text_size = size;
        let width = self.size.wrap_width();
        for ring in std::iter::once(&mut self.text).chain(self.tabs.parked.iter_mut().flatten()) {
            ring.rewrap(width, &measure);
        }
        self.sel = None;
        self.drag = None;
        self.told = None;
        self.set_scroll(self.scroll);
    }

    /// The tabs as the settings have them now (each kind's tab, the names):
    /// a tab no kind goes to any more is not drawn, and shown, Main is.
    pub fn set_tabs(&mut self, routes: [u8; KINDS], names: [[char; TAB_NAME_MOST]; TABS]) {
        self.tabs.routes = routes.map(|r| if (r as usize) <= TABS { r } else { 0 });
        self.tabs.names = names;
        for t in 1..=TABS {
            // Keep an orphaned tab's history parked if its last route is removed.
            // Its saved detach preference can take effect again when rerouted.
            if !self.tabs.exists(t) { self.set_detached(t, false); }
            let name = self.tabs.name(t);
            let lfg = self.tabs.routes[Kind::Lfg.index()] as usize == t;
            if let Some(pane) = self.panes[t - 1].as_mut() {
                pane.pane_title = Some(name);
                pane.lfg_pane = lfg;
            }
        }
        if !self.tabs.exists(self.tabs.active) {
            self.show_tab(0);
        }
    }

    /// `LFG_HINT` kept the first line of LFG's tab: put there when the tab
    /// comes, and taken from the tab LFG leaves (moved or closed), which another
    /// kind may hold. It marks nothing unread and wakes nothing.
    pub fn lfg_hint(&mut self, now: u32, width: impl Fn(&[u16]) -> i32) {
        let t = self.tabs.routes[Kind::Lfg.index()] as usize;
        let from = std::mem::replace(&mut self.hinted, t);
        if from == t {
            return;
        }
        for (tab, on) in [(from, false), (t, true)] {
            if tab == 0 {
                continue;
            }
            if let Some(pane) = self.panes[tab - 1].as_mut() {
                pane.set_hint(on, now, &width);
            } else if tab == self.tabs.active {
                self.set_hint(on, now, &width);
            } else {
                self.tabs.parked[tab].get_or_insert_with(|| ChatText::new(self.size.wrap_width())).set_hint(on, now, &width);
            }
        }
    }

    /// The hint in the ring shown: its rows move, so a selection lets go and a
    /// scrolled view goes to the newest lines, as on a resize.
    fn set_hint(&mut self, on: bool, now: u32, width: &impl Fn(&[u16]) -> i32) {
        self.text.set_hint(on, now, width);
        self.sel = None;
        self.drag = None;
        self.told = None;
        self.set_scroll(self.scroll);
    }

    /// A line for the box (`add_text_linked`), into the tab its kind goes to;
    /// one not shown is marked unread.
    #[cfg(test)]
    pub fn add_line(&mut self, text: &str, c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink]) {
        self.add_line_named(text, c, now, width, links, None);
    }

    /// `add_line` with the line's speaker's name (`speaker`), a click on which
    /// opens a tell to it.
    #[cfg(test)]
    pub fn add_line_named(&mut self, text: &str, c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink], name: Option<(u16, u16)>) {
        self.add_line_as(text, text, c, now, width, links, name);
    }

    /// `add_line_named` for a line shown as `text` and told by `english`, the
    /// client's own before it was put in the player's language: its kind, and
    /// so its tab, is the English one's (`kind_of` reads English).
    #[allow(clippy::too_many_arguments)]
    pub fn add_line_as(&mut self, text: &str, english: &str, c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink], name: Option<(u16, u16)>) {
        let kind = kind_of(english, c);
        let t = self.tabs.routes[kind.index()] as usize;
        let wide: Vec<u16> = text.encode_utf16().collect();
        if t > 0 && let Some(pane) = self.panes[t - 1].as_mut() {
            if self.wake_on_message { pane.activity(now); }
            let at_end = pane.scroll == 1 && pane.bottom == pane.text.end();
            let seq = pane.text.seq;
            pane.text.add_channel(&wide, c, now, width, links, name, kind);
            if at_end && !pane.selecting() { pane.set_scroll(1); }
            else if pane.scroll == 1 { pane.arrived += (pane.text.seq - seq) as usize; }
        } else if t == self.tabs.active {
            if self.wake_on_message { self.activity(now); }
            let seq = self.text.seq;
            self.text.add_channel(&wide, c, now, width, links, name, kind);
            if self.scroll == 1 { self.arrived += (self.text.seq - seq) as usize; }
        } else {
            // a tab not shown is marked unread; only Any Tab wakes Main for
            // it (Heirloom petition 2953)
            if self.wake_on_message && self.wake_any_tab { self.activity(now); }
            let ring = self.tabs.parked[t].get_or_insert_with(|| ChatText::new(self.size.wrap_width()));
            ring.add_channel(&wide, c, now, width, links, name, kind);
            self.tabs.unread[t] = true;
            if kind == Kind::Tells && tell_to_player(english) {
                self.tabs.told[t] = true;
            }
        }
    }

    /// A line for the box the player is looking at, whatever tab its kind
    /// goes to: the pane holding the history (`cycle_history` took R2's hold
    /// there), else the tab shown. A held history the player has not scrolled
    /// back (only lines that came in since lie past its view) moves on to the
    /// newest lines and shows it; one scrolled back stays where it is. The
    /// chat mode's word, an answer to a key pressed with R2 held
    /// (`Play::group_changed`, Heirloom petition 4282: R2 Channel Switch did
    /// "nothing" with tabs on, its word sent to Say's tab, and under R2's
    /// held view out of sight until R2 was let go).
    #[cfg(test)]
    pub fn add_line_here(&mut self, text: &str, c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink], name: Option<(u16, u16)>) {
        self.add_line_here_as(text, text, c, now, width, links, name);
    }

    /// `add_line_here`, its kind `english`'s (`add_line_as`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_line_here_as(&mut self, text: &str, english: &str, c: [f32; 4], now: u32, width: impl Fn(&[u16]) -> i32, links: &[net::itemlink::ChatLink], name: Option<(u16, u16)>) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let here = self.history_mut();
        here.activity(now);
        let follow = here.scroll == 1 && here.rows_below() <= here.arrived;
        let seq = here.text.seq;
        here.text.add_channel(&wide, c, now, width, links, name, kind_of(english, c));
        if follow && !here.selecting() {
            here.set_scroll(1);
        } else if here.scroll == 1 {
            here.arrived += (here.text.seq - seq) as usize;
        }
    }

    /// `/clearrolls`: the rolls taken out of every tab and pane, with `older`
    /// only those that long ago (ms): how many. The view goes back to the
    /// newest lines where any went.
    pub fn clear_rolls(&mut self, older: Option<u32>, now: u32) -> usize {
        let mut n = 0;
        for (t, ring) in self.tabs.parked.iter_mut().enumerate() {
            if let Some(ring) = ring {
                n += ring.remove(Kind::Rolls, older, now);
                if ring.count() == 0 {
                    self.tabs.unread[t] = false;
                }
            }
        }
        for pane in self.panes.iter_mut().flatten() {
            n += pane.clear_rolls(older, now);
        }
        let here = self.text.remove(Kind::Rolls, older, now);
        if here > 0 {
            // what the last frame drew and what was picked in it are gone
            self.sel = None;
            self.drag = None;
            self.told = None;
            self.shown.clear();
            self.link_hits.clear();
            self.name_hits.clear();
            self.set_scroll(self.scroll);
        }
        n + here
    }

    /// The rows past the held history's view (0 on its newest lines).
    fn rows_below(&self) -> usize {
        let (mut n, mut i) = (0, self.bottom);
        while i != self.text.end() && n < LINES {
            n += 1;
            i = ChatText::next(i);
        }
        n
    }

    /// The tab shown (0 Main).
    pub fn tab(&self) -> usize {
        self.tabs.active
    }

    /// The lines tab `t` holds, as wrapped.
    #[cfg(test)]
    pub fn testing_lines(&self, t: usize) -> Vec<String> {
        let Some(ring) = (if t == self.tabs.active { Some(&self.text) } else { self.tabs.parked[t].as_ref() }) else { return Vec::new() };
        let (mut out, mut i) = (Vec::new(), ring.first());
        while i != ring.end() {
            out.push(ring.line(i).map_or_else(String::new, |l| String::from_utf16_lossy(&l.text).trim_end_matches('\0').to_string()));
            i = ChatText::next(i);
        }
        out
    }

    /// The tabs there and their names, Main first, and whether each has lines unread.
    pub fn tab_names(&self) -> Vec<(usize, String, bool)> {
        self.tabs.shown().into_iter().map(|t| (t, self.tabs.name(t), self.tabs.unread[t])).collect()
    }

    /// Shows tab `t` (one not there: nothing, false): its lines in the box, the
    /// selection and the walk let go, the history's view on its newest lines.
    pub fn show_tab(&mut self, t: usize) -> bool {
        if t > TABS || !self.tabs.exists(t) || (t > 0 && self.panes[t - 1].is_some()) {
            return false;
        }
        self.tabs.unread[t] = false;
        self.tabs.told[t] = false;
        if t == self.tabs.active {
            return true;
        }
        let into = self.tabs.parked[t].take().unwrap_or_else(|| ChatText::new(self.size.wrap_width()));
        let out = std::mem::replace(&mut self.text, into);
        self.tabs.parked[self.tabs.active] = Some(out);
        self.tabs.active = t;
        self.sel = None;
        self.drag = None;
        self.walk = None;
        self.told = None;
        self.shown.clear();
        self.link_hits.clear();
        if self.scroll == 1 {
            self.set_scroll(1);
        }
        true
    }

    /// Move, never copy, the tab's history between the main window and its pane.
    pub fn set_detached(&mut self, t: usize, detached: bool) -> bool {
        if !(1..=TABS).contains(&t) { return false; }
        if detached {
            if !self.tabs.exists(t) || self.panes[t - 1].is_some() { return false; }
            if self.tabs.active == t { self.show_tab(0); }
            let mut pane = WndChat::new();
            pane.size = self.size;
            pane.text = self.tabs.parked[t].take().unwrap_or_else(|| ChatText::new(self.size.wrap_width()));
            pane.pane_title = Some(self.tabs.name(t));
            pane.always = true;
            self.tabs.unread[t] = false;
            self.tabs.told[t] = false;
            self.panes[t - 1] = Some(Box::new(pane));
        } else {
            let Some(pane) = self.panes[t - 1].take() else { return false };
            self.tabs.parked[t] = Some(pane.text);
            if pane.history_held {
                if !self.show_tab(t) { self.show_tab(0); }
                self.hold_history();
            }
        }
        true
    }

    pub fn pane(&self, t: usize) -> Option<&WndChat> {
        self.panes.get(t.checked_sub(1)?)?.as_deref()
    }

    pub fn pane_mut(&mut self, t: usize) -> Option<&mut WndChat> {
        self.panes.get_mut(t.checked_sub(1)?)?.as_deref_mut()
    }

    fn history_pane(&self) -> Option<usize> {
        (1..=TABS).find(|&t| self.pane(t).is_some_and(|p| p.history_held))
    }

    pub fn history(&self) -> &Self {
        self.history_pane().and_then(|t| self.pane(t)).unwrap_or(self)
    }

    pub fn history_mut(&mut self) -> &mut Self {
        match self.history_pane() {
            Some(t) => self.panes[t - 1].as_deref_mut().unwrap(),
            None => self,
        }
    }

    /// Keyboard activation and the PC interface start on Main. A gamepad in
    /// the Controller interface holds the displayed tab so R2 can scroll it.
    pub fn begin_history(&mut self, main: bool) {
        self.end_history();
        if main { self.show_tab(0); }
        self.hold_history();
    }

    pub fn end_history(&mut self) {
        let pane = self.history_mut();
        if pane.history_held {
            pane.history_held = false;
            pane.held = 0;
            pane.set_scroll(0);
        }
    }

    fn hold_history(&mut self) {
        self.history_held = true;
        if self.scroll != 1 { self.set_scroll(1); }
    }

    /// Main comes first. Docked tabs share a window and keep their tab order.
    pub fn cycle_history(&mut self, x: impl Fn(usize, [f32; 2]) -> f32) {
        let current = self.history_pane().unwrap_or(self.tabs.active);
        let mut tabs = self.tabs.shown();
        let left = |t| {
            let (piece, pane) = self.pane(t).map_or((0, &*self), |p| (t, p));
            x(piece, pane.window.top_left().map(|v| v as f32))
        };
        tabs[1..].sort_by(|&a, &b| left(a).total_cmp(&left(b)));
        let next = tabs.iter().position(|&t| t == current).and_then(|i| tabs.get(i + 1)).copied().unwrap_or(0);
        if next == current { return; }
        self.end_history();
        if let Some(pane) = self.pane_mut(next) {
            pane.hold_history();
            pane.cues.push(11);
        } else {
            self.show_tab(next);
            self.hold_history();
            self.cues.push(11);
        }
    }

    pub fn control_at(&self, p: [f32; 2]) -> bool {
        self.control_hit.is_some_and(|r| p[0] >= r[0] as f32 && p[0] < r[2] as f32 && p[1] >= r[1] as f32 && p[1] < r[3] as f32)
    }

    /// Whether point `p` is on [Close LFG].
    pub fn close_at(&self, p: [f32; 2]) -> bool {
        self.close_hit.is_some_and(|r| p[0] >= r[0] as f32 && p[0] < r[2] as f32 && p[1] >= r[1] as f32 && p[1] < r[3] as f32)
    }

    /// A click at point `p` (as `contains` takes one): on a tab's name, that
    /// tab shown (sound 11).
    pub fn click_tab(&mut self, p: [f32; 2]) -> bool {
        let (x, y) = (p[0] as i32, p[1] as i32);
        let Some(&(_, t)) = self.tabs.hits.iter().find(|(r, _)| x >= r[0] && x < r[2] && y >= r[1] && y < r[3]) else { return false };
        self.show_tab(t);
        self.cues.push(11);
        true
    }

    /// The tabs' names over the box while it is open (with a tab besides Main):
    /// the one shown light yellow and underlined, one with lines unread green,
    /// the rest grey, each noted for a click (`click_tab`); one with someone's
    /// tell unread (`Tabs::told`) has a red dot in its top right corner
    /// besides (`draw_tell_dot`). A divider stands midway between two names
    /// (`tab_divider`), on the names' own backdrop.
    fn draw_tabs(&mut self, vui: &Vui, ui: &mut dyn crate::ui::Layout) {
        self.tabs.hits.clear();
        let shown: Vec<_> = self.tabs.shown().into_iter().filter(|&t| t == 0 || self.panes[t - 1].is_none()).collect();
        if shown.len() < 2 || !(self.fixed() || self.scroll == 1) || !(self.window.is_open() || self.window.is_opening()) {
            return;
        }
        let h = vui.font_height(ui);
        let tl = self.window.top_left();
        // The chat uses frame set 3, painted from logical top-left + 10: the
        // PC strip meets it; Controller keeps its tabs as they were.
        let (mut x, y) = if self.pc_tabs { (tl[0] + 14, tl[1] + 13 - h) } else { (tl[0] + 25, tl[1] - h + 2) };
        let mut names: Vec<_> = shown.iter().map(|&t| crate::ui::wide(&self.tabs.name(t))).collect();
        let mut widths: Vec<i32> = names.iter().map(|n| vui.string_width(ui, n)).collect();
        let room = self.window.bottom_right()[0] - x;
        // a language's names as they are drawn, so that a cut one is a piece
        // of the translation; its short ones where the whole do not fit
        let _keep = lang::on().then(|| {
            let short = tab_room(&widths, room).1 != i32::MAX;
            for n in &mut names {
                let name = String::from_utf16_lossy(n);
                let cut = short.then(|| lang::exact(&format!("{name} (tab)"))).flatten();
                *n = crate::ui::wide(&cut.unwrap_or_else(|| lang::text(&name).into_owned()));
            }
            let keep = lang::keep();
            widths = names.iter().map(|n| vui.string_width(ui, n)).collect();
            keep
        });
        let (gap, most) = tab_room(&widths, room);
        for ((t, mut name), mut w) in shown.into_iter().zip(names).zip(widths) {
            if w > most {
                // letters alone: three dots would take the room of two
                while w > most && name.len() > 1 {
                    name.pop();
                    w = vui.string_width(ui, &name);
                }
            }
            let color = if t == self.tabs.active {
                [1.0, 1.0, 0.6, 1.0]
            } else if self.tabs.unread[t] {
                [0.45, 1.0, 0.45, 1.0]
            } else {
                [0.7, 0.7, 0.7, 1.0]
            };
            // from where the last one's ends, so the divider has it all round
            let first = self.tabs.hits.is_empty();
            let left = if first { x - 4 } else { x + 4 - gap };
            let tab_rect = [[left, y - 1], [x + w + 4, y - 1], [x + w + 4, y + h - 3], [left, y + h - 3]];
            if self.opacity == 75 {
                ui.fill_fan([0.0, 0.0, 0.0, 0.5], tab_rect);
            } else {
                ui.fill_blended([0.0, 0.0, 0.0, self.opacity as f32 / 100.0], tab_rect);
            }
            if !first {
                let [l, r] = tab_divider(x, gap);
                ui.fill_fan(TAB_DIVIDER, [[l, y + 2], [r, y + 2], [r, y + h - 5], [l, y + h - 5]]);
            }
            vui.draw_string_ex(ui, &name, x, y, color, true);
            if t == self.tabs.active {
                ui.fill_fan(color, [[x, y + h - 5], [x + w, y + h - 5], [x + w, y + h - 4], [x, y + h - 4]]);
            }
            if self.tabs.told[t] {
                // inside the tab's top right corner: its rim on the tab's top
                // and right edges, a pixel of black between them and the red
                let d = tell_dot_size(h);
                draw_tell_dot(ui, x + w + 3 - d, y, d);
            }
            self.tabs.hits.push(([x - 4, y - 1, x + w + 4, y + h - 3], t));
            x += w + gap;
        }
    }

    /// PC pane control, in its own header above the window.
    pub fn draw_pane_control(&mut self, vui: &Vui, ui: &mut dyn crate::ui::Layout, pc: bool) {
        self.control_hit = None;
        self.close_hit = None;
        if !pc || !(self.window.is_open() || self.window.is_opening()) { return; }
        let label = if let Some(title) = &self.pane_title {
            format!("{title}  [Dock]")
        } else if self.tabs.active > 0 {
            "[Detach tab]".to_string()
        } else { return };
        let text = crate::ui::wide(&label);
        let w = vui.string_width(ui, &text);
        let h = vui.font_height(ui);
        let tl = self.window.top_left();
        // A detached pane has no tab strip; the main window's action sits
        // above its tabs so both remain separately clickable.
        let x = tl[0] + 14;
        let tab_y = tl[1] + 13 - h;
        let y = if self.pane_title.is_some() { tab_y } else { tab_y - h + 2 };
        ui.fill_fan([0.0, 0.0, 0.0, self.opacity as f32 / 100.0], [[x-4,y-1],[x+w+4,y-1],[x+w+4,y+h-3],[x-4,y+h-3]]);
        let color = [1.0, 1.0, 0.6, 1.0];
        vui.draw_string_ex(ui, &text, x, y, color, true);
        if self.pane_title.is_some() && self.history_held {
            ui.fill_fan(color, [[x, y+h-5], [x+w, y+h-5], [x+w, y+h-4], [x, y+h-4]]);
        }
        self.control_hit = Some([x-4,y-1,x+w+4,y+h-3]);
        let lfg = if self.pane_title.is_some() { self.lfg_pane } else { self.tabs.routes[Kind::Lfg.index()] as usize == self.tabs.active };
        if lfg {
            let x = x + w + 14;
            // shorter in a narrow box, never past its edge while one fits
            let room = self.window.bottom_right()[0] - 8 - x;
            let mut labels = ["[Close LFG]", "[Close]", "[X]"].map(crate::ui::wide).into_iter();
            let mut text = labels.next().unwrap();
            for shorter in labels {
                if vui.string_width(ui, &text) <= room { break; }
                text = shorter;
            }
            let w = vui.string_width(ui, &text);
            ui.fill_fan([0.0, 0.0, 0.0, self.opacity as f32 / 100.0], [[x-4,y-1],[x+w+4,y-1],[x+w+4,y+h-3],[x-4,y+h-3]]);
            vui.draw_string_ex(ui, &text, x, y, color, true);
            self.close_hit = Some([x-4,y-1,x+w+4,y+h-3]);
        }
    }

    /// The number of fresh rows visible, or all configured rows while fixed.
    fn count_lines(&self) -> i32 {
        if self.fixed() {
            return self.size.rows;
        }
        let mut n = 0;
        let mut i = self.text.first();
        while i != self.text.end() {
            if self.text.line(i).is_some_and(|l| l.kind == 1 || self.scroll == 1) {
                n += 1;
            }
            i = ChatText::next(i);
        }
        n.min(self.size.rows)
    }

    /// The inline editor occupies the last row inside the frame.
    pub fn input_rect(&self, vui: &Vui, ui: &dyn Raster) -> [i32; 4] {
        let x = self.window.top_left()[0] + 20;
        let y = self.window.row_center(vui, ui, self.size.rows)[1] - self.row_height / 2;
        [x, y, x + self.size.width - 42, y + self.row_height]
    }

    fn full_height(&self) -> i32 {
        85 + (self.size.rows + i32::from(self.typing) - 5) * self.row_height
    }

    /// Whether the box shows every configured row outside the scroll view.
    fn fixed(&self) -> bool {
        self.mode != 0 || self.always || self.typing || (self.history_held && self.scroll == 0)
    }

    /// The controller's scroll view keeps its original indicator. In PC mode
    /// there is nothing to scroll until wrapped history exceeds the rows.
    fn scroll_indicator(&self, pc: bool) -> bool {
        self.scroll == 1 && (!pc || self.text.count() > self.size.rows as usize)
    }

    /// `SetScroll`: 1 opens the view on the last five lines, 0 ends it. (A
    /// selection, the client's, keeps the view it was made in until it is cleared.)
    pub fn set_scroll(&mut self, on: i32) {
        // the walk through the links is the hold's: opened or let go, none lit
        self.walk = None;
        if self.sel.is_some() && self.scroll == 1 {
            return;
        }
        self.scroll = on;
        if on == 1 {
            self.target = self.full_height();
            self.height = self.target;
            self.top = self.text.end();
            self.bottom = self.top;
            for _ in 0..self.size.rows {
                if self.top == self.text.first() {
                    break;
                }
                self.top = ChatText::prev(self.top);
            }
        } else {
            self.bottom = 0;
            self.held = 0;
            self.wheel = 0.0;
        }
        self.arrived = 0;
    }

    /// `ScrollDown`: a line later, unless at the end.
    fn scroll_down(&mut self) {
        if self.scroll == 1 && self.bottom != self.text.end() {
            self.cues.push(11);
            self.bottom = ChatText::next(self.bottom);
            self.top = ChatText::next(self.top);
            self.following = self.bottom == self.text.end();
        } else {
            self.cues.push(9);
        }
    }

    /// `ScrollUp`: a line earlier, unless at the first.
    fn scroll_up(&mut self) {
        if self.top != self.text.first() {
            self.cues.push(11);
            self.top = ChatText::prev(self.top);
            self.bottom = ChatText::prev(self.bottom);
            self.following = false;
        } else {
            self.cues.push(9);
        }
    }

    pub fn page_history(&mut self, older: bool) {
        self.held = 0;
        if older && self.scroll != 1 { self.set_scroll(1); }
        let before = self.bottom;
        let cues = self.cues.len();
        for _ in 0..self.size.rows {
            if older { self.scroll_up(); }
            else { self.scroll_down(); }
        }
        self.cues.truncate(cues);
        self.cues.push(if self.bottom == before { 9 } else { 11 });
    }

    /// A held key repeats while it moves the view. Its first blocked step
    /// rings the boundary bell and ends the repeat until the next press.
    fn scroll_key_step(&mut self, key: i32) {
        let before = self.bottom;
        if matches!(key, 19 | 138) {
            self.scroll_up();
        } else {
            self.scroll_down();
        }
        if self.bottom == before {
            self.held = 0;
        }
    }

    /// `OnKeyDown`: up and down scroll, and repeat while held. False for a
    /// key it passes up to the game window (only L3, 146).
    pub fn key_down(&mut self, key: i32) -> bool {
        self.held = 0;
        match key {
            19 | 138 | 20 | 139 => {
                if matches!(key, 19 | 138) && self.scroll != 1 { self.set_scroll(1); }
                self.held = key;
                self.repeat = 0.45;
                self.scroll_key_step(key);
            }
            146 => return false,
            _ => {}
        }
        true
    }

    /// `OnKeyUp`: the held key let go. False for a key it passes up to the
    /// game window (all but the scroll keys).
    pub fn key_up(&mut self, key: i32) -> bool {
        if key == self.held {
            self.held = 0;
        }
        if matches!(key, 19 | 20 | 138 | 139) {
            return true;
        }
        self.held = 0;
        false
    }

    /// `OnDrawSelf`, scrolling aside: the box eases to its height at 200
    /// pixels a second (`dt` seconds since the last frame).
    pub fn draw(&mut self, vui: &Vui, ui: &mut dyn crate::ui::Layout, now: u32, dt: f32) {
        self.text.age(now);
        self.down_gap += dt;
        // a held scroll key repeats every 1/20 s after the first 0.45 s
        if matches!(self.held, 19 | 20 | 138 | 139) {
            self.repeat -= dt;
            if self.repeat <= 0.0 {
                self.repeat = 0.05;
                self.scroll_key_step(self.held);
            }
        }
        if self.mode != 0 {
            crate::ui::chat_strip(vui, ui, [200, 331], [442, 118]);
        }
        self.follow();
        let it = if self.scroll == 1 { self.bottom } else { self.text.end() };
        self.lines = if self.scroll == 1 { self.size.rows } else { self.count_lines() };
        let h = vui.font_height(ui);
        self.row_height = h - 4;
        if self.fixed() {
            self.target = self.full_height();
            self.height = self.target;
            self.window.open(true);
        } else if self.lines == 0 {
            self.target = -((h - 4) * 2);
            self.window.close(false);
        } else {
            self.target = (h - 4) * self.lines;
            self.window.open(false);
        }
        self.size.init_window(&mut self.window, vui, ui, self.typing, self.height);
        if self.window.is_open() || self.window.is_opening() || self.window.is_closing() {
            self.window.draw_with_panel_opacity(vui, ui, self.opacity as f32 / 100.0);
        }
        self.shown.clear();
        self.link_hits.clear();
        self.name_hits.clear();
        let vision = crate::accessibility::current();
        let mut row = (self.lines - 1).max(0);
        let mut i = ChatText::prev(it);
        // the lines are what was said: never translated, nor measured so
        let keep = lang::keep();
        let stop = ChatText::prev(self.text.first());
        while i != stop && row >= 0 {
            if let Some(l) = self.text.line(i)
                && !l.text.is_empty()
                && l.text[0] != 0
                && (self.scroll == 1 || (self.scroll == 0 && l.kind == 1) || self.fixed())
            {
                let channel = l.channel.unwrap_or(Kind::System);
                let color = vision.color(crate::accessibility::channel(channel)).unwrap_or(l.color);
                let (text, seq, name) = (l.text.clone(), l.seq, l.name);
                let links = if self.show_links { l.links.clone() } else { Vec::new() };
                let (mid, step) = (self.window.row_center(vui, ui, row)[1], h - 4);
                // Use the margin, never insert a prefix into copied or clickable text.
                let tags = vision.cue(crate::accessibility::Cue::Chat);
                // The rightmost 13 pixels of the original frame can fall
                // outside 4:3. ChatText reserves 30 pixels after the wrap.
                let right = self.window.size[0] - 40;
                if vision.contrast || tags {
                    let x = self.window.top_left()[0];
                    let left = if vision.contrast { 23 } else { right };
                    let top = mid - step/2;
                    vui.fill_rectangle(ui, [[x+left, top], [x+right+17, top+step]], [0.0,0.0,0.0,1.0]);
                }
                if tags {
                    self.window.text_box(vui, ui, &[channel.marker()], right, row, 17, 1, [1.0;4], 8 | 2);
                }
                if links.is_empty() {
                    self.window.text_box(vui, ui, &text, 25, row, self.window.size[0] - 45, 1, color, 0);
                } else {
                    self.draw_linked_row(vui, ui, &text, &links, row, color, [mid - step / 2, mid - step / 2 + step]);
                }
                if self.click_names
                    && let Some((a, n)) = name
                {
                    self.note_name(vui, ui, &text, a as usize, n as usize, [mid - step / 2, mid - step / 2 + step]);
                }
                self.shown.push(Shown { seq, top: mid - step / 2, bottom: mid - step / 2 + step });
                row -= 1;
            }
            i = ChatText::prev(i);
        }
        drop(keep);
        self.draw_tabs(vui, ui);
        self.drag_on(dt);
        self.tell_copy();
        self.bar = None;
        if self.scroll_indicator(crate::settings::pc_mode()) {
            let n = self.text.count();
            let rows = self.size.rows as usize;
            let t = if n > rows { self.text.index(self.top) as f32 / (n - rows) as f32 } else { 0.0 };
            let tl = self.window.top_left();
            let at = [tl[0] + 10, tl[1] + 10];
            // where it went is the box's own to grab (`bar_press`), not a window's
            self.bar = self.window.draw_vscroll_bar(vui, ui, at, self.window.bottom_right()[1] - tl[1] - 40, t);
        }
        let step = (dt * 200.0) as i32;
        if self.height < self.target {
            self.height = (self.height + step).min(self.target);
        } else if self.target < self.height {
            self.height = (self.height - step).max(self.target);
        }
    }

    /// A selection made on the newest lines goes on with them once the drag is
    /// done, so a player who copied and went back to playing misses nothing said;
    /// one scrolled back stays where it is.
    fn follow(&mut self) {
        if self.sel.is_some() && self.drag.is_none() && self.scroll == 1 && self.following {
            let cues = self.cues.len();
            while self.bottom != self.text.end() {
                self.scroll_down();
            }
            self.cues.truncate(cues);
        }
    }

    /// The row drawn at point `p` of the box (as `contains` takes one).
    fn row_at(&self, p: [f32; 2]) -> Option<u64> {
        if !self.contains(p) {
            return None;
        }
        self.shown.iter().find(|r| p[1] >= r.top as f32 && p[1] < r.bottom as f32).map(|r| r.seq)
    }

    /// The left button down at point `p` (window pixels `at`): the box's when it
    /// is on a line.
    pub fn press(&mut self, p: [f32; 2], at: (f64, f64)) -> bool {
        let Some(from) = self.row_at(p) else { return false };
        self.drag = Some(Drag { from, press: at, had: self.sel.is_some(), moved: false, at: p, owed: 0.0, p0: p });
        true
    }

    /// A press of the box's is down.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The pointer moved: past the slop a press selects, its line first, and the
    /// box holds still on the lines there are from then on (a fresh line's fade
    /// would take the row away from under the pointer).
    pub fn moved(&mut self, p: [f32; 2], at: (f64, f64)) {
        let Some(d) = self.drag.as_mut() else { return };
        d.at = p;
        if !d.moved && ((at.0 - d.press.0).powi(2) + (at.1 - d.press.1).powi(2)).sqrt() > crate::mouse::SLOP {
            d.moved = true;
            let from = d.from;
            let scrolled = self.scroll == 1;
            self.sel = Some((from, from));
            if !scrolled {
                self.set_scroll(1);
            }
            self.following = self.bottom == self.text.end();
        }
    }

    /// Each frame, a drag: the selection comes to the row under the pointer; past
    /// the rows it steps on through the history, the faster the farther out
    /// (silently, where a key's steps tick).
    fn drag_on(&mut self, dt: f32) {
        let Some(mut d) = self.drag.filter(|d| d.moved) else { return };
        let (Some(&bottom), Some(&top)) = (self.shown.first(), self.shown.last()) else { return };
        let y = d.at[1];
        let (above, below) = (top.top as f32 - y, y - bottom.bottom as f32);
        let head = if above > 0.0 || below > 0.0 {
            d.owed += (8.0 + above.max(below)).min(200.0) * dt;
            let cues = self.cues.len();
            while d.owed >= 1.0 {
                d.owed -= 1.0;
                if above > 0.0 {
                    self.scroll_up();
                } else {
                    self.scroll_down();
                }
            }
            self.cues.truncate(cues);
            if above > 0.0 { top.seq } else { bottom.seq }
        } else {
            d.owed = 0.0;
            self.shown.iter().find(|r| y >= r.top as f32 && y < r.bottom as f32).map_or(d.from, |r| r.seq)
        };
        self.drag = Some(d);
        if let Some(s) = self.sel.as_mut() {
            s.1 = head;
        }
    }

    /// The left button down at point `p` on the scroll bar the box drew: its
    /// knob taken (the history goes where the pointer holds it), or a press on
    /// the track above or below it pages the history as its keys do. True when
    /// the bar's.
    pub fn bar_press(&mut self, p: [f32; 2]) -> bool {
        let Some(bar) = self.bar.filter(|_| self.window.is_open() && self.scroll == 1) else { return false };
        match crate::scrollbar::zone(&bar, p, crate::scrollbar::SLOP) {
            Some(crate::scrollbar::Zone::Knob) => {
                self.bar_grip = Some(crate::scrollbar::grip_at(&bar, p[1]));
                true
            }
            Some(crate::scrollbar::Zone::Above) => {
                self.page_history(true);
                true
            }
            Some(crate::scrollbar::Zone::Below) => {
                self.page_history(false);
                true
            }
            None => false,
        }
    }

    /// A grab of the knob is on.
    pub fn bar_dragging(&self) -> bool {
        self.bar_grip.is_some()
    }

    /// The pointer at `p` with the knob held: the history's view at the place
    /// the knob would be.
    pub fn bar_moved(&mut self, p: [f32; 2]) -> bool {
        let (Some(grip), Some(bar)) = (self.bar_grip, self.bar) else { return false };
        let n = self.text.count();
        let rows = self.size.rows as usize;
        if n <= rows || self.scroll != 1 {
            return true;
        }
        let want = (crate::scrollbar::t_at(&bar, grip, p[1]) * (n - rows) as f32).round() as usize;
        let cues = self.cues.len();
        loop {
            let at = self.text.index(self.top);
            if at > want && self.top != self.text.first() {
                self.scroll_up();
            } else if at < want && self.bottom != self.text.end() {
                self.scroll_down();
            } else {
                break;
            }
        }
        self.cues.truncate(cues);
        true
    }

    /// The knob let go (or the pointer gone): at the newest line the view is
    /// live again, as the wheel's last notch down leaves it.
    pub fn bar_release(&mut self) -> bool {
        if self.bar_grip.take().is_none() {
            return false;
        }
        self.wheel = 0.0;
        if self.bottom == self.text.end() && !self.selecting() {
            self.set_scroll(0);
        }
        true
    }

    /// The left button let go.
    pub fn release(&mut self, scrolling: bool) -> Let {
        let Some(d) = self.drag.take() else { return Let::NotHeld };
        if d.moved {
            return Let::Done;
        }
        if d.had {
            self.clear_selection(scrolling);
            return Let::Done;
        }
        if let Some((id, name)) = self.link_at(d.p0) {
            return Let::Link(id, name);
        }
        if let Some(name) = self.name_at(d.p0) {
            return Let::Name(name);
        }
        Let::Click(d.press.0, d.press.1)
    }

    /// The press dropped where its release may never come (the pointer gone from
    /// the window, the keys gone to another): what it selected stays.
    pub fn let_go(&mut self) {
        self.drag = None;
    }

    /// Whether a selection is up or being made.
    pub fn selecting(&self) -> bool {
        self.sel.is_some() || self.drag.is_some()
    }

    /// The selection gone, and the view it held with it (`scrolling`: R2's holds
    /// on).
    pub fn clear_selection(&mut self, scrolling: bool) {
        self.drag = None;
        if self.sel.take().is_some() && !scrolling {
            self.set_scroll(0);
        }
    }

    /// The wheel's `lines` (up positive) with the history in view and the pointer
    /// on the box, or a drag on, or the history held (`held`: R2 or C, mode 33,
    /// wherever the pointer is: the petition 1463's "mouse scrolling up and down
    /// on the chat log when holding the chat expand button"): a line a notch
    /// through the history. False when it is not the box's.
    pub fn wheel(&mut self, p: [f32; 2], lines: f32, held: bool) -> bool {
        if !held && (self.scroll != 1 || !(self.contains(p) || self.drag.is_some())) {
            return false;
        }
        self.scroll_wheel(lines);
        true
    }

    /// Mouse history does not require holding the controller's scroll mode.
    pub fn pc_wheel(&mut self, p: [f32; 2], lines: f32) -> bool {
        if !self.contains(p) { return false; }
        self.scroll_wheel(lines);
        true
    }

    fn scroll_wheel(&mut self, lines: f32) {
        if !lines.is_finite() { return; }
        self.wheel += lines;
        if self.scroll != 1 {
            if self.text.count() <= self.size.rows as usize {
                self.wheel = 0.0;
                return;
            }
            self.wheel = self.wheel.max(0.0);
            if self.wheel < 1.0 { return; }
            self.set_scroll(1);
        }
        let cues = self.cues.len();
        let mut steps = self.wheel.abs() as usize;
        if self.wheel < 0.0 && steps > 0 {
            // a notch of a spin down (another within half a second) passes the
            // rows that came in since the last, so each notch is a row nearer
            // the newest however busy the channel; the first notch after a
            // read is one row, as ever
            if self.down_gap <= 0.5 { steps += self.arrived; }
            self.down_gap = 0.0;
        }
        if steps > 0 || self.wheel > 0.0 { self.arrived = 0; }
        let steps = steps.min(self.text.count());
        for _ in 0..steps {
            if self.wheel > 0.0 {
                self.scroll_up();
            } else {
                self.scroll_down();
            }
        }
        self.wheel = self.wheel.fract();
        self.cues.truncate(cues);
        if lines < 0.0 && self.bottom == self.text.end() && !self.selecting() {
            self.set_scroll(0);
        }
    }

    /// What the Copy key would take: the lines selected, in order, or the newest.
    fn copy_now(&self) -> Option<String> {
        match self.sel {
            Some((a, b)) => Some(self.text.rows(a.min(b), a.max(b))).filter(|s| !s.is_empty()),
            None => self.text.newest(),
        }
    }

    /// `FOR_COPY` kept up, the text made again only when it has changed; and its
    /// sound, when it has been taken.
    fn tell_copy(&mut self) {
        let now = (self.text.seq, self.sel);
        let text = (self.told != Some(now)).then(|| self.copy_now());
        self.told = Some(now);
        let copied = FOR_COPY.with_borrow_mut(|c| {
            c.drawn = Some(crate::clipboard::screen_time());
            if let Some(text) = text {
                c.text = text;
            }
            std::mem::take(&mut c.copied)
        });
        if copied {
            self.cues.push(11);
        }
    }

    /// The rows selected as the last frame drew them, top and bottom.
    fn selected(&self) -> Vec<(i32, i32)> {
        let Some((a, b)) = self.sel else { return Vec::new() };
        self.shown.iter().filter(|r| (a.min(b)..=a.max(b)).contains(&r.seq)).map(|r| (r.top, r.bottom)).collect()
    }

    /// The highlight, over the game's own drawing (the client's), where the rows
    /// were laid: the text's column across.
    pub fn draw_selection(&self, ui: &mut dyn crate::ui::Layout) {
        let x0 = self.window.top_left()[0] + 22;
        let x1 = self.window.top_left()[0] + self.window.size[0] - 20;
        for (top, bottom) in self.selected() {
            ui.fill_blended(SELECTED, [[x0, top], [x1, top], [x1, bottom], [x0, bottom]]);
        }
        // and the link the history's walk has lit (`itemlink`)
        for h in self.link_hits.iter().filter(|h| Some(h.inst) == self.walk) {
            let [a, b, c, d] = h.rect;
            ui.fill_blended(crate::itemlink::LIT, [[a - 2, b], [c + 2, b], [c + 2, d], [a - 2, d]]);
        }
        // and the speaker's name under the pointer, a click's tell (`speaker`)
        if self.drag.is_none_or(|d| !d.moved)
            && let Some(h) = self.pointer.and_then(|p| self.name_hit(p))
        {
            let [a, b, c, d] = h.rect;
            ui.fill_blended(NAME_LIT, [[a - 2, b], [c + 2, b], [c + 2, d], [a - 2, d]]);
        }
    }

    /// A speaker's name on a row (`speaker`): where it was drawn noted
    /// (`name_hits`), as `draw_linked_row` notes a link's. The row's text
    /// starts 25 in; `y` is the row's top and bottom.
    fn note_name(&mut self, vui: &Vui, ui: &mut dyn Raster, text: &[u16], a: usize, n: usize, y: [i32; 2]) {
        let Some(run) = text.get(a..a + n) else { return };
        let x0 = self.window.top_left()[0] + 25 + self.window.text_width(vui, ui, &text[..a]);
        let w = self.window.text_width(vui, ui, run);
        self.name_hits.push(NameHit { rect: [x0, y[0], x0 + w, y[1]], name: String::from_utf16_lossy(run) });
    }

    fn name_hit(&self, p: [f32; 2]) -> Option<&NameHit> {
        if !self.click_names {
            return None;
        }
        self.name_hits.iter().find(|h| p[0] >= h.rect[0] as f32 && p[0] < h.rect[2] as f32 && p[1] >= h.rect[1] as f32 && p[1] < h.rect[3] as f32)
    }

    /// The speaker's name drawn at point `p` (as `contains` takes one), with
    /// names clickable (`click_names`).
    pub fn name_at(&self, p: [f32; 2]) -> Option<String> {
        self.name_hit(p).map(|h| h.name.clone())
    }

    /// A row with item links (`itemlink`): its runs drawn one after another as
    /// `DrawTextInternal` draws its runs, each link's in the links' purple, and
    /// each link's place noted (`link_hits`). `y` is the row's top and bottom.
    fn draw_linked_row(&mut self, vui: &Vui, ui: &mut dyn Raster, text: &[u16], links: &[RowLink], row: i32, color: [f32; 4], y: [i32; 2]) {
        let x0 = self.window.top_left()[0];
        let (mut x, mut at) = (25, 0usize);
        for l in links {
            let a = (l.start as usize).min(text.len());
            let b = (a + l.len as usize).min(text.len());
            if a < at || a >= b {
                continue;
            }
            if a > at {
                let run = &text[at..a];
                self.window.text(vui, ui, run, x, row, color, 0);
                x += self.window.text_width(vui, ui, run);
            }
            let run = &text[a..b];
            let vision = crate::accessibility::current();
            let link_color = if vision.contrast { [1.0, 1.0, 0.55, 1.0] } else { crate::itemlink::COLOR };
            self.window.text(vui, ui, run, x, row, link_color, 0);
            let w = self.window.text_width(vui, ui, run);
            if vision.cue(crate::accessibility::Cue::Chat) {
                vui.fill_rectangle(ui, [[x0+x,y[1]-1], [x0+x+w,y[1]]], link_color);
            }
            self.link_hits.push(LinkHit { rect: [x0 + x, y[0], x0 + x + w, y[1]], id: l.id, inst: l.inst });
            x += w;
            at = b;
        }
        if at < text.len() {
            self.window.text(vui, ui, &text[at..], x, row, color, 0);
        }
    }

    /// The middle of the `k`th newest item link the last frame drew (0 the
    /// newest; as `contains` takes a point): what a headless run's `linkclick`
    /// clicks.
    pub fn newest_link_at(&self, k: usize) -> Option<[f32; 2]> {
        let mut insts: Vec<u64> = self.link_hits.iter().map(|h| h.inst).collect();
        insts.sort_unstable_by(|a, b| b.cmp(a));
        insts.dedup();
        let inst = *insts.get(k)?;
        let h = self.link_hits.iter().find(|h| h.inst == inst)?;
        Some([(h.rect[0] + h.rect[2]) as f32 / 2.0, (h.rect[1] + h.rect[3]) as f32 / 2.0])
    }

    /// The item link drawn at point `p` (as `contains` takes one): its id and its
    /// name, its parts on other rows joined.
    pub fn link_at(&self, p: [f32; 2]) -> Option<(u32, String)> {
        let h = self.link_hits.iter().find(|h| p[0] >= h.rect[0] as f32 && p[0] < h.rect[2] as f32 && p[1] >= h.rect[1] as f32 && p[1] < h.rect[3] as f32)?;
        Some((h.id, self.link_name(h.inst)))
    }

    /// Link `inst`'s name: its parts on every row that holds it, in order (a
    /// continuation row's own space left out).
    fn link_name(&self, inst: u64) -> String {
        let mut out = Vec::new();
        let mut i = self.text.first();
        while i != self.text.end() {
            if let Some(l) = self.text.line(i) {
                for k in l.links.iter().filter(|k| k.inst == inst) {
                    let a = (k.start as usize).min(l.text.len());
                    let b = (a + k.len as usize).min(l.text.len());
                    out.extend_from_slice(&l.text[a..b]);
                }
            }
            i = ChatText::next(i);
        }
        plain(&out)
    }

    /// The links in the history, oldest first: each one's number, id, and the
    /// line it starts on.
    fn walk_list(&self) -> Vec<(u64, u32, u64)> {
        let mut out: Vec<(u64, u32, u64)> = Vec::new();
        let mut i = self.text.first();
        while i != self.text.end() {
            if let Some(l) = self.text.line(i).filter(|l| l.drawn()) {
                for k in &l.links {
                    if !out.iter().any(|o| o.0 == k.inst) {
                        out.push((k.inst, k.id, l.seq));
                    }
                }
            }
            i = ChatText::next(i);
        }
        out
    }

    /// With the history held (mode 33) and links shown: left, the next link up
    /// the history lit (from none, the newest), the view moved to hold it. False
    /// (sound 9) at the oldest, or with none.
    pub fn walk_older(&mut self) -> bool {
        if self.history_held && self.scroll != 1 { self.set_scroll(1); }
        let list = self.walk_list();
        if self.scroll != 1 || !self.show_links || list.is_empty() {
            self.cues.push(9);
            return false;
        }
        let to = match list.iter().position(|o| Some(o.0) == self.walk) {
            None => list.len() - 1,
            Some(0) => {
                self.cues.push(9);
                return false;
            }
            Some(k) => k - 1,
        };
        self.walk_to(list[to].0, list[to].2);
        true
    }

    /// Right: the next link down lit; past the newest none, and the view back on
    /// the newest lines. False with none lit.
    pub fn walk_newer(&mut self) -> bool {
        let list = self.walk_list();
        let Some(k) = list.iter().position(|o| Some(o.0) == self.walk) else {
            self.walk = None;
            return false;
        };
        if k + 1 < list.len() {
            self.walk_to(list[k + 1].0, list[k + 1].2);
        } else {
            self.walk = None;
            let cues = self.cues.len();
            while self.bottom != self.text.end() {
                self.scroll_down();
            }
            self.cues.truncate(cues);
            self.cues.push(11);
        }
        true
    }

    /// Link `inst` lit, the view moved to hold line `seq`, sound 11.
    fn walk_to(&mut self, inst: u64, seq: u64) {
        self.walk = Some(inst);
        let cues = self.cues.len();
        while self.top != self.text.first() && self.text.line(self.top).is_some_and(|l| l.seq > seq) {
            self.scroll_up();
        }
        while self.bottom != self.text.end() && self.text.line(ChatText::prev(self.bottom)).is_some_and(|l| l.seq < seq) {
            self.scroll_down();
        }
        self.cues.truncate(cues);
        self.cues.push(11);
    }

    /// A link is lit by the history's walk.
    pub fn walking(&self) -> bool {
        self.walk.is_some()
    }

    /// The link the walk has lit: its id and its name.
    pub fn walked(&self) -> Option<(u32, String)> {
        let inst = self.walk?;
        let id = self.walk_list().into_iter().find(|o| o.0 == inst)?.1;
        Some((id, self.link_name(inst)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ticket 1951: each line's kind as the server words and colours it.
    #[test]
    fn a_lines_kind_is_read_off_its_words_and_colour() {
        let rgb = |r: u8, g: u8, b: u8| [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        let white = [1.0; 4];
        for (text, color, want) in [
            ("Ann tells you, 'hi'", rgb(255, 127, 255), Kind::Tells),
            ("You told Ann, 'hi'", rgb(255, 127, 255), Kind::Tells),
            ("Ann tells you: hi", rgb(255, 127, 255), Kind::Tells),
            ("You tell Ann: hi", rgb(255, 127, 255), Kind::Tells),
            ("Ann whispers, 'psst'", rgb(255, 127, 255), Kind::Tells),
            ("Ann tells the group: pull", rgb(128, 128, 255), Kind::Group),
            ("Ann tells the raid: pull", rgb(255, 140, 0), Kind::Raid),
            ("[L] Ann tells the raid: Bob whispers, 'pull'", rgb(255, 200, 40), Kind::Raid),
            ("[H] Ann tells the raid: hold", rgb(255, 170, 110), Kind::Raid),
            ("**** tells the raid: ready", rgb(255, 140, 0), Kind::Raid),
            ("Ann: the guild's line", rgb(64, 255, 204), Kind::Guild),
            ("Ann tells the guild: hi", rgb(64, 255, 204), Kind::Guild),
            ("Powerbrick shouts: yrs?", rgb(63, 255, 63), Kind::Shouts),
            ("Ann rolls 42 (1 to 100).", rgb(255, 215, 64), Kind::Rolls),
            ("Ann rolls 42 (1 to 100).", rgb(255, 140, 0), Kind::Rolls),
            ("You receive 1200 XP.", white, Kind::Experience),
            ("Your death left an experience debt of 50 (50 owed in all).", white, Kind::Experience),
            ("You have looted a Rusty Sword.", white, Kind::Loot),
            ("Gnoll Guard's Lava Breath hits you for 300 (resisted).", white, Kind::Combat),
            ("You have slain a gnoll.", rgb(255, 140, 40), Kind::Combat),
            ("Ann: hello there", white, Kind::Say),
            ("Warden Holt: Well done.", white, Kind::Say),
            ("The DPS meter is on.", white, Kind::System),
            ("Tell Failed", [1.0, 0.25, 0.25, 1.0], Kind::System),
        ] {
            assert_eq!(kind_of(text, color), want, "{text:?}");
        }
        // the controls: a say quoting a shout is a say; a tell's words in
        // another colour are still a tell
        assert_eq!(kind_of("Bob: Ann shouts: hi", white), Kind::Say);
        assert_eq!(kind_of("Bob: Ann tells the raid: hi", white), Kind::Say);
        assert_eq!(kind_of("Bob tells the group: Ann tells the raid: hi", rgb(128, 128, 255)), Kind::Group);
        assert_eq!(kind_of("Ann tells you, 'hi'", white), Kind::Tells);
        assert_eq!(kind_of("Ann tells you: hi", white), Kind::Tells);
        assert_eq!(kind_of("[GM] Ann tells you: hi", white), Kind::Tells);
        assert_eq!(kind_of("You tell Ann: hi", white), Kind::Tells);
        // and the same words said, or in a line of no speaker, are no tell
        assert_eq!(kind_of("Bob: Ann tells you: hi", white), Kind::Say);
        assert_eq!(kind_of("Bob: you tell Ann: hi", white), Kind::Say);
        assert_eq!(kind_of("Bob tells the group: Ann tells you: hi", rgb(128, 128, 255)), Kind::Group);
        assert_eq!(kind_of("You tell the captain your name.", white), Kind::System);
        // petitions 2271 and 5262: a say (or a quick chat's line said) with
        // a combat, loot or experience word in it is a say; the controls:
        // the same words in a line of no speaker are what they were
        for say in ["Jibrish: mez resisted, it hits hard", "Jibrish: loot is yours", "Jibrish: 20 xp a kill", "Jibrish: you roll first"] {
            assert_eq!(kind_of(say, white), Kind::Say, "{say:?}");
        }
        assert_eq!(kind_of("Your Mesmerize was resisted.", white), Kind::Combat);
        assert_eq!(kind_of("You have looted a Rusty Sword.", white), Kind::Loot);
        assert_eq!(kind_of("You roll 12 (1 to 100).", white), Kind::Rolls);
    }

    /// LFG (jibrish, 2026-12-25): by default its own tab, the fourth, named LFG,
    /// with its hint the first line, once, and read; the channel's lines go
    /// there and a line that quotes one does not. Closed, the tab is gone, and
    /// opened again it still starts with the hint. The control: LFG in Main has
    /// neither.
    #[test]
    fn lfg_has_its_own_tab_and_hint() {
        let w = |s: &[u16]| s.len() as i32 * 8;
        let rows = |t: &ChatText| {
            let (mut out, mut i) = (Vec::new(), t.first());
            while i != t.end() {
                out.push(plain(&t.line(i).unwrap().text));
                i = ChatText::next(i);
            }
            out
        };
        assert_eq!(kind_of("Ann tells LFG: tank for Guk?", LFG_COLOR), Kind::Lfg);
        assert_eq!(kind_of("[GM] v.Ann tells LFG: hi", LFG_COLOR), Kind::Lfg);
        assert_eq!(kind_of("Bob: Ann tells LFG: hi", [1.0; 4]), Kind::Say, "a say quoting it");
        assert_eq!(kind_of("Bob shouts: Ann tells LFG: hi", [63.0 / 255.0, 1.0, 63.0 / 255.0, 1.0]), Kind::Shouts, "a shout quoting it");
        assert_eq!(speaker("Ann tells LFG: hi", LFG_COLOR), Some((0, 3)), "a click on the name opens a tell");
        assert!(Channel::command("/L") == Some(Channel::Lfg) && Channel::command("/lfg").is_none(), "/lfg stays the group search's");
        assert_eq!(ROUTES[Kind::Lfg.index()], LFG_TAB);
        let names = [['\0'; TAB_NAME_MOST]; TABS];
        let mut c = WndChat::new();
        c.set_tabs(ROUTES, names);
        for _ in 0..3 {
            c.lfg_hint(0, w);
        }
        assert_eq!(c.tab_names(), vec![(0, "Main".to_string(), false), (4, "LFG".to_string(), false)]);
        c.add_line("Ann tells LFG: tank for Guk?", LFG_COLOR, 0, w, &[]);
        assert!(rows(&c.text).is_empty(), "nothing of it in Main");
        assert!(c.tab_names()[1].2, "a line marks it unread");
        assert!(c.show_tab(4));
        assert_eq!(rows(&c.text), ["use /L or /l to type here", "Ann tells LFG: tank for Guk?"]);
        let mut closed = ROUTES;
        closed[Kind::Lfg.index()] = LFG_CLOSED;
        c.set_tabs(closed, names);
        c.lfg_hint(0, w);
        assert_eq!((c.tab(), c.tab_names().len()), (0, 1), "closed: Main alone");
        c.set_tabs(ROUTES, names);
        c.lfg_hint(0, w);
        assert!(c.show_tab(4));
        assert_eq!(rows(&c.text), ["use /L or /l to type here", "Ann tells LFG: tank for Guk?"], "first again, and once");
        // moved through the other tabs, as its row in Options moves it: the
        // hint goes with it and stays in none it passed
        for t in [1, 2, 3, 4, 2] {
            let mut r = ROUTES;
            r[Kind::Lfg.index()] = t;
            r[Kind::Tells.index()] = 1;
            r[Kind::Loot.index()] = 4;
            c.set_tabs(r, names);
            c.lfg_hint(0, w);
        }
        for (t, want) in [(1, 0), (2, 1), (4, 0)] {
            assert!(c.show_tab(t));
            assert_eq!(rows(&c.text).iter().filter(|l| *l == LFG_HINT).count(), want, "tab {t}");
        }
        let mut main = WndChat::new();
        main.set_tabs([0; KINDS], names);
        main.lfg_hint(0, w);
        assert!(rows(&main.text).is_empty());
    }

    /// The tabs' names in the room there is: whole and 14 apart while they fit,
    /// then side by side, then the long ones alone cut, never past the room.
    #[test]
    fn tab_names_share_the_room() {
        assert_eq!(tab_room(&[40, 40, 60], 200), (14, i32::MAX));
        assert_eq!(tab_room(&[40, 40, 60], 180), (8, i32::MAX));
        let widths = [41, 42, 67, 64, 35];
        for room in 120..320 {
            let (gap, most) = tab_room(&widths, room);
            let total: i32 = widths.iter().map(|&w| w.min(most)).sum::<i32>() + gap * 4;
            assert!(total <= room - 6, "{room}: {total}");
        }
        let (_, most) = tab_room(&widths, 260);
        assert!((42..64).contains(&most), "the short names whole, the long ones cut: {most}");
    }

    /// A divider is clear of both names and of the last one's red dot, at
    /// either gap.
    #[test]
    fn tab_dividers_are_clear_of_the_names() {
        for gap in [8, 14] {
            let [l, r] = tab_divider(100, gap);
            assert!(l >= 100 - gap + 4 && r <= 100 - 3 && r - l == 1, "{gap}: {l}-{r}");
        }
    }

    /// [Close LFG] stands beside the pane control on LFG's tab in the PC
    /// interface alone, and apart from it; another tab has none.
    #[test]
    fn close_lfg_is_on_its_tab_alone() {
        let vui = crate::pointer::testing::vui();
        let mut r = crate::pointer::testing::NullRaster;
        let mut routes = ROUTES;
        routes[Kind::Tells.index()] = 1;
        let mut c = WndChat::new();
        c.always = true;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        let mut at = |c: &mut WndChat, pc: bool| {
            c.draw(&vui, &mut r, 0, 1.0);
            c.draw_pane_control(&vui, &mut r, pc);
            c.close_hit
        };
        assert!(at(&mut c, true).is_none(), "Main");
        c.show_tab(1);
        assert!(at(&mut c, true).is_none(), "Tells");
        c.show_tab(4);
        assert!(at(&mut c, false).is_none(), "the Controller interface");
        let hit = at(&mut c, true).expect("LFG's tab");
        let p = [hit[0] as f32 + 2.0, hit[1] as f32 + 2.0];
        assert!(c.close_at(p) && !c.control_at(p));
        assert!(c.hover(Some(p), 0), "the pointer on it keeps the box from fading");
        c.hover(None, 0);
        assert!(c.set_detached(4, true));
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        assert!(at(c.pane_mut(4).unwrap(), true).is_some(), "its detached pane");
    }

    /// Text without spaces fills its rows, and no row starts with what ends a
    /// phrase; a line with spaces alone (the control, and Korean) breaks at
    /// its last one as the game does. Nothing is lost.
    #[test]
    fn chinese_breaks_between_its_letters() {
        let rows = |line: &str| {
            let mut t = ChatText::new(30 + 100);
            t.add_text(&crate::ui::wide(line), [1.0; 4], 0, |s| s.len() as i32 * 10);
            (0..t.count()).map(|i| String::from_utf16_lossy(&t.line(i).unwrap().text)).collect::<Vec<_>>()
        };
        let line = "Wei: \u{4f60}\u{597d}\u{8c01}\u{60f3}\u{4e00}\u{3002}\u{8d77}\u{53bb}";
        assert_eq!(rows(line), ["Wei: \u{4f60}\u{597d}\u{8c01}\u{60f3}", " \u{4e00}\u{3002}\u{8d77}\u{53bb}"]);
        assert_eq!(rows("Bob: hello there you"), ["Bob:", " hello", " there you"]);
        assert_eq!(rows("Min: \u{c548}\u{b155}\u{d558}\u{c138}\u{c694}\u{c548}\u{b155}"), ["Min:", " \u{c548}\u{b155}\u{d558}\u{c138}\u{c694}\u{c548}\u{b155}"]);
    }

    /// Ticket 1951: a kind sent to a tab goes there and not to Main; the tab
    /// is drawn (with Main) only while some kind goes to it, is named by its
    /// first kind until named, marks lines unread until shown, and shown,
    /// holds its lines while Main is shown again. The control: every kind
    /// Main's, every line in the box, no tabs.
    #[test]
    fn a_kind_sent_to_a_tab_goes_there_alone() {
        let w = |s: &[u16]| s.len() as i32 * 8;
        let rows = |t: &ChatText| {
            let (mut out, mut i) = (Vec::new(), t.first());
            while i != t.end() {
                out.push(plain(&t.line(i).unwrap().text));
                i = ChatText::next(i);
            }
            out
        };
        let tell = [1.0, 127.0 / 255.0, 1.0, 1.0];
        let mut c = WndChat::new();
        c.add_line("Ann: hello", [1.0; 4], 0, w, &[]);
        c.add_line("Ann tells you, 'psst'", tell, 0, w, &[]);
        assert_eq!(rows(&c.text), ["Ann: hello", "Ann tells you, 'psst'"], "the control: all Main's");
        assert_eq!(c.tab_names().len(), 1, "no tabs");
        let mut routes = [0u8; KINDS];
        routes[Kind::Tells.index()] = 2;
        routes[Kind::Loot.index()] = 2;
        let mut names = [['\0'; TAB_NAME_MOST]; TABS];
        c.set_tabs(routes, names);
        c.add_line("Ann tells you, 'again'", tell, 0, w, &[]);
        c.add_line("You have looted a Rusty Sword.", [1.0; 4], 0, w, &[]);
        c.add_line("Bob: hi", [1.0; 4], 0, w, &[]);
        assert_eq!(rows(&c.text), ["Ann: hello", "Ann tells you, 'psst'", "Bob: hi"], "Main keeps no tell from now");
        assert_eq!(c.tab_names(), vec![(0, "Main".to_string(), false), (2, "Tells".to_string(), true)]);
        assert!(!c.show_tab(1), "tab 1 has no kind: not there");
        assert!(c.show_tab(2));
        assert_eq!(rows(&c.text), ["Ann tells you, 'again'", "You have looted a Rusty Sword."]);
        assert_eq!(c.tab_names()[1].2, false, "read");
        c.add_line("Cid: yo", [1.0; 4], 0, w, &[]);
        assert!(c.tab_names()[0].2, "Main unread");
        names[1] = tab_name("Whispers and loot");
        c.set_tabs(routes, names);
        assert_eq!(c.tab_names()[1].1, "Whispers", "named, eight characters");
        assert!(c.show_tab(0));
        assert_eq!(rows(&c.text).last().map(String::as_str), Some("Cid: yo"));
        // the tab given up while shown: Main is shown
        assert!(c.show_tab(2));
        c.set_tabs([0; KINDS], names);
        assert_eq!(c.tab(), 0);
        assert_eq!(c.tab_names().len(), 1);
    }

    /// Heirloom petition 4282: the chat mode's word (R2 Channel Switch's
    /// answer) goes to the box the player is looking at, whatever tab its kind
    /// goes to, and a held history on its newest lines moves on to show it;
    /// one scrolled back stays put. A detached pane holding the history gets
    /// it. The control: routed as any other line, "Chat Mode: Say." (a say to
    /// `kind_of`) went to Say's tab, and under the held view a line for the tab
    /// shown stayed out of sight.
    #[test]
    fn the_chat_modes_word_shows_in_the_box_looked_at() {
        let last = |t: &ChatText| plain(&t.line(ChatText::prev(t.end())).unwrap().text);
        let tell = [1.0, 127.0 / 255.0, 1.0, 1.0];
        let mut c = WndChat::new();
        let mut routes = [0u8; KINDS];
        routes[Kind::Tells.index()] = 1;
        routes[Kind::Say.index()] = 2;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        assert_eq!(kind_of("Chat Mode: Shout.", [1.0; 4]), Kind::Say, "the word reads as a say");
        for k in 0..8 {
            c.add_line(&format!("Ann tells you, 'line {k}'"), tell, 0, width, &[]);
        }
        assert!(c.show_tab(1));
        // a pad in the Controller interface: R2 holds the tab shown
        c.begin_history(false);
        assert_eq!((c.tab(), c.scroll), (1, 1));
        // the control: routed
        c.add_line("Chat Mode: Say.", [1.0; 4], 0, width, &[]);
        assert!(c.tabs.unread[2], "routed to Say's tab");
        c.add_line("Bob tells you, 'meanwhile'", tell, 0, width, &[]);
        assert_ne!(c.bottom, c.text.end(), "a line for the tab shown stays under the held view");
        // for the box looked at: in the tab shown, the view on the newest lines
        c.add_line_here("Chat Mode: Shout.", [1.0; 4], 0, width, &[], None);
        assert_eq!(last(&c.text), "Chat Mode: Shout.");
        assert_eq!((c.bottom == c.text.end(), c.arrived), (true, 0), "shown under R2's hold");
        assert_eq!(c.tabs.parked[2].as_ref().map(|t| t.count()), Some(1), "Say's tab has the control's line alone");
        // scrolled back two rows: the view stays, the word below it
        for _ in 0..2 {
            c.key_down(138);
            c.key_up(138);
        }
        let bottom = c.bottom;
        c.add_line_here("Chat Mode: Guild.", [1.0; 4], 0, width, &[], None);
        assert_eq!(last(&c.text), "Chat Mode: Guild.");
        assert_eq!((c.bottom, c.arrived), (bottom, 1), "scrolled back: left where it is");
        c.end_history();
        // not held: the tab shown's line as it comes
        c.add_line_here("Chat Mode: Say.", [1.0; 4], 0, width, &[], None);
        assert_eq!((c.tab(), last(&c.text)), (1, "Chat Mode: Say.".to_string()));
        // a detached pane holding the history
        assert!(c.show_tab(0));
        assert!(c.set_detached(1, true));
        c.pane_mut(1).unwrap().hold_history();
        c.add_line_here("Chat Mode: Shout.", [1.0; 4], 0, width, &[], None);
        let pane = c.pane(1).unwrap();
        assert_eq!((last(&pane.text), pane.bottom == pane.text.end()), ("Chat Mode: Shout.".to_string(), true));
        assert_eq!(c.text.count(), 0, "not Main's");
    }

    /// What `solid` drew: each quad's colour and corners (the red dot's).
    struct Solids(Vec<([f32; 4], [[f32; 2]; 4])>);

    impl crate::ui::Layout for Solids {
        fn solid(&mut self, _: i32, c: [f32; 4], q: [[f32; 2]; 4]) {
            self.0.push((c, q));
        }
    }
    impl Raster for Solids {
        fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
        fn string_width(&self, s: &[u16]) -> i32 {
            s.len() as i32 * 8
        }
        fn point_size(&self) -> i32 {
            21
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 640, 448]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    /// A tell to the player into a tab not shown puts a red dot in that tab's
    /// top right corner, a pixel of black between it and the tab's edges,
    /// besides the green its unread lines give it; the
    /// player's own tell, the server's AFK answer to it and another kind's
    /// line give none. The tab shown (a click, `/tab`'s `show_tab`, a detach)
    /// puts it out, and a tell into the tab shown lights none. With tells sent
    /// to Main, Main's tab gets it. The control: no tabs, no dot.
    #[test]
    fn a_tell_to_the_player_lights_its_tabs_red_dot_until_shown() {
        let tell = [1.0, 127.0 / 255.0, 1.0, 1.0];
        let dots = |c: &mut WndChat| {
            for _ in 0..3 {
                frame(c, 0.1);
            }
            let mut r = Solids(Vec::new());
            c.draw(&vui(), &mut r, 0, 0.1);
            r.0.into_iter().filter(|(col, _)| *col == TELL_DOT || *col == TELL_DOT_RIM).collect::<Vec<_>>()
        };
        // the left, right, top and bottom of the quads in colour `col`
        let span = |quads: &[([f32; 4], [[f32; 2]; 4])], col: [f32; 4]| {
            let ps: Vec<[f32; 2]> = quads.iter().filter(|(c, _)| *c == col).flat_map(|(_, q)| *q).collect();
            let low = |i: usize| ps.iter().map(|p| p[i]).fold(f32::MAX, f32::min);
            let high = |i: usize| ps.iter().map(|p| p[i]).fold(f32::MIN, f32::max);
            [low(0), high(0), low(1), high(1)]
        };
        // the red a pixel in from the tab's top and right edges, the rim on
        // them (the strip between black), all of it inside the tab
        let in_corner = |quads: &[([f32; 4], [[f32; 2]; 4])], tab: [i32; 4]| {
            let ([l, r, t, _], [rl, rr, rt, rb]) = (span(quads, TELL_DOT), span(quads, TELL_DOT_RIM));
            assert_eq!([r, t], [tab[2] as f32 - 1.0, tab[1] as f32 + 1.0], "the red a pixel in from the right and top of {tab:?}");
            assert_eq!([rr, rt], [tab[2] as f32, tab[1] as f32], "the rim on those edges");
            assert!(rl >= tab[0] as f32 && rb <= tab[3] as f32, "the rim inside the tab: {rl}..{rr}, {rt}..{rb} of {tab:?}");
            assert_eq!(r - l, tell_dot_size(21) as f32, "6 across at the game's font");
        };
        let mut c = WndChat::new();
        c.always = true;
        c.add_line("Ann tells you, 'psst'", tell, 0, width, &[]);
        assert!(dots(&mut c).is_empty(), "the control: no tabs, no dot");

        let mut routes = [0u8; KINDS];
        routes[Kind::Tells.index()] = 1;
        routes[Kind::Combat.index()] = 2;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        c.add_line("You told Ann, 'hi'", tell, 0, width, &[]);
        c.add_line("You tell Ann: hi", tell, 0, width, &[]);
        c.add_line("Automated reply: Ann has flagged themselves AFK.", tell, 0, width, &[]);
        c.add_line("You hit a rat for 4 damage.", [1.0; 4], 0, width, &[]);
        assert!(c.tabs.unread[1] && c.tabs.unread[2], "both tabs green");
        assert_eq!(c.tabs.told, [false; TABS + 1], "the player's own lines and a hit: no dot");
        assert!(dots(&mut c).is_empty());

        c.add_line("Bob tells you, 'invite me'", tell, 0, width, &[]);
        c.add_line("Cid whispers, 'over here'", tell, 0, width, &[]);
        assert_eq!(c.tabs.told, [false, true, false, false, false], "Tells' tab alone");
        let dot = dots(&mut c);
        assert_eq!(dot.len(), 6, "one dot: an octagon's three quads over its rim's three");
        let tab = c.tabs.hits.iter().find(|(_, t)| *t == 1).unwrap().0;
        in_corner(&dot, tab);

        // a click on the tab: shown, its dot out
        assert!(c.click_tab([(tab[0] + 1) as f32, (tab[1] + 1) as f32]));
        assert_eq!(c.tab(), 1);
        assert!(!c.tabs.told[1]);
        assert!(dots(&mut c).is_empty(), "out once shown");
        c.add_line("Bob tells you, 'thanks'", tell, 0, width, &[]);
        assert!(!c.tabs.told[1], "a tell into the tab shown: no dot");

        // `/tab` shows a tab by `show_tab`: the same
        assert!(c.show_tab(0));
        c.add_line("Bob tells you: one more", tell, 0, width, &[]);
        assert!(c.tabs.told[1]);
        assert!(c.show_tab(1) && !c.tabs.told[1], "/tab puts it out");

        // a detached tab is shown in its own pane: its dot out
        assert!(c.show_tab(0));
        c.add_line("Bob tells you, 'still there?'", tell, 0, width, &[]);
        assert!(c.set_detached(1, true));
        assert!(!c.tabs.told[1], "detached: out");
        assert!(c.set_detached(1, false));
        assert!(!c.tabs.told[1], "docked again: still out");

        // tells sent to Main while another tab is shown: Main's dot
        routes[Kind::Tells.index()] = 0;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        assert!(c.show_tab(2));
        c.add_line("Dee tells you, 'hey'", tell, 0, width, &[]);
        assert_eq!(c.tabs.told, [true, false, false, false, false]);
        let dot = dots(&mut c);
        let main = c.tabs.hits.iter().find(|(_, t)| *t == 0).unwrap().0;
        assert_eq!(dot.len(), 6);
        in_corner(&dot, main);
        assert!(c.show_tab(0) && !c.tabs.told[0]);
    }

    /// `/clearrolls` (Slagbreath petition 6833): the rolls go from the box,
    /// a tab not shown and a pane, all or by age; the other lines stay.
    #[test]
    fn clearing_rolls_leaves_the_other_lines() {
        let width = |s: &[u16]| s.len() as i32 * 8;
        let gold = [1.0, 215.0 / 255.0, 64.0 / 255.0, 1.0];
        let held = |t: &ChatText| t.rows(0, u64::MAX).lines().map(str::to_string).collect::<Vec<_>>();
        let min = 60_000;
        let fill = |c: &mut WndChat| {
            c.add_line("Ann rolls 12 (0 to 100).", gold, 0, width, &[]);
            c.add_line("Ann: grats", [1.0; 4], min, width, &[]);
            c.add_line("Bob rolls Need on Long Sword of Testing the Wrap of a Line, all of it: 97.", gold, 6 * min, width, &[]);
            c.add_line("Bob: ty", [1.0; 4], 7 * min, width, &[]);
        };
        let mut c = WndChat::new();
        fill(&mut c);
        c.set_scroll(1);
        c.scroll_up();
        let view = (c.top, c.bottom);
        assert_eq!(c.clear_rolls(Some(30 * min), 8 * min), 0);
        assert_eq!((c.top, c.bottom), view, "none that old: the view stays");
        assert_eq!(c.clear_rolls(Some(5 * min), 8 * min), 1, "only the one over five minutes old");
        assert_eq!(c.bottom, c.text.end());
        let rows = held(&c.text);
        assert!(rows.len() > 3 && rows[0] == "Ann: grats" && rows[1].starts_with("Bob rolls"), "{rows:?}");
        assert_eq!(c.clear_rolls(None, 8 * min), 1, "every row of a wrapped roll, counted once");
        assert_eq!(held(&c.text), ["Ann: grats", "Bob: ty"]);
        assert_eq!(c.text.messages.len(), 2, "gone from what a new width wraps again");
        c.add_line("Cat: hi", [1.0; 4], 9 * min, width, &[]);
        assert_eq!(held(&c.text), ["Ann: grats", "Bob: ty", "Cat: hi"]);

        // a tab of their own, not shown, then detached
        let mut routes = [0; KINDS];
        routes[Kind::Rolls.index()] = 1;
        for detached in [false, true] {
            let mut c = WndChat::new();
            c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
            c.set_detached(1, detached);
            fill(&mut c);
            assert_eq!(c.clear_rolls(None, 8 * min), 2);
            assert!(!c.tabs.unread[1], "nothing left to read");
            assert_eq!(held(&c.text), ["Ann: grats", "Bob: ty"]);
            let ring = if detached { &c.pane(1).unwrap().text } else { c.tabs.parked[1].as_ref().unwrap() };
            assert_eq!((ring.count(), ring.messages.len()), (0, 0));
        }

        // a ring that has gone round
        let mut c = WndChat::new();
        for i in 0..LINES as u32 + 50 {
            if i % 2 == 0 { c.add_line("Ann rolls 5 (0 to 100).", gold, i, width, &[]) } else { c.add_line("Bob: hi", [1.0; 4], i, width, &[]) }
        }
        assert_eq!(c.clear_rolls(None, 2000), 500);
        assert_eq!(held(&c.text), vec!["Bob: hi"; 500]);
    }

    #[test]
    fn clearrolls_takes_minutes() {
        assert_eq!(rolls_older(" "), Some(None));
        assert_eq!(rolls_older("5"), Some(Some(300_000)));
        for bad in ["0", "-1", "all", "5 min", "99999999999"] {
            assert_eq!(rolls_older(bad), None, "{bad}");
        }
        // its answers are not rolls themselves
        for said in ["Cleared 2 rolls.", "Cleared 1 roll.", "There was nothing to clear.", "Type /clearrolls to clear every roll from chat, or /clearrolls 5 for those over 5 minutes old."] {
            assert_eq!(kind_of(said, [1.0; 4]), Kind::System, "{said}");
        }
    }

    #[test]
    fn raid_chat_follows_its_own_route() {
        let mut routes = [0; KINDS];
        routes[Kind::Raid.index()] = 1;
        routes[Kind::Group.index()] = 2;
        routes[Kind::System.index()] = 3;
        let mut c = WndChat::new();
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        let lines = [
            ("Ann tells the raid: pull", [1.0, 140.0 / 255.0, 0.0, 1.0], 1),
            ("Ann tells the group: wait", [0.5, 0.5, 1.0, 1.0], 2),
            ("The DPS meter is on.", [1.0; 4], 3),
        ];
        for (text, color, _) in lines {
            c.add_line(text, color, 0, |s| s.len() as i32 * 8, &[]);
        }
        assert_eq!(c.text.count(), 0, "each line is routed out of Main");
        for (text, _, tab) in lines {
            assert!(c.show_tab(tab));
            assert_eq!(c.text.count(), 1);
            assert_eq!(plain(&c.text.line(c.text.first()).unwrap().text), text);
        }
    }

    #[test]
    fn detached_tabs_keep_routing_history_and_independent_scroll() {
        let mut c = WndChat::new();
        let mut routes = [0; KINDS];
        routes[Kind::Tells.index()] = 1;
        routes[Kind::Combat.index()] = 2;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        assert!(c.show_tab(1));
        c.text.add_text(&crate::ui::wide("old tell"), [1.0; 4], 0, width);
        assert!(c.set_detached(1, true));
        assert!(c.set_detached(2, true));
        assert_eq!(c.tab(), 0);
        for i in 0..10 {
            c.pane_mut(1).unwrap().text.add_text(&crate::ui::wide(&format!("line {i}")), [1.0; 4], 0, width);
        }
        c.pane_mut(1).unwrap().set_scroll(1);
        c.pane_mut(1).unwrap().scroll_up();
        let before = c.pane(1).unwrap().bottom;
        assert_eq!(c.pane(2).unwrap().scroll, 0);
        // A new routed tell leaves the earlier history view in place.
        c.add_line("Someone tells you, 'hello'", [1.0, 0.5, 1.0, 1.0], 0, width, &[]);
        assert_eq!(c.pane(1).unwrap().bottom, before);
        assert_eq!(c.pane(1).unwrap().text.count(), 12);
        assert_eq!(c.pane(2).unwrap().text.count(), 0);
        c.pane_mut(1).unwrap().resize(ChatSize { width: 300, rows: 6 }, width);
        assert_eq!(c.pane(1).unwrap().size.width, 300);
        assert!(c.set_detached(1, false));
        assert!(c.show_tab(1));
        c.resize(ChatSize::ORIGINAL, width);
        assert_eq!(c.text.width, ChatSize::ORIGINAL.wrap_width() - 30, "reattached history fits Main");
        assert!(c.text.count() >= 11, "the original history was moved back");
        assert!(c.pane(2).is_some(), "the other pane stays open");
    }

    #[test]
    fn detached_tab_draws_control_and_link_then_rejoins_after_rerouting() {
        let (v, mut r) = (vui(), Rows);
        let mut c = WndChat::new();
        c.always = true;
        let mut routes = [0; KINDS];
        routes[Kind::Tells.index()] = 1;
        let names = [['\0'; TAB_NAME_MOST]; TABS];
        c.set_tabs(routes, names);
        for i in 0..ChatSize::ORIGINAL.rows {
            c.add_line(&format!("Ann tells you, 'line {i}'"), [1.0; 4], 0, width, &[]);
        }
        let line = "Ann tells you, 'Rusty Sword'";
        let at = line.find("Rusty").unwrap();
        c.add_line(line, [1.0; 4], 0, width, &[link(at, 11, 42)]);
        assert!(c.show_tab(1));
        c.draw(&v, &mut r, 0, 0.1);
        c.draw_pane_control(&v, &mut r, true);
        let control = c.control_hit.unwrap();
        assert!(c.control_at([(control[0] + 1) as f32, (control[1] + 1) as f32]));
        assert!(c.set_detached(1, true));
        let pane = c.pane_mut(1).unwrap();
        pane.draw(&v, &mut r, 0, 0.1);
        pane.draw_pane_control(&v, &mut r, true);
        let dock = pane.control_hit.unwrap();
        assert!(pane.control_at([(dock[0] + 1) as f32, (dock[1] + 1) as f32]));
        let link_point = pane.newest_link_at(0).expect("link drawn in detached pane");
        assert_eq!(pane.link_at(link_point).unwrap().0, 42);
        assert!(pane.pc_wheel(link_point, 1.0));
        assert_eq!(pane.scroll, 1, "the pane takes the wheel without controller scroll mode");
        assert_eq!(pane.text.index(pane.bottom), ChatSize::ORIGINAL.rows as usize);
        assert!(pane.pc_wheel(link_point, -1.0));
        assert_eq!(pane.scroll, 0, "the detached pane goes live at the bottom");
        // Removing the last route parks the same history. Restoring it can
        // detach the same tab again, as the persisted preference requests.
        c.set_tabs([0; KINDS], names);
        assert!(c.pane(1).is_none());
        c.set_tabs(routes, names);
        assert!(c.set_detached(1, true));
        let pane = c.pane_mut(1).unwrap();
        pane.draw(&v, &mut r, 0, 0.1);
        assert_eq!(pane.link_at(pane.newest_link_at(0).unwrap()).unwrap().0, 42);
        assert!(c.set_detached(1, false));
        assert!(c.show_tab(1));
        c.draw(&v, &mut r, 0, 0.1);
        assert_eq!(c.link_at(c.newest_link_at(0).unwrap()).unwrap().0, 42);
    }

    /// A shout is someone else's "<name> shouts: <text>" in the shout's
    /// colour, as the reference server's 0x0A7B carries it (the capture's own line); the
    /// controls: the same words white, a say quoting " shouts: ", the
    /// player's own shout, and another colour are not.
    #[test]
    fn a_shout_is_someone_elses_line_in_the_shouts_colour() {
        let green = [63.0 / 255.0, 1.0, 63.0 / 255.0, 1.0];
        assert!(is_shout("Powerbrick shouts: yrs?", green, "Gnolie"), "the capture's shout");
        assert!(is_shout("Lord Bob shouts: run", green, "Gnolie"), "a name of two words");
        assert!(!is_shout("Powerbrick shouts: yrs?", [1.0; 4], "Gnolie"), "white: not a shout");
        assert!(!is_shout("Bob: Gnolie shouts: too much", green, "Gnolie"), "a say quoting a shout");
        assert!(!is_shout("Gnolie shouts: lfg", green, "Gnolie"), "the player's own");
        assert!(!is_shout("gnolie shouts: lfg", green, "Gnolie"), "the player's own, any case");
        assert!(!is_shout("Powerbrick says: yrs?", green, "Gnolie"), "no shout in it");
        assert!(!is_shout(" shouts: nameless", green, "Gnolie"), "no name");
        assert!(!is_shout("Powerbrick shouts: yrs?", [64.0 / 255.0, 1.0, 63.0 / 255.0, 1.0], "Gnolie"), "a colour a step off");
    }

    #[test]
    fn holding_a_scroll_key_rings_once_at_each_end_of_history() {
        let mut c = WndChat::new();
        for i in 0..8 {
            c.text.add_text(&crate::ui::wide(&format!("line {i}")), [1.0; 4], 0, width);
        }
        c.hold_history();
        let v = vui();
        let hold = |c: &mut WndChat| {
            for frame in 1..=40 {
                c.draw(&v, &mut Rows, frame * 50, 0.05);
            }
        };
        hold(&mut c);
        assert!(c.cues.is_empty(), "opening history alone is quiet");
        for key in [138, 139] {
            c.key_down(key);
            hold(&mut c);
            assert_eq!(c.cues, [11, 11, 11, 9], "one tick per line and one bell at the boundary, key {key}");
            c.key_up(key);
            c.cues.clear();
            c.key_down(key);
            hold(&mut c);
            assert_eq!(c.cues, [9], "a fresh press at the boundary gives feedback once");
            c.key_up(key);
            c.cues.clear();
        }
    }

    /// The history holds the last 1,000 lines, and R2's scroll goes back
    /// through all of them a line a step, sounding 9 at the oldest. The
    /// game's ring of 32 kept 31 (F3 2026-10-21: "at least 1000 lines").
    #[test]
    fn the_history_keeps_a_thousand_lines() {
        let mut c = WndChat::new();
        let width = |s: &[u16]| s.len() as i32 * 8;
        for k in 0..1500 {
            c.text.add_text(&crate::ui::wide(&format!("line {k}")), [1.0; 4], 0, width);
        }
        assert_eq!(c.text.count(), 1000);
        assert_eq!(c.text.line(c.text.first()).unwrap().text, crate::ui::wide("line 500"));
        assert_eq!(c.text.line(ChatText::prev(c.text.end())).unwrap().text, crate::ui::wide("line 1499"));
        // the scroll opens on the last five, and steps back to the first
        c.set_scroll(1);
        let mut steps = 0;
        while c.top != c.text.first() {
            c.scroll_up();
            steps += 1;
            assert!(steps <= 1000, "the scroll never reached the first line");
        }
        assert_eq!(steps, 995);
        assert_eq!(c.text.index(c.top), 0);
        c.cues.clear();
        c.scroll_up();
        assert_eq!(c.cues, vec![9], "the oldest line: the end's sound");
        // and back down to the newest
        let mut down = 0;
        while c.bottom != c.text.end() {
            c.scroll_down();
            down += 1;
        }
        assert_eq!(down, 995);
    }

    /// A window that fixes the chat box (the merchant, the bank, a trade)
    /// shows the world under it: the strip the game lays under the fixed box
    /// (atlas 32 at (200, 331), 442 by 118) is left out with the windows'
    /// backdrop (`ui::chat_strip`; F3 20261023-080729). The control: the
    /// game's own blit, made on the same recorder, is seen there.
    #[test]
    fn a_fixed_chat_box_lays_no_strip() {
        use crate::pointer::testing::{Wide, vui};
        let vui = vui();
        let strip = (render::ui::Anchor::Middle, [200, 331], [442, 118]);
        let mut c = WndChat::new();
        c.mode = 1;
        let mut r = Wide::new(0);
        c.draw(&vui, &mut r, 0, 0.0);
        assert!(!r.2.contains(&strip), "no strip under the fixed box");
        vui.blit_ex_size(&mut r, 32, [200, 331], [442, 118], 0, 1.0, 0);
        assert!(r.2.contains(&strip), "the control: the game's strip is recorded");
    }

    /// What lands on the clipboard is the words: the game's codes out.
    #[test]
    fn a_row_as_words() {
        let s = |t: &str| plain(&crate::ui::wide(t));
        assert_eq!(s("Bob says, 'hail'"), "Bob says, 'hail'");
        assert_eq!(s("|-faded|+ back |x button a||b"), "faded back  button a|b");
        assert_eq!(s("ends on a bar|"), "ends on a bar");
        assert_eq!(s("tab\there\rand\u{1}there   "), "tab here andthere");
        assert_eq!(s(" a continuation keeps its place"), " a continuation keeps its place");
        assert_eq!(s("\u{e9} \u{4e2d}"), "\u{e9} \u{4e2d}", "words of other tongues are not codes");
    }

    use crate::pointer::testing::vui;

    /// The game's font's height (21: five rows are the 85 the scroll view snaps
    /// to), no picture.
    struct Rows;

    impl crate::ui::Layout for Rows {}
    impl Raster for Rows {
        fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
        fn string_width(&self, s: &[u16]) -> i32 {
            s.len() as i32 * 8
        }
        fn point_size(&self) -> i32 {
            21
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 640, 448]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    fn width(s: &[u16]) -> i32 {
        s.len() as i32 * 8
    }

    /// A box holding lines `line 0`.., as a frame leaves it, ready for a pointer.
    fn with_lines(n: usize) -> WndChat {
        let mut c = WndChat::new();
        for k in 0..n {
            c.text.add_text(&crate::ui::wide(&format!("line {k}")), [1.0; 4], 0, width);
        }
        // the window opened and eased to its height
        let (v, mut r) = (vui(), Rows);
        for _ in 0..30 {
            c.draw(&v, &mut r, 0, 0.1);
        }
        c
    }

    #[test]
    fn resize_rewraps_history_and_links_in_active_and_parked_tabs() {
        let mut c = with_lines(9);
        let mut routes = [0; KINDS];
        routes[Kind::Tells.index()] = 1;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        let tell = "Ann tells you, 'meet me on the bridge with the Rusty Sword'";
        c.add_line(tell, [1.0; 4], 123, width, &[link(tell.find("Rusty").unwrap(), 11, 27)]);
        c.resize(ChatSize { width: 231, rows: 8 }, width);
        c.set_scroll(1);
        frame(&mut c, 0.1);
        assert_eq!(c.shown.len(), 8);
        assert_eq!(c.text.index(c.top), 1);
        assert!(c.show_tab(1));
        frame(&mut c, 0.1);
        let narrow = c.text.count();
        assert!(narrow > 2);
        assert_eq!(c.link_at(c.newest_link_at(0).unwrap()).unwrap(), (27, "Rusty Sword".into()));
        c.resize(ChatSize::ORIGINAL, width);
        frame(&mut c, 0.1);
        assert!(c.text.count() < narrow);
        assert_eq!(c.text.line(c.text.first()).unwrap().time, 123);
        assert_eq!(c.link_at(c.newest_link_at(0).unwrap()).unwrap(), (27, "Rusty Sword".into()));
        c.set_scroll(0);
        c.draw(&vui(), &mut Rows, 30_000, 0.1);
        assert!(c.shown.is_empty(), "resizing does not make old messages recent");
        c.typing = true;
        c.draw(&vui(), &mut Rows, 30_000, 0.1);
        let input = c.input_rect(&vui(), &Rows);
        assert!(c.shown.iter().all(|r| r.bottom <= input[1]));
        assert!(input[3] <= 448 && input[0] >= 0);
    }

    /// Chat Text Size (`set_text_size` with `ui::TextScale`): a larger size
    /// wraps the history again into more rows, the box's and a parked tab's,
    /// each row taller and the box with them, a row's hit band and the typed
    /// line's place on the taller rows; the game's size back gives the game's
    /// rows. The same size again wraps nothing.
    #[test]
    fn chat_text_size_rewraps_and_grows_the_rows() {
        use crate::ui::TextScale;
        let mut c = WndChat::new();
        let mut routes = [0; KINDS];
        routes[Kind::Tells.index()] = 1;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        let say = "Ann says, 'a long line of chat that runs well past the width of the box, and on a little more'";
        let tell = "Bob tells you, 'another long line, for the tab that is not shown now, and a little more'";
        c.add_line(say, [1.0; 4], 0, width, &[]);
        c.add_line(tell, [1.0; 4], 0, width, &[]);
        c.always = true;
        let (v, mut r) = (vui(), Rows);
        let draw = |c: &mut WndChat, r: &mut Rows, scale: f32| {
            for _ in 0..30 {
                c.draw(&v, &mut TextScale::new(&mut *r, scale), 0, 0.1);
            }
        };
        draw(&mut c, &mut r, 1.0);
        let (game_rows, game_row, game_height) = (c.text.count(), c.row_height, c.window.size[1]);
        assert_eq!(game_row, 17);
        let game_parked = c.tabs.parked[1].as_ref().unwrap().count();

        let scale = 28.0 / 21.0;
        let big = |s: &[u16]| TextScale::width_at(width(s), scale);
        c.set_text_size(28, big);
        draw(&mut c, &mut r, scale);
        assert!(c.text.count() > game_rows, "{} rows at 28, {game_rows} at 21", c.text.count());
        assert_eq!(c.row_height, 24, "Chat Text Size less 4");
        assert!(c.window.size[1] > game_height);
        let shown = &c.shown[0];
        assert_eq!(shown.bottom - shown.top, 24, "a row's hit band");
        assert!(c.tabs.parked[1].as_ref().unwrap().count() > game_parked, "the parked tab's too");
        c.typing = true;
        draw(&mut c, &mut r, scale);
        let input = c.input_rect(&v, &TextScale::new(&mut r, scale));
        assert_eq!(input[3] - input[1], 24);
        assert!(c.shown.iter().all(|s| s.bottom <= input[1]), "the typed line under the rows");
        c.typing = false;

        let at_28 = c.text.count();
        c.set_text_size(28, width);
        assert_eq!(c.text.count(), at_28, "the same size: nothing wrapped again");
        c.set_text_size(crate::settings::CHAT_TEXT_GAME, width);
        draw(&mut c, &mut r, 1.0);
        assert_eq!((c.text.count(), c.row_height, c.window.size[1]), (game_rows, game_row, game_height));
        assert!(c.show_tab(1));
        assert_eq!(c.text.count(), game_parked);
    }

    #[test]
    fn a_narrow_box_keeps_all_tab_buttons_in_reach() {
        let mut c = WndChat::new();
        let mut routes = [0; KINDS];
        routes[..3].copy_from_slice(&[1, 2, 3]);
        c.set_tabs(routes, ["Whispers", "Guildies", "Treasure", ""].map(tab_name));
        c.resize(ChatSize { width: 231, rows: 3 }, width);
        c.always = true;
        frame(&mut c, 0.1);
        let hits = c.tabs.hits.clone();
        assert_eq!(hits.len(), 4);
        for (rect, tab) in hits {
            assert!(rect[0] >= c.window.top_left()[0] && rect[2] <= c.window.bottom_right()[0]);
            assert!(c.click_tab([(rect[0] + 1) as f32, (rect[1] + 1) as f32]));
            assert_eq!(c.tab(), tab);
        }
    }

    #[test]
    fn tabs_and_pane_header_touch_the_painted_frame() {
        let (v, mut r) = (vui(), Rows);
        for box_width in [231, ChatSize::BASE_WIDTH, 577] {
            let mut c = WndChat::new();
            let mut routes = [0; KINDS];
            routes[Kind::Tells.index()] = 1;
            c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
            c.resize(ChatSize { width: box_width, rows: 5 }, width);
            c.always = true;
            assert!(c.show_tab(1));
            c.draw(&v, &mut r, 0, 0.1);
            let tab = c.tabs.hits[0].0;
            assert_eq!([tab[0], tab[3]], [c.window.top_left()[0] + 21, c.window.top_left()[1] - 1], "Controller tabs stay where they were");
            c.pc_tabs = true;
            c.draw(&v, &mut r, 0, 0.1);
            c.draw_pane_control(&v, &mut r, true);
            let tab = c.tabs.hits[0].0;
            assert_eq!(tab[0], c.window.top_left()[0] + 10);
            assert_eq!(tab[3], c.window.top_left()[1] + 10, "tab meets painted frame");
            assert_eq!(c.control_hit.unwrap()[3], tab[1], "detach control meets tab strip");
            assert!(c.set_detached(1, true));
            let pane = c.pane_mut(1).unwrap();
            pane.draw(&v, &mut r, 0, 0.1);
            pane.draw_pane_control(&v, &mut r, true);
            let header = pane.control_hit.unwrap();
            assert_eq!(header[0], pane.window.top_left()[0] + 10);
            assert_eq!(header[3], pane.window.top_left()[1] + 10, "detached header meets painted frame");
            assert!(pane.control_at([(header[0] + 1) as f32, (header[3] - 1) as f32]));
        }
    }

    #[test]
    fn inactivity_fades_each_pane_and_activity_restores_it() {
        let mut c = WndChat::new();
        let mut routes = [0; KINDS];
        routes[Kind::Tells.index()] = 1;
        routes[Kind::Combat.index()] = 2;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        assert!(c.set_detached(1, true));
        c.activity(1000);
        c.pane_mut(1).unwrap().activity(1000);
        assert_eq!(c.fade_alpha(6000, 5, true, false), 1.0);
        assert_eq!(c.fade_alpha(6500, 5, true, false), 0.5);
        assert_eq!(c.fade_alpha(7000, 5, true, false), 0.0);
        for _ in 0..20 {
            c.add_line("Ann tells you, 'hello'", [1.0; 4], 7000, width, &[]);
            c.add_line("You hit a target for 10 damage.", [1.0; 4], 7000, width, &[]);
        }
        assert_eq!(c.fade_alpha(7000, 5, true, false), 0.0, "busy parked channel does not wake Main by default");
        assert_eq!(c.pane_mut(1).unwrap().fade_alpha(7000, 5, true, false), 0.0, "busy detached channel stays faded by default");
        c.set_wake_on_message(true);
        c.add_line("Ann tells you, 'hello'", [1.0; 4], 7000, width, &[]);
        assert_eq!(c.fade_alpha(7000, 5, true, false), 0.0, "other pane remains faded");
        assert_eq!(c.pane_mut(1).unwrap().fade_alpha(7000, 5, true, false), 1.0, "routed message restores its pane");
        c.add_line("You hit a target for 10 damage.", [1.0; 4], 7000, width, &[]);
        assert_eq!(c.fade_alpha(7000, 5, true, false), 0.0, "a tab not shown does not wake Main (petition 2953)");
        assert!(c.tabs.unread[2], "it is marked unread");
        c.add_line("Bob says, 'hi'", [1.0; 4], 7000, width, &[]);
        assert_eq!(c.fade_alpha(7000, 5, true, false), 1.0, "a line for the tab shown wakes it");
        c.activity(1000);
        c.set_wake_any_tab(true);
        c.add_line("You hit a target for 10 damage.", [1.0; 4], 7000, width, &[]);
        assert_eq!(c.fade_alpha(7000, 5, true, false), 1.0, "Any Tab: parked-tab activity restores Main");
        let pane = c.pane_mut(1).unwrap();
        pane.draw(&vui(), &mut Rows, 7000, 0.1);
        pane.draw_pane_control(&vui(), &mut Rows, true);
        let h = pane.control_hit.unwrap();
        assert!(pane.hover(Some([(h[0] + 1) as f32, (h[1] + 1) as f32]), 8000));
        assert_eq!(pane.fade_alpha(20_000, 5, true, false), 1.0, "stationary header hover holds the pane visible");
        pane.hover(None, 20_000);
        assert_eq!(pane.fade_alpha(25_500, 5, true, false), 0.5, "fade restarts after pointer leaves");
        assert_eq!(c.fade_alpha(7000, 5, true, true), 1.0, "HUD edit and composition restore panes");
        assert_eq!(c.fade_alpha(8000, 0, true, false), 1.0, "zero disables fade");
        assert_eq!(c.fade_alpha(9000, 5, false, false), 1.0, "controller behavior stays");
        c.activity(u32::MAX - 499);
        assert_eq!(c.fade_alpha(5500, 5, true, false), 0.0, "clock rollover remains safe");
    }

    #[test]
    fn pc_fade_keeps_the_frame_and_pointer_region_open_without_always_shown() {
        let mut c = with_lines(1);
        c.always = WndChat::hold_open(false, false, true, 30);
        for _ in 0..30 { c.draw(&vui(), &mut Rows, 30_000, 0.1); }
        assert!(c.window.is_open(), "fade delay keeps an otherwise aged pane open");
        let tl = c.window.top_left();
        assert!(c.contains([(tl[0] + 20) as f32, (tl[1] + 20) as f32]), "hover can still restore the faded pane");
        assert!(!WndChat::hold_open(false, false, true, 0), "disabled fade retains legacy slide-away");
        assert!(!WndChat::hold_open(false, false, false, 30), "controller retains legacy slide-away");
    }

    #[test]
    fn fade_covers_opaque_and_blended_pane_quads() {
        let make = |blend, alpha| render::ui::Quad { tex: 0, blend, pos: [[0.0; 2]; 4], uv: [[0.0; 2]; 4], color: [1.0, 1.0, 1.0, alpha], clip: None };
        let mut quads = [make(0, 0.5), make(3, 0.6)];
        fade_quads(&mut quads, 1.0);
        assert_eq!((quads[0].blend, quads[0].color[3]), (0, 0.5), "disabled fade is unchanged");
        fade_quads(&mut quads, 0.5);
        assert_eq!((quads[0].blend, quads[0].color[3]), (3, 0.5), "opaque fills really blend");
        assert!((quads[1].color[3] - 0.3).abs() < 0.0001, "translucent text or panel fades too");
    }

    /// A frame `dt` seconds on.
    fn frame(c: &mut WndChat, dt: f32) {
        c.draw(&vui(), &mut Rows, 0, dt);
    }

    /// Chat Always Shown (ticket 1914): two lines 30 s old (past `Age`'s 20)
    /// are both still drawn, the box open at its five rows; the box with no
    /// lines at all stays open too. The control: the game's box (off) shows
    /// neither line and slides shut.
    #[test]
    fn chat_always_shown_never_collapses() {
        let (v, mut r) = (vui(), Rows);
        let mut run = |always: bool, lines: usize| {
            let mut c = WndChat::new();
            c.always = always;
            for k in 0..lines {
                c.text.add_text(&crate::ui::wide(&format!("line {k}")), [1.0; 4], 0, width);
            }
            for _ in 0..40 {
                c.draw(&v, &mut r, 30_000, 0.1);
            }
            c
        };
        let on = run(true, 2);
        assert_eq!((on.shown.len(), on.lines, on.height), (2, 5, 85), "both old lines in the full box");
        assert!(on.window.is_open());
        let empty = run(true, 0);
        assert!(empty.window.is_open() && empty.height == 85, "open with nothing said yet");
        let off = run(false, 2);
        assert_eq!((off.shown.len(), off.lines), (0, 0), "the control: the game's box let them go");
        assert!(!off.window.is_open() && off.height < 0, "the control: slid shut");
    }

    /// A press on line `seq`, past the slop and a frame on: the view the drag goes
    /// on in.
    fn begin(c: &mut WndChat, seq: u64) {
        assert!(c.press(on(c, seq), (0.0, 0.0)));
        c.moved(on(c, seq), (0.0, 40.0));
        frame(c, 0.016);
        assert_eq!(c.sel, Some((seq, seq)));
    }

    /// The drag to line `seq`, and a frame.
    fn to(c: &mut WndChat, seq: u64) {
        c.moved(on(c, seq), (0.0, 40.0));
        frame(c, 0.016);
    }

    fn mid(r: &Shown) -> [f32; 2] {
        [300.0, (r.top + r.bottom) as f32 / 2.0]
    }

    /// The point on the row of line `seq`, as the last frame drew it.
    fn on(c: &WndChat, seq: u64) -> [f32; 2] {
        mid(c.shown.iter().find(|r| r.seq == seq).expect("drawn"))
    }

    /// A drag from a line to another picks them whole and in order, whichever way
    /// it went, and only the rows between; the words are as shown, one a row.
    #[test]
    fn a_drag_picks_whole_lines() {
        let mut c = with_lines(8);
        assert_eq!(c.shown.len(), 5, "the box's five");
        assert!(c.press(on(&c, 6), (0.0, 0.0)));
        assert!(c.sel.is_none(), "a press alone selects nothing");
        c.release(false);
        begin(&mut c, 6);
        to(&mut c, 4);
        assert_eq!(c.sel, Some((6, 4)));
        assert_eq!(c.release(false), Let::Done);
        assert_eq!(c.copy_now().as_deref(), Some("line 4\nline 5\nline 6"), "oldest first");
        assert_eq!(c.selected().len(), 3, "the rows lit");
        // the other way
        let mut c = with_lines(8);
        begin(&mut c, 4);
        to(&mut c, 5);
        c.release(false);
        assert_eq!(c.copy_now().as_deref(), Some("line 4\nline 5"));
    }

    /// A click is not a drag: on a line it is what it was (the caller's), and the
    /// controls: within the slop, and off the rows, where the box takes no press.
    #[test]
    fn a_click_stays_a_click() {
        let mut c = with_lines(8);
        assert!(c.press(on(&c, 7), (100.0, 100.0)));
        c.moved(on(&c, 7), (103.0, 103.0));
        assert_eq!(c.release(false), Let::Click(100.0, 100.0));
        assert!(c.sel.is_none());
        assert!(!c.press([300.0, -50.0], (0.0, 0.0)), "off the box");
        assert!(!c.press([-300.0, on(&c, 7)[1]], (0.0, 0.0)), "beside the rows");
        assert_eq!(c.release(false), Let::NotHeld, "the button is the game's");
        // a box with nothing in it has no rows to press
        let c2 = with_lines(0);
        assert!(c2.shown.is_empty());
    }

    /// Past the top of the rows the drag goes on through the kept history, to the
    /// oldest line, and copies all of it in order; the step makes no sound. Then
    /// back past the bottom, to the newest.
    #[test]
    fn a_drag_reaches_the_history() {
        let mut c = with_lines(1000);
        let bottom = *c.shown.first().unwrap();
        c.press(mid(&bottom), (0.0, 0.0));
        c.moved([300.0, bottom.top as f32 - 500.0], (0.0, 500.0));
        c.cues.clear();
        let mut frames = 0;
        while c.top != c.text.first() {
            frame(&mut c, 0.05);
            frames += 1;
            assert!(frames < 200, "the drag never reached the first line");
        }
        frame(&mut c, 0.05);
        assert!(c.cues.is_empty(), "no ticks: {:?}", c.cues);
        assert_eq!(c.sel, Some((999, 0)));
        c.release(false);
        let all = c.copy_now().unwrap();
        let lines: Vec<&str> = all.lines().collect();
        assert_eq!((lines.len(), lines[0], lines[999]), (1000, "line 0", "line 999"));
        // it holds where it was with the box on the first five
        assert!(c.shown.iter().any(|r| r.seq == 0));
    }

    /// New lines go on under a selection. Left on the newest lines the box goes on
    /// with them, the selection's rows going up it and off, its text as it was; even
    /// where the ring's places have been used again; gone off the end, there is
    /// nothing to copy. Scrolled back, the view stays; and while a drag is on.
    #[test]
    fn a_selection_holds_while_lines_come() {
        let more = |c: &mut WndChat, n: usize| {
            for k in 0..n {
                c.text.add_text(&crate::ui::wide(&format!("more {k}")), [1.0; 4], 0, width);
            }
            frame(c, 0.016);
        };
        let mut c = with_lines(8);
        begin(&mut c, 7);
        to(&mut c, 6);
        // still dragging: the rows stay under the pointer
        more(&mut c, 1);
        assert_eq!(c.shown.first().unwrap().seq, 7, "the view holds through a drag");
        c.release(false);
        frame(&mut c, 0.016);
        assert_eq!(c.shown.first().unwrap().seq, 8, "the drag done, it catches up");
        assert_eq!(c.selected().len(), 2, "lit");
        more(&mut c, 1);
        assert_eq!(c.shown.first().unwrap().seq, 9, "goes on with them");
        assert_eq!(c.selected().len(), 2, "its rows gone up the box");
        more(&mut c, 9);
        assert_eq!(c.shown.first().unwrap().seq, 18);
        assert!(c.selected().is_empty(), "and off it");
        assert_eq!(c.copy_now().as_deref(), Some("line 6\nline 7"), "its text as it was");
        more(&mut c, 1100);
        assert_eq!(c.copy_now(), None, "gone with the ring");
        // scrolled back, the view stays where it is
        let mut c = with_lines(20);
        c.set_scroll(1);
        frame(&mut c, 0.016);
        assert!(c.wheel(on(&c, 19), 3.0, false));
        frame(&mut c, 0.016);
        begin(&mut c, 14);
        c.release(false);
        more(&mut c, 5);
        assert_eq!(c.shown.first().unwrap().seq, 16, "the view held");
        assert_eq!(c.selected().len(), 1, "lit");
        // and back at the newest by a key, it goes on with them again
        for _ in 0..8 {
            c.key_down(20);
            c.key_up(20);
        }
        frame(&mut c, 0.016);
        assert_eq!(c.shown.first().unwrap().seq, 24);
        more(&mut c, 1);
        assert_eq!(c.shown.first().unwrap().seq, 25);
    }

    /// Esc (the caller's) or a click elsewhere clears it, and the box goes back to
    /// the fresh lines; R2 still held keeps its view. A click on the box with one
    /// up only clears it.
    #[test]
    fn a_selection_clears() {
        let mut c = with_lines(8);
        begin(&mut c, 7);
        to(&mut c, 6);
        c.release(false);
        assert_eq!(c.scroll, 1, "the view held for it");
        c.set_scroll(0);
        assert_eq!(c.scroll, 1, "R2 let go does not take the view from under it");
        assert!(c.press(on(&c, 7), (5.0, 5.0)));
        assert_eq!(c.release(false), Let::Done, "the click only clears it");
        assert!(!c.selecting());
        assert_eq!(c.scroll, 0);
        // R2 held
        let mut c = with_lines(8);
        c.set_scroll(1);
        frame(&mut c, 0.016);
        begin(&mut c, 7);
        to(&mut c, 6);
        c.release(true);
        c.clear_selection(true);
        assert_eq!(c.scroll, 1, "R2's view");
    }

    /// With nothing selected the Copy key takes the newest line, all its rows
    /// where it wrapped, and no line before it; nothing with no lines at all, or
    /// with no box drawn lately.
    #[test]
    fn the_copy_key_with_nothing_selected() {
        let mut c = with_lines(0);
        assert_eq!(c.copy_now(), None);
        assert_eq!(copy_text(), None);
        c.text.add_text(&crate::ui::wide("the line before"), [1.0; 4], 5, width);
        let long = "Bob says, ".to_string() + &"words and more ".repeat(10);
        c.text.add_text(&crate::ui::wide(&long), [1.0; 4], 6, width);
        assert!(c.text.count() > 2, "it wrapped");
        let got = c.copy_now().unwrap();
        assert!(got.starts_with("Bob says, "));
        assert!(!got.contains("before"));
        assert_eq!(got.replace("\n ", " ").replace("  ", " "), long.trim_end());
        // told once drawn
        frame(&mut c, 0.016);
        assert_eq!(copy_text().as_deref(), Some(got.as_str()));
        c.text.add_text(&crate::ui::wide("newest"), [1.0; 4], 7, width);
        frame(&mut c, 0.016);
        assert_eq!(copy_text().as_deref(), Some("newest"));
        // its sound once taken, and then none
        c.cues.clear();
        copied();
        frame(&mut c, 0.016);
        assert_eq!(c.cues, vec![11]);
        // the box gone: nothing to take
        FOR_COPY.with_borrow_mut(|f| f.drawn = Some(crate::clipboard::screen_time() - COPY_GONE * 2.0));
        assert_eq!(copy_text(), None);
    }

    /// The wheel steps the history under a pointer on the box while it is in view;
    /// otherwise it is the game's (the camera's zoom).
    #[test]
    fn the_wheel_steps_the_history_in_view() {
        let mut c = with_lines(20);
        assert!(!c.wheel(on(&c, 19), 1.0, false), "no history in view: the game's");
        c.set_scroll(1);
        frame(&mut c, 0.016);
        let p = on(&c, 19);
        assert!(!c.wheel([-300.0, p[1]], 1.0, false), "off the box: the game's");
        assert!(c.wheel(p, 2.5, false));
        frame(&mut c, 0.016);
        assert_eq!(c.shown.first().unwrap().seq, 17, "two lines back, the half kept");
        assert!(c.wheel(p, -0.5, false));
        frame(&mut c, 0.016);
        assert_eq!(c.shown.first().unwrap().seq, 17);
        assert!(c.wheel(p, -1.0, false));
        frame(&mut c, 0.016);
        assert_eq!(c.shown.first().unwrap().seq, 18);
    }

    #[test]
    fn chat_history_cycles_main_and_panes_in_screen_order() {
        let mut c = with_lines(20);
        let mut routes = [0; KINDS];
        routes[Kind::Tells.index()] = 1;
        routes[Kind::Loot.index()] = 2;
        routes[Kind::Combat.index()] = 3;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        assert!(c.set_detached(1, true));
        assert!(c.set_detached(3, true));
        let x = |pane, _| [40.0, 130.0, 0.0, 10.0][pane];
        c.pane_mut(3).unwrap().size.rows = 7;
        for t in [1, 3] {
            let pane = c.pane_mut(t).unwrap();
            for i in 0..20 {
                pane.text.add_text(&crate::ui::wide(&format!("pane {t} line {i}")), [1.0; 4], 0, width);
            }
        }
        assert!(c.show_tab(2));
        c.begin_history(true);
        assert_eq!(c.tab(), 0, "each hold starts at Main");
        c.key_down(19);
        c.cycle_history(x);
        assert_eq!(c.held, 0, "switching stops the old pane's repeat");
        assert_eq!(c.history_pane(), Some(3), "the leftmost pane is next");
        c.history_mut().page_history(true);
        let pane = c.pane(3).unwrap();
        assert_eq!(pane.text.index(pane.bottom), 13, "page uses that pane's seven lines");
        c.history_mut().key_down(19);
        let pane = c.pane(3).unwrap();
        assert_eq!(pane.text.index(pane.bottom), 12, "up scrolls just one line in the same pane");
        assert_eq!(c.pane(1).unwrap().scroll, 0, "other detached panes are independent");
        c.history_mut().page_history(true);
        c.history_mut().page_history(true);
        let pane = c.pane(3).unwrap();
        assert_eq!(pane.top, pane.text.first(), "page up clamps at the oldest row");
        c.history_mut().page_history(false);
        let pane = c.pane(3).unwrap();
        assert_eq!(pane.text.index(pane.bottom), 14);
        c.history_mut().page_history(false);
        assert_eq!(c.pane(3).unwrap().bottom, c.pane(3).unwrap().text.end(), "page down clamps at the newest row");
        c.cycle_history(x);
        assert_eq!((c.tab(), c.history_pane()), (2, None), "the docked tab is next");
        c.cycle_history(x);
        assert_eq!(c.history_pane(), Some(1), "the rightmost pane is last");
        c.cycle_history(x);
        assert_eq!((c.tab(), c.history_pane()), (0, None), "wraps to Main");
        c.cycle_history(x);
        c.end_history();
        assert_eq!(c.pane(3).unwrap().scroll, 0, "releasing chat leaves the detached pane live");
    }

    #[test]
    fn controller_hold_scrolls_the_tab_shown() {
        let mut c = with_lines(20);
        let mut routes = [0; KINDS];
        routes[Kind::Tells.index()] = 2;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        assert!(c.show_tab(2));
        c.begin_history(false);
        assert_eq!((c.tab(), c.scroll), (2, 1), "R2 on a pad scrolls the tab shown, as before #18");
        c.end_history();
        assert_eq!((c.tab(), c.scroll), (2, 0));
        c.begin_history(true);
        assert_eq!(c.tab(), 0, "the PC interface starts on Main");
    }

    /// Petition 5591: a detached Combat pane, its ring gone round, a line of
    /// combat coming in for every notch of the wheel: the spin down reaches the
    /// newest line and the pane goes live again (it had stayed three rows off it
    /// for as long as the fight went on). A read scrolled back holds still while
    /// lines come in, and its first notch down is one row. Main and the other
    /// detached pane route and scroll as before.
    #[test]
    fn a_busy_detached_pane_spins_down_to_the_newest_line() {
        let mut c = WndChat::new();
        let mut routes = [0; KINDS];
        routes[Kind::Tells.index()] = 1;
        routes[Kind::Combat.index()] = 3;
        c.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
        assert!(c.set_detached(1, true));
        assert!(c.set_detached(3, true));
        let (v, mut r) = (vui(), Rows);
        let mut n = 0;
        let hit = |c: &mut WndChat, n: &mut i32| {
            c.add_line(&format!("You hit a gnoll for {n} points of damage."), [1.0; 4], 0, width, &[]);
            *n += 1;
        };
        for _ in 0..1500 { hit(&mut c, &mut n); }
        c.add_line("Someone: hello", [1.0; 4], 0, width, &[]);
        c.add_line("Ann tells you, 'inc'", [1.0; 4], 0, width, &[]);
        for _ in 0..30 {
            c.draw(&v, &mut r, 0, 0.1);
            for t in [1, 3] { c.pane_mut(t).unwrap().draw(&v, &mut r, 0, 0.1); }
        }
        let pane = c.pane(3).unwrap();
        assert_eq!(pane.text.count(), LINES - 1, "the ring has gone round");
        let p = on(pane, pane.shown[2].seq);
        assert!(c.pane_mut(3).unwrap().pc_wheel(p, 3.0));
        assert_eq!(c.pane(3).unwrap().scroll, 1);
        // a read: the view holds while the fight goes on
        let held: Vec<u64> = { let pane = c.pane_mut(3).unwrap(); pane.draw(&v, &mut r, 0, 0.1); pane.shown.iter().map(|s| s.seq).collect() };
        for _ in 0..10 {
            hit(&mut c, &mut n);
            c.pane_mut(3).unwrap().draw(&v, &mut r, 0, 1.0);
        }
        let pane = c.pane(3).unwrap();
        assert_eq!(pane.shown.iter().map(|s| s.seq).collect::<Vec<_>>(), held, "the history holds still under new lines");
        // the spin down: a line in for every notch
        let mut notches = 0;
        while c.pane(3).unwrap().scroll == 1 {
            hit(&mut c, &mut n);
            let pane = c.pane_mut(3).unwrap();
            pane.draw(&v, &mut r, 0, 0.016);
            let before = pane.text.index(pane.bottom);
            assert!(pane.pc_wheel(p, -1.0));
            if notches == 0 && pane.scroll == 1 {
                assert_eq!(pane.text.index(pane.bottom), before + 1, "the first notch after a read is one row");
            }
            notches += 1;
            assert!(notches <= 20, "the wheel never reached the newest line");
        }
        let pane = c.pane_mut(3).unwrap();
        pane.draw(&v, &mut r, 0, 0.016);
        let newest = pane.text.lines[ChatText::prev(pane.text.end())].seq;
        assert_eq!(pane.shown.first().unwrap().seq, newest, "live again on the newest line");
        hit(&mut c, &mut n);
        let pane = c.pane_mut(3).unwrap();
        pane.draw(&v, &mut r, 0, 0.016);
        assert_eq!(pane.shown.first().unwrap().seq, newest + 1, "and following the fight");
        // the others: routed and live
        assert_eq!(c.pane(1).unwrap().scroll, 0);
        assert_eq!(c.pane(1).unwrap().text.count(), 1, "the tell went to its own pane");
        assert_eq!(c.text.count(), 1, "Main kept its say and no combat");
        // Main's own spin down in a busy channel (nothing routed away)
        let mut c = with_lines(1200);
        let p = on(&c, 1199);
        assert!(c.pc_wheel(p, 4.0));
        let mut notches = 0;
        while c.scroll == 1 {
            c.add_line("You hit a gnoll for 3 points of damage.", [1.0; 4], 0, width, &[]);
            frame(&mut c, 0.016);
            assert!(c.pc_wheel(p, -1.0));
            notches += 1;
            assert!(notches <= 20, "Main never reached the newest line");
        }
    }

    /// A knob to hold: the bar the last frame drew, with a knob of its own
    /// size (the test's atlas has none).
    fn knobbed(c: &mut WndChat) -> vi::ui::VBar {
        let mut b = c.bar.expect("the history's bar is drawn");
        b.knob = [7, 20];
        b.w = 5;
        c.bar = Some(b);
        b
    }

    /// The scroll bar's knob dragged: the history goes where the pointer holds
    /// the knob, in proportion, to the oldest line at the top of the track and
    /// the newest at its foot (where it is live again on release); the control:
    /// a press off the bar is none of its.
    #[test]
    fn the_knob_drags_the_history() {
        let mut c = with_lines(205);
        assert!(c.bar.is_none(), "live: no bar");
        assert!(!c.bar_press([30.0, 40.0]));
        assert!(c.pc_wheel(on(&c, 204), 4.0));
        frame(&mut c, 0.016);
        let bar = knobbed(&mut c);
        let rows = c.size.rows as usize;
        let n = c.text.count();
        assert_eq!(n, 205);
        // off the bar: not its press
        assert!(!c.bar_press([bar.at[0] as f32 + 100.0, bar.at[1] as f32 + 50.0]));
        assert!(!c.bar_dragging());
        // on the knob, 5 down it
        let top = crate::scrollbar::knob_top(&bar) as f32;
        let x = bar.at[0] as f32 + 2.0;
        assert!(c.bar_press([x, top + 5.0]));
        assert!(c.bar_dragging());
        // to the middle of the track
        let travel = (bar.h - bar.knob[1]) as f32;
        assert!(c.bar_moved([x, bar.at[1] as f32 + 5.0 + travel / 2.0]));
        let want = ((n - rows) as f32 / 2.0).round() as usize;
        assert_eq!(c.text.index(c.top), want, "the middle of the history");
        assert_eq!(c.text.index(c.bottom) - c.text.index(c.top), rows, "the view is still whole rows");
        // to the top and past it, then to the foot and past it
        assert!(c.bar_moved([x, -500.0]));
        assert_eq!(c.top, c.text.first(), "the oldest at the top");
        assert!(c.bar_moved([x, 5000.0]));
        assert_eq!(c.bottom, c.text.end(), "the newest at the foot");
        assert!(c.cues.is_empty(), "silent, a step's tick not played a hundred times");
        // let go at the foot: live
        assert!(c.bar_release());
        assert!(!c.bar_dragging());
        assert_eq!(c.scroll, 0, "live again");
        assert!(!c.bar_release(), "nothing more held");
    }

    /// Let go in the middle, the view stays; and a press on the track above or
    /// below the knob pages as the page keys do.
    #[test]
    fn the_track_pages_and_a_release_in_the_middle_stays() {
        let mut c = with_lines(205);
        assert!(c.pc_wheel(on(&c, 204), 4.0));
        frame(&mut c, 0.016);
        let bar = knobbed(&mut c);
        let rows = c.size.rows as usize;
        let x = bar.at[0] as f32 + 2.0;
        let at = c.text.index(c.top);
        // the knob is near the foot: a press above it pages to older lines
        assert!(c.bar_press([x, bar.at[1] as f32 + 1.0]));
        assert!(!c.bar_dragging(), "a page is no grab");
        assert_eq!(c.text.index(c.top), at - rows, "a page older");
        frame(&mut c, 0.016);
        let bar = knobbed(&mut c);
        // below it: a page newer
        assert!(c.bar_press([x, (bar.at[1] + bar.h) as f32 - 1.0]));
        assert_eq!(c.text.index(c.top), at, "and a page back");
        // a grab let go mid-history keeps the view
        frame(&mut c, 0.016);
        let bar = knobbed(&mut c);
        assert!(c.bar_press([x, crate::scrollbar::knob_top(&bar) as f32 + 3.0]));
        assert!(c.bar_moved([x, bar.at[1] as f32 + 3.0 + (bar.h - bar.knob[1]) as f32 * 0.25]));
        let kept = c.text.index(c.top);
        assert!(c.bar_release());
        assert_eq!(c.scroll, 1, "still reading");
        assert_eq!(c.text.index(c.top), kept);
    }

    #[test]
    fn chat_history_wheel_resumes_live_at_the_bottom() {
        let mut c = with_lines(20);
        let p = on(&c, 19);
        assert!(c.pc_wheel(p, -1.0));
        assert_eq!(c.scroll, 0, "scrolling down at the live edge stays live");
        assert!(c.pc_wheel(p, 0.5));
        assert_eq!(c.scroll, 0, "a partial step leaves the scrollbar hidden");
        assert!(c.pc_wheel(p, 1.5));
        assert_eq!(c.text.index(c.bottom), 18);
        assert!(c.pc_wheel(p, -1.0));
        assert!(c.scroll_indicator(true), "scrollback stays pinned off the bottom");
        assert!(c.pc_wheel(p, -1.0));
        assert!(!c.scroll_indicator(true), "the wheel releases the indicator at the bottom");
        c.text.add_text(&crate::ui::wide("new live line"), [1.0; 4], 0, width);
        frame(&mut c, 0.016);
        assert_eq!(c.shown.first().unwrap().seq, 20, "new chat is visible immediately");

        c.begin_history(true);
        let outside = [-300.0, -300.0];
        assert!(c.wheel(outside, 3.0, true));
        assert!(c.wheel(outside, -4.0, true));
        assert_eq!(c.scroll, 0);
        assert!(c.fixed(), "reaching the bottom keeps the explicitly held pane expanded");
        assert!(c.key_down(19), "up can scroll again without releasing the expand key");
        assert_eq!(c.text.index(c.bottom), 20);
    }

    #[test]
    fn pc_history_indicator_requires_more_wrapped_lines_than_visible_rows() {
        let mut c = with_lines(5);
        c.set_scroll(1);
        assert!(!c.scroll_indicator(true), "five rows fit the five-row PC pane");
        assert!(c.scroll_indicator(false), "controller scroll view keeps its indicator");
        c.text.add_text(&crate::ui::wide("one more line"), [1.0; 4], 0, width);
        assert!(c.scroll_indicator(true), "extra wrapped history shows the PC indicator");
        c.set_scroll(0);
        assert!(!c.scroll_indicator(true), "the indicator is only in scroll view");
    }

    /// What a row's runs were drawn as: the words and the colour, in order.
    struct Runs(Vec<(String, [f32; 4])>);

    impl crate::ui::Layout for Runs {}
    impl Raster for Runs {
        fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], c: [f32; 4], s: &[u16]) {
            self.0.push((String::from_utf16_lossy(s), c));
        }
        fn draw_centered_string(&mut self, _: [i32; 2], c: [f32; 4], s: &[u16], _: u32) {
            self.0.push((String::from_utf16_lossy(s), c));
        }
        fn string_width(&self, s: &[u16]) -> i32 {
            s.len() as i32 * 8
        }
        fn point_size(&self) -> i32 {
            21
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 640, 448]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    fn link(start: usize, len: usize, id: u32) -> net::itemlink::ChatLink {
        net::itemlink::ChatLink { start: start as u16, len: len as u16, id }
    }

    /// Rewrapping should keep a message's original channel on every row.
    #[test]
    fn accessibility_preserves_chat_links_speakers_and_channel_on_rewrap() {
        let line = crate::ui::wide("Bob tells the group: loot Sword today");
        let mut t = ChatText::new(170);
        t.add_channel(&line,[1.0;4],1,width,&[link(26,5,7)],Some((0,3)),Kind::Group);
        for w in [170,420] {
            t.rewrap(w,&width);
            assert!((0..t.count()).all(|k| t.lines[k].channel == Some(Kind::Group)));
            assert_eq!(t.lines[0].name, Some((0,3)));
            assert_eq!(t.messages[0].text, line);
            assert!(t.lines.iter().any(|l| l.links.iter().any(|r| r.id == 7)));
        }
        let mut marks = Kind::ALL.map(|k| k.marker());
        marks.sort();
        assert!(marks.windows(2).all(|p| p[0] != p[1]));
    }

    /// A line's links keep their place through `AddText`'s wrap: each row holds
    /// its part of a link that wrapped, under one number, and the rows' words are
    /// the plain line's character for character. The control: the same line
    /// added plain has the same rows and no links.
    #[test]
    fn links_keep_their_place_through_the_wrap() {
        let line = "Bob tells the group: see Heartsblood Seralite Scale Leggings and the Rusty Sword now";
        let at = |w: &str| line.find(w).unwrap();
        let links = [link(at("Heartsblood"), "Heartsblood Seralite Scale Leggings".len(), 7), link(at("Rusty"), "Rusty Sword".len(), 9)];
        let (mut a, mut b) = (ChatText::new(462 - 45), ChatText::new(462 - 45));
        a.add_text_linked(&crate::ui::wide(line), [1.0; 4], 0, width, &links);
        b.add_text(&crate::ui::wide(line), [1.0; 4], 0, width);
        assert!(a.count() >= 2, "it wrapped");
        let rows = |t: &ChatText| (0..t.count()).map(|k| t.lines[k].text.clone()).collect::<Vec<_>>();
        assert_eq!(rows(&a), rows(&b), "the rows are the plain line's");
        assert!((0..b.count()).all(|k| b.lines[k].links.is_empty()), "the control: no links");
        let mut parts: Vec<(u32, u64, String)> = Vec::new();
        for k in 0..a.count() {
            let l = &a.lines[k];
            for r in &l.links {
                parts.push((r.id, r.inst, String::from_utf16_lossy(&l.text[r.start as usize..(r.start + r.len) as usize])));
            }
        }
        let leggings: Vec<&(u32, u64, String)> = parts.iter().filter(|p| p.0 == 7).collect();
        assert!(leggings.len() == 2 && leggings[0].1 == leggings[1].1, "one link on two rows: {parts:?}");
        assert_eq!(leggings.iter().map(|p| p.2.trim()).collect::<Vec<_>>().join(" "), "Heartsblood Seralite Scale Leggings");
        assert!(parts.iter().any(|p| p.0 == 9 && p.2 == "Rusty Sword"), "{parts:?}");
    }

    /// A box with a line holding a link, drawn: the link's run in the links'
    /// purple between the line's own; a click on it is the link, beside it the
    /// line. The control: with Item Links off the row is one run, and a click on
    /// the same place is the line's.
    #[test]
    fn a_link_is_drawn_purple_and_a_click_opens_it() {
        let mut c = WndChat::new();
        let line = "Ann: see Rusty Sword ok";
        c.text.add_text_linked(&crate::ui::wide(line), [1.0; 4], 0, width, &[link(9, 11, 42)]);
        let (v, mut r) = (vui(), Runs(Vec::new()));
        for _ in 0..30 {
            r.0.clear();
            c.draw(&v, &mut r, 0, 0.1);
        }
        assert_eq!(r.0, vec![("Ann: see ".to_string(), [1.0; 4]), ("Rusty Sword".to_string(), crate::itemlink::COLOR), (" ok".to_string(), [1.0; 4])]);
        let h = c.link_hits[0].clone();
        let on = [(h.rect[0] + h.rect[2]) as f32 / 2.0, (h.rect[1] + h.rect[3]) as f32 / 2.0];
        assert!(c.press(on, (1.0, 1.0)));
        assert_eq!(c.release(false), Let::Link(42, "Rusty Sword".into()));
        let beside = [h.rect[0] as f32 - 20.0, on[1]];
        assert!(c.press(beside, (2.0, 2.0)));
        assert_eq!(c.release(false), Let::Click(2.0, 2.0), "the line beside it");
        let saved = crate::settings::client();
        let mut contrast = saved;
        contrast.vision.contrast = true;
        crate::settings::set_client(contrast);
        r.0.clear();
        c.draw(&v, &mut r, 0, 0.1);
        assert_eq!(c.link_hits[0].rect, h.rect, "the tag must not shift a click");
        assert!(c.press(on, (1.0, 1.0)));
        assert_eq!(c.release(false), Let::Link(42, "Rusty Sword".into()));
        crate::settings::set_client(saved);
        c.show_links = false;
        r.0.clear();
        c.draw(&v, &mut r, 0, 0.1);
        assert_eq!(r.0, vec![(line.to_string(), [1.0; 4])], "off: the plain line");
        assert!(c.press(on, (3.0, 3.0)));
        assert_eq!(c.release(false), Let::Click(3.0, 3.0), "off: the line's click");
    }

    /// The speaker's name in each line form that starts with a player's
    /// (go-eqoa-server's words, `handlers/chat.go`), its tags left out; the
    /// controls: an NPC's generic name, a server's notice, the player's own
    /// tell, a line that only quotes a form, a name too long or not letters.
    #[test]
    fn a_speaker_is_found_in_each_line_form() {
        const W: [f32; 4] = [1.0; 4];
        let who = |t: &str, c: [f32; 4]| speaker(t, c).map(|(a, n)| String::from_utf16_lossy(&crate::ui::wide(t)[a as usize..(a + n) as usize]));
        let shout = [63.0 / 255.0, 1.0, 63.0 / 255.0, 1.0];
        let tell = [1.0, 127.0 / 255.0, 1.0, 1.0];
        let group = [0.5, 0.5, 1.0, 1.0];
        let guild = [64.0 / 255.0, 1.0, 204.0 / 255.0, 1.0];
        let raid = [1.0, 140.0 / 255.0, 0.0, 1.0];
        assert_eq!(who("Ann: hello there", W).as_deref(), Some("Ann"), "a say");
        assert_eq!(who("Ann shouts: LFG Highpass", shout).as_deref(), Some("Ann"), "a shout");
        assert_eq!(who("Ann tells you, 'hi'", tell).as_deref(), Some("Ann"), "a tell");
        assert_eq!(who("Ann tells you: hi", tell).as_deref(), Some("Ann"), "a tell as the original worded it");
        assert_eq!(who("[HC]Ann tells you: hi", tell).as_deref(), Some("Ann"), "its tag left out");
        assert_eq!(who("Ann whispers, 'hi'", tell).as_deref(), Some("Ann"), "a whisper");
        assert_eq!(who("Ann tells the group: pull", group).as_deref(), Some("Ann"), "the group");
        assert_eq!(who("Ann tells the raid: pull", raid).as_deref(), Some("Ann"), "the raid");
        assert_eq!(who("Ann: guild line", guild).as_deref(), Some("Ann"), "the guild handler's");
        assert_eq!(who("Ann tells the guild: hi", guild).as_deref(), Some("Ann"), "the guild");
        assert_eq!(who("v.Ann shouts: from the other shard", shout).as_deref(), Some("v.Ann"), "another shard's, its mark kept");
        // the tags before it left out: the tell goes to the plain name
        assert_eq!(who("[L] Ann tells the raid: pull", raid).as_deref(), Some("Ann"), "a raid leader's mark");
        assert_eq!(who("[H] Ann tells the raid: pull", raid).as_deref(), Some("Ann"), "a raid helper's mark");
        assert_eq!(who("[GM] Ann: hello", W).as_deref(), Some("Ann"));
        assert_eq!(who("[OG][HC]Ann shouts: hi", shout).as_deref(), Some("Ann"));
        assert_eq!(who("[GM] [OG] [AFK] Ann tells you, 'x'", tell).as_deref(), Some("Ann"));
        assert_eq!(speaker("[GM] Ann: hello", W), Some((5, 3)), "UTF-16 units");
        assert_eq!(speaker("\u{e9}\u{e9}", W), None);
        // the controls
        assert_eq!(who("a gnoll pup: grr", W), None, "an NPC's generic name");
        assert_eq!(who("Usage: /tell <name> <text>", W), None, "a notice's word");
        assert_eq!(who("Note: the ferry is late", W), None, "a notice's word");
        assert_eq!(who("You told Ann, 'hi'", tell), None, "the player's own tell");
        assert_eq!(who("You tell Ann: hi", tell), None, "the player's own tell as the original worded it");
        assert_eq!(who("You: hi", W), None);
        assert_eq!(who("Ann: hello", [1.0, 0.0, 0.0, 1.0]), None, "a say's form in an error's red");
        assert_eq!(who("ann: hello", W), None, "a say's lower-case head");
        assert_eq!(who("Ann hits a gnoll for 5 points of damage.", W), None, "no speech");
        assert_eq!(who("Ann says the word: go", W), None, "a form only quoted");
        assert_eq!(who("Annabelleannabelle: hi", W), None, "past 15 letters");
        assert_eq!(who("An: hi", W), None, "under 3");
        assert_eq!(who("Ann2: hi", W), None, "not letters");
        assert_eq!(who(" Ann: hi", W), None, "a continuation's space");
        assert_eq!(who("[GM] Server restarting in 5 minutes", W), None);
        assert_eq!(who("Ann", W), None);
        assert_eq!(plain_name("[GM] [OG] Bob "), "Bob");
        assert_eq!(plain_name("[og][hc]Bob"), "Bob");
        assert_eq!(plain_name("[GM]"), "[GM]", "a tag alone is not stripped to nothing");
    }

    /// A line with its speaker's name: the name kept on the line's first row,
    /// where it lies; a click on it (names clickable, the PC interface's) is a
    /// tell's to it, the pointer over it washes it, beside it is the line's
    /// click. The controls: names not clickable, the same place is the line's;
    /// a wrapped line's other rows hold no name; a line added with none has none.
    #[test]
    fn a_click_on_a_speakers_name_is_a_tell() {
        let mut c = WndChat::new();
        c.click_names = true;
        let line = "[L] Ann tells the raid: pull the next one when the healers have their power back up again please";
        c.add_line_named(line, [1.0; 4], 0, width, &[], speaker(line, [1.0, 140.0 / 255.0, 0.0, 1.0]));
        c.add_line("Note: nobody's", [1.0; 4], 0, width, &[]);
        let (v, mut r) = (vui(), Runs(Vec::new()));
        for _ in 0..30 {
            r.0.clear();
            c.draw(&v, &mut r, 0, 0.1);
        }
        let named: Vec<_> = (0..LINES).filter_map(|i| c.text.line(i)).filter(|l| l.drawn() && l.name.is_some()).collect();
        assert_eq!(named.len(), 1, "the first row alone");
        assert_eq!(named[0].name, Some((4, 3)));
        assert_eq!(c.name_hits.len(), 1, "{:?}", c.name_hits);
        let h = c.name_hits[0].clone();
        assert_eq!(h.name, "Ann");
        assert_eq!(h.rect[2] - h.rect[0], 24, "three letters of 8");
        let on = [(h.rect[0] + h.rect[2]) as f32 / 2.0, (h.rect[1] + h.rect[3]) as f32 / 2.0];
        c.hover(Some(on), 0);
        assert!(c.name_hit(on).is_some(), "the pointer over it: washed");
        assert!(c.press(on, (1.0, 1.0)));
        assert_eq!(c.release(false), Let::Name("Ann".into()));
        let beside = [h.rect[2] as f32 + 30.0, on[1]];
        assert!(c.name_at(beside).is_none());
        assert!(c.press(beside, (2.0, 2.0)));
        assert_eq!(c.release(false), Let::Click(2.0, 2.0), "the line beside it");
        c.click_names = false;
        c.draw(&v, &mut r, 0, 0.1);
        assert!(c.name_at(on).is_none());
        assert!(c.press(on, (3.0, 3.0)));
        assert_eq!(c.release(false), Let::Click(3.0, 3.0), "not clickable: the line's click");
    }

    /// A resize rewraps the history: the name stays on the line's first row.
    #[test]
    fn a_speakers_name_survives_a_rewrap() {
        let mut t = ChatText::new(462);
        let line = "Ann shouts: anyone selling a bone pick in freeport tonight";
        t.add_text_named(&crate::ui::wide(line), [1.0; 4], 0, width, &[], speaker(line, [63.0 / 255.0, 1.0, 63.0 / 255.0, 1.0]));
        t.rewrap(200, &width);
        let named: Vec<_> = (0..LINES).filter_map(|i| t.line(i)).filter(|l| l.drawn() && l.name.is_some()).map(|l| (plain(&l.text), l.name)).collect();
        assert_eq!(named.len(), 1, "{named:?}");
        assert!(named[0].0.starts_with("Ann shouts"), "{named:?}");
        assert_eq!(named[0].1, Some((0, 3)));
    }

    /// With the history held, left walks up through the links (the newest first,
    /// the view following one scrolled out of it) and right back down; past the
    /// newest none is lit and the view is on the newest lines again. Let go and
    /// opened again, none is lit: the walk is not kept. The controls: with no
    /// history held, or links off, nothing is lit.
    #[test]
    fn the_walk_goes_up_and_down_and_is_forgotten() {
        let mut c = WndChat::new();
        c.text.add_text_linked(&crate::ui::wide("Ann: Sword"), [1.0; 4], 0, width, &[link(5, 5, 1)]);
        for k in 0..8 {
            c.text.add_text(&crate::ui::wide(&format!("line {k}")), [1.0; 4], 0, width);
        }
        c.text.add_text_linked(&crate::ui::wide("Bo: Shield and Helm"), [1.0; 4], 0, width, &[link(4, 6, 2), link(15, 4, 3)]);
        let frame = |c: &mut WndChat| c.draw(&vui(), &mut Rows, 0, 0.016);
        frame(&mut c);
        assert!(!c.walk_older(), "no history held");
        c.set_scroll(1);
        frame(&mut c);
        c.show_links = false;
        assert!(!c.walk_older(), "links off");
        c.show_links = true;
        assert!(c.walk_older());
        assert_eq!(c.walked(), Some((3, "Helm".into())), "the newest first");
        assert!(c.walk_older());
        assert_eq!(c.walked(), Some((2, "Shield".into())));
        assert!(c.walk_older());
        assert_eq!(c.walked(), Some((1, "Sword".into())), "up the history");
        frame(&mut c);
        assert!(c.shown.iter().any(|r| r.seq == 0), "the view moved to hold it");
        assert!(c.link_hits.iter().any(|h| h.id == 1), "drawn where the view now is");
        c.cues.clear();
        assert!(!c.walk_older(), "the oldest");
        assert_eq!(c.cues, vec![9]);
        assert!(c.walk_newer() && c.walk_newer());
        assert_eq!(c.walked().map(|w| w.0), Some(3));
        assert!(c.walk_newer());
        assert!(!c.walking(), "past the newest: none");
        assert_eq!(c.bottom, c.text.end(), "the view on the newest lines");
        assert!(c.walk_older());
        c.set_scroll(0);
        assert!(!c.walking(), "let go: forgotten");
        c.set_scroll(1);
        assert!(!c.walking() && c.walked().is_none(), "opened again: none lit, the newest lines");
        assert_eq!(c.bottom, c.text.end());
    }

    /// The wheel steps the history wherever the pointer is while it is held
    /// (R2 or C); the control: not held, off the box it is the game's.
    #[test]
    fn the_wheel_steps_the_history_anywhere_while_held() {
        let mut c = with_lines(20);
        c.set_scroll(1);
        frame(&mut c, 0.016);
        let off = [-300.0, -300.0];
        assert!(!c.wheel(off, 1.0, false), "not held: the game's");
        assert!(c.wheel(off, 2.0, true), "held: anywhere");
        frame(&mut c, 0.016);
        assert_eq!(c.shown.first().unwrap().seq, 17, "two lines back");
    }
}
