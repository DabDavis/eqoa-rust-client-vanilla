//! A language's entries, and how they are looked up. A player's come out of a
//! file (`file`); the text it is made of (`<code>/interface.txt`
//! and `game.txt` in https://github.com/jibritolol/jibrish-language-packs),
//! which a test may name in its place, is a line an entry, its fields parted by tabs, `\\`, `\n` and `\t`
//! escaped, a line starting `#` a comment.
//!
//!   w  row  FNV-1a-64 of the English, 16 hex  text    a WORDS.TXT row
//!   u  English  text                                  the client's own string
//!   g  FNV-1a-64 of the English, 16 hex       text    a line of the server's (a quest's, a spell's)
//!   s  English  text                                  a line of the server's with `{}`s in it
//!
//! An `s` entry is held to nothing but what the server sent
//! (`Pack::server_line`): thousands of short ones ("Show {}") would fit the
//! client's own strings and what players type. In a file they are all in one
//! `g` entry, `SERVER_PATTERNS`' (each its English, U+0001, its translation,
//! U+0002), which a client from before them never asks for.
//!
//! A `u` entry whose English has `{}` in it is a pattern: each `{}` takes the
//! text there, and the translation's take them in the same order. A `g` entry's
//! `{}` is the player's own name, which the server writes in (`Pack::game`).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// The letters a pattern must have besides its holes to be matched at all:
/// "{}: {}" would take any line with a colon in it.
pub const LEAST_LETTERS: usize = 3;

/// The English of the `g` entry that holds the `s` entries: no line is this.
pub const SERVER_PATTERNS: &str = "\u{1}server";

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

/// Words a line may be made of that say nothing of which line it is: a pattern
/// of these alone and few letters ("You {}", "{} is {}") is never matched.
const COMMON: [&str; 58] = [
    "a", "an", "the", "you", "your", "i", "it", "its", "is", "are", "was", "were", "be", "been", "to", "of", "in", "on", "at", "by", "for", "from", "with", "and", "or", "not", "no", "has",
    "have", "had", "do", "does", "did", "this", "that", "these", "those", "he", "she", "they", "his", "her", "their", "them", "me", "my", "we", "our", "us", "as", "if", "so", "can", "will", "s",
    "t", "ll", "re",
];

/// The letters a pattern of `COMMON` words alone must have to be matched.
const COMMON_LETTERS: usize = 8;

/// A pattern of fewer letters than this says little of which line it is: what
/// is in its holes must look like a value (`Pattern::plausible`).
const SHORT_LETTERS: usize = 12;

/// The most words a value has, for a pattern so short.
const VALUE_WORDS: usize = 8;

/// The most ways a line is parted among one pattern's holes that are weighed.
const MOST_WAYS: usize = 16;

/// How much less text, in bytes, a pattern may have and be weighed beside
/// another by what is in their holes.
const ALIKE: usize = 2;

/// The words after which somebody is named ("from {}").
const BEFORE_SOMEBODY: [&str; 15] = ["by", "from", "to", "with", "for", "and", "of", "than", "against", "player", "invite", "tell", "told", "on", "behind"];

/// A creature's name as the server cuts it, in bytes (its 24-byte field).
const CUT_NAME: usize = 24;

/// What is known of a word or a name in a hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// a player's, a pet's or a guild's name: it stays as it is
    Player,
    /// certainly something of the game's: a creature in view, a linked item
    Thing,
    Unknown,
}

/// A line put in the language: the text, and where the parts of the English
/// that were asked after are in it (bytes, in the order they were given).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Filled {
    pub text: String,
    pub spans: Vec<(usize, usize)>,
}

/// A part of a line asked after: from, to (bytes), and whether it is an item
/// linked there, which goes by its own entry (a speaker's name stays).
pub(crate) type Span = (usize, usize, bool);

/// A `{}` entry: the text round its holes, one more than there are holes, in
/// English and in the language.
struct Pattern {
    from: Vec<String>,
    to: Vec<String>,
    /// how much of it is text, in bytes: of several that match, the most wins
    literal: usize,
    /// of fewer letters than `SHORT_LETTERS`
    short: bool,
    /// what somebody typed or said, handed on ("{} shouts: {}"): its holes stay
    /// as they are
    relay: bool,
    /// for each hole of a server's, whether somebody typed or named what is in
    /// it (`typed_hole`)
    typed: Vec<bool>,
    /// some of the three-byte pieces of its longest text (`Pieces`)
    marks: Vec<u16>,
}

/// Which three-byte pieces a line has, by a hash of ten bits: what tells most
/// patterns with a hole at both ends from it without looking for their text.
struct Pieces([u64; 16]);

impl Pieces {
    fn of(s: &str) -> Pieces {
        let mut p = Pieces([0; 16]);
        for m in Pieces::marks(s) {
            p.0[m as usize / 64] |= 1 << (m % 64);
        }
        p
    }

    fn marks(s: &str) -> impl Iterator<Item = u16> {
        s.as_bytes().windows(3).map(|w| (w[0] as u32 | (w[1] as u32) << 8 | (w[2] as u32) << 16).wrapping_mul(0x9e37_79b1) >> 22).map(|h| h as u16)
    }

    /// Whether the line may have all of `marks`.
    fn may(&self, marks: &[u16]) -> bool {
        marks.iter().all(|&m| self.0[m as usize / 64] >> (m % 64) & 1 == 1)
    }
}

/// Whether `s` has a sentence's end inside it: what a hole takes when a
/// pattern lies over a line that is not its own. (An initial and "St." end
/// none.)
fn sentences(s: &str) -> bool {
    s.match_indices(['.', '!', '?']).any(|(i, _)| s[i + 1..].starts_with(' ') && s[..i].chars().rev().take_while(|c| c.is_alphanumeric()).count() > 2)
}

/// Where what a person wrote starts in the server's line `s`, to its end: an
/// away message, a GM's words, what a guild says of itself. Whatever it reads
/// as, it stays as typed.
pub(crate) fn typed_at(s: &str) -> Option<usize> {
    if let Some(p) = ["Your away message: ", "A GM says: ", "Announcement: ", "Guild: "].iter().find(|p| s.starts_with(**p)) {
        return Some(p.len());
    }
    let after = |text: &str| s.find(text).filter(|&i| !s[..i].trim_start_matches("Snoop: ").contains(':')).map(|i| i + text.len());
    let told = [" is away: ", " (lfg): ", " is on the guild list: ", " on the guild list, taking applications: ", " on the guild list, not taking applications: "];
    told.iter().find_map(|t| after(t)).or_else(|| {
        // the guild list's own line: "  Wolves: 5 members, 2 on, led by Ann - hi"
        let led = s.find(" on, led by ").filter(|_| s.starts_with("  "))?;
        s[led..].find(" - ").map(|i| led + i + 3)
    })
}

/// Whether what is in hole `i` of the server's line `from` is what somebody
/// typed or named: a search, a command, a surname, a pet's or a team's name, a
/// spell set. ("still need the {} for \"{}\"" is a quest's name, and is not.)
fn typed_hole(from: &[String], i: usize) -> bool {
    const BEFORE: [&str; 19] = [
        "named ", "named \"", "surname ", "surname is ", "surname \"", "holds no \"", "have no \"", "cannot take \"", "guild is called ", "guild begins with ", "yours is called \"", "spell set \"", "is now \"",
        "Unrecognized command \"", "Commands that begin with ", "The name ", "and call ", "Hide ", "You show ",
    ];
    const QUOTED: [&str; 4] = ["\" begins ", "\" is not a", "\" is ", "\" has "];
    let (before, after) = (from[i].as_str(), from[i + 1].as_str());
    let about = |w: &str| from.iter().any(|s| s.contains(w));
    BEFORE.iter().any(|b| before.ends_with(b))
        || (before == "\"" && QUOTED.iter().any(|q| after.starts_with(q)))
        || (before.is_empty() && after.starts_with(" is your team now"))
        || (before == "): " && about(" spell sets ("))
        || (before.ends_with("Yours: ") && (about("spell set") || about("mercenary")))
        || from[0].starts_with("Unrecognized command")
}

/// Whether `h` is one name and no more: letters, another shard's mark before
/// it or not ("v.Bob"), and its tags ("[GM] Bob").
fn name_alone(h: &str) -> bool {
    untagged(h).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_alphabetic() || c == '.'))
}

/// `h` past the tags before a name; None where one has no end.
fn untagged(h: &str) -> Option<&str> {
    let mut rest = h.trim_start();
    while let Some(tag) = rest.strip_prefix('[') {
        rest = tag.split_once(']')?.1.trim_start();
    }
    Some(rest)
}

impl Pattern {
    fn new(en: &str, to: &str) -> Option<Pattern> {
        let cut = |s: &str| s.split("{}").map(str::to_string).collect::<Vec<_>>();
        let (from, to) = (cut(en), cut(to));
        // (no hole: nothing to match by, whatever the file says)
        if from.len() < 2 {
            return None;
        }
        let letters = from.iter().flat_map(|s| s.chars()).filter(|c| c.is_alphabetic()).count();
        let mut words = from.iter().flat_map(|s| s.split(|c: char| !c.is_alphabetic())).filter(|w| !w.is_empty());
        let telling = letters >= COMMON_LETTERS || words.any(|w| !COMMON.iter().any(|c| c.eq_ignore_ascii_case(w)));
        let tail = matches!(from[from.len() - 1].as_str(), "" | "'" | "\"") && from[from.len() - 2].ends_with([' ', '\'', '"']) && from[from.len() - 2].trim_end_matches([' ', '\'', '"']).ends_with([':', ',']);
        let relay = tail && from.iter().flat_map(|s| s.split(|c: char| !c.is_alphabetic())).any(|w| matches!(w, "says" | "shouts" | "tells" | "told" | "whisper" | "whispers"));
        // a translation that lost a hole would lose what was in it
        (from.len() == to.len() && letters >= LEAST_LETTERS && telling).then(|| Pattern { literal: from.iter().map(String::len).sum(), short: letters < SHORT_LETTERS, relay, typed: Vec::new(), marks: from.iter().max_by_key(|s| s.len()).map_or(Vec::new(), |s| Pieces::marks(s).step_by(3).take(8).collect()), from, to })
    }

    /// Whether a way of the parting `s` hands a player's words on as the server
    /// does: the first hole with who says it (`speaker`, bytes) in it and
    /// nothing else but the tags before it; where nobody does ("You told {},
    /// '{}'"), each hole before the words one name. ("Bob shouts: he tells the
    /// group: go" is no group's line.)
    fn hands_on(&self, s: &str, way: &[(usize, usize)], speaker: (usize, usize)) -> bool {
        let Some(((_, before), &(a, b))) = way.split_last().zip(way.first()) else { return false };
        if speaker.0 < speaker.1 {
            return !before.is_empty() && b == speaker.1 && s.get(a..speaker.0).and_then(untagged).is_some_and(str::is_empty);
        }
        self.from[0].contains(char::is_alphabetic) && !before.is_empty() && before.iter().all(|h| name_alone(&s[h.0..h.1]))
    }

    /// Whether `h` may be what hole `i` was filled with. `strict`: the line is
    /// one of the server's, any of its lines; the client's own fill their holes
    /// with whole sentences too ("No macro gems. {}"). What follows a colon or
    /// a quote may be anything.
    fn plausible(&self, i: usize, h: &str, strict: bool) -> bool {
        if h.contains('\n') {
            return false;
        }
        // (what somebody typed may be anything)
        if self.relay {
            return !h.is_empty();
        }
        if !strict || self.from[i].trim_end().ends_with([':', '"', '\'']) {
            return true;
        }
        // (a value ends no sentence: "Show {}" is not "Show me.")
        let ends = self.from[i + 1].is_empty() && i + 2 == self.from.len() && h.ends_with(['.', '!', '?']);
        !ends && !sentences(h) && !(self.short && h.split_whitespace().count() > VALUE_WORDS)
    }

    /// The ways `s` may be parted among the holes (bytes from, to), the first
    /// with each as short as it can be: that one alone unless `all`. No part
    /// of `spans` (an item linked in the line) is cut by the pattern's text,
    /// and each hole is `plausible`. None holds a new line: a pattern is of
    /// one line.
    fn holes(&self, s: &str, spans: &[Span], strict: bool, all: bool) -> Vec<Vec<(usize, usize)>> {
        let (mut ways, last) = (Vec::new(), self.from.len() - 1);
        let (a, b) = (self.from[0].len(), self.from[last].len());
        if s.len() < a + b || !s.starts_with(self.from[0].as_str()) || !s.ends_with(self.from[last].as_str()) {
            return ways;
        }
        let end = s.len() - b;
        // a span is in no hole but whole
        let whole = |x: usize, y: usize| spans.iter().all(|p| p.1 <= x || y <= p.0 || (x <= p.0 && p.1 <= y));
        let outside = |x: usize, y: usize| spans.iter().all(|p| p.1 <= x || y <= p.0);
        if !outside(0, a) || !outside(end, s.len()) {
            return ways;
        }
        // where each hole starts, and where the text after the one being tried
        // is looked for next
        let mut at: Vec<(usize, usize)> = vec![(a, a)];
        // (a line of one letter over and over is not looked at for ever)
        let mut tries = 0;
        while let Some(&(from, look)) = at.last() {
            let i = at.len() - 1;
            tries += 1;
            if tries > 64 * MOST_WAYS {
                break;
            }
            if i + 1 == last {
                if whole(from, end) && self.plausible(i, &s[from..end], strict) {
                    let mut way: Vec<(usize, usize)> = at.windows(2).enumerate().map(|(k, w)| (w[0].0, w[1].0 - self.from[k + 1].len())).collect();
                    way.push((from, end));
                    ways.push(way);
                    if !all || ways.len() == MOST_WAYS {
                        break;
                    }
                }
                at.pop();
                continue;
            }
            let text = self.from[i + 1].as_str();
            // two holes side by side: the first takes nothing
            let found = if text.is_empty() { (look == from).then_some(from) } else { s.get(look..end).and_then(|r| r.find(text)).map(|k| look + k) };
            let Some(k) = found else {
                at.pop();
                continue;
            };
            let next = k + s[k..].chars().next().map_or(1, char::len_utf8);
            at[i].1 = next;
            if whole(from, k) && outside(k, k + text.len()) && self.plausible(i, &s[from..k], strict) {
                at.push((k + text.len(), k + text.len()));
            }
        }
        ways
    }

    /// Whether hole `i` is where somebody is named: the line's first word, or
    /// after "from", or before "'s".
    fn somebody(&self, i: usize) -> bool {
        let before = self.from[i].trim_end();
        let word = before.rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        (i == 0 && !before.contains(char::is_alphanumeric)) || self.from[i + 1].starts_with("'s") || BEFORE_SOMEBODY.iter().any(|w| w.eq_ignore_ascii_case(word))
    }
}

/// Whether `h` could be what a player is called: one word of letters, with a
/// capital.
fn one_name(h: &str) -> bool {
    h.starts_with(char::is_uppercase) && h.chars().all(char::is_alphabetic)
}

/// A line of a pack's text.
pub(crate) enum Entry {
    /// `w`: its row, its English's key, the translation
    Word(i32, u64, String),
    /// `u`: its English, the translation
    Own(String, String),
    /// `g`: its English's key, the translation
    Game(u64, String),
    /// `s`: its English, the translation
    Server(String, String),
}

/// An `s` entry as the `g` entry that holds them all has it.
pub(crate) fn server_entry(en: &str, to: &str) -> String {
    format!("{en}\u{1}{to}\u{2}")
}

/// A pack's text read. A line that is not an entry is skipped.
pub(crate) fn entries(text: &str) -> impl Iterator<Item = Entry> {
    text.lines().filter(|l| !l.starts_with('#')).filter_map(|line| {
        let f: Vec<&str> = line.split('\t').collect();
        let key = |h: &str| u64::from_str_radix(h, 16).ok().map(fold);
        match f[..] {
            ["w", row, h, to] => Some(Entry::Word(row.parse().ok()?, key(h)?, unescape(to))),
            ["u", en, to] => Some(Entry::Own(unescape(en), unescape(to))),
            ["s", en, to] => Some(Entry::Server(unescape(en), unescape(to))),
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
    /// the client's own `{}` strings
    own: Patterns,
    /// the server's (`s`)
    server: Patterns,
    /// Every `{}` entry by its English, those with too few letters to be
    /// matched among them (`fill`).
    forms: HashMap<String, String>,
}

/// `{}` entries, and how the ones a line may fit are found.
#[derive(Default)]
struct Patterns {
    all: Vec<Pattern>,
    /// The patterns by the text they start with, for those that do; else by
    /// what they end with; else (a hole at both ends) in the third.
    starts: Edge,
    ends: Edge,
    middles: Vec<usize>,
}

/// The most of a pattern's first or last text it is found by, in bytes.
const EDGE: usize = 12;

impl Patterns {
    fn new(mut all: Vec<Pattern>) -> Patterns {
        // the most text first, so the first that matches is the one
        all.sort_by(|a, b| b.literal.cmp(&a.literal).then_with(|| a.from.cmp(&b.from)));
        let mut p = Patterns { all, ..Patterns::default() };
        for (i, t) in p.all.iter().enumerate() {
            match (t.from[0].as_str(), t.from.last().map_or("", String::as_str)) {
                ("", "") => p.middles.push(i),
                ("", last) => p.ends.put(last, |s, n| s.get(s.len() - n..), i),
                (first, _) => p.starts.put(first, |s, n| s.get(..n), i),
            }
        }
        p
    }

    /// Those `s` may fit by its edges, the most text first.
    fn near(&self, s: &str) -> Vec<usize> {
        let mut near = self.middles.clone();
        self.starts.find(s, |s, n| s.get(..n), &mut near);
        self.ends.find(s, |s, n| s.get(s.len() - n..), &mut near);
        near.sort_unstable();
        near
    }
}

/// Whose line it is that is looked up.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    /// the client's own string
    Own,
    /// the server's, no player's words
    Server,
    /// a player's words, as the server hands them on: a relay alone
    Relay,
    /// what is in a hole of the server's ("boon x2, insight +25%")
    Hole,
}

/// Patterns by the start of their first text, or by the end of their last
/// (`EDGE` bytes of it, or all), and how long those are: of thousands that
/// start with "You", a line is held to the few that start as it does.
#[derive(Default)]
struct Edge {
    of: HashMap<String, Vec<usize>>,
    /// in bytes, each once, the shortest first
    lengths: Vec<usize>,
}

impl Edge {
    /// Pattern `i`, with `text` at this edge, of which `part` gives so much.
    fn put(&mut self, text: &str, part: impl Fn(&str, usize) -> Option<&str>, i: usize) {
        let text = (1..=EDGE.min(text.len())).rev().find_map(|n| part(text, n)).unwrap_or(text);
        self.of.entry(text.to_string()).or_default().push(i);
        if let Err(at) = self.lengths.binary_search(&text.len()) {
            self.lengths.insert(at, text.len());
        }
    }

    /// Those whose text `part` of the line gives for its length.
    fn find<'a>(&self, s: &'a str, part: impl Fn(&'a str, usize) -> Option<&'a str>, out: &mut Vec<usize>) {
        for n in self.lengths.iter().take_while(|&&n| n <= s.len()) {
            if let Some(l) = part(s, *n).and_then(|t| self.of.get(t)) {
                out.extend(l);
            }
        }
    }
}

/// The client's strings whose English was changed while the packs' words for them
/// stay right: the new, the old.
const RENAMED: &[(&str, &str)] = &[("Find a Guild", "Guild List")];

impl Pack {
    /// A pack's text read (`entries`). Of two of a kind the last counts.
    pub fn parse(text: &str) -> Pack {
        let (mut words, mut own, mut game, mut server) = (Vec::new(), Vec::new(), HashMap::new(), String::new());
        for e in entries(text) {
            match e {
                Entry::Word(row, key, to) => words.push((row, key, to)),
                Entry::Own(en, to) => own.push((en, to)),
                Entry::Game(key, to) => {
                    game.insert(key, to.replace('\0', ""));
                }
                Entry::Server(en, to) => server += &server_entry(&en, &to),
            }
        }
        if !server.is_empty() {
            game.insert(key(SERVER_PATTERNS), server.replace('\0', ""));
        }
        let said = game.values().flat_map(|t| [t.as_str(), "\0"]).collect();
        Pack::of(words, own, Game::new(game.keys().copied(), said).unwrap_or_default())
    }

    /// The entries made ready to be looked up.
    pub(crate) fn of(words: Vec<(i32, u64, String)>, own: Vec<(String, String)>, game: Game) -> Pack {
        let mut p = Pack { words: words.into_iter().map(|(row, key, to)| (row, (key, to))).collect(), game, ..Pack::default() };
        let mut patterns = Vec::new();
        for (en, to) in own {
            if !en.contains("{}") {
                p.exact.insert(en, to);
            } else {
                if let Some(t) = Pattern::new(&en, &to) {
                    patterns.push(t);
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
        p.own = Patterns::new(patterns);
        let server = p.game.get(key(SERVER_PATTERNS)).unwrap_or("");
        p.server = Patterns::new(server.split('\u{2}').filter_map(|e| e.split_once('\u{1}')).filter_map(|(en, to)| Pattern::new(en, to)).map(|p| Pattern { typed: (0..p.from.len() - 1).map(|i| typed_hole(&p.from, i)).collect(), ..p }).collect());
        p
    }

    /// Row `row` of WORDS.TXT, which reads `english` here: its translation
    /// when the pack's is of that same English.
    pub fn word(&self, row: i32, english: &str) -> Option<&str> {
        self.words.get(&row).filter(|(k, _)| *k == key(english)).map(|(_, to)| to.as_str())
    }

    /// The translation of the first row of WORDS.TXT that reads `english`.
    pub fn wording(&self, english: &str) -> Option<&str> {
        let k = key(english);
        self.words.iter().filter(|(_, w)| w.0 == k).min_by_key(|(row, _)| **row).map(|(_, w)| w.1.as_str())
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
            // ("Your away message: Good" is said by nobody)
            let (speaker, line) = s.split_once(": ").filter(|p| p.0.len() <= LONGEST_SPEAKER && typed_at(s).is_none())?;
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
    /// `server`: the text is known to be the server's, so its `s` entries are
    /// looked at, before the client's own strings with holes.
    pub fn text(&self, s: &str, player: &str, name: &dyn Fn(&str) -> bool, server: bool) -> Option<String> {
        if let Some(t) = self.exact(s) {
            return Some(t.to_string());
        }
        if s.contains('\n') {
            let mut any = false;
            let lines: Vec<String> = s
                .split('\n')
                .map(|l| {
                    let t = if name(l) { None } else { self.line(l, player, name, server) };
                    any |= t.is_some();
                    t.unwrap_or_else(|| l.to_string())
                })
                .collect();
            return any.then(|| lines.join("\n"));
        }
        self.line(s, player, name, server)
    }

    fn line(&self, s: &str, player: &str, name: &dyn Fn(&str) -> bool, server: bool) -> Option<String> {
        if let Some(t) = self.exact(s) {
            return Some(t.to_string());
        }
        // a chosen row, lit between its glyphs: the row itself
        if let Some(row) = s.strip_prefix("|q").and_then(|s| s.strip_suffix("|w")) {
            return if name(row) { None } else { self.line(row, player, name, server).map(|t| format!("|q{t}|w")) };
        }
        let who = |h: &str| if h == player || name(h) { Who::Player } else { Who::Unknown };
        let sent = || if server { self.server_line(s, &[], &who, false).map(|f| f.text) } else { None };
        self.game(s, player, name).or_else(sent).or_else(|| self.pattern(s, name)).or_else(|| self.glyphs(s, name))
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
        let who = |h: &str| if name(h) { Who::Player } else { Who::Unknown };
        self.filled(&self.own, s, &[], &who, Line::Own).map(|f| f.text)
    }

    /// A line of the server's with values in it: the pattern it fits with the
    /// most text; or, said by somebody who is no player ("Tavin: Bring me 5
    /// fangs."), what is said, which starts with its capital, as what follows
    /// a spell's name does not ("Boil Blood: your resist spares you."). With
    /// `relay` a player's words are in it: only what hands those on, and they
    /// stay as typed; the first of `spans` is who says it then, empty where
    /// nobody is named. `spans` are the items linked in it, and other parts
    /// asked after; each is in a hole, whole.
    pub(crate) fn server_line(&self, s: &str, spans: &[Span], who: &dyn Fn(&str) -> Who, relay: bool) -> Option<Filled> {
        if relay {
            return self.filled(&self.server, s, spans, who, Line::Relay);
        }
        let fit = |s: &str, spans: &[Span]| self.filled(&self.server, s, spans, who, Line::Server);
        fit(s, spans).or_else(|| {
            let (speaker, line) = s.split_once(": ").filter(|p| p.0.len() <= LONGEST_SPEAKER && typed_at(s).is_none() && who(p.0) != Who::Player && !p.1.starts_with(char::is_lowercase))?;
            let from = s.len() - line.len();
            if spans.iter().any(|p| p.0 < from) {
                return None;
            }
            let inside: Vec<Span> = spans.iter().map(|p| (p.0 - from, p.1 - from, p.2)).collect();
            let f = fit(line, &inside)?;
            let by = if who(speaker) == Who::Thing || !one_name(speaker) { self.creature(speaker) } else { None }.unwrap_or(speaker);
            let on = by.len() + 2;
            Some(Filled { text: format!("{by}: {}", f.text), spans: f.spans.iter().map(|p| (p.0 + on, p.1 + on)).collect() })
        })
    }

    /// `s` by the one of `patterns` it fits with the most text, its holes in
    /// the language where they are entries themselves (`value`).
    fn filled(&self, patterns: &Patterns, s: &str, spans: &[Span], who: &dyn Fn(&str) -> Who, line: Line) -> Option<Filled> {
        let server = line != Line::Own;
        let tried = patterns.near(s);
        let pieces = Pieces::of(s);
        let typed = if line == Line::Server { typed_at(s) } else { None };
        // (pattern, its holes, how many hold nothing known): the most text, but
        // of a server's two that differ by no more than a space ("You receive
        // {}.", "You receive {} {}.") the one whose holes are known
        type Best<'a> = (&'a Pattern, Vec<(usize, usize)>, usize);
        let mut best: Option<Best> = None;
        for i in tried {
            let p = &patterns.all[i];
            if best.as_ref().is_some_and(|b| b.2 == 0 || p.literal + ALIKE < b.0.literal) {
                break;
            }
            let fits = match line {
                Line::Own | Line::Server => true,
                Line::Relay => p.relay,
                Line::Hole => !p.relay,
            };
            if !fits || !pieces.may(&p.marks) {
                continue;
            }
            let mut ways = p.holes(s, spans, server, server);
            if line == Line::Relay {
                ways.retain(|w| p.hands_on(s, w, spans.first().map_or((0, 0), |p| (p.0, p.1))));
            }
            // what somebody typed is one hole's, whole, or the entry's own text
            if let Some(t) = typed {
                ways.retain(|w| w.iter().all(|h| h.1 <= t || *h == (t, s.len())));
            }
            if ways.is_empty() {
                continue;
            }
            // more than one ("You give {} to {}", a Ticket to Ride): the one
            // whose holes are most of them something known
            let unknown = |w: &Vec<(usize, usize)>| {
                let known = |h: &str, linked: bool| linked || h.parse::<i64>().is_ok() || who(h) != Who::Unknown || self.value(h, false, false, who, line).is_some();
                w.iter().filter(|h| !known(&s[h.0..h.1], spans.iter().any(|p| (p.0, p.1) == **h))).count()
            };
            if !server {
                return Some(self.fill_in(p, s, &ways[0], spans, who, line));
            }
            for w in ways {
                let n = unknown(&w);
                if best.as_ref().is_none_or(|b| n < b.2) {
                    best = Some((p, w, n));
                }
            }
        }
        best.map(|(p, w, _)| self.fill_in(p, s, &w, spans, who, line))
    }

    fn fill_in(&self, p: &Pattern, s: &str, holes: &[(usize, usize)], spans: &[Span], who: &dyn Fn(&str) -> Who, line: Line) -> Filled {
        let server = line != Line::Own;
        let mut out = p.to[0].clone();
        let mut places = vec![(0, 0); spans.len()];
        for (i, &(a, b)) in holes.iter().enumerate() {
            let h = &s[a..b];
            // an English plural's ending ("gem{}" with "s" in it) is no part
            // of the translation; any other text there is
            let ending = p.from[i].ends_with(char::is_alphabetic) && matches!(h, "s" | "es");
            let mut linked: Vec<usize> = (0..spans.len()).filter(|&k| a <= spans[k].0 && spans[k].1 <= b).collect();
            if !linked.is_empty() {
                // what is linked is an item's, each by its own entry
                linked.sort_by_key(|&k| spans[k].0);
                let mut from = a;
                for k in linked {
                    let (x, y, item) = spans[k];
                    out.push_str(s.get(from..x).unwrap_or(""));
                    let start = out.len();
                    out.push_str(self.named(&s[x..y]).filter(|_| item).unwrap_or(&s[x..y]));
                    places[k] = (start, out.len());
                    from = y;
                }
                out.push_str(s.get(from..b).unwrap_or(""));
            } else if !ending {
                let as_typed = p.relay || p.typed.get(i) == Some(&true) || (line == Line::Server && typed_at(s) == Some(a) && b == s.len());
                let to = if as_typed { None } else { self.value(h, a == 0, p.somebody(i), who, line) };
                let start = out.is_empty() && h.starts_with(char::is_uppercase);
                match to {
                    // a line starts with its capital
                    Some(t) if server && start => {
                        let mut c = t.chars();
                        out.extend(c.next().into_iter().flat_map(char::to_uppercase));
                        out.push_str(c.as_str());
                    }
                    Some(t) => out.push_str(&t),
                    None => out.push_str(h),
                }
            }
            out.push_str(&p.to[i + 1]);
        }
        Filled { text: out, spans: places }
    }

    /// What a creature is called: its entry, by its name whole or as the
    /// server cuts it.
    fn creature(&self, h: &str) -> Option<&str> {
        self.named(h).or_else(|| if h.len() > CUT_NAME { h.get(..CUT_NAME).and_then(|c| self.named(c)) } else { None })
    }

    /// What is in a hole, in the language; None where it stays: no entry, or a
    /// player's name. One word with a capital, where somebody is named
    /// (`somebody`), may be a player nobody here knows ("Root invites you"),
    /// and stays but where `who` knows better. `start`: at the line's start,
    /// where a creature's "a" has its capital.
    fn value(&self, h: &str, start: bool, somebody: bool, who: &dyn Fn(&str) -> Who, line: Line) -> Option<Cow<'_, str>> {
        let known = if h.is_empty() { Who::Player } else { who(h) };
        if known == Who::Player {
            return None;
        }
        let unsure = somebody && known == Who::Unknown && one_name(h);
        if line == Line::Own {
            return self.exact(h).or_else(|| self.named(h).filter(|_| !unsure)).map(Cow::Borrowed);
        }
        if unsure {
            return None;
        }
        if let Some(t) = self.creature(h).or_else(|| self.exact(h)) {
            return Some(Cow::Borrowed(t));
        }
        if start && h.starts_with(char::is_uppercase) {
            let mut c = h.chars();
            let low: String = c.next().into_iter().flat_map(char::to_lowercase).chain(c.clone()).collect();
            if let Some(t) = self.creature(&low) {
                return Some(Cow::Borrowed(t));
            }
        }
        // "3 Rusty Swords" has no entry; "3 Rusty Sword" and "3 x Rusty Sword"
        let digits = h.len() - h.trim_start_matches(|c: char| c.is_ascii_digit() || c == ',').len();
        if let Some(rest) = h.get(digits..).filter(|_| digits > 0) {
            let of = [" x ", "x ", " "].into_iter().find(|l| rest.starts_with(l)).map(|l| (l, &rest[l.len()..]));
            if let Some((lead, t)) = of.and_then(|(l, of)| Some((l, self.named(of).filter(|_| who(of) != Who::Player)?))) {
                return Some(Cow::Owned(format!("{}{lead}{t}", &h[..digits])));
            }
        }
        // several things, each known; a piece the server built itself ("boon x2, insight +25%"), once: what
        // is in its own holes is a value
        let several = self.list(h, who, line);
        if let Some((t, true)) = several {
            return Some(Cow::Owned(t));
        }
        if line == Line::Server
            && let Some(f) = self.filled(&self.server, h, &[], who, Line::Hole)
        {
            return Some(Cow::Owned(f.text));
        }
        several.map(|(t, _)| Cow::Owned(t))
    }

    /// Several in a hole ("A, B and C"): each that is known in the language, the
    /// rest as they are, and whether all are; None when none is. A single word with a capital may be
    /// a player ("Summoned your group: Bob, Root."), and is taken for a thing
    /// only beside something longer that is known.
    fn list(&self, h: &str, who: &dyn Fn(&str) -> Who, line: Line) -> Option<(String, bool)> {
        let mut parts: Vec<(&str, &str)> = h.split(", ").map(|e| (e, ", ")).collect();
        let (last, _) = parts.pop()?;
        match last.rsplit_once(" and ") {
            Some((a, b)) => parts.extend([(a, " and "), (b, "")]),
            None => parts.push((last.strip_prefix("and ").filter(|_| !parts.is_empty()).unwrap_or(last), "")),
        }
        if parts.len() < 2 {
            return None;
        }
        // ("A, B, and C")
        if last.starts_with("and ") && let Some(p) = parts.iter_mut().rev().nth(1) {
            p.1 = ", and ";
        }
        let of = |e: &str, somebody: bool| self.value(e, false, somebody, who, if line == Line::Server { Line::Server } else { Line::Own });
        let things = parts.iter().any(|p| !one_name(p.0) && of(p.0, true).is_some());
        let (mut any, mut all) = (false, true);
        let mut out = String::new();
        for (e, after) in &parts {
            let t = of(e, !things);
            any |= t.is_some();
            all &= t.is_some();
            out.push_str(t.as_deref().unwrap_or(e));
            out.push_str(match *after {
                " and " | ", and " => self.exact(" and ").unwrap_or(after),
                _ => after,
            });
        }
        any.then_some((out, all))
    }

    /// Every character of the translations but the server's.
    pub fn characters(&self) -> std::collections::BTreeSet<char> {
        let words = self.words.values().map(|(_, to)| to);
        let own = words.chain(self.exact.values()).chain(self.forms.values()).flat_map(|s| s.chars());
        own.filter(|c| !c.is_control()).collect()
    }
}
