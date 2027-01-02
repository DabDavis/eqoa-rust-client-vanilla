//! Letters the game's fonts lack, drawn as they are met: a language's, what
//! another player says in another alphabet, what is typed or pasted here. A
//! layer's font notes each one it has not (`render::ui::Font::wanted`); each
//! frame those are looked for among the letters already drawn, for any layer,
//! and put on the font's own pages (`Ui::add_letters`), and the rest are
//! handed to a thread that draws them from the device's own fonts
//! (`sysfont`). Until then such a letter is its room left clear, as wide as
//! the widest; for good, a '?', where no font here has it.
//!
//! In a language the letters its menus use are drawn on that thread from the
//! start and put on each layer a few a frame (`Kind::early`,
//! `Layer::early`), so they are there before a menu is opened; the server's
//! text's, thousands more, come as they are met. The name plates' font is
//! another of the disc's (`follow_plates`): a plate is in English until every
//! letter of its name in the language is here (`Text::ready`).
//!
//! This is on in English too, but for the plates: until such a letter comes
//! up no font file is opened, no thread runs and nothing is kept, and the
//! font's own glyphs are drawn as they always were. A page has no thread: it
//! draws a few a frame.

use render::{text::Text, ui::Ui, wgpu};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard};

/// The most letters put on the graphics card in a frame (half a millisecond's
/// work).
const FRAME_MOST: usize = 48;
/// The most of them that nothing on the screen asks for.
const EARLY_MOST: usize = 24;
/// The most a page draws in a frame: it draws them in the frame's own time.
#[cfg(target_arch = "wasm32")]
const PAGE_MOST: usize = 8;
/// The most the thread draws before it hands them over.
#[cfg(not(target_arch = "wasm32"))]
const ONCE_MOST: usize = 64;
/// The layers remembered: play's, the map's, the screens' before the world
/// and the plates', and one of each being made again.
const LAYERS: usize = 8;
/// The most drawn letters kept for each of the disc's fonts, some hundreds of
/// bytes each: with more all are let go, those on a layer staying on it.
const KEPT_MOST: usize = 8000;

/// Which of the disc's fonts (its id and height), and in which language's
/// shapes.
type Face = (i32, u32, String);

/// A letter as it is kept: its width, and each texel's brightness and alpha.
struct Small(u8, Box<[[u8; 2]]>);

impl Small {
    fn of(g: &esf::font::Glyph) -> Small {
        Small(g.width, g.rgba.chunks_exact(4).map(|p| [p[0], p[3]]).collect())
    }

    fn glyph(&self, code: u16) -> esf::font::Glyph {
        esf::font::Glyph { code, width: self.0, rgba: self.1.iter().flat_map(|&[l, a]| [l, l, l, a]).collect() }
    }
}

/// One of the disc's fonts, for every layer it is on.
struct Kind {
    face: Face,
    maker: sysfont::Maker,
    made: HashMap<u16, Small>,
    /// no font on the device has these
    none: HashSet<u16>,
    /// met on a layer and to be drawn next
    asked: Vec<u16>,
    /// the interface's, to be drawn while nothing is asked
    early: VecDeque<u16>,
}

struct Layer {
    /// `Ui::serial` (`Text::serial`) and the font's index
    of: (u64, usize),
    face: Face,
    /// the interface's, to be put on it while nothing is asked, in the order
    /// they are drawn in
    early: VecDeque<u16>,
}

struct State {
    kinds: Vec<Kind>,
    layers: Vec<Layer>,
    /// the drawing thread is there
    #[cfg(not(target_arch = "wasm32"))]
    running: bool,
    /// drawn in the frame that asks (`sync_now`)
    sync: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    kinds: Vec::new(),
    layers: Vec::new(),
    #[cfg(not(target_arch = "wasm32"))]
    running: false,
    sync: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The language the letters are drawn for: a Han character has its shape in
/// each. Where the player's own says nothing of it, Japanese, whose shapes
/// the disc's own Han are in.
fn shapes() -> String {
    let code = lang::code();
    if matches!(code.get(..2), Some("ja" | "ko" | "zh")) { code } else { "ja".into() }
}

/// From now on a letter is drawn in the frame that asks for it: a picture's,
/// whose few frames wait for what they show.
pub fn sync_now() {
    state().sync = true;
}

fn register(of: (u64, usize), font: &esf::font::Font, early: VecDeque<u16>) {
    let face = (font.id, font.height, shapes());
    let mut s = state();
    let s = &mut *s;
    let kind = match s.kinds.iter_mut().position(|k| k.face == face) {
        Some(k) => &mut s.kinds[k],
        None => {
            s.kinds.push(Kind { face: face.clone(), maker: sysfont::Maker::of(font), made: HashMap::new(), none: HashSet::new(), asked: Vec::new(), early: VecDeque::new() });
            s.kinds.last_mut().unwrap()
        }
    };
    let there: HashSet<u16> = kind.early.iter().copied().collect();
    for &c in &early {
        if !kind.made.contains_key(&c) && !kind.none.contains(&c) && !there.contains(&c) {
            kind.early.push_back(c);
        }
    }
    if s.layers.len() >= LAYERS {
        s.layers.remove(0);
    }
    s.layers.push(Layer { of, face, early });
    work(s);
}

/// Font `at` of the layer, just added from `font`, notes the letters it lacks
/// from now on (`language::add_font`), and the letters the language's menus
/// need are begun. In Chinese also the disc's Han, whose shapes are Japanese:
/// each is drawn anew as it is met, the disc's meanwhile.
pub fn follow(ui: &mut Ui, at: usize, font: &esf::font::Font) {
    let code = lang::code();
    let have: HashSet<u16> = font.glyphs.iter().map(|g| g.code).collect();
    let instead: HashSet<u16> = have.iter().copied().filter(|&c| char::from_u32(c as u32).is_some_and(|c| sysfont::chinese_redraws(c, &code))).collect();
    // an alphabet's few first
    let (few, many): (Vec<char>, Vec<char>) = lang::characters().into_iter().partition(|&c| !sysfont::fills_a_square(c));
    let early = few.into_iter().chain(many).filter_map(|c| u16::try_from(c as u32).ok()).filter(|c| !have.contains(c) || instead.contains(c)).collect();
    ui.fonts[at].ask_letters(instead);
    register((ui.serial(), at), font, early);
}

/// The name plates' font, just set from `font`: in a language, the letters it
/// lacks (it has Latin-1 alone) are drawn as plates need them. In English it
/// stays the disc's, and a letter it lacks is left out.
pub fn follow_plates(text: &mut Text, font: &esf::font::Font) {
    crate::language::start();
    if lang::on() {
        text.ask_letters();
        register((text.serial(), 0), font, VecDeque::new());
    }
}

/// A frame's part of it, for a layer and its font: what was met since is put
/// on the layer where it is drawn already, else goes to be drawn
/// (`UiAssets::poll`).
pub fn pump(ui: &mut Ui, at: usize, device: &wgpu::Device, queue: &wgpu::Queue) {
    let (glyphs, none) = frame((ui.serial(), at), ui.fonts[at].wanted());
    if !glyphs.is_empty() {
        ui.add_letters(device, queue, at, &glyphs);
    }
    if !none.is_empty() {
        ui.fonts[at].no_letters(none);
    }
}

/// `pump` for the name plates.
pub fn pump_plates(text: &mut Text, device: &wgpu::Device, queue: &wgpu::Queue) {
    let (glyphs, none) = frame((text.serial(), 0), text.wanted());
    text.add_letters(device, queue, &glyphs);
    text.no_letters(none);
}

/// What layer `of` gets this frame, having met `wanted`: letters, and those
/// that will never come.
fn frame(of: (u64, usize), wanted: Vec<u16>) -> (Vec<esf::font::Glyph>, Vec<u16>) {
    let (mut glyphs, mut none) = (Vec::new(), Vec::new());
    let mut s = state();
    let s = &mut *s;
    let sync = s.sync;
    let Some(l) = s.layers.iter_mut().find(|l| l.of == of) else { return (glyphs, none) };
    if wanted.is_empty() && l.early.is_empty() {
        return (glyphs, none);
    }
    let Some(k) = s.kinds.iter_mut().find(|k| k.face == l.face) else { return (glyphs, none) };
    if sync {
        let new = wanted.iter().copied().filter(|c| !k.made.contains_key(c) && !k.none.contains(c)).collect::<Vec<_>>();
        k.put(&new, small(k.maker.make(characters(&new), &k.face.2)));
    }
    // (what does not fit in this frame is met again as the next is drawn)
    for c in wanted {
        if let Some(g) = k.made.get(&c) {
            if sync || glyphs.len() < FRAME_MOST {
                glyphs.push(g.glyph(c));
            }
        } else if k.none.contains(&c) {
            none.push(c);
        } else if !k.asked.contains(&c) {
            k.asked.push(c);
        }
    }
    while glyphs.len() < EARLY_MOST
        && let Some(&c) = l.early.front()
    {
        match k.made.get(&c) {
            Some(g) => glyphs.push(g.glyph(c)),
            // not drawn yet: nor are those after it
            None if !k.none.contains(&c) && (k.early.contains(&c) || k.asked.contains(&c)) => break,
            None => {}
        }
        l.early.pop_front();
    }
    work(s);
    (glyphs, none)
}

/// Whether every letter the language's menus need is on the layer.
#[cfg(test)]
pub fn testing_ready(ui: &Ui) -> bool {
    state().layers.iter().filter(|l| l.of.0 == ui.serial()).all(|l| l.early.is_empty())
}

fn characters(codes: &[u16]) -> Vec<char> {
    codes.iter().filter_map(|&c| char::from_u32(c as u32)).collect()
}

fn small(made: sysfont::Made) -> Vec<(u16, Small)> {
    made.glyphs.iter().map(|g| (g.code, Small::of(g))).collect()
}

impl Kind {
    /// What was made of `codes`, kept: one that was not made is not found.
    fn put(&mut self, codes: &[u16], made: Vec<(u16, Small)>) {
        if self.made.len() + made.len() > KEPT_MOST {
            self.made.clear();
        }
        self.made.extend(made);
        for c in codes {
            if !self.made.contains_key(c) {
                self.none.insert(*c);
            }
        }
        self.asked.retain(|c| !codes.contains(c));
        self.early.retain(|c| !codes.contains(c));
    }
}

/// A page's: a few letters, those asked for first, in the frame's own time.
#[cfg(target_arch = "wasm32")]
fn work(s: &mut State) {
    let mut left = PAGE_MOST;
    for k in &mut s.kinds {
        let some: Vec<u16> = k.asked.iter().chain(&k.early).copied().take(left).collect();
        if !some.is_empty() {
            left -= some.len();
            k.put(&some, small(k.maker.make(characters(&some), &k.face.2)));
        }
    }
}

/// The drawing thread begun, where there is something to draw.
#[cfg(not(target_arch = "wasm32"))]
fn work(s: &mut State) {
    if !s.running && !s.sync && s.kinds.iter().any(|k| !k.asked.is_empty() || !k.early.is_empty()) {
        s.running = std::thread::Builder::new().name("letters".into()).spawn(draw).is_ok();
    }
}

/// The drawing thread's work, some letters at a time, those asked for first;
/// it ends with nothing to do.
#[cfg(not(target_arch = "wasm32"))]
fn draw() {
    let _files = sysfont::keep_files();
    loop {
        // taken off only once drawn: a letter met meanwhile is told from it
        let (face, maker, codes) = {
            let mut s = state();
            let next = s.kinds.iter().find(|k| !k.asked.is_empty()).or_else(|| s.kinds.iter().find(|k| !k.early.is_empty()));
            let Some(k) = next else {
                s.running = false;
                return;
            };
            let codes: Vec<u16> = if k.asked.is_empty() { k.early.iter().copied().take(ONCE_MOST).collect() } else { k.asked.iter().copied().take(ONCE_MOST).collect() };
            (k.face.clone(), k.maker.clone(), codes)
        };
        // (a panic would leave the rest waiting on this thread for good)
        let made = std::panic::catch_unwind(|| small(maker.make(characters(&codes), &face.2))).unwrap_or_default();
        let mut s = state();
        if let Some(k) = s.kinds.iter_mut().find(|k| k.face == face) {
            k.put(&codes, made);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> esf::font::Font {
        let glyph = |c: char, w: u8| esf::font::Glyph { code: c as u16, width: w, rgba: vec![255; w as usize * 21 * 4] };
        esf::font::Font { id: 1, height: 21, glyphs: vec![glyph(' ', 4), glyph('?', 8), glyph('A', 10), glyph('H', 13), glyph('m', 14), glyph('\u{56fd}', 17)] }
    }

    fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
        pollster::block_on(adapter.request_device(&Default::default())).ok()
    }

    /// `s` drawn: each quad's width, and whether it is on the font's own atlas.
    fn drawn(ui: &mut Ui, at: usize, s: &str) -> Vec<(f32, bool)> {
        let from = ui.quads.len();
        ui.text(at, 0, 0, [1.0; 4], &vi::ui::wide(s));
        let own = ui.fonts[at].tex;
        ui.quads[from..].iter().map(|q| (q.pos[1][0] - q.pos[0][0], q.tex == own)).collect()
    }

    /// A letter the font lacks is clear in the widest letter's room, then its
    /// own; what the font has never asks for anything (the control), and a
    /// font no one follows (the control) stays as the game's.
    #[test]
    fn a_letter_comes_as_it_is_met() {
        let Some((device, queue)) = device() else { return };
        let mut ui = Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
        let f = font();
        let (plain, at) = (ui.add_font(&device, &queue, &f), ui.add_font(&device, &queue, &f));
        follow(&mut ui, at, &f);
        ui.begin((640, 448));
        let width = |ui: &Ui, at: usize, s: &str| ui.fonts[at].string_width(&vi::ui::wide(s));
        let textures = ui.texture_count();
        assert_eq!(drawn(&mut ui, at, "A \u{56fd}"), drawn(&mut ui, plain, "A \u{56fd}"));
        assert!(ui.fonts[at].wanted().is_empty(), "the font's own letters: nothing asked");
        assert_eq!((width(&ui, plain, "A\u{d55c}A"), width(&ui, at, "A\u{d55c}A")), (11 + 9 + 11, 11 + 18 + 11));
        assert_eq!((width(&ui, plain, "\u{142}"), width(&ui, at, "\u{142}")), (9, 15));
        assert_eq!(drawn(&mut ui, at, "\u{d55c}"), [], "clear until it is here");
        assert_eq!(ui.fonts[at].wanted(), [0x142, 0xd55c]);
        assert_eq!((ui.fonts[plain].wanted().len(), ui.texture_count()), (0, textures));
        // drawn off the frame: it comes within some frames
        let mut frames = 0;
        while drawn(&mut ui, at, "\u{d55c}").is_empty() && frames < 1000 {
            pump(&mut ui, at, &device, &queue);
            std::thread::sleep(std::time::Duration::from_millis(5));
            frames += 1;
        }
        if width(&ui, at, "\u{d55c}") == 9 {
            eprintln!("no Korean font here: skipped");
            return;
        }
        assert!(!drawn(&mut ui, at, "\u{d55c}")[0].1, "on a page of its own after {frames} frames");
        assert_eq!(ui.texture_count(), textures + 1);
        assert_eq!(drawn(&mut ui, at, "A"), [(10.0, true)], "the font's own still are");
        assert!(ui.fonts[at].wanted().is_empty());
        assert_eq!(drawn(&mut ui, plain, "\u{d55c}"), [(8.0, true)], "the font not followed");
    }

    /// What no font has is asked for once, then is the plain '?'; more than
    /// the pages hold wipes the oldest and no more memory is taken.
    #[test]
    fn letters_are_bounded() {
        let Some((device, queue)) = device() else { return };
        let mut ui = Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
        let at = ui.add_font(&device, &queue, &font());
        ui.fonts[at].ask_letters(HashSet::new());
        ui.begin((640, 448));
        let width = |ui: &Ui, c: u16| ui.fonts[at].string_width(&[c]);
        assert_eq!(width(&ui, 0x0378), 15);
        ui.fonts[at].wanted();
        ui.fonts[at].no_letters([0x0378]);
        assert_eq!((width(&ui, 0x0378), ui.fonts[at].wanted().len()), (9, 0));
        for c in 0xe000..0xe010 {
            assert_eq!(width(&ui, c), 9, "no one's letter");
        }
        assert!(ui.fonts[at].wanted().is_empty());
        let before = ui.texture_count();
        let codes: Vec<u16> = (0x4e00..0x4e00 + 6000).collect();
        for some in codes.chunks(FRAME_MOST) {
            let made: Vec<_> = some.iter().map(|&code| esf::font::Glyph { code, width: 16, rgba: vec![255; 16 * 21 * 4] }).collect();
            ui.add_letters(&device, &queue, at, &made);
        }
        assert_eq!(ui.texture_count(), before + 8);
        assert_eq!((width(&ui, codes[5999]), width(&ui, codes[0])), (17, 18), "the newest is there, the oldest to be asked for again");
        assert_eq!(ui.fonts[at].wanted(), [codes[0]]);
    }

    /// The disc's Han are Japanese: one shown in Chinese is drawn meanwhile
    /// and asked for, but not in another language (the control).
    #[test]
    fn chinese_asks_for_its_own_shapes() {
        let Some((device, queue)) = device() else { return };
        let asked = |code: &str| {
            let _l = lang::testing(code, "u\tA\tB\n");
            let mut ui = Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
            let at = ui.add_font(&device, &queue, &font());
            follow(&mut ui, at, &font());
            assert_eq!(ui.fonts[at].string_width(&[0x56fd, b'A' as u16]), 18 + 11);
            ui.fonts[at].wanted().len()
        };
        assert_eq!((asked("zh-CN"), asked("ja")), (1, 0));
    }

    /// Frames pumped until `done`, or so many that it never will be.
    fn until(mut frame: impl FnMut() -> bool) -> bool {
        (0..1000).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            frame()
        })
    }

    /// The letters of the client's own strings are on the layer before a
    /// string with one is drawn, and another layer has them from the first,
    /// nothing drawn again. The controls: a letter of the server's text alone
    /// is not there until it is met; in English nothing is begun.
    #[test]
    fn a_languages_menus_have_their_letters_early() {
        let Some((device, queue)) = device() else { return };
        let mut f = font();
        f.id = 77;
        let mut new = || {
            let mut ui = Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
            let at = ui.add_font(&device, &queue, &f);
            follow(&mut ui, at, &f);
            ui.begin((640, 448));
            (ui, at)
        };
        let begun = |of: u64| state().layers.iter().find(|l| l.of.0 == of).map(|l| l.early.len());
        let (ui, _) = new();
        assert_eq!(begun(ui.serial()), Some(0), "English");
        let _l = lang::testing("ko", &format!("u\tBank\t\u{c740}\u{d589}\ng\t{:016x}\t\u{b291}\n", lang::hash("a wolf")));
        let (mut ui, at) = new();
        assert_eq!(begun(ui.serial()), Some(2));
        assert!(until(|| {
            pump(&mut ui, at, &device, &queue);
            begun(ui.serial()) == Some(0)
        }));
        let own = |ui: &mut Ui, s: &str| drawn(ui, at, s).iter().map(|q| q.1).collect::<Vec<_>>();
        let first = own(&mut ui, "Bank");
        if first.is_empty() {
            // where no font has them they are asked for once, then the plain '?'
            pump(&mut ui, at, &device, &queue);
            if own(&mut ui, "Bank") == [true, true] {
                eprintln!("no Korean font here: skipped");
                return;
            }
        }
        assert_eq!(first, [false, false], "on their page at the first drawing");
        assert!(own(&mut ui, "a wolf").is_empty(), "the control: the server's, on its way");
        let (mut again, _) = new();
        pump(&mut again, at, &device, &queue);
        assert_eq!(own(&mut again, "Bank"), [false, false], "drawn once for every layer");
    }

    /// A creature's name over its head is in the language once every letter of
    /// it is there, its English until then. The controls: a player of that
    /// name, English (nothing asked), and a name with a letter of no font.
    #[test]
    fn a_plate_waits_for_its_letters() {
        let Some((device, queue)) = device() else { return };
        let mut f = font();
        f.id = 78;
        let text = || {
            let mut t = Text::new(&device, &queue, render::TARGET_FORMAT, render::DEPTH_FORMAT, &f);
            follow_plates(&mut t, &f);
            t
        };
        let creature = |name: &str, p256: u8| net::entity::Creature { name: name.into(), p256, ..Default::default() };
        let plate = |c: &net::entity::Creature| crate::play::Plate {
            at: [0.0; 3],
            color: [1.0; 4],
            name: c.name.clone(),
            shown: match crate::language::creature(c) {
                std::borrow::Cow::Owned(s) => Some(s),
                _ => None,
            },
            tag: None,
            mark: None,
            debuffs: Vec::new(),
            over: None,
            title: None,
        };
        let entries = format!("g\t{:016x}\t\u{b291}\u{b300}\ng\t{:016x}\t\u{0378}\n", lang::hash("AmH"), lang::hash("mA"));
        {
            let mut t = text();
            assert_eq!((t.ready("AmH"), t.ready("\u{b291}"), t.wanted().len()), (true, false, 0), "English: nothing asked");
            t.add_letters(&device, &queue, &[esf::font::Glyph { code: 0xb291, width: 4, rgba: vec![255; 4 * 21 * 4] }]);
            assert!(!t.ready("\u{b291}"));
        }
        let _l = lang::testing("ko", &entries);
        let (wolf, player, odd) = (creature("AmH", 1), creature("AmH", 2), creature("mA", 0));
        let mut t = text();
        let mut now = |t: &mut Text| {
            pump_plates(t, &device, &queue);
            let mut p = [plate(&wolf), plate(&player), plate(&odd)];
            crate::play::in_language(&mut p, t);
            p.map(|p| p.name)
        };
        assert_eq!(now(&mut t), ["AmH", "AmH", "mA"], "the English, whole");
        if !until(|| now(&mut t)[0] != "AmH") {
            eprintln!("no Korean font here: skipped");
            return;
        }
        assert_eq!(now(&mut t), ["\u{b291}\u{b300}", "AmH", "mA"]);
        assert!(t.width("\u{b291}\u{b300}") > 24);
        assert!(until(|| {
            now(&mut t);
            t.wanted().is_empty()
        }), "what no font has is not asked for again and again");
    }
}
