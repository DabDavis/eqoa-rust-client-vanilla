//! The Options window's Controls page: the client's own (F3 20261021: a player's
//! rebinding, another's keyboard legend), laid out and driven as the window's
//! other pages are. Each row of the default layout (`binds::ROWS`) with what
//! it does in play, its key and its button; the selected row's help below
//! (what the key and the button are in a window), and a line that answers
//! the windows' legends for the keyboard: which key is ✕, △, □, ○, R1 and
//! R3 there. ✕ on a row's key or button waits for the key or the button to
//! put there (Escape, or the button on △, gives up); a row of the client's
//! keys (the targets, F9's art, Hide UI...) takes a button too, which then
//! does what its key does and leaves the game's use it had (F3
//! 20261024-145732). Defaults puts every one back. The changes apply at once;
//! Save Changes keeps them (`keys.opt`) and Triangle on the menu puts them
//! back, as the window does with the rest.
//!
//! A pointer: a row's words select it, a cell its column too, and the
//! selection already there is ✕. Clear key (□) empties the selected keyboard
//! cell. While a key is awaited a click anywhere else gives up.
//!
//! The macros (`binds::Macro`, `macros`) have a page of their own, Macros,
//! on the Options window's menu (`macropage`; the user, 2026-11-10: "lets
//! also add it as its own menu entry"): a key or button put on a row here
//! that was in a macro's trigger takes it back, the trigger with it, and
//! says so; Defaults keeps the macros but for their triggers of a row's key
//! or of a button, which are the game's again.

use crate::binds::{self, Dir, Input, Moved, Pad, ROWS};
use crate::pointer::{Hits, key, rows_rect};
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// What a capture waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Keyboard,
    Pad,
    /// the Macros page's: a trigger, keys, buttons and sticks' ways held
    /// together, kept as the first is let go (`macropage`)
    Trigger,
}

/// What an entry of the page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    /// a row of `ROWS`
    Row(usize),
    Defaults,
}

fn entry(e: i32) -> Entry {
    if e < ROWS.len() as i32 { Entry::Row(e.max(0) as usize) } else { Entry::Defaults }
}

/// Defaults' entry: after the rows.
pub fn defaults() -> i32 {
    ROWS.len() as i32
}

/// The page's own rows besides the list: the header, a gap, the help (two),
/// the windows' keys (two) and the legend.
const FIXED_ROWS: i32 = 8;
/// Where the cells are, from the window's right edge: room between them for
/// the selected one's side arrows, and right of them for the scroll bar.
const KEY_X: i32 = 280;
const KEY_W: i32 = 110;
const PAD_X: i32 = 138;
const PAD_W: i32 = 90;
/// Row hits are nonnegative. The footer button acts on the selected cell.
const CLEAR_KEY: i32 = -1;
/// A held direction repeats after this long, then this often (ms).
const REPEAT_AFTER: i64 = 400;
const REPEAT_EVERY: i64 = 90;

/// The Controls page.
#[derive(Clone, Debug, Default)]
pub struct ControlsPage {
    /// the selected entry: a row of `ROWS`, or `ROWS.len()` for Defaults
    pub row: i32,
    /// the column: 0 the keyboard's, 1 the controller's
    pub col: i32,
    /// the first entry shown
    top: i32,
    /// Fractional wheel motion from a high-resolution mouse or trackpad.
    wheel: f32,
    /// the entries shown at once, as last drawn
    shown: i32,
    /// waiting for a key or a button
    pub capture: Option<Column>,
    /// what the last change did, said until the selection moves
    note: Option<String>,
    /// up or down held (-1, 1), since when, and when it last stepped
    held: Option<(i32, i64, i64)>,
    hits: Hits,
}

impl ControlsPage {
    /// As the page opens: the first row, the keyboard's column, nothing
    /// awaited.
    pub fn reset(&mut self) {
        *self = ControlsPage::default();
    }

    /// The entries: the rows, then Defaults.
    fn entries() -> i32 {
        defaults() + 1
    }

    pub fn scroll(&mut self, lines: f32) {
        if self.capture.is_some() { return; }
        self.wheel += lines;
        let rows = self.wheel.trunc() as i32;
        self.wheel = self.wheel.fract();
        if rows != 0 {
            self.row = self.row.saturating_sub(rows).clamp(0, Self::entries() - 1);
            self.note = None;
        }
    }

    /// Whether entry `row`'s column `col` can be moved: a key (△'s row,
    /// which the game gives none, can be given one), or a button (a row of
    /// the client's keys can be given one; the sticks stay sticks).
    fn bindable(row: i32, col: i32) -> bool {
        match entry(row) {
            Entry::Row(r) => {
                let slot = binds::bar_slot(r).is_some() || binds::menu_of(r).is_some();
                let r = &ROWS[r];
                let button = matches!(r.pad, Pad::Button(_));
                if col == 0 { !r.keys.is_empty() || button || slot } else { !matches!(r.pad, Pad::Stick(..) | Pad::KeysOnly) }
            }
            Entry::Defaults => false,
        }
    }

    /// The window's rows this page wants for a font `h` high: what fits the
    /// frame round its middle with the title's bar above it (11 over the
    /// window's top) and a few pixels spare, at most 24.
    pub fn window_rows(h: i32) -> i32 {
        ((448 - 2 * 15 - 48) / (h - 4).max(1)).clamp(FIXED_ROWS + 4, 24)
    }

    /// The keys, as the window hands them on (pad keys and the keyboard's
    /// as the windows take them), down and up. True: back to the menu.
    pub fn key(&mut self, k: i32, down: bool, now: i64, cues: &mut Vec<i32>) -> bool {
        if !down {
            if matches!(k, 19 | 138 | 20 | 139) {
                self.held = None;
            }
            return false;
        }
        if k == key::SQUARE || (self.capture.is_none() && matches!(k, 113 | 81)) {
            self.clear_key(cues);
            return false;
        }
        if self.capture.is_some() {
            // △ (or Escape, which the window hands on as 27) gives up
            if matches!(k, 27 | 132) {
                self.capture = None;
                cues.push(8);
            }
            return false;
        }
        match k {
            19 | 138 => {
                self.step(-1, cues);
                self.held = Some((-1, now, now));
            }
            20 | 139 => {
                self.step(1, cues);
                self.held = Some((1, now, now));
            }
            17 | 136 | 18 | 137 => {
                let col = matches!(k, 18 | 137) as i32;
                cues.push(if col != self.col { 11 } else { 9 });
                self.col = col;
                self.note = None;
            }
            13 | 134 => self.select(cues),
            27 | 132 => {
                self.held = None;
                return true;
            }
            _ => {}
        }
        false
    }

    fn clear_key(&mut self, cues: &mut Vec<i32>) {
        if self.col != 0 || !Self::bindable(self.row, self.col) {
            return;
        }
        let mut b = crate::settings::binds();
        if b.clear_key_profile(self.row as usize, binds::pc_shortcuts()) {
            crate::settings::set_binds(b);
            self.capture = None;
            self.note = Some("Key cleared.".into());
            cues.push(13);
        }
    }

    /// Up or down a row, sound 11, or 9 at an end.
    fn step(&mut self, d: i32, cues: &mut Vec<i32>) {
        let to = self.row + d;
        if (0..Self::entries()).contains(&to) {
            self.row = to;
            self.note = None;
            cues.push(11);
        } else {
            cues.push(9);
        }
    }

    /// ✕: Defaults puts every key and button back (the macros keep what
    /// is their own, `Binds::controls_defaults`), in the PC interface its own
    /// keys first and, pressed again, the shared ones and the controller's
    /// buttons (Live petition 7663: a controller's button stayed lost); a
    /// row's key or button is awaited; what cannot be moved says why.
    fn select(&mut self, cues: &mut Vec<i32>) {
        if entry(self.row) == Entry::Defaults {
            let b = crate::settings::binds();
            let pc = crate::binds::pc_shortcuts();
            // a one-handed layout's own set goes back to that layout's
            let hand = crate::onehand::current().layout;
            let mut d = if hand.on() { crate::onehand::defaults(hand, &b) } else { b.controls_defaults_profile(pc) };
            // the PC's own all back, `d` is `b`: the rest
            let shared = pc && !hand.on() && d != b;
            if pc && !hand.on() && !shared {
                d = b.controls_defaults();
            }
            let more = shared && d.controls_defaults() != d;
            let lost = (0..binds::MACROS).filter(|&m| d.macros[m].triggers.len() != b.macros[m].triggers.len()).count();
            crate::settings::set_binds(d);
            self.note = Some(if hand.on() { "The layout's keys and buttons are back where they began; macros are kept.".into() } else if more { "PC keyboard overrides are reset. Press Defaults again for the shared keys and the controller's buttons.".into() } else if shared { "PC keyboard overrides are reset; shared bindings and macros are kept.".into() } else if lost == 0 { "Every key and button is back where it began.".into() } else { "Every key and button is back where it began, and out of the macros' triggers.".into() });
            cues.push(13);
            return;
        }
        if Self::bindable(self.row, self.col) {
            self.capture = Some(if self.col == 0 { Column::Keyboard } else { Column::Pad });
            self.note = None;
            cues.push(8);
            return;
        }
        self.note = Some(if self.col == 1 { "The sticks stay sticks.".into() } else { "The game has no key for this: its button only.".into() });
        cues.push(9);
    }

    /// A key pressed while one is awaited (its name, `binds::name_of`):
    /// Escape gives up, a key of the page's own is refused, any other goes
    /// on the row (swapping with the row that had it). A key while a button
    /// is awaited is nothing.
    pub fn capture_key(&mut self, vui: &Vui, name: &str, cues: &mut Vec<i32>) {
        let Some(c) = self.capture else { return };
        if name == "escape" {
            self.capture = None;
            cues.push(8);
            return;
        }
        if c != Column::Keyboard {
            return;
        }
        if binds::reserved(name) {
            self.note = Some(format!("{} is not for binding: choose another key.", binds::display(name)));
            cues.push(9);
            return;
        }
        let row = self.row as usize;
        let mut b = crate::settings::binds();
        let had = b.macros_with(&Input::Key(name.to_string()));
        let moved = b.bind_key_profile(row, name, crate::binds::pc_shortcuts());
        crate::settings::set_binds(b.clone());
        self.capture = None;
        let me = format!("{}: {}.", lang::text(&label(vui, row)), binds::display(name));
        let mut note = match moved {
            Moved::Swapped(o) if b.profile_key(o, crate::binds::pc_shortcuts()).is_none_or(str::is_empty) => format!("{me} {} has no key now.", label(vui, o)),
            Moved::Swapped(o) => format!("{me} {}: {}.", lang::text(&label(vui, o)), binds::display(b.profile_key(o, crate::binds::pc_shortcuts()).unwrap_or(""))),
            Moved::Freed(Some(old)) if !old.is_empty() => format!("{me} {} does nothing now.", binds::display(&old)),
            _ => me,
        };
        // the macros' triggers the key was in went with it (`bind_key`):
        // said, as a row is
        if !had.is_empty() {
            if crate::binds::pc_shortcuts() {
                note.push_str(&format!(" {} overrides {} in PC mode.", binds::display(name), macro_names(&had)));
            } else {
                note.push_str(&format!(" {} is no longer in a trigger of {}.", binds::display(name), macro_names(&had)));
            }
        }
        self.note = Some(note);
        cues.push(13);
    }

    /// A controller's button pressed while a capture waits (its bit index,
    /// as the controller has it, before any remap): the button on △ gives
    /// up; while a button is awaited any other goes on the row: on its
    /// field, swapping with the field it drove (or the row of the client's
    /// keys it was on); on a row of the client's keys, the field it drove
    /// taking the button the row had, or none.
    pub fn capture_button(&mut self, vui: &Vui, phys: u8, cues: &mut Vec<i32>) {
        let Some(c) = self.capture else { return };
        let mut b = crate::settings::binds();
        if b.field_of(phys) == binds::bit_index(crate::input::bit::TRIANGLE) {
            self.capture = None;
            cues.push(8);
            return;
        }
        if c == Column::Keyboard && b.field_of(phys) == binds::bit_index(crate::input::bit::SQUARE) {
            self.clear_key(cues);
            return;
        }
        if c != Column::Pad {
            return;
        }
        let row = self.row as usize;
        let moved = match ROWS[row].pad {
            Pad::Button(f) => match binds::bit_index(f) {
                Some(field) => b.bind_button(field, phys),
                None => return,
            },
            Pad::None => b.bind_row_button(row, phys),
            Pad::Stick(..) | Pad::KeysOnly => return,
        };
        crate::settings::set_binds(b.clone());
        self.capture = None;
        let me = format!("{}: {}.", lang::text(&label(vui, row)), binds::glyph(phys));
        // the other row, by what it has now: a button, or none
        let other = |or: usize, now: Option<u8>| match now {
            Some(g) => format!("{me} {}: {}.", lang::text(&label(vui, or)), binds::glyph(g)),
            None => format!("{me} {} has no button now.", label(vui, or)),
        };
        self.note = Some(match moved {
            Moved::Swapped(o) => match ROWS.iter().position(|r| r.pad == Pad::Button(1 << o)) {
                Some(or) => other(or, Some(b.button(o as u8)).filter(|&g| g != binds::NO_BUTTON)),
                None => me,
            },
            Moved::SwappedRow(r) => other(r, b.row_button(r)),
            Moved::FromMacros(ms) => format!("{me} {} is no longer in a trigger of {}.", binds::glyph(phys), macro_names(&ms)),
            _ => me,
        });
        cues.push(13);
    }

    /// While waiting for a key, only Clear key takes precedence over cancel.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        let hit = self.hits.at(p);
        if hit == Some(CLEAR_KEY) {
            return vec![key::SQUARE];
        }
        if self.capture.is_some() {
            return vec![key::TRIANGLE];
        }
        let Some(h) = hit else { return Vec::new() };
        let (entry, part) = (h / 4, h % 4);
        let mut keys = crate::pointer::steps(self.row, entry, key::UP, key::DOWN);
        if let Some(c) = match part {
            1 => Some(0),
            2 => Some(1),
            _ => None,
        } && c != self.col
        {
            keys.push(if c == 0 { key::LEFT } else { key::RIGHT });
        }
        if keys.is_empty() {
            keys.push(key::CROSS);
        }
        keys
    }

    /// The page in window `w`: the header, the rows in view, the help, the
    /// windows' keys, the legend. A direction held steps on.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, w: &mut Window, cues: &mut Vec<i32>) {
        let now = vui.time;
        if let Some((d, since, last)) = self.held
            && now - since >= REPEAT_AFTER
            && now - last >= REPEAT_EVERY
            && self.capture.is_none()
        {
            self.step(d, cues);
            self.held = Some((d, since, now));
        }
        self.hits.clear();
        w.draw(vui, r);
        let width = w.size[0];
        let rows = w.rows;
        self.shown = (rows - FIXED_ROWS).max(1);
        let n = Self::entries();
        if self.row < self.top {
            self.top = self.row;
        } else if self.row >= self.top + self.shown {
            self.top = self.row - self.shown + 1;
        }
        self.top = self.top.clamp(0, (n - self.shown).max(0));
        let dim = UI_COLORS[2];
        let (kx, px) = (width - KEY_X, width - PAD_X);
        w.text_box(vui, r, &wide("Keyboard"), kx, 1, KEY_W, 1, dim, 8);
        w.text_box(vui, r, &wide("Controller"), px, 1, PAD_W, 1, dim, 8);
        let b = crate::settings::binds();
        let pc = crate::binds::pc_shortcuts();
        let mut selected_chord = None;
        for (k, entry) in (self.top..(self.top + self.shown).min(n)).enumerate() {
            let at = k as i32 + 2;
            let on = entry == self.row;
            let c = UI_COLORS[on as usize];
            if entry == defaults() {
                w.text_box(vui, r, &wide("Defaults"), 40, at, width - KEY_X - 48, 1, c, 0);
                self.hits.push(rows_rect(w, vui, r, 40, at, width - KEY_X - 48, 1), entry * 4);
                continue;
            }
            let row = &ROWS[entry as usize];
            w.text_box(vui, r, &wide(&label(vui, entry as usize)), 40, at, width - KEY_X - 48, 1, c, 2);
            self.hits.push(rows_rect(w, vui, r, 40, at, width - KEY_X - 48, 1), entry * 4);
            // the cells: the selected one framed with its arrows
            let waiting = |col: Column| on && self.capture == Some(col);
            let mut kt = if waiting(Column::Keyboard) {
                "Press a key".to_string()
            } else {
                b.profile_key(entry as usize, pc).filter(|s| !s.is_empty()).map_or_else(|| "Unbound".to_string(), binds::display)
            };
            // A long chord can wrap past this single-line cell. Keep its
            // base key visible and spell out the selected binding below.
            if pc && kt.contains('+') && w.text_width(vui, r, &wide(&kt)) >= KEY_W - 8 {
                let short = kt.replace("Ctrl+", "C+").replace("Alt+", "A+").replace("Shift+", "S+");
                if on && self.col == 0 { selected_chord = Some(kt); }
                kt = short;
            }
            let pt = if waiting(Column::Pad) {
                "Press".to_string()
            } else {
                let glyph = |g: Option<u8>| g.map_or_else(|| "-".to_string(), |g| binds::glyph(g).to_string());
                match row.pad {
                    Pad::None => glyph(b.row_button(entry as usize)),
                    Pad::Button(f) => glyph(Some(b.button(binds::bit_index(f).unwrap_or(0))).filter(|&g| g != binds::NO_BUTTON)),
                    Pad::Stick(right, d) => format!("{} stick {}", if right { "R" } else { "L" }, arrow(d)),
                    Pad::KeysOnly => "-".to_string(),
                }
            };
            for (col, x, cw, t) in [(0, kx, KEY_W, kt), (1, px, PAD_W, pt)] {
                let sel = on && self.col == col;
                w.draw_frame(vui, r, x, at, cw, 1, if sel { 0x60 } else { 0x40 });
                let tc = if Self::bindable(entry, col) { UI_COLORS[0] } else { dim };
                w.text_box(vui, r, &wide(&t), x, at, cw, 1, tc, 8);
                self.hits.push(rows_rect(w, vui, r, x + 20, at, cw - 20, 1), entry * 4 + 1 + col);
            }
        }
        if on_screen(self.row, self.top, self.shown) {
            w.tick_r(vui, r, 36, self.row - self.top + 2, true);
        }
        // Controller shows the original position indicator for its binding list.
        if n > self.shown && !crate::settings::pc_mode() {
            let h = vui.font_height(r) - 4;
            let top = w.row_center(vui, r, 2)[1] - 4;
            let t = self.top as f32 / (n - self.shown) as f32;
            w.draw_vscroll(vui, r, [w.top_left()[0] + width - 24, top - 3], self.shown * h + 4, t);
        }
        // the help: what is awaited, the last change, or the row's help
        let list_end = self.shown + 3;
        let help = if let Some(c) = self.capture {
            let what = label(vui, self.row as usize);
            match c {
                Column::Pad => format!("Press the controller's button for {what}. |t gives up."),
                Column::Keyboard => format!("Press the key (or a middle or side mouse button, or turn the wheel) for {what}. Esc gives up."),
                _ => format!("Press the key for {what}. Esc gives up."),
            }
        } else if let Some(n) = &self.note {
            n.clone()
        } else if let Some(row) = ROWS.get(self.row as usize) {
            // a row of the client's keys, its button's cell: what a button
            // there does
            if self.col == 1 && row.pad == Pad::None {
                "A controller's button put here does what this key does, and no longer what it did in the game.".to_string()
            } else if let Some(chord) = selected_chord {
                format!("{chord}. {}", lang::text(&expand(vui, row.help)))
            } else {
                expand(vui, row.help)
            }
        } else {
            "Puts every key and button back as the game began. The macros (Options, Macros) keep what they press, and their triggers of keys no row has.".into()
        };
        w.text_box(vui, r, &wide(&help), 40, list_end, width - 80, 2, UI_COLORS[0], 2);
        w.text_box(vui, r, &wide(&window_keys(&b)), 40, list_end + 2, width - 80, 2, UI_COLORS[1], 0);
        let legend = format!("|x Change   |V|v Column   |t {}", vui.words.get(217, vui.language));
        let clear_x = width - 40 - KEY_W;
        w.text_box(vui, r, &wide(&legend), 40, rows - 1, clear_x - 56, 1, UI_COLORS[0], 0);
        if self.col == 0 && Self::bindable(self.row, self.col)
            && b.profile_key(self.row as usize, pc).is_some_and(|s| !s.is_empty())
        {
            w.draw_frame(vui, r, clear_x, rows - 1, KEY_W, 1, 0x40);
            w.text_box(vui, r, &wide("|s Clear key"), clear_x, rows - 1, KEY_W, 1, UI_COLORS[1], 8);
            self.hits.push(rows_rect(w, vui, r, clear_x + 20, rows - 1, KEY_W - 20, 1), CLEAR_KEY);
        }
    }
}

fn on_screen(row: i32, top: i32, shown: i32) -> bool {
    (top..top + shown).contains(&row)
}

fn arrow(d: Dir) -> char {
    match d {
        Dir::Up => '\u{2191}',
        Dir::Down => '\u{2193}',
        Dir::Left => '\u{2190}',
        Dir::Right => '\u{2192}',
    }
}

/// Macros by number, as a note says them: "Macro 3", "Macros 1 and 4",
/// "Macros 1, 2 and 5".
pub fn macro_names(ms: &[usize]) -> String {
    let n: Vec<String> = ms.iter().map(|m| (m + 1).to_string()).collect();
    match n.as_slice() {
        [] => String::new(),
        [one] => format!("Macro {one}"),
        [rest @ .., last] => format!("Macros {} and {last}", rest.join(", ")),
    }
}

/// A row's label, its WORDS.TXT words in.
pub fn label(vui: &Vui, row: usize) -> String {
    profile_label(vui, row, crate::settings::pc_mode())
}

fn profile_label(vui: &Vui, row: usize, pc: bool) -> String {
    if pc && let Some((bar, slot)) = binds::bar_slot(row) {
        let pc_slot = match bar {
            0..=3 => Some((bar / 2 + 1, (bar % 2) * 5 + slot + 1)),
            b if (crate::hudmenu::PC_ACTION_BAR..crate::hudmenu::PC_ACTION_BAR + 2).contains(&b) => Some((b - crate::hudmenu::PC_ACTION_BAR + 3, slot + 1)),
            _ => None,
        };
        if let Some((bar, slot)) = pc_slot { return format!("Bar {bar}: Gem {slot}"); }
    }
    ROWS.get(row).map_or_else(String::new, |r| expand(vui, r.label))
}

/// `s` with each `{N}` the word N of WORDS.TXT.
pub fn expand(vui: &Vui, s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}').and_then(|j| after[..j].parse::<i32>().ok().map(|n| (j, n))) {
            Some((j, n)) => {
                out.push_str(vui.words.get(n, vui.language));
                rest = &after[j + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The keys that are the windows' buttons now, by the glyph their legends
/// draw: ✕ Enter and E, △ Escape and Backspace, □ Q, ○ C, R1 Tab, R3 G and
/// Space (the attack's, and Space while the jump's row has it: in a window
/// it is the attack's, `binds::KeyEdge::space_attacks`), wherever the player
/// moved those rows, on two lines.
pub fn window_keys(b: &binds::Binds) -> String {
    let keys = |ids: &[&str]| -> String {
        let mut v: Vec<String> = ids.iter().filter_map(|id| binds::row_named(id)).filter_map(|r| b.key(r)).filter(|k| !k.is_empty()).map(binds::display).collect();
        if ids.contains(&"attack") && binds::space_is_jumps(b) {
            v.push(binds::display("space"));
        }
        if v.is_empty() { lang::text("Unbound").into_owned() } else { v.join(", ") }
    };
    format!(
        "In a window:  |x {}   |t {}   |s {}\n|c {}   |8 {}   |( {}",
        keys(&["chat", "use"]),
        keys(&["start_menu", "back"]),
        keys(&["talk"]),
        keys(&["history"]),
        keys(&["next_target"]),
        keys(&["attack"]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pointer::testing::{NullRaster, mid, vui};
    use crate::settings::{self, testing};

    #[test]
    fn pc_labels_match_all_visible_gems_without_changing_controller_labels() {
        let vui = vui();
        for bar in 1..=4 {
            for gem in 1..=10 {
                let id = if bar <= 2 {
                    format!("bar{}_slot{}", (bar - 1) * 2 + (gem - 1) / 5 + 1, (gem - 1) % 5 + 1)
                } else { format!("pcbar{bar}_slot{gem}") };
                let row = binds::row_named(&id).unwrap();
                assert_eq!(profile_label(&vui, row, true), format!("Bar {bar}: Gem {gem}"), "{id}");
                assert_eq!(profile_label(&vui, row, false), expand(&vui, ROWS[row].label), "controller {id}");
            }
        }
    }

    fn drawn(page: &mut ControlsPage, w: &mut Window) {
        let vui = vui();
        page.draw(&vui, &mut NullRaster, w, &mut Vec::new());
    }

    fn window() -> Window {
        let vui = vui();
        let mut w = Window::default();
        w.init(&vui, &NullRaster, [320, 224], 600, ControlsPage::window_rows(vui.font_height(&NullRaster)), 0);
        w.open(true);
        w
    }

    /// The windows' keys line answers a player: □ is Q, so a trade is
    /// confirmed with Q; moving Talk's Q onto 7 says 7.
    #[test]
    fn the_windows_keys_say_which_key_is_which_glyph() {
        let mut b = binds::Binds::default();
        assert_eq!(window_keys(&b), "In a window:  |x Enter, E   |t Esc, Backspace   |s Q\n|c C   |8 Tab   |( G, Space");
        b.bind_key(binds::row_named("talk").unwrap(), "7");
        assert!(window_keys(&b).contains("|s 7\n"), "{}", window_keys(&b));
        b.bind_key(binds::row_named("use").unwrap(), "q");
        assert!(window_keys(&b).contains("|x Enter, Q "), "{}", window_keys(&b));
    }

    /// By the keys: down a row, ✕ waits for a key; the key goes on the row
    /// (a swap with the row that had it, said); Escape while waiting gives
    /// up; right to the controller's column, ✕ waits for a button, the
    /// button goes on the field (the swap's other field said); △ backs out.
    /// The control: the same steps without the capture's key leave the
    /// layout the default.
    #[test]
    fn rebinding_by_the_keys() {
        testing::reset(false);
        let vui = vui();
        let mut page = ControlsPage::default();
        let mut w = window();
        let mut cues = Vec::new();
        drawn(&mut page, &mut w);
        let attack = binds::row_named("attack").unwrap() as i32;
        for _ in 0..attack {
            page.key(key::DOWN, true, 0, &mut cues);
            page.key(key::DOWN, false, 0, &mut cues);
        }
        assert_eq!(page.row, attack);
        page.key(key::CROSS, true, 0, &mut cues);
        assert_eq!(page.capture, Some(Column::Keyboard));
        // a button while a key is awaited: nothing, unless it is △
        page.capture_button(&vui, binds::bit_index(crate::input::bit::CROSS).unwrap(), &mut cues);
        assert_eq!(page.capture, Some(Column::Keyboard));
        assert!(settings::binds().is_default(), "the control: nothing yet");
        page.capture_key(&vui, "q", &mut cues);
        assert_eq!(page.capture, None);
        let b = settings::binds();
        assert_eq!((b.key(attack as usize), b.key(binds::row_named("talk").unwrap())), (Some("q"), Some("g")));
        assert_eq!(page.note.as_deref(), Some("(null) (hold): Q. Talk (hold: (null)): G."));
        // F11 is refused and the capture waits on; Escape gives up
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_key(&vui, "f11", &mut cues);
        assert_eq!(page.capture, Some(Column::Keyboard));
        page.capture_key(&vui, "escape", &mut cues);
        assert_eq!(page.capture, None);
        assert_eq!(settings::binds(), b, "unchanged");
        // the controller's column: ✕ on ○
        page.key(key::RIGHT, true, 0, &mut cues);
        page.key(key::CROSS, true, 0, &mut cues);
        assert_eq!(page.capture, Some(Column::Pad));
        page.capture_key(&vui, "x", &mut cues);
        assert_eq!(page.capture, Some(Column::Pad), "a key while a button is awaited");
        let (cross, circle) = (binds::bit_index(crate::input::bit::CROSS).unwrap(), binds::bit_index(crate::input::bit::CIRCLE).unwrap());
        page.capture_button(&vui, circle, &mut cues);
        let b = settings::binds();
        assert_eq!((b.button(cross), b.button(circle)), (circle, cross));
        assert_eq!(page.note.as_deref(), Some("(null) (hold): |c. Quick menu: (null): |x."));
        // the button on △ gives up a capture
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_button(&vui, binds::bit_index(crate::input::bit::TRIANGLE).unwrap(), &mut cues);
        assert_eq!(page.capture, None);
        assert_eq!(settings::binds(), b);
        // △ backs out to the menu
        assert!(page.key(key::TRIANGLE, true, 0, &mut cues));
        testing::reset(false);
    }

    /// The macros are not on this page any more (their own page has them),
    /// but a row moved onto a key in a macro's trigger takes it, the trigger
    /// with it, and says so; a field given a button in a trigger likewise;
    /// Defaults keeps a macro's trigger of a key no row has. The controls: a
    /// row moved onto a free key says nothing of a macro, and the page's
    /// entries are the rows and Defaults.
    #[test]
    fn a_row_takes_its_key_and_button_back_from_a_macro() {
        testing::reset(false);
        let vui = vui();
        let mut cues = Vec::new();
        assert_eq!(ControlsPage::entries(), ROWS.len() as i32 + 1, "the rows and Defaults alone");
        let mut b = binds::Binds::default();
        let l3 = binds::bit_index(crate::input::bit::L3).unwrap();
        b.set_trigger(0, None, vec![Input::Key("7".into())]).unwrap();
        b.set_trigger(2, None, vec![Input::Key("7".into()), Input::Button(l3)]).unwrap();
        b.set_trigger(3, None, vec![Input::Key("b".into())]).unwrap();
        b.set_trigger(4, None, vec![Input::Button(binds::bit_index(crate::input::bit::R3).unwrap())]).unwrap();
        settings::set_binds(b);
        let mut page = ControlsPage::default();
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_key(&vui, "7", &mut cues);
        assert_eq!(page.note.as_deref(), Some("Walk forward: 7. W does nothing now. 7 is no longer in a trigger of Macros 1 and 3."));
        let b = settings::binds();
        assert!(b.macros[0].triggers.is_empty() && b.macros[2].triggers.is_empty());
        assert_eq!(b.remap(crate::input::bit::L3), crate::input::bit::L3, "the trigger's L3 the game's again");
        // the control: a free key
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_key(&vui, "8", &mut cues);
        assert_eq!(page.note.as_deref(), Some("Walk forward: 8. 7 does nothing now."));
        // R3 put back on the chat line's field: macro 5's trigger goes
        page.row = binds::row_named("chat").unwrap() as i32;
        page.col = 1;
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_button(&vui, binds::bit_index(crate::input::bit::R3).unwrap(), &mut cues);
        assert_eq!(page.note.as_deref(), Some("(null): |(. |( is no longer in a trigger of Macro 5."));
        assert!(settings::binds().macros[4].triggers.is_empty());
        // Defaults: U, no row's, stays macro 4's
        page.row = defaults();
        page.key(key::CROSS, true, 0, &mut cues);
        let b = settings::binds();
        assert_eq!(b.macros[3].triggers, vec![vec![Input::Key("b".into())]]);
        assert_eq!(b.controls_defaults(), b, "every key and button back");
        testing::reset(false);
    }

    /// A stick's button cannot be moved (sound 9, said); a row moved onto a
    /// free key says its old key does nothing; △'s row takes a key, and a row
    /// it takes one from is said to have none; Defaults puts everything back.
    #[test]
    fn what_cannot_move_and_defaults() {
        testing::reset(false);
        let vui = vui();
        let mut page = ControlsPage { col: 1, ..Default::default() };
        let mut cues = Vec::new();
        page.key(key::CROSS, true, 0, &mut cues);
        assert_eq!((page.capture, cues.last()), (None, Some(&9)), "walk forward's stick");
        assert_eq!(page.note.as_deref(), Some("The sticks stay sticks."));
        page.row = binds::row_named("hide_ui").unwrap() as i32;
        page.col = 0;
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_key(&vui, "8", &mut cues);
        assert_eq!(page.note.as_deref(), Some("Hide UI: 8. H does nothing now."));
        // △'s row, which the game gives no key, takes one; Talk's, given it,
        // is left with none
        page.row = binds::row_named("clear_target").unwrap() as i32;
        page.key(key::CROSS, true, 0, &mut cues);
        assert_eq!(page.capture, Some(Column::Keyboard));
        page.capture_key(&vui, "q", &mut cues);
        assert_eq!(page.note.as_deref(), Some("Let the target go: Q. Talk (hold: (null)) has no key now."));
        assert_eq!(settings::binds().alias("q"), binds::Alias::Button(crate::input::bit::TRIANGLE));
        assert!(!settings::binds().is_default());
        page.row = defaults();
        page.key(key::CROSS, true, 0, &mut cues);
        assert!(settings::binds().is_default());
        testing::reset(false);
    }

    /// Live petition 7663: in the PC interface Defaults puts back the keys
    /// that are the PC's own, and pressed again the shared ones and the
    /// controller's buttons too. The control: nothing shared moved, the first
    /// press says it is done.
    #[test]
    fn defaults_in_the_pc_interface_reaches_the_controllers_buttons() {
        testing::reset(false);
        settings::set_ui_mode(true).unwrap();
        assert!(crate::binds::pc_shortcuts());
        let mut cues = Vec::new();
        let mut page = ControlsPage { row: defaults(), ..Default::default() };
        let mut b = settings::binds();
        let autorun = binds::row_named("autorun").unwrap();
        b.bind_key_profile(autorun, "y", true);
        settings::set_binds(b.clone());
        page.key(key::CROSS, true, 0, &mut cues);
        assert!(settings::binds().is_default());
        assert_eq!(page.note.as_deref(), Some("PC keyboard overrides are reset; shared bindings and macros are kept."), "the control");
        let right = binds::bit_index(crate::input::bit::RIGHT).unwrap();
        b.bind_row_button(binds::row_named("hide_ui").unwrap(), right);
        settings::set_binds(b);
        page.key(key::CROSS, false, 0, &mut cues);
        page.key(key::CROSS, true, 0, &mut cues);
        assert_eq!(settings::binds().describe(), "hide_ui on button right, pad right on nothing");
        assert_eq!(page.note.as_deref(), Some("PC keyboard overrides are reset. Press Defaults again for the shared keys and the controller's buttons."));
        page.key(key::CROSS, false, 0, &mut cues);
        page.key(key::CROSS, true, 0, &mut cues);
        assert!(settings::binds().is_default());
        assert_eq!(page.note.as_deref(), Some("Every key and button is back where it began."));
        testing::reset(false);
    }

    /// F3 20261024-145732 (a key of the client's on R3): a row of the client's
    /// keys takes a button in its controller's cell; the field it came from is said to
    /// have none; moved on to another button, the field that button drove
    /// takes R3 back; a field given the row's button gives the row its own,
    /// here none.
    /// The control: a stick's row still takes none.
    #[test]
    fn a_row_of_the_clients_keys_takes_a_button() {
        testing::reset(false);
        let vui = vui();
        let mut cues = Vec::new();
        let (hide, chat) = (binds::row_named("hide_ui").unwrap(), binds::row_named("chat").unwrap());
        let bit = |b: u16| binds::bit_index(b).unwrap();
        let mut page = ControlsPage { row: hide as i32, col: 1, ..Default::default() };
        page.key(key::CROSS, true, 0, &mut cues);
        assert_eq!(page.capture, Some(Column::Pad));
        page.capture_button(&vui, bit(crate::input::bit::R3), &mut cues);
        let b = settings::binds();
        assert_eq!((b.row_button(hide), b.button(bit(crate::input::bit::R3))), (Some(bit(crate::input::bit::R3)), binds::NO_BUTTON));
        assert_eq!(page.note.as_deref(), Some("Hide UI: |(. (null) has no button now."));
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_button(&vui, bit(crate::input::bit::L3), &mut cues);
        assert_eq!(page.note.as_deref(), Some("Hide UI: |9. Autorun: |(."));
        // the chat line's own cell takes L3 off Hide UI, and had no button to
        // give it: R3 is Autorun's now
        page.row = chat as i32;
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_button(&vui, bit(crate::input::bit::L3), &mut cues);
        assert_eq!(page.note.as_deref(), Some("(null): |9. Hide UI has no button now."));
        assert_eq!(settings::binds().row_button(hide), None);
        // the control
        page.row = binds::row_named("walk_forward").unwrap() as i32;
        page.key(key::CROSS, true, 0, &mut cues);
        assert_eq!((page.capture, page.note.as_deref()), (None, Some("The sticks stay sticks.")));
        testing::reset(false);
    }

    /// Held up or down steps on after 400 ms, every 90 ms, and stops when
    /// let go; the list scrolls to keep the selection in view.
    #[test]
    fn a_held_direction_repeats_and_the_list_scrolls() {
        testing::reset(false);
        let mut vui = vui();
        let mut page = ControlsPage::default();
        let mut w = window();
        let mut cues = Vec::new();
        page.draw(&vui, &mut NullRaster, &mut w, &mut cues);
        page.key(key::DOWN, true, 1000, &mut cues);
        for t in (1000..=2000).step_by(10) {
            vui.time = t;
            page.draw(&vui, &mut NullRaster, &mut w, &mut cues);
        }
        // 1 at the press, then at 1400, 1490, ... 1940: 7 more
        assert_eq!(page.row, 8);
        page.key(key::DOWN, false, 2000, &mut cues);
        vui.time = 3000;
        page.draw(&vui, &mut NullRaster, &mut w, &mut cues);
        assert_eq!(page.row, 8, "let go");
        // to the end: Defaults in view at the bottom
        for _ in 0..ControlsPage::entries() {
            page.key(key::DOWN, true, 0, &mut cues);
            page.key(key::DOWN, false, 0, &mut cues);
        }
        page.draw(&vui, &mut NullRaster, &mut w, &mut cues);
        assert_eq!(page.row, defaults());
        assert_eq!(page.top, ControlsPage::entries() - page.shown);
        assert_eq!(cues.last(), Some(&9), "the end");
        testing::reset(false);
    }

    #[test]
    fn wheel_scrolls_by_whole_rows_and_keeps_the_captured_binding_in_place() {
        let mut page = ControlsPage::default();
        page.scroll(-0.5);
        assert_eq!(page.row, 0);
        page.scroll(-2.5);
        assert_eq!(page.row, 3);
        page.capture = Some(Column::Keyboard);
        page.scroll(10.);
        assert_eq!(page.row, 3);
        page.capture = None;
        page.scroll(10.);
        assert_eq!(page.row, 0);
        page.scroll(-10_000.);
        assert_eq!(page.row, defaults());
    }

    #[test]
    fn clear_key_button_distinguishes_minus_and_works_during_capture() {
        use crate::pointer::testing::Said;
        testing::reset(false);
        let vui = vui();
        let mut w = window();
        let mut page = ControlsPage::default();
        let mut cues = Vec::new();
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_key(&vui, "-", &mut cues);
        let mut text = Said::default();
        page.draw(&vui, &mut text, &mut w, &mut cues);
        assert!(text.0.iter().any(|s| s == "-"));
        assert!(text.0.iter().any(|s| s.contains("Clear key")));
        let clear = page.hits.middle_of(CLEAR_KEY).unwrap();
        assert_eq!(page.point(clear), vec![key::SQUARE]);
        page.key(key::CROSS, true, 0, &mut cues);
        drawn(&mut page, &mut w);
        assert_eq!(page.capture, Some(Column::Keyboard));
        for k in page.point(clear) {
            page.key(k, true, 0, &mut cues);
        }
        assert_eq!(page.capture, None);
        assert_eq!(page.note.as_deref(), Some("Key cleared."));
        assert_eq!(settings::binds().alias("-"), binds::Alias::Nothing);
        let mut text = Said::default();
        page.draw(&vui, &mut text, &mut w, &mut cues);
        assert!(text.0.iter().any(|s| s == "Unbound"));
        assert!(page.hits.middle_of(CLEAR_KEY).is_none());
        assert!(page.point(clear).is_empty());
        testing::reset(false);
    }

    #[test]
    fn clear_key_is_only_for_the_selected_keyboard_cell() {
        testing::reset(false);
        let mut w = window();
        let mut cues = Vec::new();
        let mut page = ControlsPage { row: binds::row_named("talk").unwrap() as i32, col: 1, ..Default::default() };
        for (row, col) in [(page.row, 1), (defaults(), 0)] {
            (page.row, page.col) = (row, col);
            drawn(&mut page, &mut w);
            assert!(page.hits.middle_of(CLEAR_KEY).is_none());
            page.key(key::SQUARE, true, 0, &mut cues);
            assert!(settings::binds().is_default());
        }
        page.row = 0;
        page.key(113, true, 0, &mut cues); // Q on the title screen
        assert_eq!(settings::binds().alias("w"), binds::Alias::Nothing);
        page.key(key::CROSS, true, 0, &mut cues);
        page.capture_key(&vui(), "q", &mut cues);
        assert_eq!(settings::binds().alias("q"), binds::Alias::To("w"), "Q stays bindable");
        testing::reset(false);
    }

    /// A pointer: a row's words select it, a cell its column, the selection
    /// already there is ✕; while a key is awaited, a click outside cancels. The
    /// control: with no rows drawn nothing is hit.
    #[test]
    fn a_pointer_on_the_controls() {
        testing::reset(false);
        let vui = vui();
        let mut page = ControlsPage::default();
        let mut w = window();
        assert!(page.point([320.0, 200.0]).is_empty(), "nothing drawn yet");
        drawn(&mut page, &mut w);
        let width = w.size[0];
        let cell = |w: &Window, k: i32, x: i32, cw: i32| mid(rows_rect(w, &vui, &NullRaster, x + 20, k + 2, cw - 20, 1));
        let words = |w: &Window, k: i32| mid(rows_rect(w, &vui, &NullRaster, 40, k + 2, 100, 1));
        assert_eq!(page.point(words(&w, 3)), vec![key::DOWN, key::DOWN, key::DOWN]);
        assert_eq!(page.point(cell(&w, 0, width - PAD_X, PAD_W)), vec![key::RIGHT], "the controller's column");
        assert_eq!(page.point(cell(&w, 0, width - KEY_X, KEY_W)), vec![key::CROSS], "the selection: ✕");
        assert_eq!(page.point(words(&w, 0)), vec![key::CROSS]);
        page.capture = Some(Column::Keyboard);
        assert_eq!(page.point([1.0, 1.0]), vec![key::TRIANGLE], "a click gives up");
        testing::reset(false);
    }
}
