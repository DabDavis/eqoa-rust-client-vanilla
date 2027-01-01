//! Letters the disc's font lacks, drawn from fonts already on the player's
//! device: its font files (`native`), or the browser's own through a canvas
//! (`browser`). No font is shipped or downloaded.
//!
//! "ArialUI" is 21 high with its baseline under row 16, white or clear and
//! nothing between: capitals 11 rows, Han 14 or so in an em of 16. Its
//! strokes are one texel, smeared one to the right (two across, one up and
//! down), and a glyph's width is its advance and one, its pen on column 1.
//! What is made here is measured from the disc's font and drawn the same way
//! (`Metrics`, `shape`), except that an edge may be part clear.
//!
//! The name plates' "Arial" is 24 high, Arial itself at 14 rows a capital,
//! white with a grey texel all round every stroke: its made ones have that
//! edge too (`Metrics::edge`), and its accents are the face's own, which are
//! the disc's (`parts` is ArialUI's).

#[cfg(target_os = "android")]
#[macro_use]
extern crate locals;

mod parts;
mod shape;

#[cfg(target_arch = "wasm32")]
#[path = "browser.rs"]
mod source;
#[cfg(not(target_arch = "wasm32"))]
#[path = "native.rs"]
mod source;

#[cfg(not(target_arch = "wasm32"))]
pub use source::{Files, keep_files};

use esf::font::{Font, Glyph};
use shape::{Metrics, Style};
use std::collections::{HashMap, HashSet};

/// What `missing` made, and what no font on the device has.
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub glyphs: Vec<Glyph>,
    pub not_found: Vec<char>,
}

/// Glyphs for those of `chars` that `font` lacks, in its height, baseline and
/// pixels, to go on the end of `Font::glyphs`. `lang` ("ja", "ko", "zh-CN",
/// "ru", ...) picks the face: Han characters are drawn differently in each.
/// A character past U+FFFF has no code in the game's fonts: not found.
pub fn missing(font: &Font, chars: impl IntoIterator<Item = char>, lang: &str) -> Made {
    let have = codes(font);
    draw(font, chars.into_iter().filter(|&c| !u16::try_from(c as u32).is_ok_and(|c| have.contains(&c))), lang)
}

fn codes(font: &Font) -> HashSet<u16> {
    font.glyphs.iter().map(|g| g.code).collect()
}

/// A Han character: the disc's have their Japanese shapes.
fn han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff)
}

/// A font's measures without the font: what letters are made to later, one
/// met here and there (`make`).
#[derive(Clone, Debug)]
pub struct Maker(Option<Measured>);

/// A font's measures, and the letters its own make up (`parts`).
#[derive(Clone, Debug)]
struct Measured {
    m: Metrics,
    parts: std::sync::Arc<HashMap<char, Glyph>>,
}

impl Maker {
    pub fn of(font: &Font) -> Maker {
        Maker((1..=256).contains(&font.height).then(|| {
            let m = Metrics::of(font);
            let parts = std::sync::Arc::new(if m.edge.is_some() { HashMap::new() } else { parts::of(font, m.baseline) });
            Measured { m, parts }
        }))
    }

    /// Glyphs for `chars` in the font's height, baseline and pixels. The
    /// device's fonts are read here: some tens of milliseconds, so not in a
    /// frame.
    pub fn make(&self, chars: impl IntoIterator<Item = char>, lang: &str) -> Made {
        draw_with(self.0.as_ref(), chars.into_iter(), lang)
    }
}

/// Whether `c` fills a square: of thousands, not of an alphabet's few.
pub fn fills_a_square(c: char) -> bool {
    Style::of(c) == Style::Square
}

/// Whether a Chinese line is to have `c` drawn anew where a font of the
/// game's has it (`fill`).
pub fn chinese_redraws(c: char, lang: &str) -> bool {
    lang.get(..2).is_some_and(|l| l.eq_ignore_ascii_case("zh")) && han(c)
}

/// Glyphs for `chars`, whether `font` has them or not.
fn draw(font: &Font, chars: impl Iterator<Item = char>, lang: &str) -> Made {
    draw_with(Maker::of(font).0.as_ref(), chars, lang)
}

fn draw_with(m: Option<&Measured>, chars: impl Iterator<Item = char>, lang: &str) -> Made {
    let mut made = Made::default();
    let mut want: Vec<char> = chars.filter(|c| !c.is_control()).collect();
    want.sort_unstable();
    want.dedup();
    let Some(Measured { m, parts }) = m else {
        made.not_found = want;
        return made;
    };
    want.retain(|&c| match parts.get(&c).filter(|_| !parts::is_tailed(c)) {
        Some(g) => {
            made.glyphs.push(g.clone());
            false
        }
        None => true,
    });
    // spaces need no face: French's narrow no-break one is in few
    want.retain(|&c| match shape::blank(c, m) {
        Some(g) => {
            made.glyphs.push(g);
            false
        }
        None => true,
    });
    want.retain(|&c| {
        let ok = c as u32 <= 0xffff;
        if !ok {
            made.not_found.push(c);
        }
        ok
    });
    for style in [Style::Letter, Style::Square] {
        let (mut left, rest) = want.iter().partition(|&&c| Style::of(c) == style);
        want = rest;
        if !left.is_empty() {
            source::each_face(lang, style, |face| {
                shape::make(face, m, style, &mut left, &mut made.glyphs);
                left.is_empty()
            });
        }
        made.not_found.append(&mut left);
    }
    for g in &mut made.glyphs {
        let c = char::from_u32(g.code as u32).filter(|&c| parts::is_tailed(c));
        if let Some(t) = c.and_then(|c| parts.get(&c)).and_then(|p| parts::tailed(p, g, m.baseline)) {
            *g = t;
        }
    }
    made.glyphs.sort_unstable_by_key(|g| g.code);
    made.not_found.sort_unstable();
    made
}

/// `missing`, put into `font`; what was not found. In Chinese ("zh...") the
/// Han characters of `chars` that the font has are drawn anew as well, in
/// their places, so a line is in one set of shapes: the disc's are Japanese.
/// One that no face has stays the disc's, and is not among the not found.
pub fn fill(font: &mut Font, chars: impl IntoIterator<Item = char>, lang: &str) -> Vec<char> {
    let have = codes(font);
    let had = |c: char| u16::try_from(c as u32).is_ok_and(|c| have.contains(&c));
    let mut made = draw(font, chars.into_iter().filter(|&c| !had(c) || chinese_redraws(c, lang)), lang);
    let mut new: HashMap<u16, Glyph> = made.glyphs.into_iter().map(|g| (g.code, g)).collect();
    for g in &mut font.glyphs {
        if let Some(n) = new.remove(&g.code) {
            *g = n;
        }
    }
    let mut rest: Vec<Glyph> = new.into_values().collect();
    rest.sort_unstable_by_key(|g| g.code);
    font.glyphs.append(&mut rest);
    made.not_found.retain(|&c| !had(c));
    made.not_found
}
