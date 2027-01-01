//! The start menu (CLIENT `viwndstartmenu.cpp`, `viwndmainmenu.cpp`,
//! `vikeyflash.cpp`): the framed screen `VIWndGame::OpenStartMenu` puts up
//! (mode 13), its `VIWndMainMenu` (seven bars of a `VIMenuDef`, the
//! character's bar, the stats column with the location and the effects, the
//! key hints) and the main menus a sub-menu opens over it.
//!
//! The window tree's messages are kept as the game passes them: a key goes
//! to the menu that has the focus (the deepest open one); 260 (back) and 261
//! (an entry's message) come back up, each parent doing what its
//! `OnMessage` does. The item menu (`VIWndItemMenu`, 0x2000000) is not
//! ported.

#![allow(clippy::too_many_arguments)]

use crate::client_image::{Menu, Menus};
use crate::ui::{Cut, Layout};
use render::ui::Anchor;
use vi::ui::{FrameParam, Raster, TextScroll, Vui, Window, wide};

/// `VIKeyFlash`: a held key's auto-repeat. It fires at once, then after 15
/// frames, then 8, 7, ... down to every other frame. `pulse` is called once
/// a frame of the game's (`frames.rs`), when the window draws.
///
/// One addition: a key let go before its first pulse has fired is kept until
/// that pulse, which fires once and lets it go. On the console a key is read
/// off the pad once a frame, so its press and release always have a frame
/// between them; here a keyboard's can both come between two of the game's
/// frames (33 ms), and the tap would be lost.
#[derive(Clone, Copy, Default)]
pub struct KeyFlash {
    count: usize,
    /// key, `m_time`, `m_wait`, and let go before the first pulse
    slots: [(u8, i32, i32, bool); 16],
}

impl KeyFlash {
    pub fn reset(&mut self) {
        self.count = 0;
        for s in &mut self.slots {
            s.0 = 0;
        }
    }

    pub fn press(&mut self, key: u8) {
        let mut k = self.slots.iter().position(|s| s.0 == key || s.0 == 0);
        if k.is_none() && self.count < 16 {
            k = Some(self.count);
            self.count += 1;
        }
        if let Some(k) = k {
            self.slots[k] = (key, 16, 0, false);
        }
    }

    pub fn release(&mut self, key: u8) {
        if let Some(s) = self.slots.iter_mut().find(|s| s.0 == key) {
            // `m_time` is 16 only until the first pulse
            if s.1 == 16 {
                s.3 = true;
            } else {
                s.0 = 0;
            }
        }
    }

    pub fn pulse(&mut self, key: u8) -> bool {
        let Some(s) = self.slots.iter_mut().find(|s| s.0 == key) else { return false };
        if s.2 == 0 {
            s.1 = if s.1 == 15 { 8 } else { (s.1 - 1).max(1) };
            s.2 = s.1;
            if s.3 {
                s.0 = 0;
            }
            return true;
        }
        s.2 -= 1;
        false
    }
}

/// The game's key codes the menus take.
pub mod keys {
    pub const ESCAPE: i32 = 27;
    pub const UP: i32 = 138;
    pub const DOWN: i32 = 139;
    pub const LEFT: i32 = 136;
    pub const RIGHT: i32 = 137;
    pub const CROSS: i32 = 134;
}

/// A message up the window tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Up {
    None,
    /// 260: back out
    Back,
    /// 261: an entry's message and id
    Action(u32, i32),
    /// the Start key, handed to the start menu
    Start,
    /// 261 with 0x2000000: `ShowItems`, the item menu over the frame
    Items,
}

/// What the stats column and the character's bar read off the client.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub name: String,
    pub class: i32,
    pub level: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub power: i32,
    pub max_power: i32,
    /// `m_stat[14]`, the armour class
    pub ac: i32,
    /// `m_player.m_p34`, tunar
    pub tunar: i32,
    /// `m_effectName[0 .. m_effectCount]`
    pub effects: Vec<Vec<u16>>,
    /// `VIGetExpansionFlags()`
    pub expansion: u32,
}

/// What `UpdateLocation` needs: the world's grid and the player's place.
#[derive(Clone, Copy, Debug)]
pub struct Location {
    pub world: i32,
    pub pos: [f32; 3],
    pub cols: i32,
    pub rows: i32,
    pub cell: f32,
    pub origin: [f32; 3],
    /// `gWorldInfo`'s bounds, columns then rows
    pub bounds: Option<[i32; 4]>,
}

/// `sClassIcons`: a class's icon in the stats column.
pub(crate) const CLASS_ICONS: [(i32, i32); 15] = [(0, 23), (1, 19), (2, 18), (3, 21), (4, 16), (5, 11), (6, 20), (7, 13), (8, 22), (9, 12), (10, 15), (11, 17), (12, 14), (13, 24), (14, 251)];

/// `VIWndMainMenu`.
pub struct MainMenu {
    pub menu: usize,
    sel: i32,
    top: i32,
    x34: bool,
    blink: f32,
    blink_dir: i32,
    x44: bool,
    /// it has the focus (only the focused menu draws)
    x48: bool,
    time: i64,
    sub: Option<Box<MainMenu>>,
    /// a sub-menu (no character's bar)
    sub2: bool,
    visible: bool,
    lines: [[u16; 32]; 2],
    window: Window,
    scroll: TextScroll,
    flash: KeyFlash,
}

impl MainMenu {
    pub fn new(menu: usize, sub2: bool) -> Self {
        MainMenu {
            menu,
            sel: 0,
            top: 0,
            x34: true,
            blink: 1.0,
            blink_dir: 1,
            x44: false,
            x48: false,
            time: 0,
            sub: None,
            sub2,
            visible: false,
            lines: [[0; 32]; 2],
            window: Window::default(),
            scroll: TextScroll::default(),
            flash: KeyFlash::default(),
        }
    }

    /// `OnMessage` 295: the focus arriving (`gain`) or leaving.
    fn focus(&mut self, vui: &Vui, r: &dyn Raster, gain: bool, now: i64) {
        if gain {
            self.x48 = true;
            self.blink = 1.0;
            self.blink_dir = 1;
            self.time = now;
            self.window.init(vui, r, [320, 224], 100, 10, 0);
            self.window.open(true);
        } else {
            self.x48 = false;
        }
        self.flash.reset();
    }

    /// Whether this menu or one opened over it has the focus.
    fn focused(&self) -> bool {
        self.x48 || self.sub.as_ref().is_some_and(|s| s.visible && s.focused())
    }

    /// `Activate`: the focus taken (a reset starts at the top and closes
    /// the sub-menu) or handed down to the open sub-menu; the location
    /// worked out again.
    pub fn activate(&mut self, vui: &Vui, r: &dyn Raster, reset: bool, now: i64, loc: &Location) {
        self.visible = true;
        if reset {
            self.sel = 0;
            self.top = 0;
            if let Some(s) = self.sub.as_mut() {
                s.visible = false;
                s.unfocus();
            }
            self.focus(vui, r, true, now);
            self.x44 = true;
        } else if let Some(s) = self.sub.as_mut() {
            self.x48 = false;
            s.activate(vui, r, false, now, loc);
        } else {
            self.focus(vui, r, true, now);
            self.x44 = true;
        }
        self.update_location(vui, r, loc);
    }

    fn unfocus(&mut self) {
        self.x48 = false;
        self.flash.reset();
        if let Some(s) = self.sub.as_mut() {
            s.unfocus();
        }
    }

    /// `OnKeyDown`/`OnKeyUp`, sent to the focused menu.
    pub fn key(&mut self, vui: &Vui, r: &dyn Raster, menus: &Menus, key: i32, down: bool, now: i64, loc: &Location, cues: &mut Vec<i32>) -> Up {
        if let Some(s) = self.sub.as_mut().filter(|s| s.visible && s.focused()) {
            let up = s.key(vui, r, menus, key, down, now, loc, cues);
            return match up {
                // 260 from the sub-menu: back here
                Up::Back => {
                    let pos = s.scroll.offset;
                    s.visible = false;
                    s.unfocus();
                    s.x44 = false;
                    self.scroll.offset = pos;
                    self.focus(vui, r, true, now);
                    self.x44 = true;
                    Up::None
                }
                // 261: the focus back here, the sub-menu hidden, forwarded
                Up::Action(..) => {
                    s.visible = false;
                    s.unfocus();
                    self.focus(vui, r, true, now);
                    up
                }
                _ => up,
            };
        }
        if !down {
            match key {
                19 | 138 => self.flash.release(138),
                20 | 139 => self.flash.release(139),
                _ => {}
            }
            return Up::None;
        }
        match key {
            27 | 132 => {
                cues.push(8);
                Up::Back
            }
            13 | 134 => {
                cues.push(13);
                self.select(vui, r, menus, now, loc)
            }
            19 | 138 => {
                self.flash.press(138);
                Up::None
            }
            20 | 139 => {
                self.flash.press(139);
                Up::None
            }
            144 => Up::Start,
            _ => Up::None,
        }
    }

    /// `Select`: an entry's message goes up (any sub-menu dropped); a
    /// sub-menu opens over this one.
    fn select(&mut self, vui: &Vui, r: &dyn Raster, menus: &Menus, now: i64, loc: &Location) -> Up {
        let Some(e) = menus.list[self.menu].entries.get(self.sel as usize).copied() else { return Up::None };
        if e.msg != 0 {
            self.sub = None;
            return Up::Action(e.msg, e.id);
        }
        if let Some(m) = e.sub {
            let sub = self.sub.get_or_insert_with(|| Box::new(MainMenu::new(m, true)));
            self.x44 = false;
            sub.scroll.offset = self.scroll.offset;
            sub.x44 = true;
            sub.menu = m;
            self.x48 = false;
            self.flash.reset();
            sub.activate(vui, r, true, now, loc);
        }
        Up::None
    }

    /// A pointer at frame point `p` (the client's own; the game takes the
    /// pad and the keyboard): on a bar of the focused menu (this one or one
    /// opened over it, the only one drawn), that entry selected. True when
    /// it was one.
    pub fn point(&mut self, p: [f32; 2], menus: &Menus) -> bool {
        if let Some(s) = self.sub.as_mut().filter(|s| s.visible && s.focused()) {
            return s.point(p, menus);
        }
        let count = menus.list[self.menu].entries.len() as i32;
        let (x, y) = (p[0] as i32, p[1] as i32);
        // the bars: from (18, 56), 27 apart, seven shown
        let i = (y - 56).div_euclid(27);
        if !(18..18 + 150).contains(&x) || !(0..7).contains(&i) || (y - 56).rem_euclid(27) >= 26 || self.top + i >= count {
            return false;
        }
        self.sel = self.top + i;
        self.blink_dir = 1;
        self.blink = 1.0;
        true
    }

    /// The menus' entries changed under the open ones (the server's whole
    /// list of triggers, `adminplay::set_trigger_list`): each open menu's
    /// selection kept within its entries, and the seven bars from `top` still
    /// showing it.
    pub fn refit(&mut self, menus: &Menus) {
        let count = menus.list.get(self.menu).map_or(0, |m| m.entries.len()) as i32;
        self.sel = self.sel.clamp(0, (count - 1).max(0));
        self.top = self.top.clamp((self.sel - 6).max(0), self.sel.min((count - 7).max(0)));
        if let Some(s) = self.sub.as_mut() {
            s.refit(menus);
        }
    }

    /// The entry selected in each open menu, this one's first, for `refit_to`.
    pub fn held(&self, menus: &Menus) -> Vec<Option<EntryKey>> {
        let mut out = vec![menus.list.get(self.menu).and_then(|m| m.entries.get(self.sel as usize)).map(entry_key)];
        if let Some(s) = self.sub.as_ref() {
            out.extend(s.held(menus));
        }
        out
    }

    /// `refit` after entries came or went above a selection: each open menu's
    /// selection stays on the entry it was on (`held`, taken before), so a
    /// press never uses the one that took its bar.
    pub fn refit_to(&mut self, menus: &Menus, held: &[Option<EntryKey>]) {
        let mut m = Some(&mut *self);
        for h in held {
            let Some(x) = m else { break };
            let entries = menus.list.get(x.menu).map_or(&[][..], |l| &l.entries[..]);
            if let Some(k) = h.and_then(|h| entries.iter().position(|e| entry_key(e) == h)) {
                x.sel = k as i32;
            }
            m = x.sub.as_deref_mut();
        }
        self.refit(menus);
    }

    /// `Scroll`: the selection moved by `d`, wrapping, seven bars shown.
    fn scroll_by(&mut self, d: i32, count: i32, now: i64, cues: &mut Vec<i32>) {
        let i = self.sel + d;
        cues.push(11);
        if i >= count {
            self.sel = 0;
            self.top = 0;
        } else if i < 0 {
            self.sel = (count - 1).max(0);
            self.top = (count - 7).max(0);
        } else if self.top + 6 < i {
            self.sel += d;
            self.top = self.sel - 6;
        } else if i < self.top {
            self.top = self.sel + d;
            self.sel += d;
        } else {
            self.sel += d;
        }
        if (self.sel == 0 && d < 0) || (self.sel == count - 1 && d > 0) {
            self.flash.reset();
        }
        self.blink_dir = 1;
        self.blink = 1.0;
        self.time = now;
    }

    /// `OnDrawSelf` (only with the focus), then the sub-menu over it.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, menus: &Menus, now: i64, st: &Stats, cues: &mut Vec<i32>) {
        if self.visible && self.x48 {
            self.draw_self(vui, r, menus, now, st, cues);
        }
        if let Some(s) = self.sub.as_mut().filter(|s| s.visible) {
            s.draw(vui, r, menus, now, st, cues);
        }
    }

    fn draw_self(&mut self, vui: &Vui, r: &mut dyn Raster, menus: &Menus, now: i64, st: &Stats, cues: &mut Vec<i32>) {
        let dt = (now - self.time) as f32 * 0.001;
        self.time = now;
        let menu = &menus.list[self.menu];
        let count = menu.entries.len() as i32;
        let lit = [10.0 / 255.0, 50.0 / 255.0, 70.0 / 255.0, 1.0];
        let black = [0.0, 0.0, 0.0, 1.0];
        let white = [1.0; 4];
        // the live client's words where the table lacks them (Community >
        // Duel's, `duel::word`)
        let word = |id: i32| wide(&crate::duel::word(&vui.words, id, vui.language));
        // a label set at run time (the server's trigger names), fitted to
        // the bar's width, as the game's own words take it; else the
        // entry's word
        let mut pos = [18, 56];
        let mut i = 0;
        let mut row = self.top;
        while row < count {
            let sel = self.x34 && row == self.sel;
            let e = &menu.entries[row as usize];
            let (text, dim) = match menus.labels.get(&(e.msg, e.id)) {
                Some(l) => (fit_label(vui, r, &l.text, &l.tail, BAR_WIDTH), l.dim),
                None => (word(e.word), false),
            };
            let color = match (sel, dim) {
                (true, false) => lit,
                (false, false) => black,
                (true, true) => DIM_LIT,
                (false, true) => DIM,
            };
            vui.blit_bar3(r, &text, color, pos, 141, 142, 150, BAR_WIDTH, 0, 1.0, 0, false);
            if sel {
                let (a, b) = (vui.entry(85), vui.entry(150));
                let p = [pos[0], pos[1] + b.uv1[1] / 2 - a.uv1[1] / 2 - 3];
                vui.blit_ex(r, a.x00, p, 3, self.blink, 0);
            }
            i += 1;
            pos[1] += 27;
            if i >= count || i >= 7 {
                break;
            }
            row = i + self.top;
        }
        let t = if count < 8 { 0.0 } else { self.top as f32 / (count - 7) as f32 };
        self.window.draw_vscroll(vui, r, [175, 46], 270, t);
        if menu.x04 > 0 {
            if self.x44 {
                let w = vui.string_width(r, &word(menu.x04)) + 64;
                vui.blit_bar(r, &word(menu.x04), white, [(640 - w) / 2, 8], 33, 34, w, 0, 1.0, 0, true);
            }
        } else if !self.sub2 {
            // your own class, a class the game does not have by the server's word (`classlabel`)
            let class = crate::classlabel::long(&st.name).unwrap_or_else(|| vui.words.get(165 + st.class.clamp(0, 14), vui.language).to_string());
            let s = wide(&format!("{}: {} {} {}", st.name, vui.words.get(503, vui.language), st.level, class));
            let w = vui.string_width(r, &s) + 64;
            vui.blit_bar(r, &s, white, [(640 - w) / 2, 8], 33, 34, w, 0, 1.0, 0, true);
        }
        self.draw_stats(vui, r, st);
        let mut at = [20, 260];
        vui.blit_ex(r, 66, at, 0, 1.0, 0);
        draw_plain(vui, r, &word(212), [at[0] + 22, at[1] - 5], black);
        at[1] += 19;
        vui.blit_ex(r, 65, at, 0, 1.0, 0);
        draw_plain(vui, r, &word(161), [at[0] + 22, at[1] - 5], black);
        if self.blink_dir == -1 {
            self.blink = (self.blink - (dt + dt)).max(0.0);
            if self.blink == 0.0 {
                self.blink_dir = 1;
            }
        } else {
            self.blink = (self.blink + dt * 3.0).min(1.0);
            if self.blink == 1.0 {
                self.blink_dir = -1;
            }
        }
        let now_ms = now;
        if self.flash.pulse(138) {
            self.scroll_by(-1, count, now_ms, cues);
        }
        if self.flash.pulse(139) {
            self.scroll_by(1, count, now_ms, cues);
        }
    }

    /// `DrawStats`: the class's icon, hit points, power, AC, the location,
    /// tunar and the effects scrolling.
    fn draw_stats(&mut self, vui: &Vui, r: &mut dyn Raster, st: &Stats) {
        let white = [1.0; 4];
        let yellow = [1.0, 1.0, 0.0, 1.0];
        let h = vui.font_height(r) - 4;
        let mut at = [545, 48];
        let mut icon = [485, 48];
        for &(c, id) in &CLASS_ICONS {
            if c != st.class {
                continue;
            }
            let t = vui.entry(id);
            vui.blit(r, 130, icon);
            icon[0] += 57 - t.uv1[0] / 2;
            if st.class == 14 {
                if st.expansion & 2 == 0 {
                    break;
                }
                icon[1] += 1;
            }
            vui.blit(r, id, icon);
        }
        at[1] += 48;
        let mut line = |r: &mut dyn Raster, s: &[u16], c: [f32; 4]| {
            vui.draw_centered_string_ex(r, s, at[0], at[1], c, 0, true);
            at[1] += h;
        };
        let word = |id: i32| wide(vui.words.get(id, vui.language));
        line(r, &word(919), yellow);
        line(r, &wide(&format!("{}/{}", st.hp, st.max_hp)), white);
        line(r, &word(466), yellow);
        line(r, &wide(&format!("{}/{}", st.power, st.max_power)), white);
        line(r, &word(242), yellow);
        line(r, &wide(&st.ac.to_string()), white);
        line(r, &word(18), yellow);
        for l in self.lines {
            if l[0] != 0 {
                let n = l.iter().position(|&c| c == 0).unwrap_or(32);
                line(r, &l[..n], white);
            }
        }
        line(r, &word(479), yellow);
        line(r, &wide(&st.tunar.to_string()), white);
        line(r, &word(15), yellow);
        // strcat16 into a 256-character buffer: 255 at most
        let mut effects: Vec<u16> = Vec::new();
        let n = st.effects.len();
        for (i, name) in st.effects.iter().enumerate() {
            let sep = if n >= 2 && i < n - 1 { wide("    ") } else { Vec::new() };
            for &c in name.iter().chain(&sep) {
                if effects.len() + 1 < 256 {
                    effects.push(c);
                }
            }
        }
        self.scroll.init(vui, r, [at[0], at[1] + 2], 160, 0, 0);
        self.scroll.window.open(true);
        if effects.is_empty() {
            self.scroll.reset();
        }
        self.scroll.text_scroll(vui, r, &effects, white, 9);
    }

    /// `UpdateLocation`: the grid cell's zone name and which ninth of it.
    fn update_location(&mut self, vui: &Vui, r: &dyn Raster, loc: &Location) {
        self.lines = [[0; 32]; 2];
        if loc.cols == 1 && loc.rows == 1 {
            for (k, c) in "***".encode_utf16().enumerate() {
                self.lines[0][k] = c;
            }
            return;
        }
        // CalcWorldGridOffset
        let col = (loc.pos[0] / loc.cell) as i32;
        let row = (loc.pos[2] / loc.cell) as i32;
        let off = [loc.pos[0] - col as f32 * loc.cell - loc.origin[0], loc.pos[2] - row as f32 * loc.cell - loc.origin[2]];
        // one of the server's own worlds names its zones itself (`serverworlds`)
        let name = match crate::serverworlds::zone_name(i64::from(loc.world), col, row) {
            Some(n) => n,
            None => vui.words.get(zone_name(loc, row - 1, col - 1) as i32, vui.language).to_string(),
        };
        const DIRS: [[i32; 3]; 3] = [[1426, 1422, 1427], [1425, 1430, 1424], [1428, 1423, 1429]];
        let third = |v: f32| if v < -333.34 { 0 } else if v <= 333.34 { 1 } else { 2 };
        let dir = vui.words.get(DIRS[third(off[1])][third(off[0])], vui.language).to_string();
        let text = if dir.is_empty() { name } else { format!("{name} ({dir})") };
        // the Plane of Sky's isle in the ninth's place (`skyisles`): "Plane of Sky (Night Chain 1)"
        let text = crate::skyisles::place(loc.world, loc.pos[0], loc.pos[1], loc.pos[2]).unwrap_or(text);
        self.wrap(vui, r, 150, 32, 2, &wide(&text));
    }

    /// `Wrap`: `text` into `rows` lines of at most `chars - 1`, broken at a
    /// space or after a hyphen once a line reaches `width` pixels.
    fn wrap(&mut self, vui: &Vui, r: &dyn Raster, width: i32, chars: usize, rows: usize, text: &[u16]) {
        let mut flat = [0u16; 64];
        let at = |i: usize| text.get(i).copied().unwrap_or(0);
        let (mut src, mut line, mut len, mut brk, mut hyph, mut w) = (0usize, 0usize, 0usize, 0usize, false, 0);
        let mut start = 0usize;
        if at(0) == 0 {
            return;
        }
        while at(src) != 0 {
            let mut out = line * 32;
            if width > 0 && chars > 1 {
                let mut s = src;
                while len < chars - 1 && line < rows {
                    if at(s) == 0 {
                        self.store(&flat);
                        return;
                    }
                    if at(s) == b' ' as u16 {
                        brk = len;
                        hyph = false;
                    } else if at(s) == b'-' as u16 {
                        hyph = at(s + 1) != 0;
                        brk = len + hyph as usize;
                    }
                    if at(s) == b'\n' as u16 {
                        out += 32;
                        start += 32;
                        line += 1;
                        s += 1;
                        src += 1;
                        len = 0;
                        w = 0;
                        brk = 0;
                        hyph = false;
                    }
                    if at(s) != 0 && out + len + 1 < flat.len() {
                        flat[out + len] = at(s);
                        len += 1;
                        flat[out + len] = 0;
                        s += 1;
                        src += 1;
                        let n = flat[out..].iter().position(|&c| c == 0).unwrap_or(0);
                        w = vui.string_width(r, &flat[out..out + n]);
                    }
                    if w >= width {
                        break;
                    }
                }
            }
            if at(src) == 0 {
                break;
            }
            if brk > 0 {
                if start + brk < flat.len() {
                    flat[start + brk] = 0;
                }
                src = if hyph { src - (len - brk) } else { src + 1 - (len - brk) };
            }
            line += 1;
            if line >= rows {
                break;
            }
            start += 32;
            len = 0;
            w = 0;
            brk = 0;
            hyph = false;
        }
        self.store(&flat);
    }

    fn store(&mut self, flat: &[u16; 64]) {
        self.lines[0].copy_from_slice(&flat[..32]);
        self.lines[1].copy_from_slice(&flat[32..]);
    }
}

/// A bar's width (`OnDrawSelf`'s `BlitBar3(..., 140, ...)`).
const BAR_WIDTH: i32 = 140;

/// A dimmed label's text (`Label::dim`: a choice that does nothing now, a
/// trigger switched off), not the game's: on the bar's beige stone (about
/// 160, 150, 130) a grey at about a 2.5:1 contrast, where the game's black
/// is 8:1 and its selected teal (10, 50, 70) 5:1.
const DIM: [f32; 4] = [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 1.0];
/// A dimmed label's text when its bar is selected: the selected teal
/// greyed to the same contrast.
const DIM_LIT: [f32; 4] = [75.0 / 255.0, 95.0 / 255.0, 108.0 / 255.0, 1.0];

/// A run-time label (`Menus::labels`) fitted to `w`, the bar's width: the
/// text and its tail when they fit; else the text cut short, "..." and the
/// tail whole. The game draws its own words centred and uncut, and they take
/// the bar's whole width, caps and all (TEST's "Summon Player" and "Remove 1
/// Debt" edge to edge, "Remove All Debt" a little past); a name the server
/// sends gets that room and no more, where drawn whole it could run off the
/// bar and out of the picture.
pub fn fit_label(vui: &Vui, r: &dyn Raster, text: &[u16], tail: &[u16], w: i32) -> Vec<u16> {
    let t = lang::tr(text);
    let text = t.as_deref().unwrap_or(text);
    let _keep = lang::keep();
    let whole = [text, tail].concat();
    if vui.string_width(r, &whole) <= w {
        return whole;
    }
    let dots = wide("...");
    let mut n = text.len();
    while n > 0 {
        n -= 1;
        // never between a surrogate pair's halves
        if (0xDC00..0xE000).contains(&text[n]) {
            continue;
        }
        // no space before the dots
        let mut k = n;
        while k > 0 && text[k - 1] == b' ' as u16 {
            k -= 1;
        }
        let cut = [&text[..k], &dots[..], tail].concat();
        if vui.string_width(r, &cut) <= w {
            return cut;
        }
    }
    [&dots[..], tail].concat()
}

/// `VIFont::DrawString` in the font's colour (here passed).
fn draw_plain(vui: &Vui, r: &mut dyn Raster, s: &[u16], at: [i32; 2], c: [f32; 4]) {
    let _ = vui;
    r.draw_string(at, c, s);
}

/// `ZoneName(world, row, col)`: 641 out of the world's bounds.
fn zone_name(loc: &Location, row: i32, col: i32) -> u16 {
    let Some(b) = loc.bounds else { return 641 };
    if col < b[0] || b[1] < col || row < b[2] || b[3] < row {
        return 641;
    }
    crate::zones::zone(loc.world, row, col).unwrap_or(641)
}

/// `VIWndStartMenu`: the frame, and the main menu in it.
pub struct StartMenu {
    pub main: MainMenu,
    pub visible: bool,
}

impl StartMenu {
    pub fn new(menu: usize) -> Self {
        StartMenu { main: MainMenu::new(menu, false), visible: false }
    }

    /// A pointer on the focused menu's bars (`MainMenu::point`).
    pub fn point(&mut self, p: [f32; 2], menus: &Menus) -> bool {
        self.visible && self.main.point(p, menus)
    }

    /// `ShowMain(a)`.
    pub fn show_main(&mut self, vui: &Vui, r: &dyn Raster, reset: bool, now: i64, loc: &Location) {
        self.main.activate(vui, r, reset, now, loc);
    }

    /// A key, to the focused menu; what reaches `VIWndGame` comes back:
    /// `Back` closes the start menu, `Action` is an entry's message.
    pub fn key(&mut self, vui: &Vui, r: &dyn Raster, menus: &Menus, key: i32, down: bool, now: i64, loc: &Location, cues: &mut Vec<i32>) -> Up {
        match self.main.key(vui, r, menus, key, down, now, loc, cues) {
            // VIWndStartMenu::OnKeyDown 144
            Up::Start => {
                cues.push(8);
                Up::Back
            }
            // 261: the item menu (ShowItems: the main menu hidden), or
            // anything else, which closes
            Up::Action(0x0200_0000, _) => {
                self.main.visible = false;
                Up::Items
            }
            Up::Action(m, id) => {
                self.main.visible = false;
                Up::Action(m, id)
            }
            up => up,
        }
    }

    /// `OnDrawSelf`: the black band, the left and right panels and the
    /// studded frame round the middle; then the main menu.
    ///
    /// In a window wider than 4:3 it stays the 4:3 picture the game draws, in
    /// the middle (`Anchor::Frame`: the band too), its sides closed
    /// (`close_sides`); the HUD stays at the window's sides beside it. It
    /// ends at its bottom rail's bar (`RAIL_BAR`).
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Layout, menus: &Menus, now: i64, st: &Stats, cues: &mut Vec<i32>) {
        if !self.visible {
            return;
        }
        r.anchor(Anchor::Frame);
        {
            let r = &mut Cut::new(r, BOTTOM_RAIL + RAIL_BAR);
            band(vui, r);
            let fp = FrameParam { tl: (44, 0), top: (45, 0), tr: (46, 0), right: (52, 0), br: (50, 0), bottom: (49, 0), bl: (48, 0), left: (47, 0) };
            vui.blit_fill_frame(r, [-1, 48], [176, 265], &fp, 35, 0, 1.0, true);
            vui.blit_rect(r, 51, [451, 48], [199, 265], 0, 1.0);
            let fp = FrameParam { tl: (36, 0), top: (37, 0), tr: (36, 1), right: (42, 1), br: (39, 1), bottom: (40, 0), bl: (39, 0), left: (42, 0) };
            let studs = FrameParam { tl: (0, 0), top: (38, 0), tr: (0, 0), right: (43, 1), br: (0, 0), bottom: (41, 0), bl: (0, 0), left: (43, 0) };
            vui.blit_studded_horz(r, [-1, 37], 37, 38, 177, 1, 0, 1.0, 0);
            vui.blit_studded_horz(r, [-1, BOTTOM_RAIL], 40, 41, 177, 1, 0, 1.0, 0);
            vui.blit_studded_horz(r, [451, 37], 37, 38, 200, 1, 0, 1.0, 0);
            vui.blit_studded_horz(r, [451, BOTTOM_RAIL], 40, 41, 200, 1, 0, 1.0, 0);
            vui.blit_studded_frame(r, [176, 37], [275, 294], &fp, &studs, 2, 3, 0, 1.0, false);
            close_sides(vui, r, MIDDLE, true);
        }
        r.anchor(Anchor::Middle);
        self.main.draw(vui, r, menus, now, st, cues);
    }
}

/// The start menu's middle frame (`StartMenu::draw`): its top and height.
pub const MIDDLE: [i32; 2] = [37, 294];

/// The start menu's bottom rails' line: the middle frame's bottom edge and
/// the side panels' rails (atlas 40, 18 rows, its studs 41 and corners 39).
pub const BOTTOM_RAIL: i32 = 313;

/// The bottom rail's bar: the first 12 of its 18 rows (its grey bar and
/// the shadow under it). The last 6 fade from black to the backdrop's teal
/// (lines 325-330 under the start menu's rails), the bottom of the
/// full-screen backdrop on a TV; the client leaves them out with that
/// backdrop (`ui::window_backdrop`), so a window drawn as the start menu is
/// (the start menu, the windows over it, the spell book, the merchant) ends
/// at its bar, the world under it (F3 20261023-084953, the user: "cut off
/// the rest under the bottom horizontal frame, it will look better").
pub const RAIL_BAR: i32 = 12;

/// The start menu's band (`OnDrawSelf`'s first piece): atlas entry 32 over
/// the frame's top 48 lines, from x -1 to 641, behind its title. The spell
/// book, whose own `OnDrawSelf` lays the start menu's panels and rails out
/// again over a backdrop of that entry 332 lines tall (which the client
/// leaves out, `ui::window_backdrop`), draws this band in its place (F3
/// 20261023-075225, -075253, -075412): its tabs on it, as the menu's title
/// is.
pub fn band(vui: &Vui, r: &mut dyn Raster) {
    vui.blit_rect(r, 32, [-1, -1], [642, 48], 0, 1.0);
}

/// The client's own, in a window wider than 4:3 (nothing on a 4:3 one): a
/// full-screen window whose band, rails and side panels run off a TV's
/// sides (from x -1, the right panel to 650) shows them cut at the 4:3
/// picture's edges there, open. A post closes each edge: the middle frame's
/// side (atlas 42, mirrored on the right) as tall as the middle frame
/// `middle` (its top and height), with its three studs at its spacing
/// (`blit_studded_frame`'s) and its bottom corner on the bottom rail; from
/// the screen's top where the window's band runs off it as on a TV (`band`,
/// the start menu), else from the middle frame's top corner (the spell
/// book). Made under the caller's anchor.
pub fn close_sides(vui: &Vui, r: &mut dyn Layout, middle: [i32; 2], band: bool) {
    close_edges(vui, r, middle, band, [true, true]);
}

/// `close_sides` at the picture's left edge, its right, or both (`edges`):
/// a window whose other side is a frame of its own inside the picture
/// (character select's view, the race page's) closes only the open edge.
pub fn close_edges(vui: &Vui, r: &mut dyn Layout, middle: [i32; 2], band: bool, edges: [bool; 2]) {
    if r.side() <= 0 {
        return;
    }
    let (cap, side, corner, stud) = (vui.entry(36), vui.entry(42), vui.entry(39), vui.entry(43));
    let [y, h] = middle;
    let bottom = y + h - corner.uv1[1];
    let top = if band { -1 } else { y + cap.uv1[1] };
    let step = h / 4 - stud.uv1[1] / 2;
    for (left, flip) in [(true, 0), (false, 1)] {
        if !edges[flip as usize] {
            continue;
        }
        // a piece `w` wide against this edge of the picture
        let x = |w: i32| if left { 0 } else { 640 - w };
        if !band {
            vui.blit_ex(r, 36, [x(cap.uv1[0]), y], 0, 1.0, flip);
        }
        vui.blit_vert(r, [x(side.uv1[0]), top], 42, bottom - top, 0, 1.0, flip);
        vui.blit_ex(r, 39, [x(corner.uv1[0]), bottom], 0, 1.0, flip);
        for k in 1..=3 {
            vui.blit_ex(r, 43, [x(stud.uv1[0]), y + step * k], 0, 1.0, flip);
        }
    }
}

/// What the tests of the windows that close their sides share
/// (`close_sides`): its pieces at sizes of the tests' own, and the posts it
/// makes of them.
#[cfg(test)]
pub(crate) mod posts {
    use render::ui::Anchor;
    use vi::ui::{UiTexEntry, Vui};

    /// A `Vui` whose atlas has the pieces a post is made of, at sizes of the
    /// test's own (not SUPPORT's): the middle frame's top corner (36), its
    /// bottom corner (39), its side (42, on a row of its own, so drawn
    /// stretched: one blit) and the side's stud (43). Every other entry is
    /// empty, as `pointer::testing::vui`'s are.
    pub fn vui() -> Vui {
        let mut atlas = vec![UiTexEntry::default(); 252];
        for (id, size, row) in [(36, [10, 12], 1), (39, [10, 20], 1), (42, [10, 64], 3), (43, [10, 14], 1)] {
            atlas[id] = UiTexEntry { x00: id as i32, row, uv1: size, ..Default::default() };
        }
        Vui::new(Default::default(), Default::default(), atlas)
    }

    /// The posts `close_sides` makes with `vui`'s pieces for a middle frame
    /// at `y`, 294 tall, as (anchor, place, size): from the screen's top on a
    /// window with a band, else from the top corner; at the picture's left
    /// edge, then its right.
    pub fn made(anchor: Anchor, y: i32, band: bool) -> Vec<(Anchor, [i32; 2], [i32; 2])> {
        made_at(anchor, [y, 294], band, [true, true])
    }

    /// `made` drawn through a `ui::Cut` at line `below`: the bottom corner
    /// ends there (a window ended at its bottom rail's bar, `RAIL_BAR`).
    pub fn made_below(anchor: Anchor, y: i32, band: bool, below: i32) -> Vec<(Anchor, [i32; 2], [i32; 2])> {
        let mut want = made(anchor, y, band);
        for p in &mut want {
            p.2[1] = p.2[1].min(below - p.1[1]);
        }
        want
    }

    /// `made` for a middle frame `middle` (its top and height), at the
    /// picture's left edge, its right, or both (`edges`, `close_edges`').
    pub fn made_at(anchor: Anchor, middle: [i32; 2], band: bool, edges: [bool; 2]) -> Vec<(Anchor, [i32; 2], [i32; 2])> {
        let [y, h] = middle;
        let bottom = y + h - 20;
        let top = if band { -1 } else { y + 12 };
        let mut want = Vec::new();
        for (x, _) in [0, 630].into_iter().zip(edges).filter(|e| e.1) {
            if !band {
                want.push((anchor, [x, y], [10, 12]));
            }
            want.push((anchor, [x, top], [10, bottom - top]));
            want.push((anchor, [x, bottom], [10, 20]));
            // the studs at the middle frame's spacing: h / 4 - 14 / 2
            want.extend((1..=3).map(|k| (anchor, [x, y + (h / 4 - 7) * k], [10, 14])));
        }
        want
    }
}

/// The start menu with what it reads out of CLIENT: every menu reached
/// from the four start tables (`gStartItems`, its expansion and bank
/// variants), and `gWorldInfo`'s grid bounds.
pub struct StartData {
    pub menus: Menus,
    /// gStartItems, gStartItemsX, gStartItemsBank, gStartItemsBankX: each
    /// without its first entry ("TEST"), as `OpenStartMenu` leaves it while
    /// `m_p382E8` is not enabled
    tables: [usize; 4],
    /// the same four tables whole, TEST first, as `OpenStartMenu` leaves
    /// them while the GM's channel is enabled (`adminplay`)
    tables_test: [usize; 4],
    pub bounds: [Option<[i32; 4]>; 6],
    /// `gWorldInfo`'s name words (`m_nameWord`, +0x08): the GM's Goto
    /// window's and DISPLAY POS's
    pub world_words: [i32; 6],
    /// the item menus' slot counts: gItemMenu4, gItemMenu3, gInvMenu,
    /// gEquipMenu (the item menu's tabs A, B, C, D)
    pub item_counts: [i32; 4],
    /// `gAttackWords` (0x00CDF6A0): (word, attack type), 11 of them
    pub attack_words: Vec<(i32, i64)>,
    /// `gEquipSlotWords` (0x00CDF6F8): (word, equip slot), 23 of them
    pub slot_words: Vec<(i32, i64)>,
    /// `gBuddyMenu` (0x00CD03B0) and `gIgnoreMemberMenu` (0x00CD0340): the
    /// buddy and ignore lists' member menus
    pub buddy_menu: usize,
    pub ignore_menu: usize,
    pub menu: StartMenu,
    /// the live client's Duel menu (`set_duels`), once made
    duel_menu: Option<usize>,
    /// the client's own Raid menu and its Loot Rules (`set_raid`), once made
    raid_menu: Option<(usize, usize)>,
    /// Community > Group > Raid > Move to Group's menu, once made (`set_raid`)
    raid_groups_menu: Option<usize>,
}

/// One entry of a menu the client makes itself, its words set at run time
/// (`Menus::labels`): its message (0: the menu's own sub-menu, `set_raid`'s Loot
/// Rules; [`RAID_GROUPS_SUB`]: its Move to Group), its label and the tail kept
/// whole after it, and whether it is drawn dimmed.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelRow {
    pub msg: u32,
    pub text: std::borrow::Cow<'static, str>,
    pub tail: std::borrow::Cow<'static, str>,
    pub dim: bool,
}

/// A Raid row's message that is its Move to Group sub-menu (`set_raid`; the
/// raid command op 12's, with no group: `raidplay::MSG_GROUP`).
pub const RAID_GROUPS_SUB: u32 = 0x7E48_0C00;

/// The ids the Raid entry and its Loot Rules entry carry, their labels' keys
/// with message 0 (`set_raid`): none of the game's sub-menu entries has them.
const RAID_ENTRY: i32 = 0x7E48;
const RAID_LOOT_ENTRY: i32 = 0x7E49;
const RAID_GROUPS_ENTRY: i32 = 0x7E4A;
/// The Raid entries' messages' high half (`raidplay::MSG_RAID`).
const RAID_MSGS: u32 = 0x7E48_0000;
/// The Group menu's Leave (word 87), the sixth of the disc's eight: the Raid
/// entry goes after it, on the seventh bar (`set_raid`).
const GROUP_LEAVE: i32 = 87;

/// Whether `e` is an entry the client puts in one of the game's menus itself
/// (Community > Group > Loot Rules and Raid, `set_raid`; Dismiss Mercenary, `set_merc`): a rebuild of that menu
/// (`liveplay::group_menu`) keeps it where it is.
pub fn own_entry(e: &crate::client_image::MenuEntry) -> bool {
    (e.msg == 0 && matches!(e.id, RAID_ENTRY | RAID_LOOT_ENTRY)) || e.msg == crate::play::MSG_DISMISS_MERC
}

/// What tells one entry of a menu from another: its word, message, id and sub-menu.
pub type EntryKey = (i32, u32, i32, Option<usize>);

fn entry_key(e: &crate::client_image::MenuEntry) -> EntryKey {
    (e.word, e.msg, e.id, e.sub)
}

/// The Recipe Book's title (`VIMenuDef` 0x00CCED90's word: "Recipe Book").
const RECIPE_BOOK_WORD: i32 = 1547;
/// `VIClientPart3834C::Use`'s message for a skill's recipe book (its id the skill).
const MSG_RECIPE_BOOK: u32 = 0xA701_0000;
/// Tailoring: its word (1479, "Tailoring") and its skill.
const TAILORING: (i32, i32) = (1479, 2);

/// Character > Tradeskills > Recipe Book with Tailoring (skill 2) fourth, after
/// the disc's Jewelry, Armor and Weapons (3, 1, 0), as the reference server's S2 and ours
/// put it (a 4-entry table of their own, the disc's three and then word 1479 with
/// id 2): a server that serves no S2 (eqoaclassic.com since 2026-10-19), or a
/// page whose patch is not fetched, left the book with no Tailoring though the
/// server crafts it (petition 5176). A book that has it already (a patch's) is
/// left as it is; the disc's three are never moved.
fn recipe_book_tailoring(menus: &mut Menus) {
    for m in menus.list.iter_mut().filter(|m| m.x04 == RECIPE_BOOK_WORD) {
        let books = || m.entries.iter().filter(|e| e.msg == MSG_RECIPE_BOOK);
        let Some(like) = books().next().copied() else { continue };
        if books().any(|e| e.id == TAILORING.1) {
            continue;
        }
        let (word, id) = TAILORING;
        m.entries.push(crate::client_image::MenuEntry { word, id, ..like });
    }
}

/// Community > Chat Modes (word 530) with LFG last (`chat::MSG_LFG`), the
/// client's own entry, its words set at run time: the game has none. A menu
/// both Community menus open is given it once.
fn chat_modes_lfg(menus: &mut Menus) {
    use crate::client_image::{Label, MenuEntry};
    let msg = crate::chat::MSG_LFG;
    menus.labels.insert((msg, 0), Label { text: vi::ui::wide("LFG"), ..Default::default() });
    let modes: Vec<usize> = menus.list.iter().flat_map(|m| &m.entries).filter(|e| e.word == 530).filter_map(|e| e.sub).collect();
    for k in modes {
        let entries = &mut menus.list[k].entries;
        if entries.iter().all(|e| e.msg != msg) {
            entries.push(MenuEntry { msg, id: 0, ..Default::default() });
        }
    }
}

/// Not the game's (petition 8926): an Invite row (word 86) in the buddy
/// list's menu, before Remove, so Message and Mail stay where they were.
pub(crate) fn buddy_invite(menus: &mut Menus, k: usize) {
    use crate::client_image::MenuEntry;
    let msg = crate::social::MSG_BUDDY_INVITE;
    let entries = &mut menus.list[k].entries;
    if entries.iter().all(|e| e.msg != msg) {
        let at = entries.iter().position(|e| e.msg == 0x0B05_0003).unwrap_or(entries.len());
        entries.insert(at, MenuEntry { word: 86, msg, id: 0, ..Default::default() });
    }
}

impl StartData {
    pub fn from_image(img: &crate::client_image::ClientImage) -> Self {
        let mut menus = Menus::default();
        // (entries, count) of gStartItems, X, Bank, BankX
        let roots = [(0x00CCFFF0, 0x00CD0130), (0x00CCFD40, 0x00CCFE80), (0x00CD0138, 0x00CD0298), (0x00CCFE88, 0x00CCFFE8)];
        let tables = roots.map(|(e, c)| menus.table(img, e + 32, img.i32_at(c) - 1));
        let tables_test = roots.map(|(e, c)| menus.table(img, e, img.i32_at(c)));
        let bounds = std::array::from_fn(|w| crate::client_image::world_bounds(img, w as i32));
        let world_words = std::array::from_fn(|w| img.i32_at(0x00CF3738 + 0x20 * w as u32 + 8) & 0xFFFF);
        let menu = StartMenu::new(tables[0]);
        // gEquipMenu is set up by vimenudefs.cpp's static initialiser (its
        // icon is a hashed name), so the image holds no count: 40 there
        let mut item_counts = [0x00CD0310u32, 0x00CD0300, 0x00CD02E0, 0x00CD02F0].map(|va| img.i32_at(va + 12).clamp(0, 256));
        item_counts[3] = 40;
        let attack_words = (0..11u32).map(|k| (img.i32_at(0x00CDF6A0 + 8 * k), img.i32_at(0x00CDF6A4 + 8 * k) as i64)).collect();
        let slot_words = (0..23u32).map(|k| (img.i32_at(0x00CDF6F8 + 8 * k), img.i32_at(0x00CDF6FC + 8 * k) as i64)).collect();
        let buddy_menu = menus.def(img, 0x00CD03B0);
        buddy_invite(&mut menus, buddy_menu);
        let ignore_menu = menus.def(img, 0x00CD0340);
        recipe_book_tailoring(&mut menus);
        chat_modes_lfg(&mut menus);
        StartData { menus, tables, tables_test, bounds, world_words, item_counts, attack_words, slot_words, buddy_menu, ignore_menu, menu, duel_menu: None, raid_menu: None, raid_groups_menu: None }
    }

    /// The live client's Community > Duel (its Community menu, 0x013DFFE8,
    /// has it sixth, after Chat Modes: word 1864, a menu of Invite (word 86,
    /// `DoAction` 0xAB000001) and Surrender (1865, 0xAB000002)), put in every
    /// Community menu (title word 420) or taken out. The disc has none; the
    /// client shows it while the server lets the player duel (`duelplay`).
    pub fn set_duels(&mut self, on: bool, arena: bool) {
        use crate::client_image::{Label, MenuEntry};
        let duel = *self.duel_menu.get_or_insert_with(|| {
            let entry = |word: i32, msg: u32| MenuEntry { word, msg, id: 0, ..Default::default() };
            self.menus.push(Menu { x00: -1, x04: 1864, entries: vec![entry(86, crate::duel::MSG_INVITE), entry(1865, crate::duel::MSG_SURRENDER)] })
        });
        let msg = crate::duel::MSG_INSTANCED;
        self.menus.labels.insert((msg, 0), Label { text: vi::ui::wide("Instanced duel"), ..Default::default() });
        let entries = &mut self.menus.list[duel].entries;
        entries.retain(|entry| entry.msg != msg);
        if arena { entries.insert(1, MenuEntry { msg, id: 0, ..Default::default() }); }
        for m in self.menus.list.iter_mut().filter(|m| m.x04 == 420) {
            let at = m.entries.iter().position(|e| e.sub == Some(duel));
            match (on, at) {
                (true, None) => {
                    let after = m.entries.iter().position(|e| e.word == 530).map_or(m.entries.len().min(5), |k| k + 1);
                    m.entries.insert(after, MenuEntry { word: 1864, sub: Some(duel), msg: 0, id: 0, ..Default::default() });
                }
                (false, Some(k)) => {
                    m.entries.remove(k);
                }
                _ => {}
            }
        }
    }

    /// Character > Combat Record (`record`), the client's own entry, put last in
    /// every Character menu (title word 415: on the disc Summary and Tradeskills,
    /// and with the expansion's Class Mastery and Factions) or taken out. Its words are set at run time
    /// (`Menus::labels`): the game has none. The client shows it while the server
    /// offers the record (`recordplay`).
    pub fn set_record(&mut self, on: bool) {
        use crate::client_image::{Label, MenuEntry};
        let msg = crate::record::MSG_RECORD;
        self.menus.labels.insert((msg, 0), Label { text: vi::ui::wide(crate::record::ENTRY), ..Default::default() });
        for m in self.menus.list.iter_mut().filter(|m| m.x04 == 415) {
            let at = m.entries.iter().position(|e| e.msg == msg);
            match (on, at) {
                (true, None) => m.entries.push(MenuEntry { msg, id: 0, ..Default::default() }),
                (false, Some(k)) => {
                    m.entries.remove(k);
                }
                _ => {}
            }
        }
    }

    /// Community > Guild > Find a Guild (`guildfinder`), the client's own entry,
    /// put last in every Guild menu (title word 512) or taken out. Its words are
    /// set at run time (`Menus::labels`): the game has none. The client shows it
    /// while the server offers the list (`guildfinderplay`).
    pub fn set_guild_list(&mut self, on: bool) {
        use crate::client_image::{Label, MenuEntry};
        let msg = crate::guildfinder::MSG_GUILD_LIST;
        self.menus.labels.insert((msg, 0), Label { text: vi::ui::wide(crate::guildfinder::TITLE), ..Default::default() });
        for m in self.menus.list.iter_mut().filter(|m| m.x04 == 512) {
            let at = m.entries.iter().position(|e| e.msg == msg);
            match (on, at) {
                (true, None) => m.entries.push(MenuEntry { msg, id: 0, ..Default::default() }),
                (false, Some(k)) => {
                    m.entries.remove(k);
                }
                _ => {}
            }
        }
    }

    /// Community > Group Finder (`groupfinder`), the client's own entry, put under
    /// Group in every Community menu (title word 420) or taken out. Its words are set
    /// at run time (`Menus::labels`): the game has none. The client shows it while the
    /// server offers the finder (`groupfinderplay`).
    pub fn set_group_finder(&mut self, on: bool) {
        use crate::client_image::{Label, MenuEntry};
        let msg = crate::groupfinder::MSG_GROUP_FINDER;
        self.menus.labels.insert((msg, 0), Label { text: vi::ui::wide(crate::groupfinder::TITLE), ..Default::default() });
        for m in self.menus.list.iter_mut().filter(|m| m.x04 == 420) {
            m.entries.retain(|e| e.msg != msg);
            if on {
                let at = m.entries.iter().position(|e| e.word == 107).map_or(m.entries.len(), |k| k + 1);
                m.entries.insert(at, MenuEntry { msg, id: 0, ..Default::default() });
            }
        }
    }

    /// Character > Bestiary (`bestiary`), the client's own entry, put last in every
    /// Character menu (title word 415), after Combat Record when it is there, or taken
    /// out. Its words are set at run time (`Menus::labels`): the game has none. The
    /// client shows it while the server offers the bestiary (`bestiaryplay`).
    pub fn set_bestiary(&mut self, on: bool) {
        use crate::client_image::{Label, MenuEntry};
        let msg = crate::bestiary::MSG_BESTIARY;
        self.menus.labels.insert((msg, 0), Label { text: vi::ui::wide(crate::bestiary::ENTRY), ..Default::default() });
        for m in self.menus.list.iter_mut().filter(|m| m.x04 == 415) {
            let at = m.entries.iter().position(|e| e.msg == msg);
            match (on, at) {
                (true, None) => m.entries.push(MenuEntry { msg, id: 0, ..Default::default() }),
                (false, Some(k)) => {
                    m.entries.remove(k);
                }
                _ => {}
            }
        }
    }

    /// Community > Group > Raid (the client's own; a GM's petitions 1448
    /// and 1451, `raidplay`): an entry put after Leave in every Group menu (title
    /// word 107: Community's, reached from every start table) while the server
    /// offers the raid's windows, opening a menu of `rows`' entries (a row of
    /// message 0 opens the second list's, the leader's Loot Rules), or taken out
    /// (`None`). Every word is set at run time (`Menus::labels`): the game has no
    /// raid. After Leave is the seventh bar, the last the menu shows at once
    /// (`MainMenu` draws seven): put last, it was the ninth of the disc's Group and
    /// the twelfth of the live client's, below them, and the live client's rebuild
    /// (`liveplay::group_menu`, which keeps it now: `own_entry`) cut it out
    /// (petition 1460). One who may set the loot rules (`rows` has Loot Rules) has
    /// them in the Group menu itself too, just over Raid (the server owner,
    /// 2026-12-28: "Add the loot controls for this from the raid menu, to the
    /// group window as well"): the same menu, Raid then a bar further down.
    pub fn set_raid(&mut self, rows: Option<(&[LabelRow], &[LabelRow])>) {
        self.set_raid_groups(rows.map(|(main, loot)| (main, loot, &[][..])));
    }

    /// `set_raid` with Move to Group's rows too (petition 1687): a main row of
    /// message [`RAID_GROUPS_SUB`] is that sub-menu, `group_rows` its entries.
    pub fn set_raid_groups(&mut self, rows: Option<(&[LabelRow], &[LabelRow], &[LabelRow])>) {
        use crate::client_image::{Label, MenuEntry};
        let (raid, loot) = *self.raid_menu.get_or_insert_with(|| {
            let raid = self.menus.push(Menu { x00: -1, x04: -1, entries: Vec::new() });
            (raid, self.menus.push(Menu { x00: -1, x04: -1, entries: Vec::new() }))
        });
        let moves = *self.raid_groups_menu.get_or_insert_with(|| self.menus.push(Menu { x00: -1, x04: -1, entries: Vec::new() }));
        self.menus.labels.retain(|k, _| k.0 & 0xFFFF_0000 != RAID_MSGS && !(k.0 == 0 && matches!(k.1, RAID_ENTRY | RAID_LOOT_ENTRY | RAID_GROUPS_ENTRY)));
        let groups = |menus: &Menus| (0..menus.list.len()).filter(|&k| menus.list[k].x04 == 107).collect::<Vec<_>>();
        let Some((main, loot_rows, group_rows)) = rows else {
            for g in groups(&self.menus) {
                self.menus.list[g].entries.retain(|e| e.sub != Some(raid) && e.sub != Some(loot));
            }
            return;
        };
        let label = |r: &LabelRow| Label { text: wide(&r.text), tail: wide(&r.tail), dim: r.dim };
        let mut labels = vec![((0, RAID_ENTRY), Label { text: wide("Raid"), ..Default::default() })];
        let mut entries = Vec::new();
        for r in main {
            if r.msg == 0 {
                entries.push(MenuEntry { sub: Some(loot), msg: 0, id: RAID_LOOT_ENTRY, ..Default::default() });
                labels.push(((0, RAID_LOOT_ENTRY), label(r)));
            } else if r.msg == RAID_GROUPS_SUB {
                entries.push(MenuEntry { sub: Some(moves), msg: 0, id: RAID_GROUPS_ENTRY, ..Default::default() });
                labels.push(((0, RAID_GROUPS_ENTRY), label(r)));
            } else {
                entries.push(MenuEntry { msg: r.msg, id: 0, ..Default::default() });
                labels.push(((r.msg, 0), label(r)));
            }
        }
        self.menus.list[raid].entries = entries;
        self.menus.list[loot].entries = loot_rows.iter().map(|r| MenuEntry { msg: r.msg, id: 0, ..Default::default() }).collect();
        labels.extend(loot_rows.iter().map(|r| ((r.msg, 0), label(r))));
        self.menus.list[moves].entries = group_rows.iter().map(|r| MenuEntry { msg: r.msg, id: 0, ..Default::default() }).collect();
        labels.extend(group_rows.iter().map(|r| ((r.msg, 0), label(r))));
        self.menus.labels.extend(labels);
        for g in groups(&self.menus) {
            let entries = &mut self.menus.list[g].entries;
            entries.retain(|e| e.sub != Some(loot));
            if !entries.iter().any(|e| e.sub == Some(raid)) {
                let at = entries.iter().position(|e| e.word == GROUP_LEAVE).map_or(entries.len().min(6), |k| k + 1);
                entries.insert(at, MenuEntry { sub: Some(raid), msg: 0, id: RAID_ENTRY, ..Default::default() });
            }
            if let Some(at) = entries.iter().position(|e| e.sub == Some(raid)).filter(|_| main.iter().any(|r| r.msg == 0)) {
                entries.insert(at, MenuEntry { sub: Some(loot), msg: 0, id: RAID_LOOT_ENTRY, ..Default::default() });
            }
        }
    }

    /// Community > Group > Dismiss Mercenary (the client's own; a GM's
    /// petition 1475, 2026-11-11: "Put the option under the group options in main
    /// menu"), put after Leave (and the Raid entry, when it is there) in every
    /// Group menu while the server says the player's merc is out (`mercplay`), or
    /// taken out. Its words are set at run time (`Menus::labels`).
    pub fn set_merc(&mut self, on: bool) {
        use crate::client_image::{Label, MenuEntry};
        let msg = crate::play::MSG_DISMISS_MERC;
        self.menus.labels.insert((msg, 0), Label { text: wide(crate::play::MERC_ENTRY), ..Default::default() });
        let raid = self.raid_menu.map(|(r, _)| r);
        for m in self.menus.list.iter_mut().filter(|m| m.x04 == 107) {
            let at = m.entries.iter().position(|e| e.msg == msg);
            match (on, at) {
                (true, None) => {
                    let after = m.entries.iter().position(|e| raid.is_some() && e.sub == raid).or_else(|| m.entries.iter().position(|e| e.word == GROUP_LEAVE));
                    let k = after.map_or(m.entries.len().min(6), |k| k + 1);
                    m.entries.insert(k, MenuEntry { msg, id: 0, ..Default::default() });
                }
                (false, Some(k)) => {
                    m.entries.remove(k);
                }
                _ => {}
            }
        }
    }

    /// `OpenStartMenu`'s table: the bank's when a banker is in range, the
    /// expansion's when the mask has bit 1.
    pub fn pick(&mut self, bank: bool, expansion: u32) {
        let k = bank as usize * 2 + (expansion & 2 != 0) as usize;
        self.menu.main.menu = self.tables[k];
    }

    /// The owner's mercenary menu, immediately below Inventory on every
    /// retail/expansion/bank/GM root. Offered servers alone get the entry.
    pub fn set_native_mercenaries(&mut self, on: bool) {
        use crate::client_image::{Label, MenuEntry};
        let msg = crate::mercenarymenu::MESSAGE;
        self.menus.labels.insert((msg, 0), Label { text: vi::ui::wide("Mercenaries"), ..Default::default() });
        let roots: std::collections::BTreeSet<_> = self.tables.iter().chain(&self.tables_test).copied().collect();
        for root in roots {
            let entries = &mut self.menus.list[root].entries;
            entries.retain(|e| e.msg != msg);
            if on && let Some(at) = entries.iter().position(|e| e.msg == 0x0200_0000) {
                entries.insert(at + 1, MenuEntry { msg, id: 0, ..Default::default() });
            }
        }
    }

    /// `pick`, with the first entry (TEST) kept when `test`
    /// (`VIClientPart382E8::IsEnabled()` not 0).
    pub fn pick_test(&mut self, bank: bool, expansion: u32, test: bool) {
        self.pick(bank, expansion);
        if test {
            let k = bank as usize * 2 + (expansion & 2 != 0) as usize;
            self.menu.main.menu = self.tables_test[k];
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::client_image::Menu;

    /// `VIKeyFlash::Pulse`: at once, then after 15 frames, then 8, 7, ...
    /// down to every frame; nothing once released.
    #[test]
    fn key_flash_repeats_as_the_game_does() {
        let mut f = KeyFlash::default();
        f.press(138);
        let mut when = Vec::new();
        for frame in 0..60 {
            if f.pulse(138) {
                when.push(frame);
            }
        }
        // 0, +16 (wait 15), +9 (8), +8 (7), +7, +6, +5, +4, +3, +2, +2...
        assert_eq!(&when[..6], &[0, 16, 25, 33, 40, 46]);
        assert!(!f.pulse(139), "another key never fires");
        f.release(138);
        assert!((0..30).all(|_| !f.pulse(138)), "a released key stops");
    }

    /// A raster `.0` frame pixels wider than the frame each side, noting
    /// each blit (where, how big) with the anchor it was made under.
    struct Wide(i32, Anchor, Vec<(Anchor, [i32; 2], [i32; 2])>);

    impl Raster for Wide {
        fn blit(&mut self, _: u32, _: u32, at: [i32; 2], _: [i32; 2], b: [i32; 2], _: i32, _: f32) {
            self.2.push((self.1, at, b));
        }
        fn stretch_blit(&mut self, _: u32, _: u32, at: [i32; 2], size: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {
            self.2.push((self.1, at, size));
        }
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
        fn string_width(&self, s: &[u16]) -> i32 {
            s.len() as i32 * 8
        }
        fn point_size(&self) -> i32 {
            16
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 639, 447]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    impl Layout for Wide {
        fn side(&self) -> i32 {
            self.0
        }
        fn anchor(&mut self, a: Anchor) {
            self.1 = a;
        }
    }

    /// The start menu in a window `side` wider each side: open, drawn once.
    fn drawn(side: i32) -> (StartMenu, Menus, Wide) {
        drawn_with(&posts::vui(), side)
    }

    /// `drawn` with `vui`'s atlas.
    fn drawn_with(vui: &Vui, side: i32) -> (StartMenu, Menus, Wide) {
        let mut menus = Menus::default();
        let m = menus.push(Menu { x00: -1, x04: -1, entries: (0..7).map(|i| crate::client_image::MenuEntry { word: 100 + i, ..Default::default() }).collect() });
        let loc = Location { world: 0, pos: [0.0; 3], cols: 1, rows: 1, cell: 1.0, origin: [0.0; 3], bounds: None };
        let mut sm = StartMenu::new(m);
        sm.visible = true;
        let mut r = Wide(side, Anchor::Middle, Vec::new());
        sm.show_main(vui, &r, true, 0, &loc);
        sm.draw(vui, &mut r, &menus, 16, &Stats::default(), &mut Vec::new());
        (sm, menus, r)
    }

    /// In a window wider than 4:3 the start menu is the 4:3 picture the game
    /// draws: every piece at the game's place, nothing at a side, its art
    /// the picture's (`Frame`: the band not run across the window); and its
    /// open edges closed, a post at each from the screen's top down to the
    /// bottom rail, studded as the middle frame's sides. A 4:3 window draws
    /// no post (the control); what else either draws is the same.
    #[test]
    fn the_start_menu_stays_four_by_three_closed_at_its_edges() {
        use Anchor::{Frame, Middle};
        let (_, _, tv) = drawn(0);
        let (_, _, wide) = drawn(106);
        assert!(wide.2.iter().all(|b| b.0 == Frame || b.0 == Middle), "nothing at a side");
        assert!(wide.2.contains(&(Frame, [-1, -1], [642, 48])), "the game's band, the picture's");
        assert!(wide.2.iter().any(|b| b.0 == Frame && b.1 == [176, 37]), "the middle frame at its place");
        for at in [[451, 48], [451, 37], [451, 313], [-1, 37], [-1, 313]] {
            assert!(wide.2.iter().any(|b| b.0 == Frame && b.1 == at), "a panel or rail at {at:?}");
        }
        for at in [[18, 56], [18, 56 + 27 * 6], [20, 260]] {
            assert!(wide.2.iter().any(|b| b.0 == Middle && b.1 == at), "the menu at {at:?}");
        }
        let added: Vec<_> = wide.2.iter().filter(|b| !tv.2.contains(b)).copied().collect();
        assert_eq!(added, posts::made_below(Frame, MIDDLE[0], true, BOTTOM_RAIL + RAIL_BAR));
        assert!(tv.2.iter().all(|b| !added.contains(b)), "no post on a 4:3 window");
        let rest: Vec<_> = wide.2.iter().filter(|b| !added.contains(b)).copied().collect();
        assert_eq!(rest, tv.2);
    }

    /// A `Vui` whose frame pieces are SUPPORT's sizes (id, size, row): the
    /// band's, the panels', the rails' (the bottom one 18 rows), the middle
    /// frame's and the posts'.
    fn frame_vui() -> Vui {
        let mut atlas = vec![vi::ui::UiTexEntry::default(); 252];
        let pieces = [
            (32, [64, 64], 5),
            (35, [64, 64], 4),
            (36, [11, 11], 1),
            (37, [64, 11], 2),
            (38, [15, 11], 1),
            (39, [11, 18], 1),
            (40, [64, 18], 2),
            (41, [15, 18], 1),
            (42, [11, 64], 3),
            (43, [11, 15], 1),
            (44, [20, 18], 1),
            (45, [64, 18], 15),
            (46, [20, 18], 1),
            (47, [20, 64], 14),
            (48, [20, 19], 1),
            (49, [64, 19], 17),
            (50, [20, 19], 1),
            (51, [64, 64], 8),
            (52, [20, 64], 16),
        ];
        for (id, size, row) in pieces {
            atlas[id] = vi::ui::UiTexEntry { x00: id as i32, row, uv1: size, ..Default::default() };
        }
        Vui::new(Default::default(), Default::default(), atlas)
    }

    /// The start menu ends at its bottom rails' bar (F3 20261023-084953):
    /// with SUPPORT's pieces nothing of its frame reaches below line 325,
    /// 4:3 or wide, and the rails on line 313 are the bar's 12 rows. The
    /// control: the bottom rail drawn as the game draws it reaches 331.
    #[test]
    fn the_start_menu_ends_at_its_bottom_rails_bar() {
        let vui = frame_vui();
        for side in [0, 106] {
            let (_, _, r) = drawn_with(&vui, side);
            let frame: Vec<_> = r.2.iter().filter(|b| b.0 == Anchor::Frame).collect();
            assert!(frame.iter().all(|b| b.1[1] + b.2[1] <= BOTTOM_RAIL + RAIL_BAR), "nothing under the bar ({side})");
            let rails: Vec<_> = frame.iter().filter(|b| b.1[1] == BOTTOM_RAIL).collect();
            assert!(rails.len() >= 6, "the rails, the frame's edge and its corners on line 313");
            assert!(rails.iter().all(|b| b.2[1] == RAIL_BAR), "each the bar's rows");
        }
        let mut whole = Wide(0, Anchor::Frame, Vec::new());
        vui.blit_studded_horz(&mut whole, [-1, BOTTOM_RAIL], 40, 41, 177, 1, 0, 1.0, 0);
        assert!(whole.2.iter().all(|b| b.1[1] + b.2[1] == 331), "the control: the rail's 18 rows reach 331");
    }

    /// A raster that notes each centred string (where, its colour, what), a
    /// character 8 pixels wide.
    #[derive(Default)]
    struct Texts(Vec<([i32; 2], [f32; 4], String)>);

    impl Raster for Texts {
        fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
        fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
        fn draw_centered_string(&mut self, at: [i32; 2], c: [f32; 4], s: &[u16], _: u32) {
            self.0.push((at, c, String::from_utf16_lossy(s)));
        }
        fn string_width(&self, s: &[u16]) -> i32 {
            s.len() as i32 * 8
        }
        fn point_size(&self) -> i32 {
            16
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 639, 447]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    impl Layout for Texts {}

    /// The bars' texts and colours of a TEST-menu-like menu of the eight
    /// TRIGGER entries (word 507, `Do2`'s message, ids 0 to 7) with `labels`
    /// (id, text, tail, dim): the seven bars drawn, top to bottom (centred on
    /// the bar, x 18 + 70), the first selected. The bar's caps (141, 142)
    /// are `caps` wide.
    fn trigger_bars(caps: i32, labels: &[(i32, &str, &str, bool)]) -> Vec<(String, [f32; 4])> {
        let mut atlas = vec![vi::ui::UiTexEntry::default(); 252];
        for id in [141, 142] {
            atlas[id] = vi::ui::UiTexEntry { x00: id as i32, row: 1, uv1: [caps, 26], ..Default::default() };
        }
        let mut words: Vec<String> = (1..507).map(|n| format!("word {n}")).collect();
        words.push("TRIGGER".into());
        let words = vi::strtab::StringTable::parse(words.join("\n").as_bytes()).unwrap();
        let vui = Vui::new(words, Default::default(), atlas);
        let mut menus = Menus::default();
        let entries = (0..8).map(|i| crate::client_image::MenuEntry { word: 507, msg: crate::admin::TRIGGER_ENTRY, id: i, ..Default::default() }).collect();
        let m = menus.push(Menu { x00: -1, x04: -1, entries });
        for (id, text, tail, dim) in labels {
            menus.labels.insert((crate::admin::TRIGGER_ENTRY, *id), crate::client_image::Label { text: wide(text), tail: wide(tail), dim: *dim });
        }
        let loc = Location { world: 0, pos: [0.0; 3], cols: 1, rows: 1, cell: 1.0, origin: [0.0; 3], bounds: None };
        let mut sm = StartMenu::new(m);
        sm.visible = true;
        let mut r = Texts::default();
        sm.show_main(&vui, &r, true, 0, &loc);
        sm.draw(&vui, &mut r, &menus, 16, &Stats::default(), &mut Vec::new());
        r.0.into_iter().filter(|(at, ..)| at[0] == 18 + BAR_WIDTH / 2).map(|(_, c, s)| (s, c)).collect()
    }

    /// A `Vui` whose word n is "word n" (to 1,900: the live client's words
    /// too) and whose bars' caps are 0 wide.
    fn numbered_vui() -> Vui {
        let mut atlas = vec![vi::ui::UiTexEntry::default(); 252];
        for id in [141, 142] {
            atlas[id] = vi::ui::UiTexEntry { x00: id as i32, row: 1, uv1: [0, 26], ..Default::default() };
        }
        let words: Vec<String> = (1..=1900).map(|n| format!("word {n}")).collect();
        Vui::new(vi::strtab::StringTable::parse(words.join("\n").as_bytes()).unwrap(), Default::default(), atlas)
    }

    fn nowhere() -> Location {
        Location { world: 0, pos: [0.0; 3], cols: 1, rows: 1, cell: 1.0, origin: [0.0; 3], bounds: None }
    }

    /// The start menu as the player sees it opened: its table as `pick_test`
    /// picks it (the GM's TEST first when `test`), reset as the start button
    /// opens it, `path`'s entries opened in turn (each found by its word and
    /// opened as ✕ opens it), and the menu that leaves drawn once as
    /// `MainMenu` draws it: its bars' texts, top to bottom (seven at most), the
    /// game's words "word n" and the client's own by their labels.
    pub(crate) fn shown(d: &mut StartData, test: bool, path: &[i32]) -> Vec<String> {
        let (vui, loc) = (numbered_vui(), nowhere());
        let mut r = Texts::default();
        d.pick_test(false, 2, test);
        d.menu.visible = true;
        d.menu.show_main(&vui, &r, true, 0, &loc);
        let mut m = &mut d.menu.main;
        for word in path {
            let k = d.menus.list[m.menu].entries.iter().position(|e| e.word == *word).expect("an entry on the path") as i32;
            (m.sel, m.top) = (k, (k - 6).max(0));
            m.select(&vui, &r, &d.menus, 0, &loc);
            m = m.sub.as_mut().expect("a sub-menu opened");
        }
        d.menu.draw(&vui, &mut r, &d.menus, 16, &Stats::default(), &mut Vec::new());
        r.0.into_iter().filter(|(at, ..)| at[0] == 18 + BAR_WIDTH / 2).map(|(_, _, s)| s).collect()
    }

    /// The pointer on bar `bar` of the menu `shown` left up, then ✕: the
    /// menu that has the focus then (an entry's sub-menu opened), by index.
    pub(crate) fn click_bar(d: &mut StartData, bar: i32) -> Option<usize> {
        let (vui, loc) = (numbered_vui(), nowhere());
        let r = Texts::default();
        if !d.menu.point([18.0 + 40.0, (56 + 27 * bar + 10) as f32], &d.menus) {
            return None;
        }
        d.menu.key(&vui, &r, &d.menus, 13, true, 0, &loc, &mut Vec::new());
        let mut m = &d.menu.main;
        while let Some(s) = m.sub.as_ref().filter(|s| s.visible && s.focused()) {
            m = s;
        }
        m.x48.then_some(m.menu)
    }

    /// Entry `k` of the innermost open menu selected.
    pub(crate) fn select_entry(d: &mut StartData, k: i32) {
        let mut m = &mut d.menu.main;
        while m.sub.as_ref().is_some_and(|s| s.visible && s.focused()) {
            m = m.sub.as_mut().unwrap();
        }
        (m.sel, m.top) = (k, (k - 6).max(0));
    }

    /// Select pressed on the open menus: the menu then up.
    pub(crate) fn press_select(d: &mut StartData) -> Option<usize> {
        let (vui, loc) = (numbered_vui(), nowhere());
        d.menu.key(&vui, &Texts::default(), &d.menus, 13, true, 0, &loc, &mut Vec::new());
        let mut m = &d.menu.main;
        while let Some(s) = m.sub.as_ref().filter(|s| s.visible && s.focused()) {
            m = s;
        }
        m.x48.then_some(m.menu)
    }

    /// The Raid menu (`set_raid`), once made.
    pub(crate) fn raid_menu_of(d: &StartData) -> Option<usize> {
        d.raid_menu.map(|(raid, _)| raid)
    }

    /// The bars' colours as `OnDrawSelf` gives them: the selected teal, and
    /// black.
    const LIT: [f32; 4] = [10.0 / 255.0, 50.0 / 255.0, 70.0 / 255.0, 1.0];
    const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

    /// The server's names on the TRIGGER bars (`Menus::labels`): a named
    /// entry shows its name and tail, an unnamed one the game's word; a name
    /// too long for the bar is cut, "..." after it and its tail whole, and
    /// no cut runs past the bar (17 characters here). The control: with no
    /// labels every bar says TRIGGER, the first selected.
    #[test]
    fn a_named_trigger_shows_its_name_on_its_bar() {
        let bars = trigger_bars(0, &[]);
        let texts: Vec<_> = bars.iter().map(|b| b.0.as_str()).collect();
        assert_eq!(texts, vec!["TRIGGER"; 7], "the control: the game's word");
        let colors: Vec<_> = bars.iter().map(|b| b.1).collect();
        assert_eq!(colors, [LIT, BLACK, BLACK, BLACK, BLACK, BLACK, BLACK], "the control: the first selected");
        let bars = trigger_bars(0, &[(0, "Invasion", "", false), (2, "Zombies", " *", false), (3, "Moradhim Earth Elemental Invasion", "", false), (6, "Stop everything now", " *", false)]);
        let texts: Vec<_> = bars.iter().map(|b| b.0.as_str()).collect();
        assert_eq!(texts, ["Invasion", "TRIGGER", "Zombies *", "Moradhim Earth...", "TRIGGER", "TRIGGER", "Stop everyth... *"]);
        assert!(texts.iter().all(|s| s.encode_utf16().count() * 8 <= BAR_WIDTH as usize), "{texts:?}");
    }

    /// A trigger switched off (`Label::dim`) is drawn in the dim grey, and
    /// selected in the dim teal; its name is not cut for a tail. The
    /// controls: the same bars on, in black and in the selected teal; an
    /// unnamed bar is never dimmed.
    #[test]
    fn an_off_trigger_is_drawn_dimmed() {
        let off = trigger_bars(0, &[(0, "Fireworks", "", true), (1, "Holiday fireworks", "", true), (2, "Fair", "", false)]);
        assert_eq!(off[0], ("Fireworks".into(), DIM_LIT), "off and selected");
        assert_eq!(off[1], ("Holiday fireworks".into(), DIM), "off: the whole name, dimmed");
        assert_eq!(off[2], ("Fair".into(), BLACK), "the control: an on trigger");
        assert_eq!(off[3], ("TRIGGER".into(), BLACK), "the control: unnamed, never dimmed");
        let on = trigger_bars(0, &[(0, "Fireworks", "", false), (1, "Holiday fireworks", "", false)]);
        assert_eq!((on[0].1, on[1].1), (LIT, BLACK), "the control: the same bars on");
    }

    /// A name takes the bar's whole width, caps and all, as the game's own
    /// words do: with caps 20 wide each side (the room between them 100, 12
    /// characters here), a 17-character name and one with the star are drawn
    /// whole. The control: an 18-character name, past the bar's 140, is cut
    /// to it.
    #[test]
    fn a_name_takes_the_bars_whole_width() {
        let bars = trigger_bars(20, &[(0, "Holiday fireworks", "", false), (1, "Merchant fair", " *", false), (2, "Holiday fireworks!", "", false)]);
        let texts: Vec<_> = bars.iter().map(|b| b.0.as_str()).collect();
        assert_eq!(texts[..3], ["Holiday fireworks", "Merchant fair *", "Holiday firewo..."]);
        assert!(texts.iter().all(|s| s.encode_utf16().count() * 8 <= BAR_WIDTH as usize), "nothing past the bar: {texts:?}");
    }

    /// `fit_label`: whole when it fits; else cut on a character before a
    /// space, never inside a surrogate pair, the tail kept whole; nothing of
    /// the text when even one character and the tail are too wide.
    #[test]
    fn a_label_is_cut_to_its_bar() {
        let vui = posts::vui();
        let r = Texts::default();
        let fit = |t: &str, tail: &str, w| String::from_utf16_lossy(&fit_label(&vui, &r, &wide(t), &wide(tail), w));
        assert_eq!(fit("Zombies", "", 56), "Zombies", "the control: 7 characters in 56 pixels");
        assert_eq!(fit("Zombies!", "", 56), "Zomb...");
        assert_eq!(fit("Big wave", " (off)", 96), "Big... (off)", "no space before the dots");
        // cut between the pair's halves "ab" and the high half would fit 48
        assert_eq!(fit("ab\u{1F600}cdef", "", 48), "ab...", "the pair dropped whole");
        assert_eq!(fit("Zombies", " (running)", 80), "... (running)");
    }

    /// A pointer meets the bars at their place in the picture, in a wide
    /// window as in a 4:3 one; where a wide window had them, out at its left
    /// side until 2026-10-23, is off them (the control).
    #[test]
    fn a_pointer_meets_the_bars_in_the_picture() {
        for side in [0, 106] {
            let (mut sm, menus, _) = drawn(side);
            assert!(!sm.point([18.0 + 40.0 - 106.0, 56.0 + 27.0 + 10.0], &menus), "side {side}");
            assert!(sm.point([18.0 + 40.0, 56.0 + 27.0 + 10.0], &menus), "side {side}");
            assert_eq!(sm.main.sel, 1);
        }
    }

    /// `OpenStartMenu` while the GM's channel is enabled (`pick_test`) out
    /// of the player's CLIENT image (SKIPs without it): each table keeps its
    /// first entry, TEST (word 143), whose menus reach the GM's commands
    /// (KILL 0xA1010000, TRIGGER 0xA2010000) and the TEST menu's own
    /// entries (Goto Zone 0x05091006, Flora 0x05091008); the control,
    /// disabled, reaches none of them. And `gWorldInfo`'s name words.
    #[test]
    fn the_test_entry_while_the_gm_channel_is_on() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut d = StartData::from_image(&img);
        fn reach(menus: &Menus, m: usize, out: &mut Vec<u32>, depth: usize) {
            for e in &menus.list[m].entries {
                out.push(e.msg);
                if let Some(s) = e.sub.filter(|_| depth < 8) {
                    reach(menus, s, out, depth + 1);
                }
            }
        }
        let gm = [0xA101_0000, 0xA201_0000, 0x0509_1006, 0x0509_1008];
        for (bank, x) in [(false, 0), (false, 2), (true, 0), (true, 2)] {
            d.pick_test(bank, x, false);
            let plain = d.menus.list[d.menu.main.menu].entries.len();
            let mut msgs = Vec::new();
            reach(&d.menus, d.menu.main.menu, &mut msgs, 0);
            assert!(gm.iter().all(|m| !msgs.contains(m)), "the control: no TEST, no GM entries");
            d.pick_test(bank, x, true);
            let m = &d.menus.list[d.menu.main.menu];
            assert_eq!((m.entries[0].word, m.entries.len()), (143, plain + 1), "TEST first");
            assert_eq!(m.entries.last().unwrap().word, 423, "Quit last");
            let mut msgs = Vec::new();
            reach(&d.menus, d.menu.main.menu, &mut msgs, 0);
            assert!(gm.iter().all(|m| msgs.contains(m)), "the GM's entries reached");
        }
        assert_eq!(d.world_words, [1043, 1044, 1440, 1462, 1463, 1784]);
    }

    /// The start tables out of the player's CLIENT image (SKIPs without
    /// it): each loses its first entry ("TEST", word 143), and the
    /// sub-menus are reached through the relocation table.
    #[test]
    fn the_start_tables_read_out_of_client() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        assert!(img.is_frontiers());
        let mut d = StartData::from_image(&img);
        for (bank, x) in [(false, 0), (false, 2), (true, 0), (true, 2)] {
            d.pick(bank, x);
            let m = &d.menus.list[d.menu.main.menu];
            assert!(m.entries.iter().all(|e| e.word != 143), "TEST dropped");
            assert!(m.entries.iter().any(|e| e.sub.is_some()), "sub-menus reached");
            assert_eq!(m.entries.last().unwrap().word, 423, "Quit last");
        }
        assert_eq!(d.bounds[0].map(|b| b[1] - b[0] >= 0), Some(true));
    }

    #[test]
    fn mercenary_entry_follows_inventory_on_every_root() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut d = StartData::from_image(&img);
        let roots: std::collections::BTreeSet<_> = d.tables.iter().chain(&d.tables_test).copied().collect();
        let originals: Vec<_> = roots.iter().map(|i| d.menus.list[*i].entries.iter().map(|e| (e.word, e.msg)).collect::<Vec<_>>()).collect();
        d.set_native_mercenaries(true);
        d.set_native_mercenaries(true);
        for i in &roots {
            let entries = &d.menus.list[*i].entries;
            let inventory = entries.iter().position(|e| e.msg == 0x0200_0000).expect("Inventory on the root");
            assert_eq!(entries[inventory + 1].msg, crate::mercenarymenu::MESSAGE);
            assert_eq!(entries.iter().filter(|e| e.msg == crate::mercenarymenu::MESSAGE).count(), 1);
        }
        d.set_native_mercenaries(false);
        for (i, original) in roots.iter().zip(originals) {
            assert_eq!(d.menus.list[*i].entries.iter().map(|e| (e.word, e.msg)).collect::<Vec<_>>(), original);
        }
    }

    /// Community > Group Finder: under Group in every Community menu, once however
    /// often it is set, and gone when taken out.
    #[test]
    fn the_group_finder_entry_goes_under_group() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut d = StartData::from_image(&img);
        let community = |d: &StartData| -> Vec<Vec<(i32, u32)>> {
            d.menus.list.iter().filter(|m| m.x04 == 420).map(|m| m.entries.iter().map(|e| (e.word, e.msg)).collect()).collect()
        };
        let disc = community(&d);
        assert!(!disc.is_empty() && disc.iter().all(|m| m.iter().any(|e| e.0 == 107)), "the control: the disc's: {disc:?}");
        d.set_group_finder(true);
        d.set_group_finder(true);
        for (m, before) in community(&d).iter().zip(&disc) {
            let at = m.iter().position(|e| e.1 == crate::groupfinder::MSG_GROUP_FINDER).expect("put in");
            assert_eq!((m.len(), m[at - 1].0), (before.len() + 1, 107));
        }
        d.set_group_finder(false);
        assert_eq!(community(&d), disc, "taken out");
    }

    /// Community > Guild gains Find a Guild at its end while `set_guild_list` is
    /// on, reached from the root's Community; taken out again. Needs
    /// `run/client.bin` (SKIPs without).
    #[test]
    fn the_guild_list_entry_goes_in_guild() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut d = StartData::from_image(&img);
        let guild = |d: &StartData| -> Vec<Vec<(i32, u32)>> {
            d.menus.list.iter().filter(|m| m.x04 == 512).map(|m| m.entries.iter().map(|e| (e.word, e.msg)).collect()).collect()
        };
        let disc = guild(&d);
        assert!(!disc.is_empty() && disc.iter().all(|m| !m.is_empty()), "the control: the disc's Guild menu: {disc:?}");
        d.set_guild_list(true);
        d.set_guild_list(true);
        let msg = crate::guildfinder::MSG_GUILD_LIST;
        for (m, before) in guild(&d).iter().zip(&disc) {
            assert_eq!(m.len(), before.len() + 1, "once");
            assert_eq!(m[..before.len()], before[..]);
            assert_eq!(*m.last().unwrap(), (-1, msg), "last");
        }
        assert_eq!(d.menus.labels.get(&(msg, 0)).map(|l| String::from_utf16_lossy(&l.text)), Some("Find a Guild".into()));
        for (bank, x) in [(false, 0), (false, 2), (true, 0), (true, 2)] {
            d.pick(bank, x);
            let root = &d.menus.list[d.menu.main.menu];
            let community = root.entries.iter().find(|e| e.word == 420).and_then(|e| e.sub).expect("Community in the root");
            let guild = d.menus.list[community].entries.iter().find(|e| e.sub.is_some_and(|s| d.menus.list[s].x04 == 512)).and_then(|e| e.sub).expect("Guild in Community");
            assert_eq!(d.menus.list[guild].entries.last().map(|e| e.msg), Some(msg), "reached from table {bank} {x}");
        }
        d.set_guild_list(false);
        assert_eq!(guild(&d), disc, "taken out");
    }

    /// Character > Combat Record: put last in the Character menu on every table
    /// (on the disc Summary and Tradeskills, Class Mastery and Factions with the
    /// expansion's, the control), with
    /// its words set at run time and its message the record's, once however often it
    /// is set; taken out again. Needs `run/client.bin` (SKIPs without).
    #[test]
    fn the_record_entry_goes_in_character() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut d = StartData::from_image(&img);
        let character = |d: &StartData| -> Vec<Vec<(i32, u32)>> {
            d.menus.list.iter().filter(|m| m.x04 == 415).map(|m| m.entries.iter().map(|e| (e.word, e.msg)).collect()).collect()
        };
        let disc = character(&d);
        let words: Vec<Vec<i32>> = disc.iter().map(|m| m.iter().map(|e| e.0).collect()).collect();
        assert_eq!(words, [vec![1772, 1474], vec![1772, 1474, 1652, 1770]], "the control: the disc's Character, without and with the expansion's");
        d.set_record(true);
        d.set_record(true);
        let msg = crate::record::MSG_RECORD;
        for (m, before) in character(&d).iter().zip(&disc) {
            assert_eq!(m.len(), before.len() + 1, "once");
            assert_eq!(m[..before.len()], before[..]);
            assert_eq!(*m.last().unwrap(), (-1, msg), "last");
        }
        assert_eq!(d.menus.labels.get(&(msg, 0)).map(|l| String::from_utf16_lossy(&l.text)), Some("Combat Record".into()));
        for (bank, x) in [(false, 0), (false, 2), (true, 0), (true, 2)] {
            d.pick(bank, x);
            let root = &d.menus.list[d.menu.main.menu];
            let ch = root.entries.iter().find(|e| e.word == 415).and_then(|e| e.sub).expect("Character in the root");
            assert_eq!(d.menus.list[ch].entries.last().map(|e| e.msg), Some(msg), "reached from table {bank} {x}");
        }
        d.set_record(false);
        assert_eq!(character(&d), disc, "taken out");
    }

    /// Character > Bestiary: put last in the Character menu on every table, after
    /// Combat Record when it is there, once however often it is set, its words set at
    /// run time; taken out again, the record's entry left (the control: the disc's
    /// Character menu). Needs `run/client.bin` (SKIPs without).
    #[test]
    fn the_bestiary_entry_goes_in_character() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut d = StartData::from_image(&img);
        let character = |d: &StartData| -> Vec<Vec<u32>> {
            d.menus.list.iter().filter(|m| m.x04 == 415).map(|m| m.entries.iter().map(|e| e.msg).collect()).collect()
        };
        let disc = character(&d);
        d.set_record(true);
        d.set_bestiary(true);
        d.set_bestiary(true);
        let (rec, msg) = (crate::record::MSG_RECORD, crate::bestiary::MSG_BESTIARY);
        for (m, before) in character(&d).iter().zip(&disc) {
            assert_eq!(m.len(), before.len() + 2, "once");
            assert_eq!(m[m.len() - 2..], [rec, msg], "after Combat Record, last");
        }
        assert_eq!(d.menus.labels.get(&(msg, 0)).map(|l| String::from_utf16_lossy(&l.text)), Some("Bestiary".into()));
        d.set_bestiary(false);
        d.set_record(false);
        assert_eq!(character(&d), disc, "taken out");
    }

    /// Community > Group > Raid: put after Leave in the Group menu (title word
    /// 107) on every table, the seventh bar (`liveplay`'s
    /// `group_shows_raid_on_its_seventh_bar` draws it), a leader's Loot Rules
    /// just over it (the same menu as Raid's own), once however often it
    /// is set, its entries and Loot Rules as given with their words set at run
    /// time, changed in place, and taken out again (the control: the disc's
    /// Group menu). Needs `run/client.bin` (SKIPs without).
    #[test]
    fn the_raid_entry_goes_in_group() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut d = StartData::from_image(&img);
        let group = |d: &StartData| -> Vec<Vec<(i32, u32, i32)>> {
            d.menus.list.iter().filter(|m| m.x04 == 107).map(|m| m.entries.iter().map(|e| (e.word, e.msg, e.id)).collect()).collect()
        };
        let disc = group(&d);
        assert_eq!(disc.len(), 1, "one Group menu");
        assert_eq!(disc[0].iter().map(|e| e.0).collect::<Vec<_>>(), [86, 643, 644, 158, 529, 87, 737, 68], "the control: the disc's Group menu");
        let row = |msg, text: &'static str| LabelRow { msg, text: text.into(), tail: "".into(), dim: false };
        let main = [row(0, "Loot Rules"), row(0x7E48_0200, "Leave Raid")];
        let loot = [LabelRow { msg: 0x7E48_0101, text: "Need Before Greed".into(), tail: " *".into(), dim: true }];
        d.set_raid(Some((&main, &loot)));
        d.set_raid(Some((&main, &loot)));
        let g = group(&d);
        assert_eq!(g[0].len(), disc[0].len() + 2, "once");
        assert_eq!(g[0][6], (-1, 0, RAID_LOOT_ENTRY), "after Leave, the leader's Loot Rules");
        assert_eq!(g[0][7], (-1, 0, RAID_ENTRY), "then Raid, a sub-menu");
        assert_eq!([&g[0][..6], &g[0][8..]].concat(), disc[0], "the disc's round them in their order");
        let text = |d: &StartData, k: (u32, i32)| d.menus.labels.get(&k).map(|l| (String::from_utf16_lossy(&l.text), String::from_utf16_lossy(&l.tail), l.dim));
        assert_eq!(text(&d, (0, RAID_ENTRY)), Some(("Raid".into(), String::new(), false)));
        let (raid, lr) = d.raid_menu.unwrap();
        assert_eq!(d.menus.list[raid].entries.iter().map(|e| (e.msg, e.sub)).collect::<Vec<_>>(), [(0, Some(lr)), (0x7E48_0200, None)]);
        assert_eq!(text(&d, (0, RAID_LOOT_ENTRY)).unwrap().0, "Loot Rules");
        assert_eq!(text(&d, (0x7E48_0101, 0)), Some(("Need Before Greed".into(), " *".into(), true)));
        for (bank, x) in [(false, 0), (false, 2), (true, 0), (true, 2)] {
            d.pick(bank, x);
            let root = &d.menus.list[d.menu.main.menu];
            let community = root.entries.iter().find(|e| e.word == 420).and_then(|e| e.sub).expect("Community in the root");
            let grp = d.menus.list[community].entries.iter().find(|e| e.word == 107).and_then(|e| e.sub).expect("Group in Community");
            assert_eq!(d.menus.list[grp].entries.get(6).map(|e| e.sub), Some(Some(lr)), "the same rules, reached from table {bank} {x}");
            assert_eq!(d.menus.list[grp].entries.get(7).map(|e| e.sub), Some(Some(raid)), "reached from table {bank} {x}");
        }
        // a member's rows: the menu's changed in place, the old labels gone
        d.set_raid(Some((&[row(0x7E48_0200, "Leave Raid")], &[])));
        assert_eq!(d.menus.list[raid].entries.len(), 1);
        assert_eq!(text(&d, (0x7E48_0101, 0)), None, "the leader's rows' words gone");
        assert_eq!(group(&d)[0].len(), disc[0].len() + 1, "and its Loot Rules");
        assert_eq!(group(&d)[0][6], (-1, 0, RAID_ENTRY), "Raid the seventh bar again");
        d.set_raid(Some((&main, &loot)));
        d.set_raid(None);
        assert_eq!(group(&d), disc, "taken out");
    }

    /// Raid > Move to Group (petition 1687): a main row of `RAID_GROUPS_SUB` is
    /// a sub-menu of the group rows, with their words; `set_raid` (no group
    /// rows) leaves it empty. Needs `run/client.bin` (SKIPs without).
    #[test]
    fn move_to_group_is_a_sub_menu_of_raid() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut d = StartData::from_image(&img);
        let row = |msg, text: &'static str, tail: &'static str| LabelRow { msg, text: text.into(), tail: tail.into(), dim: false };
        let main = [row(0x7E48_0B00, "Kick", ""), row(RAID_GROUPS_SUB, "Move to Group", ""), row(0x7E48_0200, "Leave Raid", "")];
        let groups = [row(0x7E48_0C01, "Group 1", " (4/4)"), row(0x7E48_0C02, "Group 2", " (1/4)")];
        d.set_raid_groups(Some((&main, &[], &groups)));
        let (raid, _) = d.raid_menu.unwrap();
        let moves = d.raid_groups_menu.unwrap();
        assert_eq!(d.menus.list[raid].entries.iter().map(|e| (e.msg, e.sub)).collect::<Vec<_>>(), [(0x7E48_0B00, None), (0, Some(moves)), (0x7E48_0200, None)]);
        assert_eq!(d.menus.list[moves].entries.iter().map(|e| e.msg).collect::<Vec<_>>(), [0x7E48_0C01, 0x7E48_0C02]);
        let text = |d: &StartData, k: (u32, i32)| d.menus.labels.get(&k).map(|l| (String::from_utf16_lossy(&l.text), String::from_utf16_lossy(&l.tail)));
        assert_eq!(text(&d, (0, RAID_GROUPS_ENTRY)), Some(("Move to Group".into(), String::new())));
        assert_eq!(text(&d, (0x7E48_0C02, 0)), Some(("Group 2".into(), " (1/4)".into())));
        d.set_raid(Some((&main[..1], &[])));
        assert!(d.menus.list[moves].entries.is_empty(), "no group rows: empty");
        assert_eq!(text(&d, (0x7E48_0C02, 0)), None, "their words gone");
    }
}

#[cfg(test)]
mod recipe_book_tests {
    use super::*;
    use crate::client_image::{Menu, MenuEntry};

    fn book(words_ids: &[(i32, i32)]) -> Menus {
        let mut m = Menus::default();
        let entries = words_ids.iter().map(|&(word, id)| MenuEntry { word, id, msg: MSG_RECIPE_BOOK, ..Default::default() }).collect();
        m.push(Menu { x00: -1, x04: RECIPE_BOOK_WORD, entries });
        m
    }

    fn rows(m: &Menus) -> Vec<(i32, u32, i32)> {
        m.list[0].entries.iter().map(|e| (e.word, e.msg, e.id)).collect()
    }

    /// Petition 5176: the disc's book (Jewelry 3, Armor 1, Weapons 0) gains
    /// Tailoring (1479, skill 2) last, the three left where they are; a book a
    /// patch gave it already, or one built again, keeps one; a menu that is no
    /// Recipe Book is never touched.
    #[test]
    fn the_recipe_book_gains_tailoring() {
        let disc = [(1476, 3), (1477, 1), (1478, 0)];
        let mut m = book(&disc);
        recipe_book_tailoring(&mut m);
        let want = vec![(1476, MSG_RECIPE_BOOK, 3), (1477, MSG_RECIPE_BOOK, 1), (1478, MSG_RECIPE_BOOK, 0), (1479, MSG_RECIPE_BOOK, 2)];
        assert_eq!(rows(&m), want);
        recipe_book_tailoring(&mut m);
        assert_eq!(rows(&m), want, "again, still one");
        let mut patched = book(&[(1476, 3), (1477, 1), (1478, 0), (1479, 2)]);
        recipe_book_tailoring(&mut patched);
        assert_eq!(rows(&patched), want, "a patch's book is left as it is");
        let mut other = Menus::default();
        other.push(Menu { x00: -1, x04: 415, entries: vec![MenuEntry { word: 1547, ..Default::default() }] });
        recipe_book_tailoring(&mut other);
        assert_eq!(other.list[0].entries.len(), 1, "another menu is never touched");
    }

    /// The start menu read off CLIENT's image: Character > Tradeskills > Recipe
    /// Book shows Jewelry, Armor, Weapons and Tailoring on the disc's image (a
    /// server that serves no S2, eqoaclassic.com's; the web page's), and the same
    /// four, once each, under the reference server's S2 and ours; picking Tailoring asks for
    /// skill 2's book and opens it. Skipped without CLIENT's image
    /// (`run/client.bin`); each S2 skipped when it is not beside the repository.
    #[test]
    fn every_client_image_shows_tailoring() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Ok(img) = std::fs::read(root.join("run/client.bin")) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let builds = std::env::var_os("EQOA_S2_BUILDS").map(std::path::PathBuf::from).unwrap_or_else(|| root.join(".."));
        let mut images = vec![("disc", None)];
        for (name, rel) in [("sandstorm", "extracted-assets/sandstorm-patch-20261015/S2"), ("ours", "go-eqoa-server/patches/serve/S2")] {
            match std::fs::read(builds.join(rel)) {
                Ok(s2) => images.push((name, crate::s2::Rules::from_patch(&crate::s2::Patch::parse(&s2).unwrap()).image.clone())),
                Err(_) => eprintln!("SKIP: no {name} S2 at {}", builds.join(rel).display()),
            }
        }
        for (name, patch) in images {
            let c = crate::client_image::ClientImage::from_bytes(img.clone()).unwrap().patched(patch);
            let mut d = StartData::from_image(&c);
            let tradeskills = c.i32_at(0x00CC_EDE0 + 4);
            let books: Vec<_> = d.menus.list.iter().filter(|m| m.x04 == RECIPE_BOOK_WORD).map(|m| m.entries.iter().map(|e| (e.word, e.msg, e.id)).collect::<Vec<_>>()).collect();
            assert!(!books.is_empty(), "{name}: a Recipe Book");
            for b in &books {
                assert_eq!(b, &[(1476, MSG_RECIPE_BOOK, 3), (1477, MSG_RECIPE_BOOK, 1), (1478, MSG_RECIPE_BOOK, 0), (1479, MSG_RECIPE_BOOK, 2)], "{name}");
            }
            let bars = tests::shown(&mut d, false, &[415, tradeskills, RECIPE_BOOK_WORD]);
            assert_eq!(bars, ["word 1476", "word 1477", "word 1478", "word 1479"], "{name}: the bars as drawn");
        }
        // Tailoring's entry asks for skill 2's list and opens its book
        let mut craft = crate::craft::Craft::default();
        let out = craft.use_id(MSG_RECIPE_BOOK, TAILORING.1, &Default::default());
        assert!(out.iter().any(|o| matches!(o, crate::craft::CraftOut::OpenRecipe(2))), "{out:?}");
    }
}
