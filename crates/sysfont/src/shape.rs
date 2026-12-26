//! From a face's drawing, `SS` times the size, to a glyph of the game's.

use esf::font::{Font, Glyph};

/// How many times the size a face is asked for: strokes are smeared, and set
/// on the pixels, in this fraction of one.
pub const SS: usize = 4;

/// How much of a pixel inked leaves it clear, and how much makes it white: the
/// disc's have no edges between, and a wide range looks soft beside them.
const CLEAR: f32 = 0.3;
const FULL: f32 = 0.65;

/// A character as a face draws it, `SS` times the size.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    /// The first column's place from the pen, the first row's from the
    /// baseline (down).
    pub left: i32,
    pub top: i32,
    pub w: usize,
    pub h: usize,
    /// `w` x `h`, 255 inked.
    pub ink: Vec<u8>,
    pub advance: f32,
}

impl Shape {
    fn on(&self, x: usize, y: usize) -> bool {
        self.ink[y * self.w + x] >= 128
    }

    /// The inked rows, from the baseline.
    fn rows(&self) -> Option<(i32, i32)> {
        let mut rows = (0..self.h).filter(|&y| (0..self.w).any(|x| self.on(x, y)));
        let a = rows.next()?;
        Some((self.top + a as i32, self.top + rows.next_back().unwrap_or(a) as i32 + 1))
    }

    /// How wide its strokes are: the middle one of every row's first run.
    fn stem(&self) -> Option<usize> {
        let mut runs: Vec<usize> = (0..self.h)
            .filter_map(|y| {
                let a = (0..self.w).find(|&x| self.on(x, y))?;
                Some((a..self.w).take_while(|&x| self.on(x, y)).count())
            })
            .collect();
        runs.sort_unstable();
        runs.get(runs.len() / 2).copied()
    }

    /// The clear width between its strokes, along the rows: a quarter of the
    /// gaps are narrower. None with one stroke.
    fn gap(&self) -> Option<usize> {
        let mut gaps = Vec::new();
        for y in 0..self.h {
            let mut last = None;
            for x in (0..self.w).filter(|&x| self.on(x, y)) {
                if let Some(l) = last.replace(x).filter(|l| l + 1 < x) {
                    gaps.push(x - l - 1);
                }
            }
        }
        gaps.sort_unstable();
        gaps.get(gaps.len() / 4).copied()
    }
}

/// A font on the device.
pub trait Face {
    /// Each of `chars` at `em` pixels, none for one it lacks.
    fn draw(&mut self, chars: &[char], em: f32) -> Vec<Option<Shape>>;
}

/// Which measure a character is fitted to: a letter's capitals, or the square
/// the East Asian ones fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Letter,
    Square,
}

impl Style {
    pub fn of(c: char) -> Style {
        match c as u32 {
            0x1100..=0x11ff | 0x2e80..=0xa4cf | 0xa960..=0xa97f | 0xac00..=0xd7ff | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xffef => Style::Square,
            _ => Style::Letter,
        }
    }
}

/// The disc's font, measured.
#[derive(Clone, Debug)]
pub struct Metrics {
    pub height: usize,
    /// The row under the capitals.
    pub baseline: i32,
    /// The capitals' rows.
    pub cap: i32,
    /// The square characters' em, and twice their middle row.
    pub em: i32,
    pub middle2: i32,
    space: u8,
    /// How bright the texel round every stroke is, where the font has one:
    /// the name plates' "Arial" is white with a grey edge (`edged`), ArialUI
    /// white alone.
    pub edge: Option<u8>,
}

/// The edge of `g`'s strokes: its opaque texels that are not white.
fn edge_of(g: &Glyph) -> Option<u8> {
    let (mut white, mut grey) = (false, None);
    for p in g.rgba.chunks(4).filter(|p| p[3] != 0) {
        if p[0] == 255 { white = true } else { grey = Some(p[0]) }
    }
    grey.filter(|_| white)
}

impl Metrics {
    pub fn of(f: &Font) -> Metrics {
        let h = f.height as i32;
        let edge = f.glyph('H' as u16).and_then(edge_of);
        // (the strokes alone, their edge left out)
        let stroke = |p: &[u8]| p[3] != 0 && (edge.is_none() || p[0] == 255);
        let rows = |c: char| {
            let g = f.glyph(c as u32 as u16)?;
            let w = g.width as usize;
            let mut on = (0..f.height as usize).filter(|&y| g.rgba.get(y * w * 4..(y + 1) * w * 4).is_some_and(|r| r.chunks(4).any(stroke)));
            let a = on.next()?;
            Some((a as i32, on.next_back().unwrap_or(a) as i32 + 1))
        };
        // without an H, ArialUI's own: rows 6 to 16 of 21
        let (a, baseline) = rows('H').unwrap_or((h * 6 / 21, h * 17 / 21));
        let cap = (baseline - a).max(1);
        let em = f.glyph('国' as u32 as u16).map_or(cap * 16 / 11, |g| g.width as i32 - 1).clamp(cap, (h * 2).max(cap));
        let middle2 = rows('国').map_or(2 * baseline - cap * 12 / 11, |(a, b)| a + b);
        let space = f.glyph(' ' as u16).map_or((em / 4) as u8, |g| g.width);
        Metrics { height: h as usize, baseline, cap, em, middle2, space, edge }
    }
}

/// A space of some kind: nothing drawn, as wide as it is.
pub fn blank(c: char, m: &Metrics) -> Option<Glyph> {
    let width = match c {
        '\u{2009}' | '\u{200a}' | '\u{202f}' => (m.space / 2).max(1),
        '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' => 0,
        '\u{3000}' => (m.em + 1).min(255) as u8,
        c if c.is_whitespace() => m.space,
        _ => return None,
    };
    Some(Glyph { code: c as u32 as u16, width, rgba: vec![0; width as usize * m.height * 4] })
}

/// Draws those of `left` that `face` has, and takes them out of it.
pub fn make(face: &mut dyn Face, m: &Metrics, style: Style, left: &mut Vec<char>, out: &mut Vec<Glyph>) {
    let ss = SS as f32;
    let one = |face: &mut dyn Face, chars: &[char], em: f32| face.draw(chars, em).into_iter().flatten().next();
    let mut em = m.em as f32 * ss;
    // the baseline, in small rows
    let mut base = m.baseline * SS as i32;
    let stem = match style {
        Style::Letter => {
            // the face's capitals as tall as the disc's
            if let Some((a, b)) = one(face, &['H'], em * 4.0).and_then(|s| s.rows()) {
                em = (em * 4.0 * m.cap as f32 * ss / (b - a) as f32).clamp(em * 0.5, em * 2.0);
            }
            one(face, &['l'], em)
        }
        Style::Square => {
            // their middle where the disc's is
            if let Some((a, b)) = one(face, &['国', '한', '國'], em).and_then(|s| s.rows()) {
                base = (m.middle2 * SS as i32 - (a + b)).div_euclid(2);
            }
            one(face, &['十', 'ㅣ', '이'], em)
        }
    };
    // two pixels across, as the disc's strokes are
    let smear = (2 * SS).saturating_sub(stem.and_then(|s| s.stem()).unwrap_or(SS)).min(SS);
    let drawn = face.draw(left, em);
    let mut drawn = drawn.into_iter();
    left.retain(|&c| match drawn.next().flatten() {
        Some(s) => {
            out.push(glyph(c, &s, m, base, smear, style));
            false
        }
        None => true,
    });
}

/// `s` on the game's pixels: smeared, then set where its strokes fall most
/// squarely on them, within a quarter of one.
fn glyph(c: char, s: &Shape, m: &Metrics, base: i32, smear: usize, style: Style) -> Glyph {
    let ssi = SS as i32;
    // where a square's strokes stand close they are smeared less, to leave a pixel between
    let smear = match style {
        Style::Letter => smear,
        Style::Square => s.gap().map_or(smear, |g| g.saturating_sub(SS).clamp(smear / 2, smear)),
    };
    let w = s.w + smear;
    let mut ink = vec![0u8; w * s.h];
    for y in 0..s.h {
        for x in 0..w {
            let from = x.saturating_sub(smear);
            ink[y * w + x] = s.ink[y * s.w..][from..(x + 1).min(s.w)].iter().copied().max().unwrap_or(0);
        }
    }
    // the pen on column 1; past the left edge, moved in
    // (an edged font's: half a column left of that, with a column of its edge
    // at either side and no more room than its advance: "E" is 13 of Arial's
    // 13.0, its white from column 2)
    let edged = m.edge.is_some();
    let left = if edged { (s.left + ssi / 2).max(ssi) } else { (s.left + ssi).max(0) };
    let mut width = if edged { (s.advance / SS as f32 + 0.2).round() as i32 } else { (s.advance / SS as f32).round() as i32 + 1 };
    let right = (left + w as i32 + ssi / 2).div_euclid(ssi) + edged as i32;
    width = width.max(right).clamp(1, 255);
    let mut best = (0u64, Vec::new(), 0, 0);
    // a letter stands on the baseline; a dash or a dot need not
    let ys: &[i32] = if style == Style::Letter && c.is_alphanumeric() { &[0] } else { &[0, -1, 1, 2] };
    for &dy in ys {
        for dx in [0, -1, 1] {
            let mut px = vec![0u32; width as usize * m.height];
            for y in 0..s.h {
                let py = (base + s.top + dy + y as i32).div_euclid(ssi);
                if py < 0 || py >= m.height as i32 {
                    continue;
                }
                for x in 0..w {
                    let sx = left + dx + x as i32;
                    let i = sx.div_euclid(ssi);
                    if i >= 0 && i < width {
                        px[(py * width + i) as usize] += ink[y * w + x] as u32;
                    }
                }
            }
            let score = px.iter().map(|&v| v as u64 * v as u64).sum::<u64>();
            if best.1.is_empty() || score > best.0 {
                best = (score, px, dx, dy);
            }
        }
    }
    let full = (SS * SS * 255) as f32;
    let whole = |v: u32| ((v as f32 / full - CLEAR) / (FULL - CLEAR)).clamp(0.0, 1.0);
    let mut rgba = vec![0u8; best.1.len() * 4];
    if let Some(edge) = m.edge {
        let round = edge_round(&ink, w, [left + best.2, base + s.top + best.3], width as usize, m.height);
        for ((p, &v), &e) in rgba.chunks_mut(4).zip(&best.1).zip(&round) {
            let (white, there) = (whole(v), whole(e));
            if there > 0.0 {
                let l = (edge as f32 + (255.0 - edge as f32) * white) as u8;
                p.copy_from_slice(&[l, l, l, (there * 255.0) as u8]);
            }
        }
        return Glyph { code: c as u32 as u16, width: width as u8, rgba };
    }
    for (p, &v) in rgba.chunks_mut(4).zip(&best.1) {
        let a = (whole(v) * 255.0) as u8;
        if a != 0 {
            p.copy_from_slice(&[255, 255, 255, a]);
        }
    }
    Glyph { code: c as u32 as u16, width: width as u8, rgba }
}

/// How much of each pixel is within a pixel of a stroke: `ink`, `w` small
/// columns wide, its corner at `at` in small ones, made a pixel wider all
/// round and summed as the strokes are.
fn edge_round(ink: &[u8], w: usize, at: [i32; 2], width: usize, height: usize) -> Vec<u32> {
    let r = SS as i32;
    // how far out the ring reaches on the rows from its middle
    let reach: Vec<(i32, i32)> = (-r..=r).map(|y| (y, ((r * r - y * y) as f32).sqrt().round() as i32)).collect();
    let (fw, fh) = ((width * SS) as i32, (height * SS) as i32);
    let mut near = vec![0u8; (fw * fh) as usize];
    for (i, _) in ink.iter().enumerate().filter(|(_, v)| **v >= 128) {
        let (x, y) = (at[0] + (i % w) as i32, at[1] + (i / w) as i32);
        for &(dy, dx) in &reach {
            let (a, b) = ((x - dx).max(0), (x + dx + 1).min(fw));
            if (0..fh).contains(&(y + dy)) && a < b {
                let row = ((y + dy) * fw) as usize;
                near[row + a as usize..row + b as usize].fill(255);
            }
        }
    }
    let mut out = vec![0; width * height];
    for (i, &v) in near.iter().enumerate() {
        out[i / fw as usize / SS * width + i % fw as usize / SS] += v as u32;
    }
    out
}
