//! The Board of Memories' form: a character its player was on a server before
//! this one, or an alt of one, all at once: the server (one to choose from, or
//! another's name typed), the name and, if it had one, the guild. The board's
//! window's companion (`memoryboard`, whose messages these are) and the client's
//! own, as it is.
//!
//! The server opens it when the player chooses Register a character or Add an
//! alt at the board, says what it begins with, and alone decides what it takes:
//! one it refuses stays up as it was filled in, with why, and one it takes
//! closes, the board's next box after it. A client without the form is asked in
//! boxes and chat lines, which were easily missed (the GM Jibrish, 2026-11-30:
//! "im hitting 'register a character' ... and nothing is happening").
//!
//! It is laid out as the mail's compose window, and a field's editor is its
//! (`edit_field`), named for the field. A field filled in moves on to the next.
//! A pointer uses what it is on at once.

use crate::editbox::{EditBox, EditUp};
use crate::gram::edit_field;
use crate::pointer::{Hits, key, rows_rect};
use crate::wholist::OptionList;
use net::stream::{Reader, Writer};
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// `OP_MEMORY_BOARD_DATA`'s first byte, from the server: the form to open, and
/// its answer. (`memoryboard::Board::recv` has the list's, 1.)
pub const OPEN: u8 = 2;
pub const ANSWER: u8 = 3;

/// And this client's: the form filled in.
const SEND: u8 = 3;

/// The fields, from the top, and Register under them.
const SERVER: i32 = 0;
const NAME: i32 = 1;
const GUILD: i32 = 2;
const REGISTER: i32 = 3;

/// Each field's label, what it says with nothing in it, and the most it holds.
const FIELDS: [(&str, &str, usize); 3] = [("Server", "(choose one)", 40), ("Character name", "(type it)", 20), ("Guild (optional)", "(none)", 40)];

/// The choice under the servers: one typed.
const ANOTHER: &str = "Another server";

/// The colour of what is wrong (the board's of a character claimed twice).
const WRONG: [f32; 4] = [0.75, 0.05, 0.05, 1.0];

const CENTER: [i32; 2] = [320, 190];

/// What the form is opened with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FormAsk {
    /// the row an alt is for, 0 a character of its own
    pub main: i64,
    /// that row's name, server and guild, "" none
    pub of: String,
    pub server: String,
    pub guild: String,
    /// the servers to choose from
    pub servers: Vec<String>,
}

impl FormAsk {
    /// The body (its first byte [`OPEN`]): a zigzag id and the name, server and
    /// guild of the row an alt is for, then a zigzag count and the servers, each
    /// string a u32 count and bytes. `None` for one cut short.
    pub fn read(data: &[u8]) -> Option<FormAsk> {
        let mut r = Reader::new(data);
        if r.u8() != OPEN {
            return None;
        }
        let main = r.signed();
        let mut words = [const { String::new() }; 3];
        for w in &mut words {
            *w = string(&mut r);
        }
        let [of, server, guild] = words;
        let mut servers = Vec::new();
        for _ in 0..r.signed().clamp(0, 64) {
            servers.push(string(&mut r));
        }
        (!r.error).then_some(FormAsk { main, of, server, guild, servers })
    }
}

fn string(r: &mut Reader) -> String {
    String::from_utf8_lossy(&r.string(256)).into_owned()
}

/// The answer's body (its first byte [`ANSWER`]): why the form was not taken, ""
/// it was. `None` for one cut short.
pub fn read_answer(data: &[u8]) -> Option<String> {
    let mut r = Reader::new(data);
    if r.u8() != ANSWER {
        return None;
    }
    let why = string(&mut r);
    (!r.error).then_some(why)
}

/// What the form asks of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum FormUp {
    Close,
    /// the message to send
    Send(Vec<u8>),
}

/// The form.
#[derive(Default)]
pub struct FormWnd {
    pub visible: bool,
    ask: FormAsk,
    sel: i32,
    /// what is in the fields
    words: [String; 3],
    /// what is wrong, "" nothing
    wrong: String,
    /// sent, and not answered yet
    waiting: bool,
    window: Window,
    options: OptionList,
    edit: EditBox,
    editing: bool,
    hits: Hits,
}

impl FormWnd {
    /// The form to fill in from `ask`, its window laid out with the next frame
    /// (`open`).
    pub fn start(&mut self, ask: FormAsk) {
        let words = [ask.server.clone(), String::new(), ask.guild.clone()];
        *self = FormWnd { visible: true, sel: if words[0].is_empty() { SERVER } else { NAME }, words, ask, ..FormWnd::default() };
    }

    /// The window, opened.
    pub fn open(&mut self, vui: &Vui, r: &dyn Raster) {
        self.window.init(vui, r, CENTER, 600, 14, 0);
        let title = if self.ask.main == 0 { "Register a character".to_string() } else { format!("Add an alt of {}", self.ask.of) };
        self.window.set_title(Some(&wide(&title)));
        self.window.open(true);
    }

    /// An edit box is up.
    pub fn typing(&self) -> bool {
        self.editing
    }

    /// The server's answer (`read_answer`): whether it was for this form, which a
    /// taken one closes and any other leaves as it was filled in, with why.
    pub fn answered(&mut self, why: &str) -> bool {
        let mine = self.visible && std::mem::take(&mut self.waiting);
        if mine {
            self.visible = !why.is_empty();
            self.wrong = why.to_string();
        }
        mine
    }

    /// A pointer at frame point `p`, where the keys go: the edit box's soft
    /// keyboard; the servers' choice taken, or off them closed (△); else a field
    /// or Register used at once (✕). The keys to press.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        if self.editing {
            return self.edit.point(p).flatten().into_iter().collect();
        }
        if self.options.visible {
            return self.options.point(p).map_or(vec![key::TRIANGLE], |k| k.into_iter().collect());
        }
        match self.hits.at(p) {
            Some(row) if !self.waiting => {
                self.sel = row;
                vec![key::CROSS]
            }
            _ => Vec::new(),
        }
    }

    /// The field's editor, on what is in it.
    fn type_in(&mut self, field: i32, text: &str, now: i64) {
        let (label, _, most) = FIELDS[field as usize];
        // a name is one word
        self.edit.set_allow_spaces(field != NAME);
        edit_field(&mut self.edit, 1, false, most + 1, CENTER, &wide(text), now);
        self.edit.title = wide(label);
        self.editing = true;
    }

    /// `text` is the field's, and the next one is selected when there is
    /// anything in it.
    fn fill(&mut self, field: i32, text: &str, now: i64) {
        let text = text.trim();
        self.words[field as usize] = text.to_string();
        self.wrong.clear();
        self.sel = field + !text.is_empty() as i32;
        self.window.reset_tick_pulse(now);
    }

    /// Register: the form sent, or the first field it must have selected.
    fn register(&mut self, cues: &mut Vec<i32>) -> Option<FormUp> {
        for (field, wrong) in [(SERVER, "Choose your old server first."), (NAME, "Type your old character's name first.")] {
            if self.words[field as usize].is_empty() {
                cues.push(9);
                self.sel = field;
                self.wrong = wrong.to_string();
                return None;
            }
        }
        cues.push(11);
        self.wrong.clear();
        self.waiting = true;
        let [server, name, guild] = &self.words;
        let mut w = Writer::op(net::session::OP_MEMORY_BOARD_DATA);
        w.u8(SEND).signed(self.ask.main).string(name.as_bytes()).string(server.as_bytes()).string(guild.as_bytes());
        Some(FormUp::Send(w.data))
    }

    /// A key: the edit box's, the servers', or the form's. Sent and not answered
    /// yet, it is only closed.
    pub fn key(&mut self, vui: &Vui, r: &mut dyn Raster, key: i32, down: bool, now: i64, cues: &mut Vec<i32>) -> Option<FormUp> {
        if self.editing {
            if !down {
                self.edit.key_up(key);
                return None;
            }
            match self.edit.key(vui, r, key, now, cues) {
                EditUp::Done(_) => {
                    self.editing = false;
                    let text = String::from_utf16_lossy(&self.edit.text);
                    self.fill(self.sel, &text, now);
                }
                EditUp::Cancel => self.editing = false,
                EditUp::None => {}
            }
            return None;
        }
        if !down {
            return None;
        }
        if self.options.visible {
            if let Some((at, true)) = self.options.key(key, now, cues) {
                match self.ask.servers.get(at as usize).cloned() {
                    Some(server) => self.fill(SERVER, &server, now),
                    None => {
                        // one typed before to change, not one of those chosen from
                        let typed = if self.ask.servers.contains(&self.words[0]) { String::new() } else { self.words[0].clone() };
                        self.type_in(SERVER, &typed, now);
                    }
                }
            }
            return None;
        }
        match key {
            27 | key::TRIANGLE => {
                cues.push(8);
                return Some(FormUp::Close);
            }
            _ if self.waiting => {}
            19 | key::UP | 20 | key::DOWN => {
                let to = self.sel + if matches!(key, 19 | key::UP) { -1 } else { 1 };
                if (SERVER..=REGISTER).contains(&to) {
                    self.sel = to;
                    self.window.reset_tick_pulse(now);
                    cues.push(11);
                } else {
                    cues.push(9);
                }
            }
            13 | key::CROSS if self.sel == REGISTER => return self.register(cues),
            13 | key::CROSS => {
                cues.push(11);
                if self.sel == SERVER {
                    let servers = self.ask.servers.iter().map(String::as_str).chain([ANOTHER]).map(wide).collect();
                    self.options.setup(vui, r, &wide("Which server?"), servers, CENTER, 300);
                    self.options.visible = true;
                    self.options.focus(vui, r);
                } else {
                    let text = self.words[self.sel as usize].clone();
                    self.type_in(self.sel, &text, now);
                }
            }
            _ => {}
        }
        None
    }

    /// The form: its fields, Register, what is wrong and the legend; then the
    /// servers or the edit box.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, now: i64, cues: &mut Vec<i32>) {
        crate::ui::window_backdrop(vui, r, 642);
        self.window.draw(vui, r);
        self.hits.clear();
        let width = self.window.size[0];
        let c = |on: bool| UI_COLORS[on as usize];
        let row = |field: i32| 1 + 2 * field;
        for (field, (label, empty, _)) in (SERVER..).zip(FIELDS) {
            self.window.text(vui, r, &wide(&format!("{}:", lang::text(label))), 40, row(field), c(self.sel == field), 0);
            let text = &self.words[field as usize];
            let (text, color) = if text.is_empty() { (empty, UI_COLORS[2]) } else { (text.as_str(), UI_COLORS[0]) };
            // what was typed; an empty field's hint is the client's
            let _keep = (!self.words[field as usize].is_empty()).then(lang::keep);
            self.window.text_box(vui, r, &wide(text), 205, row(field), width - 245, 1, color, 6);
        }
        self.window.text(vui, r, &wide("Register"), 40, row(REGISTER), c(self.sel == REGISTER), 0);
        for field in SERVER..=REGISTER {
            self.hits.push(rows_rect(&self.window, vui, r, 40, row(field), width - 80, 1), field);
        }
        let up = self.options.visible || self.editing || self.waiting;
        self.window.tick_r(vui, r, 36, row(self.sel), !up);
        let (note, color) = if self.waiting { ("Registering...", UI_COLORS[0]) } else { (self.wrong.as_str(), WRONG) };
        self.window.text_box(vui, r, &wide(note), 40, 9, width - 80, 3, color, 2);
        let word = |id: i32| vui.words.get(id, vui.language).to_string();
        self.window.text(vui, r, &wide(&format!("|x{}   |t{}", word(212), word(213))), 40, 13, UI_COLORS[0], 0);
        if self.options.visible {
            self.options.draw(vui, r);
        }
        if self.editing {
            self.edit.draw(vui, r, now, cues);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, Said, vui};

    /// What a form is opened with: a character's, with nothing filled in.
    pub(crate) fn ask() -> FormAsk {
        FormAsk { servers: ["Castle Lightwolf", "Marr's Fist", "Hodstock"].map(String::from).to_vec(), ..Default::default() }
    }

    /// 0x7ED9's body that opens the form, as go-eqoa-server writes it.
    pub(crate) fn opening(a: &FormAsk) -> Vec<u8> {
        let mut w = Writer::default();
        w.u8(2).signed(a.main);
        for s in [&a.of, &a.server, &a.guild] {
            w.string(s.as_bytes());
        }
        w.signed(a.servers.len() as i64);
        for s in &a.servers {
            w.string(s.as_bytes());
        }
        w.data
    }

    /// And the one that answers it.
    pub(crate) fn answer(why: &str) -> Vec<u8> {
        let mut w = Writer::default();
        w.u8(3).string(why.as_bytes());
        w.data
    }

    /// The form filled in, as go-eqoa-server reads it.
    pub(crate) fn sent(main: i64, name: &str, server: &str, guild: &str) -> Vec<u8> {
        let mut w = Writer::op(0x7ED9);
        w.u8(3).signed(main);
        for s in [name, server, guild] {
            w.string(s.as_bytes());
        }
        w.data
    }

    /// Both messages read whole. The controls: one cut short anywhere, and the
    /// other one or the list's, is none.
    #[test]
    fn the_messages_are_read_whole() {
        let alt = FormAsk { main: 300, of: "Xanadu".into(), server: "Hodstock".into(), guild: "Old Guard".into(), ..ask() };
        let (open, refused) = (opening(&alt), answer("No."));
        assert_eq!(FormAsk::read(&open), Some(alt));
        assert_eq!(FormAsk::read(&opening(&ask())), Some(ask()));
        assert_eq!((read_answer(&refused), read_answer(&answer(""))), (Some("No.".into()), Some(String::new())));
        for n in 0..open.len() {
            assert_eq!(FormAsk::read(&open[..n]), None, "the form cut at {n}");
        }
        for n in 0..refused.len() {
            assert_eq!(read_answer(&refused[..n]), None, "the answer cut at {n}");
        }
        assert_eq!((FormAsk::read(&refused), read_answer(&open)), (None, None));
        assert_eq!((FormAsk::read(&[1, 3, 0]), read_answer(&[1, 3, 0])), (None, None));
    }

    /// A form and what drives it, a frame drawn after each key.
    struct Driven {
        w: FormWnd,
        vui: Vui,
        cues: Vec<i32>,
    }

    impl Driven {
        fn new(a: FormAsk) -> Driven {
            let mut d = Driven { w: FormWnd::default(), vui: vui(), cues: Vec::new() };
            d.w.start(a);
            d.w.open(&d.vui, &NullRaster);
            d.draw();
            d
        }

        fn draw(&mut self) -> String {
            let mut said = Said::default();
            self.w.draw(&self.vui, &mut said, 0, &mut self.cues);
            said.0.join("|")
        }

        fn press(&mut self, k: i32) -> Option<FormUp> {
            let up = self.w.key(&self.vui, &mut NullRaster, k, true, 0, &mut self.cues);
            self.w.key(&self.vui, &mut NullRaster, k, false, 0, &mut self.cues);
            self.draw();
            up
        }

        fn text(&mut self, s: &str) {
            assert!(self.w.typing(), "nothing to type {s:?} in");
            for c in s.chars() {
                self.press(c as i32);
            }
            self.press(key::R2);
            assert!(!self.w.typing());
        }
    }

    /// By ✕ and typing alone, each field filled in going on to the next: the
    /// server chosen, the name typed (one word of at most 20), the guild typed
    /// (with spaces); then sent once, and only closed until it is answered. One
    /// refused stays as it was, with why, and is sent again changed; one taken
    /// closes. The control: an answer to nothing sent is not its own.
    #[test]
    fn it_is_filled_in_and_sent() {
        let mut d = Driven::new(ask());
        assert!(!d.w.answered("No.") && d.w.visible, "nothing sent");
        let drawn = d.draw();
        for s in ["Server:", "(choose one)", "Character name:", "(type it)", "Guild (optional):", "(none)", "Register"] {
            assert!(drawn.contains(s), "{s:?} in {drawn:?}");
        }
        d.press(key::CROSS);
        assert!(d.draw().contains("Castle Lightwolf|Marr's Fist|Hodstock|Another server"));
        d.press(key::DOWN);
        d.press(key::CROSS);
        assert_eq!((d.w.words[0].as_str(), d.w.sel), ("Marr's Fist", NAME));
        d.press(key::CROSS);
        assert_eq!(d.w.edit.title, wide("Character name"));
        d.text("Xan adu");
        assert_eq!((d.w.words[1].as_str(), d.w.sel), ("Xanadu", GUILD), "one word");
        d.press(key::CROSS);
        d.text("The Old Guard");
        assert_eq!((d.w.words[2].as_str(), d.w.sel), ("The Old Guard", REGISTER));
        assert_eq!(d.press(key::CROSS), Some(FormUp::Send(sent(0, "Xanadu", "Marr's Fist", "The Old Guard"))));
        assert!(d.draw().contains("Registering..."));
        for k in [key::CROSS, key::UP, 13] {
            assert_eq!((d.press(k), d.w.sel), (None, REGISTER), "sent once");
        }
        let middle = d.w.hits.middle_of(NAME).unwrap();
        assert!(d.w.point(middle).is_empty());

        assert!(d.w.answered("You already have Xanadu of Marr's Fist on the board.") && d.w.visible);
        let drawn = d.draw();
        assert!(drawn.contains("You already have Xanadu") && !drawn.contains("Registering"), "{drawn:?}");
        assert_eq!(d.w.words, ["Marr's Fist", "Xanadu", "The Old Guard"]);
        d.press(key::UP);
        d.press(key::UP);
        d.press(key::CROSS);
        for _ in 0.."Xanadu".len() {
            d.press(8);
        }
        d.text(&"a".repeat(25));
        assert_eq!((d.w.words[1].clone(), d.w.wrong.as_str()), ("a".repeat(20), ""), "at most 20, and no longer wrong");
        d.press(key::DOWN);
        assert_eq!(d.press(13), Some(FormUp::Send(sent(0, &"a".repeat(20), "Marr's Fist", "The Old Guard"))));
        assert!(d.w.answered("") && !d.w.visible);
    }

    /// The server and the name are needed, the guild is not: Register with one
    /// missing sends nothing, says which and selects it. An editor left, and one
    /// left empty, stay on the field; the form's ends are its ends; △ closes it,
    /// and the servers or an editor alone while they are up.
    #[test]
    fn only_the_guild_is_optional() {
        let mut d = Driven::new(ask());
        d.press(key::UP);
        assert_eq!((d.w.sel, d.cues.pop()), (SERVER, Some(9)));
        for _ in 0..4 {
            d.press(key::DOWN);
        }
        assert_eq!((d.w.sel, d.cues.pop()), (REGISTER, Some(9)));
        assert_eq!((d.press(key::CROSS), d.w.sel), (None, SERVER));
        assert!(d.draw().contains("Choose your old server first."));
        d.press(key::CROSS);
        assert_eq!(d.press(key::TRIANGLE), None, "the servers alone");
        assert!(!d.w.options.visible && d.w.visible && d.w.words[0].is_empty());
        d.press(key::CROSS);
        d.press(key::CROSS);
        d.press(key::CROSS);
        assert!(d.w.typing());
        assert_eq!((d.press(27), d.w.typing(), d.w.sel), (None, false, NAME), "the editor alone");
        d.press(key::CROSS);
        d.text("");
        assert_eq!(d.w.sel, NAME, "nothing typed");
        d.press(key::DOWN);
        d.press(key::DOWN);
        assert_eq!((d.press(key::CROSS), d.w.sel), (None, NAME));
        assert!(d.draw().contains("Type your old character's name first."));
        d.press(key::CROSS);
        d.text("Xanadu");
        d.press(key::DOWN);
        assert_eq!(d.press(key::CROSS), Some(FormUp::Send(sent(0, "Xanadu", "Castle Lightwolf", ""))), "no guild");
        assert_eq!(d.press(key::TRIANGLE), Some(FormUp::Close), "while it waits too");
    }

    /// Another server's name is typed, and typed again from what it was, where one
    /// chosen is not. An alt's form says whose, begins with that row's server and
    /// guild on the name, and is sent with its id. A form opened again has nothing
    /// of the one before.
    #[test]
    fn another_server_and_an_alt() {
        let alt = FormAsk { main: 300, of: "Xanadu".into(), server: "Elsewhere".into(), guild: "Old Guard".into(), ..ask() };
        let mut d = Driven::new(alt);
        assert!(d.draw().contains("Add an alt of Xanadu"));
        assert_eq!((d.w.sel, d.w.words.clone()), (NAME, ["Elsewhere", "", "Old Guard"].map(String::from)));
        d.press(key::UP);
        let another = |d: &mut Driven| {
            d.press(key::CROSS);
            for _ in 0..3 {
                d.press(key::DOWN);
            }
            d.press(key::CROSS);
            assert!(d.w.typing() && d.w.edit.title == wide("Server"));
        };
        another(&mut d);
        assert_eq!(d.w.edit.text, wide("Elsewhere"));
        d.text(" 2");
        assert_eq!((d.w.words[0].as_str(), d.w.sel), ("Elsewhere 2", NAME));
        d.press(key::CROSS);
        d.text("Xanalt");
        d.press(key::DOWN);
        assert_eq!(d.press(key::CROSS), Some(FormUp::Send(sent(300, "Xanalt", "Elsewhere 2", "Old Guard"))));

        d.w.start(ask());
        d.w.open(&d.vui, &NullRaster);
        assert!(d.draw().contains("Register a character") && d.w.words == [""; 3] && !d.w.waiting);
        d.press(key::CROSS);
        d.press(key::CROSS);
        d.press(key::UP);
        another(&mut d);
        assert!(d.w.edit.text.is_empty(), "one chosen is not typed from");
    }

    /// By the pointer, what it is on is used at once: a field's servers or its
    /// editor, a server, and Register, whatever was selected. Off the servers
    /// they close; off the form it does nothing.
    #[test]
    fn a_pointer_uses_what_it_is_on() {
        let mut d = Driven::new(ask());
        let click = |d: &mut Driven, row: i32| {
            let p = if d.w.options.visible { d.w.options.hits.middle_of(row) } else { d.w.hits.middle_of(row) };
            let keys = d.w.point(p.unwrap());
            assert_eq!(keys, [key::CROSS]);
            keys.into_iter().find_map(|k| d.press(k))
        };
        assert!(d.w.point([5.0, 5.0]).is_empty(), "off the form");
        click(&mut d, GUILD);
        assert_eq!(d.w.edit.title, wide("Guild (optional)"));
        d.text("Legacy");
        click(&mut d, SERVER);
        assert!(d.w.options.visible);
        assert_eq!(d.w.point([5.0, 5.0]), [key::TRIANGLE], "off the servers");
        click(&mut d, 2);
        assert_eq!(d.w.words[0], "Hodstock");
        click(&mut d, NAME);
        d.text("Xanadu");
        assert_eq!(click(&mut d, REGISTER), Some(FormUp::Send(sent(0, "Xanadu", "Hodstock", "Legacy"))));
    }
}
