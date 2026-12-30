//! One mercenary at a time, using the disc's window, font, bars and glyphs.
use crate::pointer::{Hits, key};
use crate::ui::Layout;
use net::mercmenu::{Field, Menu};
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

pub const MESSAGE: u32 = 0x7EF7_0001;
pub const MODE: i32 = 68;
pub const EDIT: u32 = 0x7EF7_0002;
pub const PORTRAIT: [i32; 4] = [80, 140, 247, 329];
const PREVIOUS: i32 = 100;
const NEXT: i32 = 101;
const BACK: i32 = 102;
/// The pages: the overview with the portrait, what it fights as, and its
/// health, power, armour, stats and resists (read only; Heirloom petition
/// 4694), from a server that sends them.
pub const OVERVIEW: u8 = 0;
const BUILD: u8 = 1;
const STATS: u8 = 2;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Close,
    Slot(u8),
    Set(u8, String),
    Text(u8),
    Spells,
    Gear,
}

#[derive(Default)]
pub struct MercenaryMenu {
    pub slot: u8,
    /// The page up (the fields' own number): the overview, Build or Stats.
    pub page: u8,
    selected: usize,
    popup: Option<(Field, usize)>,
    window: Window,
    pick: Window,
    hits: Hits,
}

impl MercenaryMenu {
    pub fn open(&mut self) {
        self.slot = self.slot.clamp(1, 3);
        self.selected = 0;
        self.page = OVERVIEW;
        self.popup = None;
    }

    pub fn close_popup(&mut self) { self.popup = None; }

    fn fields<'a>(&self, data: Option<&'a Menu>) -> Vec<&'a Field> {
        data.into_iter().flat_map(|m| &m.fields).filter(|f| f.page == self.page).collect()
    }

    pub fn key(&mut self, k: i32, down: bool, data: Option<&Menu>, cues: &mut Vec<i32>) -> Option<Action> {
        if !down { return None; }
        if matches!(k, 27 | key::TRIANGLE) {
            cues.push(8);
            if self.popup.take().is_some() { return None; }
            if self.page != OVERVIEW { self.page = OVERVIEW; self.selected = 0; return None; }
            return Some(Action::Close);
        }
        if let Some((field, selected)) = self.popup.as_mut() {
            let n = field.options.len();
            match k {
                19 | key::UP if n > 0 => { *selected = (*selected + n - 1) % n; cues.push(11); }
                20 | key::DOWN if n > 0 => { *selected = (*selected + 1) % n; cues.push(11); }
                13 | key::CROSS if n > 0 => {
                    let out = Action::Set(field.id, field.options[*selected].clone());
                    self.popup = None;
                    cues.push(5);
                    return Some(out);
                }
                _ => {}
            }
            return None;
        }
        if matches!(k, 17 | key::LEFT | key::L1 | 18 | key::RIGHT | key::R1) {
            let next = matches!(k, 18 | key::RIGHT | key::R1);
            self.slot = if next { self.slot % 3 + 1 } else { (self.slot + 1) % 3 + 1 };
            self.selected = 0;
            cues.push(11);
            return Some(Action::Slot(self.slot));
        }
        if self.page == STATS { return None; }
        let fields = self.fields(data);
        let count = fields.len() + if self.page != OVERVIEW || data.is_none_or(|m| !m.present) { 0 } else { 4 };
        if count == 0 { return None; }
        self.selected = self.selected.min(count - 1);
        match k {
            19 | key::UP => { self.selected = (self.selected + count - 1) % count; cues.push(11); }
            20 | key::DOWN => { self.selected = (self.selected + 1) % count; cues.push(11); }
            13 | key::CROSS => {
                if let Some(field) = fields.get(self.selected) {
                    if field.text { return Some(Action::Text(field.id)); }
                    if !field.options.is_empty() {
                        let at = field.options.iter().position(|o| o == &field.value).unwrap_or(0);
                        self.popup = Some(((*field).clone(), at));
                        cues.push(5);
                    }
                } else {
                    return match self.selected - fields.len() {
                        0 => Some(Action::Spells),
                        1 => { self.page = BUILD; self.selected = 0; None }
                        2 => { self.page = STATS; self.selected = 0; None }
                        _ => Some(Action::Gear),
                    };
                }
            }
            _ => {}
        }
        None
    }

    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        match self.hits.at(p) {
            Some(PREVIOUS) => vec![key::LEFT],
            Some(NEXT) => vec![key::RIGHT],
            Some(BACK) | None => vec![key::TRIANGLE],
            Some(n) if n >= 0 => {
                if let Some((_, selected)) = self.popup.as_mut() { *selected = n as usize; }
                else { self.selected = n as usize; }
                vec![key::CROSS]
            }
            _ => Vec::new(),
        }
    }

    fn text(vui: &Vui, r: &mut dyn Raster, value: &str, at: [i32; 2], width: i32, selected: bool) {
        let text = crate::startmenu::fit_label(vui, r, &wide(value), &[], width);
        r.draw_string(at, UI_COLORS[if selected { 1 } else { 0 }], &text);
    }

    fn bar(vui: &Vui, r: &mut dyn Raster, value: &str, at: [i32; 2], width: i32, selected: bool) {
        let text = crate::startmenu::fit_label(vui, r, &wide(value), &[], width - 30);
        vui.blit_bar3(r, &text, UI_COLORS[if selected { 1 } else { 0 }], at, 141, 142, 150, width, 0, 1.0, 0, false);
        if selected { vui.blit_ex(r, 85, [at[0] + 5, at[1] + 3], 0, 1.0, 0); }
    }

    pub fn draw<R: Layout>(&mut self, vui: &Vui, r: &mut R, data: Option<&Menu>, portrait: bool) {
        // (text the server sent: `lang::sent`)
        let _sent = lang::sent();
        self.hits.clear();
        self.window.init(vui, r, [320, 228], 544, 18, 0);
        self.window.size[1] = 340;
        self.window.open(true);
        self.window.draw(vui, r);
        self.hits.push([48, 58, 592, 398], -1);
        let title = wide("Mercenaries");
        let width = vui.string_width(r, &title) + 64;
        vui.blit_bar(r, &title, [1.0; 4], [320 - width / 2, 42], 33, 34, width, 0, 1.0, 0, true);
        vui.blit_ex(r, 128, [80, 93], 0, 1.0, 0);
        vui.blit_ex(r, 128, [540, 93], 0, 1.0, 1);
        self.hits.push([70, 82, 112, 119], PREVIOUS);
        self.hits.push([528, 82, 570, 119], NEXT);
        let name = data.map_or("Opening...", |m| if m.present { &m.name } else { "Empty slot" });
        r.draw_centered_string([320, 93], UI_COLORS[0], &wide(name), 0);
        if let Some(m) = data {
            if m.present {
                let line = format!("Level {} {}", m.level, m.class);
                r.draw_centered_string([320, 116], UI_COLORS[0], &wide(&line), 0);
            }
        }
        let fields = self.fields(data);
        if data.is_some_and(|m| m.present) {
            if self.page == STATS {
                Self::text(vui, r, "Stats", [80, 133], 150, false);
                if fields.is_empty() {
                    let note = if data.is_some_and(|m| m.status == "Active") { "Opening..." } else { "Bring this mercenary out to see its stats." };
                    Self::text(vui, r, note, [86, 180], 460, false);
                }
                for (i, f) in fields.iter().enumerate() {
                    // two columns of eight
                    let (x, width, value) = if i < 8 { (86, 98, 186) } else { (340, 160, 506) };
                    let y = 157 + i as i32 % 8 * 26;
                    Self::text(vui, r, &f.label, [x, y], width, false);
                    Self::text(vui, r, &f.value, [value, y], if i < 8 { 148 } else { 50 }, false);
                }
            } else if self.page == BUILD {
                Self::text(vui, r, "Build", [80, 133], 150, false);
                for (i, f) in fields.iter().enumerate() {
                    let y = 157 + i as i32 * 25;
                    Self::text(vui, r, &f.label, [86, y + 3], 130, false);
                    let value = if f.value.is_empty() { "None" } else { &f.value };
                    if f.text || !f.options.is_empty() {
                        Self::bar(vui, r, value, [229, y], 325, self.selected == i);
                        self.hits.push([229, y, 554, y + 25], i as i32);
                    } else {
                        Self::text(vui, r, value, [240, y + 3], 310, false);
                    }
                }
            } else {
                // The 3D preview is inserted here by the shared native/browser renderer.
                vui.blit_rect(r, 91, [PORTRAIT[0], PORTRAIT[1]], [168, 190], 0, 1.0);
                if !portrait {
                    let note = if data.is_some_and(|m| m.entity != 0) { "Loading..." } else { "Out of view" };
                    r.draw_centered_string([164, 220], [0.85, 0.85, 0.85, 1.0], &wide(note), 0);
                }
                let m = data.unwrap();
                Self::text(vui, r, &m.race, [80, 339], 168, false);
                Self::text(vui, r, &m.status, [80, 359], 168, false);
                for (i, f) in fields.iter().enumerate() {
                    let y = 143 + i as i32 * 36;
                    Self::text(vui, r, &f.label, [278, y + 3], 100, false);
                    Self::bar(vui, r, &f.value, [383, y], 171, self.selected == i);
                    self.hits.push([383, y, 554, y + 30], i as i32);
                }
                for (i, text) in ["Spellbar", "Build", "Stats", "Gear"].into_iter().enumerate() {
                    let y = 249 + i as i32 * 30;
                    let row = fields.len() + i;
                    Self::bar(vui, r, text, [278, y], 276, self.selected == row);
                    self.hits.push([278, y, 554, y + 29], row as i32);
                }
            }
        } else if data.is_some() {
            Self::text(vui, r, "Recruit a mercenary at a Recruitment board.", [92, 215], 460, false);
        }
        // Everything after the split stays over the preview, including choice boxes.
        r.mark_split();
        // Back clear of a language's longer Select
        let back = if lang::on() { (80 + 24 + vui.string_width(r, &wide("Select")) + 8).max(180) } else { 180 };
        for (glyph, x, label) in [(66, 80, "Select"), (65, back, "Back"), (185, 278, ""), (187, 311, "Mercenary")] {
            vui.blit_ex(r, glyph, [x, 382], 0, 1.0, 0);
            Self::text(vui, r, label, [x + if glyph == 187 { 36 } else { 24 }, 377], 140, false);
        }
        Self::text(vui, r, &format!("{} / 3", self.slot), [501, 377], 65, false);
        self.hits.push([back - 6, 369, back + 82, 397], BACK);
        if let Some((field, selected)) = &self.popup {
            let top = selected.saturating_sub(5);
            let visible = field.options.len().min(6);
            self.pick.init(vui, r, [365, 237], 330, visible as i32 + 2, 0);
            self.pick.open(true);
            self.pick.draw(vui, r);
            let tl = self.pick.top_left();
            self.hits.clear();
            self.hits.push([tl[0], tl[1], tl[0] + self.pick.size[0], tl[1] + self.pick.size[1]], -1);
            Self::text(vui, r, &field.label, [tl[0] + 25, tl[1] + 15], 280, false);
            for (row, option) in field.options.iter().enumerate().skip(top).take(visible) {
                let y = tl[1] + 40 + (row - top) as i32 * (vui.font_height(r) - 4);
                let s = format!("{}{}", if row == *selected { "> " } else { "  " }, lang::text(option));
                Self::text(vui, r, &s, [tl[0] + 25, y], 280, row == *selected);
                self.hits.push([tl[0] + 12, y - 3, tl[0] + 317, y + vui.font_height(r) - 4], row as i32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_and_pad_use_the_same_server_choice() {
        let (vui, mut raster) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let data = Menu { slot: 2, present: true, name: "Mira".into(), fields: vec![Field { id: 3, label: "Mode".into(), value: "Defensive".into(),
            options: vec!["Defensive".into(), "Offensive".into()], ..Default::default() }], ..Default::default() };
        let mut menu = MercenaryMenu::default();
        menu.slot = 2;
        menu.open();
        menu.draw(&vui, &mut raster, Some(&data), false);
        assert_eq!(menu.point([390.0, 153.0]), [key::CROSS]);
        let mut cues = Vec::new();
        assert_eq!(menu.key(key::CROSS, true, Some(&data), &mut cues), None);
        menu.key(key::DOWN, true, Some(&data), &mut cues);
        assert_eq!(menu.key(key::CROSS, true, Some(&data), &mut cues), Some(Action::Set(3, "Offensive".into())));
        assert_eq!(menu.key(key::LEFT, true, Some(&data), &mut cues), Some(Action::Slot(1)));
        assert_eq!(menu.key(key::LEFT, true, None, &mut cues), Some(Action::Slot(3)));
    }

    /// Stats (Heirloom petition 4694): a page of figures, nothing to choose on
    /// it, one press back to the overview.
    #[test]
    fn the_stats_page_is_read_only() {
        let (vui, mut raster) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let data = Menu { slot: 1, present: true, status: "Active".into(), fields: vec![
            Field { id: 1, label: "Stance".into(), value: "Assist".into(), options: vec!["Assist".into()], ..Default::default() },
            Field { id: 20, page: STATS, label: "Health".into(), value: "3281 / 3281".into(), ..Default::default() }], ..Default::default() };
        let mut menu = MercenaryMenu::default();
        menu.open();
        menu.draw(&vui, &mut raster, Some(&data), false);
        // the overview's third button
        assert_eq!(menu.point([400.0, 249.0 + 60.0 + 10.0]), [key::CROSS]);
        let mut cues = Vec::new();
        assert_eq!(menu.key(key::CROSS, true, Some(&data), &mut cues), None);
        assert_eq!((menu.page, menu.fields(Some(&data)).len()), (STATS, 1));
        menu.draw(&vui, &mut raster, Some(&data), false);
        assert_eq!(menu.key(key::CROSS, true, Some(&data), &mut cues), None);
        assert_eq!(menu.key(key::TRIANGLE, true, Some(&data), &mut cues), None);
        assert_eq!(menu.page, OVERVIEW);
    }
}
