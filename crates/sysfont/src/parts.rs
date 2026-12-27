//! Polish's and Turkish's letters put together from the disc's own: its plain
//! letter, and the accent of another it has ("ó"'s over a "c"). At this size
//! a face's own accents come out a row or two high and blur together ("ź" and
//! "ż" looked alike), and its letters are a shade heavier than those
//! beside them.

use esf::font::{Font, Glyph};
use std::collections::HashMap;

/// What goes on a letter, and where the disc has it.
#[derive(Clone, Copy)]
enum Mark {
    /// what the second has above the first
    Above(char, char),
    /// what it has under the baseline
    Below(char),
    /// "i"'s dot, over a small letter or a capital
    Dot,
    /// the letter without its dot
    None,
}
use Mark::*;

const PARTS: &[(char, char, Mark)] = &[
    ('\u{107}', 'c', Above('o', '\u{f3}')),
    ('\u{144}', 'n', Above('o', '\u{f3}')),
    ('\u{15b}', 's', Above('o', '\u{f3}')),
    ('\u{17a}', 'z', Above('o', '\u{f3}')),
    ('\u{106}', 'C', Above('O', '\u{d3}')),
    ('\u{143}', 'N', Above('O', '\u{d3}')),
    ('\u{15a}', 'S', Above('O', '\u{d3}')),
    ('\u{179}', 'Z', Above('O', '\u{d3}')),
    ('\u{17c}', 'z', Dot),
    ('\u{17b}', 'Z', Dot),
    ('\u{130}', 'I', Dot),
    ('\u{131}', 'i', None),
    ('\u{11f}', 'g', Above('\u{438}', '\u{439}')),
    ('\u{11e}', 'G', Above('\u{418}', '\u{419}')),
    ('\u{15f}', 's', Below('\u{e7}')),
    ('\u{15e}', 'S', Below('\u{c7}')),
];

/// A letter whose tail no letter of the disc's has: a face's, under the
/// disc's plain one (`tailed`).
const TAILED: &[(char, char)] = &[('\u{105}', 'a'), ('\u{119}', 'e'), ('\u{104}', 'A'), ('\u{118}', 'E')];

/// An inked texel of a glyph: column, row, and its four bytes.
type Ink = Vec<(i32, i32, [u8; 4])>;

fn ink(g: &Glyph) -> Ink {
    let w = g.width as usize;
    g.rgba.chunks(4).enumerate().filter(|(_, p)| p[3] != 0).map(|(i, p)| ((i % w) as i32, (i / w) as i32, [p[0], p[1], p[2], p[3]])).collect()
}

/// The middle of its columns, twice.
fn middle2(v: &Ink) -> i32 {
    v.iter().map(|p| p.0).min().unwrap_or(0) + v.iter().map(|p| p.0).max().unwrap_or(0)
}

fn top(v: &Ink) -> i32 {
    v.iter().map(|p| p.1).min().unwrap_or(0)
}

/// `base` with `mark` on it, moved across and down.
fn put(code: char, base: &Glyph, plain: &Ink, mark: &Ink, across: i32, down: i32) -> Option<Glyph> {
    let (w, h) = (base.width as i32, (base.rgba.len() / 4) as i32 / (base.width as i32).max(1));
    // an accent wider than its letter moves the letter in
    let left = mark.iter().map(|p| p.0 + across).min().unwrap_or(0).min(0);
    let wide = mark.iter().map(|p| p.0 + across - left + 1).max().unwrap_or(0).max(w - left);
    let width = u8::try_from(wide).ok().filter(|&w| w > 0)?;
    let mut rgba = vec![0; wide as usize * h as usize * 4];
    let all = plain.iter().map(|&(x, y, c)| (x - left, y, c)).chain(mark.iter().map(|&(x, y, c)| (x + across - left, y + down, c)));
    for (x, y, c) in all {
        if !(0..h).contains(&y) {
            return Option::None;
        }
        rgba[((y * wide + x) * 4) as usize..][..4].copy_from_slice(&c);
    }
    Some(Glyph { code: code as u16, width, rgba })
}

/// Every one of them that `font` has the parts of and lacks itself.
pub fn of(font: &Font, baseline: i32) -> HashMap<char, Glyph> {
    let get = |c: char| font.glyph(c as u16).filter(|g| g.width > 0);
    let mut out = HashMap::new();
    for &(c, base, mark) in PARTS {
        let made = (|| {
            let g = get(base).filter(|_| get(c).is_none())?;
            let plain = ink(g);
            // "i": its dot, a clear row, its stem
            let i = ink(get('i')?);
            let stem = (top(&i)..).skip_while(|y| i.iter().any(|p| p.1 == *y)).nth(0)?;
            let dot: Ink = i.iter().copied().filter(|p| p.1 < stem).collect();
            match mark {
                Above(under, with) => {
                    let (under, with) = (ink(get(under)?), ink(get(with)?));
                    // the letter's own top may be a row off the other's
                    let accent: Ink = with.iter().copied().filter(|p| p.1 < top(&under)).collect();
                    let across = (middle2(&plain) - middle2(&under)).div_euclid(2);
                    (!accent.is_empty()).then(|| put(c, g, &plain, &accent, across, top(&plain) - top(&under)))?
                }
                Below(with) => {
                    let tail: Ink = ink(get(with)?).into_iter().filter(|p| p.1 >= baseline).collect();
                    let across = (middle2(&plain) - middle2(&ink(get(with)?))).div_euclid(2);
                    (!tail.is_empty()).then(|| put(c, g, &plain, &tail, across, 0))?
                }
                Dot => {
                    let across = (middle2(&plain) - middle2(&dot)).div_euclid(2);
                    // a clear row under it, as "i" has
                    let down = top(&plain) - 2 - dot.iter().map(|p| p.1).max()?;
                    put(c, g, &plain, &dot, across, down)
                }
                None => put(c, g, &plain.into_iter().filter(|p| p.1 > stem).collect(), &Vec::new(), 0, 0),
            }
        })();
        out.extend(made.map(|g| (c, g)));
    }
    // the plain ones, for the tails
    for &(c, base) in TAILED {
        if let (Some(g), Option::None) = (get(base), get(c)) {
            out.insert(c, g.clone());
        }
    }
    out
}

/// Whether `c` needs a face's tail.
pub fn is_tailed(c: char) -> bool {
    TAILED.iter().any(|t| t.0 == c)
}

/// The disc's plain letter with the tail a face's `made` has under the
/// baseline, their right edges together.
pub fn tailed(plain: &Glyph, made: &Glyph, baseline: i32) -> Option<Glyph> {
    let (p, m) = (ink(plain), ink(made));
    let tail: Ink = m.iter().copied().filter(|p| p.1 >= baseline).collect();
    let right = |v: &Ink| v.iter().filter(|p| p.1 < baseline).map(|p| p.0).max().unwrap_or(0);
    (!tail.is_empty()).then(|| put(char::from_u32(made.code as u32)?, plain, &p, &tail, right(&p) - right(&m), 0))?
}
