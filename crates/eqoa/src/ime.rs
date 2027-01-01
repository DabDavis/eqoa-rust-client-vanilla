//! Text being put together by the system's input method (Japanese, Korean and
//! Chinese, and a dead key's accent on a Mac): what it shows so far, which
//! the edit box on the screen draws underlined at its caret (`editbox`), and
//! where that caret is, for the method's own window to open beside.
//!
//! The method is on only while an edit box that takes letters has the keys
//! (`viewer`'s `sync_ime`): in play the keyboard is the game's, as it was. Its
//! text goes into the box once, as it is finished, by the way typed text goes
//! (`viewer`'s `ime_event`).

use render::ui::Ui;

/// What the input method shows so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Composed {
    pub text: Vec<u16>,
    /// The clause being converted, in units of `text`: a thicker line.
    pub clause: Option<(usize, usize)>,
    /// The caret's place in `text`.
    pub caret: usize,
}

/// The caret as an edit box last drew it, in frame points, and a quad drawn
/// just before it: what moves the box afterwards (the HUD's layout, a PC
/// window's place and size) moves that quad, and so tells where it went.
#[derive(Clone, Copy, Debug)]
struct Caret {
    quad: usize,
    was: [[f32; 2]; 4],
    at: [[f32; 2]; 2],
}

thread_local! {
    static COMPOSED: std::cell::RefCell<Composed> = std::cell::RefCell::default();
    /// `caret_window`'s last (a page asks for it from outside the game).
    #[cfg(target_arch = "wasm32")]
    static WINDOW: std::cell::Cell<Option<[i32; 4]>> = const { std::cell::Cell::new(None) };
    static CARET: std::cell::Cell<Option<Caret>> = const { std::cell::Cell::new(None) };
}

/// What the input method shows now (none: nothing is being put together), and
/// its caret or the clause being converted, in bytes of `text`.
pub fn compose(text: &str, cursor: Option<(usize, usize)>) {
    let mut c = Composed::default();
    let (a, b) = cursor.unwrap_or((text.len(), text.len()));
    let (mut from, mut to) = (None, None);
    for (i, ch) in text.char_indices() {
        if i >= a {
            from.get_or_insert(c.text.len());
        }
        if i >= b {
            to.get_or_insert(c.text.len());
        }
        // (a character with no code in the game's fonts would be two '?')
        if (ch as u32) < 0x1_0000 && !ch.is_control() {
            c.text.push(ch as u16);
        }
    }
    let n = c.text.len();
    let (from, to) = (from.unwrap_or(n), to.unwrap_or(n));
    c.clause = (from < to).then_some((from, to));
    c.caret = to;
    COMPOSED.set(c);
}

/// Text is being put together: the keys are the input method's.
pub fn composing() -> bool {
    COMPOSED.with_borrow(|c| !c.text.is_empty())
}

pub fn composed() -> Composed {
    COMPOSED.with_borrow(Clone::clone)
}

/// An edit box's caret drawn from `a` to `b` (frame points, placed as the
/// layer places a quad there).
pub fn caret_drawn(ui: &Ui, a: [f32; 2], b: [f32; 2]) {
    CARET.set(ui.quads.last().map(|q| Caret { quad: ui.quads.len() - 1, was: q.pos, at: [a, b] }));
}

/// The caret in a `size` window's pixels, as the frame was drawn: left, top,
/// width and height.
pub fn caret_window(ui: &Ui, size: (u32, u32)) -> Option<[i32; 4]> {
    let c = CARET.get()?;
    let [a, b] = c.at.map(|p| render::ui::window_from_frame(size, ui.quads.get(c.quad).map_or(p, |q| moved(p, &c.was, &q.pos))));
    let v = [a[0], a[1], (b[0] - a[0]).max(1.0), (b[1] - a[1]).max(1.0)];
    v.iter().all(|v| v.is_finite()).then(|| v.map(|v| v.round() as i32))
}

#[cfg(target_arch = "wasm32")]
pub fn note_window(at: Option<[i32; 4]>) {
    WINDOW.set(at);
}

#[cfg(target_arch = "wasm32")]
pub fn last_window() -> Option<[i32; 4]> {
    WINDOW.get()
}

/// `p` moved and scaled as an upright quad was from `was` to `now`.
fn moved(p: [f32; 2], was: &[[f32; 2]; 4], now: &[[f32; 2]; 4]) -> [f32; 2] {
    std::array::from_fn(|k| {
        let (w, n) = (was[2][k] - was[0][k], now[2][k] - now[0][k]);
        now[0][k] + (p[k] - was[0][k]) * if w.abs() > 0.01 { n / w } else { 1.0 }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_shown_is_kept_in_units() {
        compose("\u{306b}\u{307b}\u{3093}", Some((3, 6)));
        assert_eq!(composed(), Composed { text: vec![0x306b, 0x307b, 0x3093], clause: Some((1, 2)), caret: 2 });
        compose("\u{d55c}", Some((3, 3)));
        assert_eq!(composed(), Composed { text: vec![0xd55c], clause: None, caret: 1 }, "a caret is no clause");
        compose("a\u{1f600}b", None);
        assert_eq!(composed(), Composed { text: vec![97, 98], clause: None, caret: 2 });
        assert!(composing());
        compose("", None);
        assert!(!composing());
    }

    /// The box drawn at half size and further on: the caret goes with it.
    #[test]
    fn the_caret_goes_where_its_box_was_moved() {
        let was = [[10.0, 10.0], [30.0, 10.0], [30.0, 20.0], [10.0, 20.0]];
        let now = [[100.0, 50.0], [110.0, 50.0], [110.0, 55.0], [100.0, 55.0]];
        assert_eq!(moved([20.0, 30.0], &was, &now), [105.0, 60.0]);
        assert_eq!(moved([20.0, 30.0], &was, &was), [20.0, 30.0], "not moved: where it was drawn");
    }
}
