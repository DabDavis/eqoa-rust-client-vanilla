//! With no language set, every call the UI makes on its raster is the one it
//! made before `lang` was there: the golden was recorded off the code before
//! it (f4034e40) and is never recorded again to make this pass.

use vi::strtab::StringTable;
use vi::ui::{Raster, TextScroll, Vui, Window, wide};

/// Every call, written down.
#[derive(Default)]
struct Rec(std::cell::RefCell<String>);

impl Rec {
    fn say(&self, s: String) {
        let mut b = self.0.borrow_mut();
        b.push_str(&s);
        b.push('\n');
    }
}

impl Raster for Rec {
    fn blit(&mut self, id: u32, flags: u32, at: [i32; 2], a: [i32; 2], b: [i32; 2], mode: i32, alpha: f32) {
        self.say(format!("blit {id} {flags} {at:?} {a:?} {b:?} {mode} {}", alpha.to_bits()));
    }
    fn stretch_blit(&mut self, id: u32, flags: u32, at: [i32; 2], size: [i32; 2], a: [i32; 2], b: [i32; 2], mode: i32, alpha: f32) {
        self.say(format!("stretch {id} {flags} {at:?} {size:?} {a:?} {b:?} {mode} {}", alpha.to_bits()));
    }
    fn fill_fan(&mut self, color: [f32; 4], corners: [[i32; 2]; 4]) {
        self.say(format!("fan {color:?} {corners:?}"));
    }
    fn blit_full(&mut self, id: u32, flags: u32, at: [i32; 2], mode: i32, alpha: f32) {
        self.say(format!("full {id} {flags} {at:?} {mode} {}", alpha.to_bits()));
    }
    fn draw_string(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16]) {
        self.say(format!("string {at:?} {color:?} {:?}", String::from_utf16_lossy(s)));
    }
    fn draw_centered_string(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16], mode: u32) {
        self.say(format!("centred {at:?} {color:?} {mode} {:?}", String::from_utf16_lossy(s)));
    }
    fn string_width(&self, s: &[u16]) -> i32 {
        self.say(format!("width {:?}", String::from_utf16_lossy(s)));
        s.iter().map(|&c| 5 + (c % 7) as i32).sum()
    }
    fn point_size(&self) -> i32 {
        21
    }
    fn viewport(&self) -> [i32; 4] {
        [0, 0, 639, 447]
    }
    fn set_viewport(&mut self, v: [i32; 4]) {
        self.say(format!("viewport {v:?}"));
    }
}

/// English, icons, a word wider than a row, and Japanese in it.
const LONG: &str = "Sharp art costs more.\nEvery window is drawn with it, |xSelect or |-dim|+ and back, averyveryverylongwordthatnevereverfitsintherow \u{3042}\u{3044}\u{3002}\u{3046}\u{3048}\u{304a}\u{304b}\u{304d}\u{304f}\u{3051}\u{3053}\u{3055}\u{3057}\u{3059}\u{305b}\u{305d}\u{305f}\u{3061}\u{3064}\u{3066}\u{3068}\u{306a}\u{306b}\u{306c}\u{306d}\u{306e}\u{306f}\u{3072}\u{3075}\u{3078}\u{307b} end";

/// A screen of every way the UI draws text.
fn screen(long: &str) -> String {
    let vui = Vui::new(StringTable::parse(b"English\nBank\nOptions").unwrap(), StringTable::default(), Vec::new());
    let mut r = Rec::default();
    let mut w = Window::default();
    w.init(&vui, &r, [320, 200], 300, 9, 1);
    w.set_title(Some(&wide("Options \u{42f}")));
    w.open(true);
    w.draw(&vui, &mut r);
    let c = [0.5, 0.25, 1.0, 1.0];
    for f in [0, 1, 2, 4, 8, 0x10, 0x80, 1 << 24 | 3] {
        for (s, n) in [("Bank", 1), (long, 3), (long, 20), ("", 2)] {
            let rows = w.text_box(&vui, &mut r, &wide(s), 20, 1, 200, n, c, f);
            r.say(format!("rows {rows}"));
        }
    }
    let n = w.count_lines(&vui, &mut r, &wide(long), 180);
    let t = w.text_width(&vui, &r, &wide("|xSelect ||t"));
    r.say(format!("lines {n} width {t}"));
    w.text(&vui, &mut r, &wide("|xSelect   |tExit"), 10, 2, c, 1);
    vui.draw_word_ex(&mut r, 2, 5, 6, c, true);
    vui.draw_string(&mut r, &wide("Bank"), 1, 2);
    vui.draw_centered_string_ex(&mut r, &wide("Bank"), 3, 4, c, 3, true);
    let mut s = TextScroll::default();
    s.init(&vui, &r, [100, 100], 60, 1, 1);
    for _ in 0..40 {
        s.text_scroll(&vui, &mut r, &wide("A name far too long for its little window, so it runs to and fro in it, on and on"), c, 1);
    }
    s.text_scroll(&vui, &mut r, &wide("Bank"), c, 8);
    r.0.into_inner()
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

const GOLDEN: (usize, u64) = (3288, 14846067217429952312);

#[test]
fn no_language_is_the_calls_there_were() {
    let s = screen(LONG);
    assert_eq!((s.lines().count(), fnv(&s)), GOLDEN);
}

/// A language with nothing for what is drawn changes no call but the title's
/// letters it may hold; and the control, one with an entry for it, does.
#[test]
fn a_language_changes_only_what_it_has() {
    let long = LONG.split_once('\u{3042}').unwrap().0;
    // (a title keeps a language's own letters, not '?')
    let plain = screen(long).replace("Options ?", "Options \u{42f}");
    {
        let _l = lang::testing("xx", "u\tNothing here\tnada\n");
        assert_eq!(screen(long), plain);
    }
    let _l = lang::testing("xx", "u\tBank\tBanco\n");
    assert!(screen(long) != plain && screen(long).contains("\"Banco\""), "the control");
}

/// A text box's rows, wrapped.
fn rows(s: &str, w: i32, f: u32) -> Vec<String> {
    let vui = Vui::new(StringTable::default(), StringTable::default(), Vec::new());
    let mut r = Rec::default();
    let mut win = Window::default();
    win.init(&vui, &r, [320, 200], 640, 9, 1);
    win.open(true);
    r.0.borrow_mut().clear();
    let n = win.text_box(&vui, &mut r, &wide(s), 0, 0, w, 20, [1.0; 4], f);
    let out: Vec<String> = r.0.into_inner().lines().filter(|l| l.starts_with("centred")).map(|l| l.split('"').nth(1).unwrap().to_string()).collect();
    if f & 0x80 == 0 {
        assert_eq!(win.count_lines(&vui, &mut Rec::default(), &wide(s), w), n, "measured as it is drawn");
    }
    out
}

/// Text is looked up whole, then wrapped, and its rows are not looked up
/// again; behind asterisks it is not looked up at all. Japanese breaks beside
/// a letter, never before a full stop, never between an icon and its code;
/// the game's own way (the control) puts the full stop at a row's start.
#[test]
fn a_text_box_wraps_the_translation() {
    // as many letters as put the full stop at the second row's start
    let text = |n: usize| "\u{3042}".repeat(n) + "\u{3002}\u{3044}\u{3044}\u{3044}";
    let text = (1..60).map(text).find(|t| rows(t, 200, 0).get(1).is_some_and(|r| r.starts_with('\u{3002}'))).expect("the control");
    let _l = lang::testing("xx", &format!("u\tpress to see the whole of it\tver todo eso ya\nu\ta b\t{text}\nu\tsecret\tNO\n"));
    let r = rows("press to see the whole of it", 90, 0);
    assert_eq!(r.concat(), "ver todo eso ya");
    assert!(r.len() > 1, "{r:?}");
    {
        // each row an entry of its own
        let more: String = r.iter().map(|r| format!("u\t{r}\tNO\n")).collect();
        let _l = lang::testing("xx", &format!("u\tpress to see the whole of it\tver todo eso ya\n{more}"));
        assert_eq!(rows("press to see the whole of it", 90, 0), r);
        assert_eq!(rows(r[0].as_str(), 400, 0), ["NO"], "the control: whole, it is one");
    }
    let _l = lang::testing("xx", &format!("u\ta b\t{text}\nu\tsecret\tNO\n"));
    assert_eq!(rows("secret", 400, 0x80), ["******"]);
    let r = rows("a b", 200, 0);
    assert_eq!(r.concat(), text);
    assert!(r.len() == 2 && !r[1].starts_with('\u{3002}'), "{r:?}");
}
