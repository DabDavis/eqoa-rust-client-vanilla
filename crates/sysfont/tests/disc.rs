//! Made letters against the disc's own: `EQOA_ISO`'s ArialUI, and whatever
//! fonts the machine has. Without either a test says so and passes.

use esf::font::{Font, Glyph};

fn disc() -> Option<Font> {
    file("ARIALUI.CSF")
}

fn file(name: &str) -> Option<Font> {
    let path = std::env::var_os("EQOA_ISO")?;
    let c = esf::Container::open(iso::Iso::open(path).ok()?.read(name).ok()?).ok()?;
    (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(&c, i))
}

/// The disc's (and whether it is), or one like it: 21 high with a space, an H
/// and a 国's box.
fn font() -> (Font, bool) {
    if let Some(f) = disc() {
        return (f, true);
    }
    eprintln!("no disc (EQOA_ISO): a stand-in font");
    let glyph = |c: char, w: usize, xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
        let mut rgba = vec![0; w * 21 * 4];
        for y in ys {
            for x in xs.clone() {
                rgba[(y * w + x) * 4..][..4].fill(255);
            }
        }
        Glyph { code: c as u32 as u16, width: w as u8, rgba }
    };
    (Font { id: 0, height: 21, glyphs: vec![glyph(' ', 4, 0..0, 0..0), glyph('H', 13, 2..11, 6..17), glyph('国', 17, 1..16, 4..18)] }, false)
}

/// `f` with only what it is measured by, so the rest is made.
fn bare(f: &Font) -> Font {
    let mut f = f.clone();
    f.glyphs.retain(|g| ['H', '国', ' '].iter().any(|&c| c as u32 == g.code as u32));
    f
}

/// (first row, row past the last, first column, column past the last) inked.
fn ink(f: &Font, g: &Glyph) -> (usize, usize, usize, usize) {
    let w = g.width as usize;
    let on: Vec<(usize, usize)> = (0..w * f.height as usize).filter(|&i| g.rgba[i * 4 + 3] >= 128).map(|i| (i / w, i % w)).collect();
    let (ys, xs) = (on.iter().map(|p| p.0), on.iter().map(|p| p.1));
    (ys.clone().min().unwrap_or(0), ys.max().map_or(0, |v| v + 1), xs.clone().min().unwrap_or(0), xs.max().map_or(0, |v| v + 1))
}

/// What is made for `chars`, or none (said) where the machine has no font.
fn made(f: &Font, chars: &str, lang: &str) -> Option<Vec<Glyph>> {
    let m = sysfont::missing(f, chars.chars(), lang);
    if !m.not_found.is_empty() {
        eprintln!("{lang}: no font here for {:?}: skipped", m.not_found);
        return None;
    }
    for g in &m.glyphs {
        assert_eq!(g.rgba.len(), g.width as usize * f.height as usize * 4);
        assert!(g.rgba.chunks(4).all(|p| p == [0; 4] || (p[..3] == [255; 3] && p[3] != 0)), "{:x}", g.code);
    }
    Some(m.glyphs)
}

#[test]
fn only_what_the_font_lacks() {
    let (f, _) = font();
    let m = sysfont::missing(&f, "H H\n国".chars(), "ja");
    assert!(m.glyphs.is_empty() && m.not_found.is_empty());
    // no code for it in the game's fonts
    assert_eq!(sysfont::missing(&f, ['😀'], "en").not_found, ['😀']);
    // spaces need no font
    let m = sysfont::missing(&f, "\u{202f}\u{2009}".chars(), "fr");
    assert!(m.not_found.is_empty() && m.glyphs.len() == 2 && m.glyphs.iter().all(|g| g.width > 0));
}

#[test]
fn letters_stand_on_the_baseline() {
    let f = bare(&font().0);
    let Some(v) = made(&f, "EŒЖДxg", "ru") else { return };
    for g in v {
        let (a, b, ..) = ink(&f, &g);
        match char::from_u32(g.code as u32).unwrap() {
            'E' | 'Ж' => assert_eq!((a, b), (6, 17), "{:x}", g.code),
            'Œ' => assert!(a.abs_diff(6) <= 1 && b.abs_diff(17) <= 1, "{a} {b}"),
            'x' => assert!((8..=9).contains(&a) && b == 17, "{a} {b}"),
            'g' => assert!((20..=21).contains(&b), "{b}"),
            _ => {}
        }
    }
}

#[test]
fn squares_fill_the_discs_square() {
    let f = bare(&font().0);
    for (lang, s) in [("ja", "設定語"), ("ko", "설정한"), ("zh-CN", "设认语")] {
        let Some(v) = made(&f, s, lang) else { continue };
        for g in v {
            let (a, b, l, r) = ink(&f, &g);
            assert!((2..=5).contains(&a) && (17..=19).contains(&b) && r - l >= 11 && r <= 18, "{lang} {:x}: {a} {b} {l} {r}", g.code);
        }
    }
}

/// Made letters are as heavy as the disc's, within a quarter.
#[test]
fn as_heavy_as_the_discs() {
    let (f, true) = font() else { return };
    let weight = |g: &Glyph| g.rgba.chunks(4).map(|p| p[3] as f64 / 255.0).sum::<f64>();
    for (lang, s) in [("ru", "ABEKMabdehnoruжшюя"), ("ja", "設定日本語魔法戦士"), ("zh-CN", "取消力量生命")] {
        let Some(v) = made(&bare(&f), s, lang) else { continue };
        let (ours, theirs) = v.iter().fold((0.0, 0.0), |t, g| (t.0 + weight(g), t.1 + weight(f.glyph(g.code).unwrap())));
        eprintln!("{lang}: {:.2} of the disc's ink", ours / theirs);
        assert!((0.75..=1.25).contains(&(ours / theirs)), "{lang} {ours} {theirs}");
    }
}

/// Chinese is drawn in one set of shapes, the disc's Han replaced where they
/// are; every other language's, and all but Han, stay the disc's.
#[test]
fn chinese_in_one_set_of_shapes() {
    let (mut f, _) = font();
    if f.glyph('消' as u16).is_none() {
        // the stand-in's: a box for each
        let of = f.glyph('国' as u16).unwrap().clone();
        f.glyphs.extend("消取カ0é".encode_utf16().map(|code| Glyph { code, ..of.clone() }));
    }
    let same = |a: &Font, b: &Font, c: char| {
        let (a, b) = (a.glyph(c as u16).unwrap(), b.glyph(c as u16).unwrap());
        a.width == b.width && a.rgba == b.rgba
    };
    let asked = "取消 设置 Hカ0é국";
    for lang in ["ja", "ko", "ru", "zh-CN", "zh"] {
        let mut g = f.clone();
        let lost = sysfont::fill(&mut g, asked.chars(), lang);
        let codes: std::collections::HashSet<u16> = g.glyphs.iter().map(|g| g.code).collect();
        assert_eq!(codes.len(), g.glyphs.len(), "{lang}: a code twice");
        // the disc's keep their places, and what is not asked for its glyph
        for (a, b) in f.glyphs.iter().zip(&g.glyphs) {
            assert_eq!(a.code, b.code);
            let redrawn = lang.starts_with("zh") && "取消置".encode_utf16().any(|c| c == a.code);
            assert!(redrawn || (a.width == b.width && a.rgba == b.rgba), "{lang}: {:x} changed", a.code);
        }
        assert!(!lost.iter().any(|&c| f.glyph(c as u16).is_some()), "{lang}: {lost:?} is on the disc");
        if !lang.starts_with("zh") {
            assert!(same(&f, &g, '消'), "{lang}");
        } else if lost.contains(&'设') {
            eprintln!("{lang}: no Chinese font here: skipped");
        } else {
            assert!(!same(&f, &g, '消') && !same(&f, &g, '取'), "{lang}: the disc's kept");
        }
    }
}

/// A Chinese pack's worth of what the font lacks, timed.
#[test]
fn a_whole_pack() {
    let (f, _) = font();
    let have: std::collections::HashSet<u16> = f.glyphs.iter().map(|g| g.code).collect();
    let s: Vec<char> = (0x4e00u16..0x9fa0).filter(|c| !have.contains(c)).step_by(7).take(1500).filter_map(|c| char::from_u32(c as u32)).collect();
    let t = std::time::Instant::now();
    let m = sysfont::missing(&f, s.iter().copied(), "zh-CN");
    eprintln!("{} made, {} not found, in {:?}", m.glyphs.len(), m.not_found.len(), t.elapsed());
    assert_eq!(m.glyphs.len() + m.not_found.len(), s.len());
}

/// Polish and Turkish are the disc's letters with the disc's accents: below
/// its accent "ć" is "c" texel for texel, no two letters are alike, and the
/// one a face still draws (the control) is not the disc's "l".
#[test]
fn accents_go_on_the_discs_own_letters() {
    let (f, true) = font() else { return };
    let all = "\u{107}\u{144}\u{15b}\u{17a}\u{17c}\u{105}\u{119}\u{142}\u{106}\u{143}\u{15a}\u{179}\u{17b}\u{104}\u{118}\u{141}\u{11f}\u{11e}\u{131}\u{130}\u{15f}\u{15e}";
    let Some(v) = made(&f, all, "pl") else { return };
    assert_eq!(v.len(), 22);
    for (i, a) in v.iter().enumerate() {
        assert!(v[..i].iter().all(|b| a.rgba != b.rgba), "{:x} is like another", a.code);
    }
    // the inked rows of the letter alone, columns from its first
    let rows = |g: &Glyph, from: usize, to: usize| {
        let w = g.width as usize;
        let on: Vec<(usize, usize)> = (from..to).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| g.rgba[(y * w + x) * 4 + 3] != 0).collect();
        let left = on.iter().map(|p| p.0).min().unwrap_or(0);
        on.into_iter().map(|(x, y)| (x - left, y)).collect::<Vec<_>>()
    };
    let of = |c: char| v.iter().find(|g| g.code == c as u16).unwrap();
    for (c, base) in [('\u{107}', 'c'), ('\u{144}', 'n'), ('\u{17a}', 'z'), ('\u{17c}', 'z'), ('\u{119}', 'e'), ('\u{15f}', 's'), ('\u{11f}', 'g'), ('\u{179}', 'Z'), ('\u{130}', 'I'), ('\u{118}', 'E')] {
        let b = f.glyph(base as u16).unwrap();
        let (top, ..) = ink(&f, b);
        assert_eq!(rows(of(c), top, 17), rows(b, top, 17), "{c}");
        assert_ne!(rows(of(c), 0, 21), rows(b, 0, 21), "{c}");
    }
    assert_ne!(rows(of('\u{142}'), 6, 17), rows(f.glyph('l' as u16).unwrap(), 6, 17));
}

/// The name plates' font is white with a grey texel round every stroke, and so
/// are the letters made for it: as tall as the disc's on its baseline, about
/// as much white and as much grey, no white at a glyph's sides. The controls:
/// ArialUI's have no grey, and a bare font without the edge gives none.
#[test]
fn the_plates_letters_have_their_edge() {
    let Some(f) = file("ARIAL.CSF") else { return };
    let mut b = f.clone();
    b.glyphs.retain(|g| matches!(g.code, 0x48 | 0x20));
    let count = |g: &Glyph| g.rgba.chunks(4).filter(|p| p[3] >= 128).fold((0, 0), |(w, e), p| if p[0] >= 192 { (w + 1, e) } else { (w, e + 1) });
    let white = |g: &Glyph| {
        let w = g.width as usize;
        let on: Vec<(usize, usize)> = (0..w * f.height as usize).filter(|&i| g.rgba[i * 4 + 3] != 0 && g.rgba[i * 4] >= 192).map(|i| (i / w, i % w)).collect();
        (on.iter().map(|p| p.0).min().unwrap(), on.iter().map(|p| p.0).max().unwrap() + 1, on.iter().map(|p| p.1).min().unwrap(), w - 1 - on.iter().map(|p| p.1).max().unwrap())
    };
    let m = sysfont::missing(&b, "ELTFabdemnosu".chars(), "ru");
    if !m.not_found.is_empty() {
        eprintln!("no font here: skipped");
        return;
    }
    let (mut ours, mut theirs) = ((0, 0), (0, 0));
    for g in &m.glyphs {
        let d = f.glyph(g.code).unwrap();
        let c = char::from_u32(g.code as u32).unwrap();
        assert!(g.width.abs_diff(d.width) <= 1, "{c}: {} wide, the disc's {}", g.width, d.width);
        let ((a, b, l, r), (da, db, ..)) = (white(g), white(d));
        assert!(a.abs_diff(da) <= 1 && b.abs_diff(db) <= 1 && l >= 1 && r >= 1, "{c}: {:?}, the disc's {:?}", white(g), white(d));
        let (x, y) = (count(g), count(d));
        (ours, theirs) = ((ours.0 + x.0, ours.1 + x.1), (theirs.0 + y.0, theirs.1 + y.1));
    }
    eprintln!("white and grey: {ours:?}, the disc's {theirs:?}");
    let near = |a: i32, b: i32| (a - b).abs() * 4 <= b;
    assert!(near(ours.0, theirs.0) && near(ours.1, theirs.1), "{ours:?} {theirs:?}");
    // every other alphabet's, and its accents, inside the glyph
    for (lang, s) in [("pl", "\u{105}\u{107}\u{119}\u{142}\u{15b}\u{17b}"), ("tr", "\u{130}\u{131}\u{11f}\u{15e}"), ("ru", "\u{416}\u{434}\u{449}"), ("ja", "\u{72fc}\u{304b}"), ("ko", "\u{b291}"), ("zh-CN", "\u{9f99}")] {
        let m = sysfont::missing(&f, s.chars(), lang);
        for g in &m.glyphs {
            let (w, e) = count(g);
            let (_, _, l, r) = white(g);
            assert!(w > 5 && e > 5 && l >= 1 && r >= 1, "{lang} {:x}: {w} white, {e} grey, {l} {r}", g.code);
        }
    }
    let Some(ui) = disc() else { return };
    let grey = |f: &Font| sysfont::missing(f, "\u{449}\u{b291}".chars(), "ko").glyphs.iter().any(|g| g.rgba.chunks(4).any(|p| p[3] != 0 && p[0] != 255));
    assert!(grey(&f) && !grey(&bare(&ui)));
}
