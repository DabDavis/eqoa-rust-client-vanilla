//! Item links in chat (a GM's petition 1463, 2026-11-10: "shift click
//! an item and if your chat is open it puts a link to that item. If people
//! click it, they can view the items stats, name, icon ... When an item is
//! clicked on it should be succint but show all relevant stats in a window
//! tucked safely at the top middle of the screen. They should be able to open
//! 2 at once, but only 2"): the client's own, as the game has none, on a server
//! that offers them (go-eqoa-server's 0x7E4F-0x7E53, `net::itemlink`) with the
//! Extended row Item Links on (`settings::item_links`, on by default; off, the
//! server is told so and sends the plain names a PS2 is sent).
//!
//! - Making one (`Play::link_item`): the item menu's Link Item (`itemmenu`), or
//!   a Shift+click on an item there, closes the start menu and opens the chat
//!   line with the item's name in it, purple, one unit (`editbox`): a step of
//!   the caret goes over it and Backspace takes it whole. A line holds
//!   [`net::itemlink::LINKS_MOST`]; one cancelled with a link in it is kept
//!   until it is sent or emptied, so a second item can be linked into it.
//! - Sending: the line goes as `net::itemlink::say` in place of its retail
//!   message (`Play::chat_line_linked`), naming each link by its record's list
//!   and key; the server snapshots the item as the player holds it.
//! - Reading: a relayed line's links are purple in the chat box (`chat`); a
//!   click on one opens it, and with the chat box's history held (R2, or C)
//!   left walks up through the links and right back down, ✕ (Enter) opening
//!   the one lit; the history let go, the walk is forgotten.
//! - The windows ([`Links`]): at most [`WINDOWS`], side by side at the top
//!   middle in the band between the gauges and the minimap, a third replacing
//!   the oldest; each its item's icon, name and its lines (`infotext`'s
//!   `link_item`), and its own X; Escape or △ (the game's Exit) close the
//!   newest.
//! - While a creature talks or asks (`Links::talk`, Live petition 7677: a
//!   quest's choice writes its rewards' links in the chat just before it
//!   asks): the links in the chat box open there too, over the conversation's
//!   window and at the picture's edges beside it, the first at the right, the
//!   second at the left, so the answers stay in sight.

use net::dump::NetItem;
use net::itemlink::Record;
use vi::ui::{FrameParam, Raster, Vui, Window, icon_id, wide};

/// A link's colour, in the chat box and in the chat line being typed.
pub const COLOR: [f32; 4] = [0.74, 0.5, 1.0, 1.0];

/// The wash over the link the history's walk has lit.
pub const LIT: [f32; 4] = [0.74, 0.5, 1.0, 0.4];

/// The most windows open at once.
pub const WINDOWS: usize = 2;

/// A window's width at most, and the band at the top of the 640 by 448 frame
/// the windows keep to: right of the gauges (x 130), left of the minimap (472),
/// under the effects' strip (y 15 to 49); a window wider than 4:3 widens the
/// band by what it shows beyond each side (the gauges and the minimap keep to
/// the sides). Two windows share the band, each as wide as half of it allows.
const W: i32 = 220;
const BAND: [i32; 2] = [134, 470];
const TOP: i32 = 52;
const GAP: i32 = 4;

/// The windows' frames (`pcwindows`) in play, and while a creature talks:
/// each its own, so one moved there stays where it was put in either.
const FRAME: i32 = 1001;
pub const TALK_RIGHT: i32 = FRAME + WINDOWS as i32;
pub const TALK_LEFT: i32 = TALK_RIGHT + 1;

/// The windows' foot at most: over the chat box's top (y 321 with its five
/// rows), where they cut their text.
const BOTTOM: i32 = 318;

/// The name's rows at most (beside the icon), and the text's.
const NAME_ROWS: i32 = 2;
const ROWS_MOST: i32 = 14;

/// The records the server sent kept, newest last (a link opened again is
/// shown at once).
const KNOWN_MOST: usize = 32;

/// A record's item, or its quest's name and text.
fn parts(record: Option<Record>) -> (Option<NetItem>, Option<(String, String)>) {
    match record {
        Some(Record::Item(it)) => (Some(*it), None),
        Some(Record::Quest { name, detail }) => (None, Some((name, detail))),
        None => (None, None),
    }
}

/// One link's window.
#[derive(Clone, Debug)]
pub struct Wnd {
    pub id: u32,
    /// Stable comparison slot: the surviving window does not change its saved
    /// layout when the other comparison is closed or replaced.
    slot: usize,
    /// the name the chat line showed (until the record comes)
    name: String,
    item: Option<NetItem>,
    /// a quest's name and text, where the link is one (petition 8916)
    quest: Option<(String, String)>,
    /// the server holds no such link (expired)
    gone: bool,
    /// where it was drawn last, and its X (frame x0 y0 x1 y1)
    rect: [i32; 4],
    /// where Compare Gear's panel was drawn beside it last (none: all 0)
    panel: [i32; 4],
    x_hit: [i32; 4],
    /// Fixed PC close control, outside the scrollable item content.
    pc_x: [f32; 4],
    /// The description's first row shown, and as the last draw laid it out
    /// its rows in all and the rows shown (Heirloom petition 2961: "when
    /// looking at linked items need the 'square' button to be able to read
    /// the entire description"; `page`, `scroll`).
    top: i32,
    lines: i32,
    rows: i32,
    /// where its "Page 1/2" foot was drawn last (`pages`), and the wheel's
    /// (or a drag's) part of a page gathered
    foot: crate::pages::Foot,
    wheel: f32,
}

impl Wnd {
    /// Whether frame point `p` is on the window or its comparison.
    fn on(&self, p: [f32; 2]) -> bool {
        inside(self.rect, p) || inside(self.panel, p)
    }

    /// The first row shown, the rows in all and the rows a page shows.
    #[cfg(test)]
    pub(crate) fn page_of(&self) -> (i32, i32, i32) {
        (self.top, self.lines, self.rows)
    }

    /// As if drawn with a text of `lines` rows, `rows` of them shown.
    #[cfg(test)]
    pub(crate) fn set_lines(&mut self, lines: i32, rows: i32) {
        (self.lines, self.rows) = (lines, rows);
    }

    /// □: a page further down, back to the top from the end. Whether there
    /// is more than a page.
    fn page(&mut self) -> bool {
        if self.lines <= self.rows {
            return false;
        }
        self.top = crate::pages::next_wrapping(self.top, self.lines, self.rows);
        true
    }

    /// The wheel's (or a drag's) `lines`, up positive: a page a notch.
    fn wheel(&mut self, lines: f32) {
        let by = crate::pages::wheel(&mut self.wheel, lines);
        if by != 0 && self.lines > self.rows {
            self.top = crate::pages::turn(self.top, self.lines, self.rows, by);
        }
    }
}

/// The open link windows (oldest first) and the records the server sent.
#[derive(Default)]
pub struct Links {
    pub windows: Vec<Wnd>,
    known: std::collections::VecDeque<(u32, Option<Record>)>,
    frames: [crate::pcwindows::Windows; WINDOWS],
    /// A creature's words or its question are up: the windows keep to the
    /// picture's edges beside them (`Play::run_links` says so each frame).
    pub talk: bool,
}

impl Links {
    /// Link `id` opened, `name` its name in the line: a window of its own (the
    /// oldest let go for a third), or nothing where one is open already. The id
    /// to ask the server for, when its record is not known yet.
    pub fn open(&mut self, id: u32, name: &str) -> Option<u32> {
        if self.windows.iter().any(|w| w.id == id) {
            return None;
        }
        if self.windows.len() >= WINDOWS {
            self.windows.remove(0);
        }
        let known = self.known.iter().find(|k| k.0 == id).map(|k| k.1.clone());
        let gone = matches!(known, Some(None));
        let (item, quest) = parts(known.clone().flatten());
        let slot = (0..WINDOWS).find(|slot| self.windows.iter().all(|w| w.slot != *slot)).unwrap();
        self.frames[slot].clear();
        self.windows.push(Wnd { id, slot, name: name.to_string(), item, quest, gone, rect: [0; 4], panel: [0; 4], x_hit: [0; 4], pc_x: [0.0; 4], top: 0, lines: 0, rows: 0, foot: Default::default(), wheel: 0.0 });
        known.is_none().then_some(id)
    }

    /// The server's record of link `id` (none: it holds no such link), into its
    /// window and kept.
    pub fn record(&mut self, id: u32, record: Option<Record>) {
        for w in self.windows.iter_mut().filter(|w| w.id == id) {
            w.gone = record.is_none();
            (w.item, w.quest) = parts(record.clone());
        }
        self.known.retain(|k| k.0 != id);
        self.known.push_back((id, record));
        while self.known.len() > KNOWN_MOST {
            self.known.pop_front();
        }
    }

    /// □ (the game's Inspect key): the newest window whose description goes on
    /// past it, a page on, from the top again after its end (petition 2961).
    /// False with none, or none longer than its window.
    pub fn page_newest(&mut self) -> bool {
        self.windows.iter_mut().rev().any(Wnd::page)
    }

    /// Whether a window's description goes on past it: its foot is
    /// "□ Page 1/2", and □ is its (`page_newest`).
    pub fn paged(&self) -> bool {
        self.windows.iter().any(|w| w.lines > w.rows)
    }

    /// The wheel's `lines` (up positive) over the window at frame point `p`,
    /// or a finger's drag over it: its description a page a notch (`pages`).
    /// Whether one was there.
    pub fn wheel(&mut self, p: [f32; 2], lines: f32) -> bool {
        let (frames, talk) = (&self.frames, self.talk);
        let Some(w) = self.windows.iter_mut().rev().find(|w| if frames[w.slot].frame_body().is_some() { frames[w.slot].covers(Self::key(w.slot, talk), p) } else { w.on(p) }) else { return false };
        w.wheel(lines);
        true
    }

    /// A click or a tap at frame point `p` on a window's "Page 1/2" foot:
    /// its left arrow a page back, its right one on, the middle on and round
    /// to the first (`pages`). Whether it was on one.
    pub fn page_click(&mut self, p: [f32; 2]) -> bool {
        for w in self.windows.iter_mut().rev() {
            let local = if self.frames[w.slot].frame_body().is_some() {
                let (frame, key) = (&self.frames[w.slot], Self::key(w.slot, self.talk));
                if !frame.covers(key, p) { continue; }
                frame.input(Some(key), p)
            } else if inside(w.rect, p) { Some(p) } else { continue };
            let Some(local) = local else { return false };
            let Some(top) = w.foot.click(local, w.top, w.lines, w.rows).filter(|_| w.lines > w.rows) else { return false };
            w.top = top;
            return true;
        }
        false
    }

    pub fn is_open(&self) -> bool {
        !self.windows.is_empty()
    }

    /// Escape or △: the newest closed; false with none open.
    pub fn close_newest(&mut self) -> bool {
        if let Some(w) = self.windows.pop() { self.frames[w.slot].clear(); true } else { false }
    }

    /// Every window closed (the Extended row turned off).
    pub fn close_all(&mut self) {
        self.windows.clear();
        for frame in &mut self.frames { frame.clear(); }
    }

    /// Whether frame point `p` is on a window (a click there is theirs).
    pub fn covers(&self, p: [f32; 2]) -> bool {
        self.windows.iter().any(|w| if self.frames[w.slot].frame_body().is_some() { self.frames[w.slot].covers(Self::key(w.slot, self.talk), p) } else { w.on(p) })
    }

    /// A click at frame point `p`: on a window's X it closes (true); anywhere
    /// else on a window nothing.
    pub fn point(&mut self, p: [f32; 2]) -> bool {
        let hit = self.windows.iter().enumerate().rev().find_map(|(i, w)| {
            if self.frames[w.slot].frame_body().is_some() {
                let frame = &self.frames[w.slot];
                if !frame.covers(Self::key(w.slot, self.talk), p) { return None; }
                let [x0, y0, x1, y1] = w.pc_x;
                Some((i, p[0] >= x0 && p[0] < x1 && p[1] >= y0 && p[1] < y1))
            } else if w.on(p) { Some((i, inside(w.x_hit, p))) } else { None }
        });
        match hit {
            Some((k, true)) => {
                let w = self.windows.remove(k);
                self.frames[w.slot].clear();
                true
            }
            _ => false,
        }
    }

    /// The frame's key of window `slot` (`talk`: as `Links::talk`).
    fn key(slot: usize, talk: bool) -> i32 {
        (if talk { TALK_RIGHT } else { FRAME }) + slot as i32
    }

    /// Topmost visible comparison owns its frame and prevents click-through.
    pub fn press(&mut self, p: [f32; 2]) -> bool {
        for w in self.windows.iter().rev() {
            let frame = &mut self.frames[w.slot];
            let key = Self::key(w.slot, self.talk);
            if frame.covers(key, p) { return frame.press(Some(key), p); }
        }
        false
    }

    pub fn drag(&mut self, p: [f32; 2]) -> bool {
        self.windows.iter().rev().any(|w| self.frames[w.slot].drag(Some(Self::key(w.slot, self.talk)), p))
    }

    pub fn release(&mut self) -> bool {
        self.frames.iter_mut().any(|frame| frame.release())
    }

    #[cfg(test)]
    pub(crate) fn frame_geometry(&self, slot: usize) -> Option<(i32, [f32; 4], [f32; 4], u16)> {
        self.frames.get(slot)?.geometry()
    }

    #[cfg(test)]
    pub(crate) fn close_position(&self, slot: usize) -> Option<[f32; 2]> {
        let w = self.windows.iter().find(|w| w.slot == slot)?;
        Some([(w.pc_x[0] + w.pc_x[2]) / 2.0, (w.pc_x[1] + w.pc_x[3]) / 2.0])
    }

    #[cfg(test)]
    pub(crate) fn slot_covers(&self, slot: usize, p: [f32; 2]) -> bool {
        self.frames[slot].covers(Self::key(slot, self.talk), p)
    }

    /// The windows' width and where each goes when `n` are open, the band
    /// widened by `side` (the frame pixels shown beyond each side): one in its
    /// middle, two side by side.
    fn places(n: usize, side: i32) -> (i32, Vec<[i32; 2]>) {
        let band = [BAND[0] - side.max(0), BAND[1] + side.max(0)];
        let n = n as i32;
        let w = if n <= 1 { W } else { W.min((band[1] - band[0] - GAP * (n - 1)) / n) };
        let total = n * w + GAP * (n - 1).max(0);
        let x0 = (band[0] + band[1]) / 2 - total / 2;
        (w, (0..n).map(|k| [x0 + k * (w + GAP), TOP]).collect())
    }

    /// Window `slot`'s place while a creature talks (`side` as `places` has
    /// it): the first at the picture's right edge, the second at its left, a
    /// panel (`beside`, its width and gap) taking the edge.
    fn place_beside(slot: usize, side: i32, beside: i32) -> [i32; 2] {
        let side = side.max(0);
        [if slot == 0 { 640 + side - GAP - W - beside } else { GAP - side }, TOP]
    }

    /// The windows, each where `places` puts it (`side` as there): `describe` is
    /// an item's lines, told what fits on one of its rows (`fits`), `icon` its
    /// surface (`inventory::item_icon`). Each one's place and its X are noted
    /// for a pointer.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, side: i32, describe: &dyn Fn(&NetItem, &dyn Fn(&str) -> bool) -> String, icon: &dyn Fn(&NetItem) -> i32, compare: &crate::compare::InspectCompare<'_>) {
        let mut comparisons: Vec<_> = self.windows.iter().map(|w| w.item.as_ref().and_then(compare)).collect();
        let panels: Vec<bool> = comparisons.iter().map(Option::is_some).collect();
        let (ww, at_of, shown) = if self.talk {
            let beside = |p: bool| if p { crate::compare::Inspection::WIDTH + crate::compare::Inspection::GAP } else { 0 };
            (W, self.windows.iter().zip(&panels).map(|(w, &p)| Self::place_beside(w.slot, side, beside(p))).collect(), panels.clone())
        } else {
            Self::places_compared(&panels, side)
        };
        for (c, shown) in comparisons.iter_mut().zip(&shown) {
            if !shown {
                *c = None;
            }
        }
        for ((w, at), comparison) in self.windows.iter_mut().zip(at_of).zip(&comparisons) {
            Self::draw_one(w, vui, r, ww, at, describe, icon, true, comparison.as_ref().map(|c| (c, crate::compare::Inspection::WIDTH)));
        }
    }

    /// `places` with Compare Gear's panels (Heirloom ticket 4032): `panels`
    /// the windows (oldest first) whose item has a comparison. Each panel is
    /// beside its window, the windows and panels across the frame's middle
    /// (10 to 630, widened by `side` as the band is), from the band's left
    /// (clear of the gauges) where they fit so; the windows as wide as that
    /// leaves, `W` at most. Where two panels would leave the windows
    /// too narrow to read (a 4:3 picture), only the newest's is shown. The
    /// windows' width, their places, and whose panel is shown. With no
    /// panel, `places` as before.
    fn places_compared(panels: &[bool], side: i32) -> (i32, Vec<[i32; 2]>, Vec<bool>) {
        use crate::compare::Inspection;
        let n = panels.len() as i32;
        if !panels.iter().any(|&p| p) {
            let (ww, at_of) = Self::places(panels.len(), side);
            return (ww, at_of, panels.to_vec());
        }
        let room = 620 + 2 * side.max(0) - GAP * (n - 1);
        let beside = Inspection::WIDTH + Inspection::GAP;
        let fit = |shown: &[bool]| W.min((room - beside * shown.iter().filter(|&&p| p).count() as i32) / n);
        let mut shown = panels.to_vec();
        if shown.iter().filter(|&&p| p).count() > 1 && fit(&shown) < 180 {
            let newest = shown.iter().rposition(|&p| p).unwrap();
            shown = (0..panels.len()).map(|k| k == newest).collect();
        }
        let ww = fit(&shown);
        let total: i32 = shown.iter().map(|&p| ww + if p { beside } else { 0 }).sum::<i32>() + GAP * (n - 1);
        let (left, right) = (BAND[0] - side.max(0), 630 + side.max(0));
        let mut x = (320 - total / 2).max(left).min(right - total);
        let mut at_of = Vec::new();
        for &p in &shown {
            at_of.push([x, TOP]);
            x += ww + GAP + if p { beside } else { 0 };
        }
        (ww, at_of, shown)
    }

    /// A pair shares one source layout so opening the second comparison
    /// cannot move the first. With no edits keep the native Controller band.
    pub fn use_frames(&mut self) -> bool {
        self.windows.iter().any(|w| self.frames[w.slot].enabled(Self::key(w.slot, self.talk)))
    }

    pub fn draw_framed(&mut self, vui: &Vui, r: &mut crate::ui::UiRaster, describe: &dyn Fn(&NetItem, &dyn Fn(&str) -> bool) -> String, icon: &dyn Fn(&NetItem) -> i32, compare: &crate::compare::InspectCompare<'_>) {
        // Stable source coordinates prevent an open comparison accumulating
        // a wider content extent when another opens or the screen is resized.
        // The fixed band extension gives both sources their full width.
        let padding = (2 * W + GAP - (BAND[1] - BAND[0]) + 1) / 2;
        let (ww, at_of) = Self::places(WINDOWS, padding);
        let talk = self.talk;
        for w in &mut self.windows {
            let at = at_of[w.slot];
            let comparison = w.item.as_ref().and_then(compare);
            let layer = crate::pcwindows::begin(r);
            Self::draw_one(w, vui, r, ww, at, describe, icon, false, comparison.as_ref().map(|c| (c, crate::compare::Inspection::WIDTH)));
            self.frames[w.slot].show(r, layer, Some((Self::key(w.slot, talk), "Item Inspection")));
            if let Some([_, top, right, _]) = self.frames[w.slot].frame_body() {
                w.pc_x = [right - 21.0, top, right, top + 20.0];
                vui.draw_string_ex(r, &wide("x"), (right - 14.0) as i32, (top + 2.0) as i32, [1.0; 4], true);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_one(w: &mut Wnd, vui: &Vui, r: &mut dyn Raster, ww: i32, at: [i32; 2], describe: &dyn Fn(&NetItem, &dyn Fn(&str) -> bool) -> String, icon: &dyn Fn(&NetItem) -> i32, native_x: bool, compare: Option<(&crate::compare::Inspection, i32)>) {
        let (white, yellow) = ([1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0]);
        let step = vui.font_height(r) - 4;
        let fp = FrameParam { tl: (101, 0), top: (102, 0), tr: (103, 0), right: (104, 1), br: (106, 0), bottom: (102, 2), bl: (105, 0), left: (104, 0) };
        // a row's room (`TextBox` wraps a row reaching its width less 8)
        let room = ww - 20 - 8;
            let text = match (&w.item, &w.quest, w.gone) {
                (Some(it), _, _) => {
                    let rr: &dyn Raster = r;
                    describe(it, &|row: &str| Window::default().text_width(vui, rr, &wide(row)) < room)
                }
                (None, Some((_, detail)), _) => lang::server(detail).into_owned(),
                (None, None, true) => "This link has expired.".to_string(),
                (None, None, false) => "...".to_string(),
            };
            let text = wide(&text);
            // the head: the item's icon at half size and the X at the right,
            // the name beside the icon where it fits on one row, else under
            // them across the window (two rows at most, then cut)
            let icon_id_of = w.item.as_ref().map(icon).filter(|&id| r.has(id as u32));
            let shown = match (&w.item, &w.quest) {
                (Some(it), _) => it.item.name.as_str(),
                (None, Some((name, _))) => name.as_str(),
                (None, None) => w.name.as_str(),
            };
            let name = wide(&lang::server(shown));
            let beside = icon_id_of.is_none() || vui.string_width(r, &name) < ww - 64 - 22 - 8;
            let (name_x, name_w, name_top) = match (icon_id_of.is_some(), beside) {
                (true, true) => (64, ww - 64 - 22, 6),
                (true, false) => (10, ww - 20, 30),
                (false, _) => (10, ww - 32, 6),
            };
            let name_rows = Window::default().count_lines(vui, r, &name, name_w).clamp(1, NAME_ROWS);
            let head = (name_top + name_rows * step + 4).max(32);
            let max_rows = if compare.is_some() { crate::compare::Inspection::VISIBLE_STATS as i32 } else { ROWS_MOST };
            let room_rows = ((BOTTOM - TOP - head - 8) / step).clamp(1, max_rows);
            // past the room, the rest a page away (`top`, petition 2961),
            // a row kept for the "Page 1/2" foot (`pages`)
            let lines = Window::default().count_lines(vui, r, &text, ww - 20).max(1);
            let comparison_scroll = compare.map_or(0, |(c, _)| c.scroll_max());
            let more = lines > room_rows || comparison_scroll > 0;
            let rows = if more { (room_rows - 1).max(1).min(lines) } else { lines };
            let scroll = (lines - rows).max(comparison_scroll);
            (w.lines, w.rows) = (rows + scroll, rows);
            w.top = w.top.clamp(0, scroll);
            let text_top = w.top.min(lines - rows);
            let h = head + (rows + more as i32) * step + 8;
            w.rect = [at[0], at[1], at[0] + ww, at[1] + h];
            r.blit(icon_id("black"), 0, at, [0, 0], [ww, h], 3, 0.8);
            vui.blit_frame(r, at, [ww, h], &fp, 3, 1.0, true);
            if let Some(id) = icon_id_of {
                r.stretch_blit(id as u32, 0, [at[0] + 6, at[1] + 6], [52, 20], [0, 0], [114, 44], 3, 1.0);
            }
            rows_at(vui, r, at, ww, at[1] + name_top + step / 2, name_rows).text_box(vui, r, &name, name_x, 0, name_w, name_rows, yellow, 3);
            let xx = at[0] + ww - 16;
            if native_x { vui.draw_string_ex(r, &wide("x"), xx, at[1] + 5, white, true); }
            w.x_hit = [xx - 6, at[1], at[0] + ww, at[1] + 24];
            // the lines under the head
            rows_at(vui, r, at, ww, at[1] + head + step / 2, rows).text_box(vui, r, &text, 10, 0, ww - 20, rows, white, ((text_top as u32) << 24) | 3);
            w.panel = match compare {
                Some((comparison, width)) => comparison.draw(vui, r, at[0] + ww + crate::compare::Inspection::GAP, at[1], width, w.top),
                None => [0; 4],
            };
            // the foot: □'s glyph where the controller's □ turns the page
            // (the console interface)
            w.foot = if more {
                let (page, pages) = (crate::pages::at(w.top, w.lines, rows), crate::pages::count(w.lines, rows));
                crate::pages::draw(vui, r, at, ww, at[1] + head + rows * step + step / 2, step, page, pages, native_x)
            } else {
                Default::default()
            };
    }
}

/// A window `w` wide from `at`'s x whose row 0 is centred on frame line `y`,
/// `rows` rows: what `Window::text_box` lays text out in (its rows are
/// `font_height - 4` apart, from its top past an 18-pixel title and 5 more).
fn rows_at(vui: &Vui, r: &dyn Raster, at: [i32; 2], w: i32, y: i32, rows: i32) -> Window {
    let mut win = Window::default();
    win.init(vui, r, [0, 0], w, rows, 1);
    let top = y - 23;
    win.center = [at[0] + w / 2, top + win.size[1] / 2];
    win
}

fn inside(r: [i32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] as f32 && p[0] < r[2] as f32 && p[1] >= r[1] as f32 && p[1] < r[3] as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(i: NetItem) -> Option<Record> {
        Some(Record::Item(Box::new(i)))
    }
    use crate::pointer::testing::{NullRaster, vui};

    fn item(name: &str) -> NetItem {
        let mut it = NetItem::default();
        it.item.name = name.to_string();
        it
    }

    /// A description longer than its window (petition 2961): □ pages it down
    /// and back to the top after its end, the wheel a page a notch (jibrish
    /// 12-04), kept within it. The control: one that fits does not move.
    #[test]
    fn a_long_description_pages_and_scrolls() {
        let mut l = Links::default();
        l.open(1, "Robe");
        l.windows[0].rect = [0, 0, 100, 100];
        (l.windows[0].lines, l.windows[0].rows) = (30, 12);
        assert!(l.page_newest());
        assert_eq!(l.windows[0].top, 12);
        assert!(l.page_newest());
        assert_eq!(l.windows[0].top, 18, "the last page ends at the last row");
        assert!(l.page_newest());
        assert_eq!(l.windows[0].top, 0, "the top again");
        assert!(l.wheel([50.0, 50.0], -1.0));
        assert_eq!(l.windows[0].top, 12, "a notch down, a page on");
        assert!(l.wheel([50.0, 50.0], -3.0));
        assert_eq!(l.windows[0].top, 18, "a page at most a call");
        assert!(l.wheel([50.0, 50.0], -1.0));
        assert_eq!(l.windows[0].top, 18, "not past the last page");
        assert!(l.wheel([50.0, 50.0], 10.0));
        assert_eq!(l.windows[0].top, 12, "back a page");
        assert!(!l.wheel([500.0, 50.0], -3.0), "off the window");
        (l.windows[0].lines, l.windows[0].rows, l.windows[0].top) = (5, 5, 0);
        assert!(!l.page_newest(), "the control: it fits");
        assert_eq!(l.windows[0].top, 0);
    }

    /// Two at most: a third opens in place of the oldest; one open already is
    /// not opened twice; each asks the server once, and a record known is shown
    /// at once. The control: a fresh link asks.
    #[test]
    fn two_windows_at_most() {
        let mut l = Links::default();
        assert_eq!(l.open(1, "Sword"), Some(1), "unknown: asked for");
        assert_eq!(l.open(2, "Shield"), Some(2));
        assert_eq!(l.open(1, "Sword"), None, "open already");
        assert_eq!(l.windows.len(), 2);
        assert_eq!(l.open(3, "Helm"), Some(3));
        assert_eq!(l.windows.iter().map(|w| w.id).collect::<Vec<_>>(), [2, 3], "the oldest went for the third");
        l.record(1, rec(item("Sword of Faith")));
        assert_eq!(l.open(1, "Sword"), None, "known: not asked again");
        assert_eq!(l.windows.iter().map(|w| w.id).collect::<Vec<_>>(), [3, 1]);
        assert_eq!(l.windows[1].item.as_ref().map(|i| i.item.name.as_str()), Some("Sword of Faith"));
        l.record(3, None);
        assert!(l.windows[0].gone, "the server holds no such link");
        assert!(l.close_newest() && l.close_newest() && !l.close_newest());
    }

    /// While a creature talks the windows keep to the picture's edges, the
    /// first at the right, the second at the left, each where it is whether
    /// the other is open or not, and clear of the middle where the answers
    /// are. The control: in play both are in the band at the top middle.
    #[test]
    fn beside_a_conversation_at_the_edges() {
        let (v, mut r) = (vui(), NullRaster);
        let mut l = Links::default();
        l.open(7, "Sword");
        l.open(8, "Shield");
        let draw = |l: &mut Links, r: &mut NullRaster| {
            l.draw(&v, r, 106, &|it, _| it.item.name.clone(), &|_| -1, &|_| None);
            l.windows.iter().map(|w| [w.rect[0], w.rect[2]]).collect::<Vec<_>>()
        };
        let play = draw(&mut l, &mut r);
        assert!(play[0][0] > 60 && play[1][1] < 580, "the control: {play:?}");
        l.talk = true;
        // the conversation's window is x 70 to 570, its answers from 120
        assert_eq!(draw(&mut l, &mut r), [[640 + 106 - GAP - W, 640 + 106 - GAP], [GAP - 106, GAP - 106 + W]]);
        assert!(640 + 106 - GAP - W > 520 && GAP - 106 + W <= 120, "the answers in sight");
        l.windows.remove(0);
        assert_eq!(draw(&mut l, &mut r), [[GAP - 106, GAP - 106 + W]], "the left one stays");
    }

    #[test]
    fn comparison_slots_stay_with_their_windows_when_one_closes() {
        let mut l = Links::default();
        l.open(1, "first");
        l.open(2, "second");
        assert_eq!(l.windows.iter().map(|w| w.slot).collect::<Vec<_>>(), [0, 1]);
        l.close_newest();
        l.open(3, "third");
        assert_eq!(l.windows.iter().map(|w| (w.id, w.slot)).collect::<Vec<_>>(), [(1, 0), (3, 1)]);
        l.open(4, "fourth");
        assert_eq!(l.windows.iter().map(|w| (w.id, w.slot)).collect::<Vec<_>>(), [(3, 1), (4, 0)]);
    }

    /// Drawn side by side in the top band; a click on a window's X closes that
    /// one, elsewhere on it nothing, and off them it is not theirs. The control:
    /// before a frame drew them nothing is there.
    #[test]
    fn each_window_closes_on_its_own_x() {
        let (v, mut r) = (vui(), NullRaster);
        let mut l = Links::default();
        l.open(7, "Sword");
        l.open(8, "Shield");
        assert!(!l.covers([200.0, 60.0]), "not drawn yet");
        l.draw(&v, &mut r, 0, &|it, _| it.item.name.clone(), &|_| -1, &|_| None);
        let (a, b) = (l.windows[0].rect, l.windows[1].rect);
        assert!(a[0] >= BAND[0] && b[2] <= BAND[1] && a[2] < b[0], "side by side in the band: {a:?} {b:?}");
        assert_eq!((a[1], b[1]), (TOP, TOP));
        let mid = |r: [i32; 4]| [(r[0] + r[2]) as f32 / 2.0, (r[1] + r[3]) as f32 / 2.0];
        assert!(l.covers(mid(a)) && !l.covers([600.0, 400.0]));
        assert!(!l.point(mid(a)), "the window, not its X");
        let x = l.windows[0].x_hit;
        assert!(l.point([(x[0] + x[2]) as f32 / 2.0, (x[1] + x[3]) as f32 / 2.0]));
        assert_eq!(l.windows.iter().map(|w| w.id).collect::<Vec<_>>(), [8], "its own window closed");
        l.draw(&v, &mut r, 0, &|it, _| it.item.name.clone(), &|_| -1, &|_| None);
        let one = l.windows[0].rect;
        assert_eq!((one[0] + one[2]) / 2, (BAND[0] + BAND[1]) / 2, "one alone in the band's middle");
        assert_eq!(one[2] - one[0], W, "and its whole width");
        // a window wider than 4:3: the band widened, two at their whole width
        l.open(9, "Helm");
        l.draw(&v, &mut r, 60, &|it, _| it.item.name.clone(), &|_| -1, &|_| None);
        let (a, b) = (l.windows[0].rect, l.windows[1].rect);
        assert!(a[2] - a[0] == W && b[2] - b[0] == W && a[0] >= BAND[0] - 60 && b[2] <= BAND[1] + 60, "{a:?} {b:?}");
        // a long text is cut over the chat box (the control: a short one is
        // its own height)
        let long = "a line\n".repeat(40);
        l.record(8, rec(item("Shield")));
        l.record(9, rec(item("Helm")));
        l.draw(&v, &mut r, 0, &|_, _| long.clone(), &|_| -1, &|_| None);
        let tall = l.windows[0].rect;
        l.draw(&v, &mut r, 0, &|it, _| it.item.name.clone(), &|_| -1, &|_| None);
        assert!(tall[3] <= BOTTOM && tall[3] > l.windows[0].rect[3], "{tall:?}");
    }

    /// A long description's foot (jibrish 12-04, "Page 1/2"): drawn in the
    /// window's last row; a click or tap on its right arrow a page on, its
    /// left one back, its middle on and round to the first. The control: a
    /// short one has no foot, and a click there is nothing.
    #[test]
    fn the_page_foot_turns_on_a_click() {
        let (v, mut r) = (vui(), NullRaster);
        let mut l = Links::default();
        l.open(1, "Robe");
        l.record(1, rec(item("Robe")));
        let long = (0..40).map(|i| format!("line {i}")).collect::<Vec<_>>().join("
");
        l.draw(&v, &mut r, 0, &|_, _| long.clone(), &|_| -1, &|_| None);
        let (w, rect) = (&l.windows[0], l.windows[0].rect);
        let foot = w.foot.rect;
        assert!(foot[0] == rect[0] && foot[2] == rect[2] && foot[1] > rect[1] && foot[3] <= rect[3] + 4, "{foot:?} in {rect:?}");
        assert!(w.lines > w.rows && crate::pages::count(w.lines, w.rows) >= 2);
        let y = (foot[1] + foot[3]) as f32 / 2.0;
        let (left, mid, right) = (foot[0] as f32 + 4.0, (foot[0] + foot[2]) as f32 / 2.0, foot[2] as f32 - 4.0);
        assert!(l.covers([right, y]));
        assert!(l.page_click([right, y]));
        assert_eq!(l.windows[0].top, l.windows[0].rows, "the second page");
        assert!(l.page_click([left, y]));
        assert_eq!(l.windows[0].top, 0, "back to the first");
        assert!(!l.page_click([left, y]) || l.windows[0].top == 0, "none before the first");
        let pages = crate::pages::count(l.windows[0].lines, l.windows[0].rows);
        for _ in 0..pages {
            l.page_click([mid, y]);
        }
        assert_eq!(l.windows[0].top, 0, "the middle goes round");
        assert!(!l.page_click([mid, (rect[1] + 10) as f32]), "the head is not the foot");
        l.draw(&v, &mut r, 0, &|it, _| it.item.name.clone(), &|_| -1, &|_| None);
        assert_eq!(l.windows[0].foot, crate::pages::Foot::default(), "the control: no foot");
        assert!(!l.page_click([mid, y]));
    }

    /// Compare Gear beside a link's window (Heirloom ticket 4032): one window
    /// and its panel across the middle, clear of each other and on the
    /// frame; two on a 4:3 picture, only the newest's panel, the windows still
    /// readable; a wide picture both. The panel is the window's for a click
    /// or the wheel, the frame beside it not. The control: no comparison,
    /// the band's places as before.
    #[test]
    fn a_link_window_with_its_comparison_beside_it() {
        use crate::compare::Inspection;
        use crate::settings::{self, ClientOptions, CompareGear};
        let (ww, at, shown) = Links::places_compared(&[true], 0);
        assert_eq!((ww, shown.clone()), (W, vec![true]));
        assert!(at[0][0] >= BAND[0] && at[0][0] + ww + Inspection::GAP + Inspection::WIDTH <= 630, "clear of the gauges: {at:?}");
        let (ww, at, shown) = Links::places_compared(&[true, true], 0);
        assert_eq!(shown, [false, true], "4:3: the newest's alone");
        assert!(ww >= 180 && at[0][0] >= 10 && at[1][0] == at[0][0] + ww + GAP, "{ww} {at:?}");
        assert!(at[1][0] + ww + Inspection::GAP + Inspection::WIDTH <= 630);
        let (ww, at, shown) = Links::places_compared(&[true, false], 0);
        assert_eq!(shown, [true, false]);
        assert_eq!(at[1][0], at[0][0] + ww + Inspection::GAP + Inspection::WIDTH + GAP, "the older's panel between them");
        let side = 78; // 16:9
        let (ww, at, shown) = Links::places_compared(&[true, true], side);
        assert_eq!(shown, [true, true], "wide: both");
        assert!(ww >= 180 && at[0][0] >= 10 - side && at[1][0] + ww + Inspection::GAP + Inspection::WIDTH <= 630 + side, "{ww} {at:?}");
        assert_eq!(Links::places_compared(&[false, false], 0), { let (w, a) = Links::places(2, 0); (w, a, vec![false, false]) }, "the control");

        settings::testing::reset(false);
        settings::set_client(ClientOptions { compare_gear: CompareGear::Always, ..Default::default() });
        let v = vui();
        let mut r = NullRaster;
        let mut l = Links::default();
        l.open(1, "Helm");
        let mut helm = item("Helm");
        helm.item.wear_slot = 1;
        helm.item.stats = vec![net::dump::ItemStat { id: 0, value: 3 }];
        l.record(1, rec(helm));
        let pack = net::dump::ItemList::default();
        let compare = |it: &NetItem| Inspection::new(&pack, it, 0, 0, 10);
        l.draw(&v, &mut r, 0, &|it, _| it.item.name.clone(), &|_| -1, &compare);
        let (rect, panel) = (l.windows[0].rect, l.windows[0].panel);
        assert!(panel[0] == rect[2] + Inspection::GAP && panel[1] == rect[1] && panel[2] - panel[0] == Inspection::WIDTH, "{rect:?} {panel:?}");
        assert!(l.covers([(panel[0] + 10) as f32, (panel[1] + 10) as f32]), "the panel is the window's");
        assert!(!l.covers([(panel[0] + 10) as f32, (panel[3] + 10) as f32]), "under it is not");
        assert!(!l.covers([(rect[0] + 10) as f32, (panel[3].max(rect[3]) + 10) as f32]), "nor under the window");
        settings::set_client(ClientOptions { compare_gear: CompareGear::Bags, ..Default::default() });
        l.draw(&v, &mut r, 0, &|it, _| it.item.name.clone(), &|_| -1, &compare);
        assert_eq!(l.windows[0].panel, [0; 4], "Bags Only: none");
        assert_eq!(l.windows[0].rect[2] - l.windows[0].rect[0], W);
        settings::testing::reset(false);
    }
}
