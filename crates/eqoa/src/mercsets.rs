//! A merc's saved spell sets, over its spell window (`mercplay`'s
//! `SPELLS_MODE`; go-eqoa-server's `mercspellsets.go`, the server owner's of
//! 2026-12-18: "for mercs save spellsets as options for players, for each
//! class"). The window's Sets button (L2; Z on the keyboard; a click) opens a
//! list: Save as New Set, then the player's sets of the merc's class (a set
//! saved on one wizard is offered on every wizard of theirs). A set opens its
//! choices: Load (its ten onto the merc's slots; a spell the merc can't cast
//! stays empty, and the server says how many), Save Over (the merc's ten now
//! under its name), Rename, Delete (asked again). A new set's name and a
//! rename are typed in the game's edit box. Nothing changes here: each choice
//! is asked (0x7E76's asks 5-8) and the server's state brings the list back.

use crate::editbox::{EditBox, EditUp};
use crate::pointer::{Hits, MOVED, key};
use net::mercwin::{SET_NAME_MAX, SpellSets};
use vi::ui::{Raster, Vui, wide};

/// The window's Sets button, in the band right of the level tabs.
pub const BUTTON: [i32; 4] = [500, 9, 628, 33];
/// The button's hit (none of the panel's rows).
const BUTTON_HIT: i32 = -10;
/// The panel's left, top and width; a row's height.
const PANEL: [i32; 3] = [180, 60, 280];
const ROW: i32 = 24;

/// What the panel asks of the server (or the window).
#[derive(Clone, Debug, PartialEq)]
pub enum SetsOut {
    Save(String),
    Load(String),
    Delete(String),
    Rename(String, String),
    /// a UI sound
    Sound(i32),
}

/// Where the panel is.
#[derive(Clone, Debug, Default, PartialEq)]
enum Page {
    /// Save as New Set, then the sets
    #[default]
    List,
    /// a set's choices
    Set(String),
    /// a set's deletion, asked again
    Delete(String),
}

/// The edit box's purpose.
#[derive(Clone, Debug, PartialEq)]
enum Typing {
    New,
    Rename(String),
}

/// The panel: its page, the selected row, the edit box.
#[derive(Default)]
pub struct SetsPanel {
    pub visible: bool,
    page: Page,
    sel: i32,
    edit: EditBox,
    typing: Option<Typing>,
    hits: Hits,
}

/// A set's choices on its page.
const CHOICES: [&str; 4] = ["Load", "Save Over", "Rename", "Delete"];

impl SetsPanel {
    /// Up over the window, at its list.
    pub fn open(&mut self) {
        self.visible = true;
        self.page = Page::List;
        self.sel = 0;
        self.typing = None;
    }

    /// The edit box has the keyboard.
    pub fn typing(&self) -> bool {
        self.visible && self.typing.is_some()
    }

    /// The rows of the page shown, and whether each may be chosen.
    fn rows(&self, sets: &SpellSets) -> Vec<(String, bool)> {
        match &self.page {
            Page::List => {
                let mut out = vec![if sets.full() {
                    (format!("Save as New Set ({} of {}, full)", sets.list.len(), sets.most), false)
                } else {
                    ("Save as New Set".to_string(), true)
                }];
                for s in &sets.list {
                    let n = s.slots.iter().filter(|&&v| v != 0).count();
                    out.push((format!("{}  ({n} spells)", s.name), true));
                }
                out
            }
            Page::Set(_) => CHOICES.iter().map(|c| (c.to_string(), true)).collect(),
            Page::Delete(name) => vec![(format!("Delete \"{name}\""), true), ("Keep it".to_string(), true)],
        }
    }

    /// The panel's title for the page.
    fn title(&self, class: &str) -> String {
        match &self.page {
            Page::List => format!("Spell Sets: {class}"),
            Page::Set(name) => name.clone(),
            Page::Delete(_) => "Delete this set?".to_string(),
        }
    }

    /// The edit box up for a name (`with` in it).
    fn start_typing(&mut self, t: Typing, with: &str, now: i64) {
        let e = &mut self.edit;
        e.set_rows(1);
        e.set_multi_line(false);
        e.set_center([320, 180]);
        e.set_max_length(SET_NAME_MAX + 1);
        // (`clean_name`: the server keeps ASCII ones)
        e.set_letters(false);
        e.title = wide(match t {
            Typing::New => "Name the new spell set",
            Typing::Rename(_) => "Rename the spell set",
        });
        e.set_text(&wide(with));
        e.focus(now);
        self.typing = Some(t);
    }

    /// A key, down or up (the game's codes; the edit box's while typing).
    pub fn key(&mut self, vui: &Vui, r: &dyn Raster, sets: &SpellSets, k: i32, down: bool, now: i64, out: &mut Vec<SetsOut>) {
        if let Some(t) = self.typing.clone() {
            if !down {
                self.edit.key_up(k);
                return;
            }
            let mut cues = Vec::new();
            let up = self.edit.key(vui, r, k, now, &mut cues);
            out.extend(cues.into_iter().map(SetsOut::Sound));
            match up {
                EditUp::Done(_) => {
                    self.typing = None;
                    let name = clean_name(&String::from_utf16_lossy(&self.edit.text));
                    if name.is_empty() {
                        out.push(SetsOut::Sound(10));
                        return;
                    }
                    match t {
                        Typing::New => out.push(SetsOut::Save(name)),
                        Typing::Rename(from) if from != name => out.push(SetsOut::Rename(from, name)),
                        Typing::Rename(_) => {}
                    }
                    self.visible = false;
                }
                EditUp::Cancel => self.typing = None,
                EditUp::None => {}
            }
            return;
        }
        if !down {
            return;
        }
        let rows = self.rows(sets);
        let n = rows.len() as i32;
        self.sel = self.sel.clamp(0, (n - 1).max(0));
        match k {
            19 | key::UP => {
                self.sel = (self.sel - 1).rem_euclid(n.max(1));
                out.push(SetsOut::Sound(11));
            }
            20 | key::DOWN => {
                self.sel = (self.sel + 1) % n.max(1);
                out.push(SetsOut::Sound(11));
            }
            27 | key::TRIANGLE => {
                out.push(SetsOut::Sound(8));
                match &self.page {
                    Page::List => self.visible = false,
                    Page::Set(name) | Page::Delete(name) => {
                        let at = sets.list.iter().position(|s| &s.name == name).map_or(0, |i| i as i32 + 1);
                        self.page = Page::List;
                        self.sel = at;
                    }
                }
            }
            // L2 again: down
            key::L2 => {
                out.push(SetsOut::Sound(8));
                self.visible = false;
            }
            13 | key::CROSS => {
                let Some((_, on)) = rows.get(self.sel as usize) else { return };
                if !on {
                    out.push(SetsOut::Sound(10));
                    return;
                }
                out.push(SetsOut::Sound(13));
                match self.page.clone() {
                    Page::List if self.sel == 0 => self.start_typing(Typing::New, "", now),
                    Page::List => {
                        if let Some(s) = sets.list.get(self.sel as usize - 1) {
                            self.page = Page::Set(s.name.clone());
                            self.sel = 0;
                        }
                    }
                    Page::Set(name) => match self.sel {
                        0 => {
                            out.push(SetsOut::Load(name));
                            self.visible = false;
                        }
                        1 => {
                            out.push(SetsOut::Save(name));
                            self.visible = false;
                        }
                        2 => self.start_typing(Typing::Rename(name.clone()), &name, now),
                        _ => {
                            self.page = Page::Delete(name);
                            self.sel = 1; // Keep it, first
                        }
                    },
                    Page::Delete(name) => {
                        if self.sel == 0 {
                            out.push(SetsOut::Delete(name));
                        }
                        self.page = Page::List;
                        self.sel = 0;
                    }
                }
            }
            _ => {}
        }
    }

    /// The state came back: a set the page names that is gone (deleted,
    /// renamed elsewhere) takes it back to the list.
    pub fn refresh(&mut self, sets: &SpellSets) {
        if let Page::Set(name) | Page::Delete(name) = &self.page
            && !sets.list.iter().any(|s| &s.name == name)
        {
            self.page = Page::List;
            self.sel = 0;
        }
    }

    /// A pointer at frame point `p` on the panel: the edit box's while
    /// typing; a row, selected (`MOVED`) or, selected already, chosen (✕);
    /// off the panel, △.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        if self.typing.is_some() {
            return self.edit.point(p).flatten().into_iter().collect();
        }
        match self.hits.at(p) {
            Some(i) if i >= 0 && i == self.sel => vec![key::CROSS],
            Some(i) if i >= 0 => {
                self.sel = i;
                vec![MOVED]
            }
            Some(_) => Vec::new(),
            None => vec![key::TRIANGLE],
        }
    }

    /// The panel over the window, and the edit box over it while typing.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, sets: &SpellSets, class: &str, now: i64, cues: &mut Vec<i32>) {
        if !self.visible {
            return;
        }
        self.hits.clear();
        let rows = self.rows(sets);
        self.sel = self.sel.clamp(0, (rows.len() as i32 - 1).max(0));
        let [x, y, w] = PANEL;
        // the legend below the last row (which ends at ROW * (n + 2) + 4), with a gap
        let legend_y = y + ROW * (rows.len() as i32 + 2) + 10;
        let h = legend_y - y + ROW + 2;
        let rect = [x, y, x + w, y + h];
        r.fill_fan([0.08, 0.06, 0.04, 0.95], [[rect[0], rect[1]], [rect[2], rect[1]], [rect[2], rect[3]], [rect[0], rect[3]]]);
        crate::bags::outline(r, [0.62, 0.52, 0.28, 1.0], rect, 2);
        self.hits.push(rect, -1);
        let gold = [1.0, 0.85, 0.4, 1.0];
        let title = wide(&self.title(class));
        let tw = vui.string_width(r, &title);
        vui.draw_string_ex(r, &title, x + (w - tw) / 2, y + 6, gold, true);
        for (i, (label, on)) in rows.iter().enumerate() {
            let top = y + ROW * (i as i32 + 1) + 6;
            let row = [x + 6, top, x + w - 6, top + ROW - 2];
            if i as i32 == self.sel {
                r.fill_fan([0.35, 0.27, 0.1, 0.9], [[row[0], row[1]], [row[2], row[1]], [row[2], row[3]], [row[0], row[3]]]);
            }
            let c = if !on { [0.55, 0.55, 0.55, 1.0] } else if i as i32 == self.sel { [1.0, 1.0, 0.0, 1.0] } else { [1.0; 4] };
            vui.draw_string_ex(r, &wide(label), row[0] + 8, row[1] + 1, c, true);
            self.hits.push(row, i as i32);
        }
        // the pad's legend, in its glyphs (the dye picker's way)
        let legend = wide("|x Choose   |t Back");
        let mut win = vi::ui::Window::default();
        let lw = win.text_width(vui, r, &legend);
        win.init(vui, r, [x, legend_y], w, 1, 0);
        win.open(true);
        win.draw_text_internal(vui, r, &legend, x + (w - lw) / 2, legend_y, [0.85, 0.85, 0.85, 1.0], 1);
        if self.typing.is_some() {
            self.edit.draw(vui, r, now, cues);
        }
    }
}

/// The Sets button on the window (L2's glyph and "Sets"), noted for a
/// pointer.
pub fn draw_button(vui: &Vui, r: &mut dyn Raster, hits: &mut Hits) {
    let b = BUTTON;
    r.fill_fan([0.12, 0.1, 0.06, 0.9], [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]]);
    crate::bags::outline(r, [0.62, 0.52, 0.28, 1.0], b, 1);
    let label = wide("Sets");
    let w = vui.string_width(r, &label);
    let glyph = if crate::settings::pc_mode() { 0 } else { vui.entry(192).uv1[0] + 4 };
    let x = b[0] + (b[2] - b[0] - w - glyph) / 2;
    if glyph > 0 {
        vui.blit_ex(r, 192, [x, b[1] + (b[3] - b[1] - vui.entry(192).uv1[1]) / 2], 3, 1.0, 0);
    }
    vui.draw_string_ex(r, &label, x + glyph, b[1] + 3, [1.0; 4], true);
    hits.push(b, BUTTON_HIT);
}

/// Whether the button is under frame point `p`.
pub fn on_button(hits: &Hits, p: [f32; 2]) -> bool {
    hits.at(p) == Some(BUTTON_HIT)
}

/// A name as the server keeps it: printable ASCII but `|`, its spaces
/// trimmed and runs of them one, at most [`SET_NAME_MAX`] characters.
pub fn clean_name(s: &str) -> String {
    let kept: String = s.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|&c| (' '..='~').contains(&c) && c != '|').collect();
    let mut out = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    out.truncate(SET_NAME_MAX);
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::mercwin::{SLOTS, SpellSet};

    fn sets(names: &[&str], most: u8) -> SpellSets {
        SpellSets { most, list: names.iter().map(|n| SpellSet { name: n.to_string(), slots: [0; SLOTS] }).collect() }
    }

    #[test]
    fn names_are_cleaned_as_the_server_keeps_them() {
        assert_eq!(clean_name("  Raid   Night "), "Raid Night");
        assert_eq!(clean_name("a|b\u{e9}"), "ab");
        assert_eq!(clean_name(&"x".repeat(30)).len(), SET_NAME_MAX);
        assert_eq!(clean_name("   "), "");
    }

    /// The list's rows: Save as New Set, then the sets; full, the first is
    /// shown greyed and refused.
    #[test]
    fn the_list_and_a_full_class() {
        let mut p = SetsPanel::default();
        p.open();
        let rows = p.rows(&sets(&["Nukes", "Raid"], 10));
        assert_eq!(rows.len(), 3);
        assert!(rows[0].1 && rows[1].0.starts_with("Nukes"));
        let full = p.rows(&sets(&["a", "b"], 2));
        assert!(!full[0].1 && full[0].0.contains("full"));
    }
}
