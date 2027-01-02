//! "How do you want to play?" (jibrish, 2026-12-31), the client's own last
//! page of creation: the PC interface, the Controller's or the game's own, for
//! the character about to be made (`playstyle`), and, where a character was
//! played here before, its settings again. It comes as Review's Create is
//! pressed; the form goes out once it is answered.
//!
//! Players chain through creation on cross, so nothing stands chosen as it
//! opens: cross and Enter do nothing until a direction or a pointer has chosen,
//! a button still held from the page before is not heard until it is let go,
//! and the first `DEAF_MS` are not heard at all. Triangle or Escape is the
//! game's own interface, as the legend says.
//!
//! Under the choices, the new player's tutorial's switch (`tutorial`; jibrish:
//! on by default, "BUT lets them skip it there as well"): cross, left or right
//! turn it while it is the row chosen, a click always; the setup chosen stays.

use super::Msg;
use crate::playstyle::{self, Style};
use crate::pointer::{Hits, key};
use crate::pregame::Ctx;
use vi::ui::{FrameParam, Raster, wide};

pub const TITLE: &str = "How do you want to play?";
pub const SUGGESTED: &str = "Suggested";
pub const SAME: &str = "Same as my last character";
pub const HINT: &str = "Pick one to begin. You can change it later in Options.";
pub const PICKED: &str = "You can change it later in Options.";
pub const BASICS_ON: &str = "Show me the basics: On";
pub const BASICS_OFF: &str = "Show me the basics: Off";
pub const TURN: &str = "Turn on or off";
pub const SKIP: &str = "Skip (Original)";
pub const PLAY: &str = "Play this way";

/// How long after it opens the page hears nothing.
const DEAF_MS: i64 = 400;
/// A choice's hit, and the key a click on it presses (no key of the game's):
/// its place in `rows` from here.
const ROW_KEY: i32 = -1100;
/// The tutorial switch's.
const BASICS_KEY: i32 = -1050;
const TRIANGLE: i32 = 1;
const CROSS: i32 = 2;

/// The cards: their left edges, top and size.
const CARD_X: [i32; 3] = [24, 223, 422];
const CARD_Y: i32 = 58;
const CARD: [i32; 2] = [194, 268];
const SAME_AT: [i32; 4] = [170, 333, 470, 353];
const BASICS_AT: [i32; 4] = [170, 358, 470, 378];

fn name(s: Style) -> &'static str {
    match s {
        Style::Pc => "PC",
        Style::Controller => "Controller",
        Style::Original => "Original",
        Style::Same => SAME,
    }
}

fn about(s: Style) -> &'static str {
    match s {
        Style::Pc => "Keyboard and mouse. Three rows of abilities, chat tabs and item links.",
        Style::Controller => "Gamepad or touch. Three ability bars, chat tabs and item links.",
        Style::Original => "The game's own screen and controls, as they were on the PS2.",
        Style::Same => "",
    }
}

#[derive(Default)]
pub struct StylePage {
    /// the choice, none until one is made
    sel: Option<usize>,
    /// the card down leaves and up goes back to
    card: usize,
    opened: i64,
    /// the keys down as it opened, unheard until let go
    held: Vec<i32>,
    suggested: Option<Style>,
    /// the tutorial turned off
    pub skip_basics: bool,
    /// its switch is the row the keys are on
    on_basics: bool,
    /// a character was played here before (`SAME`'s row)
    last: bool,
    hits: Hits,
}

impl StylePage {
    pub fn open(&mut self, now: i64, held: &[i32], keyboard: bool) {
        let suggested = playstyle::suggested(playstyle::phone(), keyboard);
        let card = Self::CARDS.iter().position(|&s| s == suggested).unwrap_or(0);
        *self = StylePage { sel: None, card, opened: now, held: held.to_vec(), suggested: Some(suggested), last: crate::settings::has_last_character(), ..Default::default() };
    }

    const CARDS: [Style; 3] = [Style::Pc, Style::Controller, Style::Original];

    fn rows(&self) -> usize {
        Self::CARDS.len() + usize::from(self.last)
    }

    fn style(i: usize) -> Style {
        Self::CARDS.get(i).copied().unwrap_or(Style::Same)
    }

    pub fn key_up(&mut self, k: i32) {
        self.held.retain(|&h| h != k);
    }

    pub fn key(&mut self, k: i32, now: i64, sounds: &mut Vec<i32>) -> Option<Msg> {
        if now - self.opened < DEAF_MS {
            // pressed in it and held on: unheard too
            if !self.held.contains(&k) {
                self.held.push(k);
            }
            return None;
        }
        if self.held.contains(&k) {
            return None;
        }
        let cards = Self::CARDS.len();
        if k == BASICS_KEY || self.on_basics && matches!(k, 13 | key::CROSS | 17 | key::LEFT | 18 | key::RIGHT) {
            self.skip_basics = !self.skip_basics;
            sounds.push(11);
            return None;
        }
        if matches!(k, 20 | key::DOWN | 19 | key::UP) && (self.on_basics || self.sel == Some(self.rows() - 1) || self.sel.is_some() && !self.last) {
            // down to the switch, and up from it to the setup chosen, whichever it is
            let down = matches!(k, 20 | key::DOWN);
            if down != self.on_basics {
                self.on_basics = down;
                sounds.push(11);
                return None;
            }
            if down {
                return None;
            }
        }
        let to = match k {
            17 | key::LEFT | 18 | key::RIGHT | 19 | key::UP | 20 | key::DOWN => {
                let back = matches!(k, 17 | key::LEFT);
                match self.sel {
                    // the first press only brings the choice up, on the suggestion
                    None => self.card,
                    Some(s) if matches!(k, 20 | key::DOWN) => if self.last && s < cards { cards } else { s },
                    Some(s) if matches!(k, 19 | key::UP) => if s >= cards { self.card } else { s },
                    Some(s) if s >= cards => s,
                    Some(s) => (s + if back { cards - 1 } else { 1 }) % cards,
                }
            }
            13 | key::CROSS => {
                sounds.push(if self.sel.is_some() { 13 } else { 9 });
                return self.sel.map(|s| Msg::Style(Self::style(s)));
            }
            27 | key::TRIANGLE => {
                sounds.push(8);
                return Some(Msg::Style(Style::Original));
            }
            _ if (ROW_KEY..ROW_KEY + self.rows() as i32).contains(&k) => (k - ROW_KEY) as usize,
            _ => return None,
        };
        self.on_basics = false;
        if self.sel != Some(to) {
            self.sel = Some(to);
            sounds.push(11);
        }
        if to < cards {
            self.card = to;
        }
        None
    }

    pub fn point(&self, p: [f32; 2]) -> Vec<i32> {
        match self.hits.at(p) {
            Some(TRIANGLE) => vec![key::TRIANGLE],
            Some(CROSS) => vec![key::CROSS],
            Some(row) => vec![row],
            None => Vec::new(),
        }
    }

    pub fn draw(&mut self, cx: &mut Ctx) {
        let vui = cx.vui;
        let r = &mut *cx.r;
        let (white, black, gold) = ([1.0; 4], [0.0, 0.0, 0.0, 1.0], [1.0, 0.82, 0.3, 1.0]);
        self.hits.clear();
        vui.blit_rect(r, 32, [-1, -1], [642, 450], 0, 1.0);
        let title = wide(TITLE);
        let w = r.string_width(&title) + 64;
        vui.blit_bar(r, &title, white, [(640 - w) / 2, 14], 33, 34, w, 0, 1.0, 0, true);
        let fp = FrameParam { tl: (44, 0), top: (45, 0), tr: (46, 0), right: (52, 0), br: (50, 0), bottom: (49, 0), bl: (48, 0), left: (47, 0) };
        for (i, &s) in Self::CARDS.iter().enumerate() {
            let at = [CARD_X[i], CARD_Y];
            let chosen = self.sel == Some(i);
            if chosen {
                fill(r, [at[0] - 4, at[1] - 4, at[0] + CARD[0] + 4, at[1] + CARD[1] + 4], gold);
            }
            vui.blit_fill_frame(r, at, CARD, &fp, 35, 0, 1.0, true);
            picture(r, s, [at[0] + 15, at[1] + 16]);
            let mid = at[0] + CARD[0] / 2;
            r.draw_centered_string([mid, at[1] + 130], black, &wide(name(s)), 2);
            if self.suggested == Some(s) {
                r.draw_centered_string([mid, at[1] + 149], [0.0, 0.35, 0.05, 1.0], &wide(SUGGESTED), 2);
            }
            let mut y = at[1] + 172;
            for line in super::review::wrap(about(s), CARD[0] - 34, &|t| r.string_width(&wide(t))).iter().take(5) {
                lang::plain(|| r.draw_string([at[0] + 17, y], black, &wide(line)));
                y += 17;
            }
            self.hits.push([at[0], at[1], at[0] + CARD[0], at[1] + CARD[1]], ROW_KEY + i as i32);
        }
        let mut row = |c: [i32; 4], words: &str, edge: [f32; 4], ink: [f32; 4], id: i32| {
            fill(r, [c[0] - 2, c[1] - 2, c[2] + 2, c[3] + 2], edge);
            fill(r, c, [0.08, 0.07, 0.06, 1.0]);
            r.draw_centered_string([320, (c[1] + c[3]) / 2], ink, &wide(words), 0);
            self.hits.push(c, id);
        };
        let dim = [0.35, 0.3, 0.2, 1.0];
        if self.last {
            let chosen = self.sel == Some(Self::CARDS.len());
            row(SAME_AT, SAME, if chosen { gold } else { dim }, if chosen { gold } else { white }, ROW_KEY + Self::CARDS.len() as i32);
        }
        let on = self.on_basics;
        row(BASICS_AT, if self.skip_basics { BASICS_OFF } else { BASICS_ON }, if on { white } else { dim }, white, BASICS_KEY);
        r.draw_centered_string([320, 383], white, &wide(if self.sel.is_some() { PICKED } else { HINT }), 2);
        // the legend: what triangle does, and cross once there is something chosen
        let (skip, play) = (wide(SKIP), wide(if on { TURN } else { PLAY }));
        let (ws, wp) = (r.string_width(&skip), r.string_width(&play));
        let mut at = [50, 408];
        vui.blit_bar(r, &[], black, at, 25, 26, ws + wp + 110, 0, 1.0, 0, true);
        at = [at[0] + 20, at[1] + 4];
        let h = vui.entry(65).uv1[1].max(16);
        for (glyph, words, width, id, on) in [(65, skip, ws, TRIANGLE, true), (66, play, wp, CROSS, self.sel.is_some())] {
            if on {
                vui.blit(r, glyph, at);
                r.draw_centered_string([at[0] + 25, at[1] + 5], black, &words, 1);
                self.hits.push([at[0], at[1], at[0] + 25 + width, at[1] + h], id);
            }
            at[0] += 45 + width;
        }
    }
}

/// `[left, top, right, bottom]` in one colour.
fn fill(r: &mut dyn Raster, [x0, y0, x1, y1]: [i32; 4], c: [f32; 4]) {
    r.fill_fan(c, [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
}

/// A card's picture, 164 by 104: the screen that setup gives, drawn small in
/// plain shapes (nothing to read from a disc or a file).
fn picture(r: &mut dyn Raster, s: Style, [x, y]: [i32; 2]) {
    let (slot, chat, text, tab) = ([0.85, 0.65, 0.25, 1.0], [0.05, 0.06, 0.1, 1.0], [0.7, 0.75, 0.8, 1.0], [0.35, 0.5, 0.75, 1.0]);
    fill(r, [x - 2, y - 2, x + 166, y + 106], [0.1, 0.08, 0.05, 1.0]);
    fill(r, [x, y, x + 164, y + 58], [0.42, 0.6, 0.75, 1.0]);
    fill(r, [x, y + 58, x + 164, y + 104], [0.3, 0.42, 0.24, 1.0]);
    // the player
    fill(r, [x + 78, y + 36, x + 86, y + 44], [0.85, 0.7, 0.55, 1.0]);
    fill(r, [x + 76, y + 44, x + 88, y + 66], [0.5, 0.2, 0.16, 1.0]);
    // its health and power
    fill(r, [x + 5, y + 5, x + 45, y + 9], [0.8, 0.15, 0.12, 1.0]);
    fill(r, [x + 5, y + 11, x + 39, y + 15], [0.2, 0.35, 0.85, 1.0]);
    let mut slots = |x0: i32, y0: i32, across: i32, down: i32| {
        for j in 0..down {
            for i in 0..across {
                let (sx, sy) = (x0 + i * 9, y0 + j * 9);
                fill(r, [sx, sy, sx + 8, sy + 8], [0.1, 0.08, 0.05, 1.0]);
                fill(r, [sx + 1, sy + 1, sx + 7, sy + 7], slot);
            }
        }
    };
    let (box_at, tabs) = match s {
        Style::Pc => {
            slots(x + 70, y + 74, 10, 3);
            ([x + 4, y + 76, x + 64, y + 101], 4)
        }
        Style::Controller => {
            slots(x + 116, y + 46, 5, 3);
            slots(x + 104, y + 37, 1, 4);
            ([x + 4, y + 82, x + 160, y + 101], 4)
        }
        _ => {
            // the game's carousel, its five down the right side
            slots(x + 150, y + 8, 1, 5);
            ([x + 4, y + 82, x + 160, y + 101], 0)
        }
    };
    let [bx, by, ex, ey] = box_at;
    fill(r, box_at, chat);
    for i in 0..tabs {
        fill(r, [bx + i * 14, by - 5, bx + i * 14 + 12, by], if i == 0 { text } else { tab });
    }
    let mut ly = by + 4;
    for (i, short) in [14, 30, 8].into_iter().enumerate() {
        if ly + 2 < ey {
            fill(r, [bx + 4, ly, ex - short, ly + 2], if i == 1 { [0.9, 0.6, 0.9, 1.0] } else { text });
        }
        ly += 6;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(held: &[i32]) -> StylePage {
        crate::settings::testing::reset(false);
        let mut p = StylePage::default();
        p.open(1000, held, true);
        p
    }

    /// Cross chained on from the page before, held or pressed again and again,
    /// makes no choice; a direction and then cross does.
    #[test]
    fn a_chained_cross_chooses_nothing() {
        let (mut p, mut s) = (page(&[key::CROSS]), Vec::new());
        for t in (1000..4000).step_by(50) {
            assert_eq!(p.key(key::CROSS, t, &mut s), None, "held, at {t}");
        }
        p.key_up(key::CROSS);
        for t in (4000..6000).step_by(100) {
            assert_eq!(p.key(key::CROSS, t, &mut s), None, "pressed again, at {t}");
            assert_eq!(p.key(13, t, &mut s), None);
        }
        assert_eq!(p.key(key::DOWN, 6000, &mut s), None, "the choice comes up");
        assert_eq!(p.key(key::CROSS, 6100, &mut s), Some(Msg::Style(Style::Pc)), "on the suggestion");
    }

    /// Triangle and Escape are the game's own interface, but not one still held
    /// or pressed as the page opens.
    #[test]
    fn closing_is_the_original() {
        for k in [27, key::TRIANGLE] {
            let (mut p, mut s) = (page(&[]), Vec::new());
            assert_eq!(p.key(k, 1100, &mut s), None, "too soon");
            assert_eq!(p.key(k, 1900, &mut s), None, "the same press, held");
            p.key_up(k);
            assert_eq!(p.key(k, 2000, &mut s), Some(Msg::Style(Style::Original)));
        }
    }

    #[test]
    fn the_choices_are_walked() {
        let (mut p, mut s) = (page(&[]), Vec::new());
        let mut at = |p: &mut StylePage, k| {
            p.key(k, 2000, &mut s);
            p.sel.map(StylePage::style)
        };
        assert_eq!(at(&mut p, key::RIGHT), Some(Style::Pc));
        assert_eq!(at(&mut p, key::RIGHT), Some(Style::Controller));
        assert_eq!(at(&mut p, key::DOWN), Some(Style::Controller), "no character before this one: the switch");
        assert_eq!(at(&mut p, key::UP), Some(Style::Controller));
        assert_eq!(at(&mut p, key::RIGHT), Some(Style::Original));
        assert_eq!(at(&mut p, key::RIGHT), Some(Style::Pc));
        assert_eq!(at(&mut p, key::LEFT), Some(Style::Original));
        p.last = true;
        assert_eq!(at(&mut p, key::DOWN), Some(Style::Same));
        assert_eq!(at(&mut p, key::UP), Some(Style::Original), "back where it was");
    }

    /// The tutorial's switch: on, turned by its own row's cross and by a click,
    /// neither of which takes the setup chosen away or begins.
    #[test]
    fn the_basics_are_on_and_can_be_skipped() {
        let (mut p, mut s) = (page(&[]), Vec::new());
        assert_eq!(p.key(BASICS_KEY, 2000, &mut s), None);
        assert!(p.skip_basics && p.sel.is_none() && !p.on_basics, "a click before any choice");
        p.key(BASICS_KEY, 2000, &mut s);
        for last in [false, true] {
            p.last = last;
            p.key(key::RIGHT, 2000, &mut s);
            for _ in 0..3 {
                p.key(key::DOWN, 2000, &mut s);
            }
            let sel = p.sel;
            assert!(p.on_basics && !p.skip_basics && sel.is_some());
            assert_eq!(p.key(key::CROSS, 2000, &mut s), None, "turns, and does not begin");
            assert!(p.skip_basics);
            p.key(key::LEFT, 2000, &mut s);
            assert!(!p.skip_basics && p.sel == sel);
            p.key(key::UP, 2000, &mut s);
            assert!(!p.on_basics && p.sel == sel);
            assert_eq!(p.key(key::CROSS, 2000, &mut s), Some(Msg::Style(StylePage::style(sel.unwrap()))));
        }
    }

    /// A click or a tap only chooses; the legend's words then begin.
    #[test]
    fn a_tap_chooses_and_the_legend_plays() {
        let (mut p, mut s) = (page(&[]), Vec::new());
        let v = super::super::tests_vui();
        let mut r = crate::pointer::testing::NullRaster;
        let res = crate::pregame::res::Res::new();
        let mut shared = crate::pregame::Shared::default();
        let (mut cues, mut music) = (Vec::new(), Vec::new());
        let mut draw = |p: &mut StylePage| {
            p.draw(&mut Ctx { now: 2000, game_frame: true, vui: &v, r: &mut r, res: &res, shared: &mut shared, cues: &mut cues, music: &mut music, gpu: None });
        };
        draw(&mut p);
        let legend = |p: &StylePage| (40..640).step_by(3).flat_map(|x| p.point([x as f32, 420.0])).collect::<Vec<i32>>();
        assert!(legend(&p).contains(&key::TRIANGLE) && !legend(&p).contains(&key::CROSS), "nothing chosen: no cross");
        let card = p.point([CARD_X[1] as f32 + 50.0, 200.0]);
        assert_eq!(card.len(), 1);
        assert_eq!(p.key(card[0], 2000, &mut s), None);
        assert_eq!(p.sel, Some(1));
        draw(&mut p);
        assert!(legend(&p).contains(&key::CROSS));
        assert_eq!(p.key(key::CROSS, 2100, &mut s), Some(Msg::Style(Style::Controller)));
    }
}
