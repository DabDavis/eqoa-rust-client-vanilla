//! The game in other languages. The client keeps thinking in English: what it
//! compares, sends and saves is never touched, and only what is drawn is
//! looked up here, whole, by its English (`tr`), or put in the words' table by
//! row (`word`). With no language started every look-up answers None at once
//! and the picture is the game's.
//!
//! What a player typed or is called is never translated: whatever draws it
//! holds a `keep` while it does, and a name that reads as a string of the
//! client's (`names`: a player called "Bank") is left alone everywhere.

#[cfg(target_os = "android")]
#[macro_use]
extern crate locals;

pub mod file;
mod lzma;
mod pack;

pub use pack::{LEAST_LETTERS, Pack, SERVER_PATTERNS, Who, hash};

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

/// A language: its code (a pack's file name) and its own name for itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
}

/// The languages there may be a pack for, English, the game's own, first.
pub const LANGUAGES: [Language; 11] = [
    Language { code: "en", name: "English" },
    Language { code: "es", name: "Español" },
    Language { code: "pt-BR", name: "Português (Brasil)" },
    Language { code: "fr", name: "Français" },
    Language { code: "de", name: "Deutsch" },
    Language { code: "ru", name: "Русский" },
    Language { code: "ja", name: "日本語" },
    Language { code: "ko", name: "한국어" },
    Language { code: "zh-CN", name: "简体中文" },
    Language { code: "pl", name: "Polski" },
    Language { code: "tr", name: "Türkçe" },
];

/// The language called `code`, in any case.
pub fn language(code: &str) -> Option<Language> {
    LANGUAGES.into_iter().find(|l| l.code.eq_ignore_ascii_case(code))
}

/// The languages a player may choose: all of them, since a pack is a file
/// downloaded once its language is chosen (the client's `langpack`).
pub fn offered() -> Vec<Language> {
    LANGUAGES.to_vec()
}

/// A language as it plays: its code and its pack.
struct Active {
    code: String,
    pack: Pack,
}

/// Whether any language was ever started, here or on a test's thread: until
/// then a look-up is this one read.
static ANY: AtomicBool = AtomicBool::new(false);
static ACTIVE: RwLock<Option<Arc<Active>>> = RwLock::new(None);

/// Look-ups kept, this many in each half (`Cache`).
const KEPT: usize = 2048;
/// The longest text looked up, in UTF-16 units.
const LONGEST: usize = 8192;

/// The answers to the last look-ups: what is drawn is drawn again the next
/// frame. Two halves: a full new one becomes the old, whose answers move back
/// as they are asked for, so what is still drawn is never forgotten and what
/// changes every second does not pile up.
#[derive(Default)]
struct Cache {
    new: HashMap<Vec<u16>, Option<Rc<[u16]>>>,
    old: HashMap<Vec<u16>, Option<Rc<[u16]>>>,
}

impl Cache {
    fn get(&mut self, s: &[u16]) -> Option<Option<Rc<[u16]>>> {
        if let Some(t) = self.new.get(s) {
            return Some(t.clone());
        }
        let (k, t) = self.old.remove_entry(s)?;
        self.put(k, t.clone());
        Some(t)
    }

    fn put(&mut self, s: Vec<u16>, t: Option<Rc<[u16]>>) {
        if self.new.len() >= KEPT {
            self.old = std::mem::take(&mut self.new);
        }
        self.new.insert(s, t);
    }
}

thread_local! {
    /// A test's language, its thread's alone (`testing`).
    static OVER: RefCell<Option<Arc<Active>>> = const { RefCell::new(None) };
    static KEEPS: Cell<u32> = const { Cell::new(0) };
    static SENT: Cell<u32> = const { Cell::new(0) };
    /// The client's own text's, and the server's (`sent`), which has more
    /// entries.
    static CACHE: RefCell<[Cache; 2]> = RefCell::new(Default::default());
    /// The player's own name, which the server's lines hold (`player`).
    static PLAYER: RefCell<String> = const { RefCell::new(String::new()) };
    static NAMES: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

fn active() -> Option<Arc<Active>> {
    if !ANY.load(Ordering::Acquire) {
        return None;
    }
    OVER.with(|o| o.borrow().clone()).or_else(|| ACTIVE.read().ok()?.clone())
}

/// Starts the language called `code` for the whole program with its `pack`
/// (`file::read`), before anything is drawn (the words' table is made with
/// it). False, and English, for English and for a code that is no language.
pub fn start(code: &str, pack: Pack) -> bool {
    let Some(l) = language(code).filter(|l| l.code != "en") else { return false };
    if let Ok(mut a) = ACTIVE.write() {
        *a = Some(Arc::new(Active { code: l.code.to_string(), pack }));
    }
    ANY.store(true, Ordering::Release);
    true
}

/// Whether a language is on: not English.
pub fn on() -> bool {
    active().is_some()
}

/// The language's code now ("en" with none started).
pub fn code() -> String {
    active().map_or_else(|| "en".to_string(), |a| a.code.clone())
}

/// `s` (UTF-16) as it is to be drawn, looked up whole: None to draw it as it
/// is (no language, no entry, a `keep` held, a player's name).
pub fn tr(s: &[u16]) -> Option<Rc<[u16]>> {
    if !ANY.load(Ordering::Acquire) || s.is_empty() || s.len() > LONGEST || kept() {
        return None;
    }
    let a = active()?;
    CACHE.with(|c| {
        let server = SENT.with(|s| s.get() > 0);
        let c = &mut c.borrow_mut()[server as usize];
        if let Some(t) = c.get(s) {
            return t;
        }
        let t = String::from_utf16(s).ok().and_then(|text| {
            NAMES.with(|n| {
                let n = n.borrow();
                if n.contains(&text) { None } else { PLAYER.with(|p| a.pack.text(&text, &p.borrow(), &|h| n.contains(h), server)) }
            })
        });
        let t: Option<Rc<[u16]>> = t.map(|t| t.encode_utf16().collect());
        if t.is_none() && traced() {
            eprintln!("language: no entry: {:?}", String::from_utf16_lossy(s));
        }
        c.put(s.to_vec(), t.clone());
        t
    })
}

/// Whether what is drawn with no entry is said (`EQOA_LANG_TRACE`), to find
/// what a pack lacks.
fn traced() -> bool {
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACE.get_or_init(|| std::env::var_os("EQOA_LANG_TRACE").is_some())
}

/// `tr` for a string that is about to be wrapped or cut by its caller.
pub fn text(s: &str) -> Cow<'_, str> {
    if !ANY.load(Ordering::Acquire) {
        return Cow::Borrowed(s);
    }
    match tr(&s.encode_utf16().collect::<Vec<_>>()) {
        Some(t) => Cow::Owned(String::from_utf16_lossy(&t)),
        None => Cow::Borrowed(s),
    }
}

/// A line put together here: the string `english` with its `{}`s filled by
/// `parts` in order, in the language where the pack has it. For one with too
/// few letters of its own to be told by them ("{} of {}"), which `tr` never
/// matches. The parts are put in as they are.
pub fn fill(english: &str, parts: &[&str]) -> String {
    let a = if kept() { None } else { active() };
    let form = a.as_ref().and_then(|a| a.pack.form(english)).unwrap_or(english);
    let mut parts = parts.iter();
    let mut out = String::new();
    for (i, text) in form.split("{}").enumerate() {
        if i > 0 {
            out.push_str(parts.next().copied().unwrap_or(""));
        }
        out.push_str(text);
    }
    out
}

/// The client's string `english` where another of its strings reads the same
/// and means something else: its own entry is its English with `which` after
/// it ("Bow (weapon)", beside the emote's "Bow"); a pack without one has the
/// other's. English is `english`, as ever.
pub fn meaning<'a>(english: &'a str, which: &str) -> Cow<'a, str> {
    if !on() || kept() {
        return Cow::Borrowed(english);
    }
    exact(&format!("{english} ({which})")).map_or_else(|| text(english), Cow::Owned)
}

/// `text` for what the server names (a spell called "Kick"), whose own entry
/// goes before the client's string of the same English (a guild's "Kick").
pub fn server(s: &str) -> Cow<'_, str> {
    match said(s) {
        Some(t) => Cow::Owned(t),
        None => {
            let _sent = sent();
            text(s)
        }
    }
}

/// While it lives what is looked up on this thread is text the server sent (a
/// dialogue box, a quest's card): the server's entries with holes are for it
/// too, which nothing else is held to.
#[must_use]
pub struct Sent(std::marker::PhantomData<*const ()>);

pub fn sent() -> Sent {
    SENT.with(|k| k.set(k.get() + 1));
    Sent(std::marker::PhantomData)
}

impl Drop for Sent {
    fn drop(&mut self) {
        SENT.with(|k| k.set(k.get() - 1));
    }
}

/// What the server calls something that is no player's (a creature, an item),
/// by its own entry alone: no pattern, nothing of the client's. None where the
/// pack has none, and the name stays.
pub fn named(s: &str) -> Option<String> {
    if kept() {
        return None;
    }
    active()?.pack.named(s).map(str::to_string)
}

/// A line of the server's no player had a word in, by the server's entries
/// alone (`named`; with the player's name, or a speaker before it).
pub fn said(s: &str) -> Option<String> {
    if kept() {
        return None;
    }
    let a = active()?;
    NAMES.with(|n| PLAYER.with(|p| a.pack.game(s, &p.borrow(), &|h| n.borrow().contains(h))))
}

/// A line of the server's with values in it ("a gnoll hits you for 5"): the
/// `s` entry it fits with the most text, what is in its holes in the language
/// where that has an entry of its own. `links` are the items linked in it
/// (UTF-16 units, start and length), each kept whole; `who` says what is known
/// of a name. The line and where its links are now, in the same order; None
/// where no entry fits.
pub fn said_with(s: &str, links: &[(u16, u16)], who: &dyn Fn(&str) -> Who) -> Option<(String, Vec<(u16, u16)>)> {
    with(s, &links.iter().map(|l| (l.0, l.1, true)).collect::<Vec<_>>(), who, false)
}

/// Whether somebody wrote the end of the server's line `s` ("Your away message:
/// back soon"): nothing in it is put in the language but by its entry.
pub fn typed(s: &str) -> bool {
    pack::typed_at(s).is_some()
}

/// A player's words as the server hands them on ("Bob shouts: hi"): what it
/// puts round them in the language, the words and the names as they are but
/// for the items linked. `speaker` is where the name of who says it is; where
/// it is now comes first, then the links'.
pub fn relayed(s: &str, speaker: (u16, u16), links: &[(u16, u16)]) -> Option<(String, Vec<(u16, u16)>)> {
    let parts: Vec<_> = std::iter::once((speaker.0, speaker.1, false)).chain(links.iter().map(|l| (l.0, l.1, true))).collect();
    with(s, &parts, &|_| Who::Player, true)
}

fn with(s: &str, links: &[(u16, u16, bool)], who: &dyn Fn(&str) -> Who, relay: bool) -> Option<(String, Vec<(u16, u16)>)> {
    if kept() || s.len() > LONGEST {
        return None;
    }
    let a = active()?;
    // UTF-16 units to bytes and back; a link that is no part of the line fits nothing
    let mut byte = Vec::new();
    if !links.is_empty() {
        for (i, c) in s.char_indices() {
            byte.extend(std::iter::repeat_n(i, c.len_utf16()));
        }
        byte.push(s.len());
    }
    let spans: Vec<pack::Span> = links.iter().map(|l| Some((*byte.get(l.0 as usize)?, *byte.get(l.0 as usize + l.1 as usize)?, l.2))).collect::<Option<_>>()?;
    let f = NAMES.with(|n| {
        let n = n.borrow();
        a.pack.server_line(s, &spans, &|h| if n.contains(h) { Who::Player } else { who(h) }, relay)
    })?;
    let units = |b: usize| f.text[..b].encode_utf16().count() as u16;
    let links = f.spans.iter().map(|p| (units(p.0), units(p.1) - units(p.0))).collect();
    Some((f.text, links))
}

/// Row `row` of WORDS.TXT, `english` here, in the language: None where the
/// pack has it not, or has it of another English (another disc, a server's
/// own words).
pub fn word(row: i32, english: &str) -> Option<String> {
    active()?.pack.word(row, english).map(str::to_string)
}

/// `text` for a page of the disc's own (Station's), which writes out what
/// WORDS.TXT has too ("User Name"): what has no entry of the client's is the
/// row's of the same English.
pub fn worded(s: &str) -> Cow<'_, str> {
    match text(s) {
        t if t != s || kept() => t,
        t => active().and_then(|a| a.pack.wording(s).map(str::to_string)).map_or(t, Cow::Owned),
    }
}

/// The client's own string `english`, whole, in the language, for a table made
/// once: no pattern, and no `keep` asked.
pub fn exact(english: &str) -> Option<String> {
    active()?.pack.exact(english).map(str::to_string)
}

/// While it lives nothing on this thread is translated: held round what a
/// player typed or is called, and round text already translated that is drawn
/// in pieces.
#[must_use]
pub struct Keep(std::marker::PhantomData<*const ()>);

pub fn keep() -> Keep {
    KEEPS.with(|k| k.set(k.get() + 1));
    Keep(std::marker::PhantomData)
}

impl Drop for Keep {
    fn drop(&mut self) {
        KEEPS.with(|k| k.set(k.get() - 1));
    }
}

/// `f` under a `keep`: one thing drawn, or measured, as a player wrote it.
pub fn plain<T>(f: impl FnOnce() -> T) -> T {
    let _keep = keep();
    f()
}

/// Whether a `keep` is held.
pub fn kept() -> bool {
    KEEPS.with(|k| k.get() > 0)
}

/// The names of the players (and their pets and guilds) known now. One that is
/// also a string of the client's is not translated anywhere, alone or in a
/// line ("Bank joined the group."); the others need nothing.
pub fn names<'a>(names: impl Iterator<Item = &'a str>) {
    let Some(a) = active() else { return };
    let now: HashSet<String> = names.filter(|n| a.pack.exact(n).is_some() || a.pack.named(n).is_some()).map(str::to_string).collect();
    NAMES.with(|n| {
        if *n.borrow() != now {
            *n.borrow_mut() = now;
            CACHE.with(|c| *c.borrow_mut() = Default::default());
        }
    });
}

/// The player's own name: the server's lines have it where the pack has a
/// hole ("Yes, Ann?").
pub fn player(name: &str) {
    PLAYER.with(|p| {
        if *p.borrow() != name {
            *p.borrow_mut() = name.to_string();
            CACHE.with(|c| *c.borrow_mut() = Default::default());
        }
    });
}

/// Every character the client's own strings and the disc's words are drawn
/// with in the language, for a font that is to have them soon: none in
/// English. (The server's text has thousands more, in Chinese: those are drawn
/// as they are met.)
pub fn characters() -> BTreeSet<char> {
    active().map_or_else(BTreeSet::new, |a| a.pack.characters())
}

/// The characters of the offered languages' own names, which the Language row
/// shows in any language.
pub fn name_characters() -> BTreeSet<char> {
    offered().iter().flat_map(|l| l.name.chars()).collect()
}

/// Whether text whose words are not parted by spaces (Japanese's, Chinese's)
/// may be broken into rows between `a` and `b`: beside one of its characters,
/// but not before what closes or ends a phrase, nor after what opens one.
pub fn breaks(a: u16, b: u16) -> bool {
    let unspaced = |c: u16| matches!(c, 0x2E80..=0x303F | 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF01..=0xFF9F);
    let has = |s: &str, c: u16| char::from_u32(c as u32).is_some_and(|c| s.contains(c));
    (unspaced(a) || unspaced(b))
        && !has("、。，．・：；？！゛゜ヽヾゝゞ々ー～〜…‥）］｝」』】〕〉》”’ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ%％,.:;?!)]}", b)
        && !has("（［｛「『【〔〈《“‘([{|", a)
}

/// A language for a test, on its own thread, until what it gives is dropped.
#[doc(hidden)]
pub fn testing(code: &str, pack: &str) -> Testing {
    ANY.store(true, Ordering::Release);
    set_over(Some(Arc::new(Active { code: code.to_string(), pack: Pack::parse(pack) })));
    Testing(std::marker::PhantomData)
}

fn set_over(a: Option<Arc<Active>>) {
    OVER.with(|o| *o.borrow_mut() = a);
    CACHE.with(|c| *c.borrow_mut() = Default::default());
    NAMES.with(|n| n.borrow_mut().clear());
    PLAYER.with(|p| p.borrow_mut().clear());
}

#[doc(hidden)]
#[must_use]
pub struct Testing(std::marker::PhantomData<*const ()>);

impl Drop for Testing {
    fn drop(&mut self) {
        set_over(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn pack() -> String {
        [
            "# eqoa language pack 1 xx".to_string(),
            format!("w\t2\t{:016x}\tBanco", hash("Bank")),
            format!("w\t3\t{:016x}\tdos\\nl\u{ed}neas \\\\ y\\tm\u{e1}s", hash("two\nlines")),
            format!("w\t4\t{:016x}\tOr", hash("Gold")),
            "u\tBank\tBanco".into(),
            "u\tOr\tOu".into(),
            "u\tLoot\tBot\u{ed}n".into(),
            "u\t{}: {}\tXX{}XX{}".into(),
            "u\tLv {}\tXX{}".into(),
            "u\tTarget: {}\tObjetivo: {}".into(),
            "u\tTarget: {} (level {})\tObjetivo: {} (nivel {})".into(),
            "u\t{} joined the group.\t{} entr\u{f3} al grupo.".into(),
            "u\t{} Page {} of {}{}\t{} P\u{e1}gina {} de {}{}".into(),
            "u\tLost {} and {}\tsolo {}".into(),
            "u\t{} macro gem{} taken off.\t{} gema(s){} fuera.".into(),
            "u\tnothing on utility slot u{}\tnada en la ranura u{}".into(),
            "u\tFilter: {}\tFiltro: {}".into(),
            "not an entry".into(),
            "w\tx\ty\tz".into(),
        ]
        .join("\n")
    }

    fn t(s: &str) -> Option<String> {
        tr(&w(s)).map(|t| String::from_utf16_lossy(&t))
    }

    #[test]
    fn a_word_is_its_rows_only_while_its_english_is_the_packs() {
        assert_eq!(hash(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(hash("a"), 0xaf63_dc4c_8601_ec8c, "FNV-1a's own test vector");
        assert_eq!(word(2, "Bank"), None, "no language");
        let _l = testing("xx", &pack());
        assert_eq!(word(2, "Bank").as_deref(), Some("Banco"));
        assert_eq!(word(2, "Vault"), None, "a server's own word there stays");
        assert_eq!(word(5, "Bank"), None, "another row");
        assert_eq!(word(3, "two\nlines").as_deref(), Some("dos\nl\u{ed}neas \\ y\tm\u{e1}s"), "the escapes read back");
    }

    #[test]
    fn strings_and_patterns() {
        let _l = testing("xx", &pack());
        assert_eq!(t("Bank").as_deref(), Some("Banco"));
        assert_eq!(t("bank"), None);
        assert_eq!(t("Bank "), None);
        assert_eq!(t("Target: a gnoll").as_deref(), Some("Objetivo: a gnoll"));
        assert_eq!(t("Target: a gnoll (level 3)").as_deref(), Some("Objetivo: a gnoll (nivel 3)"), "the most text wins");
        assert_eq!(t("Target: Bank").as_deref(), Some("Objetivo: Banco"), "a hole that is an entry");
        assert_eq!(t("|s Page 2 of 9, all").as_deref(), Some("|s P\u{e1}gina 2 de 9, all"), "holes side by side: the first takes nothing");
        assert_eq!(t("Bob: hello"), None, "a pattern with no letters is never matched");
        assert_eq!(t("Lv 9"), None, "nor with two");
        assert_eq!(t("Lost a and b"), None, "nor one whose translation lost a hole");
        assert_eq!(t("a note\nBank\nTarget: x\n").as_deref(), Some("a note\nBanco\nObjetivo: x\n"), "by the line");
        assert_eq!(t("a note\nanother"), None);
        assert_eq!(t("Or"), None, "it may be the word for gold, drawn already");
        assert_eq!(text("Loot"), "Bot\u{ed}n");
        assert_eq!(text("loot"), "loot");
    }

    /// A string the client renamed goes by the pack's words for its old
    /// English, and by its own once the pack has them.
    #[test]
    fn a_renamed_string_keeps_its_words() {
        {
            let _l = testing("xx", &pack());
            assert_eq!(text("Find a Guild"), "Find a Guild", "the control: neither");
        }
        let old = pack() + "\nu\tGuild List\tLista de gremios";
        {
            let _l = testing("xx", &old);
            assert_eq!(text("Find a Guild"), "Lista de gremios");
            assert_eq!(exact("Find a Guild").as_deref(), Some("Lista de gremios"));
        }
        let _l = testing("xx", &(old + "\nu\tFind a Guild\tBuscar gremio"));
        assert_eq!(text("Find a Guild"), "Buscar gremio");
        assert_eq!(text("Guild List"), "Lista de gremios");
    }

    /// A legend's words are each looked up, with their glyph or without; a
    /// chosen row is the row. The controls: a glyph is no letter's, a name
    /// between glyphs stays, and nothing known is nothing.
    #[test]
    fn words_between_glyphs() {
        let _l = testing("xx", &(pack() + "\nu\tTrack\tPista\nu\t|sTrack\t|sSeguir"));
        assert_eq!(t("|qBank|w").as_deref(), Some("|qBanco|w"));
        assert_eq!(t("|qTarget: Bank|w").as_deref(), Some("|qObjetivo: Banco|w"));
        assert_eq!(t("|xBanco   |sTrack   |tLoot").as_deref(), Some("|xBanco   |sSeguir   |tBot\u{ed}n"));
        assert_eq!(t("|x Track |s|c Lootx").as_deref(), Some("|x Pista |s|c Lootx"));
        assert_eq!((t("|xBankx   |tLootx"), t("|"), t("|x")), (None, None, None));
        assert_eq!(t("|xank"), None, "the glyph's letter is no word's");
        names(["Bank"].into_iter());
        assert_eq!((t("|qBank|w"), t("|xBank |tLoot").as_deref()), (None, Some("|xBank |tBot\u{ed}n")));
    }

    #[test]
    fn a_line_filled_where_it_is_put_together() {
        assert_eq!(fill("{} of {}", &["2", "9"]), "2 of 9");
        let _l = testing("xx", &(pack() + "\nu\t{} of {}\t{} de {}\nu\tTo {}\tsin hueco"));
        assert_eq!(fill("{} of {}", &["2", "{}"]), "2 de {}", "a part is put in as it is");
        assert_eq!(t("2 of 9"), None, "the control: never matched, its letters too few");
        assert_eq!((fill("To {}", &["a"]).as_str(), fill("In {}", &["a"]).as_str()), ("To a", "In a"), "one that lost its hole, one not there");
        assert_eq!(plain(|| fill("{} of {}", &["2", "9"])), "2 of 9");
    }

    /// "gem{}" with a plural's "s" in it shows no "s"; the same hole with
    /// anything else in it, and an "s" after no letter, are kept.
    #[test]
    fn an_english_plurals_ending_is_left_out() {
        let _l = testing("xx", &pack());
        assert_eq!(t("3 macro gems taken off.").as_deref(), Some("3 gema(s) fuera."));
        assert_eq!(t("3 macro gemes taken off.").as_deref(), Some("3 gema(s) fuera."));
        assert_eq!(t("1 macro gem taken off.").as_deref(), Some("1 gema(s) fuera."));
        assert_eq!(t("nothing on utility slot u5").as_deref(), Some("nada en la ranura u5"), "the control: not an ending");
        assert_eq!(t("Filter: s").as_deref(), Some("Filtro: s"), "the control: after no letter");
    }

    #[test]
    fn what_a_player_is_called_stays() {
        let _l = testing("xx", &pack());
        {
            let _k = keep();
            let k = keep();
            assert_eq!(t("Bank"), None);
            drop(k);
            assert_eq!(t("Bank"), None, "the outer one holds yet");
            assert_eq!(text("Bank"), "Bank");
        }
        assert_eq!(t("Bank").as_deref(), Some("Banco"), "the control: none held");
        assert_eq!(t("Bank joined the group.").as_deref(), Some("Banco entr\u{f3} al grupo."), "the control: nobody called it");
        names(["Bob", "Bank"].into_iter());
        assert_eq!(t("Bank joined the group.").as_deref(), Some("Bank entr\u{f3} al grupo."));
        assert_eq!(t("Bank"), None);
        assert_eq!(t("Loot\nBank").as_deref(), Some("Bot\u{ed}n\nBank"));
        names(["Bob"].into_iter());
        assert_eq!(t("Bank").as_deref(), Some("Banco"), "they left");
    }

    #[test]
    fn no_language_answers_nothing() {
        // (another test's language is its own thread's)
        assert!(!on());
        assert_eq!((code().as_str(), t("Bank"), exact("Bank")), ("en", None, None));
        assert!(characters().is_empty());
        assert!(!start("en", Pack::parse(&pack())) && !start("xx", Pack::parse(&pack())) && !on());
        assert!(matches!(text("Bank"), Cow::Borrowed("Bank")));
        let _l = testing("xx", &pack());
        assert!(on() && code() == "xx" && exact("Bank").is_some(), "the control");
    }

    #[test]
    fn the_cache_is_bounded_and_keeps_what_is_drawn() {
        let _l = testing("xx", &pack());
        for i in 0..3 * KEPT {
            assert_eq!(t("Bank").as_deref(), Some("Banco"));
            assert_eq!(t(&format!("Target: {i}")), Some(format!("Objetivo: {i}")));
        }
        CACHE.with(|c| {
            let c = &c.borrow()[0];
            assert!(c.new.len() <= KEPT && c.old.len() <= KEPT, "{} {}", c.new.len(), c.old.len());
            assert!(c.new.contains_key(&w("Bank")) || c.old.contains_key(&w("Bank")));
            assert!(!c.new.contains_key(&w("Target: 1")) && !c.old.contains_key(&w("Target: 1")), "the control: an old one is gone");
        });
    }

    #[test]
    fn the_characters_are_the_translations() {
        let _l = testing("xx", &pack());
        let c = characters();
        for x in ['\u{ed}', '\u{f3}', '\u{e1}', 'B'] {
            assert!(c.contains(&x), "{x}");
        }
        assert!(!c.contains(&'\n') && !c.contains(&'k'), "not the English's");
    }

    #[test]
    fn unspaced_text_breaks_but_not_before_a_full_stop() {
        let b = |a: char, b: char| breaks(a as u16, b as u16);
        assert!(b('\u{3042}', '\u{3044}') && b('\u{6f22}', 'A') && b('A', '\u{6f22}') && b('\u{3002}', '\u{3042}'));
        assert!(!b('\u{3042}', '\u{3002}') && !b('\u{3042}', '\u{3001}') && !b('\u{3042}', '\u{300d}') && !b('\u{3042}', '\u{ff09}'));
        assert!(!b('\u{300c}', '\u{3042}'), "nor after an opening bracket");
        assert!(!b('a', 'b') && !b('\u{ac00}', '\u{ac01}'), "English and Korean break at spaces");
    }

    /// A line that is no entry is passed over, and one that is is not (the
    /// control); every language is offered with none of its files here.
    #[test]
    fn lines_that_are_no_entry() {
        assert_eq!(pack::entries("# a comment\nu\tBank\tBanco\n").count(), 1);
        assert_eq!(pack::entries("w\tx\ty\tz\nu\tone\nnot an entry").count(), 0);
        assert_eq!((offered()[0].code, offered().len()), ("en", LANGUAGES.len()));
    }

    /// The server's lines by their hash alone: whole, a line of several, with
    /// the player's name where the entry has a hole. The controls: another
    /// player's name there, the name inside a word, a name that is a spell's.
    #[test]
    fn the_servers_lines() {
        let g = |en: &str, to: &str| format!("g\t{:016x}\t{to}\n", hash(en));
        let pack = g("Yes, {}?", "¿Sí, {}?") + &g("Rest now.", "Descansa.") + &g("Root", "Raíz") + &g("And you, {}, go.", "Y tú, {}, ve.") + "u\tBank\tBanco\n";
        let _l = testing("xx", &pack);
        let t = |s: &str| text(s).into_owned();
        assert_eq!(t("Yes, An?"), "Yes, An?", "no player yet");
        player("An");
        assert_eq!(t("Yes, An?"), "¿Sí, An?");
        assert_eq!(t("Yes, Bob?"), "Yes, Bob?", "another's name");
        assert_eq!(t("And you, An, go."), "Y tú, An, ve.", "not the An of And");
        assert_eq!(t("Rest now.\nYes, An?\nOther."), "Descansa.\n¿Sí, An?\nOther.");
        assert_eq!((t("Root"), t("Yes, {}?")), ("Raíz".into(), "Yes, {}?".into()));
        assert_eq!(t("Tavin the Old: Rest now."), "Tavin the Old: Descansa.", "said by someone");
        assert_eq!(t("Tavin: Yes, An?"), "Tavin: ¿Sí, An?");
        assert_eq!((t("Tavin: Nothing."), t("Rest now.: Tavin")), ("Tavin: Nothing.".into(), "Rest now.: Tavin".into()));
        names(["Root"].into_iter());
        assert_eq!(t("Root"), "Root", "a player called that");
        assert!(!characters().contains(&'í') && characters().contains(&'B'), "the client's own strings' alone");
        // a spell called as one of the client's strings: which, by who asks
        drop(_l);
        let _l = testing("xx", &(g("Kick", "Patada") + "u\tKick\tExpulsar\nu\tBank\tBanco\n"));
        assert_eq!((text("Kick"), server("Kick"), server("Bank"), server("Other")), ("Expulsar".into(), "Patada".into(), "Banco".into(), "Other".into()));
        assert_eq!(plain(|| server("Kick").into_owned()), "Kick");
        // by the server's entries alone: the client's own string is not one
        assert_eq!((named("Kick").as_deref(), named("Bank"), plain(|| named("Kick"))), (Some("Patada"), None, None));
    }

    /// The server's lines with values in them: a creature, a spell and an item
    /// in the language, a number as it is. The controls: a player's name that
    /// is also an entry (one known; one nobody knows, where somebody is named),
    /// a line of no pattern, a pattern that says nothing, one lying over two
    /// sentences.
    #[test]
    fn the_servers_lines_with_values_in_them() {
        let g = |en: &str, to: &str| format!("g\t{:016x}\t{to}\n", hash(en));
        let pack = g("a gnoll", "un gnoll")
            + &g("Root", "Ra\u{ed}z")
            + &g("Rusty Sword", "Espada")
            + &g("Ticket to Ride", "Billete")
            + &g("Tavin", "Tavino")
            + &g("Bone Chips", "Huesos")
            + "s\t{} hits you for {} damage.\t{} te golpea: {} de da\u{f1}o.\ns\tYou hit {} for {}.\tGolpeas a {}: {}.\ns\t{} hits {}\t{} pega a {}\n\
               s\tYou begin casting {}.\tEmpiezas a lanzar {}.\ns\t{} has invited you to a group.\t{} te invita a un grupo.\ns\tYou give {} to {}.\tDas {} a {}.\n\
               s\tYou have looted {}.\tHas saqueado {}.\ns\tYou receive {} {}.\tRecibes {} de {}.\ns\tYou receive {}.\tRecibes {}.\ns\tYou {}\tNO {}\ns\t{} is {}\tNO {} {}\ns\tBring me {} {}.\tTr\u{e1}eme {} {}.\nu\tBank\tBanco\n";
        let _l = testing("xx", &pack);
        let thing = |h: &str| if h == "Tavin" { Who::Thing } else { Who::Unknown };
        let t = |s: &str| said_with(s, &[], &thing).map(|t| t.0);
        assert_eq!(t("A gnoll hits you for 5 damage.").as_deref(), Some("Un gnoll te golpea: 5 de da\u{f1}o."));
        assert_eq!(t("a gnoll hits you for 5 damage.").as_deref(), Some("un gnoll te golpea: 5 de da\u{f1}o."));
        assert_eq!(t("You hit a gnoll for 12.").as_deref(), Some("Golpeas a un gnoll: 12."));
        assert_eq!(t("You begin casting Root.").as_deref(), Some("Empiezas a lanzar Ra\u{ed}z."), "a spell");
        assert_eq!(t("Root has invited you to a group.").as_deref(), Some("Root te invita a un grupo."), "a player called as a spell is");
        assert_eq!(t("Bank has invited you to a group.").as_deref(), Some("Bank te invita a un grupo."));
        assert_eq!(t("Tavin has invited you to a group.").as_deref(), Some("Tavino te invita a un grupo."), "the control: a creature in view");
        assert_eq!(t("Bob hits you for 5 damage.").as_deref(), Some("Bob te golpea: 5 de da\u{f1}o."));
        assert_eq!(t("You give Ticket to Ride to Bob.").as_deref(), Some("Das Billete a Bob."), "parted where the names are");
        assert_eq!(t("You receive Rusty Sword.").as_deref(), Some("Recibes Espada."), "not \"Rusty\" of \"Sword\"");
        assert_eq!(t("You receive 3 Bone Chips.").as_deref(), Some("Recibes 3 de Huesos."));
        assert_eq!(t("You have looted 3 Bone Chips.").as_deref(), Some("Has saqueado 3 Huesos."));
        assert_eq!(t("You have looted Bone Chips, Rusty Sword.").as_deref(), Some("Has saqueado Huesos, Espada."));
        assert_eq!(t("Tavin: Bring me 5 Bone Chips.").as_deref(), Some("Tavino: Tr\u{e1}eme 5 Huesos."), "said by a creature");
        assert_eq!((t("You are here."), t("The sky is blue")), (None, None), "patterns that say nothing");
        assert_eq!(t("The bell rings. A gnoll hits Bob"), None, "over two sentences");
        assert_eq!(t("A gnoll hits Bob").as_deref(), Some("Un gnoll pega a Bob"), "the control");
        names(["Root"].into_iter());
        assert_eq!(t("You begin casting Root.").as_deref(), Some("Empiezas a lanzar Root."), "a player here called that");
        assert_eq!(plain(|| t("a gnoll hits you for 5 damage.")), None);
        // on a screen: only where the text is known to be the server's
        names([].into_iter());
        assert_eq!(text("You begin casting Root."), "You begin casting Root.", "the client's own, or anybody's");
        assert_eq!(server("You begin casting Root."), "Empiezas a lanzar Ra\u{ed}z.");
        assert_eq!(server("Root has invited you to a group."), "Root te invita a un grupo.");
        assert_eq!(server("You are here."), "You are here.");
        {
            let _sent = sent();
            assert_eq!(text("You begin casting Root."), "Empiezas a lanzar Ra\u{ed}z.");
        }
        assert_eq!(text("You begin casting Root."), "You begin casting Root.", "the two are kept apart");
    }

    /// What a player typed is handed on as typed, an entry or not, with what
    /// the server puts round it in the language; the name said by and an item
    /// linked are found again. The controls: the same line as the server's
    /// own, a line that is no relay, and an entry of the server's own words in
    /// a player's mouth.
    #[test]
    fn what_a_player_typed_is_handed_on() {
        let g = |en: &str, to: &str| format!("g\t{:016x}\t{to}\n", hash(en));
        let _l = testing(
            "xx",
            &(g("Good", "Bien") + &g("Rusty Sword", "Espada") + &g("Root", "Ra\u{ed}z") + "s\t{} shouts: {}\tGrita {}: {}\ns\t{} tells you, '{}'\t{} te dice: '{}'\ns\t{} shouts: Last call! {} left.\tNO {} {}\ns\t{} hits {}\t{} pega a {}\n"),
        );
        assert_eq!(relayed("Root shouts: Good", (0, 4), &[]), Some(("Grita Root: Good".into(), vec![(6, 4)])));
        assert_eq!(relayed("Root tells you, 'Good. Is it? Yes: it's'", (0, 4), &[]).unwrap().0, "Root te dice: 'Good. Is it? Yes: it's'");
        assert_eq!(relayed("Ann shouts: Rusty Sword for sale", (0, 3), &[(12, 11)]), Some(("Grita Ann: Espada for sale".into(), vec![(6, 3), (11, 6)])));
        assert_eq!(relayed("Ann shouts: Last call! 5 left.", (0, 3), &[]).unwrap().0, "Grita Ann: Last call! 5 left.");
        assert_eq!(relayed("Ann hits Bob", (0, 3), &[]), None, "no relay");
        assert_eq!(relayed("[GM] v.Bob shouts: hi", (5, 5), &[]).unwrap().0, "Grita [GM] v.Bob: hi", "its tags and its shard");
        assert_eq!(said_with("Root shouts: Good", &[], &|_| Who::Unknown).unwrap().0, "Grita Root: Good", "nor is it the server's word as its own line");
    }

    /// Only the frame round a player's words is the server's, not one the words
    /// have themselves.
    #[test]
    fn a_frame_in_a_players_words_is_theirs() {
        let _l = testing("xx", "s\t{} shouts: {}\tGrita {}: {}\ns\t{} tells the group: {}\tAl grupo {}: {}\ns\tYou told {}, '{}'\tDijiste a {}: '{}'\ns\tYou told {}.{}, '{}'\tDijiste a {}.{}: '{}'\n");
        let t = |s: &str, by: (u16, u16)| relayed(s, by, &[]).map(|t| t.0);
        assert_eq!(t("Bob: Ann shouts: hi", (0, 3)), None, "Bob says it");
        assert_eq!(t("Bob: Ann shouts: hi", (0, 0)), None, "nobody known");
        assert_eq!(t("Bob shouts: he tells the group: go", (0, 3)).as_deref(), Some("Grita Bob: he tells the group: go"));
        assert_eq!(t("Bob shouts: Ann shouts: go", (0, 3)).as_deref(), Some("Grita Bob: Ann shouts: go"));
        assert_eq!(t("You told Ann, 'Bob shouts: hi, 'you''", (0, 0)).as_deref(), Some("Dijiste a Ann: 'Bob shouts: hi, 'you''"));
        assert_eq!(t("You told v.Ann, 'hi'", (0, 0)).as_deref(), Some("Dijiste a v.Ann: 'hi'"));
        assert_eq!(t("You told him so, 'hi'", (0, 0)), None, "no name");
    }

    /// What somebody typed or named stays in the server's own lines too. The
    /// controls: a quest's name in quotes, an entry of its own after the same
    /// words, and the rest of the line.
    #[test]
    fn what_somebody_typed_stays_in_the_servers_lines() {
        let g = |en: &str, to: &str| format!("g\t{:016x}\t{to}\n", hash(en));
        let pack = g("Good", "Bien")
            + &g("Good.", "Bien.")
            + &g("Rusty Sword", "Espada")
            + "s\tYour away message: {}\tAusente: {}\ns\t{} is away: {}\t{} no est\u{e1}: {}\ns\t{} is on the guild list: {}\t{} en la lista: {}\ns\t{} on the guild list, taking applications: {}\t{} admite: {}\n\
               s\t{} on the guild list, taking applications: (no message)\t{} admite: (nada)\ns\tUnrecognized command \"{}\".\tOrden \"{}\" desconocida.\ns\tYour surname is {}.\tTu apellido: {}.\ns\tYou delete your {} spell set \"{}\".\tBorras \"{}\": {}.\n\
               s\tYour {} is now named {}.\t{}: ahora {}.\ns\tYou still need the {} for \"{}\".\tFalta {} para \"{}\".\ns\t{} tells the group: {}\tNO {} {}\ns\tYou have {} left.\tNO {}\n";
        let _l = testing("xx", &pack);
        for (en, to) in [
            ("Your away message: Good", "Ausente: Good"),
            ("Your away message: Good.", "Ausente: Good."),
            ("Your away message: he tells the group: go", "Ausente: he tells the group: go"),
            ("Bob is away: Good", "Bob no est\u{e1}: Good"),
            ("Bob is away: Ann: Good", "Bob no est\u{e1}: Ann: Good"),
            ("Two Wolves is on the guild list: Good.", "Two Wolves en la lista: Good."),
            ("Wolves on the guild list, taking applications: Good", "Wolves admite: Good"),
            ("Wolves on the guild list, taking applications: (no message)", "Wolves admite: (nada)"),
            ("Unrecognized command \"Good\".", "Orden \"Good\" desconocida."),
            ("Your surname is Good.", "Tu apellido: Good."),
            ("Your Rusty Sword is now named Good.", "Espada: ahora Good."),
            ("You still need the Rusty Sword for \"Good\".", "Falta Espada para \"Bien\"."),
        ] {
            assert_eq!(said(en), None, "{en}");
            assert_eq!(said_with(en, &[], &|_| Who::Unknown).map(|t| t.0).as_deref(), Some(to));
            assert_eq!(server(en), to);
        }
        drop(_l);
        let _l = testing("xx", &g("Good.", "Bien."));
        assert_eq!(server("Your away message: Good."), "Your away message: Good.", "a pack without the entry");
        assert_eq!(server("Tavin: Good."), "Tavin: Bien.");
    }

    /// The client's own strings hold whole sentences in their holes, however
    /// short they are; a server's line that short does not.
    #[test]
    fn the_clients_short_strings_hold_sentences() {
        let _l = testing("xx", "u\tNo macros. {}\tSin macros. {}\nu\tNot run. {}.\tNo va. {}.\nu\tShow {}\tVer {}\ns\tHold {}\tTen {}\n");
        let help = "/macrogem: your macro gems; /macrogem clear <gem number>. To make one, hold a quick chat choice. Hold a gem to move it.";
        assert_eq!(text(&format!("No macros. {help}")), format!("Sin macros. {help}"));
        assert_eq!(text("Not run. It has no lines. Add one or two of them to it first."), "No va. It has no lines. Add one or two of them to it first.");
        assert_eq!(server("Hold a gem two seconds. Then move it."), "Hold a gem two seconds. Then move it.");
        assert_eq!(server("Hold 5"), "Ten 5");
    }

    /// No pack stops the game, whatever is in it.
    #[test]
    fn an_odd_pack_stops_nothing() {
        let bits = ["", "{}", "{}{}", "Good.", "Good. {}", "{} Good.", " ", ": ", "\u{e9}{}\u{4e2d}", "{} shouts: {}", "'{}'", "Your away message: {}", "Guild: ", "  a on, led by {} - {}", "[", "[a", "\u{1}", "\u{2}", "\\"];
        let mut pack = String::new();
        for a in bits {
            for b in bits {
                pack += &format!("s\t{a}\t{b}\ns\t{a}{b}\t{b}{a}\nu\t{a}{b}\t{a}{b}\n");
            }
        }
        let (_, p) = file::read(&file::write("es", &pack)).unwrap();
        for p in [p, Pack::parse(&pack)] {
            for a in bits {
                for b in bits {
                    for s in [format!("{a}{b}"), format!("{a} Very {b}"), format!("Good. Very {a}{b}Good.")] {
                        let who = |_: &str| Who::Unknown;
                        p.text(&s, "Bob", &|_| false, true);
                        p.server_line(&s, &[], &who, false);
                        p.server_line(&s, &[(0, 0, false)], &who, true);
                        p.server_line(&s, &[(0, s.chars().next().map_or(0, char::len_utf8), false)], &who, true);
                    }
                }
            }
        }
        let _l = testing("xx", "s\tGood.\tBien.\n");
        assert_eq!(server("Good. Very Good."), "Good. Very Good.");
    }

    /// A hole of the server's may hold a piece it built, a time or several
    /// things. The controls: a piece in a piece, names of players, and what a
    /// spell's name stands before, which nobody says.
    #[test]
    fn what_the_server_built_in_a_hole() {
        let g = |en: &str, to: &str| format!("g\t{:016x}\t{to}\n", hash(en));
        let pack = g("Rusty Sword", "Espada")
            + &g("Bone Chips", "Huesos")
            + &g("Ration", "Raci\u{f3}n")
            + &g("Boil Blood", "Hervir")
            + &g("Tavin", "Tavino")
            + &g("your resist spares you", "NO")
            + "u\t and \t y \ns\tYou carry {}.\tTienes {}.\ns\tboon x{}, insight +{}%\tdon x{}, saber +{}%\ns\t{} day\t{} d\u{ed}a\ns\t{} hours\t{} horas\ns\tuntil {}\thasta {}\ns\tYour group: {}.\tTu grupo: {}.\n\
               s\tyour resist took {} away\tNO {}\ns\tWait {} more.\tEspera {} m\u{e1}s.\ns\t{}: your time is up.\t{}: se acab\u{f3}.\n";
        let _l = testing("xx", &pack);
        let t = |s: &str| said_with(s, &[], &|_| Who::Unknown).map(|t| t.0);
        assert_eq!(t("You carry boon x2, insight +25%.").as_deref(), Some("Tienes don x2, saber +25%."));
        assert_eq!(t("Wait 1 day, 5 hours more.").as_deref(), Some("Espera 1 d\u{ed}a, 5 horas m\u{e1}s."));
        assert_eq!(t("You carry Rusty Sword, 3 Bone Chips and Ration.").as_deref(), Some("Tienes Espada, 3 Huesos y Raci\u{f3}n."));
        assert_eq!(t("You carry Rusty Sword and Odd Thing.").as_deref(), Some("Tienes Espada y Odd Thing."));
        assert_eq!(t("Your group: Bob, Ration and Ann.").as_deref(), Some("Tu grupo: Bob, Ration and Ann."), "players all, for what is known");
        assert_eq!(t("You carry until boon x2, insight +25%.").as_deref(), Some("Tienes hasta boon x2, insight +25%."), "once, not more");
        assert_eq!(t("Boil Blood: your resist took 5 away"), None, "nobody says that");
        assert_eq!(t("Boil Blood: your time is up.").as_deref(), Some("Hervir: se acab\u{f3}."), "its own entry");
        assert_eq!(t("Tavin: Wait 5 hours more.").as_deref(), Some("Tavin: Espera 5 horas m\u{e1}s."), "said, by one nobody here knows");
    }

    /// The server's lines with holes come out of a file as out of its text,
    /// and are one `g` entry there, which a client from before them skips.
    #[test]
    fn a_file_has_the_servers_lines() {
        let text = "u\tBank\tBanco\ns\tYou hit {}.\tGolpeas {}.\ns\tShow {}\tVer {}\n";
        let (_, p) = file::read(&file::write("es", text)).unwrap();
        for p in [p, Pack::parse(text)] {
            let who = |_: &str| Who::Unknown;
            assert_eq!(p.server_line("You hit Bob.", &[], &who, false).unwrap().text, "Golpeas Bob.");
            assert_eq!(p.game.len(), 1);
            assert_eq!((p.text("You hit Bob.", "", &|_| false, false), p.text("You hit Bob.", "", &|_| false, true).as_deref()), (None, Some("Golpeas Bob.")));
            assert!(!p.characters().contains(&'V'), "no letters to have ready");
        }
    }

    #[test]
    fn one_english_two_meanings() {
        assert_eq!(meaning("Bow", "weapon"), "Bow");
        let _l = testing("xx", "u\tBow\tReverencia\nu\tBow (weapon)\tArco\nu\tSky\tCielo\n");
        assert_eq!((meaning("Bow", "weapon"), text("Bow"), meaning("Sky", "light")), ("Arco".into(), "Reverencia".into(), "Cielo".into()));
        assert_eq!(plain(|| meaning("Bow", "weapon").into_owned()), "Bow");
    }

    /// The items linked in a line stay linked: each in its place in the
    /// translation, by its own name there. The controls: a link that the
    /// pattern's own words would cut, and one that is not in the line.
    #[test]
    fn a_line_keeps_its_links() {
        let g = |en: &str, to: &str| format!("g\t{:016x}\t{to}\n", hash(en));
        let pack = g("Rusty Sword", "\u{5251}\u{5251}") + "s\t{} has looted {}.\t\u{1f600}{} \u{62fe} {}\u{3002}\ns\tYou give {} to {}.\tDas {} a {}.\ns\tsword of {}\tNO {}\n";
        let _l = testing("xx", &pack);
        let no = |_: &str| Who::Unknown;
        let w = |s: &str, l: (u16, u16)| String::from_utf16(&s.encode_utf16().skip(l.0 as usize).take(l.1 as usize).collect::<Vec<_>>()).unwrap();
        let en = "\u{e9}Ann has looted Rusty Sword and 2 Rusty Sword.";
        let (t, l) = said_with(en, &[(16, 11), (34, 11)], &no).unwrap();
        assert_eq!(t, "\u{1f600}\u{e9}Ann \u{62fe} \u{5251}\u{5251} and 2 \u{5251}\u{5251}\u{3002}");
        assert_eq!((w(&t, l[0]), w(&t, l[1])), ("\u{5251}\u{5251}".into(), "\u{5251}\u{5251}".into()));
        assert!(l[0].0 < l[1].0);
        let en = "You give Key to Life to Bob.";
        let (t, l) = said_with(en, &[(9, 11)], &no).unwrap();
        assert_eq!((t.as_str(), w(&t, l[0])), ("Das Key to Life a Bob.", "Key to Life".into()));
        assert_eq!(said_with(en, &[], &no).unwrap().0, "Das Key a Life to Bob.", "the control: not linked, nothing known");
        assert_eq!(said_with("sword of Ann", &[(0, 12)], &no), None, "a link over the pattern's words");
        assert_eq!(said_with(en, &[(20, 90)], &no), None);
    }

    /// 3,000 of the server's patterns, nearly all starting alike: what a line
    /// costs (`--nocapture`).
    #[test]
    fn a_line_among_thousands_of_patterns() {
        let mut p = String::new();
        for i in 0..3000 {
            let start = ["You", "You", "{}", "Your"][i % 4];
            p += &format!("s\t{start} did deed {i} with {{}} for {{}} at the end.\t{}hizo {i} {{}} {{}}\n", if i % 4 == 2 { "{}" } else { "" });
        }
        let _l = testing("xx", &p);
        let no = |_: &str| Who::Unknown;
        assert_eq!(said_with("You did deed 2996 with a gnoll for 5 at the end.", &[], &no).unwrap().0, "hizo 2996 a gnoll 5");
        for (what, line) in [("the last", "You did deed 0 with a gnoll for 5 at the end."), ("none", "You did nothing with a gnoll for 5 at the end."), ("another", "Welcome to the game.")] {
            let t = std::time::Instant::now();
            for _ in 0..1000 {
                std::hint::black_box(said_with(std::hint::black_box(line), &[], &no));
            }
            eprintln!("{what}: {:.1} us a line", t.elapsed().as_secs_f64() * 1000.0);
        }
    }

    /// What a pack makes of lines: $EQOA_LANG_PACK, a pack's text, and
    /// $EQOA_LANG_LINES, a line each; to $EQOA_LANG_OUT, what each becomes
    /// (nothing: no entry), and how long they took.
    #[test]
    #[ignore = "a measurement: a pack's own patterns over lines"]
    fn what_a_pack_makes_of_lines() {
        let read = |v: &str| std::fs::read_to_string(std::env::var(v).unwrap()).unwrap();
        let _l = testing("xx", &read("EQOA_LANG_PACK"));
        let (lines, mut out, mut most) = (read("EQOA_LANG_LINES"), String::new(), (0.0, ""));
        let all = std::time::Instant::now();
        for l in lines.lines() {
            let t = std::time::Instant::now();
            let to = said_with(l, &[], &|_| Who::Unknown);
            let us = t.elapsed().as_secs_f64() * 1e6;
            if us > most.0 {
                most = (us, l);
            }
            out.push_str(&to.map_or(String::new(), |t| t.0));
            out.push('\n');
        }
        println!("{} lines, {:.1} us each, at most {:.1} ({:?})", lines.lines().count(), all.elapsed().as_secs_f64() * 1e6 / lines.lines().count() as f64, most.0, most.1);
        std::fs::write(std::env::var("EQOA_LANG_OUT").unwrap(), out).unwrap();
    }

    /// A name of the server's in a line of the client's: a creature's in a
    /// hole goes by its entry. The controls: a player called that, and what
    /// is in no entry.
    #[test]
    fn a_servers_name_in_a_hole() {
        let g = |en: &str, to: &str| format!("g\t{:016x}\t{to}\n", hash(en));
        let _l = testing("xx", &(g("a gnoll", "un gnoll") + &g("Yes, {}?", "¿Sí, {}?") + "u\tFocus target: {}.\tFoco: {}.\nu\tBank\tBanco\n"));
        assert_eq!(t("Focus target: a gnoll.").as_deref(), Some("Foco: un gnoll."));
        assert_eq!(t("Focus target: Bank.").as_deref(), Some("Foco: Banco."));
        assert_eq!(t("Focus target: Yes, {}?.").as_deref(), Some("Foco: Yes, {}?."), "the control: an entry with a hole is no name");
        names(["a gnoll"].into_iter());
        assert_eq!(t("Focus target: a gnoll.").as_deref(), Some("Foco: a gnoll."), "the control: a player's");
        assert_eq!((said("Tavin: a gnoll").as_deref(), said("Bank"), named("Tavin: a gnoll")), (Some("Tavin: un gnoll"), None, None));
        assert_eq!((said("Yes, Bob?"), said("a gnoll: a gnoll").as_deref()), (None, Some("a gnoll: un gnoll")), "a player said it");
        names([].into_iter());
        assert_eq!(said("a gnoll: a gnoll").as_deref(), Some("un gnoll: un gnoll"), "a creature did");
    }
}
