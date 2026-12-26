//! The browser's fonts: drawn on a canvas of our own and read back.

use crate::shape::{Face, SS, Shape, Style};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

const LETTERS: &str = r#"Arial, "Helvetica Neue", Helvetica, "Liberation Sans", Roboto, sans-serif"#;

/// The families for the square characters: the browser takes, character by
/// character, the first that has it.
fn families(lang: &str) -> &'static str {
    match lang.get(..2).unwrap_or("") {
        "ja" => r#""Yu Gothic Medium", "Yu Gothic", Meiryo, "Hiragino Sans", "Hiragino Kaku Gothic ProN", "Noto Sans CJK JP", "Noto Sans JP", "MS PGothic", sans-serif"#,
        "ko" => r#""Malgun Gothic", "Apple SD Gothic Neo", "Noto Sans CJK KR", "Noto Sans KR", NanumGothic, Gulim, sans-serif"#,
        _ => r#""Microsoft YaHei", "PingFang SC", "Hiragino Sans GB", "Noto Sans CJK SC", "Noto Sans SC", "WenQuanYi Micro Hei", SimSun, sans-serif"#,
    }
}

/// The browser's face for `lang`: one, which finds its own fallbacks.
pub fn each_face(lang: &str, style: Style, mut f: impl FnMut(&mut dyn Face) -> bool) {
    let family = match style {
        Style::Letter => format!("{LETTERS}, {}", families(lang)),
        Style::Square => families(lang).to_string(),
    };
    if let Some(mut c) = Canvas::new(lang, family) {
        if c.honest() {
            f(&mut c);
        }
    }
}

struct Canvas {
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    family: String,
}

/// Characters to a row of the canvas, and rows: at a glyph's size 2048 x 1792.
const ACROSS: usize = 16;
const DOWN: usize = 16;

/// A code no font has a letter for: how a browser shows one it lacks.
const NO_LETTER: char = '\u{378}';

impl Canvas {
    fn new(lang: &str, family: String) -> Option<Self> {
        let canvas: HtmlCanvasElement = web_sys::window()?.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
        // which form of a Han character a fallback font takes
        canvas.set_attribute("lang", lang).ok()?;
        let how = js_sys::Object::new();
        js_sys::Reflect::set(&how, &JsValue::from_str("willReadFrequently"), &JsValue::TRUE).ok()?;
        let ctx = canvas.get_context_with_context_options("2d", &how).ok()??.dyn_into().ok()?;
        Some(Canvas { canvas, ctx, family })
    }

    /// Whether what is read back is what was drawn: a browser guarding against
    /// fingerprinting may give white or noise instead.
    fn honest(&mut self) -> bool {
        let em = 100.0;
        let drawn = self.sheet(&[' ', 'H'], em).unwrap_or_default();
        let [Some(space), Some(h)] = &drawn[..] else { return false };
        let solid = h.ink.iter().filter(|&&a| a >= 128).count();
        space.ink.iter().all(|&a| a < 32) && h.h > 50 && h.h < 100 && h.w > 30 && h.w < 100 && solid * 10 < h.ink.len() * 7
    }

    /// Up to `ACROSS` x `DOWN` characters drawn and read, each in a cell two
    /// ems across with its pen half an em in.
    fn sheet(&self, chars: &[char], em: f32) -> Option<Vec<Option<Shape>>> {
        let e = em.ceil() as usize;
        let (cw, ch, pen, base) = (e * 2, e * 7 / 4, e / 2, e * 5 / 4);
        let (across, down) = (chars.len().min(ACROSS), chars.len().div_ceil(ACROSS));
        let (w, h) = (across * cw, down * ch);
        // a new size clears it and its settings
        self.canvas.set_width(w as u32);
        self.canvas.set_height(h as u32);
        self.ctx.set_font(&format!("{em}px {}", self.family));
        self.ctx.set_text_baseline("alphabetic");
        self.ctx.set_fill_style_str("#fff");
        let mut buf = [0; 4];
        let mut advances = Vec::with_capacity(chars.len());
        for (i, c) in chars.iter().enumerate() {
            let s: &str = c.encode_utf8(&mut buf);
            advances.push(self.ctx.measure_text(s).ok()?.width() as f32);
            self.ctx.fill_text(s, (i % ACROSS * cw + pen) as f64, (i / ACROSS * ch + base) as f64).ok()?;
        }
        let px = self.ctx.get_image_data(0.0, 0.0, w as f64, h as f64).ok()?.data().0;
        if px.len() < w * h * 4 {
            return None;
        }
        let cell = |i: usize| {
            let at = |x: usize, y: usize| px[((i / ACROSS * ch + y) * w + i % ACROSS * cw + x) * 4 + 3];
            let (mut x0, mut y0, mut x1, mut y1) = (cw, ch, 0, 0);
            for y in 0..ch {
                for x in (0..cw).filter(|&x| at(x, y) >= 16) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                }
            }
            let advance = advances[i];
            if x1 == 0 {
                return Shape { advance, ..Shape::default() };
            }
            let ink = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
            Shape { left: x0 as i32 - pen as i32, top: y0 as i32 - base as i32, w: x1 - x0, h: y1 - y0, ink, advance }
        };
        Some((0..chars.len()).map(|i| Some(cell(i))).collect())
    }
}

/// Whether `s` is the box shown for no letter (`no`): the same drawing, or,
/// where the code is written in it, the same frame round it.
fn boxed(s: &Shape, no: &Shape) -> bool {
    if (s.w, s.h) != (no.w, no.h) || s.w < SS || s.h < SS {
        return false;
    }
    let edge = |i: usize| i < s.w || i >= s.w * (s.h - 1) || i % s.w == 0 || i % s.w == s.w - 1;
    s.ink == no.ink || ((0..s.ink.len()).filter(|&i| edge(i)).all(|i| no.ink[i] >= 64 && s.ink[i].abs_diff(no.ink[i]) < 16))
}

impl Face for Canvas {
    fn draw(&mut self, chars: &[char], em: f32) -> Vec<Option<Shape>> {
        let no = self.sheet(&[NO_LETTER], em).and_then(|mut v| v.pop().flatten()).unwrap_or_default();
        let mut out = Vec::with_capacity(chars.len());
        for some in chars.chunks(ACROSS * DOWN) {
            let drawn = self.sheet(some, em).unwrap_or_else(|| vec![None; some.len()]);
            out.extend(drawn.into_iter().map(|s| s.filter(|s| s.w > 0 && !boxed(s, &no))));
        }
        out
    }
}
