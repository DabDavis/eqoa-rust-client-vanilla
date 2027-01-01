//! The update's notice (`update::Offer`) with what is new in the build it
//! offers, at the top of the screen in the middle, where the page's own
//! notice stands (`web/index.html`'s `#notices`): a small window of the
//! game's (`VIUIWindow` in its set 0, as `VIWndMessage` is) titled "A new
//! version is ready", the new sections of the update notes in a framed list
//! of a few rows with its scroll bar (`DrawFrameVScroll`, as `VITextList`
//! draws one), a line under it, and the choices Restart now and Later, each
//! in its frame.
//!
//! A notice, not a question the game stops for: it takes no key, no stick
//! and no button of the pad, so the game goes on under it, a fight and the
//! walk included. A click or a tap on a choice takes it; the wheel over the
//! list and a drag on it scroll it; a press anywhere else on it is its own,
//! never a click on what is behind it (`pointer`). Left alone it goes
//! (`update::BOX_MS`), a Later.

use crate::update::{Section, WhatsNew};
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// The window: its width and its top (frame pixels, below the frame's top),
/// the list's place and rows. The line under the list, a row below it,
/// takes the rows its text needs, the choices the last.
const WIDTH: i32 = 380;
const TOP: i32 = 6;
const LIST_X: i32 = 26;
const LIST_W: i32 = WIDTH - 52;
const LIST_ROW: i32 = 0;
const LIST_ROWS: i32 = 3;
const ASK_ROW: i32 = LIST_ROW + LIST_ROWS + 1;
/// A choice's frame, wide, and its middle (of the window's width, in
/// hundredths), Restart now first.
const CHOICE_W: i32 = 112;
const CHOICE_AT: [i32; 2] = [30, 70];
/// Where the release's notes are read when the game cannot show them.
const RELEASE: &str = "github.com/DabDavis/eqoa-rust-client-vanilla/releases";

/// The window's answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Restart,
    Later,
}

/// A line of the list, wrapped: its text (the UI's, `ui_text`), whether it
/// is a section's title, and its indent (a bullet's later lines).
#[derive(Clone, Debug)]
struct Line {
    text: Vec<u16>,
    title: bool,
    x: i32,
}

#[derive(Default)]
pub struct NotesWnd {
    window: Window,
    notes: WhatsNew,
    world: bool,
    /// its Yes installs an APK (Android's): Install now, and what follows
    install: bool,
    /// the list's lines as last wrapped (None: to wrap at the next draw,
    /// where the font is)
    lines: Option<Vec<Line>>,
    /// the list's first row shown (between rows while a drag moves it)
    top: f32,
    /// the choices as last drawn (frame x0 y0 x1 y1), Restart now first
    choices: [[i32; 4]; 2],
    /// the list's rectangle as last drawn (frame x0 y0 x1 y1) and its rows'
    /// height
    list: [i32; 4],
    row_h: i32,
    /// a press on the list: the pointer's y and the top then
    drag: Option<(f32, f32)>,
    cues: Vec<i32>,
}

/// The notes as the UI's text: a `|` doubled, the pad's ✕ △ ○ □ its inline
/// glyphs (`|x |t |c |s`).
pub fn ui_text(s: &str) -> Vec<u16> {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '|' => o.push_str("||"),
            '✕' => o.push_str("|x"),
            '△' => o.push_str("|t"),
            '○' => o.push_str("|c"),
            '□' => o.push_str("|s"),
            c => o.push(c),
        }
    }
    wide(&o)
}

/// A note's text, or a section's heading, in the player's language where it
/// has an entry (`language::notes` says by what key), as the UI's.
fn note(s: &str) -> Vec<u16> {
    if !lang::on() {
        return ui_text(s);
    }
    let t = crate::language::paragraph(s).or_else(|| s.split_once(" \u{b7} ").and_then(|(date, title)| Some(format!("{date} \u{b7} {}", crate::language::paragraph(title)?))));
    ui_text(t.as_deref().unwrap_or(s))
}

/// `text` broken into lines no wider than `width` (at a space, else at a
/// character), measured as the window measures (`TextWidth`, the inline
/// glyphs counted).
fn wrap(w: &Window, vui: &Vui, r: &dyn Raster, text: &[u16], width: i32) -> Vec<Vec<u16>> {
    let t = lang::tr(text);
    let text = t.as_deref().unwrap_or(text);
    let _keep = lang::keep();
    let mut out = Vec::new();
    let mut cur: Vec<u16> = Vec::new();
    // a word, and in a language without spaces the pieces it may be broken in
    let words = text.split(|&c| c == b' ' as u16).filter(|w| !w.is_empty()).flat_map(|w| {
        let pieces: Vec<Vec<u16>> = if lang::on() { crate::language::pieces(&String::from_utf16_lossy(w)).iter().map(|p| wide(p)).collect() } else { vec![w.to_vec()] };
        pieces.into_iter().enumerate().map(|(k, p)| (k == 0, p))
    });
    for (spaced, word) in words {
        let word = &word[..];
        let mut next = cur.clone();
        if !next.is_empty() && spaced {
            next.push(b' ' as u16);
        }
        next.extend_from_slice(word);
        if cur.is_empty() || w.text_width(vui, r, &next) <= width {
            cur = next;
        } else {
            out.push(std::mem::take(&mut cur));
            cur = word.to_vec();
        }
        // a word wider than the line on its own: cut after the last '/'
        // that fits (an address), else at the character
        while w.text_width(vui, r, &cur) > width && cur.len() > 1 {
            let mut k = cur.len() - 1;
            while k > 1 && w.text_width(vui, r, &cur[..k]) > width {
                k -= 1;
            }
            if let Some(j) = cur[..k].iter().rposition(|&c| c == b'/' as u16).filter(|&j| j > 0) {
                k = j + 1;
            }
            out.push(cur[..k].to_vec());
            cur = cur[k..].to_vec();
        }
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

impl NotesWnd {
    /// Put up for `notes`, in the world or not, its Yes a restart or an
    /// install (`install`): the list at its top, the window opening
    /// (`OnMessage` 295).
    pub fn open(&mut self, notes: WhatsNew, world: bool, install: bool) {
        self.notes = notes;
        self.world = world;
        self.install = install;
        self.lines = None;
        self.top = 0.0;
        self.drag = None;
        self.window.close(true);
        self.window.open(false);
    }

    /// The choices as last drawn, Restart now first (tests).
    #[cfg(test)]
    pub fn choices(&self) -> [[i32; 4]; 2] {
        self.choices
    }

    /// The list as last drawn (tests).
    #[cfg(test)]
    pub fn list_rect(&self) -> [i32; 4] {
        self.list
    }

    /// The window as last drawn (frame x0 y0 x1 y1; tests).
    #[cfg(test)]
    pub fn rect(&self) -> [i32; 4] {
        let (c, s) = (self.window.center, self.window.size);
        [c[0] - s[0] / 2, c[1] - s[1] / 2, c[0] + s[0] / 2, c[1] + s[1] / 2]
    }

    /// The sounds asked for since the last call.
    pub fn take_cues(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.cues)
    }

    /// The line under the list: what the Yes does.
    fn ask(&self) -> &'static str {
        match (self.install, self.world) {
            (false, true) => "Restart to play it? You sign in again.",
            (false, false) => "Restart now to play it?",
            (true, true) => "Install now leaves the world. Android asks you to confirm, then closes the game: open it again after.",
            (true, false) => "Android asks you to confirm, then closes the game to install it: open it again after.",
        }
    }

    /// The list's lines for the notes: each section's title, its bullets
    /// with their later lines under the text, a gap between sections; or
    /// the line saying where the notes are.
    fn layout(&self, vui: &Vui, r: &dyn Raster) -> Vec<Line> {
        let w = &self.window;
        let width = LIST_W - 24;
        let mut lines = Vec::new();
        let para = |lines: &mut Vec<Line>, s: &str| {
            for t in wrap(w, vui, r, &ui_text(s), width) {
                lines.push(Line { text: t, title: false, x: 0 });
            }
        };
        match &self.notes {
            WhatsNew::Sections(sections) => {
                let dash = wide("- ");
                let indent = w.text_width(vui, r, &dash);
                for (k, Section { title, bullets }) in sections.iter().enumerate() {
                    if k > 0 {
                        lines.push(Line { text: Vec::new(), title: false, x: 0 });
                    }
                    for t in wrap(w, vui, r, &note(title), width) {
                        lines.push(Line { text: t, title: true, x: 0 });
                    }
                    for b in bullets {
                        for (n, t) in wrap(w, vui, r, &note(b), width - indent).into_iter().enumerate() {
                            if n == 0 {
                                let mut first = dash.clone();
                                first.extend(t);
                                lines.push(Line { text: first, title: false, x: 0 });
                            } else {
                                lines.push(Line { text: t, title: false, x: indent });
                            }
                        }
                    }
                }
            }
            WhatsNew::Nothing => para(&mut lines, &format!("Its notes are not written yet. The release page lists what changed: {RELEASE}")),
            WhatsNew::Unread => para(&mut lines, &format!("What is new in it could not be read here. The release page lists it: {RELEASE}")),
        }
        lines
    }

    fn count(&self) -> usize {
        self.lines.as_ref().map_or(0, Vec::len)
    }

    /// The furthest the list's top goes: its last row at the bottom.
    fn max_top(&self) -> f32 {
        (self.count() as f32 - LIST_ROWS as f32).max(0.0)
    }

    /// The list moved `d` rows (kept inside it); true when it moved.
    fn scroll(&mut self, d: f32) -> bool {
        let t = (self.top + d).clamp(0.0, self.max_top());
        let moved = t != self.top;
        self.top = t;
        moved
    }

    /// The wheel: `lines` up (positive) or down.
    pub fn wheel(&mut self, lines: f32) {
        self.scroll(-lines);
    }

    /// A press at frame point `p`: on a choice, that choice taken (Some of
    /// its answer); on the list, a drag begun (Some(None)); elsewhere on the
    /// window, its own and nothing done (Some(None)); off it, not the
    /// window's (None).
    pub fn press(&mut self, p: [f32; 2]) -> Option<Option<Answer>> {
        let inside = |r: [i32; 4]| p[0] >= r[0] as f32 && p[0] < r[2] as f32 && p[1] >= r[1] as f32 && p[1] < r[3] as f32;
        if let Some(k) = self.choices.iter().position(|&r| inside(r)) {
            let restart = k == 0;
            self.cues.push(if restart { 13 } else { 8 });
            return Some(Some(if restart { Answer::Restart } else { Answer::Later }));
        }
        if inside(self.list) {
            self.drag = Some((p[1], self.top));
            return Some(None);
        }
        self.part(p).map(|_| None)
    }

    /// The pointer at `p` while pressed: the list dragged with it. True
    /// while a drag is on.
    pub fn drag_to(&mut self, p: [f32; 2]) -> bool {
        let Some((y0, t0)) = self.drag else { return false };
        let h = self.row_h.max(1) as f32;
        self.top = (t0 + (y0 - p[1]) / h).clamp(0.0, self.max_top());
        true
    }

    /// The press let go: true when it was the list's drag.
    pub fn release(&mut self) -> bool {
        self.drag.take().is_some()
    }

    /// What frame point `p` is on, as last drawn: the list, elsewhere on
    /// the window (the choices among it), or nothing of it.
    pub fn part(&self, p: [f32; 2]) -> Option<crate::update::OfferPart> {
        let inside = |r: [i32; 4]| p[0] >= r[0] as f32 && p[0] < r[2] as f32 && p[1] >= r[1] as f32 && p[1] < r[3] as f32;
        let (c, s) = (self.window.center, self.window.size);
        if inside(self.list) {
            Some(crate::update::OfferPart::List)
        } else if inside([c[0] - s[0] / 2, c[1] - s[1] / 2, c[0] + s[0] / 2, c[1] + s[1] / 2]) {
            Some(crate::update::OfferPart::Window)
        } else {
            None
        }
    }

    /// `OnDrawSelf`: the window at the top in the middle, the list and its
    /// scroll bar, the line under it and the choices; `left_ms` until it
    /// goes by itself, the last ten seconds counted down beside the
    /// choices.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, left_ms: i64) {
        let black = UI_COLORS[0];
        let blue = UI_COLORS[1];
        let ask = wrap(&self.window, vui, r, &wide(self.ask()), WIDTH - 48);
        let choice_row = ASK_ROW + ask.len() as i32;
        self.window.init(vui, r, [320, 0], WIDTH, choice_row + 1, 0);
        self.window.set_title(Some(&wide("A new version is ready")));
        self.window.center[1] = TOP + self.window.size[1] / 2;
        if self.lines.is_none() {
            self.lines = Some(self.layout(vui, r));
            self.top = self.top.clamp(0.0, self.max_top());
        }
        self.window.draw(vui, r);
        let w = self.window.size[0];
        // the list, framed, its bar's thumb where the top is
        let t = if self.max_top() > 0.0 { self.top / self.max_top() } else { -1.0 };
        self.window.draw_frame_vscroll(vui, r, LIST_X, LIST_ROW, LIST_W, LIST_ROWS, t);
        let first = self.top.floor() as usize;
        if let Some(lines) = &self.lines {
            for (row, line) in lines.iter().skip(first).take(LIST_ROWS as usize).enumerate() {
                let c = if line.title { blue } else { black };
                lang::plain(|| self.window.text_box(vui, r, &line.text, LIST_X + 4 + line.x, LIST_ROW + row as i32, LIST_W - 12 - line.x, 1, c, 0));
            }
        }
        let h = vui.font_height(r) - 4;
        self.row_h = h;
        let tl = self.window.top_left();
        let ly = self.window.row_center(vui, r, LIST_ROW)[1] - 4;
        self.list = [tl[0] + LIST_X - 4, ly - 3, tl[0] + LIST_X + LIST_W + 4, ly + LIST_ROWS * h + 1];
        // the line under it, centred
        for (k, line) in ask.iter().enumerate() {
            lang::plain(|| self.window.text_box(vui, r, line, 20, ASK_ROW + k as i32, w - 40, 1, black, 8));
        }
        // the choices, framed (`DrawFrame`'s rectangle theirs to press)
        let yes = if self.install { "Install now" } else { "Restart now" };
        let col = CHOICE_AT.map(|c| w * c / 100);
        let cy = self.window.row_center(vui, r, choice_row)[1] - 4;
        for (k, s) in [yes, "Later"].into_iter().enumerate() {
            let x = col[k] - CHOICE_W / 2;
            self.window.text_box(vui, r, &wide(s), x, choice_row, CHOICE_W, 1, black, 4 | 8);
            self.choices[k] = [tl[0] + x - 6, cy - 5, tl[0] + x + CHOICE_W + 6, cy + h + 3];
        }
        if (0..10_000).contains(&left_ms) {
            self.window.text_box(vui, r, &wide(&(left_ms / 1000 + 1).to_string()), 16, choice_row, 30, 1, black, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, vui};

    fn notes(n: usize, bullets: usize) -> WhatsNew {
        WhatsNew::Sections((0..n).map(|k| Section { title: format!("2026-10-2{k} · Section {k}"), bullets: (0..bullets).map(|b| format!("Bullet {b} of section {k}, long enough to wrap onto a second line of the list, and a third maybe.")).collect() }).collect())
    }

    fn opened(n: WhatsNew) -> NotesWnd {
        let (vui, mut r) = (vui(), NullRaster);
        let mut w = NotesWnd::default();
        w.open(n, true, false);
        w.draw(&vui, &mut r, 60_000);
        w
    }

    /// The pad's ✕ △ ○ □ are the UI's glyphs, a `|` is doubled, the rest as
    /// it is.
    #[test]
    fn the_notes_glyphs_are_the_uis() {
        assert_eq!(ui_text("pick ✕, △ back | ○ □"), wide("pick |x, |t back || |c |s"));
        assert_eq!(ui_text("plain"), wide("plain"), "the control: nothing to change");
    }

    /// A long text breaks at spaces within the width; a word wider than the
    /// line is cut; an empty text is one empty line.
    #[test]
    fn the_list_wraps_at_spaces() {
        let (vui, r) = (vui(), NullRaster);
        let w = Window::default();
        // the null raster: 8 pixels a character
        let lines = wrap(&w, &vui, &r, &wide("aaaa bbbb cccc dddd"), 80);
        assert_eq!(lines, vec![wide("aaaa bbbb"), wide("cccc dddd")]);
        assert_eq!(wrap(&w, &vui, &r, &wide("aaaa bbbb"), 200), vec![wide("aaaa bbbb")], "the control: it fits");
        assert_eq!(wrap(&w, &vui, &r, &wide("abcdefghijkl"), 40), vec![wide("abcde"), wide("fghij"), wide("kl")]);
        assert_eq!(wrap(&w, &vui, &r, &wide("ab/cdefg/hijk"), 72), vec![wide("ab/cdefg/"), wide("hijk")], "an address breaks after the last '/' that fits");
        assert_eq!(wrap(&w, &vui, &r, &wide("ab/cdefg/hijk"), 64), vec![wide("ab/"), wide("cdefg/"), wide("hijk")]);
        assert_eq!(wrap(&w, &vui, &r, &[], 40), vec![Vec::<u16>::new()]);
    }

    /// Each section its title (blue), its bullets with a dash and their
    /// later lines under the text, a gap between sections; when the notes
    /// are missing, one line saying where they are.
    #[test]
    fn the_list_is_the_new_sections() {
        let w = opened(notes(2, 2));
        let lines = w.lines.as_ref().unwrap();
        assert!(lines[0].title && String::from_utf16_lossy(&lines[0].text).contains("Section 0"));
        assert!(String::from_utf16_lossy(&lines[1].text).starts_with("- Bullet 0"));
        assert!(lines[2].x > 0 && !lines[2].title, "a bullet's later line under its text");
        let gap = lines.iter().position(|l| l.text.is_empty()).unwrap();
        assert!(lines[gap + 1].title && String::from_utf16_lossy(&lines[gap + 1].text).contains("Section 1"));
        let unread = opened(WhatsNew::Unread);
        let text: String = unread.lines.as_ref().unwrap().iter().map(|l| String::from_utf16_lossy(&l.text) + " ").collect();
        assert!(text.contains("could not be read") && text.contains("eqoa-rust-client-vanilla"));
        assert!(unread.lines.as_ref().unwrap().iter().all(|l| !l.title), "no section titles");
        let nothing = opened(WhatsNew::Nothing);
        assert!(nothing.lines.as_ref().unwrap().iter().any(|l| String::from_utf16_lossy(&l.text).contains("not written yet")));
    }

    /// The wheel moves the list inside its rows, and no further; a list
    /// that fits its rows does not move.
    #[test]
    fn the_list_scrolls_inside_its_rows() {
        let mut w = opened(notes(3, 4));
        let max = w.max_top();
        assert!(max > LIST_ROWS as f32, "{max}: more than its rows to scroll");
        w.wheel(1.0);
        assert_eq!(w.top, 0.0, "at the top: up goes nowhere");
        w.wheel(-2.0);
        assert_eq!(w.top, 2.0, "the wheel down");
        w.wheel(-1000.0);
        assert_eq!(w.top, max, "kept inside");
        w.wheel(1000.0);
        assert_eq!(w.top, 0.0);
        let mut short = opened(notes(1, 0));
        short.wheel(-3.0);
        assert_eq!(short.top, 0.0, "the control: a list that fits stays");
    }

    /// It stands at the top of the frame (640 by 448), in the middle, a
    /// strip no taller than a third of it and well inside its width, the
    /// list and the choices inside it; Android's longer line makes it a row
    /// or two taller, and no more.
    #[test]
    fn it_stands_at_the_top_in_the_middle() {
        let w = opened(notes(3, 4));
        let [x0, y0, x1, y1] = w.rect();
        assert_eq!(((x0 + x1) / 2, y0), (320, TOP), "the top, in the middle");
        assert!(y1 - y0 <= 448 / 3, "{:?}: a strip at the top", w.rect());
        assert!(x1 - x0 <= 640 * 2 / 3, "{:?}", w.rect());
        for r in [w.list, w.choices[0], w.choices[1]] {
            assert!(r[0] >= x0 && r[2] <= x1 && r[1] >= y0 && r[3] <= y1, "{r:?} inside {:?}", w.rect());
        }
        let (vui, mut r) = (vui(), NullRaster);
        let mut android = NotesWnd::default();
        android.open(notes(3, 4), true, true);
        android.draw(&vui, &mut r, 60_000);
        let [_, a0, _, a1] = android.rect();
        assert!(a0 == TOP && a1 - a0 > y1 - y0 && a1 - a0 <= 448 / 2, "{:?}", android.rect());
    }

    /// A click on a choice takes it at once; a press on the list starts a
    /// drag that moves the list with the pointer; a press elsewhere on it is
    /// its own and answers nothing; off it, it is not the window's
    /// (`pointer`).
    #[test]
    fn a_pointer_on_its_choices_and_its_list() {
        let mut w = opened(notes(3, 4));
        let [yes, later] = w.choices;
        let mid = |b: [i32; 4]| [(b[0] + b[2]) as f32 / 2.0, (b[1] + b[3]) as f32 / 2.0];
        assert_eq!(w.press([2.0, 440.0]), None, "the control: off the window");
        assert_eq!(w.press([320.0, 300.0]), None, "the middle of the screen is the game's");
        assert_eq!(w.press(mid(later)), Some(Some(Answer::Later)));
        assert_eq!(w.press(mid(yes)), Some(Some(Answer::Restart)));
        assert_eq!(w.take_cues(), vec![8, 13]);
        // its title bar: its own, no answer and no drag
        let [_, y0, _, _] = w.rect();
        assert_eq!(w.press([320.0, (y0 + 4) as f32]), Some(None));
        assert!(!w.release(), "no drag begun there");
        // a drag on the list: up by three rows' height scrolls three rows down
        let at = mid(w.list);
        assert_eq!(w.press(at), Some(None));
        assert!(w.drag_to([at[0], at[1] - 3.0 * w.row_h as f32]));
        assert_eq!(w.top, 3.0);
        assert!(w.release());
        assert!(!w.drag_to([at[0], at[1] - 90.0]), "let go: no more dragging");
        assert_eq!(w.top, 3.0);
        assert!(!w.release());
    }

    /// What a finger is put down on (`part`): the list, which it drags; the
    /// window's choices and the rest of it, where it taps; off the window,
    /// the game's (the touch screen's pad keeps it). The control: a corner
    /// of the frame, which the window does not reach, is nothing of it.
    #[test]
    fn a_finger_finds_the_list_the_window_or_nothing() {
        use crate::update::OfferPart;
        let w = opened(notes(3, 4));
        let mid = |b: [i32; 4]| [(b[0] + b[2]) as f32 / 2.0, (b[1] + b[3]) as f32 / 2.0];
        assert_eq!(w.part(mid(w.list)), Some(OfferPart::List));
        assert_eq!(w.part(mid(w.choices[0])), Some(OfferPart::Window), "Restart now");
        assert_eq!(w.part(mid(w.choices[1])), Some(OfferPart::Window), "Later");
        // the title bar, above the list: still the window
        let c = w.window.center;
        assert_eq!(w.part([c[0] as f32, (c[1] - w.window.size[1] / 2 + 4) as f32]), Some(OfferPart::Window));
        assert_eq!(w.part([2.0, 2.0]), None, "the control: the frame's corner");
        assert_eq!(w.part([(c[0] + w.window.size[0] / 2 + 3) as f32, c[1] as f32]), None, "just right of the window");
    }
}
