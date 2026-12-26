//! The language the client is drawn in (crate `lang`): which one, taken once
//! as the client starts; the words' table put in it; and what the screens
//! that break or cut their own text need, to do it on the text as drawn.
//!
//! The one place text is translated is where it is measured and drawn
//! (`render::ui`'s fonts, and `vi::ui`'s text boxes before they wrap), whole;
//! so a screen that hands its text on whole does nothing here. One that
//! breaks or cuts it first translates it (`lang::text`, `wrap`) and draws the
//! pieces under a `lang::keep`. One that draws what a player typed or is
//! called (chat, mail, names, an edit box) holds a `lang::keep` too.

use render::wgpu;
use vi::strtab::StringTable;

/// Takes the language, once: `$EQOA_LANG`'s (a page's `?lang=`), else the one
/// kept (Extended > System > Language). Its entries are its file's
/// (`langpack`), or a test's (`$EQOA_LANG_PACK`); with none of it here the
/// game is in English. Called before the first thing that needs it, whichever
/// that is: the words' table or the font.
pub fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let code = asked().unwrap_or_else(|| kept().to_string());
        let Some(l) = lang::language(&code) else {
            return crate::say(&format!("language: no {code:?}: English"));
        };
        if l.code == "en" {
            return;
        }
        if let Some(p) = named(l.code).unwrap_or_else(|| crate::langpack::open(l.code))
            && lang::start(l.code, p)
        {
            crate::say(&format!("language: {}", lang::code()));
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn asked() -> Option<String> {
    std::env::var("EQOA_LANG").ok().filter(|v| !v.is_empty())
}

#[cfg(target_arch = "wasm32")]
fn asked() -> Option<String> {
    crate::web::page_value("lang").filter(|v| !v.is_empty())
}

/// The entries a test names in the place of the player's file, nothing
/// downloaded: `$EQOA_LANG_PACK`, a file (`.eqlang`, or the text one is made
/// of) or a folder of `<code>.eqlang`s. None where it names nothing.
fn named(code: &str) -> Option<Option<lang::Pack>> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(f) = std::env::var_os("EQOA_LANG_PACK").filter(|f| !f.is_empty()) {
        let mut f = std::path::PathBuf::from(f);
        if f.is_dir() {
            f.push(format!("{code}.eqlang"));
        }
        let p = std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| match lang::file::read(&b) {
            Ok((_, p)) => Ok(p),
            Err(lang::file::Bad::Other) => String::from_utf8(b).map(|t| lang::Pack::parse(&t)).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        });
        return Some(p.map_err(|e| crate::say(&format!("language: {}: {e}: English", f.display()))).ok());
    }
    let _ = code;
    None
}

/// (The unit tests' settings are a thread's own: none is the program's.)
fn kept() -> &'static str {
    if cfg!(test) { "en" } else { crate::settings::language() }
}

/// The language `d` along from `code`, round.
pub fn step(code: &str, d: i32) -> Option<&'static str> {
    step_in(&lang::offered(), code, d)
}

fn step_in(all: &[lang::Language], code: &str, d: i32) -> Option<&'static str> {
    if all.len() < 2 {
        return None;
    }
    let at = all.iter().position(|l| l.code == code).unwrap_or(0) as i32;
    Some(all[(at + d.signum()).rem_euclid(all.len() as i32) as usize].code)
}

/// What the Language page says beside its Back legend, the language called
/// `code` chosen: how its download stands.
pub fn note(code: &str) -> String {
    use crate::langpack::State;
    match crate::langpack::state(code) {
        State::Here => "Used after a restart".into(),
        State::Coming { total: 0, .. } => "Downloading".into(),
        State::Coming { done, total } => format!("Downloading: {}%", done * 100 / total),
        State::Fetched => "Ready: used after a restart".into(),
        State::None => "Not translated yet".into(),
        State::Newer => "Update the game for it".into(),
        State::Failed => "Download failed: pick it again".into(),
    }
}

/// `words` in the language: each row whose English is the pack's (as the
/// disc has it, `plain`, or as `spelling` put it right), and each of the rows
/// the client adds itself (`livewords`) that is one of its strings. The
/// English stays beside it (`StringTable::english`). "UNUSED" is the table's
/// mark for a row that is not there (`livewords::word`) and stays.
pub fn words(words: &mut StringTable, plain: &StringTable) {
    if !lang::on() {
        return;
    }
    for row in 1..=words.rows as i32 {
        let en = words.get(row, 0);
        if en.is_empty() || en == "(null)" || en.eq_ignore_ascii_case("unused") {
            continue;
        }
        let own = || crate::livewords::text(row).filter(|t| *t == en).and_then(lang::exact);
        if let Some(t) = lang::word(row, en).or_else(|| lang::word(row, plain.get(row, 0))).or_else(own) {
            words.show(row, 0, &t);
        }
    }
}

/// `text` in the language and in rows no wider than `width` by `measure`: at
/// its spaces, and where a language without them breaks (`lang::breaks`); a
/// piece wider than a row alone on its own. None in English, where the
/// screen's own wrapping stands.
pub fn wrap<N: PartialOrd>(text: &str, width: N, measure: impl Fn(&str) -> N) -> Option<Vec<String>> {
    if !lang::on() {
        return None;
    }
    let text = lang::text(text);
    let _keep = lang::keep();
    let mut rows = Vec::new();
    let mut row = String::new();
    for word in text.split_whitespace() {
        for (k, piece) in pieces(word).into_iter().enumerate() {
            let next = if row.is_empty() || k > 0 { format!("{row}{piece}") } else { format!("{row} {piece}") };
            if !row.is_empty() && measure(&next) > width {
                rows.push(std::mem::replace(&mut row, piece));
            } else {
                row = next;
            }
        }
    }
    if !row.is_empty() {
        rows.push(row);
    }
    Some(rows)
}

/// A word cut where it may be broken.
fn pieces(word: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut last = None;
    for c in word.chars() {
        let unit = |c: char| if (c as u32) < 0x1_0000 { c as u16 } else { 0 };
        if last.is_some_and(|l| lang::breaks(unit(l), unit(c))) {
            out.push(String::new());
        }
        out.last_mut().unwrap().push(c);
        last = Some(c);
    }
    out
}

/// The game's font on its way to the GPU: the one place the three layers that
/// draw text (`play::ui_layer`, the pregame's `host::upload`, the map's) hand
/// it over.
///
/// The font goes as the disc has it. A letter it lacks, the language's own
/// or what players type, is drawn from the device's own fonts as it is met
/// (`letters`), those of the language's menus from now on; one no font here
/// has is drawn as the game draws a letter its font lacks, '?'.
pub fn add_font(ui: &mut render::ui::Ui, device: &wgpu::Device, queue: &wgpu::Queue, font: &esf::font::Font) -> usize {
    start();
    let at = ui.add_font(device, queue, font);
    crate::letters::follow(ui, at, font);
    at
}

/// A creature's name as it is drawn: in the language by the server's own
/// entry for it. What a player, a pet or a merc is called stays as it is, and
/// so does everything that compares, sends or keeps a name: this is for
/// drawing alone.
pub fn creature(c: &net::entity::Creature) -> std::borrow::Cow<'_, str> {
    let own = if c.p256 < 2 { lang::named(&c.name).or_else(|| lang::named(c.name.trim())) } else { None };
    own.map_or(std::borrow::Cow::Borrowed(&c.name), std::borrow::Cow::Owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(rows: &[(i32, &str, &str)], strings: &str) -> String {
        rows.iter().map(|(r, en, to)| format!("w\t{r}\t{:016x}\t{to}\n", lang::hash(en))).collect::<String>() + strings
    }

    /// The table's rows in the language by row and English, the rest and the
    /// English itself as they were; with no language the table is the plain
    /// one. The controls: a row of another English, one marked UNUSED, a
    /// table made with no language on.
    #[test]
    fn the_words_are_the_packs_where_their_english_is() {
        let b = b"English\r\nBank\r\nVault\r\nUNUSED\r\nThe Gnomes of Klick'Anon\r\nKlick'Anon";
        let p = pack(
            &[(2, "Bank", "Banco"), (3, "Options", "Opciones"), (4, "UNUSED", "nada"), (5, "The Gnomes of Klik'Anon", "Los gnomos"), (6, "Klick'Anon", "Klik!")],
            "u\tScreen Shake\tTemblor\nu\t%d players found\t%d jugadores\n",
        );
        let plain = crate::spelling::words(b).unwrap();
        assert_eq!(plain.get(2, 0), "Bank");
        let _l = lang::testing("xx", &p);
        let t = crate::spelling::words(b).unwrap();
        assert_eq!((t.get(2, 0), t.english(2, 0)), ("Banco", "Bank"));
        assert_eq!((t.get(3, 0), t.english(3, 0)), ("Vault", "Vault"), "a server's own word there: another English");
        assert_eq!(t.get(4, 0), "UNUSED");
        assert_eq!(t.get(5, 0), "Los gnomos", "the English as it is spelled here");
        assert_eq!((t.get(6, 0), t.english(6, 0)), ("Klik!", "Klik'Anon"), "or as the disc has it");
        assert_eq!((t.get(1843, 0), t.get(1849, 0)), ("Temblor", "%d jugadores"), "the client's own rows");
        assert_eq!(crate::livewords::word(&t, 1843, 0), "Temblor");
        for r in 1..=plain.rows as i32 {
            assert_eq!(t.english(r, 0), plain.get(r, 0), "row {r}");
        }
    }

    #[test]
    fn a_language_of_this_build_is_stepped_to() {
        let all = &lang::LANGUAGES[..3];
        assert_eq!((step_in(all, "en", 1), step_in(all, "en", -1), step_in(all, "pt-BR", 1)), (Some("es"), Some("pt-BR"), Some("en")));
        assert_eq!(step_in(all, "ja", 1), Some("es"), "one it lacks: from English");
        assert_eq!(step_in(&all[..1], "en", 1), None);
    }

    /// Rows break as `tips::wrap`'s do where there are spaces, and beside a
    /// Japanese letter where there are none, never before what ends a phrase.
    #[test]
    fn a_language_wraps_the_whole_translation() {
        let ten = |s: &str| s.chars().count() as i32 * 10;
        assert_eq!(wrap("A tip to read", 50, ten), None, "English: the screen's own");
        let _l = lang::testing("xx", "u\tA tip to read\t\u{3042}\u{3044}\u{3046}\u{3048}\u{304a}\u{3002}\u{304b}\u{304d}\nu\ttwo words\tdos palabras m\u{e1}s\nu\tdos\tNO\n");
        assert_eq!(wrap("A tip to read", 50, ten).unwrap(), ["\u{3042}\u{3044}\u{3046}\u{3048}", "\u{304a}\u{3002}\u{304b}\u{304d}"]);
        assert_eq!(wrap("two words", 80, ten).unwrap(), ["dos", "palabras", "m\u{e1}s"], "and a row is not looked up again");
        assert_eq!(wrap("plain english words", 100, ten).unwrap(), crate::tips::wrap("plain english words", 100, ten));
    }

    /// What the screen shows: `render::ui`'s fonts translate what they are
    /// handed, and so does this. Every string drawn, as drawn.
    #[derive(Default)]
    struct Screen(Vec<String>);

    impl Screen {
        fn put(&mut self, s: &[u16]) {
            self.0.push(String::from_utf16_lossy(lang::tr(s).as_deref().unwrap_or(s)));
        }
        fn has(&self, s: &str) -> bool {
            self.0.iter().any(|t| t == s)
        }
    }

    impl crate::ui::Layout for Screen {}

    impl vi::ui::Raster for Screen {
        fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16]) {
            self.put(s);
        }
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16], _: u32) {
            self.put(s);
        }
        fn string_width(&self, s: &[u16]) -> i32 {
            lang::tr(s).as_deref().unwrap_or(s).len() as i32 * 8
        }
        fn point_size(&self) -> i32 {
            21
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 639, 447]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    const BANK: &str = "u\tBank\tBanco largo\nu\tB\tNO\nu\tb\tNO\n";

    /// The control of each test below: on the screen it draws on, the
    /// client's own "Bank" is translated.
    fn bank() -> (lang::Testing, vi::ui::Vui) {
        let l = lang::testing("xx", BANK);
        let vui = crate::pointer::testing::vui();
        let mut r = Screen::default();
        vui.draw_string_ex(&mut r, &vi::ui::wide("Bank"), 0, 0, [1.0; 4], false);
        assert_eq!(r.0, ["Banco largo"]);
        (l, vui)
    }

    #[test]
    fn what_is_said_in_chat_is_never_translated() {
        let (_l, vui) = bank();
        let mut c = crate::chat::WndChat::new();
        c.text.add_text(&vi::ui::wide("Bank"), [1.0; 4], 0, |s| lang::tr(s).as_deref().unwrap_or(s).len() as i32 * 8);
        let mut r = Screen::default();
        for _ in 0..30 {
            c.draw(&vui, &mut r, 0, 0.1);
        }
        assert!(r.has("Bank") && !r.has("Banco largo"), "{:?}", r.0);
    }

    /// The text typed, and the keys' faces; the box's title is the client's.
    #[test]
    fn what_is_typed_in_an_edit_box_is_never_translated() {
        use vi::ui::wide;
        let (_l, vui) = bank();
        let mut e = crate::editbox::EditBox::default();
        e.set_max_length(64);
        e.set_text(&wide("Bank"));
        let mut r = Screen::default();
        e.draw_inline(&vui, &mut r, [0, 0, 400, 20], "Say", 0);
        assert!(r.has("Bank") && !r.has("Banco largo"), "{:?}", r.0);
        let mut r = Screen::default();
        crate::editbox::set_pad_only(false);
        e.title = wide("Bank");
        e.draw(&vui, &mut r, 0, &mut Vec::new());
        assert!(r.has("Bank") && r.has("Banco largo"), "{:?}", r.0);
        assert!((r.has("B") || r.has("b")) && !r.has("NO"), "{:?}", r.0);
    }

    #[test]
    fn a_buddy_named_bank_stays_bank() {
        let (_l, vui) = bank();
        let mut b = crate::social::Buddies::default();
        b.map.insert(1, crate::social::Buddy { id: 1, name: "Bank".into(), class: 5, race: 1, level: 3, online: true, world: "Bank".into() });
        let mut menus = crate::client_image::Menus::default();
        let m = menus.push(crate::client_image::Menu { x00: -1, x04: -1, entries: Vec::new() });
        let mut l = crate::social::BuddyList::new(m);
        let mut r = Screen::default();
        l.open(&vui, &r);
        l.draw(&vui, &mut r, &menus, &b, 0, &mut Vec::new());
        assert_eq!((r.0.iter().filter(|s| *s == "Bank").count(), r.has("Banco largo")), (2, false), "{:?}", r.0);
    }
}
