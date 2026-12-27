//! A language's entries, and how they are looked up. A player's come out of a
//! file (`file`); the text it is made of (`<code>/interface.txt`
//! and `game.txt` in https://github.com/jibritolol/jibrish-language-packs),
//! which a test may name in its place, is a line an entry, its fields parted by tabs, `\\`, `\n` and `\t`
//! escaped, a line starting `#` a comment.
//!
//!   w  row  FNV-1a-64 of the English, 16 hex  text    a WORDS.TXT row
//!   u  English  text                                  the client's own string
//!   g  FNV-1a-64 of the English, 16 hex       text    a line of the server's (a quest's, a spell's)
//!
//! A `u` entry whose English has `{}` in it is a pattern: each `{}` takes the
//! text there, and the translation's take them in the same order. A `g` entry's
//! `{}` is the player's own name, which the server writes in (`Pack::game`).

use std::collections::{HashMap, HashSet};

/// The letters a pattern must have besides its holes to be matched at all:
/// "{}: {}" would take any line with a colon in it.
pub const LEAST_LETTERS: usize = 3;

/// The longest name, in bytes, a line of the server's is said by (`Pack::game`).
const LONGEST_SPEAKER: usize = 40;

/// FNV-1a's 64 bits of nothing.
pub(crate) const HASH: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a carried on from `h` over `b`.
pub(crate) fn hash_on(h: u64, b: &[u8]) -> u64 {
    b.iter().fold(h, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// FNV-1a, 64 bits, of a string's UTF-8.
pub fn hash(s: &str) -> u64 {
    hash_on(HASH, s.as_bytes())
}

/// What an English line is known by in a pack: 48 bits of its hash, its top
/// 16 folded in. The tool that makes a file refuses two of its lines with
/// one key; a line in no pack is taken for one of 90,000 that are once in
/// 3,000,000,000.
pub fn key(s: &str) -> u64 {
    fold(hash(s))
}

fn fold(h: u64) -> u64 {
    (h >> 48) ^ (h & 0xffff_ffff_ffff)
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(c) => out.push(c),
                None => out.push('\\'),
            },
            c => out.push(c),
        }
    }
    out
}

/// `s` with `{}` for each `name` standing as a word of its own (An is not in
/// "And"); None where it is nowhere.
fn holed(s: &str, name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let (mut out, mut at, mut any) = (String::with_capacity(s.len()), 0, false);
    for (i, _) in s.match_indices(name) {
        let end = i + name.len();
        if s[..i].ends_with(char::is_alphanumeric) || s[end..].starts_with(char::is_alphanumeric) {
            continue;
        }
        out.push_str(&s[at..i]);
        out.push_str("{}");
        (at, any) = (end, true);
    }
    out.push_str(&s[at..]);
    any.then_some(out)
}

/// A `{}` entry: the text round its holes, one more than there are holes, in
/// English and in the language.
struct Pattern {
    from: Vec<String>,
    to: Vec<String>,
    /// how much of it is text, in bytes: of several that match, the most wins
    literal: usize,
}

impl Pattern {
    fn new(en: &str, to: &str) -> Option<Pattern> {
        let cut = |s: &str| s.split("{}").map(str::to_string).collect::<Vec<_>>();
        let p = Pattern { from: cut(en), to: cut(to), literal: en.len() };
        let letters = p.from.iter().flat_map(|s| s.chars()).filter(|c| c.is_alphabetic()).count();
        // a translation that lost a hole would lose what was in it
        (p.from.len() == p.to.len() && letters >= LEAST_LETTERS).then(|| Pattern { literal: p.from.iter().map(String::len).sum(), ..p })
    }

    /// What `s` has in the holes, each as short as it can be (the last text
    /// is `s`'s end). None holds a new line: a pattern is of one line.
    fn holes<'a>(&self, s: &'a str) -> Option<Vec<&'a str>> {
        let (first, last) = (self.from.first()?, self.from.last()?);
        let mut rest = s.strip_prefix(first.as_str())?.strip_suffix(last.as_str())?;
        let mut out = Vec::with_capacity(self.from.len() - 1);
        for text in &self.from[1..self.from.len() - 1] {
            // two holes side by side: the first takes nothing
            let at = rest.find(text.as_str())?;
            out.push(&rest[..at]);
            rest = &rest[at + text.len()..];
        }
        out.push(rest);
        out.iter().all(|h| !h.contains('\n')).then_some(out)
    }
}

/// A line of a pack's text.
pub(crate) enum Entry {
    /// `w`: its row, its English's key, the translation
    Word(i32, u64, String),
    /// `u`: its English, the translation
    Own(String, String),
    /// `g`: its English's key, the translation
    Game(u64, String),
}

/// A pack's text read. A line that is not an entry is skipped.
pub(crate) fn entries(text: &str) -> impl Iterator<Item = Entry> {
    text.lines().filter(|l| !l.starts_with('#')).filter_map(|line| {
        let f: Vec<&str> = line.split('\t').collect();
        let key = |h: &str| u64::from_str_radix(h, 16).ok().map(fold);
        match f[..] {
            ["w", row, h, to] => Some(Entry::Word(row.parse().ok()?, key(h)?, unescape(to))),
            ["u", en, to] => Some(Entry::Own(unescape(en), unescape(to))),
            ["g", h, to] => Some(Entry::Game(key(h)?, unescape(to))),
            _ => None,
        }
    })
}

/// The server's text by its English's key. There are many (90,000 in
/// Spanish), so they stay one text, each ended by a NUL, and where each
/// starts goes by its key: twelve bytes a line besides.
#[derive(Default)]
pub(crate) struct Game {
    text: String,
    keys: Vec<u64>,
    at: Vec<u32>,
}

impl Game {
    /// `text`'s lines by `keys`, in its order; None when they are not as many.
    pub fn new(keys: impl Iterator<Item = u64>, text: String) -> Option<Game> {
        let mut starts = Vec::with_capacity(keys.size_hint().0);
        let mut at = 0;
        for k in keys {
            starts.push((k, at as u32));
            at += text[at..].find('\0')? + 1;
        }
        if at != text.len() {
            return None;
        }
        starts.sort_unstable();
        Some(Game { text, keys: starts.iter().map(|s| s.0).collect(), at: starts.iter().map(|s| s.1).collect() })
    }

    pub fn get(&self, key: u64) -> Option<&str> {
        let t = &self.text[self.at[self.keys.binary_search(&key).ok()?] as usize..];
        t.split_once('\0').map(|t| t.0)
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }
}

/// A language's entries.
#[derive(Default)]
pub struct Pack {
    pub(crate) words: HashMap<i32, (u64, String)>,
    exact: HashMap<String, String>,
    pub(crate) game: Game,
    patterns: Vec<Pattern>,
    /// Every `{}` entry by its English, those with too few letters to be
    /// matched among them (`fill`).
    forms: HashMap<String, String>,
    /// The patterns by the first character of their text, for those that
    /// start with text; else by the last of it; else (a hole at both ends)
    /// in the third.
    starts: HashMap<char, Vec<usize>>,
    ends: HashMap<char, Vec<usize>>,
    middles: Vec<usize>,
}

/// The client's strings whose English was changed while the packs' words for them
/// stay right: the new, the old.
const RENAMED: &[(&str, &str)] = &[("Find a Guild", "Guild List")];

impl Pack {
    /// A pack's text read (`entries`). Of two of a kind the last counts.
    pub fn parse(text: &str) -> Pack {
        let (mut words, mut own, mut game) = (Vec::new(), Vec::new(), HashMap::new());
        for e in entries(text) {
            match e {
                Entry::Word(row, key, to) => words.push((row, key, to)),
                Entry::Own(en, to) => own.push((en, to)),
                Entry::Game(key, to) => {
                    game.insert(key, to.replace('\0', ""));
                }
            }
        }
        let said = game.values().flat_map(|t| [t.as_str(), "\0"]).collect();
        Pack::of(words, own, Game::new(game.keys().copied(), said).unwrap_or_default())
    }

    /// The entries made ready to be looked up.
    pub(crate) fn of(words: Vec<(i32, u64, String)>, own: Vec<(String, String)>, game: Game) -> Pack {
        let mut p = Pack { words: words.into_iter().map(|(row, key, to)| (row, (key, to))).collect(), game, ..Pack::default() };
        for (en, to) in own {
            if !en.contains("{}") {
                p.exact.insert(en, to);
            } else {
                if let Some(t) = Pattern::new(&en, &to) {
                    p.patterns.push(t);
                }
                if en.matches("{}").count() == to.matches("{}").count() {
                    p.forms.insert(en, to);
                }
            }
        }
        // A word already translated is drawn through the same look-up. Where
        // it reads as the English of another string (a language's "Or", its
        // gold, and the client's own "Or"), which one is drawn cannot be told:
        // it is left as it is.
        let shown: HashMap<&str, u64> = p.words.values().map(|(h, to)| (to.as_str(), *h)).collect();
        let unsure: HashSet<String> = p.exact.keys().filter(|en| shown.get(en.as_str()).is_some_and(|&k| k != key(en))).cloned().collect();
        p.exact.retain(|en, _| !unsure.contains(en));
        // the most text first, so the first that matches is the one
        p.patterns.sort_by(|a, b| b.literal.cmp(&a.literal).then_with(|| a.from.cmp(&b.from)));
        for (i, t) in p.patterns.iter().enumerate() {
            match (t.from[0].chars().next(), t.from.last().and_then(|s| s.chars().next_back())) {
                (Some(c), _) => p.starts.entry(c).or_default().push(i),
                (None, Some(c)) => p.ends.entry(c).or_default().push(i),
                (None, None) => p.middles.push(i),
            }
        }
        p
    }

    /// Row `row` of WORDS.TXT, which reads `english` here: its translation
    /// when the pack's is of that same English.
    pub fn word(&self, row: i32, english: &str) -> Option<&str> {
        self.words.get(&row).filter(|(k, _)| *k == key(english)).map(|(_, to)| to.as_str())
    }

    /// The server's line `s`: its entry, or the one it is with `player`, the
    /// player's own name, a hole; or what is said after its speaker, whose
    /// name goes by its own entry, but where `name` says it is a player's
    /// ("Tavin: Rest now.").
    pub fn game(&self, s: &str, player: &str, name: &dyn Fn(&str) -> bool) -> Option<String> {
        if self.game.len() == 0 {
            return None;
        }
        self.said(s, player).or_else(|| {
            let (speaker, line) = s.split_once(": ").filter(|p| p.0.len() <= LONGEST_SPEAKER)?;
            let by = self.named(speaker).filter(|_| speaker != player && !name(speaker)).unwrap_or(speaker);
            Some(format!("{by}: {}", self.said(line, player)?))
        })
    }

    /// What the server calls something, `s` whole: its entry.
    pub fn named(&self, s: &str) -> Option<&str> {
        self.game.get(key(s)).filter(|t| !t.contains("{}"))
    }

    fn said(&self, s: &str, player: &str) -> Option<String> {
        if let Some(t) = self.named(s) {
            return Some(t.to_string());
        }
        self.game.get(key(&holed(s, player)?)).map(|t| t.replace("{}", player))
    }

    /// The entry whose English is `s`, whole; for a string that was renamed
    /// (`RENAMED`), that of its old English until the packs have the new one.
    pub fn exact(&self, s: &str) -> Option<&str> {
        let old = |s| RENAMED.iter().find(|r| r.0 == s).and_then(|r| self.exact.get(r.1));
        self.exact.get(s).or_else(|| old(s)).map(String::as_str)
    }

    /// The `{}` entry whose English is `en`, its holes yet to fill.
    pub fn form(&self, en: &str) -> Option<&str> {
        self.forms.get(en).map(String::as_str)
    }

    /// `s` in the language: the entry it is, else the pattern it fits with the
    /// most text, else each of its lines the same way; None when none is. A
    /// hole that is itself an entry (the client's, a creature's) is translated, unless `name` says it is
    /// somebody's name; one straight after a letter that holds only "s" or
    /// "es" is left empty.
    pub fn text(&self, s: &str, player: &str, name: &dyn Fn(&str) -> bool) -> Option<String> {
        if let Some(t) = self.exact(s) {
            return Some(t.to_string());
        }
        if s.contains('\n') {
            let mut any = false;
            let lines: Vec<String> = s
                .split('\n')
                .map(|l| {
                    let t = if name(l) { None } else { self.line(l, player, name) };
                    any |= t.is_some();
                    t.unwrap_or_else(|| l.to_string())
                })
                .collect();
            return any.then(|| lines.join("\n"));
        }
        self.line(s, player, name)
    }

    fn line(&self, s: &str, player: &str, name: &dyn Fn(&str) -> bool) -> Option<String> {
        if let Some(t) = self.exact(s) {
            return Some(t.to_string());
        }
        // a chosen row, lit between its glyphs: the row itself
        if let Some(row) = s.strip_prefix("|q").and_then(|s| s.strip_suffix("|w")) {
            return if name(row) { None } else { self.line(row, player, name).map(|t| format!("|q{t}|w")) };
        }
        self.game(s, player, name).or_else(|| self.pattern(s, name)).or_else(|| self.glyphs(s, name))
    }

    /// A legend, words between glyphs ("|xDelete   |sTrack"), each looked up
    /// alone: with the glyph it stands against (an entry "|sTrack"), else
    /// without. None when none of them is there.
    fn glyphs(&self, s: &str, name: &dyn Fn(&str) -> bool) -> Option<String> {
        if !s.contains('|') {
            return None;
        }
        let (mut out, mut any, mut rest) = (String::new(), false, s);
        while !rest.is_empty() {
            // the glyph here: the bar and what follows it
            let glyph = match rest.strip_prefix('|') {
                Some(r) => 1 + r.chars().next().map_or(0, char::len_utf8),
                None => 0,
            };
            let end = rest[glyph..].find('|').map_or(rest.len(), |i| glyph + i);
            let words = &rest[glyph..end];
            let core = words.trim_matches(' ');
            let glued = (glyph > 0 && !words.starts_with(' ')).then(|| self.exact(rest[..end].trim_end_matches(' '))).flatten();
            let lead = &words[..words.len() - words.trim_start_matches(' ').len()];
            let trail = &words[lead.len() + core.len()..];
            if let Some(t) = glued {
                out.push_str(t);
                out.push_str(trail);
                any = true;
            } else {
                let t = if core.is_empty() || name(core) { None } else { self.exact(core).map(str::to_string).or_else(|| self.pattern(core, name)) };
                any |= t.is_some();
                out.push_str(&rest[..glyph]);
                out.push_str(lead);
                out.push_str(t.as_deref().unwrap_or(core));
                out.push_str(trail);
            }
            rest = &rest[end..];
        }
        any.then_some(out)
    }

    fn pattern(&self, s: &str, name: &dyn Fn(&str) -> bool) -> Option<String> {
        let (first, last) = (s.chars().next()?, s.chars().next_back()?);
        let of = |m: &HashMap<char, Vec<usize>>, c: char| -> Vec<usize> { m.get(&c).cloned().unwrap_or_default() };
        let mut tried = of(&self.starts, first);
        tried.extend(of(&self.ends, last));
        tried.extend(&self.middles);
        tried.sort_unstable();
        let (p, holes) = tried.into_iter().find_map(|i| self.patterns[i].holes(s).map(|h| (&self.patterns[i], h)))?;
        let mut out = p.to[0].clone();
        for ((h, before), text) in holes.iter().zip(&p.from).zip(&p.to[1..]) {
            // an English plural's ending ("gem{}" with "s" in it) is no part
            // of the translation; any other text there is
            let ending = before.ends_with(char::is_alphabetic) && matches!(*h, "s" | "es");
            if !ending {
                out.push_str(self.exact(h).or_else(|| self.named(h).filter(|_| !h.is_empty())).filter(|_| !name(h)).unwrap_or(h));
            }
            out.push_str(text);
        }
        Some(out)
    }

    /// Every character of the translations but the server's.
    pub fn characters(&self) -> std::collections::BTreeSet<char> {
        let words = self.words.values().map(|(_, to)| to);
        let own = words.chain(self.exact.values()).chain(self.forms.values()).flat_map(|s| s.chars());
        own.filter(|c| !c.is_control()).collect()
    }
}
