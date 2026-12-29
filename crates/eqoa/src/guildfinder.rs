//! The guild list players browse and apply to (petition 7153: "a looking for
//! guild or guild list that lets you apply to one"), on a server that keeps one
//! (go-eqoa-server's offer, `net::session::OP_GUILD_FINDER`; the list and the
//! asks by `OP_GUILD_FINDER_DATA`). The client's own: the game has no such list.
//! Community > Guild > Find a Guild asks for it and opens the window, as the
//! server's answer to /guilds typed does.
//!
//! Ten rows of the guilds taking applications (name, members, how many on, the
//! master), the selection's recruiting message under them. ✕ (C on the
//! keyboard) on a row applies, or takes the application back. An officer's ○
//! turns to the applicants (✕: accept or decline) and □ has the guild's message
//! and whether it takes applications. The server judges every ask and says what
//! it did in the chat, then sends the list again.

use crate::editbox::{EditBox, EditUp};
use crate::gram::edit_field;
use crate::pointer::{Hits, MOVED, key, rows_rect};
use crate::startmenu::KeyFlash;
use crate::wholist::{OptionList, scroll, step};
use net::stream::{Reader, Writer};
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// The window's title and the start menu's entry: "Guild List" until
/// 2026-12-27, which the game's own entry beside it is called too, the members
/// of one's own guild (Live petition 7631; `lang::pack`'s RENAMED has the
/// packs' words for it).
pub const TITLE: &str = "Find a Guild";

/// The start menu's message for the entry (`startmenu::StartData::set_guild_list`):
/// the client's own.
pub const MSG_GUILD_LIST: u32 = 0x7E7D_0001;

/// The flags of a part of the list: its first, its last, the window to open.
const FIRST: u8 = 1;
const LAST: u8 = 2;
const SHOW: u8 = 4;
/// The standing in the first part: in a guild, an officer of it.
pub const IN_GUILD: u8 = 1;
pub const OFFICER: u8 = 2;
/// A row's kind.
const GUILD_ROW: u8 = 0;
const APPLICANT_ROW: u8 = 1;
/// What the window asks (the first byte of `OP_GUILD_FINDER_DATA` to the server).
const ASK_LIST: u8 = 1;
const ASK_APPLY: u8 = 2;
const ASK_UNAPPLY: u8 = 3;
const ASK_ACCEPT: u8 = 4;
const ASK_DECLINE: u8 = 5;
const ASK_MESSAGE: u8 = 6;
const ASK_OPEN: u8 = 7;
/// The longest recruiting message (the server's).
const MESSAGE_MOST: usize = 200;

/// A guild taking applications.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guild {
    pub id: u32,
    pub name: String,
    pub members: i64,
    pub online: i64,
    pub leader: String,
    pub message: String,
    /// this player has applied
    pub applied: bool,
}

/// Someone asking to join an officer's guild.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applicant {
    pub id: u32,
    pub name: String,
    pub level: i64,
    pub class: String,
    pub race: String,
    pub online: bool,
    /// when it applied ("2 days ago")
    pub ago: String,
}

/// This player's own guild, as the first part has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Head {
    pub standing: u8,
    pub own: String,
    pub message: String,
    /// it takes no applications
    pub closed: bool,
}

/// The list as the server sent it.
#[derive(Default)]
pub struct Finder {
    pub head: Head,
    pub guilds: Vec<Guild>,
    pub applicants: Vec<Applicant>,
    /// the parts come so far of one still coming
    parts: (Head, Vec<Guild>, Vec<Applicant>),
    /// the list asked for has not come yet
    pub waiting: bool,
}

impl Finder {
    /// `OP_GUILD_FINDER_DATA`'s body, a part: a u8 version (1), a u8 of flags,
    /// with the first a u8 of the standing, the guild's name and message and a
    /// u8 (1 closed), then a zigzag count and the rows: a u8 of its kind, then
    /// (a guild) a u32 id, its name, zigzag members and online, the master, the
    /// message, a u8 (1 applied), or (an applicant) a u32 character, its name, a
    /// zigzag level, its class, race, a u8 (1 on), when it applied. Strings are
    /// a u32 count and the bytes. Whether the window is to open; `None` for
    /// another version or a part cut short, which changes nothing.
    pub fn recv(&mut self, data: &[u8]) -> Option<bool> {
        let mut r = Reader::new(data);
        if r.u8() != 1 {
            return None;
        }
        let flags = r.u8();
        let s = |r: &mut Reader| String::from_utf8_lossy(&r.string(1024)).into_owned();
        let head = (flags & FIRST != 0).then(|| {
            let standing = r.u8();
            let own = s(&mut r);
            let message = s(&mut r);
            Head { standing, own, message, closed: r.u8() != 0 }
        });
        let n = r.signed();
        let (mut guilds, mut applicants) = (Vec::new(), Vec::new());
        for _ in 0..n.clamp(0, 4096) {
            match r.u8() {
                GUILD_ROW => {
                    let id = r.u32();
                    let name = s(&mut r);
                    let (members, online) = (r.signed(), r.signed());
                    let leader = s(&mut r);
                    let message = s(&mut r);
                    guilds.push(Guild { id, name, members, online, leader, message, applied: r.u8() & 1 != 0 });
                }
                APPLICANT_ROW => {
                    let id = r.u32();
                    let name = s(&mut r);
                    let level = r.signed();
                    let class = s(&mut r);
                    let race = s(&mut r);
                    let online = r.u8() != 0;
                    applicants.push(Applicant { id, name, level, class, race, online, ago: s(&mut r) });
                }
                _ => return None,
            }
            if r.error {
                break;
            }
        }
        if r.error {
            return None;
        }
        if let Some(h) = head {
            self.parts = (h, Vec::new(), Vec::new());
        }
        self.parts.1.append(&mut guilds);
        self.parts.2.append(&mut applicants);
        let open = flags & SHOW != 0;
        if open {
            (self.head, self.guilds, self.applicants) = Default::default();
        }
        self.waiting = (self.waiting || open) && flags & LAST == 0;
        if flags & LAST != 0 {
            (self.head, self.guilds, self.applicants) = std::mem::take(&mut self.parts);
        }
        Some(open)
    }
}

fn ask(kind: u8, body: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::op(net::session::OP_GUILD_FINDER_DATA);
    w.u8(kind);
    body(&mut w);
    w.data
}

/// The ask for the list again.
pub fn ask_list() -> Vec<u8> {
    ask(ASK_LIST, |_| {})
}

/// What the window asks of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum FinderUp {
    Close,
    Refresh,
    Apply(u32),
    Unapply(u32),
    Accept(u32),
    Decline(u32),
    Message(String),
    Open(bool),
}

impl FinderUp {
    /// The ask it sends, `None` for the window's close.
    pub fn ask(&self) -> Option<Vec<u8>> {
        let id = |kind, id: u32| {
            ask(kind, |w| {
                w.u32(id);
            })
        };
        Some(match self {
            FinderUp::Close => return None,
            FinderUp::Refresh => ask_list(),
            FinderUp::Apply(g) => id(ASK_APPLY, *g),
            FinderUp::Unapply(g) => id(ASK_UNAPPLY, *g),
            FinderUp::Accept(c) => id(ASK_ACCEPT, *c),
            FinderUp::Decline(c) => id(ASK_DECLINE, *c),
            FinderUp::Message(text) => ask(ASK_MESSAGE, |w| {
                w.wide(text);
            }),
            FinderUp::Open(on) => ask(ASK_OPEN, |w| {
                w.u8(*on as u8);
            }),
        })
    }
}

/// What a popup's line does.
#[derive(Clone, Debug, PartialEq)]
enum Choice {
    Up(FinderUp),
    /// the applicants, or back to the guilds
    Applicants(bool),
    /// the guild's message typed
    Message,
}

/// The hit of the line under the rows.
const STATUS: i32 = -2;

/// The window.
#[derive(Default)]
pub struct FinderWnd {
    sel: i32,
    top: i32,
    /// the applicants shown, not the guilds (an officer's)
    applicants: bool,
    window: Window,
    options: OptionList,
    choices: Vec<Choice>,
    flash: KeyFlash,
    hits: Hits,
    now: i64,
    edit: EditBox,
    editing: bool,
}

impl FinderWnd {
    /// The window opened on the guilds.
    pub fn open(&mut self, vui: &Vui, r: &dyn Raster) {
        *self = FinderWnd::default();
        self.window.init(vui, r, [320, 190], 600, 16, 0);
        self.window.set_title(Some(&wide(TITLE)));
        self.window.open(true);
    }

    /// The edit box is up.
    pub fn typing(&self) -> bool {
        self.editing
    }

    /// The applicants are shown (an officer's alone: a demotion goes back).
    fn showing_applicants(&mut self, f: &Finder) -> bool {
        if f.head.standing & OFFICER == 0 {
            self.applicants = false;
        }
        self.applicants
    }

    fn count(&mut self, f: &Finder) -> i32 {
        if self.showing_applicants(f) { f.applicants.len() as i32 } else { f.guilds.len() as i32 }
    }

    /// `choices` asked for in the popup, under `title`.
    fn choose(&mut self, vui: &Vui, r: &dyn Raster, title: &str, choices: Vec<(String, Choice)>) {
        let (lines, choices): (Vec<_>, Vec<_>) = choices.into_iter().map(|(s, c)| (wide(&s), c)).unzip();
        self.choices = choices;
        self.options.setup(vui, r, &wide(title), lines, [320, 190], 300);
        self.options.visible = true;
        self.options.focus(vui, r);
    }

    fn turn(&mut self, applicants: bool) {
        self.applicants = applicants;
        (self.sel, self.top) = (0, 0);
    }

    /// The selected row's popup (✕): none for a row nothing is to be done with.
    fn row_menu(&mut self, vui: &Vui, r: &dyn Raster, f: &Finder, cues: &mut Vec<i32>) {
        let at = self.sel.max(0) as usize;
        if self.showing_applicants(f) {
            let Some(a) = f.applicants.get(at) else { return };
            cues.push(11);
            let choices = vec![("Accept".to_string(), Choice::Up(FinderUp::Accept(a.id))), ("Decline".to_string(), Choice::Up(FinderUp::Decline(a.id)))];
            self.choose(vui, r, &a.name, choices);
            return;
        }
        let Some(g) = f.guilds.get(at) else { return };
        let choice = if g.applied {
            ("Take back my application", Choice::Up(FinderUp::Unapply(g.id)))
        } else if f.head.standing & IN_GUILD == 0 {
            ("Apply to join", Choice::Up(FinderUp::Apply(g.id)))
        } else {
            cues.push(9);
            return;
        };
        cues.push(11);
        self.choose(vui, r, &g.name, vec![(choice.0.to_string(), choice.1)]);
    }

    /// □: the officer's guild, or the list read again.
    fn menu(&mut self, vui: &Vui, r: &dyn Raster, f: &Finder) {
        let mut choices = Vec::new();
        let officer = f.head.standing & OFFICER != 0;
        if officer {
            let applicants = self.showing_applicants(f);
            let turn = if applicants { "The guild list".to_string() } else { format!("Applicants ({})", f.applicants.len()) };
            choices.push((turn, Choice::Applicants(!applicants)));
            choices.push(("Set our message".to_string(), Choice::Message));
            let open = if f.head.closed { "Take applications" } else { "Stop taking applications" };
            choices.push((open.to_string(), Choice::Up(FinderUp::Open(f.head.closed))));
        }
        choices.push(("Read the list again".to_string(), Choice::Up(FinderUp::Refresh)));
        let title = if officer { f.head.own.as_str() } else { TITLE };
        self.choose(vui, r, title, choices);
    }

    /// A pointer at frame point `p`, where the keys go: the edit box's soft
    /// keyboard; the popup's choice taken, or off it the popup closed (△); else
    /// a row is selected and the selected one's popup opened (✕), and the line
    /// under the rows is □. The keys to press.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        if self.editing {
            return self.edit.point(p).flatten().into_iter().collect();
        }
        if self.options.visible {
            return self.options.point(p).map_or(vec![key::TRIANGLE], |k| k.into_iter().collect());
        }
        match self.hits.at(p) {
            Some(STATUS) => vec![key::SQUARE],
            Some(row) if row == self.sel => vec![key::CROSS],
            Some(row) => {
                self.sel = row;
                self.window.reset_tick_pulse(self.now);
                vec![MOVED]
            }
            None => Vec::new(),
        }
    }

    /// A key: the edit box's, the popup's, or the list's.
    pub fn key(&mut self, vui: &Vui, r: &mut dyn Raster, f: &Finder, key: i32, down: bool, now: i64, cues: &mut Vec<i32>) -> Option<FinderUp> {
        if self.editing {
            if !down {
                self.edit.key_up(key);
                return None;
            }
            match self.edit.key(vui, r, key, now, cues) {
                EditUp::Done(_) => {
                    self.editing = false;
                    return Some(FinderUp::Message(String::from_utf16_lossy(&self.edit.text).trim().to_string()));
                }
                EditUp::Cancel => self.editing = false,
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
                Choice::Up(up) => return Some(up),
                Choice::Applicants(on) => self.turn(on),
                Choice::Message => {
                    edit_field(&mut self.edit, 3, false, MESSAGE_MOST, [320, 190], &wide(&f.head.message), now);
                    self.editing = true;
                }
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
                if self.showing_applicants(f) {
                    self.turn(false);
                } else {
                    return Some(FinderUp::Close);
                }
            }
            13 | key::CROSS => self.row_menu(vui, r, f, cues),
            81 | 113 | key::SQUARE => {
                cues.push(11);
                self.menu(vui, r, f);
            }
            key::CIRCLE => {
                if f.head.standing & OFFICER != 0 {
                    let applicants = self.showing_applicants(f);
                    self.turn(!applicants);
                    self.window.reset_tick_pulse(now);
                    cues.push(11);
                }
            }
            _ => {}
        }
        None
    }

    /// The line under the rows.
    fn status(&mut self, f: &Finder) -> String {
        if lang::on() {
            // each a sentence of its own: another language's order is not English's
            let applicants = lang::fill("Applicants to {}: {}", &[&f.head.own, &f.applicants.len().to_string()]);
            if self.showing_applicants(f) {
                return applicants;
            }
            let s = lang::fill("Guilds taking applications: {}", &[&f.guilds.len().to_string()]);
            return if f.head.standing & OFFICER != 0 {
                format!("{s}. {applicants}")
            } else if f.head.standing & IN_GUILD != 0 {
                format!("{s}. {}", lang::fill("You are in {}", &[&f.head.own]))
            } else {
                s
            };
        }
        if self.showing_applicants(f) {
            let n = f.applicants.len();
            return format!("{n} {} to {}", if n == 1 { "applicant" } else { "applicants" }, f.head.own);
        }
        let n = f.guilds.len();
        let mut s = format!("{n} {} applications", if n == 1 { "guild takes" } else { "guilds take" });
        if f.head.standing & OFFICER != 0 {
            s += &format!(". Applicants to {}: {}", f.head.own, f.applicants.len());
        } else if f.head.standing & IN_GUILD != 0 {
            s += &format!(". You are in {}", f.head.own);
        }
        s
    }

    /// The window: the headings, ten rows, the status line, what the selection
    /// says and the legend; then the popup or the edit box.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, f: &Finder, now: i64, cues: &mut Vec<i32>) {
        self.now = now;
        self.hits.clear();
        let applicants = self.showing_applicants(f);
        let n = self.count(f);
        let t = scroll(&mut self.sel, &mut self.top, n);
        crate::ui::window_backdrop(vui, r, 642);
        self.window.draw(vui, r);
        let width = self.window.size[0];
        self.window.draw_frame_vscroll(vui, r, 30, 1, width - 65, 10, t);
        let x: &[i32] = if applicants { &[50, 195, 245, 360, 465, width - 40] } else { &[50, 270, 370, 455, width - 40] };
        let titles: &[&str] = if applicants { &["Name", "Level", "Class", "Race", "Applied"] } else { &["Guild", "Members", "Online", "Leader"] };
        for (k, title) in titles.iter().enumerate() {
            self.window.text_box(vui, r, &wide(title), x[k], 0, x[k + 1] - x[k], 1, UI_COLORS[0], 0);
        }
        if n == 0 {
            let s = match (f.waiting, applicants) {
                (true, _) => "Reading the list...",
                (_, true) => "No one is asking to join.",
                _ => "No guild is taking applications yet.",
            };
            self.window.text_box(vui, r, &wide(s), x[0], 1, x[x.len() - 1] - x[0], 1, UI_COLORS[0], 0);
        }
        let up = self.options.visible || self.editing;
        for (row, i) in (1..11).zip(self.top..n) {
            let c = UI_COLORS[(i == self.sel) as usize];
            let (cells, dim): (Vec<String>, bool) = if applicants {
                let a = &f.applicants[i as usize];
                (vec![a.name.clone(), a.level.to_string(), lang::text(&a.class).into_owned(), lang::text(&a.race).into_owned(), lang::server(&a.ago).into_owned()], !a.online)
            } else {
                let g = &f.guilds[i as usize];
                let name = if g.applied { lang::fill("{} (applied)", &[&g.name]) } else { g.name.clone() };
                (vec![name, g.members.to_string(), g.online.to_string(), g.leader.clone()], false)
            };
            for (k, s) in cells.iter().enumerate() {
                let c = if dim && k == 0 && i != self.sel { UI_COLORS[2] } else { c };
                lang::plain(|| self.window.text_box(vui, r, &wide(s), x[k], row, x[k + 1] - x[k] - 5, 1, c, 2));
            }
            self.hits.push(rows_rect(&self.window, vui, r, x[0], row, x[x.len() - 1] - x[0], 1), i);
            if i == self.sel {
                self.window.tick_r(vui, r, 46, row, !up);
            }
        }
        let status = self.status(f);
        lang::plain(|| self.window.text_box(vui, r, &wide(&status), 30, 11, width - 60, 1, UI_COLORS[1], 2));
        self.hits.push(rows_rect(&self.window, vui, r, 30, 11, width - 60, 1), STATUS);
        let at = self.sel.max(0) as usize;
        if applicants {
            if let Some(a) = f.applicants.get(at) {
                let on = if a.online { "on now" } else { "not on" };
                let who = lang::fill("{}, level {} {} {}: {}.", &[&a.name, &a.level.to_string(), &lang::text(&a.race), &lang::text(&a.class), &lang::text(on)]);
                lang::plain(|| self.window.text_box(vui, r, &wide(&who), 30, 12, width - 60, 1, UI_COLORS[0], 2));
            }
            let ours = if f.head.closed {
                lang::text("Our guild takes no applications.").into_owned()
            } else if f.head.message.is_empty() {
                lang::text("Our message: (none). |sSet one.").into_owned()
            } else {
                lang::fill("Our message: {}", &[&f.head.message])
            };
            lang::plain(|| self.window.text_box(vui, r, &wide(&ours), 30, 13, width - 60, 2, UI_COLORS[0], 2));
        } else if let Some(g) = f.guilds.get(at) {
            let says = if g.message.is_empty() { lang::text("(no message)").into_owned() } else { g.message.clone() };
            lang::plain(|| self.window.text_box(vui, r, &wide(&says), 30, 12, width - 60, 3, UI_COLORS[0], 2));
        }
        let word = |id: i32| vui.words.get(id, vui.language).to_string();
        let turn = match (f.head.standing & OFFICER != 0, applicants) {
            (true, false) => format!("   |c{}", lang::text("Applicants")),
            (true, true) => format!("   |c{}", lang::text("Guilds")),
            _ => String::new(),
        };
        let legend = format!("|x{}   |t{}   |s{}{turn}", word(212), word(161), lang::text("More"));
        self.window.text_box(vui, r, &wide(&legend), 30, 15, width - 60, 1, UI_COLORS[0], 0);
        if self.options.visible {
            self.options.draw(vui, r);
        }
        if self.editing {
            self.edit.draw(vui, r, now, cues);
        }
        step(&mut self.flash, &mut self.sel, n, &mut self.window, now, cues);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, mid, vui};

    fn head(standing: u8) -> Head {
        Head { standing, own: "Old Guard".into(), message: "Hi".into(), closed: false }
    }

    pub(crate) fn guild(id: u32, name: &str, applied: bool) -> Guild {
        Guild { id, name: name.into(), members: 3, online: 1, leader: "Dab".into(), message: "Come".into(), applied }
    }

    pub(crate) fn applicant(id: u32, name: &str) -> Applicant {
        Applicant { id, name: name.into(), level: 12, class: "Wizard".into(), race: "Erudite".into(), online: false, ago: "2 days ago".into() }
    }

    /// 0x7E7D's body as go-eqoa-server writes it (handlers/guildfinder.go's
    /// sendFinderPart).
    pub(crate) fn part(flags: u8, h: &Head, guilds: &[Guild], apps: &[Applicant]) -> Vec<u8> {
        let mut w = Writer::default();
        w.u8(1).u8(flags);
        if flags & FIRST != 0 {
            w.u8(h.standing).string(h.own.as_bytes()).string(h.message.as_bytes()).u8(h.closed as u8);
        }
        w.signed((guilds.len() + apps.len()) as i64);
        for a in apps {
            w.u8(APPLICANT_ROW).u32(a.id).string(a.name.as_bytes()).signed(a.level).string(a.class.as_bytes()).string(a.race.as_bytes()).u8(a.online as u8).string(a.ago.as_bytes());
        }
        for g in guilds {
            w.u8(GUILD_ROW).u32(g.id).string(g.name.as_bytes()).signed(g.members).signed(g.online).string(g.leader.as_bytes()).string(g.message.as_bytes()).u8(g.applied as u8);
        }
        w.data
    }

    /// The list is kept once its last part comes, the one before shown until
    /// then (but by a window opened, which waits); a new first part drops one
    /// half come. The controls: another version, and a part cut short anywhere,
    /// change nothing.
    #[test]
    fn the_parts_make_the_list() {
        let (guilds, apps) = (vec![guild(1, "Beta", false), guild(2, "Gamma", true)], vec![applicant(7, "Ann")]);
        let h = head(IN_GUILD | OFFICER);
        let mut f = Finder::default();
        assert_eq!(f.recv(&part(FIRST | SHOW, &h, &guilds[..1], &apps)), Some(true));
        assert!(f.guilds.is_empty() && f.waiting);
        assert_eq!(f.recv(&part(LAST, &h, &guilds[1..], &[])), Some(false));
        assert!(f.head == h && f.guilds == guilds && f.applicants == apps && !f.waiting);
        assert_eq!(f.recv(&part(FIRST, &h, &guilds[..1], &[])), Some(false));
        assert_eq!(f.guilds, guilds, "shown until the new one is whole");
        let whole = part(FIRST | LAST | SHOW, &h, &guilds, &apps);
        for n in 0..whole.len() {
            assert_eq!(f.recv(&whole[..n]), None, "cut at {n}");
        }
        let mut other = whole.clone();
        other[0] = 2;
        assert_eq!(f.recv(&other), None);
        assert_eq!(f.recv(&whole), Some(true));
        assert!(f.guilds == guilds && f.applicants == apps && !f.waiting);
    }

    /// The asks as the server reads them.
    #[test]
    fn the_asks_are_the_servers() {
        assert_eq!(ask_list(), [0x7D, 0x7E, 1]);
        assert_eq!(FinderUp::Apply(0x0102).ask(), Some(vec![0x7D, 0x7E, 2, 2, 1, 0, 0]));
        assert_eq!(FinderUp::Unapply(5).ask(), Some(vec![0x7D, 0x7E, 3, 5, 0, 0, 0]));
        assert_eq!(FinderUp::Accept(6).ask(), Some(vec![0x7D, 0x7E, 4, 6, 0, 0, 0]));
        assert_eq!(FinderUp::Decline(6).ask(), Some(vec![0x7D, 0x7E, 5, 6, 0, 0, 0]));
        assert_eq!(FinderUp::Message("Hi".into()).ask(), Some(vec![0x7D, 0x7E, 6, 2, 0, 0, 0, b'H', 0, b'i', 0]));
        assert_eq!(FinderUp::Open(true).ask(), Some(vec![0x7D, 0x7E, 7, 1]));
        assert_eq!(FinderUp::Close.ask(), None);
    }

    /// By the keys: ✕ applies, or takes an application back, and does nothing
    /// for one in a guild; an officer's ○ turns to the applicants, ✕ accepts or
    /// declines, □ sets the message and takes applications or not; △ goes back
    /// to the guilds, then closes. The controls: no row, no popup, and a
    /// player who is not an officer has no applicants to turn to.
    #[test]
    fn the_keys_apply_and_answer() {
        let (vui, mut r) = (vui(), NullRaster);
        let (mut w, mut cues) = (FinderWnd::default(), Vec::new());
        w.open(&vui, &r);
        let mut f = Finder { guilds: vec![guild(1, "Beta", false), guild(2, "Gamma", true)], ..Default::default() };
        let press = |w: &mut FinderWnd, f: &Finder, r: &mut NullRaster, cues: &mut Vec<i32>, k: i32| {
            let up = w.key(&vui, r, f, k, true, 0, cues);
            w.key(&vui, r, f, k, false, 0, cues);
            w.draw(&vui, r, f, 0, cues);
            up
        };
        w.draw(&vui, &mut r, &f, 0, &mut cues);
        press(&mut w, &f, &mut r, &mut cues, key::CROSS);
        assert_eq!(w.choices, [Choice::Up(FinderUp::Apply(1))]);
        assert_eq!(press(&mut w, &f, &mut r, &mut cues, key::CROSS), Some(FinderUp::Apply(1)));
        press(&mut w, &f, &mut r, &mut cues, key::DOWN);
        press(&mut w, &f, &mut r, &mut cues, key::CROSS);
        assert_eq!(press(&mut w, &f, &mut r, &mut cues, key::CROSS), Some(FinderUp::Unapply(2)));
        press(&mut w, &f, &mut r, &mut cues, key::CIRCLE);
        assert!(!w.applicants, "not an officer: no applicants");
        f.head = head(IN_GUILD);
        press(&mut w, &f, &mut r, &mut cues, key::UP);
        press(&mut w, &f, &mut r, &mut cues, key::CROSS);
        assert!(!w.options.visible, "in a guild: nothing to apply to");
        press(&mut w, &f, &mut r, &mut cues, key::SQUARE);
        assert_eq!(w.choices, [Choice::Up(FinderUp::Refresh)], "a member's");
        press(&mut w, &f, &mut r, &mut cues, key::TRIANGLE);
        f.head = head(IN_GUILD | OFFICER);
        f.applicants = vec![applicant(7, "Ann"), applicant(8, "Bo")];
        press(&mut w, &f, &mut r, &mut cues, key::CIRCLE);
        assert!(w.applicants);
        press(&mut w, &f, &mut r, &mut cues, key::DOWN);
        press(&mut w, &f, &mut r, &mut cues, key::CROSS);
        assert_eq!(press(&mut w, &f, &mut r, &mut cues, key::CROSS), Some(FinderUp::Accept(8)));
        press(&mut w, &f, &mut r, &mut cues, key::CROSS);
        press(&mut w, &f, &mut r, &mut cues, key::DOWN);
        assert_eq!(press(&mut w, &f, &mut r, &mut cues, key::CROSS), Some(FinderUp::Decline(8)));
        assert_eq!(press(&mut w, &f, &mut r, &mut cues, key::TRIANGLE), None, "back to the guilds");
        assert!(!w.applicants);
        press(&mut w, &f, &mut r, &mut cues, key::SQUARE);
        press(&mut w, &f, &mut r, &mut cues, key::DOWN);
        press(&mut w, &f, &mut r, &mut cues, key::CROSS);
        assert!(w.typing(), "Set our message");
        for c in "!".chars() {
            press(&mut w, &f, &mut r, &mut cues, c as i32);
        }
        assert_eq!(press(&mut w, &f, &mut r, &mut cues, key::R2), Some(FinderUp::Message("Hi!".into())));
        assert!(!w.typing());
        press(&mut w, &f, &mut r, &mut cues, key::SQUARE);
        for _ in 0..2 {
            press(&mut w, &f, &mut r, &mut cues, key::DOWN);
        }
        assert_eq!(press(&mut w, &f, &mut r, &mut cues, key::CROSS), Some(FinderUp::Open(false)));
        assert_eq!(press(&mut w, &f, &mut r, &mut cues, key::TRIANGLE), Some(FinderUp::Close));
        let empty = Finder::default();
        w.draw(&vui, &mut r, &empty, 0, &mut cues);
        assert_eq!(w.key(&vui, &mut r, &empty, key::CROSS, true, 0, &mut cues), None);
        assert!(!w.options.visible, "no row, no popup");
    }

    /// By the pointer: a row selected, then its popup opened; off the popup
    /// closed; the line under the rows is □.
    #[test]
    fn a_pointer_selects_and_applies() {
        let (vui, mut r) = (vui(), NullRaster);
        let (mut w, mut cues) = (FinderWnd::default(), Vec::new());
        let f = Finder { guilds: vec![guild(1, "Beta", false), guild(2, "Gamma", false)], ..Default::default() };
        w.open(&vui, &r);
        w.draw(&vui, &mut r, &f, 0, &mut cues);
        let at = |w: &FinderWnd, x: i32, row: i32| mid(rows_rect(&w.window, &vui, &NullRaster, x, row, 60, 1));
        let p = at(&w, 60, 2);
        assert_eq!(w.point(p), [MOVED]);
        assert_eq!((w.sel, w.point(p)), (1, vec![key::CROSS]));
        assert!(w.point([5.0, 5.0]).is_empty());
        assert_eq!(w.point(at(&w, 60, 11)), [key::SQUARE]);
        w.key(&vui, &mut r, &f, key::SQUARE, true, 0, &mut cues);
        w.draw(&vui, &mut r, &f, 0, &mut cues);
        assert!(w.options.visible);
        assert_eq!(w.point([5.0, 5.0]), [key::TRIANGLE], "off the popup");
    }

    /// In a language: the status is its own sentences, and what players wrote
    /// (a guild named as one of the client's strings is, its message) stays as
    /// it is. The control: English is as it was.
    #[test]
    fn a_language_has_whole_sentences_and_players_their_words() {
        let f = Finder { head: Head { standing: OFFICER | IN_GUILD, own: "Bank".into(), message: "Bank".into(), closed: false }, guilds: vec![guild(1, "Bank", false)], applicants: vec![applicant(7, "Ann")], ..Default::default() };
        let mut w = FinderWnd::default();
        assert_eq!(w.status(&f), "1 guild takes applications. Applicants to Bank: 1");
        let _l = lang::testing("xx", "u\tBank\tBanco\nu\tApplicants to {}: {}\tPiden entrar en {}: {}\nu\tGuilds taking applications: {}\tGremios: {}\n");
        assert_eq!(w.status(&f), "Gremios: 1. Piden entrar en Bank: 1");
        // when one asked is the server's words, a pattern of its own
        let (vui, mut said) = (vui(), crate::pointer::testing::Said::default());
        w.open(&vui, &said);
        w.applicants = true;
        w.draw(&vui, &mut said, &f, 0, &mut Vec::new());
        assert!(said.0.iter().any(|s| s == "2 days ago"));
        drop(_l);
        let _l = lang::testing("xx", "s\t{} days ago\thace {} d\u{ed}as\n");
        said.0.clear();
        w.draw(&vui, &mut said, &f, 0, &mut Vec::new());
        assert!(said.0.iter().any(|s| s == "hace 2 d\u{ed}as"), "{:?}", said.0);
    }
}
