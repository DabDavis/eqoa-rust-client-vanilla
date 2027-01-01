//! `VIWndEdit` (CLIENT `viwndedit.cpp`): the text editor a dozen start-menu
//! entries open (`VIWndGame` mode 2) — its title bar, frame and text box,
//! word-wrapped at 389 pixels with a blinking caret, and below it either the
//! pad's soft keyboard (6 rows of 11) or, with a USB keyboard and the
//! compact option, a one-line legend. A keyboard types into either.
//!
//! Which face is the game's one static, `sPadOnly`, set each frame from
//! `gKeyboardAttached` and the options' Soft Keyboard ([`set_pad_only`]): a
//! keyboard in use with the option on shows the compact face (the default
//! here, `EQOA_SOFT_KEYBOARD=1` turns the option off); a pad or the touch
//! screen in use shows the soft keyboard, driven by the d-pad, X, square
//! (back) and circle (space) (on a keyboard: the arrows, E, Backspace and
//! Space). Square backs on the compact face too, the client's own: a
//! controller sees that face once a keyboard's key was pressed.
//!
//! The client's own: the chat line's item links (`itemlink`, `TextLink`), each
//! an item's name drawn in the links' purple and kept one unit: the caret
//! steps over it, typing never lands inside it, and Backspace at its end takes
//! it whole (`insert_link`).

use vi::ui::{FrameParam, Raster, Vui, wide};

/// `sKeys`: the soft keyboard. A letter or digit types itself; 1..16 are
/// the special keys; 0 is no key. Cell 64 is the newline key, 6 while the
/// editor is multi-line.
const KEYS: [u8; 66] = [
    b'A', b'B', b'C', b'D', b'E', b'1', b'2', b'3', b'+', b'@', 5, //
    b'F', b'G', b'H', b'I', b'J', b'4', b'5', b'6', 11, 12, b'.', //
    b'K', b'L', b'M', b'N', b'O', b'7', b'8', b'9', b'*', 15, b'?', //
    b'P', b'Q', b'R', b'S', b'T', 2, b'0', b'%', b'/', b';', b'!', //
    b'U', b'V', b'W', b'X', b'Y', 1, 3, 7, b'=', b':', 5, //
    b'Z', 14, 16, 13, b'(', b')', 9, 8, 10, 0, 0,
];

/// `sPadOnly`: the compact face, no soft keyboard (1 in the game's image).
static PAD_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

#[cfg(test)]
thread_local! {
    static TEST_PAD_ONLY: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// `sPadOnly`, as `OnDrawSelf` sets it every frame: `gKeyboardAttached`
/// and the options' Soft Keyboard (`m_x91`).
pub fn set_pad_only(compact: bool) {
    #[cfg(test)]
    TEST_PAD_ONLY.set(Some(compact));
    PAD_ONLY.store(compact, std::sync::atomic::Ordering::Relaxed);
}

/// `gKeyboardAttached` as the PS2 has it: a keyboard is plugged in, whichever
/// of it and the pad was pressed last. Here: a key of a keyboard has been
/// pressed since the touch screen was last touched (`keyboard_pressed`,
/// `screen_touched`). A GM's petition 1633: with Keyboard set to
/// Compact, Enter opened the compact face but the controller's R3 the soft
/// keyboard, the pad's press read as no keyboard at all.
static KEYBOARD_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A keyboard's key was pressed: one is at hand from now on.
pub fn keyboard_pressed() {
    KEYBOARD_SEEN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The touch screen was touched: a phone's or a tablet's, no keyboard at hand
/// until a key is pressed again.
pub fn screen_touched() {
    KEYBOARD_SEEN.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// The face the options' Keyboard asks for (`set_pad_only`'s argument): the
/// compact face with Compact chosen and a keyboard at hand, whether the last
/// key (`last_keyboard`) was the keyboard's or a controller's.
pub fn compact_face(last_keyboard: bool, compact: bool) -> bool {
    // (a one-handed layout with no letters keeps the keys on the screen)
    compact && !crate::onehand::screen_keyboard() && (last_keyboard || KEYBOARD_SEEN.load(std::sync::atomic::Ordering::Relaxed))
}

/// The compact face is showing.
pub fn pad_only() -> bool {
    // a test's own face, whatever tests beside it set
    #[cfg(test)]
    if let Some(compact) = TEST_PAD_ONLY.get() {
        return compact;
    }
    PAD_ONLY.load(std::sync::atomic::Ordering::Relaxed)
}

/// The default character set for paste and item names:
/// what `OnKeyDown` types and what `sKeys` holds (`*` is the soft keyboard's
/// alone). Chat allows more punctuation, but never `|`, which can bring a
/// console down. Its text box draws `|x` as a button's glyph, so a run of them
/// has no width, the line never wraps, and `VIUIWindow::TextBox` writes its
/// terminator past its 256 characters and over its own stack: a gram of 360
/// characters of `|+` killed the game as it was opened (tried in the tracer,
/// 2026-11-07, through the read window's `CountLines`).
///
/// `#` too, though a console's keyboard has none (Live petition 5607: "Cant
/// type the pound sign into any chat within the client"): a console draws it
/// as any other letter (ARIAL's glyph; only `|` is a text box's code), and
/// go-eqoa-server reads a line that starts with it as a GM's command, which
/// it refuses anyone else.
pub fn typable(c: char) -> bool {
    c.is_ascii_alphanumeric() || " !\"#%'()*+,-./:;=?@_~".contains(c)
}

/// Chat takes printable ASCII except the start of a formatting code.
pub fn chat_typable(c: char) -> bool {
    (' '..='~').contains(&c) && c != '|'
}

/// Letters and punctuation past ASCII an edit box takes in a language of its
/// own (`EditBox::takes_letters`): Latin's accented ones, Greek, Cyrillic,
/// kana, Hangul, Han, and the marks those write with. Not those that stand on
/// the letter before, run right to left or need shaping, which the game's
/// text drawing does not do; nor a control or a code of no meaning.
pub fn letter(c: char) -> bool {
    matches!(c as u32,
        0xa1..=0xac | 0xae..=0x24f | 0x1e00..=0x1eff // Latin
        | 0x370..=0x3ff | 0x400..=0x482 | 0x48a..=0x52f // Greek, Cyrillic
        | 0x2010..=0x2027 | 0x2030..=0x205e | 0x20a0..=0x20bf | 0x2100..=0x2193 | 0x2460..=0x24ff | 0x25a0..=0x266f // marks
        | 0x3001..=0x3029 | 0x3030 | 0x3041..=0x3096 | 0x309b..=0x30ff | 0x3105..=0x312f | 0x3131..=0x318e // kana, bopomofo, jamo
        | 0x31f0..=0x33ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xac00..=0xd7a3 | 0xf900..=0xfaff // Han, Hangul
        | 0xff01..=0xff9f | 0xffe0..=0xffe6) // full and half width
}

/// Added to a letter's code where it goes as a key (`EditBox::key`), past
/// every code of the game's own.
const LETTER_KEY: i32 = 0x10_0000;

/// Text typed, as the keys that type it: each character's code, a letter past
/// ASCII above the game's codes, a space of any width the space; a letter and
/// the accents after it one letter. Which of them a box takes is its own.
pub fn typed_keys(text: &str) -> Vec<i32> {
    joined(text)
        .chars()
        .filter_map(|c| match c {
            ' '..='~' => Some(c as i32),
            '\u{a0}' | '\u{3000}' => Some(' ' as i32),
            c if letter(c) => Some(LETTER_KEY + c as i32),
            _ => None,
        })
        .collect()
}

/// `text` with each letter and the accent that follows it put into the one
/// letter it is, and Hangul's parts into syllables (a Mac gives file names
/// and some copied text in pieces).
fn joined(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.chars().any(|c| matches!(c as u32, 0x300..=0x36f | 0x1100..=0x11ff | 0x3099 | 0x309a)) {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match out.chars().next_back().and_then(|l| join(l, c)) {
            Some(j) => {
                out.pop();
                out.push(j);
            }
            None => out.push(c),
        }
    }
    out.into()
}

fn join(a: char, b: char) -> Option<char> {
    let (x, y) = (a as u32, b as u32);
    // Hangul: a first and a middle part, then a last one
    if (0x1100..0x1113).contains(&x) && (0x1161..0x1176).contains(&y) {
        return char::from_u32(0xac00 + ((x - 0x1100) * 21 + (y - 0x1161)) * 28);
    }
    if (0xac00..0xd7a4).contains(&x) && (x - 0xac00) % 28 == 0 && (0x11a8..0x11c3).contains(&y) {
        return char::from_u32(x + y - 0x11a7);
    }
    // kana's two marks: the next code, and the one after
    if (0x304b..0x30ff).contains(&x) && matches!(y, 0x3099 | 0x309a) {
        let j = char::from_u32(x + y - 0x3098)?;
        const VOICED: &str = "がぎぐげござじずぜぞだぢづでどばびぶべぼガギグゲゴザジズゼゾダヂヅデドバビブベボ";
        const HALF: &str = "ぱぴぷぺぽパピプペポ";
        return match (a, b) {
            ('う', '\u{3099}') => Some('ゔ'),
            ('ウ', '\u{3099}') => Some('ヴ'),
            (_, '\u{3099}') => VOICED.contains(j).then_some(j),
            _ => HALF.contains(j).then_some(j),
        };
    }
    let (plain, with) = match y {
        0x300 => ("AEIOUNaeioun", "ÀÈÌÒÙǸàèìòùǹ"),
        0x301 => ("AEIOUYCLNRSZaeiouyclnrszГКгк", "ÁÉÍÓÚÝĆĹŃŔŚŹáéíóúýćĺńŕśźЃЌѓќ"),
        0x302 => ("AEIOUaeiou", "ÂÊÎÔÛâêîôû"),
        0x303 => ("AONIUaoniu", "ÃÕÑĨŨãõñĩũ"),
        0x304 => ("AEIOUaeiou", "ĀĒĪŌŪāēīōū"),
        0x306 => ("AGUaguИиУу", "ĂĞŬăğŭЙйЎў"),
        0x307 => ("CEGIZcegz", "ĊĖĠİŻċėġż"),
        0x308 => ("AEIOUYaeiouyЕеІі", "ÄËÏÖÜŸäëïöüÿЁёЇї"),
        0x30a => ("AUau", "ÅŮåů"),
        0x30b => ("OUou", "ŐŰőű"),
        0x30c => ("CDENRSTZcdenrstz", "ČĎĚŇŘŠŤŽčďěňřšťž"),
        0x326 => ("STst", "ȘȚșț"),
        0x327 => ("CSTcst", "ÇŞŢçşţ"),
        0x328 => ("AEIUaeiu", "ĄĘĮŲąęįų"),
        _ => return None,
    };
    with.chars().nth(plain.chars().position(|p| p == a)?)
}

/// What the edit boxes for these hold is a name of the game's, a number or a
/// code, ASCII by its rules (`EditBox::purpose`): a player ignored, let be,
/// befriended, reported or invited, a guild's name, a mercenary's, the map's
/// camp level, a settings code.
const PLAIN_PURPOSES: [u32; 9] =
    [0x0B05_3001, 0x0B05_3002, 0x0B04_0000, 0x0B0B_1002, 0x0B05_1000, 0x0B05_1009, crate::mercenarymenu::EDIT, crate::play::LEVEL_PURPOSE, crate::play::PASTE_PURPOSE];

/// The most of a clipboard read: past any editor's length (512), and a
/// settings code's longest (`acctsettings::CODE_MOST`, Settings Transfer's
/// paste box).
pub const PASTE_MOST: usize = 16_384;

/// A clipboard's text as an edit box takes it: a line end a space (a Windows
/// `\r\n` one), or itself where the box has lines (`lines`: a mail's body and a
/// petition's, where a console's Enter types one too); a tab a space; a
/// typographer's quote, dash, ellipsis or space as the keyboard's own; and whatever
/// else outside the default character set left out ([`typable`]).
pub fn paste_chars(text: &str, lines: bool) -> String {
    paste_filtered(text, lines, typable)
}

fn paste_filtered(text: &str, lines: bool, allowed: impl Fn(char) -> bool) -> String {
    let mut out = String::new();
    let mut last_cr = false;
    for c in joined(text).chars().take(PASTE_MOST) {
        let cr = c == '\r';
        match c {
            '\n' if last_cr => {}
            '\r' | '\n' if lines => out.push('\n'),
            '\r' | '\n' | '\t' | '\u{a0}' | '\u{2002}'..='\u{200a}' | '\u{202f}' | '\u{3000}' => out.push(' '),
            '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{2032}' => out.push('\''),
            '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{2033}' => out.push('"'),
            '\u{2010}'..='\u{2015}' | '\u{2212}' => out.push('-'),
            '\u{2026}' => out.push_str("..."),
            c if allowed(c) => out.push(c),
            _ => {}
        }
        last_cr = cr;
    }
    out
}

/// What a clipboard key asks of the edit box on the screen.
enum Ask {
    Paste(String),
    Cut,
}

/// The edit box on the screen, as the clipboard's keys find it: whichever
/// window's it is, the one drawn (`draw` takes what was asked of it and says what
/// it holds).
#[derive(Default)]
struct Field {
    /// when one was last drawn (`clipboard::screen_time`); not every window redraw
    /// draws the game's 2D
    drawn: Option<f64>,
    /// what it holds; `None` for a password's, never copied
    text: Option<String>,
    /// it takes letters past ASCII (`EditBox::takes_letters`)
    letters: bool,
    asks: Vec<Ask>,
}

/// An edit box not drawn for this long (`clipboard::screen_time`) is gone.
const FIELD_GONE: f64 = 0.5;

impl Field {
    fn up(&self) -> bool {
        self.drawn.is_some_and(|t| crate::clipboard::screen_time() - t < FIELD_GONE)
    }
}

thread_local! {
    static FIELD: std::cell::RefCell<Field> = std::cell::RefCell::default();
}

/// An edit box is on the screen: the clipboard's keys are its.
pub fn field_up() -> bool {
    FIELD.with_borrow(Field::up)
}

/// What the edit box on the screen holds, for Copy and Cut: `None` with none up,
/// or for a password's, or with nothing in it.
pub fn field_text() -> Option<String> {
    FIELD.with_borrow(|f| if f.up() { f.text.clone().filter(|t| !t.is_empty()) } else { None })
}

/// The edit box on the screen takes letters past ASCII: the system's input
/// method may be on for it.
pub fn field_takes_letters() -> bool {
    FIELD.with_borrow(|f| f.up() && f.letters)
}

/// Paste: the text goes in at the caret as the edit box next draws.
pub fn ask_paste(text: String) {
    FIELD.with_borrow_mut(|f| f.asks.push(Ask::Paste(text)));
}

/// Cut's second half: the edit box emptied as it next draws (Copy's half is
/// [`field_text`], the caller's).
pub fn ask_cut() {
    FIELD.with_borrow_mut(|f| f.asks.push(Ask::Cut));
}

/// What the editor tells its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditUp {
    None,
    /// 259: done, with its purpose (`m_x24`)
    Done(u32),
    /// 260: cancelled
    Cancel,
}

#[derive(Clone, Copy, Default)]
struct Line {
    start: usize,
    len: usize,
    brk: bool,
}

/// An item link in the text (the chat line's, `itemlink`): where its name lies
/// (in characters) and the player's record it names: its list (0 the pack, 1
/// the bank) and its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLink {
    pub start: usize,
    pub len: usize,
    pub list: u8,
    pub key: u32,
}

/// The input method's text in an edit box's while it is drawn (`ime`).
#[derive(Clone, Copy, Debug)]
struct Marked {
    from: usize,
    to: usize,
    clause: Option<(usize, usize)>,
    /// the box's own caret, put back after
    cursor: usize,
}

pub struct EditBox {
    pub text: Vec<u16>,
    /// The item links in the text, in order (`insert_link`; none but in the chat
    /// line).
    pub links: Vec<TextLink>,
    max_len: usize,
    lines: Vec<Line>,
    cursor: usize,
    want_x: i32,
    rows: i32,
    top: i32,
    multi_line: bool,
    allow_spaces: bool,
    /// `set_letters`
    letters: bool,
    /// While it draws: where in the text the input method's lies, and the
    /// clause of it being converted (`begin_composed`).
    marked: Option<Marked>,
    pub title: Vec<u16>,
    /// `m_x24`: what Done is for
    pub purpose: u32,
    /// The physical keyboard opened this chat line in the HUD.
    pub inline_chat: bool,
    /// On a touch browser or Android, keep the letter grid for a
    /// controller-opened chat.
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    pub controller_chat: bool,
    /// `m_x18C`: every character drawn as a star (STATION's password
    /// fields; CLIENT never sets it)
    pub password: bool,
    pos: [i32; 2],
    /// the fade (`m_x168`), the Done key's pulse, the typed key's flash
    alpha: f32,
    pulse: f32,
    pulse_dir: i32,
    press: f32,
    pressed: [i32; 2],
    time: i64,
    last_input: i64,
    shift: bool,
    caps: bool,
    key: [i32; 2],
    last_key: [i32; 2],
    glide: f32,
    repeat_key: i32,
    repeat_delay: f32,
}

impl Default for EditBox {
    fn default() -> Self {
        let mut e = EditBox {
            text: Vec::new(),
            links: Vec::new(),
            max_len: 64,
            lines: Vec::new(),
            cursor: 0,
            want_x: -1,
            rows: 2,
            top: 0,
            multi_line: false,
            allow_spaces: true,
            letters: true,
            marked: None,
            title: Vec::new(),
            purpose: 0,
            inline_chat: false,
            #[cfg(any(target_arch = "wasm32", target_os = "android"))]
            controller_chat: false,
            password: false,
            pos: [16, 40],
            alpha: 0.0,
            pulse: 0.0,
            pulse_dir: 1,
            press: 0.0,
            pressed: [0, 0],
            time: 0,
            last_input: 0,
            shift: false,
            caps: false,
            key: [0, 0],
            last_key: [0, 0],
            glide: 0.0,
            repeat_key: 0,
            repeat_delay: 0.0,
        };
        e.set_max_length(64);
        e
    }
}

impl EditBox {
    /// `SetMaxLength` (the terminator counts).
    pub fn set_max_length(&mut self, n: usize) {
        self.max_len = n.max(1);
        self.text.clear();
        self.links.clear();
        self.top = 0;
        self.set_cursor(0);
    }

    /// `SetRows`.
    pub fn set_rows(&mut self, n: i32) {
        self.rows = n;
    }

    /// `SetMultiLine` (the soft keyboard's cell 64 is the newline key while
    /// it is on; `key_at` reads the flag).
    pub fn set_multi_line(&mut self, on: bool) {
        self.multi_line = on;
    }

    /// `SetPos`: the box's top left.
    pub fn set_pos(&mut self, p: [i32; 2]) {
        self.pos = p;
    }

    /// `SetAllowSpaces` (the character name's editor takes none).
    pub fn set_allow_spaces(&mut self, on: bool) {
        self.allow_spaces = on;
    }

    /// Whether it takes letters past ASCII (it does unless told not to: a
    /// character's name, an account's, a server's address).
    pub fn set_letters(&mut self, on: bool) {
        self.letters = on;
    }

    /// Whether it takes them now, for what it is up for.
    pub fn takes_letters(&self) -> bool {
        self.letters && !self.password && !PLAIN_PURPOSES.contains(&self.purpose)
    }

    /// `GetPos`: the box's top left.
    pub fn pos(&self) -> [i32; 2] {
        self.pos
    }

    /// `GetEnd`: the box's bottom right (`m_pos + m_size`, the size its draw
    /// gives it for the face showing).
    pub fn end(&self) -> [i32; 2] {
        let h = if pad_only() { self.rows * 17 + 42 + 26 } else { self.rows * 17 + 203 };
        [self.pos[0] + 452, self.pos[1] + h]
    }

    /// `SetCenter`: the box placed round `p` for its rows.
    pub fn set_center(&mut self, p: [i32; 2]) {
        self.pos = [p[0] - 226, p[1] - ((self.rows * 17 + 203) >> 1)];
    }

    /// `Clear`.
    pub fn clear(&mut self) {
        self.text.clear();
        self.links.clear();
        self.set_cursor(0);
    }

    /// `SetText`.
    pub fn set_text(&mut self, s: &[u16]) {
        self.text = s.iter().copied().take_while(|&c| c != 0).take(self.max_len - 1).collect();
        self.links.clear();
        self.set_cursor(self.text.len() as isize);
    }

    /// The text and its links put back (a chat line kept with its links,
    /// `Play::link_draft`): the links that fit in it, the caret at its end.
    pub fn set_linked(&mut self, s: &[u16], links: &[TextLink]) {
        self.set_text(s);
        let n = self.text.len();
        self.links = links.iter().copied().filter(|l| l.len > 0 && l.start + l.len <= n).collect();
        self.links.sort_by_key(|l| l.start);
        self.links.dedup_by(|b, a| b.start < a.start + a.len);
    }

    /// The link the caret is inside, if any (never one it is at either end of).
    fn link_round(&self, at: usize) -> Option<TextLink> {
        self.links.iter().copied().find(|l| l.start < at && at < l.start + l.len)
    }

    /// An item's name in at the caret as a link (`itemlink`): one unit, drawn
    /// in the links' purple, a space before it when the caret follows a word.
    /// False, and nothing in, past `itemlink`'s most links a line or the box's
    /// length.
    pub fn insert_link(&mut self, name: &[u16], list: u8, key: u32, now: i64) -> bool {
        if name.is_empty() || self.links.len() >= net::itemlink::LINKS_MOST {
            return false;
        }
        if let Some(l) = self.link_round(self.cursor) {
            self.cursor = l.start + l.len;
        }
        let space = self.cursor > 0 && self.text[self.cursor - 1] != b' ' as u16;
        let need = name.len() + space as usize;
        if self.text.len() + need >= self.max_len {
            return false;
        }
        self.last_input = now;
        let at = self.cursor + space as usize;
        for l in &mut self.links {
            if l.start >= self.cursor {
                l.start += need;
            }
        }
        if space {
            self.text.insert(self.cursor, b' ' as u16);
        }
        self.text = [&self.text[..at], name, &self.text[at..]].concat();
        self.links.push(TextLink { start: at, len: name.len(), list, key });
        self.links.sort_by_key(|l| l.start);
        self.cursor = at + name.len();
        self.want_x = -1;
        true
    }

    /// `OnMessage` 295: the focus starts a fresh session.
    pub fn focus(&mut self, now: i64) {
        self.inline_chat = false;
        #[cfg(any(target_arch = "wasm32", target_os = "android"))]
        {
            self.controller_chat = false;
        }
        self.time = now;
        self.alpha = 0.0;
        self.pulse = 0.0;
        self.pulse_dir = 1;
        self.press = 0.0;
        self.pressed = [0, 0];
        self.caps = false;
        self.repeat_key = 0;
        self.repeat_delay = 0.0;
        self.key = [0, 0];
        self.shift = false;
    }

    /// `SetCursor`: clamped to the text; forgets the column. A place inside an
    /// item link is that link's end going right, its start going left.
    /// Between the halves of a character of two units (none is typed; a text
    /// from elsewhere may hold one), past it the way the caret goes.
    fn set_cursor(&mut self, pos: isize) -> bool {
        let mut c = pos.clamp(0, self.text.len() as isize) as usize;
        if self.halves(c) {
            c = if c < self.cursor { c - 1 } else { c + 1 };
        }
        if let Some(l) = self.link_round(c) {
            c = if c < self.cursor { l.start } else { l.start + l.len };
        }
        self.want_x = -1;
        let moved = c != self.cursor;
        self.cursor = c;
        moved
    }

    /// Whether the two units round `at` are one character's.
    fn halves(&self, at: usize) -> bool {
        at > 0 && at < self.text.len() && (0xd800..0xdc00).contains(&self.text[at - 1]) && (0xdc00..0xe000).contains(&self.text[at])
    }

    /// `InsertChar`: a space only where spaces are allowed, one short of
    /// the buffer.
    fn insert(&mut self, c: u16, now: i64) -> bool {
        if !self.allow_spaces && c == b' ' as u16 {
            return false;
        }
        if let Some(l) = self.link_round(self.cursor) {
            self.cursor = l.start + l.len;
        }
        if self.cursor + 1 < self.max_len && self.text.len() + 1 < self.max_len {
            self.last_input = now;
            self.text.insert(self.cursor, c);
            for l in &mut self.links {
                if l.start >= self.cursor {
                    l.start += 1;
                }
            }
            self.set_cursor(self.cursor as isize + 1);
            return true;
        }
        false
    }

    fn chat_input(&self) -> bool {
        matches!(self.purpose, 0x0B0F_0000 | 0x0B05_1006) // ChatLine or Guild Say
    }

    /// Paste: the clipboard's text in at the caret, each
    /// character taken as `InsertChar` takes a typed one, so the box's length and
    /// its no-spaces hold. Reports how many went in.
    pub fn paste(&mut self, text: &str, now: i64) -> usize {
        let letters = self.takes_letters();
        let own = if self.chat_input() { chat_typable } else { typable };
        let text = paste_filtered(text, self.multi_line, |c| own(c) || (letters && letter(c)));
        text.chars().filter(|&c| self.insert(c as u16, now)).count()
    }

    /// What was asked of this box on the screen (`Field`): one cue for it all,
    /// where typing has one a character.
    pub(crate) fn take_asks(&mut self, now: i64, cues: &mut Vec<i32>) {
        for ask in FIELD.with_borrow_mut(|f| {
            // what was asked of a box gone is dropped, not left for the next
            if !f.up() {
                f.asks.clear();
            }
            f.drawn = Some(crate::clipboard::screen_time());
            std::mem::take(&mut f.asks)
        }) {
            let ok = match ask {
                Ask::Paste(text) => self.paste(&text, now) > 0,
                Ask::Cut => {
                    let ok = !self.password && !self.text.is_empty();
                    if ok {
                        self.clear();
                    }
                    ok
                }
            };
            Self::sound(ok, cues);
        }
        let text = (!self.password).then(|| String::from_utf16_lossy(&self.text));
        let letters = self.takes_letters();
        FIELD.with_borrow_mut(|f| (f.text, f.letters) = (text, letters));
    }

    pub(crate) fn backspace(&mut self, now: i64) -> bool {
        self.last_input = now;
        if self.cursor > 0 {
            // at an item link's end it goes whole
            if let Some(k) = self.links.iter().position(|l| l.start + l.len == self.cursor) {
                let l = self.links.remove(k);
                self.text.drain(l.start..l.start + l.len);
                for o in &mut self.links {
                    if o.start > l.start {
                        o.start -= l.len;
                    }
                }
                self.cursor = l.start;
                self.want_x = -1;
                return true;
            }
            let n = if self.cursor > 1 && self.halves(self.cursor - 1) { 2 } else { 1 };
            self.text.drain(self.cursor - n..self.cursor);
            for o in &mut self.links {
                if o.start >= self.cursor {
                    o.start -= n;
                }
            }
            self.cursor -= n;
            self.want_x = -1;
            return true;
        }
        false
    }

    /// `PlaySound`: 11 for done, 9 for refused.
    fn sound(ok: bool, cues: &mut Vec<i32>) {
        cues.push(if ok { 11 } else { 9 });
    }

    /// `OnKeyDown`, in the game's codes: letters, digits and the listed
    /// punctuation type themselves; 8 back, 27/132 cancel, 13 done (a
    /// newline when multi-line), 143 done, 17-20 the caret, 136-139 the soft
    /// keyboard's cursor, 134 its key, 135 a space, 133 back, 142 shift; the
    /// client's own past those, a letter of another language (`typed_keys`).
    pub fn key(&mut self, vui: &Vui, r: &dyn Raster, key: i32, now: i64, cues: &mut Vec<i32>) -> EditUp {
        self.repeat_key = 0;
        match key {
            143 => {
                cues.push(11);
                return EditUp::Done(self.purpose);
            }
            4 => return EditUp::Done(self.purpose),
            LETTER_KEY.. => {
                if let Some(c) = char::from_u32((key - LETTER_KEY) as u32).filter(|&c| self.takes_letters() && letter(c)) {
                    let ok = self.insert(c as u16, now);
                    Self::sound(ok, cues);
                }
            }
            32..=126 => {
                let c = key as u8 as char;
                // Outside chat, * stays on the soft keyboard and clipboard only.
                let allowed = if self.chat_input() { chat_typable(c) } else { c != '*' && typable(c) };
                if allowed {
                    let ok = self.insert(c as u16, now);
                    Self::sound(ok, cues);
                }
            }
            8 => {
                let ok = self.backspace(now);
                Self::sound(ok, cues);
            }
            27 | 132 => {
                cues.push(8);
                return EditUp::Cancel;
            }
            13 => {
                if self.multi_line {
                    let ok = self.insert(b'\n' as u16, now);
                    Self::sound(ok, cues);
                } else {
                    return EditUp::Done(self.purpose);
                }
            }
            17 => {
                self.last_input = now;
                let ok = self.set_cursor(self.cursor as isize - 1);
                Self::sound(ok, cues);
            }
            18 => {
                self.last_input = now;
                let ok = self.set_cursor(self.cursor as isize + 1);
                Self::sound(ok, cues);
            }
            19 => {
                let ok = self.line_up(vui, r, now);
                Self::sound(ok, cues);
            }
            20 => {
                let ok = self.line_down(vui, r, now);
                Self::sound(ok, cues);
            }
            // □: back, on either face. `OnKeyDown` takes it on the soft
            // keyboard's face alone (a PS2 shows the compact face only with a
            // keyboard plugged in, whose Backspace backs); here the compact
            // face is a controller's too once any key of a keyboard was
            // pressed (`compact_face`, petition 1633), F3 for a bug report
            // among them, and its □ did nothing there (a player's report,
            // 2026-11-12: "square backspace missing when sending reports").
            // It does not repeat while held, on either face.
            133 => {
                if self.text.is_empty() {
                    cues.push(9);
                } else {
                    let ok = self.backspace(now);
                    Self::sound(ok, cues);
                }
            }
            _ if pad_only() => {}
            142 => {
                cues.push(11);
                self.shift = true;
            }
            141 => {
                if self.multi_line {
                    let ok = self.insert(b'\n' as u16, now);
                    Self::sound(ok, cues);
                }
            }
            136..=139 => {
                let d = match key {
                    136 => [-1, 0],
                    137 => [1, 0],
                    138 => [0, -1],
                    _ => [0, 1],
                };
                self.move_key(d, cues);
                self.repeat_key = key;
                self.repeat_delay = 0.45;
            }
            135 => {
                let ok = self.insert(b' ' as u16, now);
                Self::sound(ok, cues);
            }
            134 => return self.press_key(vui, r, now, cues),
            _ => {}
        }
        EditUp::None
    }

    /// `OnKeyUp`: the repeat stops; R1 drops the shift.
    pub fn key_up(&mut self, key: i32) {
        if key == self.repeat_key {
            self.repeat_key = 0;
        }
        if pad_only() {
            return;
        }
        match key {
            136..=139 => {}
            142 => {
                self.shift = false;
                self.repeat_key = 0;
            }
            _ => self.repeat_key = 0,
        }
    }

    /// The soft keyboard's key under the cursor (`OnKeyDown` 134).
    fn press_key(&mut self, vui: &Vui, r: &dyn Raster, now: i64, cues: &mut Vec<i32>) -> EditUp {
        self.pressed = self.key;
        self.press = 1.0;
        let k = self.cell(self.key);
        let mut ins = |e: &mut Self, c: u8| {
            let ok = e.insert(c as u16, now);
            Self::sound(ok, cues);
        };
        match k {
            1 => {
                let ok = self.backspace(now);
                Self::sound(ok, cues);
            }
            2 => ins(self, b' '),
            3 => {
                cues.push(11);
                self.caps = !self.caps;
            }
            5 => {
                cues.push(11);
                return EditUp::Done(self.purpose);
            }
            6 => ins(self, b'\n'),
            7 => {
                self.line_up(vui, r, now);
            }
            8 => {
                self.line_down(vui, r, now);
            }
            9 => {
                self.last_input = now;
                self.set_cursor(self.cursor as isize - 1);
            }
            10 => {
                self.last_input = now;
                self.set_cursor(self.cursor as isize + 1);
            }
            11 => ins(self, b'-'),
            12 => ins(self, b'~'),
            13 => ins(self, b','),
            14 => ins(self, b'"'),
            15 => ins(self, b'_'),
            16 => ins(self, b'\''),
            c => {
                let c = if c.is_ascii_uppercase() && self.lower() { c + 32 } else { c };
                ins(self, c);
            }
        }
        EditUp::None
    }

    /// A letter key shows (and types) lower case: no shift and no caps, or
    /// caps with shift.
    fn lower(&self) -> bool {
        (!self.shift && !self.caps) || (self.caps && self.shift)
    }

    fn cell(&self, k: [i32; 2]) -> u8 {
        let c = KEYS[(k[0] + k[1] * 11) as usize];
        if k[0] + k[1] * 11 == 64 && self.multi_line { 6 } else { c }
    }

    /// A pointer on the box (frame point `p`, the client's own: the game
    /// takes the pad and the keyboard only). On a soft keyboard's key: the
    /// cursor there at once, and the key that presses it (X, 134); on the
    /// legend beside it: its key (R2 done, square back, circle a space,
    /// triangle cancel). `Some(None)` on the box elsewhere, `None` off it.
    pub fn point(&mut self, p: [f32; 2]) -> Option<Option<i32>> {
        self.point_with(p, !pad_only())
    }

    fn text_rect(&self) -> ([i32; 2], [i32; 2]) {
        ([self.pos[0] + 16, self.pos[1] + 16], [420, self.rows * 17 + 8])
    }

    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    pub fn text_contains(&self, at: [f32; 2]) -> bool {
        let ([left, top], [width, height]) = self.text_rect();
        (left as f32..(left + width) as f32).contains(&at[0]) && (top as f32..(top + height) as f32).contains(&at[1])
    }

    /// `point`, with the soft keyboard showing or not.
    fn point_with(&mut self, p: [f32; 2], soft: bool) -> Option<Option<i32>> {
        let (x, y) = (p[0] as i32, p[1] as i32);
        let rows = self.rows;
        let h = if !soft { rows * 17 + 68 } else { rows * 17 + 203 };
        if x < self.pos[0] || x >= self.pos[0] + 452 || y < self.pos[1] - 28 || y >= self.pos[1] + h {
            return None;
        }
        if !soft {
            // the compact face's legend under the text: R2's Done, then
            // triangle's Cancel, each glyph with its word (a window in play
            // has the HUD's glyph notes too; the title's and Station's only
            // this)
            let (lx, ly) = (x - self.pos[0], self.pos[1] + rows * 17 + 28);
            if (ly - 2..ly + 24).contains(&y) {
                if (16..116).contains(&lx) {
                    return Some(Some(143));
                }
                if (121..231).contains(&lx) {
                    return Some(Some(132));
                }
            }
            return Some(None);
        }
        // the keys: 26-pixel cells 27 apart
        let base = [self.pos[0] + 16, self.pos[1] + rows * 17 + 28];
        let (dx, dy) = (x - base[0], y - base[1]);
        if dx >= 0 && dy >= 0 && dx % 27 < 26 && dy % 27 < 26 && dx / 27 < 11 && dy / 27 < 6 {
            let k = [dx / 27, dy / 27];
            if self.cell(k) != 0 {
                self.key = k;
                self.last_key = k;
                self.glide = 0.0;
                return Some(Some(134));
            }
        }
        // the legend, a row each 27 apart (Space's left out where spaces are)
        let lx = self.pos[0] + 320;
        let mut ly = self.pos[1] + rows * 17 + 28;
        for (k, key) in [None, Some(143), Some(133), Some(135), Some(132)].into_iter().enumerate() {
            if k == 3 && !self.allow_spaces {
                continue;
            }
            if k > 0 {
                ly += 27;
            }
            if (lx..lx + 120).contains(&x) && (ly - 2..ly + 24).contains(&y) {
                return Some(key);
            }
        }
        Some(None)
    }

    /// `MoveKey`: a step, wrapping at the edges and over empty cells.
    fn move_key(&mut self, d: [i32; 2], cues: &mut Vec<i32>) {
        cues.push(11);
        #[allow(clippy::needless_range_loop)]
        for i in 0..2 {
            if d[i] == 0 {
                continue;
            }
            self.glide = 0.0;
            if self.key != self.last_key {
                self.last_key = self.key;
            }
            self.key[i] += d[i];
            let (edge, wrap) = if d[i] < 0 { (-1, if i == 1 { 5 } else { 10 }) } else { (if i == 1 { 6 } else { 11 }, 0) };
            if self.key[i] == edge {
                self.key[i] = wrap;
                self.last_key = self.key;
            }
            while self.cell(self.key) == 0 {
                self.key[i] += d[i];
                if self.key[i] == edge {
                    self.key[i] = wrap;
                    self.last_key = self.key;
                }
            }
            if i == 0 && self.key[0] == 10 {
                self.repeat_delay = 0.25;
            }
        }
    }

    /// `WrapLines`: at a newline, or at the last space once a line passes
    /// 388 pixels (mid-word without one).
    ///
    /// The game measures the line so far afresh at each character
    /// (`GetStringWidth`), which is quadratic in a line's length: 1.6 ms a
    /// frame for a petition of 2,047 characters (a release build), drawn every
    /// frame the editor is up. A string's width is its glyphs' widths added
    /// up (or -1 for a glyph the font lacks, '?' too), so the line's width is
    /// kept as it grows, the same lines from the same widths.
    fn wrap_lines(&mut self, vui: &Vui, r: &dyn Raster) {
        let _keep = lang::keep();
        self.lines.clear();
        let t = &self.text;
        let (mut i, mut start, mut last_space) = (0usize, 0usize, 0usize);
        // where a text without spaces may break since (`lang::breaks`)
        let mut letter = 0usize;
        // `string_width(&t[start..i])`, as it grows: the sum, and whether a
        // glyph in it was missing (the whole then -1)
        let (mut width, mut missing) = (0i32, false);
        while i < t.len() {
            if t[i] == b'\n' as u16 {
                self.lines.push(Line { start, len: i + 1 - start, brk: true });
                i += 1;
                last_space = 0;
                start = i;
                (width, missing) = (0, false);
            } else {
                if t[i] == b' ' as u16 {
                    last_space = i;
                }
                if i > start && lang::breaks(t[i - 1], t[i]) {
                    letter = i;
                }
                if !missing && width > 388 {
                    if letter > start && letter > last_space {
                        self.lines.push(Line { start, len: letter - start, brk: true });
                        i = letter;
                    } else if last_space != 0 {
                        self.lines.push(Line { start, len: last_space + 1 - start, brk: true });
                        i = last_space + 1;
                    } else {
                        self.lines.push(Line { start, len: i - start, brk: true });
                    }
                    start = i;
                    last_space = 0;
                    (width, missing) = (0, false);
                } else {
                    match vui.string_width(r, &t[i..i + 1]) {
                        w if w < 0 => missing = true,
                        w => width += w,
                    }
                    i += 1;
                }
            }
        }
        if i > start {
            self.lines.push(Line { start, len: i - start, brk: false });
        }
    }

    /// `CursorLineCol`: (column, line) of the caret.
    fn cursor_line_col(&self) -> Option<[usize; 2]> {
        let mut start = 0;
        for (i, l) in self.lines.iter().enumerate() {
            if self.cursor <= start + l.len {
                return Some(if l.brk && self.cursor - start == l.len { [0, i + 1] } else { [self.cursor - start, i] });
            }
            start += l.len;
        }
        None
    }

    fn line(&self, i: usize) -> Line {
        self.lines.get(i).copied().unwrap_or_default()
    }

    fn line_text(&self, l: Line, n: usize) -> &[u16] {
        &self.text[l.start..(l.start + n).min(self.text.len())]
    }

    /// `LineUp`: the caret to the line above, at the column it wanted. The
    /// lines are wrapped again first: the game's are the last draw's, and
    /// keys typed since (several between two draws, from a keyboard) left the
    /// caret where they did not reach, which moved it past the text's end.
    fn line_up(&mut self, vui: &Vui, r: &dyn Raster, now: i64) -> bool {
        self.wrap_lines(vui, r);
        let moved = self.line_up_wrapped(vui, r, now);
        self.cursor = self.cursor.min(self.text.len());
        if let Some(l) = self.link_round(self.cursor) {
            self.cursor = l.start;
        }
        moved
    }

    fn line_up_wrapped(&mut self, vui: &Vui, r: &dyn Raster, now: i64) -> bool {
        let _keep = lang::keep();
        self.last_input = now;
        let p = self.cursor_line_col().unwrap_or([0, 0]);
        if p[1] == 0 {
            return false;
        }
        if p[1] >= self.lines.len() {
            self.cursor = (0..p[1] - 1).map(|i| self.line(i).len).sum();
            return true;
        }
        if self.want_x == -1 {
            self.want_x = vui.string_width(r, self.line_text(self.line(p[1]), p[0]));
        }
        let above = self.line(p[1] - 1);
        for i in 0..above.len {
            if self.want_x < vui.string_width(r, self.line_text(above, i + 1)) {
                self.cursor -= p[0] + (above.len - i);
                return true;
            }
        }
        self.cursor -= 1 + p[0];
        true
    }

    /// `LineDown`, on the lines as they stand (`line_up`).
    fn line_down(&mut self, vui: &Vui, r: &dyn Raster, now: i64) -> bool {
        self.wrap_lines(vui, r);
        let moved = self.line_down_wrapped(vui, r, now);
        self.cursor = self.cursor.min(self.text.len());
        if let Some(l) = self.link_round(self.cursor) {
            self.cursor = l.start + l.len;
        }
        moved
    }

    fn line_down_wrapped(&mut self, vui: &Vui, r: &dyn Raster, now: i64) -> bool {
        self.last_input = now;
        let p = self.cursor_line_col().unwrap_or([0, 0]);
        let cur = self.line(p[1]);
        if p[1] + 1 >= self.lines.len() {
            if cur.brk && p[1] < self.lines.len() {
                self.cursor += cur.len - p[0];
                return true;
            }
            return false;
        }
        if self.want_x == -1 {
            self.want_x = vui.string_width(r, self.line_text(cur, p[0]));
        }
        let below = self.line(p[1] + 1);
        for i in 0..below.len {
            if self.want_x < vui.string_width(r, self.line_text(below, i + 1)) {
                self.cursor += cur.len - p[0] + i;
                return true;
            }
        }
        self.cursor += cur.len - p[0] + below.len - 1;
        true
    }

    /// The text from `from` to `to` as runs (start, end, an item link's), in
    /// order: the whole of it one run where it holds no link.
    fn runs(&self, from: usize, to: usize) -> Vec<(usize, usize, bool)> {
        let mut out = Vec::new();
        let mut at = from;
        if !self.password {
            for l in &self.links {
                let (a, b) = (l.start.max(from), (l.start + l.len).min(to));
                if a >= b || a < at {
                    continue;
                }
                if a > at {
                    out.push((at, a, false));
                }
                out.push((a, b, true));
                at = b;
            }
        }
        if at < to || out.is_empty() {
            out.push((at, to, false));
        }
        out
    }

    /// The input method's text put in at the caret, to be drawn as the box's
    /// own is, wrapped with it and scrolled to; `end_composed` takes it out.
    /// Nothing is being put together, or the box takes no letters: nothing.
    fn begin_composed(&mut self) {
        if !self.takes_letters() || !crate::ime::composing() {
            return;
        }
        let c = crate::ime::composed();
        let from = self.link_round(self.cursor).map_or(self.cursor, |l| l.start + l.len).min(self.text.len());
        let n = c.text.len();
        self.text.splice(from..from, c.text);
        for l in &mut self.links {
            if l.start >= from {
                l.start += n;
            }
        }
        self.marked = Some(Marked { from, to: from + n, clause: c.clause.map(|(a, b)| (from + a, from + b)), cursor: self.cursor });
        self.cursor = from + c.caret;
    }

    fn end_composed(&mut self) {
        let Some(m) = self.marked.take() else { return };
        self.text.drain(m.from..m.to);
        for l in &mut self.links {
            if l.start >= m.to {
                l.start -= m.to - m.from;
            }
        }
        self.cursor = m.cursor;
    }

    /// The line under what the input method shows, on the row of the text
    /// from `from` to `to` drawn at `at`: one pixel, two under the clause
    /// being converted.
    fn draw_marked(&self, vui: &Vui, r: &mut dyn Raster, from: usize, to: usize, at: [i32; 2], alpha: f32) {
        let Some(m) = self.marked else { return };
        let mut line = |(a, b): (usize, usize), thick: i32| {
            let (a, b) = (a.max(from), b.min(to));
            if a < b {
                let x = at[0] + vui.string_width(r, &self.text[from..a]).max(0);
                let w = vui.string_width(r, &self.text[a..b]).max(1);
                let y = at[1] + vui.font_height(r) * 19 / 21;
                vui.fill_rectangle(r, [[x, y], [x + w - 1, y + thick]], [1.0, 1.0, 1.0, alpha]);
            }
        };
        line((m.from, m.to), 1);
        if let Some(c) = m.clause {
            line(c, 2);
        }
    }

    /// The chat window's last row, using the ordinary edit buffer, caret and links.
    pub fn draw_inline(&mut self, vui: &Vui, r: &mut dyn Raster, rect: [i32; 4], channel: &str, now: i64) {
        self.begin_composed();
        self.draw_inline_text(vui, r, rect, channel, now);
        self.end_composed();
    }

    fn draw_inline_text(&self, vui: &Vui, r: &mut dyn Raster, rect: [i32; 4], channel: &str, now: i64) {
        let [left, top, right, bottom] = rect;
        let label = wide(&format!("{channel}> "));
        let y = top + 1;
        vui.fill_rectangle(r, [[left, top], [right, top + 1]], [0.75, 0.68, 0.48, 0.85]);
        vui.draw_string_ex(r, &label, left + 3, y, [1.0, 0.85, 0.5, 1.0], true);
        let x = left + 3 + vui.string_width(r, &label);
        let available = (right - x - 4).max(0);
        // from here on what is typed, measured a piece at a time
        let _keep = lang::keep();
        // Scroll the single line horizontally as the caret moves or text is pasted.
        let cursor = self.cursor.min(self.text.len());
        let measure = |s: &[u16]| vui.string_width(r, s);
        let mut start = cursor;
        let mut room = available;
        while start > 0 {
            let advance = measure(&self.text[start - 1..start]);
            if advance > room { break; }
            room -= advance;
            start -= 1;
        }
        let mut end = cursor;
        while end < self.text.len() {
            let advance = measure(&self.text[end..=end]);
            if advance > room { break; }
            room -= advance;
            end += 1;
        }
        let mut at = x;
        for (a, b, link) in self.runs(start, end) {
            let run = &self.text[a..b];
            vui.draw_string_ex(r, run, at, y, if link { crate::itemlink::COLOR } else { [1.0; 4] }, true);
            at += vui.string_width(r, run);
        }
        self.draw_marked(vui, r, start, end, [x, y], 1.0);
        let caret = x + vui.string_width(r, &self.text[start..cursor]);
        r.note_caret([caret, y, caret + 1, bottom]);
        if ((now - self.last_input) / 500) & 1 == 0 {
            vui.fill_rectangle(r, [[caret, y + 2], [caret + 1, bottom]], [1.0; 4]);
        }
    }

    /// `OnDrawSelf`.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, now: i64, cues: &mut Vec<i32>) {
        self.take_asks(now, cues);
        let dt = (now - self.time) as f32 * 0.001;
        self.time = now;
        self.alpha = (self.alpha + dt * 5.0).min(1.0);
        let a = self.alpha;
        let text_c = [1.0, 1.0, 1.0, a];
        let shadow = [0.0, 0.0, 0.0, a];
        self.press = (self.press - dt * 5.0).max(0.0);
        if self.pulse_dir == -1 {
            self.pulse = (self.pulse - (dt + dt)).max(0.0);
            if self.pulse == 0.0 {
                self.pulse_dir = 1;
            }
        } else {
            self.pulse = (self.pulse + dt * 3.0).min(1.0);
            if self.pulse == 1.0 {
                self.pulse_dir = -1;
            }
        }
        let rows = self.rows;
        let mut size = [452, if pad_only() { rows * 17 + 42 } else { rows * 17 + 203 }];
        if pad_only() {
            size[1] += 26;
        }
        if !pad_only() {
            if self.key != self.last_key {
                self.glide += dt * 15.0;
                if self.glide >= 1.0 {
                    self.last_key = self.key;
                    self.glide = 0.0;
                }
            }
            if (136..140).contains(&self.repeat_key) {
                self.repeat_delay -= dt;
                if self.repeat_delay <= 0.0 {
                    self.repeat_delay = 0.05;
                    let d = match self.repeat_key {
                        138 => [0, -1],
                        139 => [0, 1],
                        136 => [-1, 0],
                        _ => [1, 0],
                    };
                    self.move_key(d, cues);
                }
            }
        }
        let where_ = self.pos;
        let mut pos = where_;
        if !self.title.is_empty() {
            let w = vui.string_width(r, &self.title) + 50;
            let tp = [pos[0] + (size[0] >> 1) - (w >> 1), pos[1] - 28];
            vui.blit_bar(r, &self.title, text_c, tp, 33, 34, w, 3, a, 0, true);
        }
        let fp0 = FrameParam { tl: (36, 0), top: (37, 0), tr: (36, 1), right: (42, 1), br: (36, 1), bottom: (37, 0), bl: (36, 0), left: (42, 0) };
        let fp3 = FrameParam { tl: (101, 0), top: (102, 0), tr: (103, 0), right: (104, 1), br: (106, 0), bottom: (102, 2), bl: (105, 0), left: (104, 0) };
        vui.blit_rect(r, 51, pos, size, 3, a);
        vui.blit_frame(r, pos, size, &fp0, 3, a, true);
        let (text_pos, text_size) = self.text_rect();
        vui.blit_fill_frame(r, text_pos, text_size, &fp3, 96, 3, a, true);
        let word = |id: i32| vui.words.get(id, vui.language).to_string();
        if !pad_only() {
            // the legend under the box: Done, Cancel, Space, Newline, Back
            pos[1] += rows * 17 + 28;
            pos[0] += 325;
            let legend: [(i32, [i32; 2], i32); 5] = [(193, [-5, 4], 905), (194, [-5, 4], 909), (71, [3, 5], 908), (72, [3, 5], 907), (69, [3, 5], 753)];
            for (k, &(icon, off, w)) in legend.iter().enumerate() {
                if k == 3 && !self.allow_spaces {
                    continue;
                }
                if k > 0 {
                    pos[1] += 27;
                }
                vui.blit_ex(r, icon, [pos[0] + off[0], pos[1] + off[1]], 3, a * 0.75, 0);
                vui.draw_string_ex(r, &wide(&format!("= {}", word(w))), pos[0] + 30, pos[1], text_c, true);
            }
            // the keys
            let base = [where_[0] + 16, where_[1] + rows * 17 + 28];
            for row in 0..6 {
                for col in 0..11 {
                    let k = self.cell([col, row]);
                    let cell = [base[0] + col * 27, base[1] + row * 27];
                    if k == 0 {
                        continue;
                    }
                    vui.blit_ex(r, 107, cell, 3, a * 0.75, 0);
                    if k == 5 {
                        vui.blit_ex(r, 204, cell, 3, self.pulse * a * 0.75, 0);
                    }
                    if k >= 32 {
                        let c = if k.is_ascii_uppercase() && self.lower() { k + 32 } else { k };
                        let s = [c as u16];
                        let _keep = lang::keep();
                        r.draw_centered_string([cell[0] + 14, cell[1] + 12], shadow, &s, 0);
                        r.draw_centered_string([cell[0] + 13, cell[1] + 11], text_c, &s, 0);
                    } else {
                        let (icon, off, flags) = match k {
                            1 => (154, [4, 8], 0),
                            2 => (155, [4, 8], 0),
                            3 => (112, [7, 8], 0),
                            5 => (156, [4, 8], 0),
                            6 => (111, [7, 7], 0),
                            7 => (226, [7, 7], 0),
                            8 => (226, [7, 7], 2),
                            9 => (113, [7, 7], 0),
                            10 => (113, [7, 7], 1),
                            11 => (169, [9, 10], 0),
                            12 => (170, [7, 8], 0),
                            13 => (171, [10, 13], 0),
                            14 => (172, [7, 7], 0),
                            15 => (114, [8, 16], 0),
                            _ => (171, [10, 7], 0),
                        };
                        vui.blit_ex(r, icon, [cell[0] + off[0], cell[1] + off[1]], 3, a * 0.8, flags);
                    }
                    if self.pressed == [col, row] {
                        vui.blit_ex(r, 108, cell, 3, a * self.press * 0.6, 0);
                    }
                }
            }
            // the cursor ring, eased from the last key to this one
            let t = 1.0 - self.glide;
            let t = 1.0 - t * t;
            let from = [base[0] + self.last_key[0] * 27, base[1] + self.last_key[1] * 27];
            let to = [base[0] + self.key[0] * 27, base[1] + self.key[1] * 27];
            let ring = [from[0] + ((to[0] - from[0]) as f32 * t) as i32 - 4, from[1] + ((to[1] - from[1]) as f32 * t) as i32 + 5];
            vui.blit_ex(r, 89, ring, 3, a, 0);
        } else {
            let y = where_[1] + rows * 17 + 28;
            vui.blit_ex(r, 194, [where_[0] + 16 + 3, y + 4], 3, a * 0.75, 0);
            vui.draw_string_ex(r, &wide(&word(909)), where_[0] + 16 + 39, y, text_c, true);
            vui.blit_ex(r, 69, [where_[0] + 121 + 3, y + 5], 3, a * 0.75, 0);
            vui.draw_string_ex(r, &wide(&word(753)), where_[0] + 121 + 23, y, text_c, true);
            if self.multi_line {
                let s = format!("{}+{} = {}", word(905), word(906), word(909));
                vui.draw_string_ex(r, &wide(&s), where_[0] + 276, y, text_c, true);
            }
        }
        // the text, scrolled to keep the caret's line in view (what is typed:
        // never translated, its caret measured on a piece of it)
        let _keep = lang::keep();
        self.begin_composed();
        self.wrap_lines(vui, r);
        let lc = self.cursor_line_col().unwrap_or([0, 0]);
        let ly = lc[1] as i32;
        if ly < self.top {
            self.top = ly;
        } else if ly >= self.top + rows {
            self.top = ly + 1 - rows;
        }
        let mut y = self.pos[1] + 16;
        let mut caret = [self.pos[0] + 22, y + 5];
        let h = vui.font_height(r);
        for i in self.top..self.top + rows {
            let iu = i as usize;
            if iu < self.lines.len() {
                let l = self.lines[iu];
                let buf: Vec<u16> = self.text[l.start..l.start + l.len]
                    .iter()
                    .map(|&c| if c == b'\n' as u16 { b' ' as u16 } else if self.password { b'*' as u16 } else { c })
                    .collect();
                // the line's runs, an item link's in the links' purple (one
                // run, the line itself, where it holds none)
                let mut x = 0;
                for (a, b, link) in self.runs(l.start, l.start + l.len) {
                    let run = &buf[a - l.start..b - l.start];
                    let c = if link { [crate::itemlink::COLOR[0], crate::itemlink::COLOR[1], crate::itemlink::COLOR[2], text_c[3]] } else { text_c };
                    r.draw_string([self.pos[0] + 23 + x, y + 1], shadow, run);
                    r.draw_string([self.pos[0] + 22 + x, y], c, run);
                    x += vui.string_width(r, run).max(0);
                }
                self.draw_marked(vui, r, l.start, l.start + l.len, [self.pos[0] + 22, y], text_c[3]);
            }
            if lc[1] == iu {
                let l = self.line(iu);
                let n = lc[0].min(self.text.len().saturating_sub(l.start));
                // measured on the line as drawn: the stars, for a password
                let shown = if self.password { vec![b'*' as u16; n] } else { self.text[l.start..l.start + n].to_vec() };
                caret = [self.pos[0] + vui.string_width(r, &shown) + 22, y + 5];
            }
            y = y - 4 + h;
        }
        r.note_caret([caret[0], caret[1] - 5, caret[0] + 2, caret[1] + h - 5]);
        if ((now - self.last_input) / 500) & 1 == 0 {
            vui.fill_rectangle(r, [caret, [caret[0] + 2, caret[1] + h - 5]], text_c);
        }
        self.end_composed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The options' Keyboard on Compact (petition 1633): the compact face
    /// whether the box was opened by Enter or by a controller's R3, once a
    /// keyboard has been used; the soft keyboard with the other setting, with
    /// no keyboard used yet, and after the touch screen is touched (the
    /// controls: the face as the last key alone picked it).
    #[test]
    fn compact_keyboard_holds_for_a_controller() {
        screen_touched();
        assert!(!compact_face(false, true), "no keyboard yet: a controller's press shows the soft keyboard");
        assert!(compact_face(true, true), "Enter: compact");
        keyboard_pressed();
        assert!(compact_face(false, true), "R3 after a keyboard was used: compact, as Enter");
        assert!(!compact_face(false, false), "the other setting: the soft keyboard");
        assert!(!compact_face(true, false), "the other setting, from the keyboard too");
        screen_touched();
        assert!(!compact_face(false, true), "a finger on the screen: no keyboard at hand");
    }

    /// Square (133) backs on either face, as the chat line's soft keyboard
    /// has it: a character off before the caret, the refusal's sound (9) on
    /// an empty box; held, it does not repeat. (`PAD_ONLY` is shared with
    /// other tests running at once; Square's answer does not depend on it.)
    #[test]
    fn square_backs_on_either_face() {
        let (vui, r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        for compact in [false, true] {
            let mut e = EditBox::default();
            e.set_text(&wide("abc"));
            let mut cues = Vec::new();
            set_pad_only(compact);
            e.key(&vui, &r, 133, 0, &mut cues);
            assert_eq!(String::from_utf16_lossy(&e.text), "ab", "compact {compact}");
            assert_eq!(cues, vec![11]);
            assert_eq!(e.repeat_key, 0, "no repeat while held");
            e.key_up(133);
            e.key(&vui, &r, 133, 0, &mut cues);
            e.key(&vui, &r, 133, 0, &mut cues);
            cues.clear();
            e.key(&vui, &r, 133, 0, &mut cues);
            assert!(e.text.is_empty());
            assert_eq!(cues, vec![9], "an empty box refuses");
        }
    }

    /// `MoveKey` steps over empty cells and wraps at the edges: from the
    /// top-left, up wraps to the bottom row's first key, left to the last
    /// column; the two empty cells at the bottom right are skipped.
    #[test]
    fn the_soft_keyboard_cursor_wraps_and_skips() {
        let mut e = EditBox::default();
        let mut cues = Vec::new();
        e.move_key([0, -1], &mut cues);
        assert_eq!(e.key, [0, 5]);
        e.key = [8, 5];
        e.move_key([1, 0], &mut cues);
        assert_eq!(e.key, [0, 5], "cells 64 and 65 are empty, so it wraps");
        e.multi_line = true;
        e.key = [8, 5];
        e.move_key([1, 0], &mut cues);
        assert_eq!(e.key, [9, 5], "multi-line: cell 64 is the newline key");
        e.key = [0, 0];
        e.move_key([-1, 0], &mut cues);
        assert_eq!(e.key, [10, 0]);
        assert!(cues.iter().all(|&c| c == 11));
    }

    /// A pointer on the soft keyboard: a key puts the cursor there and
    /// presses it, an empty cell or the gap between keys nothing, the
    /// legend its keys (Space's left out where spaces are not allowed);
    /// on the compact face its legend's two (Done, Cancel: Network Setup's
    /// submit with a mouse, F3 20261026-202044) and nothing on the text;
    /// off the box `None`.
    #[test]
    fn a_pointer_presses_the_key_or_legend_under_it() {
        let mut e = EditBox::default();
        let base = [e.pos[0] + 16, e.pos[1] + e.rows * 17 + 28];
        let at = |c: i32, r: i32| [(base[0] + c * 27 + 13) as f32, (base[1] + r * 27 + 13) as f32];
        assert_eq!(e.point_with(at(7, 1), true), Some(Some(134)));
        assert_eq!((e.key, e.cell(e.key)), ([7, 1], b'6'));
        assert_eq!(e.point_with(at(9, 5), true), Some(None), "cell 64 is empty in a one-line box");
        assert_eq!(e.point_with([at(1, 1)[0] + 13.5, at(1, 1)[1]], true), Some(None), "between two keys");
        let lx = e.pos[0] + 340;
        let legend = |row: i32| [lx as f32, (base[1] + row * 27 + 10) as f32];
        assert_eq!(e.point_with(legend(1), true), Some(Some(143)), "R2: done");
        assert_eq!(e.point_with(legend(3), true), Some(Some(135)), "circle: a space");
        e.allow_spaces = false;
        assert_eq!(e.point_with(legend(3), true), Some(Some(132)), "no Space row: triangle moves up");
        let text = [(e.pos[0] + 100) as f32, (e.pos[1] + 20) as f32];
        assert_eq!(e.point_with(text, false), Some(None), "the compact face: on the text, no key");
        let (cx, cy) = (e.pos[0], e.pos[1] + e.rows * 17 + 36);
        let compact = |dx: i32| [(cx + dx) as f32, cy as f32];
        assert_eq!(e.point_with(compact(60), false), Some(Some(143)), "the compact face's Done: R2");
        assert_eq!(e.point_with(compact(150), false), Some(Some(132)), "its Cancel: triangle");
        assert_eq!(e.point_with(compact(300), false), Some(None), "past its legend, no key");
        assert_eq!(e.point_with(at(7, 1), false), None, "the compact face is shorter: no keys there");
        assert_eq!(e.point_with([(lx - 345) as f32, at(0, 0)[1]], true), None, "left of the box");
    }

    /// `InsertChar`: spaces refused where not allowed, the buffer kept one
    /// short for the terminator.
    /// Everything a console's own keyboard can put in, and nothing else
    /// (`OnKeyDown`'s list and `sKeys`, viwndedit.cpp): a console has no way to
    /// type a `|`, and its text box cannot take a run of them.
    #[test]
    fn typable_is_the_consoles_keyboard() {
        let mut soft: Vec<char> = KEYS.iter().filter(|&&k| k > 16).map(|&k| k as char).collect();
        soft.extend("-~,\"_' ".chars()); // the soft keyboard's special keys (11-16, 2)
        for c in soft {
            assert!(typable(c), "the soft keyboard's {c:?}");
        }
        // and `#` (Live petition 5607), past the console's own
        for c in "abcxyzABCXYZ0189!\"#%'()+,-./:;=?@_~".chars() {
            assert!(typable(c), "the keyboard's {c:?}");
        }
        for c in "|$&<>[]\\^`{}\n\r\t\u{0}\u{7f}\u{e9}\u{4e2d}\u{1f600}".chars() {
            assert!(!typable(c), "{c:?}");
        }
    }

    #[test]
    fn chat_takes_printable_ascii_except_the_formatting_bar() {
        let (vui, r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let input: String = (' '..='~').collect();
        let expected = wide(&input.replace('|', ""));
        for purpose in [0x0B0F_0000, 0x0B05_1006] { // ChatLine and Guild Say
            let mut e = EditBox { purpose, ..Default::default() };
            e.set_max_length(128);
            for c in input.chars() {
                e.key(&vui, &r, c as i32, 0, &mut Vec::new());
            }
            assert_eq!(e.text, expected, "typed {purpose:x}");
            e.clear();
            assert_eq!(e.paste(&input, 0), expected.len());
            assert_eq!(e.text, expected, "pasted {purpose:x}");
            e.clear();
            e.paste("WTB [shield] <$25> |\r\n\u{1f600}", 0);
            assert_eq!(e.text, wide("WTB [shield] <$25>  "));
        }
    }

    #[test]
    fn chat_symbols_stay_out_of_other_editors() {
        let (vui, r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let symbols = r"$&*<>[\]^`{|}";
        for purpose in [0, 0x0B04_0000, 0x0B05_100B] { // default, buddy name, guild MOTD
            let mut e = EditBox { purpose, ..Default::default() };
            e.set_max_length(128);
            for c in symbols.chars() {
                e.key(&vui, &r, c as i32, 0, &mut Vec::new());
            }
            assert!(e.text.is_empty());
            e.paste(symbols, 0);
            assert_eq!(e.text, wide("*")); // the soft keyboard already allows it
        }
    }

    #[test]
    fn a_paste_holds_to_it() {
        // ordinary text is as it was
        let plain = "Hail Lord Nagafen! 50% (of 1,000): don't-stop/go? a=b; c+d*e @f_g ~h \"i\".";
        assert_eq!(paste_chars(plain, false), plain);
        assert_eq!(paste_chars(plain, true), plain);
        // the character that brings a console down, and the rest of what it has no key for
        assert_eq!(paste_chars("|+|+|t||x|", false), "++tx");
        assert_eq!(paste_chars("|+|+|t||x|", true), "++tx");
        assert_eq!(paste_chars("a#b$c&d<e>f[g]h\\i^j`k{l}m", false), "a#bcdefghijklm");
        // line ends and tabs as spaces, one for a Windows line end
        assert_eq!(paste_chars("one\r\ntwo\nthree\rfour\tfive", false), "one two three four five");
        // where the box has lines they stay lines, the tab still a space
        assert_eq!(paste_chars("one\r\ntwo\nthree\rfour\tfive\n\n", true), "one\ntwo\nthree\nfour five\n\n");
        // what a web page or a word processor puts in, as the keyboard's own
        assert_eq!(paste_chars("don\u{2019}t \u{201c}go\u{201d} \u{2013} now\u{2026}\u{a0}ok", false), "don't \"go\" - now... ok");
        // what no keyboard here has: emoji, other scripts, surrogate pairs' worth, controls, a NUL
        assert_eq!(paste_chars("a\u{1f600}b\u{4e2d}c\u{e9}d\u{0}e\u{7}f\u{202e}g", false), "abcdefg");
        // a clipboard of a whole book costs what the longest box does
        assert!(paste_chars(&"a".repeat(1 << 20), false).len() == PASTE_MOST);
    }

    #[test]
    fn a_paste_goes_in_at_the_caret_up_to_the_boxs_length() {
        let mut e = EditBox::default();
        e.set_max_length(128);
        e.set_text(&wide("Hello world"));
        e.set_cursor(6);
        assert_eq!(e.paste("big |+wide ", 0), 10);
        assert_eq!(e.text, wide("Hello big +wide world"));
        assert_eq!(e.cursor, 16, "the caret after what went in");
        // the box's own length: one short of its buffer, as typing
        let mut e = EditBox::default();
        e.set_max_length(8);
        assert_eq!(e.paste("abcdefghijkl", 0), 7);
        assert_eq!(e.text, wide("abcdefg"));
        // a name's box takes no space, as typing
        let mut e = EditBox::default();
        e.set_max_length(13);
        e.allow_spaces = false;
        e.paste("Sir Robin", 0);
        assert_eq!(e.text, wide("SirRobin"));
        // a mail's body keeps its lines, as a console's Enter types them there
        let mut e = EditBox::default();
        e.set_multi_line(true);
        e.set_max_length(512);
        e.paste("HP: 11450\r\nDUR: 50", 0);
        assert_eq!(e.text, wide("HP: 11450\nDUR: 50"));
        // the control: a box of one line, the same text
        let mut e = EditBox::default();
        e.set_max_length(128);
        e.paste("HP: 11450\r\nDUR: 50", 0);
        assert_eq!(e.text, wide("HP: 11450 DUR: 50"));
    }

    /// The hostile mail of the tracer's crash can no longer be pasted: not one
    /// bar of the 360 characters goes in.
    #[test]
    fn the_crashing_gram_cannot_be_pasted() {
        let mut e = EditBox::default();
        e.set_multi_line(true);
        e.set_max_length(512);
        e.paste(&"|+".repeat(180), 0);
        assert!(!e.text.contains(&(b'|' as u16)));
    }

    /// The clipboard's keys go to the box on the screen, whichever it is; one
    /// no longer drawn neither says what it held nor takes a paste asked of it.
    #[test]
    fn the_box_on_the_screen_answers_the_clipboard() {
        let gone = || FIELD.with_borrow_mut(|f| f.drawn = Some(crate::clipboard::screen_time() - FIELD_GONE * 2.0));
        let mut cues = Vec::new();
        gone();
        assert!(!field_up());
        assert_eq!(field_text(), None);
        let mut e = EditBox::default();
        e.set_max_length(128);
        e.set_text(&wide("typed"));
        e.take_asks(0, &mut cues);
        assert!(field_up());
        assert_eq!(field_text().as_deref(), Some("typed"));
        // paste, one cue for all of it
        ask_paste(" more".to_string());
        e.take_asks(0, &mut cues);
        assert_eq!(e.text, wide("typed more"));
        assert_eq!(cues, [11]);
        assert_eq!(field_text().as_deref(), Some("typed more"));
        // cut
        cues.clear();
        ask_cut();
        e.take_asks(0, &mut cues);
        assert!(e.text.is_empty());
        assert_eq!(cues, [11]);
        assert_eq!(field_text(), None, "nothing in it to copy");
        // a password's is never copied or cut
        let mut p = EditBox::default();
        p.password = true;
        p.set_text(&wide("secret"));
        p.take_asks(0, &mut cues);
        assert_eq!(field_text(), None);
        ask_cut();
        p.take_asks(0, &mut cues);
        assert_eq!(p.text, wide("secret"));
        // pasting into one is fine
        ask_paste("!".to_string());
        p.take_asks(0, &mut cues);
        assert_eq!(p.text, wide("secret!"));
        // the box closed: it says nothing, and what was asked of it is dropped,
        // not left for the next
        ask_paste("late".to_string());
        gone();
        assert!(!field_up());
        assert_eq!(field_text(), None);
        let mut next = EditBox::default();
        next.set_max_length(128);
        next.take_asks(0, &mut cues);
        assert!(next.text.is_empty());
    }

    /// A font's widths, uneven (4 to 10 with the one each), with one character it
    /// lacks altogether ('?' too): a string holding it is -1 wide.
    struct Widths;
    impl Raster for Widths {
        fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
        fn string_width(&self, s: &[u16]) -> i32 {
            if s.contains(&0x2603) {
                return -1;
            }
            s.iter().map(|&c| 3 + (c as i32 * 7919) % 7 + 1).sum()
        }
        fn point_size(&self) -> i32 {
            16
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 640, 448]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    /// `WrapLines` as the game writes it, the line measured afresh at each
    /// character: the reference for the one kept as it grows.
    fn wrap_as_the_game(t: &[u16], r: &dyn Raster) -> Vec<(usize, usize, bool)> {
        let mut lines = Vec::new();
        let (mut i, mut start, mut last_space) = (0usize, 0usize, 0usize);
        while i < t.len() {
            if t[i] == b'\n' as u16 {
                lines.push((start, i + 1 - start, true));
                i += 1;
                last_space = 0;
                start = i;
            } else {
                if t[i] == b' ' as u16 {
                    last_space = i;
                }
                if r.string_width(&t[start..i]) > 388 {
                    if last_space != 0 {
                        lines.push((start, last_space + 1 - start, true));
                        i = last_space + 1;
                    } else {
                        lines.push((start, i - start, true));
                    }
                    start = i;
                    last_space = 0;
                } else {
                    i += 1;
                }
            }
        }
        if i > start {
            lines.push((start, i - start, false));
        }
        lines
    }

    /// The editor's lines are the game's for any text: words and spaces,
    /// line ends, runs with no space, a character the font lacks, a petition
    /// of 2,047 characters; with even widths and uneven ones.
    #[test]
    fn the_lines_are_the_games() {
        let vui = crate::pointer::testing::vui();
        let mut seed = 0x2545F491u32;
        let mut rand = move |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % n
        };
        let mut texts: Vec<Vec<u16>> = vec![
            Vec::new(),
            wide(&"The gate guard walks through the wall. ".repeat(60))[..2047].to_vec(),
            wide(&"x".repeat(2047)),
            wide(&" leading space, then words\n\nand blank lines\n"),
        ];
        for _ in 0..300 {
            let n = rand(2048) as usize;
            texts.push(
                (0..n)
                    .map(|_| match rand(40) {
                        0..=5 => b' ' as u16,
                        6 => b'\n' as u16,
                        7 if rand(20) == 0 => 0x2603,
                        _ => b'a' as u16 + rand(26) as u16,
                    })
                    .collect(),
            );
        }
        let rasters: [&dyn Raster; 2] = [&crate::pointer::testing::NullRaster, &Widths];
        for (k, r) in rasters.into_iter().enumerate() {
            for t in &texts {
                let mut e = EditBox::default();
                e.set_max_length(4096);
                e.text = t.clone();
                e.wrap_lines(&vui, r);
                let got: Vec<(usize, usize, bool)> = e.lines.iter().map(|l| (l.start, l.len, l.brk)).collect();
                assert_eq!(got, wrap_as_the_game(t, r), "raster {k}, a text of {}", t.len());
            }
        }
        // the control: the reference does wrap a long text, and differently
        // under the two rasters' widths
        let long = &texts[1];
        let (a, b) = (wrap_as_the_game(long, &crate::pointer::testing::NullRaster), wrap_as_the_game(long, &Widths));
        assert!(a.len() > 30 && b.len() > 30 && a != b, "{} and {} lines", a.len(), b.len());
    }

    /// Keys between two draws (a keyboard's, or a script's, come several a HUD
    /// frame): the lines are the game's from the last draw, the text longer by
    /// then, and Down or Up from the end of it worked off a caret those lines
    /// did not hold, moving it past the text's end, so the next character
    /// typed went in past it and the game stopped (`Vec::insert`; a PS2's
    /// fixed buffer drops the character). Now a caret move reads the lines as
    /// they stand. The control: the same keys with a draw between each.
    #[test]
    fn keys_between_draws_keep_the_caret_in_the_text() {
        let vui = crate::pointer::testing::vui();
        for draw_between in [false, true] {
            let mut r = crate::pointer::testing::NullRaster;
            let mut cues = Vec::new();
            let mut e = EditBox::default();
            e.set_multi_line(true);
            e.set_max_length(2048);
            e.set_text(&wide(&"The gate guard walks through the wall. ".repeat(40)[..1500]));
            e.draw(&vui, &mut r, 0, &mut cues);
            for (k, key) in [b'a' as i32, b'b' as i32, b' ' as i32, 20, b'c' as i32, 19, 20, 20, b'd' as i32].into_iter().enumerate() {
                e.key(&vui, &r, key, k as i64, &mut cues);
                assert!(e.cursor <= e.text.len(), "key {k}: the caret at {} of {}", e.cursor, e.text.len());
                if draw_between {
                    e.draw(&vui, &mut r, k as i64, &mut cues);
                }
            }
            assert_eq!(e.text.len(), 1505, "every character typed went in");
        }
    }

    /// A box of lines (a petition's, a mail's body): Enter (13) types a new
    /// line, and Shift+Enter (4, as `VIKeyboard` makes it; the legend's
    /// "Shift+Enter = End", petition 1626) ends it with the text kept, as R2
    /// (143) does. The control: a box of one line ends at Enter.
    #[test]
    fn shift_enter_ends_a_box_of_lines() {
        let vui = crate::pointer::testing::vui();
        let r = crate::pointer::testing::NullRaster;
        let mut cues = Vec::new();
        let mut e = EditBox::default();
        e.set_multi_line(true);
        e.set_max_length(512);
        e.purpose = 7;
        for key in [b'a' as i32, 13, b'b' as i32] {
            assert!(matches!(e.key(&vui, &r, key, 0, &mut cues), EditUp::None));
        }
        assert_eq!(e.text, wide("a\nb"));
        assert!(matches!(e.key(&vui, &r, 4, 0, &mut cues), EditUp::Done(7)), "Shift+Enter ends it");
        assert_eq!(e.text, wide("a\nb"), "with the text as typed");
        assert!(matches!(e.key(&vui, &r, 143, 0, &mut cues), EditUp::Done(7)), "as R2 does");
        let mut e = EditBox::default();
        e.set_max_length(128);
        e.purpose = 7;
        assert!(matches!(e.key(&vui, &r, 13, 0, &mut cues), EditUp::Done(7)), "the control: one line");
    }

    #[test]
    fn insert_keeps_room_for_the_terminator() {
        let mut e = EditBox::default();
        e.set_max_length(4);
        for c in b"abcd" {
            e.insert(*c as u16, 0);
        }
        assert_eq!(e.text, wide("abc"));
        e.allow_spaces = false;
        e.set_max_length(8);
        assert!(!e.insert(b' ' as u16, 0));
        assert!(e.insert(b'x' as u16, 0));
        e.backspace(0);
        assert!(e.text.is_empty() && e.cursor == 0);
    }

    /// The links of `e` as (the words they cover, list, key).
    fn linked(e: &EditBox) -> Vec<(String, u8, u32)> {
        e.links.iter().map(|l| (String::from_utf16_lossy(&e.text[l.start..l.start + l.len]), l.list, l.key)).collect()
    }

    /// An item link is one unit: in at the caret (a space before it after a
    /// word), the caret stepping over it either way, typing beside it moving it
    /// along, never landing in it, and Backspace at its end taking it whole. The
    /// controls: a character's Backspace takes one; set_text and clear drop links.
    #[test]
    fn a_link_is_one_unit() {
        let mut e = EditBox::default();
        e.set_max_length(128);
        e.set_text(&wide("see"));
        assert!(e.insert_link(&wide("Rusty Sword"), 0, 7, 0));
        assert_eq!(e.text, wide("see Rusty Sword"));
        assert_eq!(linked(&e), vec![("Rusty Sword".into(), 0, 7)]);
        assert_eq!(e.cursor, 15, "after it");
        for c in " ok".chars() {
            e.insert(c as u16, 0);
        }
        // left from the end: three characters, then the whole link at once
        for _ in 0..3 {
            e.set_cursor(e.cursor as isize - 1);
        }
        assert_eq!(e.cursor, 15);
        e.set_cursor(e.cursor as isize - 1);
        assert_eq!(e.cursor, 4, "over the link to its start");
        e.set_cursor(e.cursor as isize + 1);
        assert_eq!(e.cursor, 15, "and back over it");
        // typing before it moves it along
        e.set_cursor(0);
        e.insert(b'I' as u16, 0);
        e.insert(b' ' as u16, 0);
        assert_eq!(e.text, wide("I see Rusty Sword ok"));
        assert_eq!(linked(&e), vec![("Rusty Sword".into(), 0, 7)]);
        // a second link, from the bank, between
        e.set_cursor(17);
        assert!(e.insert_link(&wide("Helm"), 1, 3, 0));
        assert_eq!(e.text, wide("I see Rusty Sword Helm ok"));
        assert_eq!(linked(&e), vec![("Rusty Sword".into(), 0, 7), ("Helm".into(), 1, 3)]);
        // Backspace at the first link's end takes it whole; the second moves back
        e.set_cursor(17);
        assert!(e.backspace(0));
        assert_eq!(e.text, wide("I see  Helm ok"));
        assert_eq!(linked(&e), vec![("Helm".into(), 1, 3)]);
        assert_eq!(e.cursor, 6);
        // the control: a character's Backspace takes one, the link moving back by it
        assert!(e.backspace(0));
        assert_eq!(e.text, wide("I see Helm ok"));
        assert_eq!(linked(&e), vec![("Helm".into(), 1, 3)]);
        e.set_text(&wide("new"));
        assert!(e.links.is_empty(), "set_text drops the links");
        assert!(e.insert_link(&wide("Helm"), 1, 3, 0));
        e.clear();
        assert!(e.links.is_empty() && e.text.is_empty(), "and clear");
    }

    /// Four links at most a line, and none past the box's length (the name
    /// counts); the controls: the fourth and one that just fits go in.
    #[test]
    fn links_keep_to_the_line() {
        let mut e = EditBox::default();
        e.set_max_length(128);
        for k in 0..4 {
            assert!(e.insert_link(&wide("Sword"), 0, k, 0), "link {k}");
        }
        assert!(!e.insert_link(&wide("Sword"), 0, 9, 0), "a fifth");
        let mut e = EditBox::default();
        e.set_max_length(12);
        e.set_text(&wide("abc"));
        assert!(!e.insert_link(&wide("Long Sword"), 0, 1, 0), "3, a space and 10 is no room in 11");
        assert!(e.insert_link(&wide("Daggers"), 0, 1, 0), "3, a space and 7 fits");
        assert_eq!(e.text, wide("abc Daggers"));
    }

    /// A line holding a link is drawn as its runs, the link's in the links'
    /// purple; the control: a line with none is the one run it always was.
    #[test]
    fn a_link_is_drawn_in_its_colour() {
        #[derive(Default)]
        struct Runs(Vec<(String, [f32; 4])>, Vec<[[i32; 2]; 4]>);
        impl Raster for Runs {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn fill_fan(&mut self, color: [f32; 4], corners: [[i32; 2]; 4]) {
                if color == [1.0; 4] { self.1.push(corners); }
            }
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], c: [f32; 4], s: &[u16]) {
                if c[0] + c[1] + c[2] > 0.0 {
                    self.0.push((String::from_utf16_lossy(s), c));
                }
            }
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
        let vui = crate::pointer::testing::vui();
        let mut cues = Vec::new();
        let mut e = EditBox::default();
        e.set_max_length(128);
        e.set_text(&wide("see"));
        e.insert_link(&wide("Rusty Sword"), 0, 7, 0);
        e.insert(b'!' as u16, 0);
        let mut r = Runs::default();
        e.draw(&vui, &mut r, 1000, &mut cues);
        let lines: Vec<(String, bool)> = r.0.iter().filter(|(t, _)| ["see ", "Rusty Sword", "!"].contains(&t.as_str())).map(|(t, c)| (t.clone(), c[0] == crate::itemlink::COLOR[0] && c[1] == crate::itemlink::COLOR[1])).collect();
        assert_eq!(lines, vec![("see ".into(), false), ("Rusty Sword".into(), true), ("!".into(), false)]);
        let mut r = Runs::default();
        e.draw_inline(&vui, &mut r, [12, 24, 123, 41], "Say", 0);
        let words: Vec<_> = r.0.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(words, ["Say> ", "y Sword", "!"]);
        assert_eq!(r.0[1].1, crate::itemlink::COLOR);
        assert_eq!(r.1.last().unwrap()[0], [119, 27], "caret at the visible draft's end");
        e.cursor = 0;
        let mut r = Runs::default();
        e.draw_inline(&vui, &mut r, [12, 24, 123, 41], "Say", 0);
        let words: Vec<_> = r.0.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(words, ["Say> ", "see ", "Rust"]);
        assert_eq!(r.1.last().unwrap()[0], [55, 27], "caret before the first character");
        let mut e = EditBox::default();
        e.set_max_length(128);
        e.set_text(&wide("see Rusty Sword!"));
        let mut r = Runs::default();
        e.draw(&vui, &mut r, 1000, &mut cues);
        assert!(r.0.iter().any(|(t, _)| t == "see Rusty Sword!"), "the control: one run");
    }

    fn typed(e: &mut EditBox, text: &str) -> Vec<i32> {
        let (vui, r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut cues = Vec::new();
        for k in typed_keys(text) {
            assert_eq!(e.key(&vui, &r, k, 0, &mut cues), EditUp::None);
        }
        cues
    }

    /// One line of each language, as its keyboard or input method gives it.
    const LINES: [&str; 11] = [
        "\u{bf}Qu\u{e9} pas\u{f3}, ni\u{f1}o?",
        "N\u{e3}o, cora\u{e7}\u{e3}o",
        "\u{c7}a va, c\u{153}ur na\u{ef}f",
        "Gr\u{fc}\u{df}e, \u{c4}rger",
        "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{451}\u{436}!",
        "\u{3053}\u{3093}\u{306b}\u{3061}\u{306f}\u{3001}\u{6f22}\u{5b57}\u{3002}",
        "\u{c548}\u{b155}\u{d558}\u{c138}\u{c694} \u{314b}\u{314b}",
        "\u{4f60}\u{597d}\u{ff0c}\u{9a91}\u{58eb}\u{ff01}",
        "Za\u{17c}\u{f3}\u{142}\u{107} g\u{119}\u{15b}l\u{105} ja\u{17a}\u{144}",
        "\u{130}yi, \u{131}\u{15f}\u{131}k da\u{11f}\u{131}",
        "plain English #1?",
    ];

    /// What is typed in each language is in the box as typed, one place to
    /// a letter; a name's box, a password's and an account's take none of it
    /// (the controls), and `|` stays out everywhere.
    #[test]
    fn every_language_is_typed_and_a_name_is_not() {
        for line in LINES {
            for purpose in [0, 0x0B0F_0000] {
                let mut e = EditBox::default();
                e.set_max_length(128);
                e.purpose = purpose;
                typed(&mut e, line);
                assert_eq!(String::from_utf16_lossy(&e.text), line);
                assert_eq!(e.cursor, line.chars().count());
                let mut p = EditBox::default();
                p.set_max_length(128);
                p.purpose = purpose;
                p.paste(line, 0);
                assert_eq!(String::from_utf16_lossy(&p.text), line, "pasted");
            }
            let ascii: String = line.chars().filter(|&c| typable(c)).collect();
            for how in 0..3 {
                let mut e = EditBox::default();
                e.set_max_length(128);
                match how {
                    0 => e.purpose = 0x0B04_0000,
                    1 => e.password = true,
                    _ => e.set_letters(false),
                }
                typed(&mut e, line);
                assert_eq!(String::from_utf16_lossy(&e.text), ascii, "how {how}");
                e.clear();
                e.paste(line, 0);
                assert_eq!(String::from_utf16_lossy(&e.text), ascii, "how {how}, pasted");
            }
        }
        let mut e = EditBox::default();
        typed(&mut e, "a|\u{7}\u{200f}\u{e001}\u{1f600}\u{3000}b");
        assert_eq!(String::from_utf16_lossy(&e.text), "a b", "no bar, control, mark of direction, no one's letter or emoji; a wide space is a space");
        // what typed ASCII always did: '*' is the soft keyboard's outside chat
        let mut e = EditBox::default();
        typed(&mut e, "a*b");
        assert_eq!(String::from_utf16_lossy(&e.text), "ab");
    }

    /// Text without spaces fills the box's rows after a word with one.
    #[test]
    fn chinese_wraps_between_its_letters() {
        let mut e = EditBox::default();
        e.set_max_length(128);
        e.set_text(&wide(&("ab ".to_string() + &"\u{4f60}".repeat(60))));
        e.wrap_lines(&crate::pointer::testing::vui(), &Seen::default());
        assert_eq!(e.lines.iter().map(|l| (l.start, l.len)).collect::<Vec<_>>(), [(0, 39), (39, 24)], "not (0, 3) first");
    }

    /// The box's length counts letters, whatever their alphabet.
    #[test]
    fn a_length_is_in_letters() {
        let mut e = EditBox::default();
        e.set_max_length(5);
        let cues = typed(&mut e, "\u{c548}\u{b155}\u{d558}\u{c138}\u{c694}");
        assert_eq!((String::from_utf16_lossy(&e.text).as_str(), cues), ("\u{c548}\u{b155}\u{d558}\u{c138}", vec![11, 11, 11, 11, 9]));
    }

    #[test]
    fn a_letter_in_pieces_is_put_together() {
        for (pieces, whole) in [
            ("e\u{301}a\u{303}o\u{308}c\u{327}", "\u{e9}\u{e3}\u{f6}\u{e7}"),
            ("z\u{307}s\u{301}g\u{306}I\u{307}s\u{327}", "\u{17c}\u{15b}\u{11f}\u{130}\u{15f}"),
            ("\u{438}\u{306}\u{435}\u{308}", "\u{439}\u{451}"),
            ("\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}\u{110b}\u{1165}", "\u{d55c}\u{ad6d}\u{c5b4}"),
            ("\u{304b}\u{3099}\u{306f}\u{309a}\u{30a6}\u{3099}", "\u{304c}\u{3071}\u{30f4}"),
            ("q\u{301}\u{3042}\u{3099}\u{306f}", "q\u{3042}\u{306f}"),
        ] {
            let mut e = EditBox::default();
            typed(&mut e, pieces);
            assert_eq!(String::from_utf16_lossy(&e.text), whole);
        }
    }

    /// The caret and Backspace go by whole characters; one of two units from
    /// elsewhere goes whole too (a plain unit less would leave half of it).
    #[test]
    fn the_caret_goes_by_characters() {
        let (vui, r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut cues = Vec::new();
        let mut e = EditBox::default();
        e.set_text(&wide("\u{c548}\u{1f600}\u{e9}b"));
        let mut at = vec![e.cursor];
        for _ in 0..4 {
            e.key(&vui, &r, 17, 0, &mut cues);
            at.push(e.cursor);
        }
        assert_eq!(at, [5, 4, 3, 1, 0]);
        e.key(&vui, &r, 18, 0, &mut cues);
        e.key(&vui, &r, 18, 0, &mut cues);
        assert_eq!(e.cursor, 3);
        e.key(&vui, &r, 8, 0, &mut cues);
        assert_eq!((String::from_utf16_lossy(&e.text).as_str(), e.cursor), ("\u{c548}\u{e9}b", 1));
        e.key(&vui, &r, 8, 0, &mut cues);
        typed(&mut e, "\u{d55c}");
        assert_eq!((String::from_utf16_lossy(&e.text).as_str(), e.cursor), ("\u{d55c}\u{e9}b", 1));
    }

    /// What a box draws: its strings, where its caret is said to be, and the
    /// rectangles it fills. Every letter 10 wide.
    #[derive(Default)]
    struct Seen {
        strings: Vec<String>,
        caret: Option<[i32; 4]>,
        fills: Vec<[[i32; 2]; 4]>,
    }

    impl Raster for Seen {
        fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], c: [[i32; 2]; 4]) {
            self.fills.push(c);
        }
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16]) {
            self.strings.push(String::from_utf16_lossy(s));
        }
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
        fn string_width(&self, s: &[u16]) -> i32 {
            s.len() as i32 * 10
        }
        fn point_size(&self) -> i32 {
            21
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 639, 447]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
        fn note_caret(&mut self, at: [i32; 4]) {
            self.caret = Some(at);
        }
    }

    /// What the input method shows is drawn at the caret, underlined, its
    /// clause twice, the caret after it, on either face of the box; the text,
    /// the caret and the links are as they were after. The controls: a name's
    /// box draws none of it, and with nothing being put together no line is
    /// drawn.
    #[test]
    fn what_is_being_put_together_is_drawn_and_not_kept() {
        let vui = crate::pointer::testing::vui();
        set_pad_only(true);
        for inline in [true, false] {
            let mut e = EditBox::default();
            e.set_max_length(128);
            e.set_linked(&wide("ab Sword c"), &[TextLink { start: 3, len: 5, list: 0, key: 1 }]);
            e.cursor = 2;
            let mut draw = |e: &mut EditBox| {
                let mut r = Seen::default();
                // (half a blink on: the caret itself is not among the rectangles)
                if inline { e.draw_inline(&vui, &mut r, [0, 0, 400, 20], "Say", 500) } else { e.draw(&vui, &mut r, 500, &mut Vec::new()) }
                r
            };
            crate::ime::compose("", None);
            let plain = draw(&mut e);
            crate::ime::compose("\u{306b}\u{307b}\u{3093}", Some((3, 9)));
            let with = draw(&mut e);
            assert!(with.strings.iter().any(|s| s == "ab\u{306b}\u{307b}\u{3093} "), "{:?}", with.strings);
            assert!(!plain.strings.iter().any(|s| s.contains('\u{306b}')));
            assert_eq!(with.fills.len(), plain.fills.len() + 2);
            let lines = &with.fills[with.fills.len() - 2..];
            assert_eq!(lines.iter().map(|c| (c[2][0] - c[0][0], c[2][1] - c[0][1])).collect::<Vec<_>>(), [(29, 1), (19, 2)]);
            assert_eq!(with.caret.unwrap()[0] - plain.caret.unwrap()[0], 30);
            assert_eq!((String::from_utf16_lossy(&e.text).as_str(), e.cursor, e.links[0].start, e.marked.is_some()), ("ab Sword c", 2, 3, false));
            e.set_letters(false);
            assert_eq!(draw(&mut e).fills.len(), plain.fills.len(), "a box that takes no letters");
            crate::ime::compose("", None);
        }
    }
}
