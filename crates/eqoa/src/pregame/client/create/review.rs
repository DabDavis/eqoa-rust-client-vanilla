//! `VIWndCharCreateReview` (CLIENT `viwndcharcreatereview.cpp`): the last
//! page. The name, race, class and the seven stats (60, the bonuses and the
//! points spent) on the left; the model in its look on the right, a
//! flourish every ten seconds (action 15, else standing), framed by the
//! race's review camera turning round it; the starting city over the scene
//! (the humans' by city; a human ranger or druid's is Surefall Glade).
//! Enter creates (267), back is 260.
//!
//! On a server that offers Hardcore (go-eqoa-server's 0x7EB0, `net::hardcore`;
//! the server owner's of 2026-11-18) a "Hardcore" row under the stats, off until
//! chosen: left or right (the d-pad, the arrow keys, a click on the row) turns it
//! on or off. Created on, a question first: Hardcore is for good, and the
//! character's first death its last; cross creates, triangle goes back to the page.
//!
//! On a server that offers [OG] characters (the same offer's bit 2; the server
//! owner's of 2026-11-19: "lets make [OG] status a char tag like [HC]") an "[OG]"
//! row the same way, saying what [OG] gives up (the basic upgrades only: no map,
//! minimap or item links, no mouse or touch). With both rows up and down choose
//! the row left and right turn (the chosen one's value between arrows); created
//! with either on, the question says what each means.

use super::tables;
use super::{Env, Msg, create_model_dressed, frame_camera, legend, word};
use crate::pointer::{Hits, key};
use crate::pregame::Ctx;
use crate::pregame::stage::Stage;
use net::session::NewChar;
use vi::fpu::{Ee, F};
use vi::ui::{FrameParam, Window};

const TRIANGLE: i32 = 1;
const CROSS: i32 = 2;
const HARDCORE_ROW: i32 = 3;
const OG_ROW: i32 = 4;
/// A click on a row, as `point` hands it to `key` (no key of the game's).
const HARDCORE_KEY: i32 = -1003;
const OG_KEY: i32 = -1004;

/// The Hardcore row's words and the question's (ours).
pub const HARDCORE_LABEL: &str = "Hardcore";
/// The hint under the rows for the chosen one (the question says it all).
pub const HARDCORE_HINT: &str = "Death is final. Cannot be undone.";
pub const HARDCORE_ASK: &str = "Create %s as a Hardcore character? Death is final: no respawn, no resurrection. It can never be undone.";
pub const HARDCORE_YES: &str = "Yes, create a Hardcore character";
pub const HARDCORE_NO: &str = "No, go back";
/// The [OG] row's words and the question's (ours).
pub const OG_LABEL: &str = "[OG]";
pub const OG_HINT: &str = "Basics only: no map, minimap, item links, mouse or touch. Cannot be undone.";
/// The hints' right edge: the left panel's inside (it spans 1..285, its frame
/// about 20 wide).
const HINT_RIGHT: i32 = 262;

/// `text` in lines no wider than `width` by `measure`, broken at spaces (a
/// word wider than the width alone on its line).
fn wrap(text: &str, width: i32, measure: &dyn Fn(&str) -> i32) -> Vec<String> {
    if let Some(rows) = crate::language::wrap(text, width, measure) {
        return rows;
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let more = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if line.is_empty() || measure(&more) <= width {
            line = more;
        } else {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
pub const OG_ASK: &str = "Create %s as an [OG] character? The basic upgrades only: no map, minimap or item links, and no mouse or touch in the world. It can never be undone.";
pub const OG_YES: &str = "Yes, create an [OG] character";
pub const BOTH_TITLE: &str = "Hardcore [OG]";
pub const BOTH_ASK: &str = "Create %s as a Hardcore [OG] character? Death is final, and the basic upgrades only: no map, minimap or item links, no mouse or touch. It can never be undone.";
pub const BOTH_YES: &str = "Yes, Hardcore and [OG]";

/// The question for what is on: its title, words and yes, and its text's rows.
pub fn question(hardcore: bool, og: bool) -> (&'static str, &'static str, &'static str, i32) {
    match (hardcore, og) {
        (true, true) => (BOTH_TITLE, BOTH_ASK, BOTH_YES, 4),
        (false, true) => (OG_LABEL, OG_ASK, OG_YES, 4),
        _ => (HARDCORE_LABEL, HARDCORE_ASK, HARDCORE_YES, 3),
    }
}

pub struct ReviewPage {
    /// the Hardcore row on (a server that offered it)
    pub hardcore: bool,
    /// the [OG] row on (a server that offered it)
    pub og: bool,
    /// with both rows up, the [OG] row is the one left and right turn
    pub og_row: bool,
    /// the question up over the page (Create with Hardcore on)
    pub asking: bool,
    window: Window,
    /// counts down to the model's next flourish (`m_idle`)
    idle: i64,
    /// the clock at the last frame, -1 before the first (`m_time`)
    time: i64,
    hits: Hits,
}

impl Default for ReviewPage {
    fn default() -> Self {
        ReviewPage { hardcore: false, og: false, og_row: false, asking: false, window: Window::default(), idle: -1, time: -1, hits: Hits::default() }
    }
}

/// The starting city's word (`sHomes`; a human ranger or druid of the west
/// starts in Surefall Glade, 602), or None for a race and city not in the
/// table. A server's race starts in its `like` race's city (a human's by its
/// own city), as the server puts it there.
pub fn home_word(form: &NewChar) -> Option<i32> {
    let (race, city) = tables::server_race(form.race).map_or((form.race, form.city), |r| (r.like, if r.like == 0 { r.city } else { 0 }));
    let h = tables::HOMES.iter().find(|h| h.0 == race && h.1 == city)?;
    // the game's own rule names every human ranger and druid, all of them western
    // there; one of the east (every class open to every race) starts in Freeport
    Some(if h.0 == 0 && h.1 == 2 && (form.class == 1 || form.class == 7) { 602 } else { h.2 })
}

/// The stats the review shows: each the form's points, the race's and the
/// class's bonuses, over 60.
pub fn shown_stats(form: &NewChar) -> [i32; 7] {
    let (race, class) = (tables::bonus(form.race), tables::class_bonus(form.class));
    std::array::from_fn(|i| form.stats[i] + race[i] + class[i] + 60)
}

impl ReviewPage {
    /// `Reset`.
    pub fn reset(&mut self, env: &mut Env) {
        self.hardcore = false;
        self.og = false;
        self.og_row = false;
        self.asking = false;
        self.idle = 0;
        self.time = 0;
        env.release();
    }

    /// `OnKeyDown`: Enter creates (267), back is 260; on a server that offers
    /// Hardcore or [OG] left and right turn the row (up and down choose it, with
    /// both), and Create with either on asks first.
    pub fn key(&mut self, k: i32, env: &mut Env, sounds: &mut Vec<i32>) -> Option<Msg> {
        let (hc_offered, og_offered) = (super::hardcore_offered(), super::og_offered());
        if !hc_offered {
            self.hardcore = false;
        }
        if !og_offered {
            self.og = false;
        }
        // the row left and right turn: [OG]'s alone, Hardcore's alone, or the chosen one
        self.og_row = og_offered && (!hc_offered || self.og_row);
        let offered = hc_offered || og_offered;
        if self.asking {
            match k {
                13 | key::CROSS => {
                    self.asking = false;
                    sounds.push(13);
                    env.release();
                    return Some(Msg::Create);
                }
                27 | key::TRIANGLE => {
                    self.asking = false;
                    sounds.push(8);
                }
                _ => {}
            }
            return None;
        }
        match k {
            17 | 18 | key::LEFT | key::RIGHT if offered => {
                if self.og_row {
                    self.og = !self.og;
                } else {
                    self.hardcore = !self.hardcore;
                }
                sounds.push(11);
                None
            }
            19 | 20 | key::UP | key::DOWN if hc_offered && og_offered => {
                self.og_row = !self.og_row;
                sounds.push(11);
                None
            }
            // a click on a row: that row, turned
            OG_KEY if og_offered => {
                self.og_row = true;
                self.og = !self.og;
                sounds.push(11);
                None
            }
            HARDCORE_KEY if hc_offered => {
                self.og_row = false;
                self.hardcore = !self.hardcore;
                sounds.push(11);
                None
            }
            13 | key::CROSS if self.hardcore || self.og => {
                self.asking = true;
                sounds.push(13);
                None
            }
            13 | key::CROSS => {
                sounds.push(13);
                env.release();
                Some(Msg::Create)
            }
            27 | key::TRIANGLE => {
                sounds.push(8);
                env.release();
                Some(Msg::Back)
            }
            _ => None,
        }
    }

    /// `OnDrawSelf`.
    pub fn draw(&mut self, cx: &mut Ctx, env: &mut Env, stage: Option<&mut Stage>, form: &NewChar) {
        let vui = cx.vui;
        let now = cx.now;
        let white = [1.0, 1.0, 1.0, 1.0];
        let black = [0.0, 0.0, 0.0, 1.0];
        self.hits.clear();
        {
            let r = &mut *cx.r;
            let (c2, c3) = (vui.entry(36).uv1, vui.entry(39).uv1);
            let size = [284, 377];
            let tl = [1, 37];
            let at = [c2[0] + 1, c2[1] + 37];
            vui.blit_rect(r, 32, [-1, -1], [642, 450], 0, 1.0);
            let gem = vui.entry(59).uv1;
            let (x, y) = (285, 37);
            vui.blit_ex(r, 59, [x, y], 0, 1.0, 0);
            vui.blit_ex(r, 59, [x + gem[0], y], 0, 1.0, 1);
            vui.blit_ex(r, 59, [x + gem[0], y + gem[1]], 0, 1.0, 3);
            vui.blit_ex(r, 59, [x, y + gem[1]], 0, 1.0, 2);
            vui.blit_horz(r, [x, 405], 60, 62, 0, 1.0, 0);
            let fp = FrameParam { tl: (44, 0), top: (45, 0), tr: (46, 0), right: (52, 0), br: (50, 0), bottom: (49, 0), bl: (48, 0), left: (47, 0) };
            let inner = [size[0] - c2[0] - c3[0], size[1] - c2[1] - c3[1]];
            vui.blit_fill_frame(r, at, inner, &fp, 35, 0, 1.0, true);
            let frame = FrameParam { tl: (36, 0), top: (37, 0), tr: (36, 1), right: (42, 1), br: (39, 1), bottom: (40, 0), bl: (39, 0), left: (42, 0) };
            let studs = FrameParam { tl: (0, 0), top: (38, 0), tr: (0, 0), right: (43, 1), br: (0, 0), bottom: (41, 0), bl: (0, 0), left: (43, 0) };
            vui.blit_studded_frame(r, tl, size, &frame, &studs, 2, 3, 0, 1.0, true);
            vui.blit_studded_frame(r, [tl[0] + 346, tl[1]], size, &frame, &studs, 2, 3, 0, 1.0, true);
            let title = word(vui, 261);
            let w = r.string_width(&title) + 64;
            vui.blit_bar(r, &title, white, [(640 - w) / 2, 8], 33, 34, w, 0, 1.0, 0, true);
            let [tri, cross] = legend(vui, r, 217, 218);
            self.hits.push(tri, TRIANGLE);
            self.hits.push(cross, CROSS);
            // the name, race, class and stats, in the font's black
            let mut tp = [60, 96];
            lang::plain(|| r.draw_string(tp, black, &vi::ui::wide(&form.name)));
            tp[1] += 19;
            r.draw_string(tp, black, &tables::race_name(vui, form.race));
            tp[1] += 19;
            r.draw_string(tp, black, &tables::class_name(vui, form.class));
            tp[1] += 38;
            for (i, v) in shown_stats(form).iter().enumerate() {
                r.draw_string(tp, black, &word(vui, 248 + i as i32));
                r.draw_string([tp[0] + 140, tp[1]], black, &vi::ui::wide(&v.to_string()));
                tp[1] += 19;
            }
            // the Hardcore row and the [OG] row, on a server that offers them:
            // "< On >" on the row left and right turn, then one short hint for
            // that row, wrapped to the panel (a row's own two lines ran past
            // the panel's right edge and into its bottom frame with both up)
            let (hc_offered, og_offered) = (super::hardcore_offered(), super::og_offered());
            let both = hc_offered && og_offered;
            let red = [0.6, 0.0, 0.0, 1.0];
            let grey = [0.25, 0.25, 0.25, 1.0];
            let mut at = [tp[0], tp[1] + 4];
            let mut rows: Vec<(&str, bool, bool, &str, i32)> = Vec::new();
            if hc_offered {
                rows.push((HARDCORE_LABEL, self.hardcore, !self.og_row || !both, HARDCORE_HINT, HARDCORE_ROW));
            }
            if og_offered {
                rows.push((OG_LABEL, self.og, self.og_row || !both, OG_HINT, OG_ROW));
            }
            let mut hint = None;
            for (label, on, chosen, h, id) in rows {
                r.draw_string(at, black, &vi::ui::wide(label));
                let v = match (on, chosen) {
                    (true, true) => "< On >",
                    (false, true) => "< Off >",
                    (true, false) => "  On",
                    (false, false) => "  Off",
                };
                r.draw_string([at[0] + 140, at[1]], if on { red } else { black }, &vi::ui::wide(v));
                self.hits.push([at[0] - 4, at[1] - 2, at[0] + 220, at[1] + 18], id);
                if chosen {
                    hint = Some(h);
                }
                at[1] += 19;
            }
            if let Some(h) = hint {
                at[1] += 3;
                for line in wrap(h, HINT_RIGHT - at[0], &|t| r.string_width(&vi::ui::wide(t))).iter().take(3) {
                    lang::plain(|| r.draw_string(at, grey, &vi::ui::wide(line)));
                    at[1] += 16;
                }
            }
        }
        // the model, its flourish, the camera, the scene
        if let Some(stage) = stage {
            if env.figure.is_none() {
                let c = &stage.cam.walk.committed;
                let (at, hpr) = (c.position.to_array(), c.angles.to_array());
                let look = [form.face, form.hair_style, form.hair_length, form.hair_color];
                // a server's race in the body and look its options chose (`raceopts`)
                let (model, race_look) = tables::chosen(form);
                env.figure = create_model_dressed(cx, model, look, race_look.as_ref(), at, hpr);
            }
            if self.time == -1 {
                self.time = now;
            }
            self.idle -= now - self.time;
            if let Some(f) = env.figure.as_mut() {
                f.anims.time = now;
                if self.idle <= 0 || self.idle > 10000 {
                    f.set_action(15);
                    self.idle = 10000;
                } else {
                    f.set_action(0);
                }
            }
            let framing = env.race_camera(tables::like(form.race)).map_or(super::DEFAULT_FRAMING, |c| c.review);
            let framing = super::body_framing(&cx.res.lib, framing, tables::chosen(form).0, tables::model_of(tables::like(form.race), form.sex));
            frame_camera(stage, framing);
            stage.cam.orbit_right(F::<Ee>::new(0.3));
            stage.process(now);
            // the arena's particles: its braziers' flames
            stage.particles_frame(&cx.res.lib, now);
            if let (Some(f), Some(g)) = (env.figure.as_mut(), cx.gpu.as_ref()) {
                f.pose(g, now);
                cx.r.mark_split();
                env.show3d = true;
            }
        }
        self.time = now;
        // the starting city, over the scene
        let r = &mut *cx.r;
        let mut label = word(vui, 406);
        label.extend(vi::ui::wide(": "));
        vui.draw_centered_string_ex(r, &label, 490, 350, white, 0, true);
        // a server's race with a home of its own in a server's world starts
        // there (`serverworlds`), else in its `like` race's city
        let home = crate::serverworlds::home_of(form.race).map(|n| vi::ui::wide(&n)).or_else(|| home_word(form).map(|w| word(vui, w)));
        if let Some(h) = home {
            let y = r.point_size() + 345;
            vui.draw_centered_string_ex(r, &h, 490, y, white, 0, true);
        }
        // the question, over everything (Create with Hardcore or [OG] on)
        if self.asking {
            let (title, ask, yes_word, rows) = question(self.hardcore, self.og);
            self.window.init(vui, r, [320, 224], 420, rows + 4, 0);
            self.window.set_title(Some(&vi::ui::wide(title)));
            self.window.open(false);
            self.window.draw(vui, r);
            let w = self.window.size[0];
            // (the question in the language first, then the name in it)
            let ask = lang::text(ask).replacen("%s", &form.name, 1);
            self.window.text_box(vui, r, &vi::ui::wide(&ask), 30, 1, w - 60, rows, vi::ui::UI_COLORS[0], 0);
            let mut yes = vi::ui::wide("|x");
            yes.extend(vi::ui::wide(yes_word));
            let mut no = vi::ui::wide("|t");
            no.extend(vi::ui::wide(HARDCORE_NO));
            self.window.text_box(vui, r, &yes, 30, rows + 2, w - 60, 1, vi::ui::UI_COLORS[0], 0);
            self.window.text_box(vui, r, &no, 30, rows + 3, w - 60, 1, vi::ui::UI_COLORS[0], 0);
            self.hits.clear();
            self.hits.push(crate::pointer::rows_rect(&self.window, vui, r, 30, rows + 2, w - 60, 1), CROSS);
            self.hits.push(crate::pointer::rows_rect(&self.window, vui, r, 30, rows + 3, w - 60, 1), TRIANGLE);
        } else {
            self.window.close(true);
        }
    }

    /// A pointer: the legend's glyphs.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        self.hits.at(p).map_or(Vec::new(), |id| self.point_key(id))
    }

    /// The keys a hit's id presses.
    fn point_key(&self, id: i32) -> Vec<i32> {
        match id {
            TRIANGLE => vec![key::TRIANGLE],
            CROSS => vec![key::CROSS],
            HARDCORE_ROW => vec![HARDCORE_KEY],
            OG_ROW => vec![OG_KEY],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_review_shows_the_stats_and_the_home() {
        let form = NewChar { race: 6, class: 8, sex: 0, city: 0, stats: [5, 0, 0, 0, 10, 5, 0], ..super::super::blank_form() };
        // barbarian 15 10 0 5 0 5 0, shaman -10 10 0 -5 15 -10 0
        assert_eq!(shown_stats(&form), [70, 80, 60, 60, 85, 60, 60]);
        assert_eq!(home_word(&form), Some(364), "Halas");
        let ranger = NewChar { race: 0, city: 2, class: 1, ..super::super::blank_form() };
        assert_eq!(home_word(&ranger), Some(602), "a human ranger: Surefall Glade");
        let warrior = NewChar { class: 0, ..ranger.clone() };
        assert_eq!(home_word(&warrior), Some(357), "the control: Qeynos");
        let east = NewChar { city: 1, ..warrior };
        assert_eq!(home_word(&east), Some(358), "Freeport");
        assert_eq!(home_word(&NewChar { race: 0, city: 0, ..super::super::blank_form() }), None, "a human of no city");
        // every class open: a ranger of the east starts in Freeport, not Surefall
        let east_ranger = NewChar { race: 0, city: 1, class: 1, ..super::super::blank_form() };
        assert_eq!(home_word(&east_ranger), Some(358));
    }

    /// A server's race starts in its `like` race's city (a human's by its own
    /// city), with its own bonuses and name; the control: no offer, no city.
    #[test]
    fn a_servers_race_is_reviewed_as_its_like_races_city() {
        tables::set_offer(Some(&tables::tests::servers_offer(true)));
        let giant = NewChar { race: 11, class: 13, stats: [0, 0, 0, 0, 0, 5, 0], ..super::super::blank_form() };
        assert_eq!(home_word(&giant), Some(1187), "Oggok");
        // hill giant 25 20 -5 -5 0 0 0, wizard 0 -5 0 10 -10 15 -10
        assert_eq!(shown_stats(&giant), [85, 75, 55, 65, 50, 80, 50]);
        assert_eq!(home_word(&NewChar { race: 12, class: 1, ..super::super::blank_form() }), Some(602), "a kerran ranger: Surefall Glade");
        assert_eq!(home_word(&NewChar { race: 12, class: 0, ..super::super::blank_form() }), Some(357), "a kerran warrior: Qeynos");
        assert_eq!(home_word(&NewChar { race: 10, class: 1, ..super::super::blank_form() }), Some(358), "a froglok ranger: Freeport");
        assert_eq!(home_word(&NewChar { race: 13, class: 0, ..super::super::blank_form() }), Some(360), "a goblin: Neriak");
        tables::set_offer(None);
        assert_eq!(home_word(&giant), None, "the control: no such race");
    }

    #[test]
    fn enter_creates_and_back_goes_back() {
        let mut p = ReviewPage::default();
        let mut env = Env::default();
        let mut s = Vec::new();
        assert_eq!(p.key(key::CROSS, &mut env, &mut s), Some(Msg::Create));
        assert_eq!(p.key(27, &mut env, &mut s), Some(Msg::Back));
        assert_eq!(s, vec![13, 8]);
        assert_eq!(p.key(key::UP, &mut env, &mut s), None, "the control: nothing else");
    }

    /// Hardcore on a server that offers it: left/right turn the row, Create asks
    /// first (cross creates, triangle stays); a reset turns it off. The control:
    /// no offer, no row, Enter creates at once.
    #[test]
    fn hardcore_is_turned_and_asked() {
        let mut p = ReviewPage::default();
        let mut env = Env::default();
        let mut s = Vec::new();
        super::super::set_hardcore_offered(false);
        assert_eq!(p.key(key::RIGHT, &mut env, &mut s), None);
        assert!(!p.hardcore, "the control: no offer, no row");
        assert_eq!(p.key(key::CROSS, &mut env, &mut s), Some(Msg::Create), "the control: created at once");
        super::super::set_hardcore_offered(true);
        assert_eq!(p.key(key::RIGHT, &mut env, &mut s), None);
        assert!(p.hardcore);
        assert_eq!(p.key(key::CROSS, &mut env, &mut s), None, "asked first");
        assert!(p.asking);
        assert_eq!(p.key(key::TRIANGLE, &mut env, &mut s), None, "no: back to the page");
        assert!(!p.asking && p.hardcore);
        assert_eq!(p.key(13, &mut env, &mut s), None);
        assert_eq!(p.key(13, &mut env, &mut s), Some(Msg::Create), "yes: created");
        assert_eq!(p.key(17, &mut env, &mut s), None);
        assert!(!p.hardcore, "left turns it off again");
        assert_eq!(p.key(key::CROSS, &mut env, &mut s), Some(Msg::Create), "off: no question");
        p.hardcore = true;
        p.reset(&mut env);
        assert!(!p.hardcore && !p.asking, "a reset: off");
        super::super::set_hardcore_offered(false);
    }

    /// [OG] on a server that offers it (the offer's bit 2): alone, left/right turn
    /// its row and Create asks first, its question saying what [OG] gives up; with
    /// Hardcore too, up/down choose the row left/right turn, a click turns the row
    /// clicked, and the question names both. The controls: not offered, no row and
    /// it is turned off; a reset turns it off.
    #[test]
    fn og_is_turned_and_asked() {
        let mut p = ReviewPage::default();
        let mut env = Env::default();
        let mut s = Vec::new();
        super::super::set_hardcore_offered(false);
        super::super::set_og_offered(false);
        p.og = true;
        assert_eq!(p.key(key::RIGHT, &mut env, &mut s), None);
        assert!(!p.og, "the control: not offered, off");
        super::super::set_og_offered(true);
        assert_eq!(p.key(key::RIGHT, &mut env, &mut s), None);
        assert!(p.og && !p.hardcore, "[OG] alone: right turns it");
        assert_eq!(p.key(key::CROSS, &mut env, &mut s), None, "asked first");
        assert!(p.asking);
        assert_eq!(question(p.hardcore, p.og).0, OG_LABEL);
        assert_eq!(p.key(key::CROSS, &mut env, &mut s), Some(Msg::Create), "yes: created");
        // both offered: right turns Hardcore's row, down chooses [OG]'s
        p.reset(&mut env);
        super::super::set_hardcore_offered(true);
        assert_eq!(p.key(key::RIGHT, &mut env, &mut s), None);
        assert!(p.hardcore && !p.og, "Hardcore's row first");
        assert_eq!(p.key(key::DOWN, &mut env, &mut s), None);
        assert_eq!(p.key(18, &mut env, &mut s), None);
        assert!(p.hardcore && p.og && p.og_row, "down, then right: [OG] on");
        assert_eq!(p.key(19, &mut env, &mut s), None);
        assert_eq!(p.key(key::LEFT, &mut env, &mut s), None);
        assert!(!p.hardcore && p.og, "up, then left: Hardcore off");
        // a click on a row turns that row
        assert_eq!(p.point_key(OG_ROW), vec![OG_KEY]);
        assert_eq!(p.key(OG_KEY, &mut env, &mut s), None);
        assert!(!p.og && p.og_row);
        assert_eq!(p.key(HARDCORE_KEY, &mut env, &mut s), None);
        assert_eq!(p.key(OG_KEY, &mut env, &mut s), None);
        assert!(p.hardcore && p.og);
        assert_eq!(p.key(13, &mut env, &mut s), None);
        assert!(p.asking);
        assert_eq!(question(p.hardcore, p.og).0, BOTH_TITLE);
        assert_eq!(p.key(27, &mut env, &mut s), None, "no: back to the page");
        assert!(!p.asking && p.hardcore && p.og);
        p.reset(&mut env);
        assert!(!p.og && !p.og_row && !p.hardcore, "a reset: off");
        // the words say what [OG] gives up; Hardcore's alone are as before
        for (_, ask, _, _) in [question(false, true), question(true, true)] {
            assert!(ask.contains("no map, minimap or item links") && ask.contains("no mouse or touch"), "{ask}");
        }
        assert_eq!(question(true, false), (HARDCORE_LABEL, HARDCORE_ASK, HARDCORE_YES, 3), "the control: Hardcore's question");
        assert!(OG_HINT.contains("no map, minimap, item links, mouse or touch"));
        super::super::set_hardcore_offered(false);
        super::super::set_og_offered(false);
    }

    /// Both rows drawn under the stats, above the legend's bar: a click on each
    /// turns its own row, and the legend's glyphs are still found under them.
    #[test]
    fn both_rows_are_drawn_above_the_legend() {
        let mut p = ReviewPage::default();
        let v = super::super::tests_vui();
        let mut r = crate::pointer::testing::NullRaster;
        let res = crate::pregame::res::Res::new();
        let mut shared = crate::pregame::Shared::default();
        let (mut cues, mut music) = (Vec::new(), Vec::new());
        let mut cx = Ctx { now: 0, game_frame: true, vui: &v, r: &mut r, res: &res, shared: &mut shared, cues: &mut cues, music: &mut music, gpu: None };
        let mut env = Env::default();
        let form = NewChar { race: 1, class: 13, ..super::super::blank_form() };
        super::super::set_hardcore_offered(true);
        super::super::set_og_offered(true);
        p.draw(&mut cx, &mut env, None, &form);
        let rows: Vec<(i32, Vec<i32>)> = (300..420).step_by(2).map(|y| (y, p.point([100.0, y as f32]))).filter(|(_, k)| !k.is_empty() && k[0] < 0).collect();
        let hc = rows.iter().find(|(_, k)| k == &vec![HARDCORE_KEY]).map(|r| r.0);
        let og = rows.iter().find(|(_, k)| k == &vec![OG_KEY]).map(|r| r.0);
        assert!(matches!((hc, og), (Some(a), Some(b)) if a < b && b < 400), "rows at {hc:?} and {og:?}");
        let found: Vec<i32> = (40..400).step_by(2).flat_map(|x| p.point([x as f32, 420.0])).collect();
        assert!(found.contains(&key::TRIANGLE) && found.contains(&key::CROSS), "the legend under them");
        super::super::set_hardcore_offered(false);
        super::super::set_og_offered(false);
        p.draw(&mut cx, &mut env, None, &form);
        assert!((300..420).step_by(2).all(|y| p.point([100.0, y as f32]).iter().all(|k| *k >= 0)), "the control: no rows");
    }

    /// The hints wrap at spaces to the width (8 a letter here); a word wider
    /// than the width stands alone. The control: a short text is one line.
    #[test]
    fn a_hint_wraps_to_the_panel() {
        let m = |t: &str| t.len() as i32 * 8;
        assert_eq!(wrap("Death is final. Cannot be undone.", 140, &m), vec!["Death is final.", "Cannot be undone."]);
        assert_eq!(wrap("a verylongwordindeed b", 40, &m), vec!["a", "verylongwordindeed", "b"]);
        assert_eq!(wrap("Short.", 400, &m), vec!["Short."]);
        for l in wrap(OG_HINT, HINT_RIGHT - 60, &m) {
            assert!(m(&l) <= HINT_RIGHT - 60 || !l.contains(' '), "{l:?} past the panel");
        }
    }

    #[test]
    fn a_pointer_presses_the_legend() {
        let mut p = ReviewPage::default();
        let v = super::super::tests_vui();
        let mut r = crate::pointer::testing::NullRaster;
        let res = crate::pregame::res::Res::new();
        let mut shared = crate::pregame::Shared::default();
        let (mut cues, mut music) = (Vec::new(), Vec::new());
        let mut cx = Ctx { now: 0, game_frame: true, vui: &v, r: &mut r, res: &res, shared: &mut shared, cues: &mut cues, music: &mut music, gpu: None };
        let mut env = Env::default();
        let form = NewChar { race: 1, class: 13, ..super::super::blank_form() };
        p.draw(&mut cx, &mut env, None, &form);
        // the legend's two glyphs, on the bar at (50, 408)
        let found: Vec<i32> = (40..400).step_by(2).flat_map(|x| p.point([x as f32, 420.0])).collect();
        assert!(found.contains(&key::TRIANGLE) && found.contains(&key::CROSS));
        p.hits.clear();
        assert!((40..400).step_by(2).all(|x| p.point([x as f32, 420.0]).is_empty()), "the control");
    }
}
