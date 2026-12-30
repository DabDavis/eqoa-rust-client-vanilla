//! `VIWndCharacterSelect` (CLIENT `viwndcharacterselect.cpp`): eight slots
//! and Delete Character (more slots, eight in view, on a server that keeps
//! more characters: `slot_count`, the list scrolled by the d-pad, the wheel,
//! a finger's drag and the mouse on its scroll bar); the highlighted character stands in its race's set
//! of the arena (`ShowCharacter`), the camera turning round it
//! (`ApplyCamera`), with a flourish every five seconds; Enter plays it (with
//! Frontiers, first the Options box: Enter Game World or Customize
//! Character), creates one in an empty slot, or deletes one after the delete
//! slot, asked first (`VIWndMBox`). Exit goes back to the server list.
//! Customise is `cust.rs`, a child of this window as in the game.
//!
//! The client's own (Heirloom ticket 3622, `charorder`): the highlighted
//! character moved a place up or down the list, and kept so, by Shift+Up and
//! Shift+Down, L1 and R1, the arrows at the right end of its bar, or the
//! legend's own glyphs (L1 and R1 on the Controller interface, Shift and the
//! arrows on the PC's); `Req::Move`, the client's alone.

use super::cust::Cust;
use super::races::{get_class, get_race};
use super::{CharRecord, Req, UiCx};
use crate::dialog::{BoxAnswer, Key as BoxKey, MBox};
use crate::pointer::{Hits, key};
use crate::pregame::figure::Figure;
use crate::pregame::stage::{Stage, VIEWPORT};
use crate::pregame::{Music, Scene};
use vi::fpu::{Ee, F};
use vi::ui::{FrameParam, UI_COLORS, Window, wide};

/// The view's studded frame (`OnDrawSelf`, at 347): its top and height,
/// which the list's panel and rails at its left span too; the race page
/// (`create/race.rs`) is laid out the same.
pub const PANEL: [i32; 2] = [37, 377];

/// `OnDrawSelf`'s dark plate over the view when no character is highlighted
/// (an empty slot, Delete Character): atlas 91 tiled over the viewport the
/// figure is drawn in (`stage::VIEWPORT`, inclusive: 263 by 349). The game
/// blits it the viewport's width at (320, 47), 38 to the left of the
/// viewport: it covered the list's right end and the view frame's left post
/// and left the view's last 36 columns showing the arena, or with no figure
/// the backdrop (F3 20261023-142644, Bird's; the PS2's own picture, put here
/// where its size says it belongs).
pub const PLATE: ([i32; 2], [i32; 2]) = ([VIEWPORT[0], VIEWPORT[1]], [VIEWPORT[2] - VIEWPORT[0] + 1, VIEWPORT[3] - VIEWPORT[1] + 1]);

/// The lines under the character shown (`OnDrawSelf`'s "Level N" and its class,
/// words 503 and the class's): on a server that sends more of each character
/// (`net::selectinfo`, the server owner's of 2026-11-12: "let it be Level 1 / 0
/// CMs / Ratman / Alchemist") its mastery points and its own race's name between
/// them, the server's name for a race of its own, else `race_name`'s (the game's
/// words; a race creation was told of, its own).
pub fn info_lines(c: &CharRecord, word: &dyn Fn(i32) -> Vec<u16>, race_name: &dyn Fn(i32) -> Vec<u16>) -> Vec<Vec<u16>> {
    let mut level = word(503);
    level.extend(wide(&format!(" {}", c.level as u32)));
    let mut out = vec![level];
    if let Some(info) = &c.info {
        out.push(wide(&lang::fill(if info.cms == 1 { "{} CM" } else { "{} CMs" }, &[&info.cms.to_string()])));
        out.push(if info.race_name.is_empty() { race_name(info.race as i32) } else { wide(&info.race_name) });
    }
    // a class the game does not have, by the server's word for this name (`classlabel`)
    out.push(crate::classlabel::long(&c.name).map_or_else(|| word(get_class(c.class).name), |s| wide(&s)));
    // Hardcore (`net::hardcore`): its mark under them, a fallen one's death
    match &c.hc {
        // (its level and masteries then only where the lines above lack them)
        Some(h) if h.fall.is_some() => out.extend(fallen_lines(h, c.info.is_none()).iter().map(|l| wide(l))),
        Some(h) if h.hardcore => out.push(wide(HARDCORE_LINE)),
        _ => {}
    }
    // an [OG] character's mark (`net::hardcore`, its flag 8)
    if c.hc.as_ref().is_some_and(|h| h.og) {
        out.push(wide(OG_LINE));
    }
    out
}

/// A Hardcore character's line at select.
pub const HARDCORE_LINE: &str = "Hardcore";
/// An [OG] character's line at select.
pub const OG_LINE: &str = "[OG]";
/// What Enter on a fallen character says (ours).
pub const FALLEN_REFUSAL: &str = "This Hardcore character has fallen and cannot enter the world.";

/// A fallen character's lines under the game's: when (UTC), with `counts` its
/// level and masteries then, by what and where, each line left out that has
/// nothing.
pub fn fallen_lines(h: &net::hardcore::Char, counts: bool) -> Vec<String> {
    let Some(f) = &h.fall else { return Vec::new() };
    let mut out = vec![format!("Fallen {}", net::hardcore::stamp(f.at))];
    if counts {
        out.push(format!("At level {}, {} CM{}", f.level, f.cms, if f.cms == 1 { "" } else { "s" }));
    }
    if !f.killer.is_empty() {
        out.push(format!("Slain by {}", f.killer));
    }
    if !f.place.is_empty() {
        out.push(lang::fill("In {}", &[&f.place]));
    }
    out
}

/// `GetFrameRate()` (name the decomp's guess): the level cap, 60 with
/// Frontiers' expansion bit, else 50. A character at it stands in the
/// capped hall (`ShowCharacter`).
pub fn level_cap(expansion: u32) -> i32 {
    if expansion & 2 != 0 { 60 } else { 50 }
}

/// `ShowCharacter`'s place: the race's select place, or at the level cap a
/// hall of the human row, the right one for the races and classes of the
/// dark (dark elf, troll, ogre; shadowknight, rogue, necromancer).
pub fn select_place(race: i32, class: i32, level: i32, expansion: u32) -> [f32; 3] {
    if level >= level_cap(expansion) {
        let x = if matches!(race, 2 | 5 | 9) || matches!(class, 3 | 6 | 11) { 13.0 } else { -13.0 };
        [x, 0.0, -26.0]
    } else {
        let rd = get_race(race);
        [rd.select[0], 0.0, rd.select[1]]
    }
}

/// `ApplyCamera` / `UpdateCamera`'s framing: target height, look-at height
/// above it, the default orbit pitch and distance; with no race camera
/// `ApplyCamera`'s own numbers.
pub fn framing(rc: Option<crate::camstyle::RaceCamera>, review: bool) -> [f32; 4] {
    match rc {
        Some(c) if review => c.review,
        Some(c) => c.cust,
        None => [1.1, 1.7, 0.698_131_74, 0.75],
    }
}

/// `VICSprite::SetAttackAction(slot)`'s action for the items' attack
/// types: the two-handed kinds (2, 4, 6) in the first slot decide whatever
/// the slot; None where the game returns -1.
pub fn attack_action(attack: [u8; 3], slot: usize) -> Option<i32> {
    if slot >= 2 {
        return None;
    }
    let first = (slot == 0) as i32;
    match attack[0] {
        2 => Some(26),
        4 => Some(42),
        6 => Some(29),
        _ => match attack[slot] {
            11 => Some(if first == 1 { 23 } else { 22 }),
            1 => Some(if first == 1 { 25 } else { 24 }),
            3 => Some(if first == 1 { 41 } else { 40 }),
            5 => Some(if first == 1 { 28 } else { 27 }),
            7 => Some(31),
            9 => Some(33),
            8 => Some(if first == 1 { 35 } else { 32 }),
            10 => Some(36),
            _ => None,
        },
    }
}

/// The look `ShowCharacter` dresses a record in (`helm`: the sixth slot
/// worn, as select shows it; customise leaves it off).
pub fn look_of(c: &CharRecord, helm: bool) -> vi::cust::Look {
    let mut armor = c.armor;
    if !helm {
        armor[5] = 0;
    }
    vi::cust::Look {
        armor,
        armor_tint: c.tints,
        hair: [c.hair_color as u8, c.hair_length as u8, c.hair_style as u8],
        face: c.face as u8,
        robe: if c.robe == -1 { -1 } else { c.robe as i8 },
        robe_tint: c.robe_tint,
        // the live game's record's colours (`ShowCharacter`'s SetArmorSlot
        // and SetRobe take them), when the server sent its look
        armor_color: c.colors.map(|l| l.armor),
        robe_color: c.colors.map(|l| l.robe),
        // the held items' (`aura`)
        item_color: c.colors.map(|l| l.items),
        // go-eqoa-server's trims
        trim_color: c.colors.map(|l| l.trim),
    }
}

/// What of a record `ShowCharacter` makes its figure of: who it is (the server's
/// race look goes by the name), its body, its place (race, class, level), its
/// look and its items. The cape is put on every frame.
fn shown_as(c: &CharRecord) -> (i64, &str, u32, [i32; 3], vi::cust::Look, [u32; 3], [u8; 3]) {
    (c.server_id, c.name.as_str(), c.model, [c.race, c.class, c.level], look_of(c, true), c.weapons, c.attack)
}

/// Whether a figure made of `old` (the record at the selection) is made again
/// when the list puts `new` there: another character, or the same drawn
/// otherwise (`shown_as`: the live look's list after the disc's).
pub fn refigure(old: Option<&CharRecord>, new: Option<&CharRecord>) -> bool {
    old.map(shown_as) != new.map(shown_as)
}

/// Whether a character swings what is in its hand `i` (0 or 1) at select.
fn armed(c: &CharRecord, i: usize) -> bool {
    c.weapons[i] != 0 && c.attack[i] != 0
}

/// The hand a character swings again with every flourish (`m_attackSlot`): the
/// last armed one, -1 with none.
fn attack_slot(c: &CharRecord) -> i32 {
    (0..2).rev().find(|&i| armed(c, i)).map_or(-1, |i| i as i32)
}

/// The child that has the keys over the list.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Child {
    MBox,
    Cust,
}

/// How long the figure waits for the live game's list, in ms.
const LOOK_WAIT: i64 = 1500;

#[derive(Default)]
pub struct CharSelect {
    pub sel: i32,
    /// `m_showTime`: when the flourish is due
    show_time: i64,
    /// the character shown is drawn otherwise now (`list_replaced`, `relook`):
    /// dressed again where it stands at the next frame, its animation going on
    redress: bool,
    /// the session's first list came in the disc's look and the live one is to
    /// follow (`wait_for_look`): the figure is not made before it, or it showed
    /// its armour plain for a second (Slagbreath petition 8362)
    look_wait: bool,
    /// when that wait is given up (0: not yet started)
    look_until: i64,
    deleting: bool,
    busy: bool,
    /// `m_p5EC`: a character being made is in the list
    making: bool,
    choosing: bool,
    choice: i32,
    last_race: i32,
    attack_slot: i32,
    /// the busy and Options box
    window: Window,
    mbox: MBox,
    child: Option<Child>,
    pub cust: Cust,
    /// `m_actor`: the character shown, and its slot
    figure: Option<Figure>,
    /// whether the 3D was drawn this frame
    shown: bool,
    /// "..." after a pending line (`sDots`, `sTicks`)
    dots: i32,
    ticks: i32,
    hits: Hits,
    /// the characters the server lists and lets this account make
    /// (`Session::char_slots`): CLIENT's eight or fewer is the game's list
    pub cap: i32,
    /// the first slot in view, of a list longer than `ROWS`
    top: i32,
    /// a finger's drag not yet a whole row, in frame pixels
    drag: f32,
    /// the wheel's turn not yet a whole row, in lines (a trackpad's
    /// fractions of a notch add up)
    wheel: f32,
    /// the scroll bar as last drawn (a list longer than `ROWS`)
    bar: Option<Bar>,
    /// the bar's thumb held by the mouse: how far under the thumb's top it
    /// was taken, in frame pixels
    grab: Option<f32>,
}

/// The scroll bar at the list's right as `draw` laid it out: the bar
/// (`BlitVertBar` 81/82/83) from `y` down `h`, its caps the arrows, and the
/// thumb (84) `thumb` high at the first slot in view.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bar {
    y: i32,
    h: i32,
    up: i32,
    down: i32,
    thumb: i32,
    /// the thumb's top
    at: i32,
}

impl Bar {
    /// The thumb's top for the first slot in view `top` of `max` (the
    /// travel `draw` gives it).
    fn thumb_at(y: i32, h: i32, thumb: i32, top: i32, max: i32) -> i32 {
        let t = top as f32 / max.max(1) as f32;
        y + (t * (h - thumb) as f32) as i32
    }
}

/// The bar's place across, for the pointer: the bar is 13 wide from x 337
/// and the thumb 14 from 336; a pixel or two more either side.
const BAR_X: [i32; 2] = [334, 353];
/// A size off the disc's atlas, or the Frontiers SUPPORT's when the atlas
/// has none (the pointer tests' empty one).
fn size_or(v: i32, disc: i32) -> i32 {
    if v > 0 { v } else { disc }
}

/// The slots in view at once: CLIENT's eight, 30 apart.
pub const ROWS: i32 = 8;

/// The list's slots: CLIENT's eight where the server keeps eight or fewer
/// (`cap`), else every character and one empty slot to make another while
/// under `cap`, never fewer than eight (the game's look up to eight).
pub fn slot_count(count: i32, cap: i32) -> i32 {
    let n = if cap <= ROWS { ROWS } else { cap.min(ROWS.max(count + 1)) };
    n.max(count)
}

/// A slot's place on the screen, for the pointer: the bars are 320 wide
/// and 30 apart from (15, 60).
fn slot_rect(i: i32) -> [i32; 4] {
    [15, 60 + 30 * i - 2, 15 + 320, 60 + 30 * i + 26]
}

const HIT_SELECT: i32 = 100;
const HIT_EXIT: i32 = 101;
const HIT_CHOICE: i32 = 200;
const HIT_BAR: i32 = 102;
/// The highlighted character's arrows, and the legend's Move glyphs: up, down.
const HIT_UP: i32 = 103;
const HIT_DOWN: i32 = 104;

/// Shift+Up and Shift+Down as the pregame's keyboard gives them (`viewer`'s
/// `pregame_key` with Shift held; `EQOA_KEYS`' `shift+up`, `shift+down`): the
/// client's own codes, past any the game's keyboard has, which only
/// character select's list reads (the highlighted character moved,
/// `charorder`); every other window, and select's boxes, get the arrow
/// itself (`plain`).
pub const MOVE_UP: i32 = 0x1_0000 | 19;
pub const MOVE_DOWN: i32 = 0x1_0000 | 20;

/// A key as the game's windows read it: Shift+Up and Shift+Down the arrows.
pub fn plain(k: i32) -> i32 {
    match k {
        MOVE_UP => 19,
        MOVE_DOWN => 20,
        k => k,
    }
}

/// The keyboard's code for a cursor key with Shift held or not (`viewer`):
/// Up and Down with Shift are `MOVE_UP` and `MOVE_DOWN`.
pub fn shifted(k: i32, shift: bool) -> i32 {
    match (k, shift) {
        (19, true) => MOVE_UP,
        (20, true) => MOVE_DOWN,
        _ => k,
    }
}

/// The word of the legend's Move (the client's own).
pub const MOVE_WORD: &str = "Move";

/// The arrows at the highlighted character's bar's right end (`arrow`):
/// their middle, and the hit rectangles' (a finger's room) left, from the
/// bar's left.
const ARROW_X: i32 = 320 - 18;
/// An arrow the highlighted character cannot follow (the top's up, the
/// bottom's down): grey at half strength over its black edge.
const DIM_ARROW: [f32; 4] = [0.8, 0.8, 0.8, 0.5];
const ARROW_HIT_X: i32 = 320 - 34;

/// A small arrow, up or down, `w` wide and `h` high from `top` with its middle
/// at `cx`: `colour` over a black edge a pixel wider (the client's own:
/// SUPPORT's atlas has no up or down arrow but the scroll bar's ends).
fn arrow(r: &mut dyn crate::ui::Layout, cx: i32, top: i32, w: i32, h: i32, up: bool, colour: [f32; 4]) {
    let tri = |d: i32| {
        let (tip, base) = if up { (top - d, top + h + d) } else { (top + h + d, top - d) };
        let half = w / 2 + d;
        // the same turn either way (a fan turned the other way is not drawn)
        let side = if up { half } else { -half };
        [[cx, tip], [cx + side, base], [cx - side, base], [cx - side, base]]
    };
    // the edge stays darker than a dimmed arrow, so a dimmed one still shows
    r.fill_fan([0.0, 0.0, 0.0, (colour[3] + 0.3).min(1.0)], tri(1));
    r.fill_fan(colour, tri(0));
}

impl CharSelect {
    /// `Connecting` (`ConnectShard` calls it): the state from the top, the
    /// character let go.
    pub fn connecting(&mut self) {
        self.top = 0;
        self.drag = 0.0;
        self.wheel = 0.0;
        self.grab = None;
        self.show_time = -1;
        self.attack_slot = -1;
        self.last_race = -1;
        self.deleting = false;
        self.sel = 0;
        self.busy = false;
        self.making = false;
        self.choice = 0;
        self.choosing = false;
        self.figure = None;
    }

    /// `OnMessage` 295, the focus arriving from another window (not the
    /// box, customise or itself): the flourish five seconds on, the
    /// character let go, the busy box made, no choice up; the box and
    /// customise hidden.
    pub fn focus(&mut self, cx: &mut UiCx) {
        self.show_time = cx.now + 5000;
        if self.figure.take().is_some() {
            self.last_race = -1;
        }
        self.window.close(true);
        self.window.init(cx.vui, cx.r, [320, 224], 330, 3, 0);
        self.window.set_title(Some(&wide(cx.vui.words.get(271, cx.vui.language))));
        self.choosing = false;
        self.choice = 0;
        self.child = None;
    }

    /// The art swapped (F9): the character shown, and customise's, made again
    /// in it where they stand.
    pub fn remake(&mut self, lib: &esf::Library, g: &mut crate::play::Gpu, now: i64) {
        if let Some(f) = self.figure.as_mut() {
            f.remake(lib, g, now);
        }
        self.cust.remake(lib, g, now);
    }

    /// Bodies came into the library (a server's races', `res::Res::want_bodies`):
    /// the character shown, and customise's, made again where what they were
    /// built of changed (`Figure::refresh`), else left as they stand.
    pub fn refresh(&mut self, lib: &esf::Library, g: &mut crate::play::Gpu, now: i64) {
        if let Some(f) = self.figure.as_mut() {
            f.refresh(lib, g, now);
        }
        self.cust.refresh(lib, g, now);
    }

    /// The server's race looks changed (`raceopts`): the character shown is
    /// dressed again in its own at the next frame.
    pub fn relook(&mut self) {
        self.redress = true;
    }

    /// The session's first list is in the disc's look and the client is to ask
    /// for the live one: the figure waits for that list.
    pub fn wait_for_look(&mut self) {
        self.look_wait = true;
        self.look_until = 0;
    }

    /// A list the figure may be made from.
    pub fn look_came(&mut self) {
        self.look_wait = false;
    }

    /// Whether the figure still waits at `now`: until the live list, at most
    /// `LOOK_WAIT` (a server that never sends one).
    fn look_waits(&mut self, now: i64) -> bool {
        if self.look_wait {
            if self.look_until == 0 {
                self.look_until = now + LOOK_WAIT;
            }
            self.look_wait = now < self.look_until;
        }
        self.look_wait
    }

    /// The server's list came again (`CharacterList`; the selection stays at
    /// its slot): the figure made again at the next frame when the slot's
    /// character is another, or is drawn otherwise (`shown_as`). The first
    /// list a session gets is the game's eight (go-eqoa-server's the most
    /// recently played) in the disc's look, and the whole list in the live
    /// look follows it a moment later: a figure kept from the first drew the
    /// character that had been at the slot (the server owner's of 2026-11-14:
    /// Dust where Meshuggah was selected) until something else made it again.
    /// The same character drawn otherwise is dressed again where it stands: made
    /// anew, an armed one began its opening swing again with every list.
    pub fn list_replaced(&mut self, old: Option<&CharRecord>, new: Option<&CharRecord>) {
        if !refigure(old, new) {
            return;
        }
        if old.zip(new).is_some_and(|(a, b)| a.server_id == b.server_id && a.server_id != -1) {
            self.redress = true;
        } else {
            self.figure = None;
        }
    }

    /// The focus going to another window (not the box or customise): the
    /// character let go.
    pub fn lost_focus(&mut self) {
        self.figure = None;
        self.cust.release();
        self.child = None;
    }

    /// `ShowText(s)`: the pending states end, and a text up in the box.
    pub fn show_text(&mut self, s: &[u16], now: i64) {
        self.busy = false;
        self.making = false;
        self.choosing = false;
        if !s.is_empty() {
            self.show_message(s, 0, 0, 0, now);
        }
    }

    /// For the client's tests: the busy box, the Options box, the message
    /// box (whether each is up), and setting the first two.
    #[cfg(test)]
    pub(super) fn pending(&self) -> (bool, bool, bool) {
        (self.busy, self.choosing, self.child == Some(Child::MBox))
    }

    #[cfg(test)]
    pub(super) fn set_pending(&mut self) {
        self.busy = true;
        self.choosing = true;
    }

    /// None of its boxes up (busy, Options, a message, deleting):
    /// `Client::quiet`.
    pub fn quiet(&self) -> bool {
        !self.busy && !self.choosing && !self.deleting && self.child.is_none()
    }

    /// `ShowWord(id)`.
    pub fn show_word(&mut self, vui: &vi::ui::Vui, id: i32) {
        let s = wide(vui.words.get(id, vui.language));
        let now = vui.time;
        self.show_text(&s, now);
    }

    /// `ShowWord(413)`, which is empty: the pending states end.
    pub fn show_text_none(&mut self) {
        self.show_text(&[], 0);
    }

    /// `ShowMessage(s, type, p1, p2)`: the box up with the keys.
    fn show_message(&mut self, s: &[u16], kind: i32, p1: i32, p2: i32, now: i64) {
        self.mbox.prompt(s, kind, p1, p2, now);
        self.child = Some(Child::MBox);
    }

    /// `OnDrawSelf`, then its children (the box, customise).
    pub fn draw(&mut self, cx: &mut UiCx, chars: &[CharRecord], stage: Option<&mut Stage>, reqs: &mut Vec<Req>) {
        self.ticks -= 1;
        if self.ticks <= 0 {
            self.ticks = 15;
            self.dots += 1;
            if self.dots == 3 {
                self.dots = 0;
            }
        }
        let count = chars.len() as i32;
        let (vui, r) = (cx.vui, &mut *cx.r);
        let white = [1.0, 1.0, 1.0, 1.0];
        let black = [0.0, 0.0, 0.0, 1.0];
        let grey = [0.8, 0.8, 0.8, 1.0];
        let yellow = [1.0, 1.0, 0.0, 1.0];
        let word = |id: i32| wide(vui.words.get(id, vui.language));
        vui.blit_rect(r, 32, [-1, -1], [642, 450], 0, 1.0);
        let title = if self.deleting { 262 } else { 263 };
        let w = vui.string_width(r, &word(title)) + 64;
        vui.blit_bar(r, &word(title), white, [(640 - w) / 2, 8], 33, 34, w, 0, 1.0, 0, true);
        vui.blit_rect(r, 51, [-1, 48], [348, 355], 0, 1.0);
        vui.blit_studded_horz(r, [-1, 37], 37, 38, 348, 3, 0, 1.0, 0);
        vui.blit_studded_horz(r, [-1, 396], 40, 41, 348, 3, 0, 1.0, 0);
        let frame = FrameParam { tl: (36, 0), top: (37, 0), tr: (36, 1), right: (42, 1), br: (39, 1), bottom: (40, 0), bl: (39, 0), left: (42, 0) };
        let studs = FrameParam { tl: (0, 0), top: (38, 0), tr: (0, 0), right: (43, 1), br: (0, 0), bottom: (41, 0), bl: (0, 0), left: (43, 0) };
        vui.blit_studded_frame(r, [347, 37], [284, 377], &frame, &studs, 2, 3, 0, 1.0, true);
        // the client's own, in a window wider than 4:3: the list's panel and
        // its rails run off a TV's left side (from x -1), so there they end
        // cut; a post closes that edge, as the view's frame closes the right
        crate::startmenu::close_edges(vui, r, PANEL, false, [true, false]);
        self.hits.clear();
        let mut pen = [15, 60];
        self.making = chars.iter().any(|c| c.server_id == -1);
        let bar = |sel: bool| if sel { (56, 58, 57) } else { (53, 55, 54) };
        // the slots in view (all of the game's eight; of more, from `top`),
        // only the characters while deleting
        let slots = self.slots(count);
        let shown = if self.deleting { count } else { slots };
        self.top = self.top.clamp(0, (shown - ROWS).max(0));
        for slot in self.top..shown.min(self.top + ROWS) {
            let (l, m, rr) = bar(slot == self.sel);
            match chars.get(slot as usize) {
                Some(c) => {
                    // a fallen Hardcore character greyed (`net::hardcore`)
                    let colour = match (slot == self.sel, c.fallen()) {
                        (true, false) => yellow,
                        (false, false) => white,
                        (true, true) => [0.7, 0.7, 0.35, 1.0],
                        (false, true) => [0.5, 0.5, 0.5, 1.0],
                    };
                    if c.server_id == -1 {
                        let mut t = word(878);
                        t.extend(std::iter::repeat_n(b'.' as u16, (self.dots + 1) as usize));
                        vui.blit_bar3(r, &t, colour, pen, l, m, rr, 320, 0, 1.0, 1, true);
                    } else {
                        lang::plain(|| vui.blit_bar3(r, &wide(&c.name), colour, pen, l, m, rr, 320, 0, 1.0, 1, true));
                    }
                }
                None => vui.blit_bar3(r, &word(219), if slot == self.sel { yellow } else { grey }, pen, l, m, rr, 320, 0, 1.0, 1, true),
            }
            self.hits.push(slot_rect(slot - self.top), slot);
            // the highlighted character's arrows (`charorder`): each dimmed
            // where it cannot go, both only while the list is the player's
            if slot == self.sel && self.can_move() && chars.get(slot as usize).is_some_and(|c| c.server_id != -1) {
                let making = chars.iter().position(|c| c.server_id == -1);
                let can = |d: i32| crate::charorder::moved(slot as usize, d, chars.len(), making).is_some();
                let x = pen[0] + ARROW_X;
                // where it cannot go: grey and faint, but still there
                let hue = |d: i32| if can(d) { yellow } else { DIM_ARROW };
                arrow(r, x, pen[1] + 2, 12, 8, true, hue(-1));
                arrow(r, x, pen[1] + 15, 12, 8, false, hue(1));
                let [_, y0, x1, y1] = slot_rect(slot - self.top);
                let mid = (y0 + y1) / 2;
                self.hits.push([pen[0] + ARROW_HIT_X, y0, x1, mid], HIT_UP);
                self.hits.push([pen[0] + ARROW_HIT_X, mid, x1, y1], HIT_DOWN);
            }
            pen[1] += 30;
        }
        if !self.deleting {
            // Delete Character under the eight in view, its index past the slots
            pen[1] = 60 + 30 * ROWS.min(slots);
            let hi = self.sel == slots;
            let (l, m, rr) = bar(hi);
            vui.blit_bar3(r, &word(220), if hi { yellow } else { black }, pen, l, m, rr, 320, 0, 1.0, 1, hi);
            self.hits.push(slot_rect(ROWS), slots);
        }
        // more slots than are in view: the game's scroll bar at the bars'
        // right, its thumb at the first in view
        // (the pointer's too: its arrows, its track and its thumb, `bar_press`)
        self.bar = None;
        if shown > ROWS {
            let e = vui.entry(84);
            let (at, h) = ([337, 58], 30 * ROWS - 2);
            vui.blit_vert_bar(r, at, 81, 83, 82, h, 0, 1.0);
            let y = Bar::thumb_at(at[1], h, e.uv1[1], self.top, shown - ROWS);
            vui.blit_ex(r, e.x00, [at[0] - 1, y], 0, 1.0, 0);
            let thumb = size_or(e.uv1[1], 15);
            let bar = Bar { y: at[1], h, up: size_or(vui.entry(81).uv1[1], 12), down: size_or(vui.entry(83).uv1[1], 13), thumb, at: Bar::thumb_at(at[1], h, thumb, self.top, shown - ROWS) };
            self.hits.push([BAR_X[0], bar.y, BAR_X[1], bar.y + bar.h], HIT_BAR);
            self.bar = Some(bar);
        }
        let frame = FrameParam { tl: (44, 0), top: (45, 0), tr: (46, 0), right: (52, 0), br: (50, 0), bottom: (49, 0), bl: (48, 0), left: (47, 0) };
        vui.blit_fill_frame(r, [15, 358], [320, 35], &frame, 35, 0, 1.0, true);
        // the legend: ✕ Select, △ Exit, in black
        let tex = vui.entry(65);
        let mut p = [45, 368];
        let mut at = [70, tex.uv1[1] / 2 + 365];
        vui.blit_ex(r, 66, p, 0, 1.0, 0);
        r.draw_centered_string(at, black, &word(212), 1);
        let step = vui.string_width(r, &word(212)) + tex.uv1[0] + 30;
        self.hits.push([p[0], 360, p[0] + step - 10, 392], HIT_SELECT);
        p[0] += step;
        at[0] += step;
        vui.blit_ex(r, 65, p, 0, 1.0, 0);
        r.draw_centered_string(at, black, &word(161), 1);
        let exit_end = at[0] + vui.string_width(r, &word(161));
        self.hits.push([p[0], 360, exit_end + 4, 392], HIT_EXIT);
        // the client's own: Move (`charorder`), the Controller interface's
        // L1 and R1, the PC's Shift and the two arrows, each glyph its key
        self.legend_move(vui, r, exit_end + 8, black);
        let in_cust = self.child == Some(Child::Cust);
        // `ShowCharacter`, the flourish, `ApplyCamera`, and the scene into its viewport
        let mut stage = stage;
        if self.redress
            && let (Some(g), Some(lib)) = (cx.gpu.as_mut(), cx.lib)
        {
            self.redress = false;
            if let (Some(f), Some(c)) = (self.figure.as_mut(), chars.get(self.sel as usize)) {
                let (model, race_look) = c.preview(&c.options);
                if f.redress(lib, g, model, look_of(c, true), race_look, c.weapons, cx.now) {
                    self.attack_slot = attack_slot(c);
                } else {
                    // another body: shown anew
                    self.figure = None;
                }
            }
        }
        let waits = self.look_waits(cx.now);
        if self.figure.is_none()
            && !waits
            && self.sel < count
            && !in_cust
            && let (Some(g), Some(lib), Some(st)) = (cx.gpu.as_mut(), cx.lib, stage.as_deref_mut())
        {
            let c = &chars[self.sel as usize];
            self.show_character(c, lib, g, st, cx.expansion, cx.now, &mut cx.music);
        }
        if let Some(f) = self.figure.as_mut() {
            if self.show_time < cx.now {
                match (self.attack_slot >= 0).then(|| attack_action(chars.get(self.sel as usize).map_or([0; 3], |c| c.attack), self.attack_slot as usize)).flatten() {
                    Some(id) => f.set_action(id),
                    None if self.attack_slot >= 0 => {}
                    None => f.set_action(23),
                }
                self.show_time = cx.now + 5000;
            } else {
                f.set_action(0);
            }
        }
        self.shown = false;
        if self.figure.is_some()
            && !in_cust
            && let Some(st) = stage.as_deref_mut()
        {
            // a race the server told creation of: its `like` race's camera,
            // framed to its body's height
            let like = |c: &CharRecord| super::create::tables::like(c.race);
            let rc = chars.get(self.sel as usize).and_then(|c| cx.race_cams.and_then(|t| crate::camstyle::race_camera(t, like(c), cx.expansion)));
            if self.sel < count {
                let mut fr = framing(rc, true);
                if let (Some(figure), Some(lib)) = (self.figure.as_ref(), cx.lib) {
                    let model = figure.model;
                    fr = super::create::body_framing(lib, fr, model, super::create::tables::stand_in(model).unwrap_or(model));
                }
                let [h, l, p, d] = fr;
                let f = F::<Ee>::new;
                st.cam.target_height = f(h);
                st.cam.look_at_height_above = f(l);
                st.cam.set_def_orbit_pitch_angle(f(p));
                st.cam.set_orbit_distance(f(d));
            }
            st.orbit(0.3);
            st.process(cx.now);
            // the cape its record wears now (the server's list of them comes
            // after the characters', `cape`)
            if let (Some(f), Some(g), Some(lib), Some(c)) = (self.figure.as_mut(), cx.gpu.as_mut(), cx.lib, chars.get(self.sel as usize)) {
                f.wear_cape(lib, g, c.cape);
            }
            if let (Some(f), Some(g)) = (self.figure.as_mut(), cx.gpu.as_ref()) {
                f.pose(g, cx.now);
            }
            // the scene's particles: the arena's braziers and the items in
            // the figure's hands (an epic weapon's glow)
            if let Some(lib) = cx.lib {
                st.particles_frame(lib, cx.now);
                if let Some(f) = self.figure.as_mut() {
                    f.particles_frame(lib, &st.eye.position, cx.now);
                }
            }
            cx.r.mark_split();
            self.shown = true;
        }
        let r = &mut *cx.r;
        if self.sel < count {
            let c = &chars[self.sel as usize];
            if c.level > 0 {
                // the game's two lines (level, class) at 350 and a line on,
                // or four from a server that sends more (`info_lines`), the
                // last where the game's last is
                let fh = vui.font_height(r);
                let lines = info_lines(c, &word, &|race| super::create::tables::race_name(vui, race));
                let first = 350 - (fh - 4) * (lines.len() as i32 - 2);
                for (i, t) in lines.iter().enumerate() {
                    vui.draw_centered_string_ex(r, t, 501, first + (fh - 4) * i as i32, white, 0, true);
                }
            }
        } else {
            vui.blit_rect(r, 91, PLATE.0, PLATE.1, 0, 1.0);
            cx.music.push(Music::StopBgm { slot: 0 });
            self.last_race = -1;
        }
        if self.busy {
            self.window.init(vui, r, [320, 224], 330, 3, 0);
            self.window.set_title(Some(&word(271)));
            self.window.open(false);
            self.window.draw(vui, r);
            let mut t = word(879);
            t.extend(std::iter::repeat_n(b'.' as u16, (self.dots + 1) as usize));
            let w = self.window.size[0];
            self.window.text_box(vui, r, &t, 40, 1, w, 1, UI_COLORS[0], 0);
        } else if self.choosing {
            self.window.init(vui, r, [320, 224], 330, 5, 0);
            self.window.set_title(Some(&word(422)));
            self.window.open(false);
            self.window.draw(vui, r);
            let w = self.window.size[0];
            self.window.text_box(vui, r, &word(1778), 40, 1, w - 60, 1, UI_COLORS[(self.choice == 0) as usize], 0);
            if self.choice == 0 {
                self.window.tick_r(vui, r, 40, 1, true);
            }
            self.window.text_box(vui, r, &word(259), 40, 2, w - 60, 1, UI_COLORS[(self.choice == 1) as usize], 0);
            if self.choice == 1 {
                self.window.tick_r(vui, r, 40, 2, true);
            }
            let mut t = wide("|x");
            t.extend(word(212));
            t.extend(wide(" |t"));
            t.extend(word(161));
            self.window.text_box(vui, r, &t, 20, 4, w - 40, 1, UI_COLORS[0], 0);
            for (row, k) in [(1, 0), (2, 1)] {
                self.hits.push(crate::pointer::rows_rect(&self.window, vui, r, 40, row, w - 60, 1), HIT_CHOICE + k);
            }
        } else {
            self.window.close(true);
        }
        // the children: the box, customise
        match self.child {
            Some(Child::MBox) => {
                if let Some(a) = self.mbox.draw(vui, r, cx.now) {
                    self.answer(a, reqs);
                }
            }
            Some(Child::Cust) => {
                if let Some(out) = self.cust.draw(cx, chars, stage) {
                    self.cust_done(out, reqs);
                }
            }
            None => {}
        }
    }

    /// A frame of the display's between two of the game's: the 3D alone moved
    /// on (`Stage::between`, the character's animation and the particles by
    /// the clock), under the windows the last of the game's frames drew.
    pub fn between(&mut self, lib: &esf::Library, g: &crate::play::Gpu, st: &mut Stage, now: i64) {
        if self.child == Some(Child::Cust) {
            self.cust.between(lib, g, st, now);
        } else if self.shown
            && let Some(f) = self.figure.as_mut()
        {
            f.between(lib, g, st, now);
        }
    }

    /// `ShowCharacter`: the record's model at its place, dressed, its items
    /// in hand; the camera aimed at it; the race's music when the race is
    /// another.
    #[allow(clippy::too_many_arguments)]
    fn show_character(&mut self, c: &CharRecord, lib: &esf::Library, g: &mut crate::play::Gpu, st: &mut Stage, expansion: u32, now: i64, music: &mut Vec<Music>) {
        // a race the server told creation of (the froglok's 10, which the game's
        // table leaves empty) stands where its `like` race does, to its music
        let race = super::create::tables::like(c.race);
        let at = select_place(race, c.class, c.level, expansion);
        let hpr = st.cam.walk.committed.angles.to_array();
        let (model, race_look) = c.preview(&c.options);
        self.figure = Figure::new_dressed(lib, g, model, look_of(c, true), race_look, c.weapons, at, hpr, now);
        if let Some(f) = self.figure.as_mut() {
            f.wear_cape(lib, g, c.cape);
        }
        self.show_time = now + 5000;
        self.redress = false;
        self.attack_slot = -1;
        if let Some(f) = self.figure.as_mut() {
            for i in 0..2 {
                if armed(c, i)
                    && let Some(id) = attack_action(c.attack, i)
                {
                    f.set_action(id);
                }
            }
            self.attack_slot = attack_slot(c);
        }
        st.aim(at, hpr);
        if race != self.last_race {
            music.push(Music::Bgm { slot: 0, path: get_race(race).bgm.to_string() });
            self.last_race = race;
        }
    }

    /// The legend's Move from `x` (`charorder`): L1 (up) and R1 (down) on the
    /// Controller interface, Shift and the two arrows on the PC's, then the
    /// word, inside the legend's frame; each glyph presses its key (`point`).
    fn legend_move(&mut self, vui: &vi::ui::Vui, r: &mut dyn crate::ui::Layout, x: i32, colour: [f32; 4]) {
        let mut x = x;
        let row = [360, 392];
        if crate::settings::pc_mode() {
            // (Shift and the arrows, as a key pair is written; with a "+"
            // the word ran past the legend's frame)
            let shift = wide("Shift");
            r.draw_centered_string([x, vui.entry(65).uv1[1] / 2 + 365], colour, &shift, 1);
            x += vui.string_width(r, &shift) + 3;
            for (up, hit) in [(true, HIT_UP), (false, HIT_DOWN)] {
                arrow(r, x + 5, 372, 9, 8, up, colour);
                self.hits.push([x - 1, row[0], x + 10, row[1]], hit);
                x += 10;
            }
        } else {
            for (entry, hit) in [(185, HIT_UP), (187, HIT_DOWN)] {
                let w = size_or(vui.entry(entry).uv1[0], 32);
                vui.blit_ex(r, entry, [x, 366], 0, 1.0, 0);
                self.hits.push([x, row[0], x + w, row[1]], hit);
                x += w;
            }
        }
        r.draw_centered_string([x + 3, vui.entry(65).uv1[1] / 2 + 365], colour, &wide(MOVE_WORD), 1);
    }

    /// The list the player's to move about (`charorder`): no box up, no
    /// delete or character being made pending.
    fn can_move(&self) -> bool {
        !self.busy && !self.making && !self.deleting && !self.choosing && self.child.is_none()
    }

    /// The highlighted character a place up (`d` -1) or down (1): asked of
    /// the client (`Req::Move`), which moves it and keeps the order; a bump
    /// at either end, a refusal with a box or a delete pending.
    fn move_char(&mut self, d: i32, chars: &[CharRecord], cues: &mut Vec<i32>, reqs: &mut Vec<Req>) {
        if !self.can_move() || self.sel < 0 {
            cues.push(10);
            return;
        }
        let making = chars.iter().position(|c| c.server_id == -1);
        match crate::charorder::moved(self.sel as usize, d, chars.len(), making) {
            Some(to) => {
                cues.push(11);
                reqs.push(Req::Move(self.sel as usize, to));
            }
            None => cues.push(9),
        }
    }

    /// The box answered: 268 (yes, OK) or 260 (no).
    fn answer(&mut self, a: BoxAnswer, reqs: &mut Vec<Req>) {
        self.child = None;
        match a {
            BoxAnswer::Yes(p1, _) => {
                if self.deleting && p1 != 0 {
                    reqs.push(Req::Delete(self.sel as usize));
                    self.deleting = false;
                    self.figure = None;
                }
            }
            BoxAnswer::No(..) => self.deleting = false,
        }
    }

    /// Customise closed (260): the Options box again; Accept kept the look.
    fn cust_done(&mut self, look: Option<super::cust::Accepted>, reqs: &mut Vec<Req>) {
        if let Some((i, l, options)) = look {
            reqs.push(Req::Look(i, l, options));
        }
        self.choice = 0;
        self.choosing = true;
        self.child = None;
        self.cust.release();
    }

    /// `OnKeyDown`: to the box or customise while one has the keys.
    #[allow(clippy::too_many_arguments)]
    pub fn key(&mut self, k: i32, down: bool, now: i64, chars: &[CharRecord], expansion: u32, cues: &mut Vec<i32>, reqs: &mut Vec<Req>) {
        if !down {
            return;
        }
        // Shift+Up and Shift+Down move the highlighted character, in the
        // list only (`charorder`); a box has the arrows themselves
        let raw = k;
        let k = plain(k);
        match self.child {
            Some(Child::MBox) => {
                let bk = match k {
                    13 | 134 => Some(BoxKey::Enter),
                    27 | 132 => Some(BoxKey::Escape),
                    17 | 136 => Some(BoxKey::Left),
                    18 | 137 => Some(BoxKey::Right),
                    _ => None,
                };
                if let Some(bk) = bk
                    && let Some(a) = self.mbox.key(bk, cues)
                {
                    self.answer(a, reqs);
                }
                return;
            }
            Some(Child::Cust) => {
                if let Some(out) = self.cust.key(k, now, cues) {
                    self.cust_done(out, reqs);
                }
                return;
            }
            None => {}
        }
        match raw {
            MOVE_UP | key::L1 if !self.choosing => return self.move_char(-1, chars, cues, reqs),
            MOVE_DOWN | key::R1 if !self.choosing => return self.move_char(1, chars, cues, reqs),
            _ => {}
        }
        match k {
            13 | 134 => self.option(false, now, chars, expansion, cues, reqs),
            27 | 132 => {
                if self.busy || self.making {
                    cues.push(10);
                } else {
                    cues.push(8);
                    if self.deleting {
                        self.deleting = false;
                    } else if self.choosing {
                        self.choosing = false;
                    } else {
                        self.sel = 0;
                        self.top = 0;
                        reqs.push(Req::Msg0777);
                    }
                }
            }
            19 | 138 => {
                if self.choosing {
                    self.window.reset_tick_pulse(now);
                    if self.choice > 0 {
                        self.choice -= 1;
                        cues.push(11);
                    } else {
                        self.choice = 0;
                        cues.push(9);
                    }
                } else {
                    self.move_sel(-1, chars.len() as i32, cues);
                }
            }
            20 | 139 => {
                if self.choosing {
                    self.window.reset_tick_pulse(now);
                    if self.choice > 0 {
                        self.choice = 1;
                        cues.push(9);
                    } else {
                        self.choice += 1;
                        cues.push(11);
                    }
                } else {
                    self.move_sel(1, chars.len() as i32, cues);
                }
            }
            _ => {}
        }
    }

    /// The list's slots for `count` characters (`slot_count`); the delete
    /// slot's index is this, past them.
    fn slots(&self, count: i32) -> i32 {
        slot_count(count, self.cap)
    }

    /// The selection in view: the list scrolled to it (the delete slot, under
    /// the list, needs none).
    pub fn reveal(&mut self, count: i32) {
        let slots = self.slots(count);
        if self.sel < slots {
            if self.sel < self.top {
                self.top = self.sel.max(0);
            } else if self.sel >= self.top + ROWS {
                self.top = self.sel - ROWS + 1;
            }
        }
        self.top = self.top.clamp(0, (slots - ROWS).max(0));
    }

    /// The wheel's `lines` (up positive: the list toward its top, a row a
    /// notch) or a finger's drag of `dy` frame pixels (down: toward the top,
    /// a row each 30): the slots in view move, the selection stays.
    pub fn scroll(&mut self, lines: f32, dy: f32, count: i32) {
        if self.child.is_some() || self.choosing || self.busy {
            return;
        }
        let shown = if self.deleting { count } else { self.slots(count) };
        self.wheel += lines;
        let mut rows = -self.wheel.trunc() as i32;
        self.wheel = self.wheel.fract();
        self.drag += dy;
        while self.drag >= 30.0 {
            self.drag -= 30.0;
            rows -= 1;
        }
        while self.drag <= -30.0 {
            self.drag += 30.0;
            rows += 1;
        }
        self.top = (self.top + rows).clamp(0, (shown - ROWS).max(0));
    }

    /// The slots the list shows (only the characters while deleting) and the
    /// furthest its first in view goes.
    fn view(&self, count: i32) -> (i32, i32) {
        let shown = if self.deleting { count } else { self.slots(count) };
        (shown, (shown - ROWS).max(0))
    }

    /// A press on the scroll bar at frame point `p` (`point`'s, the bar's
    /// hit): an arrow (a cap) a row, the track above or below the thumb a
    /// view's worth, the thumb held for `drag_to` (the mouse's: a tap's
    /// let go at once, `release`). The view moves, the selection stays, as
    /// with the wheel; nothing while a box is up.
    fn bar_press(&mut self, p: [f32; 2], count: i32) {
        self.grab = None;
        let Some(b) = self.bar else { return };
        if self.child.is_some() || self.choosing || self.busy {
            return;
        }
        let (_, max) = self.view(count);
        let y = p[1];
        let rows = if y >= b.at as f32 && y < (b.at + b.thumb) as f32 {
            self.grab = Some(y - b.at as f32);
            0
        } else if y < (b.y + b.up) as f32 {
            -1
        } else if y >= (b.y + b.h - b.down) as f32 {
            1
        } else if y < b.at as f32 {
            -ROWS
        } else {
            ROWS
        };
        self.top = (self.top + rows).clamp(0, max);
    }

    /// The mouse moved to frame point `p` with the thumb held: the view
    /// follows the thumb (its first slot the nearest the thumb's place
    /// reads). False when the thumb is not held.
    pub fn drag_to(&mut self, p: [f32; 2], count: i32) -> bool {
        let (Some(g), Some(b)) = (self.grab, self.bar) else { return false };
        if self.child.is_some() || self.choosing || self.busy {
            self.grab = None;
            return false;
        }
        let (_, max) = self.view(count);
        let travel = (b.h - b.thumb).max(1) as f32;
        let t = ((p[1] - g - b.y as f32) / travel).clamp(0.0, 1.0);
        self.top = ((t * max as f32).round() as i32).clamp(0, max);
        true
    }

    /// The mouse's button let go (or a tap's press, at once): the thumb no
    /// longer held. True when it was.
    pub fn release(&mut self) -> bool {
        self.grab.take().is_some()
    }

    /// `MoveSel(d)`: the delete slot (past the slots) only with no delete
    /// pending; the list scrolled to the selection.
    fn move_sel(&mut self, d: i32, count: i32, cues: &mut Vec<i32>) {
        if self.busy || self.making {
            cues.push(10);
            return;
        }
        let slots = self.slots(count);
        self.sel += d;
        if self.sel < 0 {
            cues.push(9);
            self.sel = 0;
        } else if self.deleting && self.sel >= count {
            cues.push(9);
            self.sel = count - 1;
        } else if !self.deleting && self.sel >= slots {
            cues.push(if self.sel > slots { 9 } else { 11 });
            self.sel = slots;
        } else {
            cues.push(11);
            self.figure = None;
        }
        self.reveal(count);
    }

    /// `Option(on)`: Enter on a slot.
    fn option(&mut self, on: bool, now: i64, chars: &[CharRecord], expansion: u32, cues: &mut Vec<i32>, reqs: &mut Vec<Req>) {
        let count = chars.len() as i32;
        if self.busy || self.making {
            cues.push(10);
            return;
        }
        cues.push(13);
        if self.deleting {
            let Some(c) = chars.get(self.sel as usize).filter(|c| c.server_id != -1) else { return };
            let text = self.delete_question(c);
            self.show_message(&text, 1, 1, 0, now);
        } else if self.choosing {
            if self.choice == 0 {
                self.window.close(true);
                self.choosing = false;
                self.busy = true;
                reqs.push(Req::Select(self.sel as usize));
            } else if self.choice == 1 {
                self.child = Some(Child::Cust);
                self.cust.set_char(self.sel as usize);
                self.figure = None;
            }
        } else if self.sel == self.slots(count) {
            if count > 0 {
                self.deleting = true;
                self.sel = 0;
                self.top = 0;
                self.figure = None;
            }
        } else if self.sel >= count && self.sel < self.slots(count) {
            reqs.push(Req::Select(self.sel as usize));
            self.figure = None;
        } else if chars.get(self.sel as usize).is_some_and(|c| c.fallen()) {
            // a fallen Hardcore character is a memorial: never played (the
            // server refuses it too); Delete still takes it
            cues.pop();
            cues.push(10);
            self.show_text(&wide(FALLEN_REFUSAL), now);
        } else if chars.get(self.sel as usize).is_some_and(|c| c.server_id != -1) {
            if !on && expansion & 2 != 0 {
                self.choice = 0;
                self.choosing = true;
            } else {
                self.busy = true;
                reqs.push(Req::Select(self.sel as usize));
            }
        }
    }

    /// Word 880 with the character's name (`"%s"`, `GetSel()`).
    fn delete_question(&self, c: &CharRecord) -> Vec<u16> {
        let q = DELETE_QUESTION.with(|q| q.borrow().clone());
        let s = q.replacen("%s", &c.name, 1);
        wide(&s)
    }

    /// A pointer at frame point `p`: a slot moves the selection there (the
    /// selected one presses ✕); the scroll bar (`bar_press`); the Options
    /// box's rows; the legend's glyphs;
    /// the box's buttons; customise's rows.
    pub fn point(&mut self, p: [f32; 2], count: usize) -> Vec<i32> {
        match self.child {
            Some(Child::MBox) => return if self.mbox.point(p) { vec![key::CROSS] } else { Vec::new() },
            Some(Child::Cust) => return self.cust.point(p),
            None => {}
        }
        let Some(h) = self.hits.at(p) else { return Vec::new() };
        match h {
            HIT_SELECT => vec![key::CROSS],
            HIT_EXIT => vec![key::TRIANGLE],
            HIT_UP => vec![key::L1],
            HIT_DOWN => vec![key::R1],
            HIT_BAR => {
                self.bar_press(p, count as i32);
                Vec::new()
            }
            _ if h >= HIT_CHOICE => {
                let k = h - HIT_CHOICE;
                if k == self.choice { vec![key::CROSS] } else { crate::pointer::steps(self.choice, k, key::UP, key::DOWN) }
            }
            _ if self.choosing || self.busy => Vec::new(),
            _ if h == self.sel => vec![key::CROSS],
            _ => {
                // a selection out of view of a list that scrolls (scrolled by
                // the wheel or a finger, or on the delete slot under it) steps from the
                // view's nearest edge, so the list stays where it was pointed at
                let edge = self.sel.clamp(self.top, self.top + ROWS - 1);
                if self.slots(count as i32) > ROWS && edge != self.sel && !self.busy && !self.making {
                    self.sel = edge;
                    self.figure = None;
                }
                crate::pointer::steps(self.sel, h, key::UP, key::DOWN)
            }
        }
    }

    /// The 3D this frame: the arena and the character (or customise's).
    pub fn scene<'a>(&'a self, st: &'a Stage) -> Option<Scene<'a>> {
        if self.child == Some(Child::Cust) {
            return self.cust.scene(st);
        }
        let f = self.figure.as_ref().filter(|_| self.shown)?;
        let billboards = st.fx.iter().chain(&f.fx).cloned().collect();
        Some(Scene { view: st.view(), viewport: VIEWPORT, models: st.models().chain(f.models()).collect(), billboards, camera: st.camera() })
    }
}

thread_local! {
    /// Word 880 as read at the box's last setup (a test sets its own).
    pub static DELETE_QUESTION: std::cell::RefCell<String> = std::cell::RefCell::new("Permanently delete character \"%s\"?".to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(name: &str, id: i64) -> CharRecord {
        CharRecord { name: name.into(), server_id: id, level: 1, ..Default::default() }
    }

    /// The lines under the character: the game's two (level, class) from a
    /// server that sends nothing more (the control); four from one that does,
    /// the mastery points ("1 CM" alone singular) and the race between them, a
    /// server's race by the server's name, a game race in the game's words.
    #[test]
    fn a_figure_waits_for_the_live_list_and_no_longer_than_its_limit() {
        let mut s = CharSelect::default();
        assert!(!s.look_waits(100), "no wait was asked");
        s.wait_for_look();
        assert!(s.look_waits(200));
        assert!(s.look_waits(200 + LOOK_WAIT - 1));
        assert!(!s.look_waits(200 + LOOK_WAIT), "a server that never sends one");
        s.wait_for_look();
        assert!(s.look_waits(5000));
        s.look_came();
        assert!(!s.look_waits(5001), "the live list came");
    }

    #[test]
    fn the_info_lines() {
        let word = |id: i32| wide(&format!("w{id}"));
        let race_name = |race: i32| wide(&format!("race{race}"));
        let text = |c: &CharRecord| info_lines(c, &word, &race_name).iter().map(|l| String::from_utf16_lossy(l)).collect::<Vec<_>>();
        let mut c = CharRecord { level: 1, class: 14, ..rec("Squeak", 8) };
        let alchemist = String::from_utf16_lossy(&word(get_class(14).name));
        assert_eq!(text(&c), ["w503 1".to_string(), alchemist.clone()], "the control: the game's two");
        c.info = Some(net::selectinfo::Info { race: 24, race_name: "Ratman".into(), ..Default::default() });
        assert_eq!(text(&c), ["w503 1", "0 CMs", "Ratman", &alchemist]);
        c.info = Some(net::selectinfo::Info { race: 4, cms: 1, ..Default::default() });
        assert_eq!(text(&c), ["w503 1", "1 CM", "race4", &alchemist]);
        c.level = 60;
        c.info = Some(net::selectinfo::Info { race: 31, race_name: "Wisp".into(), cms: 1500, rows: vec!["wispcolor".into()], ..Default::default() });
        assert_eq!(text(&c), ["w503 60", "1500 CMs", "Wisp", &alchemist]);
        // Hardcore (`net::hardcore`): its mark, or a fallen one's death
        c.hc = Some(net::hardcore::Char { name: "Squeak".into(), hardcore: true, ..Default::default() });
        assert_eq!(text(&c), ["w503 60", "1500 CMs", "Wisp", &alchemist, "Hardcore"]);
        let fall = net::hardcore::Fall { at: 1_794_991_500, level: 52, cms: 140, killer: "a Zek sentry".into(), place: "Tallon's fortress".into() };
        c.hc = Some(net::hardcore::Char { name: "Squeak".into(), hardcore: true, open: false, fall: Some(fall.clone()), ..Default::default() });
        assert_eq!(text(&c), ["w503 60", "1500 CMs", "Wisp", &alchemist, "Fallen 2026-11-18 08:45 UTC", "Slain by a Zek sentry", "In Tallon's fortress"]);
        c.info = None;
        c.hc = Some(net::hardcore::Char { name: "Squeak".into(), hardcore: true, open: false, fall: Some(net::hardcore::Fall { place: String::new(), ..fall }), ..Default::default() });
        assert_eq!(text(&c), ["w503 60", &alchemist, "Fallen 2026-11-18 08:45 UTC", "At level 52, 140 CMs", "Slain by a Zek sentry"], "no select info: the counts; no place: no line");
        // [OG] (its flag 8): its mark under them, after Hardcore's; the control: none
        c.hc = Some(net::hardcore::Char { name: "Squeak".into(), hardcore: true, og: true, ..Default::default() });
        assert_eq!(text(&c), ["w503 60", &alchemist, "Hardcore", "[OG]"]);
        c.hc = Some(net::hardcore::Char { name: "Squeak".into(), og: true, ..Default::default() });
        assert_eq!(text(&c), ["w503 60", &alchemist, "[OG]"]);
        c.hc = Some(net::hardcore::Char { name: "Squeak".into(), og_open: true, ..Default::default() });
        assert_eq!(text(&c), ["w503 60", &alchemist], "the control: still to choose, no mark");
    }

    /// A Totemcaller (a server's class, passing as a Shaman on the wire) reads
    /// "Totemcaller" at select by the class labels; the control: a name not on
    /// the list, and no list, the wire class's word.
    #[test]
    fn a_server_class_reads_its_own_word_at_select() {
        let word = |id: i32| wide(&format!("w{id}"));
        let race_name = |race: i32| wide(&format!("race{race}"));
        let text = |c: &CharRecord| info_lines(c, &word, &race_name).iter().map(|l| String::from_utf16_lossy(l)).collect::<Vec<_>>();
        let shaman = String::from_utf16_lossy(&word(get_class(8).name));
        let c = CharRecord { level: 12, class: 8, ..rec("Totemguy", 11) };
        crate::classlabel::clear();
        assert_eq!(text(&c), ["w503 12".to_string(), shaman.clone()], "the control: no list");
        crate::classlabel::tests::given(&[("Totemcaller", "TOT", &["Totemguy"])]);
        assert_eq!(text(&c), ["w503 12", "Totemcaller"]);
        let other = CharRecord { level: 12, class: 8, ..rec("Shamguy", 5) };
        assert_eq!(text(&other), ["w503 12".to_string(), shaman], "a name not on the list");
        crate::classlabel::clear();
    }

    /// Enter on a fallen Hardcore character: refused with our line, nothing sent,
    /// a buzz; Delete still takes it. The control: a living Hardcore one plays.
    #[test]
    fn a_fallen_character_is_never_played() {
        let fallen = net::hardcore::Char { name: "B".into(), hardcore: true, open: false, fall: Some(Default::default()), ..Default::default() };
        let alive = net::hardcore::Char { name: "A".into(), hardcore: true, ..Default::default() };
        let chars = vec![CharRecord { hc: Some(alive), ..rec("A", 1) }, CharRecord { hc: Some(fallen), ..rec("B", 2) }];
        let (mut cues, mut reqs) = (Vec::new(), Vec::new());
        let mut s = CharSelect::default();
        s.sel = 1;
        s.key(134, true, 0, &chars, 1, &mut cues, &mut reqs);
        assert!(reqs.is_empty() && !s.busy, "refused: {reqs:?}");
        assert_eq!(cues, vec![10]);
        assert_eq!(s.pending().2, true, "the refusal's box up");
        let mut t = CharSelect::default();
        t.key(134, true, 0, &chars, 1, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Select(0)], "the control: a living Hardcore character plays");
        // Delete: the slot past the characters, then the fallen one, then yes
        let mut d = CharSelect::default();
        reqs.clear();
        d.sel = d.slots(2);
        d.key(134, true, 0, &chars, 1, &mut cues, &mut reqs);
        assert!(d.deleting);
        d.key(139, true, 0, &chars, 1, &mut cues, &mut reqs);
        d.key(134, true, 0, &chars, 1, &mut cues, &mut reqs);
        assert_eq!(d.pending().2, true, "the delete question for the fallen one");
    }

    /// The list again (`list_replaced`): the same character drawn otherwise is
    /// dressed again where it stands; another at the slot, or none, is made
    /// anew; the same list changes nothing. Its armed hands (`attack_slot`).
    #[test]
    fn a_list_in_another_look_dresses_the_same_character_again() {
        let a = CharRecord { weapons: [5, 0, 0], attack: [1, 0, 0], ..rec("A", 1) };
        let live = CharRecord { weapons: [5, 6, 0], attack: [1, 1, 0], ..a.clone() };
        let after = |old: Option<&CharRecord>, new: Option<&CharRecord>| {
            let mut s = CharSelect::default();
            s.list_replaced(old, new);
            s.redress
        };
        assert!(after(Some(&a), Some(&live)), "the same character, two weapons now");
        assert!(!after(Some(&a), Some(&rec("B", 2))), "the control: another character");
        assert!(!after(Some(&a), None) && !after(None, Some(&a)), "the control: a slot emptied or filled");
        assert!(!after(Some(&a), Some(&a)), "the control: the same list");
        assert_eq!([attack_slot(&rec("C", 3)), attack_slot(&a), attack_slot(&live)], [-1, 0, 1]);
        let mut s = CharSelect::default();
        s.relook();
        assert!(s.redress, "the server's race looks changed");
    }

    /// `ShowCharacter`'s place: the race's, or the capped hall for the
    /// dark races and classes at the cap (60 with the expansion, else 50).
    #[test]
    fn the_place_is_the_races_or_the_capped_halls() {
        assert_eq!(select_place(0, 0, 1, 3), [0.0, 0.0, -26.0]);
        assert_eq!(select_place(2, 11, 1, 3), [-13.0, 0.0, 0.0]);
        assert_eq!(select_place(4, 9, 1, 3), [-13.0, 0.0, -13.0]);
        assert_eq!(select_place(2, 0, 60, 3), [13.0, 0.0, -26.0], "a dark race at the cap");
        assert_eq!(select_place(0, 6, 60, 3), [13.0, 0.0, -26.0], "a rogue at the cap");
        assert_eq!(select_place(0, 0, 60, 3), [-13.0, 0.0, -26.0], "the light hall");
        assert_eq!(select_place(0, 0, 55, 3), [0.0, 0.0, -26.0], "55 is under the expansion's cap");
        assert_eq!(select_place(0, 0, 55, 1), [-13.0, 0.0, -26.0], "and over the original's 50");
        // with no race camera, ApplyCamera's own numbers
        assert_eq!(framing(None, true), [1.1, 1.7, 0.698_131_74, 0.75]);
    }

    /// `SetAttackAction`: a two-handed kind in the first slot decides; a
    /// one-handed first slot 23, second 22; nothing for an empty type.
    #[test]
    fn the_attack_actions() {
        assert_eq!(attack_action([2, 11, 0], 1), Some(26));
        assert_eq!(attack_action([11, 0, 0], 0), Some(23));
        assert_eq!(attack_action([0, 11, 0], 1), Some(22));
        assert_eq!(attack_action([5, 5, 0], 1), Some(27));
        assert_eq!(attack_action([0, 0, 0], 0), None);
        assert_eq!(attack_action([11, 11, 0], 2), None, "only the two hands");
    }

    /// The slots by key: down to the delete slot (a buzz past it), up to
    /// the top (a buzz past it); Enter on the delete slot starts deleting
    /// at the top; Enter there asks; yes sends the delete; Exit goes back
    /// to the list.
    #[test]
    fn the_keys_move_delete_and_exit() {
        let chars = vec![rec("A", 1), rec("B", 2)];
        let mut s = CharSelect::default();
        let (mut cues, mut reqs) = (Vec::new(), Vec::new());
        for _ in 0..9 {
            s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        }
        assert_eq!(s.sel, 8);
        assert_eq!(&cues[6..], &[11, 11, 9], "into the delete slot, then a buzz");
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert!(s.deleting && s.sel == 0);
        s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(s.sel, 1, "deleting: no further than the characters");
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(s.child, Some(Child::MBox));
        // the box starts on No: Enter there cancels
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert!(reqs.is_empty() && !s.deleting && s.child.is_none());
        // again: the delete slot, down to B, asked, Left to Yes, Enter: B deleted
        s.sel = 8;
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.key(136, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Delete(1)]);
        assert!(!s.deleting && s.child.is_none());
        reqs.clear();
        s.key(132, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Msg0777], "Exit: back to the list");
    }

    /// The slots: the game's eight up to eight characters (and on a server
    /// that keeps eight), else every character and one empty slot under the
    /// server's number, none at it.
    #[test]
    fn the_slots_are_the_games_eight_until_more() {
        assert_eq!(slot_count(0, 0), 8);
        assert_eq!(slot_count(5, 8), 8);
        assert_eq!(slot_count(5, 20), 8, "under eight: the game's look");
        assert_eq!(slot_count(7, 20), 8);
        assert_eq!(slot_count(8, 8), 8, "a server of eight: no ninth slot");
        assert_eq!(slot_count(8, 20), 9, "eight of twenty: a ninth to make one");
        assert_eq!(slot_count(15, 20), 16);
        assert_eq!(slot_count(20, 20), 20, "at the cap: no empty slot");
        assert_eq!(slot_count(12, 8), 12, "more than a server said: all of them");
    }

    /// Fifteen characters of twenty: the d-pad walks the slots past the
    /// eighth, the list scrolling with it, to the empty slot (creation) and
    /// the delete slot under the list; the wheel and a finger's drag move the
    /// view, not the selection; a click on a row in a scrolled view picks
    /// that row's character; deleting walks only the characters.
    #[test]
    fn fifteen_characters_scroll() {
        let chars: Vec<CharRecord> = (0..15).map(|i| rec(&format!("C{i}"), 100 + i)).collect();
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut s = CharSelect { cap: 20, ..Default::default() };
        let (mut cues, mut reqs) = (Vec::new(), Vec::new());
        for _ in 0..10 {
            s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        }
        assert_eq!((s.sel, s.top), (10, 3), "the tenth's row in view, at the bottom");
        for _ in 0..4 {
            s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        }
        assert_eq!((s.sel, s.top), (14, 7), "the last character");
        s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!((s.sel, s.top), (15, 8), "the empty slot");
        cues.clear();
        s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!((s.sel, s.top), (16, 8), "the delete slot, under the list; the view stays");
        assert_eq!(cues, vec![11, 9], "into it, then a buzz");
        // Enter on the empty slot: creation
        s.key(138, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Select(15)], "the empty slot past the eighth: creation");
        reqs.clear();
        // the wheel up three notches and a finger's drag: the view, not the selection
        s.scroll(3.0, 0.0, 15);
        assert_eq!((s.sel, s.top), (15, 5));
        s.scroll(0.0, 75.0, 15);
        assert_eq!((s.sel, s.top), (15, 3), "75 pixels down: two rows toward the top, 15 kept");
        s.scroll(0.0, 20.0, 15);
        assert_eq!(s.top, 2, "with the 15 kept, a third row");
        s.scroll(-30.0, 0.0, 15);
        assert_eq!(s.top, 8, "never past the last slot");
        s.scroll(30.0, 0.0, 15);
        assert_eq!(s.top, 0, "nor before the first");
        // drawn at the top: rows 0-7 in view, the delete slot under them
        let mut cx = UiCx::bare(&vui, &mut r);
        s.draw(&mut cx, &chars, None, &mut reqs);
        let mid = |i: i32| {
            let r = slot_rect(i);
            [(r[0] + r[2]) as f32 / 2.0, (r[1] + r[3]) as f32 / 2.0]
        };
        assert_eq!(s.hits.at(mid(0)), Some(0));
        assert_eq!(s.hits.at(mid(8)), Some(16), "the delete slot's row");
        // a click on the third row: from the view's last row up to it
        let keys = s.point(mid(2), 15);
        assert_eq!((s.sel, keys.len()), (7, 5));
        for k in keys {
            s.key(k, true, 0, &chars, 3, &mut cues, &mut reqs);
        }
        assert_eq!((s.sel, s.top), (2, 0));
        // scrolled to the end and drawn: the rows are 8-15, a click picks 12
        s.scroll(-10.0, 0.0, 15);
        let mut cx = UiCx::bare(&vui, &mut r);
        s.draw(&mut cx, &chars, None, &mut reqs);
        assert_eq!(s.hits.at(mid(0)), Some(8));
        assert_eq!(s.hits.at(mid(7)), Some(15), "the empty slot in view");
        for k in s.point(mid(4), 15) {
            s.key(k, true, 0, &chars, 3, &mut cues, &mut reqs);
        }
        assert_eq!((s.sel, s.top), (12, 8), "C12 picked where it was shown");
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Select(12)], "played: the twelfth's slot");
        // deleting: from the top, no further than the fifteenth
        let mut d = CharSelect { cap: 20, sel: 16, ..Default::default() };
        d.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert!(d.deleting && d.sel == 0 && d.top == 0);
        for _ in 0..20 {
            d.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        }
        assert_eq!((d.sel, d.top), (14, 7));
        reqs.clear();
        d.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        d.key(136, true, 0, &chars, 3, &mut cues, &mut reqs);
        d.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Delete(14)]);
        // at twenty of twenty: no empty slot, the delete slot past the twentieth
        let full: Vec<CharRecord> = (0..20).map(|i| rec(&format!("F{i}"), 200 + i)).collect();
        let mut f = CharSelect { cap: 20, ..Default::default() };
        for _ in 0..25 {
            f.key(139, true, 0, &full, 3, &mut cues, &mut reqs);
        }
        assert_eq!((f.sel, f.top), (20, 12));
    }

    /// The scroll bar at the list's right takes the mouse (the owner's of
    /// 2026-11-16, "char sel the mouse is not able to use the scrollbar": it
    /// was drawn with no hit notes): a cap is an arrow, a row; the track
    /// above or below the thumb a view's worth; the thumb dragged follows
    /// the pointer and is let go with the button. The view moves, never the
    /// selection; nothing while busy; a trackpad's fractions of a notch add
    /// up. The control: with the game's eight there is no bar, and a press
    /// there does nothing.
    #[test]
    fn the_scroll_bar_takes_the_mouse() {
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut reqs = Vec::new();
        let x = 344.0;
        // the control: two characters, eight slots, no bar
        let few = vec![rec("A", 1), rec("B", 2)];
        let mut c = CharSelect::default();
        c.draw(&mut UiCx::bare(&vui, &mut r), &few, None, &mut reqs);
        assert_eq!(c.hits.at([x, 150.0]), None, "the control: no bar, no note");
        assert!(c.point([x, 150.0], 2).is_empty() && c.top == 0);
        // fifteen of twenty: sixteen slots, the first in view 0..=8
        let chars: Vec<CharRecord> = (0..15).map(|i| rec(&format!("C{i}"), 100 + i)).collect();
        let mut s = CharSelect { cap: 20, ..Default::default() };
        let mut draw = |s: &mut CharSelect| s.draw(&mut UiCx::bare(&vui, &mut r), &chars, None, &mut reqs);
        draw(&mut s);
        let b = s.bar.expect("a bar for sixteen slots");
        assert_eq!((b.y, b.h, b.at), (58, 238, 58));
        assert_eq!(s.hits.at([x, 150.0]), Some(HIT_BAR));
        // the down arrow, then the up
        assert!(s.point([x, 290.0], 15).is_empty(), "no key: the view moved itself");
        assert_eq!(s.top, 1);
        draw(&mut s);
        assert!(s.point([x, 60.0], 15).is_empty());
        assert_eq!(s.top, 0);
        // the track under the thumb: a view down (to the end), over it: back up
        draw(&mut s);
        s.point([x, 200.0], 15);
        assert_eq!(s.top, 8);
        draw(&mut s);
        assert_eq!(s.bar.unwrap().at, 58 + 238 - 15, "the thumb at the bar's foot");
        s.point([x, 150.0], 15);
        assert_eq!(s.top, 0);
        // the thumb taken 7 pixels under its top and dragged half its travel
        draw(&mut s);
        s.point([x, 65.0], 15);
        assert_eq!(s.top, 0, "a press on the thumb moves nothing");
        assert!(s.drag_to([x, 65.0 + 223.0 / 2.0], 15));
        assert_eq!(s.top, 4, "half way");
        assert!(s.drag_to([x, 400.0], 15));
        assert_eq!(s.top, 8, "past the foot: the end");
        assert!(s.drag_to([x, 0.0], 15));
        assert_eq!(s.top, 0, "past the head: the top");
        assert!(s.drag_to([500.0, 65.0 + 223.0], 15), "off the bar across, still held");
        assert_eq!(s.top, 8);
        assert!(s.release(), "the button let go");
        assert!(!s.drag_to([x, 65.0], 15) && s.top == 8, "let go: no drag");
        assert!(!s.release());
        assert_eq!(s.sel, 0, "the selection never moved");
        // busy (the Options box, a pending play): the bar does nothing
        draw(&mut s);
        s.busy = true;
        s.point([x, 60.0], 15);
        assert_eq!(s.top, 8);
        s.busy = false;
        // a trackpad's fifths of a notch: a row after five
        for _ in 0..4 {
            s.scroll(0.2, 0.0, 15);
        }
        assert_eq!(s.top, 8, "four fifths: not yet a row");
        s.scroll(0.2, 0.0, 15);
        assert_eq!(s.top, 7, "the fifth: a row toward the top");
    }

    /// Enter on a character: with Frontiers' bit the Options box first
    /// (Enter Game World plays it, busy), without it played at once; on an
    /// empty slot, creation; nothing while busy (a buzz).
    #[test]
    fn enter_plays_after_the_options_box() {
        let chars = vec![rec("A", 1)];
        let (mut cues, mut reqs) = (Vec::new(), Vec::new());
        let mut s = CharSelect::default();
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert!(s.choosing && reqs.is_empty());
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Select(0)]);
        assert!(s.busy);
        cues.clear();
        s.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(cues, vec![10], "busy: a buzz");
        let mut t = CharSelect::default();
        reqs.clear();
        t.key(134, true, 0, &chars, 1, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Select(0)], "the control: no expansion bit, no box");
        let mut u = CharSelect::default();
        reqs.clear();
        u.sel = 3;
        u.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(reqs, vec![Req::Select(3)], "an empty slot: creation");
        // Customize from the box: customise up with the keys
        let mut v = CharSelect::default();
        reqs.clear();
        v.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        v.key(139, true, 0, &chars, 3, &mut cues, &mut reqs);
        v.key(134, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(v.child, Some(Child::Cust));
    }

    /// A pointer on the slots: a slot moves the selection by its keys, the
    /// selected one presses ✕, the legend's glyphs their buttons; the
    /// control: no notes, nothing.
    #[test]
    fn a_pointer_picks_a_slot() {
        let chars = vec![rec("A", 1), rec("B", 2)];
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut s = CharSelect::default();
        let mut cx = UiCx::bare(&vui, &mut r);
        let mut reqs = Vec::new();
        s.draw(&mut cx, &chars, None, &mut reqs);
        let mid = |i: i32| {
            let r = slot_rect(i);
            [(r[0] + r[2]) as f32 / 2.0, (r[1] + r[3]) as f32 / 2.0]
        };
        assert_eq!(s.point(mid(3), 2), vec![key::DOWN, key::DOWN, key::DOWN]);
        assert_eq!(s.point(mid(0), 2), vec![key::CROSS]);
        assert_eq!(s.point([60.0, 375.0], 2), vec![key::CROSS], "the ✕ glyph");
        s.hits.clear();
        assert!(s.point(mid(3), 2).is_empty(), "the control");
    }

    /// Moving the highlighted character (`charorder`): L1 and Shift+Up a
    /// place up, R1 and Shift+Down down, a bump at either end; nothing moves
    /// with the Options box up (its arrows are its own), while deleting, or
    /// for a character being made; the control: the plain arrows move the
    /// selection, not the character.
    #[test]
    fn l1_r1_and_shift_move_the_highlighted_character() {
        let chars = vec![rec("A", 1), rec("B", 2), rec("C", 3)];
        let mut s = CharSelect { sel: 1, ..Default::default() };
        let (mut cues, mut reqs) = (Vec::new(), Vec::new());
        for k in [key::L1, MOVE_UP] {
            s.key(k, true, 0, &chars, 3, &mut cues, &mut reqs);
        }
        for k in [key::R1, MOVE_DOWN] {
            s.key(k, true, 0, &chars, 3, &mut cues, &mut reqs);
        }
        assert_eq!(reqs, vec![Req::Move(1, 0), Req::Move(1, 0), Req::Move(1, 2), Req::Move(1, 2)]);
        assert_eq!((s.sel, &cues[..]), (1, &[11, 11, 11, 11][..]), "the client moves the selection with it");
        s.key(key::L1, false, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!(reqs.len(), 4, "a key let go does nothing");
        // the ends
        let (mut cues, mut reqs) = (Vec::new(), Vec::new());
        s.sel = 0;
        s.key(key::L1, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.sel = 2;
        s.key(MOVE_DOWN, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.sel = 5;
        s.key(key::R1, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!((&reqs[..], &cues[..]), (&[][..], &[9, 9, 9][..]), "the top, the bottom, an empty slot");
        // the control: the plain arrows move the selection
        s.sel = 1;
        s.key(19, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!((s.sel, reqs.len()), (0, 0));
        // the Options box: Shift+Down is its own Down, L1 nothing
        s.sel = 1;
        s.choosing = true;
        s.key(MOVE_DOWN, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!((s.choice, s.sel, reqs.len()), (1, 1, 0));
        s.key(key::L1, true, 0, &chars, 3, &mut cues, &mut reqs);
        assert_eq!((s.choice, reqs.len()), (1, 0));
        s.choosing = false;
        // deleting, and a character being made: refused
        s.deleting = true;
        s.key(key::L1, true, 0, &chars, 3, &mut cues, &mut reqs);
        s.deleting = false;
        let making = vec![rec("A", 1), rec("B", 2), CharRecord { server_id: -1, ..Default::default() }];
        s.making = true;
        s.key(key::R1, true, 0, &making, 3, &mut cues, &mut reqs);
        assert!(reqs.is_empty());
        assert_eq!(&cues[cues.len() - 2..], &[10, 10]);
    }

    /// The keys' codes: Shift with Up or Down is a move, the arrows
    /// themselves for every other window (`plain`); the control: no Shift, or
    /// another key, as it was.
    #[test]
    fn shift_up_and_down_are_their_own_codes() {
        assert_eq!((shifted(19, true), shifted(20, true)), (MOVE_UP, MOVE_DOWN));
        assert_eq!((shifted(19, false), shifted(20, false), shifted(17, true), shifted(13, true)), (19, 20, 17, 13), "the control");
        assert_eq!((plain(MOVE_UP), plain(MOVE_DOWN), plain(19), plain(key::L1)), (19, 20, 19, key::L1));
        assert!(![MOVE_UP, MOVE_DOWN].iter().any(|k| (0..148).contains(k)), "past the keyboard's and the pad's");
        assert_eq!((crate::pregame::host::key_code("shift+up"), crate::pregame::host::key_code("shift+down")), (Some(MOVE_UP), Some(MOVE_DOWN)));
    }

    /// The mouse and a finger: the arrows at the highlighted character's
    /// bar's right press L1 (its upper half) and R1 (its lower), and so do
    /// the legend's Move glyphs; the rest of the bar still presses ✕; the
    /// control: no arrows on another slot, nor with a delete pending.
    #[test]
    fn the_arrows_and_the_legend_move_by_pointer() {
        crate::settings::testing::reset(false);
        let chars = vec![rec("A", 1), rec("B", 2), rec("C", 3)];
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut s = CharSelect { sel: 1, ..Default::default() };
        let mut reqs = Vec::new();
        s.draw(&mut UiCx::bare(&vui, &mut r), &chars, None, &mut reqs);
        let [_, y0, x1, y1] = slot_rect(1);
        let x = (x1 - 6) as f32;
        assert_eq!(s.point([x, (y0 + 4) as f32], 3), vec![key::L1], "the upper arrow");
        assert_eq!(s.point([x, (y1 - 4) as f32], 3), vec![key::R1], "the lower");
        assert_eq!(s.point([100.0, ((y0 + y1) / 2) as f32], 3), vec![key::CROSS], "the name: ✕");
        let [_, y0, _, y1] = slot_rect(2);
        assert_eq!(s.point([x, ((y0 + y1) / 2) as f32], 3), vec![key::DOWN], "the control: another slot's right end selects it");
        // the legend: its Move glyphs
        let legend: Vec<i32> = (15..335).step_by(2).filter_map(|x| s.hits.at([x as f32, 375.0])).collect();
        assert!(legend.contains(&HIT_UP) && legend.contains(&HIT_DOWN), "{legend:?}");
        let up_x = (15..335).find(|&x| s.hits.at([x as f32, 375.0]) == Some(HIT_UP)).unwrap();
        assert_eq!(s.point([up_x as f32, 375.0], 3), vec![key::L1]);
        // deleting: no arrows on the list
        s.deleting = true;
        s.draw(&mut UiCx::bare(&vui, &mut r), &chars, None, &mut reqs);
        let [_, y0, x1, _] = slot_rect(1);
        assert_ne!(s.hits.at([(x1 - 6) as f32, (y0 + 4) as f32]), Some(HIT_UP), "the control");
    }

    /// The dots after a pending line: one more every 15 of the game's
    /// frames, so the same at any display rate (the windows draw on the
    /// game's frames: `Ctx::game_frame`).
    #[test]
    fn the_dots_step_on_the_games_frames() {
        for hz in [30.0, 165.0] {
            let mut f = crate::frames::Frames::default();
            let mut s = CharSelect::default();
            let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
            let mut seen = Vec::new();
            for k in 0..(hz as usize * 2) {
                if f.due(k as f64 * 1000.0 / hz) {
                    let mut cx = UiCx::bare(&vui, &mut r);
                    s.draw(&mut cx, &[], None, &mut Vec::new());
                    seen.push(s.dots);
                }
            }
            // two seconds: 60 of the game's frames, the dots changing every 15
            assert!((59..=61).contains(&seen.len()), "{hz} Hz: {}", seen.len());
            let changes = seen.windows(2).filter(|w| w[0] != w[1]).count();
            assert_eq!(changes, 3, "{hz} Hz");
        }
    }

    /// The delete row's plate (atlas 91) covers the view's viewport, where
    /// the figure is drawn, and nothing else: not the list's right end nor
    /// the view frame's left post (the game's (320, 47) did), and to the
    /// viewport's right edge (the game's left the last 36 columns open). Its
    /// tiles are what the delete row draws beyond a highlighted character's
    /// row, in a 4:3 window and a wide one alike (the plate is in the frame's
    /// coordinates, as the viewport is).
    #[test]
    fn the_delete_rows_plate_covers_the_view() {
        let chars = vec![rec("A", 1)];
        let vui = crate::startmenu::posts::vui();
        for side in [0, 106] {
            let drawn = |sel: i32| {
                let mut r = crate::pointer::testing::Wide::new(side);
                let mut cx = UiCx::bare(&vui, &mut r);
                let mut cs = CharSelect { sel, ..Default::default() };
                cs.draw(&mut cx, &chars, None, &mut Vec::new());
                r.2
            };
            let (character, delete) = (drawn(0), drawn(8));
            let plate: Vec<_> = delete.iter().filter(|b| !character.contains(b)).copied().collect();
            assert!(!plate.is_empty(), "the delete row draws its plate");
            let lo = plate.iter().fold([i32::MAX; 2], |a, b| [a[0].min(b.1[0]), a[1].min(b.1[1])]);
            let hi = plate.iter().fold([i32::MIN; 2], |a, b| [a[0].max(b.1[0] + b.2[0]), a[1].max(b.1[1] + b.2[1])]);
            let [x0, y0, x1, y1] = VIEWPORT;
            assert_eq!((lo, hi), ([x0, y0], [x1 + 1, y1 + 1]), "side {side}: the plate is the viewport");
        }
    }

    /// In a window wider than 4:3 (F3 20261023-033942) the list's open left
    /// edge is closed by a post as tall as the view's frame, studded as that
    /// frame's sides are (`close_edges`); the right edge, the view's own
    /// frame, gets none. A 4:3 window draws no post (the control), and what
    /// else either draws is the same.
    #[test]
    fn a_wide_window_closes_the_lists_left_edge() {
        let chars = vec![rec("A", 1)];
        let vui = crate::startmenu::posts::vui();
        let drawn = |side: i32| {
            let mut r = crate::pointer::testing::Wide::new(side);
            let mut cx = UiCx::bare(&vui, &mut r);
            CharSelect::default().draw(&mut cx, &chars, None, &mut Vec::new());
            r.2
        };
        let (tv, wide) = (drawn(0), drawn(106));
        let added: Vec<_> = wide.iter().filter(|b| !tv.contains(b)).copied().collect();
        assert_eq!(added, crate::startmenu::posts::made_at(render::ui::Anchor::Middle, PANEL, false, [true, false]));
        let rest: Vec<_> = wide.iter().filter(|b| !added.contains(b)).copied().collect();
        assert_eq!(rest, tv);
    }
}
