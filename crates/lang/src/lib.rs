//! The game in other languages. The client keeps thinking in English: what it
//! compares, sends and saves is never touched, and only what is drawn is
//! looked up here, whole, by its English (`tr`), or put in the words' table by
//! row (`word`). With no language started every look-up answers None at once
//! and the picture is the game's.
//!
//! What a player typed or is called is never translated: whatever draws it
//! holds a `keep` while it does, and a name that reads as a string of the
//! client's (`names`: a player called "Bank") is left alone everywhere.

pub mod file;
mod lzma;
mod pack;

pub use pack::{LEAST_LETTERS, Pack, hash};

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
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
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
        let mut c = c.borrow_mut();
        if let Some(t) = c.get(s) {
            return t;
        }
        let t = String::from_utf16(s).ok().and_then(|text| {
            NAMES.with(|n| {
                let n = n.borrow();
                if n.contains(&text) { None } else { PLAYER.with(|p| a.pack.text(&text, &p.borrow(), &|h| n.contains(h))) }
            })
        });
        let t: Option<Rc<[u16]>> = t.map(|t| t.encode_utf16().collect());
        c.put(s.to_vec(), t.clone());
        t
    })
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

/// `text` for what the server names (a spell called "Kick"), whose own entry
/// goes before the client's string of the same English (a guild's "Kick").
pub fn server(s: &str) -> Cow<'_, str> {
    match said(s) {
        Some(t) => Cow::Owned(t),
        None => text(s),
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

/// Row `row` of WORDS.TXT, `english` here, in the language: None where the
/// pack has it not, or has it of another English (another disc, a server's
/// own words).
pub fn word(row: i32, english: &str) -> Option<String> {
    active()?.pack.word(row, english).map(str::to_string)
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
            CACHE.with(|c| *c.borrow_mut() = Cache::default());
        }
    });
}

/// The player's own name: the server's lines have it where the pack has a
/// hole ("Yes, Ann?").
pub fn player(name: &str) {
    PLAYER.with(|p| {
        if *p.borrow() != name {
            *p.borrow_mut() = name.to_string();
            CACHE.with(|c| *c.borrow_mut() = Cache::default());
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
    CACHE.with(|c| *c.borrow_mut() = Cache::default());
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
            let c = c.borrow();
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
