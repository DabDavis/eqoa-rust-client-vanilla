//! What the map draws over its picture: the area names
//! (`DrawCenteredStringEx`'s shadowed words), the title (the world and the
//! player's area, as the start menu's location line has it), a few buttons, the
//! list beside the map (`panel`) and one line of help. Laid out against the
//! window's edges in the frame's units; a pointer finds the buttons where they
//! were drawn (`draw`'s answer) and a pad's glyphs where the raster noted them.

use super::panel::{self, Pen, Way};
use crate::pointer::key;
use vi::ui::{Raster, Vui, wide};

/// The pad's keys along the foot: the atlas's glyphs (△ 65, ✕ 66, □ 67, ○ 68)
/// and what each does. The rest are More's (`panel::MORE`).
const PAD_LEGEND: [(i32, &str); 5] = [(66, "Mark it"), (67, "Mark middle"), (68, "On or off"), (65, "Close"), (-1, "D-pad: pick  L2, R2: zoom  Start: more")];
const MOUSE_LEGEND: &str = "Click the map to mark a spot. Drag to move. Wheel to zoom.";
const TOUCH_LEGEND: &str = "Tap the map to mark a spot. Pinch to zoom.";
/// A GM's, while the server offers travel by the map (`Map::travel`): the
/// click that asks for it, ⌘ on a Mac.
#[cfg(target_os = "macos")]
pub const LEGEND_TRAVEL: &str = "Cmd+click Travel here";
#[cfg(not(target_os = "macos"))]
pub const LEGEND_TRAVEL: &str = "Ctrl+click Travel here";

pub const NAME: [f32; 4] = [1.0, 0.97, 0.85, 1.0];
/// The community list's answer under the title: the game's gold words.
const NOTICE: [f32; 4] = [1.0, 0.82, 0.25, 1.0];
/// What the chrome's words are on.
const BACK: [f32; 4] = [0.035, 0.043, 0.063, 0.95];
/// The size of the title's words, and of the rest's, of the font's.
const TITLE: f32 = 0.8;
const WORDS: f32 = 0.62;

/// What the chrome shows.
pub struct Chrome {
    /// the window's corners (top left, bottom right) as frame points
    pub corners: [[f32; 2]; 2],
    pub title: String,
    /// the cells' names and their middles, frame points
    pub names: Vec<([f32; 2], String)>,
    /// zones on the map, of how many, while it is being drawn
    pub progress: Option<(usize, usize)>,
    /// the list beside the map (`panel`), none while it is hidden
    pub sheet: Option<panel::Sheet>,
    /// what is being used to work the map
    pub way: Way,
    /// the world's place under the pointer (or a pad's cross once the map is
    /// panned), as words, under the title (F3 20261026-090726, a player's
    /// ask: "X, Y coordinates of cursor position displayed on map")
    pub pointer: Option<String>,
    /// what the community's list answered a suggestion, for a while
    /// (`community::Community::notice_now`), under the title in gold
    pub notice: Option<String>,
    /// a GM's, offered travel by the map: the legend names its click
    /// (`LEGEND_TRAVEL`)
    pub travel: bool,
    /// opened on the player's town (Town Map First, `Map::show`): M (✕ on a
    /// pad) is the world's view, said in the legend
    pub town: bool,
}

/// A button drawn: its frame rectangle (x0, y0, x1, y1) and its key.
pub type Button = ([i32; 4], i32);

/// The cells' names (under the marker, which goes over them); a town's in its
/// side's colour, `town_world` the map's world (Town Names on), else None.
pub fn names(r: &mut dyn Raster, vui: &Vui, c: &Chrome, town_world: Option<i32>) {
    for (at, name) in &c.names {
        let color = town_world.and_then(|w| super::markers::area_color(w, name)).unwrap_or(NAME);
        vui.draw_centered_string_ex(r, &wide(name), at[0] as i32, at[1] as i32, color, 0, true);
    }
}

/// The panel's place: under the title, down to the foot.
fn sheet_rect(c: &Chrome) -> [f32; 4] {
    let [tl, br] = c.corners;
    [tl[0] + M, tl[1] + M + TOP * c.way.size().min(1.15) + 4.0, tl[0] + M + panel::width(c.way), br[1] - M]
}

/// The room at the window's edge, and the top row's height.
const M: f32 = 6.0;
const TOP: f32 = 18.0;

/// A pen that only measures: where everything goes (frame rects, 2 more each
/// way), by another's font.
struct Measure<'a>(&'a dyn Pen, Vec<[f32; 4]>);

impl Pen for Measure<'_> {
    fn rect(&mut self, r: [f32; 4], _: [f32; 4]) {
        self.1.push([r[0] - 2.0, r[1] - 2.0, r[2] + 2.0, r[3] + 2.0]);
    }
    fn text(&mut self, _: [f32; 2], _: f32, _: [f32; 4], _: &str) {}
    fn width(&self, s: &str, t: f32) -> f32 {
        self.0.width(s, t)
    }
    fn height(&self) -> f32 {
        self.0.height()
    }
    fn icon(&mut self, _: &panel::Icon, _: [f32; 2], _: f32) {}
    fn glyph(&mut self, _: i32, _: [f32; 2]) -> f32 {
        16.0
    }
}

/// Where `draw` will put the chrome's pieces (frame rects), by `pen`'s font:
/// for what keeps clear of it (the towns' names, a card), drawn before it.
/// Everything of the chrome's is on a panel.
pub fn footprint(pen: &dyn Pen, c: &Chrome) -> Vec<[f32; 4]> {
    let mut m = Measure(pen, Vec::new());
    // the list as a whole, its rows not gone through
    let mut bare = Chrome { corners: c.corners, title: c.title.clone(), names: Vec::new(), progress: c.progress, sheet: None, way: c.way, pointer: c.pointer.clone(), notice: c.notice.clone(), travel: c.travel, town: c.town };
    bare.names.clear();
    layout(&mut m, &bare, c.sheet.is_some());
    if c.sheet.is_some() {
        m.1.push(sheet_rect(c));
    }
    m.1
}

/// The band between the chrome's top and its foot (frame y: under the
/// lowest piece above the middle, over the highest below it) out of
/// `footprint`'s rects, within the window's corners.
pub fn clear_band(rects: &[[f32; 4]], corners: [[f32; 2]; 2]) -> [f32; 2] {
    let mid = (corners[0][1] + corners[1][1]) / 2.0;
    // what runs from top to foot (the list) is beside, not over or under
    let rects: Vec<&[f32; 4]> = rects.iter().filter(|r| r[3] - r[1] < mid - corners[0][1]).collect();
    let top = rects.iter().filter(|r| r[3] < mid).map(|r| r[3]).fold(corners[0][1], f32::max);
    let foot = rects.iter().filter(|r| r[1] > mid).map(|r| r[1]).fold(corners[1][1], f32::min);
    [top, foot]
}

/// Draws the chrome over everything; where its buttons went, with their keys,
/// and how many of the list's rows there was room for.
pub fn draw(pen: &mut dyn Pen, c: &Chrome) -> (Vec<Button>, usize) {
    let mut hits = layout(pen, c, c.sheet.is_some());
    let mut shown = 0;
    if let Some(s) = &c.sheet {
        let (h, n) = panel::draw(pen, s, sheet_rect(c));
        hits.extend(h);
        shown = n;
    }
    (hits, shown)
}

/// All but the list: the title and its buttons, Close, what is said (the
/// build's progress, the pointer's place, a notice) beside the list, the zoom
/// at the foot's right and the help along it.
fn layout(pen: &mut dyn Pen, c: &Chrome, listed: bool) -> Vec<Button> {
    let mut hits = Vec::new();
    let [tl, br] = c.corners;
    let z = c.way.size();
    let (h, top, t) = (pen.height(), TOP * z.min(1.15), WORDS * z);
    let pad = c.way == Way::Pad;
    let (x0, y0) = (tl[0] + M, tl[1] + M);
    // the title, and what changes the map shown
    let tt = TITLE * z.min(1.15);
    let mut buttons: Vec<(&str, i32)> = Vec::new();
    if !pad {
        buttons.push(("Change map", super::KEY_PLACES));
        if c.town {
            buttons.push(("World", super::KEY_M));
        }
        if !listed {
            buttons.push(("Show list", super::KEY_LIST));
        }
    }
    let tw = pen.width(&c.title, tt);
    let close = if pad { 0.0 } else { pen.width("Close", t) + 14.0 };
    let bw: f32 = buttons.iter().map(|(s, _)| pen.width(s, t) + 13.0).sum();
    // a narrow window: the title's buttons under it would meet the list, so
    // the title gives way
    let room = br[0] - M - close - 6.0 - x0 - bw - 12.0;
    let (title, tw) = if tw <= room { (c.title.clone(), tw) } else { let s = panel::fit(pen, &c.title, tt, room.max(20.0)); let w = pen.width(&s, tt); (s, w) };
    let end = x0 + 12.0 + tw + bw;
    panel::boxed(pen, [x0, y0, end, y0 + top], BACK);
    pen.text([x0 + 6.0, y0 + (top - h * tt) / 2.0], tt, NAME, &title);
    let mut x = x0 + 9.0 + tw;
    for (s, k) in buttons {
        let w = pen.width(s, t) + 10.0;
        panel::button(pen, [x, y0 + 2.0, x + w, y0 + top - 2.0], t, s, false, k, &mut hits);
        x += w + 3.0;
    }
    if !pad {
        panel::button(pen, [br[0] - M - close, y0, br[0] - M, y0 + top], t, "Close", false, key::TRIANGLE, &mut hits);
    }
    // what is said, beside the list
    let left = if listed { x0 + panel::width(c.way) + 4.0 } else { x0 };
    let mut y = y0 + top + 4.0;
    let line = h * t + 4.0;
    for (words, color) in [c.progress.map(|(done, of)| (format!("Drawing the map: {done} of {of} areas"), NAME)), c.notice.clone().map(|n| (n, NOTICE))].into_iter().flatten() {
        let s = panel::fit(pen, &words, t, br[0] - M - left - 10.0);
        let w = pen.width(&s, t);
        pen.rect([left, y, left + w + 10.0, y + line], BACK);
        pen.text([left + 5.0, y + 2.0], t, color, &s);
        y += line + 3.0;
    }
    // the zoom and the player again, at the foot's right
    let foot = br[1] - M;
    let mut right = br[0] - M;
    if !pad {
        let b = 17.0 * z;
        let w = (pen.width("Find me", t) + 10.0).max(b * 2.0 + 3.0);
        right -= w;
        panel::button(pen, [right, foot - b, br[0] - M, foot], t, "Find me", false, super::KEY_FIND, &mut hits);
        let half = (w - 3.0) / 2.0;
        panel::button(pen, [right, foot - b * 2.0 - 3.0, right + half, foot - b - 3.0], t * 1.3, "-", false, super::KEY_OUT, &mut hits);
        panel::button(pen, [right + half + 3.0, foot - b * 2.0 - 3.0, br[0] - M, foot - b - 3.0], t * 1.3, "+", false, super::KEY_IN, &mut hits);
        right -= 4.0;
    }
    let t = if pad { WORDS } else { t };
    // the help along the foot, a line or as many as it needs, from the foot up
    let mut pieces: Vec<(i32, String)> = match c.way {
        Way::Pad => PAD_LEGEND.iter().map(|&(g, s)| (g, lang::text(s).into())).collect(),
        Way::Mouse => vec![(-1, lang::text(MOUSE_LEGEND).into())],
        Way::Touch => vec![(-1, lang::text(TOUCH_LEGEND).into())],
    };
    if c.travel && !pad {
        pieces.push((-1, lang::text(LEGEND_TRAVEL).into()));
    }
    if let Some(p) = &c.pointer {
        pieces.push((-1, p.clone()));
    }
    let more = if pad { 0.0 } else { pen.width("More", t) + 14.0 };
    let avail = right - left - more - 8.0;
    let width = |pen: &dyn Pen, p: &(i32, String)| if p.0 >= 0 { 18.0 } else { 0.0 } + pen.width(&p.1, t) + 9.0;
    let mut lines: Vec<(f32, Vec<(i32, String)>)> = vec![(0.0, Vec::new())];
    for p in pieces {
        let w = width(pen, &p);
        if lines.last().is_some_and(|l| l.0 + w > avail && !l.1.is_empty()) {
            lines.push((0.0, Vec::new()));
        }
        let l = lines.last_mut().unwrap();
        l.0 += w;
        l.1.push(p);
    }
    let row = if pad { 19.0 } else { h * t + 6.0 };
    let n = lines.len();
    for (k, (w, pieces)) in lines.into_iter().enumerate() {
        let y = foot - row - (n - 1 - k) as f32 * (row + 2.0);
        let last = k + 1 == n && !pad;
        let w = w.min(avail) + 4.0 + if last { more } else { 0.0 };
        pen.rect([left, y, left + w, y + row], BACK);
        let mut x = left + 5.0;
        for (g, s) in pieces {
            if g >= 0 {
                x += pen.glyph(g, [x, y + row / 2.0]) + 2.0;
            }
            let s = panel::fit(pen, &s, t, avail - (x - left));
            pen.text([x, y + (row - h * t) / 2.0], t, NAME, &s);
            x += pen.width(&s, t) + 9.0;
        }
        if last {
            panel::button(pen, [x - 3.0, y + 1.5, x - 3.0 + more - 6.0, y + row - 1.5], t, "More", false, super::KEY_MORE, &mut hits);
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::panel::testing::Words;
    use super::*;
    use crate::pointer::testing::mid;

    fn chrome(way: Way) -> Chrome {
        let sheet = panel::Sheet { way, kinds: panel::KINDS.map(|k| (k, true, 3)).to_vec(), level: Some(20), ..Default::default() };
        Chrome { corners: [[-106.0, 0.0], [746.0, 448.0]], title: "Tunaria: Freeport (North)".into(), names: Vec::new(), progress: Some((3, 175)), sheet: Some(sheet), way, pointer: None, notice: None, travel: false, town: false }
    }

    /// A mouse's, a pad's and a finger's, in a wide window and a phone's tall
    /// one: the buttons and the words stay inside the window, and a mouse or a
    /// finger has Close, both zooms, Find me, Change map and More.
    #[test]
    fn everything_stays_in_the_window() {
        for corners in [[[-106.0, 0.0], [746.0, 448.0]], [[0.0, -470.0], [640.0, 918.0]], [[0.0, 0.0], [640.0, 448.0]]] {
            for way in [Way::Mouse, Way::Pad, Way::Touch] {
                let c = Chrome { corners, notice: Some("Sent for a GM's approval.".into()), pointer: Some("x 25300, z 15200".into()), town: true, travel: true, ..chrome(way) };
                let mut pen = Words::default();
                let (hits, _) = draw(&mut pen, &c);
                for (r, w) in &pen.0 {
                    assert!(r[0] >= corners[0][0] && r[2] <= corners[1][0] && r[1] >= corners[0][1] && r[3] <= corners[1][1], "{way:?} {w}: {r:?} in {corners:?}");
                }
                for (r, k) in &hits {
                    assert!(r[0] as f32 >= corners[0][0] && r[2] as f32 <= corners[1][0], "{way:?} {k}: {r:?}");
                }
                if way != Way::Pad {
                    for k in [key::TRIANGLE, super::super::KEY_IN, super::super::KEY_OUT, super::super::KEY_FIND, super::super::KEY_PLACES, super::super::KEY_MORE] {
                        assert!(hits.iter().any(|h| h.1 == k), "{way:?} {k}");
                    }
                }
            }
        }
    }

    /// The chrome's footprint covers the title, Close, the list and the help;
    /// the middle is the map's. With the list hidden its place is the map's
    /// (the control) and a button shows it again. The band clear of the chrome
    /// runs from under the title to over the help.
    #[test]
    fn the_chrome_says_where_it_goes() {
        let c = chrome(Way::Mouse);
        let pen = Words::default();
        let at = |rects: &[[f32; 4]], x: f32, y: f32| rects.iter().any(|r| (r[0]..r[2]).contains(&x) && (r[1]..r[3]).contains(&y));
        let rects = footprint(&pen, &c);
        assert!(at(&rects, -80.0, 14.0) && at(&rects, 730.0, 14.0) && at(&rects, 0.0, 300.0) && at(&rects, 150.0, 436.0));
        assert!(!at(&rects, 320.0, 224.0), "the middle");
        let band = clear_band(&rects, c.corners);
        assert!(band[0] > 20.0 && band[0] < 60.0 && band[1] > 380.0 && band[1] < 440.0, "{band:?}");
        let hidden = Chrome { sheet: None, ..chrome(Way::Mouse) };
        assert!(!at(&footprint(&pen, &hidden), 0.0, 300.0), "the control");
        let (hits, _) = draw(&mut Words::default(), &hidden);
        assert!(hits.iter().any(|h| h.1 == super::super::KEY_LIST));
        assert_eq!(clear_band(&[], c.corners), [0.0, 448.0]);
    }

    /// Each button is where it was drawn, and a pointer there presses its key;
    /// a pointer between the list's rows presses the list (the map under it
    /// left alone), one on the map none.
    #[test]
    fn a_pointer_presses_the_button_under_it() {
        let (hits, _) = draw(&mut Words::default(), &chrome(Way::Mouse));
        let map = super::super::Map { buttons: hits.clone(), ..Default::default() };
        for &(r, k) in hits.iter().filter(|h| h.1 != super::super::KEY_PANEL) {
            assert_eq!(map.point(mid(r), false), vec![k]);
        }
        assert_eq!(map.point([0.0, 400.0], false), vec![super::super::KEY_PANEL]);
        assert!(map.point([320.0, 224.0], false).is_empty(), "the map itself");
        let close = hits.iter().find(|h| h.1 == key::TRIANGLE).unwrap().0;
        assert_eq!(map.point([close[2] as f32 + 3.0, mid(close)[1]], true), vec![key::TRIANGLE], "a finger's slop");
        assert!(map.point([close[2] as f32 + 3.0, mid(close)[1]], false).is_empty());
    }

    /// A tap on a switch over the phone's own pad is the switch's: the camps
    /// hidden, no waypoint put; canceled or dragged, nothing.
    #[test]
    fn tapping_a_switch_above_the_phone_pad_turns_it() {
        use crate::touch::Phase;
        use render::ui::{frame_from_window, window_from_frame};
        crate::settings::testing::reset(false);
        let size = (844, 390);
        let mut c = chrome(Way::Touch);
        c.corners = [[0.0, 0.0], [size.0 as f32, size.1 as f32]].map(|p| frame_from_window(size, p));
        let (buttons, _) = draw(&mut Words::default(), &c);
        let camps = buttons.iter().find(|b| b.1 == super::super::KEY_KIND + 2).unwrap().0;
        let at = window_from_frame(size, mid(camps));
        let mut map = super::super::Map { open: true, buttons, ..Default::default() };
        for phase in [Phase::Started, Phase::Ended] {
            assert!(map.touch_button(1, phase, at, size));
        }
        assert!(!panel::Kind::Camps.on(), "the tap turns it");
        for (phase, at) in [(Phase::Started, at), (Phase::Cancelled, at), (Phase::Started, at), (Phase::Moved, [at[0], at[1] + 50.0]), (Phase::Ended, at)] {
            assert!(map.touch_button(2, phase, at, size));
        }
        assert!(!panel::Kind::Camps.on(), "canceled or dragged: left alone");
        assert!(!map.touch_button(4, Phase::Started, [500.0, 200.0], size), "the map still pans and pinches");
        crate::settings::testing::reset(false);
    }
}
