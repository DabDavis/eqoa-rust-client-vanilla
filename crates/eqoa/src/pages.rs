//! A window's text in pages, and the foot that says so (jibrish, 2026-12-04,
//! over an item window's "Wheel for more 11/14": "the 'wheel for more' isn't
//! obvious, and every type of control also needs to be able to expand or move
//! the information on items"; of the ways shown he chose pages, saying
//! "Page 1/2").
//!
//! A text longer than its window keeps its last row for the foot: the game's
//! left arrow, "Page 1/2" in the middle and its right arrow. Every input turns
//! the page:
//!
//! - a click or a tap on an arrow, the one before or the next (the middle the
//!   next, from the first again after the last);
//! - the wheel, or a finger dragged up or down over the text (the drag's
//!   lines, `touch::drag_lines`), a page a notch;
//! - on a controller □, where a window has it (the item links' windows,
//!   `Play::link_page_key`), whose glyph then leads "Page".
//!
//! A page is the rows shown; the last ends at the text's last row, so it can
//! share rows with the one before it, as □'s pages always have.

use vi::ui::{Raster, Vui, Window, wide};

/// The pages a text of `lines` rows takes, `rows` shown at a time.
pub fn count(lines: i32, rows: i32) -> i32 {
    let rows = rows.max(1);
    ((lines.max(1) + rows - 1) / rows).max(1)
}

/// The page the text shows from row `top` (1 the first): the last once its
/// last row shows.
pub fn at(top: i32, lines: i32, rows: i32) -> i32 {
    let rows = rows.max(1);
    if top >= (lines - rows).max(0) { count(lines, rows) } else { top / rows + 1 }
}

/// The first row of page `page` (1 the first, kept within the text): the
/// last page ends at the last row.
pub fn top_of(page: i32, lines: i32, rows: i32) -> i32 {
    let rows = rows.max(1);
    let page = page.clamp(1, count(lines, rows));
    ((page - 1) * rows).min((lines - rows).max(0))
}

/// The row to show from after turning `by` pages from row `top`, kept within
/// the text (no wrap).
pub fn turn(top: i32, lines: i32, rows: i32, by: i32) -> i32 {
    top_of(at(top, lines, rows) + by, lines, rows)
}

/// The next page from row `top`, the first again after the last.
pub fn next_wrapping(top: i32, lines: i32, rows: i32) -> i32 {
    let (page, pages) = (at(top, lines, rows), count(lines, rows));
    top_of(if page >= pages { 1 } else { page + 1 }, lines, rows)
}

/// The wheel's (or a drag's) `lines` (up positive) added to `acc`: a page on
/// (+1, down the text) or back (-1) once a whole line has gathered, one page
/// at most a call, the rest let go; else 0, the part kept.
pub fn wheel(acc: &mut f32, lines: f32) -> i32 {
    *acc += lines;
    if acc.abs() < 1.0 {
        return 0;
    }
    let by = if *acc > 0.0 { -1 } else { 1 };
    *acc = 0.0;
    by
}

/// What a click on the foot does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Back,
    On,
    /// the middle: on, from the first again after the last
    Next,
}

/// Where the foot was drawn (frame x0 y0 x1 y1): its arrows' thirds and the
/// middle between them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foot {
    pub rect: [i32; 4],
}

impl Foot {
    /// What a click at frame point `p` does, if it is on the foot.
    pub fn hit(&self, p: [f32; 2]) -> Option<Hit> {
        let [x0, y0, x1, y1] = self.rect;
        if x1 <= x0 || !(p[0] >= x0 as f32 && p[0] < x1 as f32 && p[1] >= y0 as f32 && p[1] < y1 as f32) {
            return None;
        }
        let third = (x1 - x0) as f32 / 3.0;
        Some(if p[0] < x0 as f32 + third {
            Hit::Back
        } else if p[0] >= x1 as f32 - third {
            Hit::On
        } else {
            Hit::Next
        })
    }

    /// Row `top` after a click at `p` on the foot (None: not on it).
    pub fn click(&self, p: [f32; 2], top: i32, lines: i32, rows: i32) -> Option<i32> {
        Some(match self.hit(p)? {
            Hit::Back => turn(top, lines, rows, -1),
            Hit::On => turn(top, lines, rows, 1),
            Hit::Next => next_wrapping(top, lines, rows),
        })
    }
}

/// The foot's words: "Page 1/2", led by □'s glyph where the controller's □
/// turns the page (`square`).
pub fn label(page: i32, pages: i32, square: bool) -> String {
    if square { format!("|s Page {page}/{pages}") } else { format!("Page {page}/{pages}") }
}

/// The foot drawn across a window `w` wide from `at`'s x, its row centred on
/// frame line `y` (`step` the row's height): the left arrow at its left, the
/// label in the middle, the right arrow at its right, an arrow with no page
/// that way dimmed. Where it was drawn.
#[allow(clippy::too_many_arguments)]
pub fn draw(vui: &Vui, r: &mut dyn Raster, at: [i32; 2], w: i32, y: i32, step: i32, page: i32, pages: i32, square: bool) -> Foot {
    let row = rows_at(vui, r, at, w, y);
    let text = wide(&label(page, pages, square));
    let tw = row.text_width(vui, r, &text);
    let grey = [0.85, 0.85, 0.85, 1.0];
    row.text_box(vui, r, &text, ((w - tw) / 2).max(10), 0, w - 20, 1, grey, 3);
    let arrow = |s: &str, more: bool| wide(&if more { s.to_string() } else { format!("|-{s}") });
    // (a box wraps a row reaching its width less 8: room to spare for one
    // 16-pixel arrow)
    row.text_box(vui, r, &arrow("|<", page > 1), 10, 0, 40, 1, [1.0; 4], 3);
    row.text_box(vui, r, &arrow("|>", page < pages), w - 10 - 16, 0, 40, 1, [1.0; 4], 3);
    Foot { rect: [at[0], y - step / 2 - 2, at[0] + w, y + step / 2 + 4] }
}

/// A one-row window `w` wide from `at`'s x whose row is centred on frame line
/// `y` (as `itemlink`'s `rows_at`), shown fully open: its inline icons (the
/// arrows, □) are drawn at its opening's alpha, nothing at a new window's 0.
fn rows_at(vui: &Vui, r: &dyn Raster, at: [i32; 2], w: i32, y: i32) -> Window {
    let mut win = Window::default();
    win.init(vui, r, [0, 0], w, 1, 1);
    win.open = 1.0;
    let top = y - 23;
    win.center = [at[0] + w / 2, top + win.size[1] / 2];
    win
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 14 rows, 11 a page (the window jibrish sent, "11/14"): two pages, the
    /// second ending at the last row; the arrows keep within them, the middle
    /// goes round. The control: a text that fits is one page.
    #[test]
    fn fourteen_rows_eleven_shown_are_two_pages() {
        assert_eq!(count(14, 11), 2);
        assert_eq!(at(0, 14, 11), 1);
        assert_eq!(turn(0, 14, 11, 1), 3, "the last page ends at the last row");
        assert_eq!(at(3, 14, 11), 2);
        assert_eq!(turn(3, 14, 11, 1), 3, "no page past the last");
        assert_eq!(turn(3, 14, 11, -1), 0);
        assert_eq!(turn(0, 14, 11, -1), 0, "none before the first");
        assert_eq!(next_wrapping(3, 14, 11), 0, "the first again");
        assert_eq!(label(2, 2, false), "Page 2/2");
        assert_eq!(label(1, 2, true), "|s Page 1/2");
        assert_eq!(count(5, 11), 1, "the control: it fits");
    }

    /// Three pages of 10 from 25 rows: each a page on, the last from row 15.
    #[test]
    fn pages_step_by_the_rows_shown() {
        assert_eq!(count(25, 10), 3);
        let mut top = 0;
        let mut seen = vec![at(top, 25, 10)];
        for _ in 0..2 {
            top = turn(top, 25, 10, 1);
            seen.push(at(top, 25, 10));
        }
        assert_eq!((top, seen), (15, vec![1, 2, 3]));
        assert_eq!(at(7, 25, 10), 1, "a row part way is still its page");
    }

    /// A notch is a page; a drag's small lines gather to one; a big notch
    /// (three lines) is still one page. Up (positive) goes back.
    #[test]
    fn the_wheel_turns_a_page_a_notch() {
        let mut acc = 0.0;
        assert_eq!(wheel(&mut acc, -1.0), 1);
        assert_eq!(wheel(&mut acc, -3.0), 1, "one page at most");
        assert_eq!(wheel(&mut acc, 1.0), -1);
        assert_eq!(wheel(&mut acc, -0.4), 0);
        assert_eq!(wheel(&mut acc, -0.4), 0);
        assert_eq!(wheel(&mut acc, -0.4), 1, "gathered");
        assert_eq!(acc, 0.0);
    }

    /// The foot's thirds: back, the middle, on; off it nothing.
    #[test]
    fn the_foot_takes_a_click_in_thirds() {
        let f = Foot { rect: [100, 200, 400, 220] };
        assert_eq!(f.hit([110.0, 210.0]), Some(Hit::Back));
        assert_eq!(f.hit([250.0, 210.0]), Some(Hit::Next));
        assert_eq!(f.hit([390.0, 210.0]), Some(Hit::On));
        assert_eq!(f.hit([250.0, 230.0]), None);
        assert_eq!(f.click([390.0, 210.0], 0, 14, 11), Some(3));
        assert_eq!(f.click([250.0, 210.0], 3, 14, 11), Some(0), "the middle goes round");
        assert_eq!(Foot::default().hit([0.0, 0.0]), None, "never drawn");
    }
}
