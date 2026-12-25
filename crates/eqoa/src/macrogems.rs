//! Macro gems (the server owner, 2026-12-02: "the built in game macro system
//! (Z by default on PC), should be able to be turned into a spell gem and put
//! onto ones spellbar, 'castable'. So players can effectively keybind things
//! like emotes, follow etc."; "PC players or even controller"): a quick-chat
//! line (`quickchat`, L2's and the keyboard's Z: a text said, or `|n`, one of
//! its 34 commands, Wave to Alarm) on a slot of the spell bars, used as a
//! spell on the slot is used (its key, a click, ○ or E on the selection) and run
//! as a tap on its choice runs it.
//!
//! A choice's editor (a direction held) offers Put on Spell Bar under Done:
//! the edit is kept as Done keeps it, the menus close, and the gem is held
//! for a slot (`Held`): a slot's key, a click on its cell, or ○ (E) on the
//! bar's selection puts it there; △ or Escape lets it go. On a computer's bars a
//! gem held down two seconds is picked up as a spell's gem is and put on
//! another slot (a gem there changes places with it); a right click off the
//! bars takes it off. The same line put on the slot it is on takes it off,
//! as Memorize does a spell on its own slot; `/macrogem` lists them and takes
//! them off.
//!
//! The client's own: nothing is sent for a gem, and the server never hears
//! of it. A spell slot is the server's: a gem goes only on an empty slot (or
//! one with a gem), and a spell memorized onto a gem's slot takes the gem off.
//! The gems are the character's, kept on this computer (`FILE`, a line a gem,
//! as the auto slots' file keeps a character's).

use std::collections::BTreeMap;

/// The file the gems are kept in.
pub const FILE: &str = "macrogems.opt";

/// A macro gem's HUD entry (`hudmenu::Entry::msg`, the client's own; its id
/// is the slot): the game's are an ability's 0x8060000, an item's 0x2030000
/// and the live client's weapon set's (`gear::MSG`).
pub const MSG: u32 = 0x0B7F_0000;

/// A quick-chat line on a slot: its name (the choice's, as its menu shows it)
/// and the line as the choice keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gem {
    pub name: Vec<u16>,
    pub line: Vec<u16>,
}

/// What a gem does when used: as a tap on its choice does.
#[derive(Clone, Debug, PartialEq)]
pub enum Run {
    /// `|n`: the command's message and argument (`quickchat::COMMANDS`), for
    /// `VIWndGame::DoAction`
    Command(u32, i32),
    /// a text, said (`VIClientText::Expand`, then `ChatLine`), or a macro's
    /// lines run (`macrolines`)
    Say(Vec<u16>),
    /// a `|` line that names no command: nothing, as its choice does nothing
    Nothing,
}

impl Gem {
    /// What using it does.
    pub fn run(&self) -> Run {
        if crate::macrolines::is_macro(&self.line) {
            return Run::Say(self.line.clone());
        }
        if self.line.first() == Some(&(b'|' as u16)) {
            return crate::quickchat::command(&self.line).map_or(Run::Nothing, |(msg, arg)| Run::Command(msg, arg));
        }
        if self.line.is_empty() { Run::Nothing } else { Run::Say(self.line.clone()) }
    }

    /// The name as text.
    pub fn title(&self) -> String {
        String::from_utf16_lossy(&self.name)
    }
}

/// A gem held for a slot: from the quick chat's editor (`from` none) or
/// picked up off a slot (`from` that slot, which it left).
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub gem: Gem,
    pub from: Option<i64>,
}

/// What putting the held gem on a slot did.
#[derive(Clone, Debug, PartialEq)]
pub enum Put {
    /// it is on the slot (a gem it changed places with gone to `from`)
    On,
    /// the same line was on it: taken off (the quick chat's, as Memorize
    /// takes a spell off its own slot)
    Off,
    /// a gem there, replaced (from the quick chat: the old one is let go)
    Replaced(Gem),
}

/// The character's gems by slot, and the one held.
#[derive(Default)]
pub struct MacroGems {
    /// whose (the server id and the name), as `autocast` keys its slots
    who: Option<(i64, String)>,
    pub on: BTreeMap<i64, Gem>,
    pub held: Option<Held>,
    /// the held macro was just edited, and its gems with it: put on one of
    /// them it stays (`put`)
    pub keep_on: bool,
}

impl MacroGems {
    /// The character played: its gems read when it is another (one held is
    /// let go).
    pub fn character(&mut self, server_id: i64, name: &str) {
        if self.who.as_ref().is_some_and(|(i, n)| *i == server_id && n == name) {
            return;
        }
        let text = crate::settings::store_read(FILE).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        *self = MacroGems { who: Some((server_id, name.to_string())), on: kept_of(&text, server_id, name), held: None, keep_on: false };
    }

    fn keep(&self) {
        let Some((id, name)) = &self.who else { return };
        let text = crate::settings::store_read(FILE).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        if let Err(e) = crate::settings::store_write(FILE, with_kept(&text, *id, name, &self.on).as_bytes()) {
            crate::say(&format!("the macro gems were not kept: {e}"));
        }
    }

    pub fn get(&self, slot: i64) -> Option<&Gem> {
        self.on.get(&slot)
    }

    /// The gem off `slot`, kept.
    pub fn take(&mut self, slot: i64) -> Option<Gem> {
        let g = self.on.remove(&slot);
        if g.is_some() {
            self.keep();
        }
        g
    }

    /// Every gem off: how many there were.
    pub fn clear(&mut self) -> usize {
        let n = self.on.len();
        self.on.clear();
        if n > 0 {
            self.keep();
        }
        n
    }

    /// A macro edited in its menu: each gem of it (the name and lines it had)
    /// is what it is now, kept. How many there were.
    pub fn edited(&mut self, was: &Gem, is: &Gem) -> usize {
        let mut n = 0;
        for g in self.on.values_mut().filter(|g| *g == was) {
            *g = is.clone();
            n += 1;
        }
        if n > 0 {
            self.keep();
        }
        n
    }

    /// Picks the gem on `slot` up: off the slot and held.
    pub fn pick_up(&mut self, slot: i64) -> bool {
        let Some(gem) = self.take(slot) else { return false };
        self.held = Some(Held { gem, from: Some(slot) });
        true
    }

    /// The held gem put on `slot` (the caller has seen it is the gem's to
    /// take: no spell on it), kept. A gem picked up changes places with one
    /// there; from the quick chat it replaces it, or, the same line, takes it
    /// off.
    pub fn put(&mut self, slot: i64) -> Option<Put> {
        let held = self.held.take()?;
        let keep_on = std::mem::take(&mut self.keep_on);
        let there = self.on.remove(&slot);
        let put = match (there, held.from) {
            (Some(g), None) if g.line == held.gem.line && !keep_on => Put::Off,
            (Some(g), from) => {
                self.on.insert(slot, held.gem);
                match from {
                    Some(f) if f != slot => {
                        self.on.insert(f, g);
                        Put::On
                    }
                    _ => Put::Replaced(g),
                }
            }
            (None, _) => {
                self.on.insert(slot, held.gem);
                Put::On
            }
        };
        self.keep();
        Some(put)
    }

    /// The held gem let go: one picked up goes back to its slot (`back`)
    /// or is taken off. What was held.
    pub fn let_go(&mut self, back: bool) -> Option<Held> {
        let held = self.held.take()?;
        if back && let Some(slot) = held.from {
            self.on.entry(slot).or_insert_with(|| held.gem.clone());
        }
        if held.from.is_some() {
            self.keep();
        }
        Some(held)
    }
}

/// `\`, a tab and line ends written as escapes: a line keeps any character
/// the quick chat's edit box takes.
fn escape(s: &[u16]) -> String {
    let mut out = String::new();
    for c in char::decode_utf16(s.iter().copied()).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)) {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> Vec<u16> {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out.encode_utf16().collect()
}

/// A character's gems in the file: each its line, `<server id>:<name>`, the
/// slot, the name and the line, tab-separated.
fn kept_of(text: &str, server_id: i64, name: &str) -> BTreeMap<i64, Gem> {
    let me = format!("{server_id}:{name}");
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        if parts.next() != Some(me.as_str()) {
            continue;
        }
        let (Some(slot), Some(name), Some(l)) = (parts.next().and_then(|s| s.parse::<i64>().ok()), parts.next(), parts.next()) else { continue };
        let gem = Gem { name: unescape(name), line: unescape(l) };
        if (0..256).contains(&slot) && !gem.line.is_empty() {
            out.insert(slot, gem);
        }
    }
    out
}

/// The file with this character's lines made `on`, the others' as they are.
fn with_kept(text: &str, server_id: i64, name: &str, on: &BTreeMap<i64, Gem>) -> String {
    let me = format!("{server_id}:{name}");
    let mut out: String = text.lines().filter(|l| l.split('\t').next() != Some(me.as_str()) && !l.trim().is_empty()).map(|l| format!("{l}\n")).collect();
    for (slot, g) in on {
        out.push_str(&format!("{me}\t{slot}\t{}\t{}\n", escape(&g.name), escape(&g.line)));
    }
    out
}

/// `/macrogem`'s words.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// no word: the list
    List,
    /// `clear`: every gem off
    Clear,
    /// `clear <n>` or `off <n>`: spell gem n's off (n from 1)
    Off(i64),
    Help,
}

pub const HELP: &str = "/macrogem: your macro gems; /macrogem clear <gem number>; /macrogem clear. To make one, hold a quick chat choice (Z or L2) and choose Put on Spell Bar, then click a spell bar slot, press its key, or select it and press Circle or E (Escape or Triangle lets it go). Hold a gem two seconds to move it; right-click away from the bars to drop it.";

pub fn command(arg: &str) -> Command {
    let mut words = arg.split_whitespace();
    match words.next().map(str::to_ascii_lowercase).as_deref() {
        None | Some("list") => Command::List,
        Some("clear" | "off" | "remove") => match words.next() {
            None if matches!(arg.split_whitespace().next().map(str::to_ascii_lowercase).as_deref(), Some("clear")) => Command::Clear,
            Some(n) => n.parse::<i64>().ok().filter(|n| (1..=256).contains(n)).map_or(Command::Help, |n| Command::Off(n - 1)),
            None => Command::Help,
        },
        _ => Command::Help,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn gem(name: &str, line: &str) -> Gem {
        Gem { name: w(name), line: w(line) }
    }

    /// A line runs as its choice does: `|n` the command, a text said, a `|`
    /// naming no command nothing.
    #[test]
    fn a_gem_runs_as_its_choice() {
        assert_eq!(gem("Follow", "|31").run(), Run::Command(0x0B0E_0007, 0));
        assert_eq!(gem("Wave", "|0").run(), Run::Command(0x0601_0000, 0));
        assert_eq!(gem("Hi", "Hello %1!").run(), Run::Say(w("Hello %1!")));
        assert_eq!(gem("Sit", "/sit").run(), Run::Say(w("/sit")));
        assert_eq!(gem("?", "|99").run(), Run::Nothing);
        assert_eq!(gem("?", "").run(), Run::Nothing);
    }

    /// The file keeps a character's gems (any character in them) beside
    /// another's and reads them back; an emptied character's lines go.
    #[test]
    fn the_file_keeps_each_characters_gems() {
        let mut on = BTreeMap::new();
        on.insert(3, gem("Fol\tlow", "|31"));
        on.insert(22, gem("Say", "a \\ b\nc"));
        let other = "9:Zed\t0\tWave\t|0\n";
        let text = with_kept(other, 7, "Ann", &on);
        assert!(text.starts_with(other), "{text}");
        assert_eq!(kept_of(&text, 7, "Ann"), on);
        assert_eq!(kept_of(&text, 9, "Zed").get(&0), Some(&gem("Wave", "|0")));
        assert!(kept_of(&text, 7, "Bob").is_empty());
        assert_eq!(with_kept(&text, 7, "Ann", &BTreeMap::new()), other);
    }

    /// Put: an empty slot takes it; the same line from the quick chat takes
    /// it off; another replaces; a gem picked up changes places with one
    /// there; let go, a picked up gem goes back (or off).
    #[test]
    fn putting_and_letting_go() {
        let mut m = MacroGems::default();
        m.held = Some(Held { gem: gem("Follow", "|31"), from: None });
        assert_eq!(m.put(2), Some(Put::On));
        m.held = Some(Held { gem: gem("Follow", "|31"), from: None });
        assert_eq!(m.put(2), Some(Put::Off));
        assert!(m.on.is_empty());
        m.on.insert(2, gem("Wave", "|0"));
        m.held = Some(Held { gem: gem("Follow", "|31"), from: None });
        assert_eq!(m.put(2), Some(Put::Replaced(gem("Wave", "|0"))));
        assert_eq!(m.get(2), Some(&gem("Follow", "|31")));
        m.on.insert(5, gem("Bow", "|1"));
        assert!(m.pick_up(5));
        assert_eq!(m.get(5), None);
        assert_eq!(m.put(2), Some(Put::On));
        assert_eq!((m.get(2), m.get(5)), (Some(&gem("Bow", "|1")), Some(&gem("Follow", "|31"))), "changed places");
        assert!(m.pick_up(2));
        assert_eq!(m.let_go(true).map(|h| h.from), Some(Some(2)));
        assert_eq!(m.get(2), Some(&gem("Bow", "|1")), "back where it was");
        assert!(m.pick_up(2));
        m.let_go(false);
        assert_eq!(m.get(2), None, "dropped");
        assert_eq!(m.put(2), None, "nothing held");
    }

    #[test]
    fn commands() {
        assert_eq!(command(""), Command::List);
        assert_eq!(command("clear"), Command::Clear);
        assert_eq!(command("clear 3"), Command::Off(2));
        assert_eq!(command("OFF 12"), Command::Off(11));
        assert_eq!(command("clear x"), Command::Help);
        assert_eq!(command("off"), Command::Help);
        assert_eq!(command("help"), Command::Help);
    }
}
