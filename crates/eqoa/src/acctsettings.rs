//! Settings Transfer: the player's settings taken from one device to another
//! (jibrish, 2026-12-07: "would it be possible to give players the option to
//! import UI settings between clients / characters?", then "Build both"). The
//! client's own, two ways, one format:
//!
//! - kept on the server, by the account: a server that offers it
//!   (go-eqoa-server's 0x7EB8, `net::session::OP_ACCOUNT_SETTINGS`, at every
//!   world entry) keeps a few sets for the account by name, never reading
//!   inside them. Save to Account keeps this device's under its kind's name
//!   (`pc`, `pad` or `touch`, [`Device`]); Load from Account picks one of the
//!   account's (their list asked for once after each offer) and, at a second
//!   ✕, puts it in place of the settings here. A server that makes no offer
//!   (a PS2's server, the reference server's, an older go-eqoa-server) is
//!   asked nothing, and the two rows say "Not on this server";
//! - a code: a set as text (base64url behind [`CODE_PREFIX`],
//!   only characters an edit box's paste keeps, `editbox::paste_chars`), put on
//!   the clipboard by Copy Settings Code (the options, no UI, no keys), Copy
//!   UI Code (the UI alone) or Copy Keybinds Code (the keys alone; jibrish,
//!   2026-12-08, `settings::transfer::Kind`) (natively the system's, in a page
//!   `window.eqoaCopyText`, web/main.js; Android has no clipboard of the
//!   game's, which the row says) and loaded, whichever it is, by Paste
//!   Settings Code from the game's edit box, on any server, in the world.
//!
//! A set ([`pack`]): `EQS`, a u8 version (1), then entries (a u8 name length,
//! the name, a u32 length and that many bytes), the whole raw deflate. What it
//! holds and how a set is put in place is `settings::transfer`'s: an
//! account's holds the Options window's settings, the Extended rows but the
//! device's own graphics, both interfaces' HUD layouts and windows, the named
//! HUD layouts and the keys, buttons and macros, a code one of those three
//! parts; never a login, the home shard, a window's place, the
//! waypoints, a character's own (quick bars, auto slots, the quest guide) or
//! a disc's. The rows are Extended > Other > Settings Transfer's (`options`);
//! play's half is `acctplay`.

use net::session::{AccountSet, AccountSetResult};
use std::io::{Read, Write};

/// A set's first bytes and the version this client writes and reads.
pub const MAGIC: &[u8; 3] = b"EQS";
pub const VERSION: u8 = 1;
/// The most bytes of a set, packed: the server's most
/// (`net::session::ACCOUNT_SET_MOST`), and a code's too.
pub const SET_MOST: usize = net::session::ACCOUNT_SET_MOST;
/// The most a set unpacks to: past it the set is not read.
const RAW_MOST: usize = 1 << 20;
/// What a settings code starts with (any case when read).
pub const CODE_PREFIX: &str = "EQOA:";
/// A code's longest: the prefix and the most set in base64url.
pub const CODE_MOST: usize = CODE_PREFIX.len() + (SET_MOST * 4).div_ceil(3);
/// The paste box's length (`editbox::EditBox::set_max_length`, the terminator
/// counted): any text a paste can bring (`editbox::PASTE_MOST`), the longest
/// code with it.
pub const CODE_BOX: usize = crate::editbox::PASTE_MOST + 1;
const _: () = assert!(CODE_MOST <= crate::editbox::PASTE_MOST && CODE_MOST < CODE_BOX, "a paste takes the longest code whole");

/// What the player is told when a set or a code does not read.
pub const NOT_A_CODE: &str = "Not a settings code";
pub const UNREADABLE: &str = "Settings can't be read";
pub const NEWER: &str = "Update to load these";
/// Save to Account's and Load from Account's value with no offer.
pub const NOT_HERE: &str = "Not on this server";

/// Settings Transfer's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Save,
    Load,
    /// Copy Settings Code: the options, no UI, no keys
    Copy,
    /// Copy UI Code: the UI alone
    CopyUi,
    /// Copy Keybinds Code: the keys, buttons and macros alone
    CopyKeys,
    Paste,
}

impl Row {
    /// A copy row's code: what it holds.
    pub fn code_kind(self) -> Option<crate::settings::transfer::Kind> {
        use crate::settings::transfer::Kind;
        match self {
            Row::Copy => Some(Kind::Options),
            Row::CopyUi => Some(Kind::Ui),
            Row::CopyKeys => Some(Kind::Keys),
            _ => None,
        }
    }
}

/// The kind of device a set is saved from, its name on the server: a touch
/// screen's (a phone's or a tablet's: the touch pad shows from the start,
/// `viewer::touch_first`), else the interface it plays (the PC's or a
/// controller's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Pc,
    Pad,
    Touch,
}

impl Device {
    pub fn here() -> Device {
        if crate::viewer::touch_first() {
            Device::Touch
        } else if crate::settings::pc_mode() {
            Device::Pc
        } else {
            Device::Pad
        }
    }

    /// Its set's name on the server.
    pub fn name(self) -> &'static str {
        match self {
            Device::Pc => "pc",
            Device::Pad => "pad",
            Device::Touch => "touch",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Device::Pc => "PC",
            Device::Pad => "Controller",
            Device::Touch => "Touch",
        }
    }
}

/// A set's name as the rows show it: a device's word for its name, else the
/// name.
pub fn set_label(name: &str) -> String {
    [Device::Pc, Device::Pad, Device::Touch].into_iter().find(|d| d.name() == name).map_or_else(|| name.to_string(), |d| d.label().to_string())
}

/// A set as Load from Account names it: "PC - Dec 7", the day it was saved
/// in the player's time.
pub fn list_text(s: &AccountSet) -> String {
    format!("{} - {}", lang::text(&set_label(&s.name)), day_text(crate::alarm::local_at(i64::from(s.saved_at))))
}

/// A date's month and day, "Dec 7".
fn day_text(t: (i32, i32, i32, i32, i32, i32)) -> String {
    let mon = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].get((t.1 - 1) as usize).copied().unwrap_or("???");
    format!("{} {}", lang::text(mon), t.2)
}

/// What a save's or a delete's result says on Save to Account's row
/// (`sets`: the most the offer said an account keeps).
pub fn result_text(r: &AccountSetResult, sets: u8) -> String {
    let what = set_label(&r.name);
    match r.status {
        AccountSetResult::DONE if r.op == net::session::ACCOUNT_SETTINGS_DELETE => format!("{what} deleted"),
        AccountSetResult::DONE => format!("Saved as {what}"),
        AccountSetResult::TOO_BIG => "Too big for this server".to_string(),
        AccountSetResult::FULL => format!("Account full ({sets} sets)"),
        AccountSetResult::BUSY => "Too many tries; wait".to_string(),
        AccountSetResult::BAD_NAME => "Refused by the server".to_string(),
        _ => "Not kept by the server".to_string(),
    }
}

/// A set packed: the entries after the magic and the version, deflated.
pub fn pack(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut raw = MAGIC.to_vec();
    raw.push(VERSION);
    for (name, b) in entries {
        raw.push(name.len().min(255) as u8);
        raw.extend(&name.as_bytes()[..name.len().min(255)]);
        raw.extend((b.len() as u32).to_le_bytes());
        raw.extend(b);
    }
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    // a Vec takes every write
    let _ = e.write_all(&raw);
    e.finish().unwrap_or_default()
}

/// A set's entries, each whole, in its order: none (and what to say) when it
/// does not inflate, is past [`RAW_MOST`], is not a set, is a later version's
/// or an entry is cut short.
pub fn unpack(set: &[u8]) -> Result<Vec<(String, Vec<u8>)>, &'static str> {
    let mut raw = Vec::new();
    flate2::read::DeflateDecoder::new(set).take(RAW_MOST as u64 + 1).read_to_end(&mut raw).map_err(|_| UNREADABLE)?;
    if raw.len() > RAW_MOST || raw.len() < 4 || &raw[..3] != MAGIC {
        return Err(UNREADABLE);
    }
    match raw[3] {
        VERSION => {}
        v if v > VERSION => return Err(NEWER),
        _ => return Err(UNREADABLE),
    }
    let mut r = net::stream::Reader::new(&raw[4..]);
    let mut out = Vec::new();
    while r.pos < r.data.len() {
        let n = r.u8() as usize;
        let name = r.bytes(n);
        let len = r.u32() as usize;
        let b = r.bytes(len);
        let Ok(name) = std::str::from_utf8(name) else { return Err(UNREADABLE) };
        if r.error {
            return Err(UNREADABLE);
        }
        out.push((name.to_string(), b.to_vec()));
    }
    Ok(out)
}

/// base64url's 64 characters (RFC 4648's URL-safe alphabet).
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// `b` in base64url, unpadded.
fn base64url(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (c.get(1).copied().unwrap_or(0) as u32) << 8 | c.get(2).copied().unwrap_or(0) as u32;
        for k in 0..=c.len() {
            s.push(B64[(n >> (18 - 6 * k) & 63) as usize] as char);
        }
    }
    s
}

/// base64url read back, padded or not (the standard alphabet's `+` and `/`
/// taken too); none with any other character, or a lone character left over.
fn from_base64url(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        } as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    (s.len() % 4 != 1).then_some(out)
}

/// A set as a settings code.
pub fn code(set: &[u8]) -> String {
    format!("{CODE_PREFIX}{}", base64url(set))
}

/// The set a settings code holds, whatever spaces and line ends a paste put
/// in it; none (and what to say) for anything else.
pub fn from_code(text: &str) -> Result<Vec<u8>, &'static str> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let body = t.get(..CODE_PREFIX.len()).filter(|p| p.eq_ignore_ascii_case(CODE_PREFIX)).map(|_| &t[CODE_PREFIX.len()..]).ok_or(NOT_A_CODE)?;
    from_base64url(body).filter(|set| !set.is_empty() && set.len() <= SET_MOST).ok_or(NOT_A_CODE)
}

/// What the rows show, and what their ✕ said, the Options window's
/// (`options::WndOptions::transfer`): play keeps it current each frame
/// (`acctplay`); on the title it stays as it starts, nothing offered and not
/// in the world.
#[derive(Debug, Default)]
pub struct Rows {
    /// the server's offer heard (Save and Load work)
    pub offered: bool,
    /// in the world (the code rows work)
    pub in_world: bool,
    /// the account's sets, as the server last listed them
    list: Vec<AccountSet>,
    /// Load from Account's pick in `list`
    pick: usize,
    /// Load from Account's first ✕ taken: the next loads
    armed: bool,
    /// what a row's ✕ said last (or what came of it), shown while it is chosen
    pub said: Option<(Row, String)>,
}

impl Rows {
    /// A row's value as its frame shows it.
    pub fn value(&self, row: Row) -> String {
        match row {
            Row::Save | Row::Load if !self.offered => NOT_HERE.to_string(),
            Row::Save => Device::here().label().to_string(),
            Row::Load => self.picked().map_or_else(|| "None saved".to_string(), list_text),
            Row::Copy | Row::CopyUi | Row::CopyKeys => "Copy".to_string(),
            Row::Paste => "Paste".to_string(),
        }
    }

    /// What the page says beside Back while `row` is chosen: what its ✕ said,
    /// else what it does.
    pub fn note(&self, row: Row) -> String {
        if let Some((r, s)) = &self.said
            && *r == row
        {
            return s.clone();
        }
        match row {
            Row::Save | Row::Load if !self.offered => "Not on this server",
            Row::Save => "Saves to your account",
            Row::Load if self.armed => "|x again to load it",
            Row::Load if self.list.is_empty() => "Save on a device first",
            Row::Load => "Keeps your graphics",
            Row::Copy | Row::CopyUi | Row::CopyKeys if cfg!(target_os = "android") => "Use Save to Account",
            Row::Copy => "Copies your options",
            Row::CopyUi => "Copies your UI layout",
            Row::CopyKeys => "Copies keys and macros",
            Row::Paste => "Loads any of the codes",
        }
        .to_string()
    }

    /// The set Load from Account shows.
    pub fn picked(&self) -> Option<&AccountSet> {
        self.list.get(self.pick).or(self.list.first())
    }

    /// Load from Account a step on (`d` > 0) or back, round the list:
    /// whether it moved (what was said then goes). Its first ✕ starts over
    /// either way.
    pub fn step(&mut self, d: i32) -> bool {
        self.armed = false;
        let n = self.list.len() as i64;
        if n < 2 {
            return false;
        }
        self.said = None;
        self.pick = (self.pick as i64 + i64::from(d.signum())).rem_euclid(n) as usize;
        true
    }

    /// The server's list, the set picked kept by its name.
    pub fn set_list(&mut self, list: Vec<AccountSet>) {
        let name = self.picked().map(|s| s.name.clone());
        self.pick = name.and_then(|n| list.iter().position(|s| s.name == n)).unwrap_or(0);
        if list.is_empty() {
            self.armed = false;
        }
        self.list = list;
    }

    /// Load from Account's ✕: the first arms it (false), the second loads
    /// (true).
    pub fn arm(&mut self) -> bool {
        self.said = None;
        self.armed = !self.armed;
        !self.armed
    }

    /// Load from Account left, or the window opened: a ✕ starts over.
    pub fn disarm(&mut self) {
        self.armed = false;
    }
}

/// Play's half of the requests under way (`acctplay`).
#[derive(Debug, Default)]
pub struct Link {
    /// the set Load from Account asked for, until it comes
    pub loading: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// base64url as RFC 4648 writes it (its test vectors, unpadded), and read
    /// back, padded, unpadded, in the standard alphabet; a lone character
    /// left or one outside it reads as nothing.
    #[test]
    fn base64url_both_ways() {
        for (plain, coded) in [("", ""), ("f", "Zg"), ("fo", "Zm8"), ("foo", "Zm9v"), ("foob", "Zm9vYg"), ("fooba", "Zm9vYmE"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64url(plain.as_bytes()), coded);
            assert_eq!(from_base64url(coded).as_deref(), Some(plain.as_bytes()));
        }
        let all: Vec<u8> = (0..=255).collect();
        let coded = base64url(&all);
        assert!(coded.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'), "{coded}");
        assert_eq!(from_base64url(&coded), Some(all.clone()));
        assert_eq!(from_base64url(&format!("{coded}==")), Some(all.clone()), "padding read");
        assert_eq!(from_base64url(&coded.replace('-', "+").replace('_', "/")), Some(all), "the standard alphabet's");
        assert_eq!(base64url(&[0xFB, 0xFF]), "-_8");
        assert_eq!(from_base64url("Zm9vY"), None, "a lone character left");
        assert_eq!(from_base64url("Zm9v!"), None, "the control: a character outside it");
    }

    /// A set packs and unpacks its entries in their order, empty ones too; a
    /// set cut short, one of a later version, a damaged one, one that is not
    /// a set and an entry cut short do not read (the control: the whole
    /// set reads).
    #[test]
    fn a_set_packs_and_unpacks() {
        let entries = vec![("game", vec![1u8; 1024]), ("client", b"lod=on\n".to_vec()), ("hud", Vec::new())];
        let set = pack(&entries);
        assert!(set.len() < 100, "deflated: {} bytes", set.len());
        let back = unpack(&set).unwrap();
        assert_eq!(back, entries.iter().map(|(n, b)| (n.to_string(), b.clone())).collect::<Vec<_>>());
        assert_eq!(unpack(&set[..set.len() / 2]), Err(UNREADABLE), "cut short");
        assert_eq!(unpack(b"not a set at all"), Err(UNREADABLE));
        let raw = |v: u8, tail: &[u8]| {
            let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(&[b'E', b'Q', b'S', v]).unwrap();
            e.write_all(tail).unwrap();
            e.finish().unwrap()
        };
        assert_eq!(unpack(&raw(2, &[])), Err(NEWER), "a later version");
        assert_eq!(unpack(&raw(0, &[])), Err(UNREADABLE));
        assert_eq!(unpack(&raw(1, &[4, b'g', b'a', b'm', b'e', 9, 0, 0, 0, 1])), Err(UNREADABLE), "an entry cut short");
        assert_eq!(unpack(&raw(1, &[])), Ok(Vec::new()), "the control: a set of nothing reads");
        // a bomb: a megabyte and more of zeros, past what a set unpacks to
        let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        e.write_all(&[b'E', b'Q', b'S', 1]).unwrap();
        e.write_all(&vec![0u8; RAW_MOST + 10]).unwrap();
        assert_eq!(unpack(&e.finish().unwrap()), Err(UNREADABLE), "past the most it unpacks to");
    }

    /// A code is the prefix and base64url, every character one an edit box's
    /// paste keeps (`editbox::paste_chars`), and reads back through spaces
    /// and line ends a chat program might put in it, its prefix in any case.
    /// The most a set can be, coded, goes through a paste whole and fits the
    /// paste box. Anything else is not a code.
    #[test]
    fn a_code_survives_a_paste() {
        let set: Vec<u8> = (0..SET_MOST).map(|k| (k * 7 + k / 255) as u8).collect();
        let c = code(&set);
        assert_eq!(c.len(), CODE_MOST, "the longest code");
        assert!(CODE_MOST < CODE_BOX && CODE_MOST <= crate::editbox::PASTE_MOST, "a paste takes it whole");
        let pasted = crate::editbox::paste_chars(&c, false);
        assert_eq!(pasted, c, "every character kept");
        let mut b = crate::editbox::EditBox::default();
        b.set_max_length(CODE_BOX);
        assert_eq!(b.paste(&c, 0), c.len(), "the paste box takes all of it");
        assert_eq!(from_code(&String::from_utf16_lossy(&b.text)), Ok(set.clone()));
        let typical = code(&set[..4000]);
        let wrapped: String = typical.as_bytes().chunks(76).map(|l| format!("{}\r\n", std::str::from_utf8(l).unwrap())).collect();
        assert_eq!(from_code(&crate::editbox::paste_chars(&format!("  {wrapped}"), false)), Ok(set[..4000].to_vec()), "line ends and spaces");
        assert_eq!(from_code(&format!("eqoa:{}", &c[CODE_PREFIX.len()..])), Ok(set), "any case");
        for bad in ["", "EQOA:", "hello", "EQOA:!!!!", "EQS1:Zm9v", "Zm9vYmFy"] {
            assert_eq!(from_code(bad), Err(NOT_A_CODE), "{bad:?}");
        }
        let past: Vec<u8> = vec![1; SET_MOST + 1];
        assert_eq!(from_code(&code(&past)), Err(NOT_A_CODE), "past the most");
        assert_eq!(from_code("EQOA:Zm9v"), Ok(b"foo".to_vec()), "the control: a code reads");
    }

    /// The rows: with no offer Save and Load say so, the code rows as ever;
    /// with one, the device's word and the list's pick ("PC - Dec 7"), stepped
    /// round and kept by its name when the list comes again; Load's first ✕
    /// arms it, the second loads, a step or the row left starts over; what a
    /// ✕ said shows on its own row alone.
    #[test]
    fn the_rows_values_and_notes() {
        crate::settings::testing::reset(false);
        let mut r = Rows::default();
        assert_eq!((r.value(Row::Save), r.value(Row::Load), r.value(Row::Copy), r.value(Row::Paste)), (NOT_HERE.into(), NOT_HERE.into(), "Copy".into(), "Paste".into()));
        assert_eq!(r.note(Row::Load), "Not on this server");
        r.offered = true;
        assert_eq!(r.value(Row::Save), "Controller", "a controller's interface");
        crate::settings::set_ui_mode(true).unwrap();
        assert_eq!(r.value(Row::Save), "PC", "the PC's");
        assert_eq!((r.value(Row::Load), r.note(Row::Load)), ("None saved".into(), "Save on a device first".into()));
        assert!(!r.step(1), "nothing to step round");
        let dec7 = 1_796_601_600; // 2026-12-07 00:00 UTC
        let set = |name: &str, at: u32| AccountSet { name: name.into(), bytes: 2000, saved_at: at };
        r.set_list(vec![set("pc", dec7 + 12 * 3600), set("touch", dec7 - 2 * 86400 + 12 * 3600), set("mine", dec7)]);
        assert_eq!(day_text(crate::alarm::civil(i64::from(dec7))), "Dec 7");
        assert!(r.value(Row::Load).starts_with("PC - Dec "), "{}", r.value(Row::Load));
        assert!(r.step(1));
        assert!(r.value(Row::Load).starts_with("Touch - Dec "));
        assert!(r.step(1) && r.step(1));
        assert_eq!(r.picked().map(|s| s.name.as_str()), Some("pc"), "round");
        assert!(r.step(-1));
        assert_eq!(r.picked().map(|s| s.name.as_str()), Some("mine"));
        assert!(r.value(Row::Load).starts_with("mine - "), "another name as it is");
        r.set_list(vec![set("mine", dec7 + 1), set("pc", dec7)]);
        assert_eq!(r.picked().map(|s| s.name.as_str()), Some("mine"), "kept by its name");
        r.set_list(vec![set("pc", dec7)]);
        assert_eq!(r.picked().map(|s| s.name.as_str()), Some("pc"), "gone: the first");
        assert!(!r.arm(), "the first ✕ arms");
        assert_eq!(r.note(Row::Load), "|x again to load it");
        assert!(r.arm(), "the second loads");
        assert!(!r.armed && r.note(Row::Load) != "|x again to load it");
        r.arm();
        r.step(1);
        assert!(!r.armed, "a step starts over");
        r.arm();
        r.disarm();
        assert!(!r.armed, "the row left starts over");
        r.said = Some((Row::Save, "Saved as PC".into()));
        assert_eq!((r.note(Row::Save), r.note(Row::Copy)), ("Saved as PC".into(), "Copies your options".into()), "on its own row");
        crate::settings::testing::reset(false);
    }

    /// The server's results as Save to Account says them, by its device's word.
    #[test]
    fn results_said() {
        let r = |op, status| result_text(&AccountSetResult { op, name: "touch".into(), status }, 4);
        assert_eq!(r(3, AccountSetResult::DONE), "Saved as Touch");
        assert_eq!(r(4, AccountSetResult::DONE), "Touch deleted");
        assert_eq!(r(3, AccountSetResult::FULL), "Account full (4 sets)");
        assert_eq!(r(3, AccountSetResult::BUSY), "Too many tries; wait");
        assert_eq!(r(3, 77), "Not kept by the server");
        assert_eq!((set_label("pad"), set_label("x")), ("Controller".into(), "x".into()));
    }
}
