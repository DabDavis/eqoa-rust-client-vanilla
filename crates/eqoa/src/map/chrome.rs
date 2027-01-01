//! What the map draws over its picture, in the game's look: the area names
//! (`DrawCenteredStringEx`'s shadowed words), the title (the world and the
//! player's area, as the start menu's location line has it), the buttons, the
//! legend and the build's progress, each on `VIWndGoto`'s panel (atlas 61
//! stretched at 0.75, the game's own map-like window, its GM teleport). Laid
//! out against the window's edges in the frame's units; a pointer finds the
//! buttons where they were drawn (`draw`'s answer) and the legend's pad
//! glyphs where the raster noted them.

use crate::pointer::key;
use vi::ui::{Raster, Vui, wide};

/// The buttons, right to left from the top right corner: their words and
/// the pad's keys they press (Suggest, L3's: a community marker, `community`).
/// Level: the camp level filter (petition 3889, `Map::camp_level`).
pub const BUTTONS: [(&str, i32); 7] = [("Close", key::TRIANGLE), ("+", key::R1), ("-", key::L1), ("Center", key::CROSS), ("Suggest", key::L3), ("Places", super::KEY_PLACES), ("Level", super::KEY_LEVEL)];

/// The legend for the pad: the inline glyphs (△ 65, ✕ 66, □ 67, ○ 68, L1
/// 185, R1 187, L3 214) and what each does.
const PAD_LEGEND: [(i32, &str); 11] = [(65, "Close"), (66, "Center"), (67, "Waypoint"), (68, "Markers"), (189, "Towns"), (190, "Places"), (214, "Suggest"), (185, ""), (187, "Zoom"), (-1, "Sticks, drag, pinch: pan and zoom"), (-1, "Tap: waypoint")];
const KEY_LEGEND: [&str; 10] = ["M Close", "Space Center", "+ - or wheel Zoom", "Arrows, WASD or drag Pan", "Click or Q Waypoint", "X Markers", "T Towns", "P Places", "N Suggest", "L Camp level"];
/// The legend while the list of places is up (`places`), in place of the
/// map's: how it is moved through, taken from and closed.
const PAD_LEGEND_PLACES: [(i32, &str); 3] = [(-1, "Up, down: a place"), (66, "Show it"), (65, "Close the list")];
const KEY_LEGEND_PLACES: [&str; 3] = ["Up, down: a place", "Enter or click Show it", "Escape or P Close the list"];
/// The legend while the Quests list is up (`quests::FilterList`).
const PAD_LEGEND_QUESTS: [(i32, &str); 3] = [(-1, "Up, down: a filter"), (66, "Choose it"), (65, "Close the list")];
const KEY_LEGEND_QUESTS: [&str; 3] = ["Up, down: a filter", "Enter or click Choose it", "Escape or J Close the list"];
/// In a group, the legend's words for the waypoint keys, the group's beside
/// the player's own (`group_waypoint`): □ held, a finger held, O or a click
/// with Shift.
const PAD_LEGEND_GROUP: (i32, &str) = (67, "Waypoint, held: the group's");
const TAP_LEGEND_GROUP: &str = "Tap: waypoint, hold: the group's";
const KEY_LEGEND_GROUP: &str = "O, Q held or Shift+click Group waypoint";
/// A GM's, while the server offers travel by the map (`Map::travel`): the
/// click that asks for it, ⌘ on a Mac.
#[cfg(target_os = "macos")]
pub const LEGEND_TRAVEL: &str = "Cmd+click Travel here";
#[cfg(not(target_os = "macos"))]
pub const LEGEND_TRAVEL: &str = "Ctrl+click Travel here";

pub const NAME: [f32; 4] = [1.0, 0.97, 0.85, 1.0];
/// The community list's answer under the title: the game's gold words.
const NOTICE: [f32; 4] = [1.0, 0.82, 0.25, 1.0];
/// A button's words while what it shows is hidden.
const DIM: [f32; 4] = [0.55, 0.53, 0.48, 1.0];
const PANEL: i32 = 61;

/// What the chrome shows.
pub struct Chrome {
    /// the window's corners (top left, bottom right) as frame points
    pub corners: [[f32; 2]; 2],
    pub title: String,
    /// the cells' names and their middles, frame points
    pub names: Vec<([f32; 2], String)>,
    /// a keyboard is in use: its keys in the legend, else the pad's glyphs
    pub keyboard: bool,
    /// zones on the map, of how many, while it is being drawn
    pub progress: Option<(usize, usize)>,
    /// while a server offers quest marks (`quests`): whether they are shown,
    /// for their button and the legend's R3 (J on a keyboard)
    pub quests: Option<bool>,
    /// the quest filter shown (`quests::Filter`'s label), none for every
    /// quest: a line under the title names it, in the lit camps' gold
    /// (`quest_filter_line`)
    pub quest_filter: Option<&'static str>,
    /// the Quests list, while it is up (`quests::FilterList`): its rows as
    /// the list of places' are drawn, each row's hit `KEY_QUEST_ROW` past
    pub quest_list: Option<Places>,
    /// the world's place under the pointer (or a pad's cross once the map is
    /// panned), as words, under the title (F3 20261026-090726, a player's
    /// ask: "X, Y coordinates of cursor position displayed on map")
    pub pointer: Option<String>,
    /// what the community's list answered a suggestion, for a while
    /// (`community::Community::notice_now`), under the title in gold
    pub notice: Option<String>,
    /// in a group: the legend names the group's waypoint (`group_waypoint`)
    pub group: bool,
    /// a GM's, offered travel by the map: the legend names its click
    /// (`LEGEND_TRAVEL`)
    pub travel: bool,
    /// the list of places, while it is up (`places`)
    pub places: Option<Places>,
    /// opened on the player's town (Town Map First, `Map::show`): M (✕ on a
    /// pad) is the world's view, said in the legend
    pub town: bool,
    /// the camp level filter's line under the title, while one is set
    /// (petition 3889), in the lit camps' gold
    pub filter: Option<String>,
}

/// The list of places as the chrome draws it: each row's words and whether
/// it is what the map shows, the selected row and the first shown.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub rows: Vec<(String, bool)>,
    pub sel: usize,
    pub top: usize,
}

/// The list's selected row's words, and a row that is what the map shows.
const SELECTED: [f32; 4] = [1.0, 0.82, 0.25, 1.0];
const CURRENT: [f32; 4] = [0.6, 0.9, 1.0, 1.0];

/// The quest filter's line under the title while one is shown with the
/// marks ("Quests: Spells (J or Quests to change)"), none for every quest or
/// with the marks hidden.
pub fn quest_filter_line(c: &Chrome) -> Option<String> {
    let f = c.quest_filter.filter(|_| c.quests == Some(true))?;
    Some(format!("Quests: {f} ({}Quests to change)", if c.keyboard { "J or " } else { "" }))
}

/// A panel the size of `w` x `h` at `at` (VIWndGoto's).
pub fn panel(vui: &Vui, r: &mut dyn Raster, at: [i32; 2], w: i32, h: i32) {
    vui.stretch_blit_ex(r, PANEL, at, [w, h], 3, 0.75);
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

/// Where `draw` will put the chrome's pieces (frame rects x0, y0, x1, y1:
/// every panel, word and glyph, 4 more each way), laid out against raster
/// `r`'s font: for what keeps clear of it (the towns' names, a card), drawn
/// before it.
pub fn footprint(r: &dyn Raster, vui: &Vui, c: &Chrome) -> Vec<[f32; 4]> {
    struct Measure<'a> {
        r: &'a dyn Raster,
        rects: Vec<[f32; 4]>,
    }
    impl Measure<'_> {
        fn note(&mut self, at: [i32; 2], size: [i32; 2]) {
            let e = 4.0;
            self.rects.push([at[0] as f32 - e, at[1] as f32 - e, (at[0] + size[0]) as f32 + e, (at[1] + size[1]) as f32 + e]);
        }
    }
    impl Raster for Measure<'_> {
        fn blit(&mut self, _: u32, _: u32, at: [i32; 2], _: [i32; 2], b: [i32; 2], _: i32, _: f32) {
            self.note(at, b);
        }
        fn stretch_blit(&mut self, _: u32, _: u32, at: [i32; 2], size: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {
            self.note(at, size);
        }
        fn fill_fan(&mut self, _: [f32; 4], corners: [[i32; 2]; 4]) {
            self.note(corners[0], [corners[2][0] - corners[0][0], corners[2][1] - corners[0][1]]);
        }
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, at: [i32; 2], _: [f32; 4], s: &[u16]) {
            let size = [self.r.string_width(s).max(0), self.r.point_size()];
            self.note(at, size);
        }
        fn draw_centered_string(&mut self, at: [i32; 2], _: [f32; 4], s: &[u16], mode: u32) {
            let (w, h) = (self.r.string_width(s).max(0), self.r.point_size());
            let x = if mode == 1 { at[0] } else { at[0] - w / 2 };
            let y = if mode == 2 { at[1] } else { at[1] - h / 2 };
            self.note([x, y], [w, h]);
        }
        fn string_width(&self, s: &[u16]) -> i32 {
            self.r.string_width(s)
        }
        fn point_size(&self) -> i32 {
            self.r.point_size()
        }
        fn viewport(&self) -> [i32; 4] {
            self.r.viewport()
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }
    let mut m = Measure { r, rects: Vec::new() };
    draw(&mut m, vui, c);
    m.rects
}

/// The band between the chrome's top and its foot (frame y: under the
/// lowest piece above the middle, over the highest below it) out of
/// `footprint`'s rects, within the window's corners.
pub fn clear_band(rects: &[[f32; 4]], corners: [[f32; 2]; 2]) -> [f32; 2] {
    let mid = (corners[0][1] + corners[1][1]) / 2.0;
    let top = rects.iter().filter(|r| r[3] < mid).map(|r| r[3]).fold(corners[0][1], f32::max);
    let foot = rects.iter().filter(|r| r[1] > mid).map(|r| r[1]).fold(corners[1][1], f32::min);
    [top, foot]
}

/// Draws the chrome over everything; where its buttons went, with their
/// keys. In a window too narrow for a row, the title goes under the buttons
/// and the legend onto as many lines as it needs, from the foot up.
pub fn draw(r: &mut dyn Raster, vui: &Vui, c: &Chrome) -> Vec<Button> {
    let mut hits = Vec::new();
    let [tl, br] = c.corners.map(|p| [p[0].round() as i32, p[1].round() as i32]);
    let (m, line) = (8, r.point_size() + 6);
    let avail = br[0] - tl[0] - 2 * m;
    // the buttons, top right
    let mut x = br[0] - m;
    for (label, k) in BUTTONS {
        let s = wide(label);
        let bw = (r.string_width(&s).max(0) + 16).max(line + 4);
        let at = [x - bw, tl[1] + m];
        panel(vui, r, at, bw, line);
        vui.draw_centered_string_ex(r, &s, at[0] + bw / 2, at[1] + line / 2, NAME, 0, true);
        hits.push(([at[0], at[1], at[0] + bw, at[1] + line], k));
        x = at[0] - 6;
    }
    // the quest marks' button, while a server sends them: dim while hidden
    if let Some(shown) = c.quests {
        let s = wide("Quests");
        let bw = r.string_width(&s).max(0) + 16;
        let at = [x - bw, tl[1] + m];
        panel(vui, r, at, bw, line);
        vui.draw_centered_string_ex(r, &s, at[0] + bw / 2, at[1] + line / 2, if shown { NAME } else { DIM }, 0, true);
        hits.push(([at[0], at[1], at[0] + bw, at[1] + line], key::R3));
        x = at[0] - 6;
    }
    // the title, top left (under the buttons when they would meet), and the
    // build's progress under it
    let s = wide(&c.title);
    let tw = r.string_width(&s).max(0);
    let mut y = tl[1] + m;
    if tl[0] + m + tw + 12 > x {
        y += line + 4;
    }
    panel(vui, r, [tl[0] + m, y], tw + 12, line);
    vui.draw_string_ex(r, &s, tl[0] + m + 6, y + 3, NAME, true);
    let mut y = y;
    let lines = [c.progress.map(|(done, of)| format!("Drawing the map: {done} of {of} areas")), c.pointer.clone()].into_iter().flatten().map(|w| (w, NAME));
    let quest_filter = quest_filter_line(c).map(|n| (n, super::markers::LIT));
    for (words, color) in lines.chain(c.filter.clone().map(|n| (n, super::markers::LIT))).chain(quest_filter).chain(c.notice.clone().map(|n| (n, NOTICE))) {
        let s = wide(&words);
        let tw = r.string_width(&s).max(0);
        y += line + 4;
        panel(vui, r, [tl[0] + m, y], tw + 12, line);
        vui.draw_string_ex(r, &s, tl[0] + m + 6, y + 3, color, true);
    }
    // the list of places under them (`places`), or the Quests list
    // (`quests::FilterList`): one panel as wide as its widest row, the rows
    // shown from `top`, each a hit of its own
    for (list, row_key) in [(&c.places, super::KEY_PLACE_ROW), (&c.quest_list, super::KEY_QUEST_ROW)] {
        let Some(p) = list else { continue };
        let shown: Vec<(usize, &(String, bool))> = p.rows.iter().enumerate().skip(p.top).take(super::places::SHOWN).collect();
        let more = (p.top > 0, p.top + super::places::SHOWN < p.rows.len());
        let wide_rows: Vec<Vec<u16>> = shown.iter().map(|(_, (w, _))| wide(w)).collect();
        let lw = wide_rows.iter().map(|s| r.string_width(s).max(0)).max().unwrap_or(0).max(r.string_width(&wide("Where I am")).max(0)) + 28;
        y += line + 4;
        let rows_h = shown.len() as i32 * line + if more.0 { line / 2 } else { 0 } + if more.1 { line / 2 } else { 0 };
        panel(vui, r, [tl[0] + m, y], lw, rows_h + 8);
        let mut ry = y + 4;
        if more.0 {
            vui.draw_string_ex(r, &wide("..."), tl[0] + m + 14, ry - 4, DIM, true);
            ry += line / 2;
        }
        for ((i, (_, current)), s) in shown.iter().zip(&wide_rows) {
            let selected = *i == p.sel;
            let color = if selected { SELECTED } else if *current { CURRENT } else { NAME };
            if selected {
                vui.draw_string_ex(r, &wide(">"), tl[0] + m + 4, ry + 3, SELECTED, true);
            }
            vui.draw_string_ex(r, s, tl[0] + m + 14, ry + 3, color, true);
            hits.push(([tl[0] + m, ry, tl[0] + m + lw, ry + line], row_key + *i as i32));
            ry += line;
        }
        if more.1 {
            vui.draw_string_ex(r, &wide("..."), tl[0] + m + 14, ry - 4, DIM, true);
        }
    }
    // the legend: its pieces (a glyph or none, and words) in lines that fit
    let list_up = c.places.is_some() || c.quest_list.is_some();
    let mut pieces: Vec<(i32, &str)> = match (c.keyboard, c.places.is_some(), c.quest_list.is_some()) {
        (true, false, false) => KEY_LEGEND.iter().map(|s| (-1, *s)).collect(),
        (false, false, false) => PAD_LEGEND.to_vec(),
        (true, true, _) => KEY_LEGEND_PLACES.iter().map(|s| (-1, *s)).collect(),
        (false, true, _) => PAD_LEGEND_PLACES.to_vec(),
        (true, false, true) => KEY_LEGEND_QUESTS.iter().map(|s| (-1, *s)).collect(),
        (false, false, true) => PAD_LEGEND_QUESTS.to_vec(),
    };
    if c.town && !list_up {
        // the town's map: M (✕) goes to the world's
        for p in &mut pieces {
            if p.1 == "M Close" {
                p.1 = "M World map";
            } else if *p == PAD_LEGEND[1] {
                p.1 = "World map";
            }
        }
    }
    if list_up {
        // the list's keys alone
    } else if c.group {
        // the group's waypoint beside the player's own
        if c.keyboard {
            let at = pieces.iter().position(|p| p.1.ends_with("Waypoint")).map_or(pieces.len(), |i| i + 1);
            pieces.insert(at, (-1, KEY_LEGEND_GROUP));
        } else {
            for p in &mut pieces {
                if *p == PAD_LEGEND[2] {
                    *p = PAD_LEGEND_GROUP;
                } else if p.1 == "Tap: waypoint" {
                    p.1 = TAP_LEGEND_GROUP;
                }
            }
        }
    }
    if c.travel && !list_up {
        // a GM's: after the waypoints' keys, a keyboard's and a pad's alike
        // (a mouse goes with either)
        let at = pieces.iter().rposition(|p| p.1.contains("aypoint")).map_or(pieces.len(), |i| i + 1);
        pieces.insert(at, (-1, LEGEND_TRAVEL));
    }
    if c.quests.is_some() && !list_up {
        // after the towns' key (R3's glyph, 215, inline)
        let at = pieces.iter().position(|p| p.1.ends_with("Towns")).map_or(pieces.len(), |i| i + 1);
        pieces.insert(at, if c.keyboard { (-1, "J Quests") } else { (215, "Quests") });
    }
    let width = |r: &dyn Raster, (g, s): (i32, &str)| if g >= 0 { vui.entry(g).uv1[0] + 2 } else { 0 } + r.string_width(&wide(s)).max(0) + 12;
    let mut lines: Vec<Vec<(i32, &str)>> = vec![Vec::new()];
    let mut used = 0;
    for p in pieces {
        let w = width(r, p);
        if used + w > avail && !lines.last().unwrap().is_empty() {
            lines.push(Vec::new());
            used = 0;
        }
        used += w;
        lines.last_mut().unwrap().push(p);
    }
    for (k, pieces) in lines.iter().enumerate() {
        let y = br[1] - m - line - (lines.len() - 1 - k) as i32 * (line + 4);
        let w: i32 = pieces.iter().map(|p| width(r, *p)).sum();
        panel(vui, r, [tl[0] + m, y], w + 6, line);
        let mut x = tl[0] + m + 6;
        for &(glyph, label) in pieces {
            if glyph >= 0 {
                let e = vui.entry(glyph);
                vui.blit(r, glyph, [x, y + (line - e.uv1[1]) / 2]);
                x += e.uv1[0] + 2;
            }
            let s = wide(label);
            vui.draw_string_ex(r, &s, x, y + 3, NAME, true);
            x += r.string_width(&s).max(0) + 12;
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, mid, vui};

    /// In a phone's tall window (frame units 640 wide) the legend breaks into
    /// lines that each fit, the foot's last, and the buttons stay inside the
    /// window; in a wide one it is one line. The control: the wide window's
    /// one line is wider than the narrow window.
    #[test]
    fn a_narrow_window_breaks_the_legend_into_lines() {
        #[derive(Default)]
        struct Panels(Vec<[i32; 4]>);
        impl crate::ui::Layout for Panels {}
        impl Raster for Panels {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, at: [i32; 2], size: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {
                self.0.push([at[0], at[1], at[0] + size[0], at[1] + size[1]]);
            }
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
            // ArialUI's letters run about 12 frame pixels with their gap
            fn string_width(&self, s: &[u16]) -> i32 {
                s.len() as i32 * 12
            }
            fn point_size(&self) -> i32 {
                16
            }
            fn viewport(&self) -> [i32; 4] {
                [0, 0, 640, 448]
            }
            fn set_viewport(&mut self, _: [i32; 4]) {}
        }
        // a stand-in atlas: every entry 61 (the panel) of surface 1, so panels draw
        let atlas: Vec<vi::ui::UiTexEntry> = (0..252).map(|i| vi::ui::UiTexEntry { x00: i, uv0: [0, 0], uv1: [16, 16], ..Default::default() }).collect();
        let v = vi::ui::Vui::new(Default::default(), Default::default(), atlas);
        let tall = Chrome { corners: [[0.0, -470.0], [640.0, 918.0]], ..chrome(false) };
        let mut r = Panels::default();
        let hits = draw(&mut r, &v, &tall);
        let foot: Vec<&[i32; 4]> = r.0.iter().filter(|p| p[1] > 600).collect();
        assert!(foot.len() >= 2, "{} lines: {foot:?}", foot.len());
        assert!(foot.iter().all(|p| p[2] <= 640 - 8 + 6), "each line inside the window: {foot:?}");
        assert!(hits.iter().all(|h| h.0[0] >= 0 && h.0[2] <= 640), "{hits:?}");
        let mut w = Panels::default();
        draw(&mut w, &v, &Chrome { corners: [[-400.0, 0.0], [1040.0, 448.0]], ..chrome(false) });
        let one: Vec<&[i32; 4]> = w.0.iter().filter(|p| p[1] > 380).collect();
        assert_eq!(one.len(), 1, "a wide window's one line");
        assert!(one[0][2] - one[0][0] > 640 - 16, "the control: wider than the narrow window");
    }

    fn chrome(keyboard: bool) -> Chrome {
        Chrome { corners: [[-106.0, 0.0], [746.0, 448.0]], title: "Tunaria: Freeport (North)".into(), names: Vec::new(), keyboard, progress: Some((3, 175)), quests: None, quest_filter: None, quest_list: None, pointer: None, notice: None, group: false, travel: false, places: None, town: false, filter: None }
    }

    /// The chrome's footprint covers its title (top left), its buttons (top
    /// right) and its legend (the foot), and the band clear of it runs from
    /// under the title's progress line to over the legend; the control: with
    /// no chrome the band is the whole window.
    #[test]
    fn the_chrome_says_where_it_goes() {
        let c = chrome(true);
        let rects = footprint(&NullRaster, &vui(), &c);
        let at = |x: f32, y: f32| rects.iter().any(|r| (r[0]..r[2]).contains(&x) && (r[1]..r[3]).contains(&y));
        // the title's words at (-90, 11), "Close" right, "M Close" at the foot
        assert!(at(-80.0, 16.0) && at(730.0, 16.0) && at(-80.0, 430.0), "title, buttons, legend: {rects:?}");
        assert!(!at(320.0, 224.0), "nothing in the middle");
        let band = clear_band(&rects, c.corners);
        assert!(band[0] > 40.0 && band[1] < 420.0 && band[0] < band[1], "{band:?}");
        let hits = draw(&mut NullRaster, &vui(), &c);
        for (r, _) in hits {
            assert!(at(r[0] as f32 + 1.0, r[1] as f32 + 1.0), "button {r:?} in it");
        }
        assert_eq!(clear_band(&[], c.corners), [0.0, 448.0], "the control");
    }

    /// Each button is where it was drawn, against the window's top right
    /// corner (here a 16:9 window's, past the frame's side), and a pointer
    /// there presses its key; a pointer elsewhere presses none. The control:
    /// the map with no buttons noted finds nothing at the Close button.
    #[test]
    fn a_pointer_presses_the_button_under_it() {
        let hits = draw(&mut NullRaster, &vui(), &chrome(true));
        let mut map = super::super::Map::default();
        let close = hits.iter().find(|h| h.1 == key::TRIANGLE).unwrap().0;
        assert!(close[2] <= 746 - 8 && close[2] > 640, "against the window's right side, past the frame's: {close:?}");
        assert!(map.point(mid(close), false).is_empty(), "the control: no buttons noted");
        map.buttons = hits.clone();
        assert_eq!(map.point(mid(close), false), vec![key::TRIANGLE]);
        for &(r, k) in &hits {
            assert_eq!(map.point(mid(r), false), vec![k]);
        }
        assert_eq!(hits.len(), BUTTONS.len());
        assert!(map.point([320.0, 224.0], false).is_empty(), "the map itself");
        // a finger's slop reaches a button just missed
        assert_eq!(map.point([close[2] as f32 + 3.0, mid(close)[1]], true), vec![key::TRIANGLE]);
        assert!(map.point([close[2] as f32 + 3.0, mid(close)[1]], false).is_empty());
    }

    /// What the community's list answered goes under the title, the
    /// pointer's place too, and the chrome's footprint has it; the legend
    /// names the Suggest key (N, a pad's L3). The control: no notice, no
    /// line there.
    #[test]
    fn the_notice_goes_under_the_title() {
        let with = Chrome { notice: Some("Sent for a GM's approval.".into()), pointer: Some("x 1, z 2".into()), ..chrome(true) };
        let rects = footprint(&NullRaster, &vui(), &with);
        let without = footprint(&NullRaster, &vui(), &Chrome { pointer: Some("x 1, z 2".into()), ..chrome(true) });
        let low = |rs: &[[f32; 4]]| rs.iter().filter(|r| r[0] < 0.0 && r[1] < 224.0).map(|r| r[3]).fold(0.0, f32::max);
        assert!(low(&rects) > low(&without) + 10.0, "a line more under the title: {} {}", low(&rects), low(&without));
        assert!(KEY_LEGEND.contains(&"N Suggest") && PAD_LEGEND.contains(&(214, "Suggest")));
        assert!(BUTTONS.contains(&("Suggest", key::L3)));
    }

    #[test]
    fn tapping_quests_above_the_phone_pad_toggles_the_marks() {
        use crate::touch::{Opts, Phase, TouchPad};
        use render::ui::{frame_from_window, window_from_frame};

        let size = (844, 390);
        let mut c = chrome(false);
        c.corners = [[0.0, 0.0], [size.0 as f32, size.1 as f32]].map(|p| frame_from_window(size, p));
        c.quests = Some(false);
        let buttons = draw(&mut NullRaster, &vui(), &c);
        let rect = buttons.iter().find(|b| b.1 == key::R3).unwrap().0;
        let start = crate::touch::layout(size, &Opts::default()).buttons.into_iter()
            .find(|b| b.bit == crate::input::bit::START).unwrap();
        // The point on the visible Quests button nearest the underlying Start button.
        let centre = frame_from_window(size, start.at);
        let at = window_from_frame(size, [
            centre[0].clamp(rect[0] as f32 + 1., rect[2] as f32 - 1.),
            centre[1].clamp(rect[1] as f32 + 1., rect[3] as f32 - 1.),
        ]);
        assert!((at[0] - start.at[0]).hypot(at[1] - start.at[1]) < start.r, "fixture must overlap: {at:?} {start:?}");
        let mut map = super::super::Map { open: true, buttons, ..Default::default() };
        let mut pad = TouchPad::new(true);
        pad.window = true;
        let saved = crate::settings::client();
        crate::settings::set_client(crate::settings::ClientOptions { quest_helper: true, quest_markers: false, ..saved });
        for phase in [Phase::Started, Phase::Ended] {
            if !map.touch_button(1, phase, at, size) {
                pad.touch(1, phase, at, web_time::Instant::now(), size);
            }
        }
        assert!(crate::settings::quest_markers(), "the tap must turn on quest marks");
        assert!(pad.take_clicks().is_empty(), "a handled map tap cannot also place a waypoint");
        assert!(map.touch_button(2, Phase::Started, at, size));
        assert!(map.touch_button(2, Phase::Cancelled, at, size));
        assert!(map.touch_button(3, Phase::Started, at, size));
        assert!(map.touch_button(3, Phase::Moved, [at[0], at[1] + 50.], size));
        assert!(map.touch_button(3, Phase::Ended, at, size));
        assert!(crate::settings::quest_markers(), "canceling or dragging must leave the button alone");
        assert!(!map.touch_button(4, Phase::Started, [400., 200.], size), "the map still receives pan and pinch");
        crate::settings::set_client(saved);
    }

    /// Heirloom 5010: the map's buttons in window pixels, what the touch pad
    /// drawn over the map leaves clear: Quests over the phone pad's Start
    /// covers it, and every tap `touch_button` owns lies in one. Shut: none.
    #[test]
    fn the_map_buttons_rects_are_where_its_taps_are() {
        use crate::touch::Opts;
        use render::ui::frame_from_window;

        let size = (844, 390);
        let mut c = chrome(false);
        c.corners = [[0.0, 0.0], [size.0 as f32, size.1 as f32]].map(|p| frame_from_window(size, p));
        c.quests = Some(false);
        let buttons = draw(&mut NullRaster, &vui(), &c);
        let mut map = super::super::Map { open: true, buttons, ..Default::default() };
        let rects = map.button_rects(size);
        assert_eq!(rects.len(), map.buttons.len());
        let inside = |p: [f32; 2]| rects.iter().any(|r| p[0] >= r[0] && p[0] < r[2] && p[1] >= r[1] && p[1] < r[3]);
        for r in &rects {
            let mid = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
            assert!(map.touch_button(9, crate::touch::Phase::Started, mid, size), "{r:?}: a tap inside is the map's");
            map.touch_button(9, crate::touch::Phase::Cancelled, mid, size);
        }
        let start = crate::touch::layout(size, &Opts::default()).buttons.into_iter().find(|b| b.bit == crate::input::bit::START).unwrap();
        let near = rects.iter().any(|r| start.at[0] + start.r > r[0] && start.at[0] - start.r < r[2] && start.at[1] + start.r > r[1] && start.at[1] - start.r < r[3]);
        assert!(near, "the fixture: Quests overlaps Start");
        assert!(!inside([400., 200.]));
        map.open = false;
        assert!(map.button_rects(size).is_empty());
    }

    /// While a server offers quest marks the chrome has their button, R3's
    /// (hidden or shown), left of the others and pressed where drawn; the
    /// control: with none, no R3 anywhere.
    #[test]
    fn the_quest_marks_button_is_there_only_with_marks() {
        for shown in [true, false] {
            let hits = draw(&mut NullRaster, &vui(), &Chrome { quests: Some(shown), ..chrome(true) });
            let quests = hits.iter().find(|h| h.1 == key::R3).expect("the marks' button").0;
            assert!(hits.iter().filter(|h| h.1 != key::R3).all(|h| h.0[0] > quests[2]), "left of the others: {hits:?}");
            let mut map = super::super::Map { buttons: hits.clone(), ..Default::default() };
            assert_eq!(map.point(mid(quests), false), vec![key::R3]);
            map.buttons.clear();
        }
        assert!(draw(&mut NullRaster, &vui(), &chrome(true)).iter().all(|h| h.1 != key::R3), "no marks, no button");
    }

    /// The Quests list (a server that takes a filter) is drawn as the list of
    /// places is, each row a hit of its own past `KEY_QUEST_ROW`, with its
    /// own legend; a line under the title names the filter shown, the button
    /// saying "Quests" as ever. The controls: the list down, no row hits and
    /// the map's legend; every quest, or the marks hidden, no filter line.
    #[test]
    fn the_quests_list_and_the_filter_on_its_button() {
        #[derive(Default)]
        struct Words(Vec<String>);
        impl crate::ui::Layout for Words {}
        impl Raster for Words {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16]) {
                self.0.push(String::from_utf16_lossy(s));
            }
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16], _: u32) {
                self.0.push(String::from_utf16_lossy(s));
            }
            fn string_width(&self, s: &[u16]) -> i32 {
                s.len() as i32 * 12
            }
            fn point_size(&self) -> i32 {
                16
            }
            fn viewport(&self) -> [i32; 4] {
                [0, 0, 640, 448]
            }
            fn set_viewport(&mut self, _: [i32; 4]) {}
        }
        use super::super::quests::{row_label, rows, Filter, Row};
        let list = Places { rows: rows().into_iter().map(|r| (row_label(r).to_string(), r == Row::Show(Filter::Spells))).collect(), sel: 1, top: 0 };
        for keyboard in [true, false] {
            let c = Chrome { quests: Some(true), quest_filter: Some(Filter::Spells.label()), quest_list: Some(list.clone()), ..chrome(keyboard) };
            let hits = draw(&mut NullRaster, &vui(), &c);
            let rows_hit: Vec<i32> = hits.iter().map(|h| h.1).filter(|k| (super::super::KEY_QUEST_ROW..super::super::KEY_QUEST_ROW + 100).contains(k)).collect();
            assert_eq!(rows_hit, (0..8).map(|i| super::super::KEY_QUEST_ROW + i).collect::<Vec<_>>());
            let mut w = Words::default();
            draw(&mut w, &vui(), &c);
            let line = if keyboard { "Quests: Spells (J or Quests to change)" } else { "Quests: Spells (Quests to change)" };
            assert!(w.0.iter().any(|s| s == line) && w.0.iter().any(|s| s == "Quests") && w.0.iter().any(|s| s == "Hunt & Gather") && w.0.iter().any(|s| s == "Weres & Vampires") && w.0.iter().any(|s| s == "Hide Quests"), "{:?}", w.0);
            let legend = if keyboard { KEY_LEGEND_QUESTS[2] } else { PAD_LEGEND_QUESTS[2].1 };
            assert!(w.0.iter().any(|s| s == legend), "its legend: {:?}", w.0);
            // the control: down
            let mut w = Words::default();
            let hits = draw(&mut w, &vui(), &Chrome { quest_list: None, ..c });
            assert!(hits.iter().all(|h| h.1 < super::super::KEY_QUEST_ROW), "no rows");
            assert!(!w.0.iter().any(|s| s == legend) && w.0.iter().any(|s| s.contains("aypoint")), "the map's legend: {:?}", w.0);
        }
        for (shown, filter) in [(true, None), (false, Some(Filter::Spells.label()))] {
            let mut w = Words::default();
            draw(&mut w, &vui(), &Chrome { quests: Some(shown), quest_filter: filter, ..chrome(true) });
            assert!(w.0.iter().any(|s| s == "Quests") && !w.0.iter().any(|s| s.starts_with("Quests:")), "{:?}", w.0);
        }
        // the button keeps its width whatever the filter (the controls' own)
        let width = |f| draw(&mut NullRaster, &vui(), &Chrome { quests: Some(true), quest_filter: f, ..chrome(true) }).into_iter().find(|h| h.1 == key::R3).map(|h| h.0[2] - h.0[0]);
        assert_eq!(width(Some(Filter::Epic.label())), width(None));
    }

    /// In a group the legend names the group's waypoint beside the player's
    /// own: a keyboard's O, Q held or Shift and a click, a pad's □ held and a
    /// finger held on the map. The control: out of a group, none of it.
    #[test]
    fn in_a_group_the_legend_names_the_groups_waypoint() {
        #[derive(Default)]
        struct Words(Vec<String>);
        impl crate::ui::Layout for Words {}
        impl Raster for Words {
            fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16]) {
                self.0.push(String::from_utf16_lossy(s));
            }
            fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], s: &[u16], _: u32) {
                self.0.push(String::from_utf16_lossy(s));
            }
            fn string_width(&self, s: &[u16]) -> i32 {
                s.len() as i32 * 12
            }
            fn point_size(&self) -> i32 {
                16
            }
            fn viewport(&self) -> [i32; 4] {
                [0, 0, 640, 448]
            }
            fn set_viewport(&mut self, _: [i32; 4]) {}
        }
        let said = |keyboard: bool, group: bool| {
            let mut r = Words::default();
            draw(&mut r, &vui(), &Chrome { group, ..chrome(keyboard) });
            r.0
        };
        let keys = said(true, true);
        assert!(keys.iter().any(|s| s == KEY_LEGEND_GROUP) && keys.iter().any(|s| s == "Click or Q Waypoint"), "{keys:?}");
        let pad = said(false, true);
        assert!(pad.iter().any(|s| s == PAD_LEGEND_GROUP.1) && pad.iter().any(|s| s == TAP_LEGEND_GROUP), "{pad:?}");
        for keyboard in [true, false] {
            let alone = said(keyboard, false);
            assert!(alone.iter().any(|s| s.contains("aypoint")), "the control drew its legend: {alone:?}");
            assert!(!alone.iter().any(|s| s.contains("group's") || s.contains("Group waypoint")), "out of a group: {alone:?}");
        }
        // a GM's offered travel: its click named, a keyboard's legend and a
        // pad's; the control: none of it for anyone else (`said` above)
        for keyboard in [true, false] {
            let mut r = Words::default();
            draw(&mut r, &vui(), &Chrome { travel: true, ..chrome(keyboard) });
            assert!(r.0.iter().any(|s| s == LEGEND_TRAVEL), "{:?}", r.0);
            assert!(!said(keyboard, true).iter().any(|s| s == LEGEND_TRAVEL));
        }
    }
}
