//! One-Handed Mode (Extended > Accessibility > One-Handed; jibrish,
//! 2026-12-26: "support players with 1 hand with a new control scheme just for
//! them in our disability options"). The client's own, off until a layout is
//! picked; off, nothing here is asked and every input is what it was.
//!
//! What it is held to: nothing in play needs two inputs at once, a long hold
//! (the walk and the steering aside) or fast pressing, and a fight needs five
//! inputs at most: move, the next target, the Smart Button, Go To Target and
//! the Action Menu.
//!
//! - A layout ([`Layout`]) is a set of keys and buttons of its own
//!   ([`preset`]), kept in its own file (`Layout::file`), never in
//!   `keys.opt`: while it is on the Controls page shows and changes that set,
//!   and off, the player's own keys are back as they were
//!   (`settings::with_binds`).
//! - With a window up the same hand works it: the layout's walk keys (or the
//!   right stick) are the d-pad, the Smart Button accepts, the Action Menu's
//!   button goes back ([`window_key`], [`PadHand`]). A line being typed is
//!   never touched.
//! - Holds are taps: the attack's button is a toggle, and the chat box's
//!   history opens at one press and closes at the next.
//! - Play's half (the Smart Button, Go To Target, the Action Menu, the button
//!   strip) is `onehandplay`.

use crate::binds::{Binds, bit_index, row_named};
use crate::input::{Report, bit};
use std::fmt::Write;

/// The new rows' own keys (`binds::ROWS`): names no keyboard's key has, so
/// each does nothing until a layout (or the player, on the Controls page)
/// puts a key or a button on its row.
pub const SMART: &str = "one-hand smart";
pub const ACTIONS: &str = "one-hand actions";
pub const GO: &str = "one-hand go";
pub const STEER: &str = "one-hand steer";

/// Whether `name` is one of those, which no page shows as a key.
pub fn inner(name: &str) -> bool {
    name.starts_with("one-hand ")
}

// ---- the options --------------------------------------------------------------

pub const LAYOUT: i32 = 680;
pub const BUTTON: i32 = 681;
pub const BARS: i32 = 682;
pub const HEAL: i32 = 683;
pub const ATTACK: i32 = 684;
pub const REACH: i32 = 685;
pub const STRIP: i32 = 686;
pub const SIZE: i32 = 687;
pub const HISTORY: i32 = 688;
/// The page's rows, in order.
pub const ITEMS: &[i32] = &[LAYOUT, BUTTON, BARS, HEAL, ATTACK, REACH, STRIP, SIZE, HISTORY];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Off,
    Mouse,
    /// the keyboard's left side: W A S D
    LeftKeys,
    /// its right side, for a keyboard with no number pad: I J K L
    RightKeys,
    NumberPad,
    /// the controller's left half: its stick, the d-pad, L1, L2, L3, Select
    LeftPad,
    /// its right half, the right stick walking
    RightPad,
}

impl Layout {
    pub const ALL: [Layout; 7] = [Layout::Off, Layout::Mouse, Layout::LeftKeys, Layout::RightKeys, Layout::NumberPad, Layout::LeftPad, Layout::RightPad];

    pub fn label(self) -> &'static str {
        match self {
            Layout::Off => "Off",
            Layout::Mouse => "Mouse",
            Layout::LeftKeys => "Left Keys",
            Layout::RightKeys => "Right Keys",
            Layout::NumberPad => "Number Pad",
            Layout::LeftPad => "Left Controller",
            Layout::RightPad => "Right Controller",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Layout::Off => "off",
            Layout::Mouse => "mouse",
            Layout::LeftKeys => "leftkeys",
            Layout::RightKeys => "rightkeys",
            Layout::NumberPad => "numberpad",
            Layout::LeftPad => "leftpad",
            Layout::RightPad => "rightpad",
        }
    }

    /// Where its keys and buttons are kept, once the player changed them.
    pub fn file(self) -> String {
        format!("keys-onehand-{}.opt", self.key())
    }

    pub fn on(self) -> bool {
        self != Layout::Off
    }

    /// A keyboard's layout: A and D (or the keys in their place) turn, since
    /// no other hand is on the camera.
    pub fn keyboard(self) -> bool {
        matches!(self, Layout::LeftKeys | Layout::RightKeys | Layout::NumberPad)
    }

    pub fn pad(self) -> bool {
        matches!(self, Layout::LeftPad | Layout::RightPad)
    }

    /// The side the hand is on, where the button strip goes unless moved.
    pub fn left(self) -> bool {
        matches!(self, Layout::LeftKeys | Layout::LeftPad)
    }
}

/// Which bars the Smart Button uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bars {
    #[default]
    All,
    First,
    FirstTwo,
}

/// Where Go To Target stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    /// by the character's class
    #[default]
    Auto,
    Close,
    Spell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub layout: Layout,
    /// the Smart Button only shows the next ability and casts nothing
    pub show_only: bool,
    pub bars: Bars,
    /// below this percent of its hit points a friend is healed
    pub heal: u8,
    /// the Smart Button starts the attack on a target in reach
    pub attack: bool,
    pub reach: Reach,
    /// the button strip is drawn
    pub strip: bool,
    /// its size, percent
    pub size: u16,
    /// the chat box's history is held, as without the mode
    pub hold_history: bool,
}

pub const HEAL_MIN: u8 = 20;
pub const HEAL_MAX: u8 = 90;
pub const SIZE_MIN: u16 = 100;
pub const SIZE_MAX: u16 = 250;
const SIZE_STEP: u16 = 25;

impl Default for Settings {
    fn default() -> Self {
        Settings { layout: Layout::Off, show_only: false, bars: Bars::All, heal: 50, attack: true, reach: Reach::Auto, strip: true, size: 125, hold_history: false }
    }
}

pub fn current() -> Settings {
    crate::settings::client().onehand
}

pub fn on() -> bool {
    current().layout.on()
}

thread_local! {
    /// the layout there was when the options opened, while they are up
    static BEFORE: std::cell::Cell<Option<Layout>> = const { std::cell::Cell::new(None) };
}

/// The options are up, or not: until they close, the hand that opened them
/// goes on working them, whatever layout is stepped through (`hand`).
pub fn options_up(up: bool) {
    BEFORE.with(|b| b.set(if up { b.get().or(Some(current().layout)) } else { None }));
}

/// The options, or a box they opened, are up as this last heard.
pub fn options_are_up() -> bool {
    BEFORE.with(|b| b.get()).is_some()
}

/// The layout whose keys and buttons are read now.
pub fn hand() -> Layout {
    BEFORE.with(|b| b.get()).unwrap_or_else(|| current().layout)
}

/// Whether a line is typed on the screen's keyboard: a mouse, half a
/// controller and a number pad have no letters.
pub fn screen_keyboard() -> bool {
    matches!(hand(), Layout::Mouse | Layout::NumberPad | Layout::LeftPad | Layout::RightPad)
}

/// A number pad's key while a line is typed (`screen_keyboard`), as the pad's
/// key of the edit box: the way over the letters, one typed, one taken back,
/// a space, the line sent or left.
pub fn number_pad_types(name: &str) -> Option<i32> {
    Some(match name {
        "num8" => 138,
        "num5" | "num2" => 139,
        "num4" => 136,
        "num6" => 137,
        "num0" => 134,
        "num+" => 133,
        "num." => 135,
        "num/" | "num-" => 27,
        _ => return None,
    })
}

/// One of `all` a step from `now`, round the end.
fn step<T: Copy + PartialEq>(all: &[T], now: T, d: i32) -> T {
    let n = all.len() as i32;
    let i = all.iter().position(|&a| a == now).unwrap_or(0) as i32;
    all[(i + d.signum()).rem_euclid(n) as usize]
}

impl Settings {
    pub fn item(item: i32) -> bool {
        ITEMS.contains(&item)
    }

    pub fn value(&self, item: i32) -> String {
        let on_off = |v| if v { "On" } else { "Off" }.to_string();
        match item {
            LAYOUT => self.layout.label().into(),
            BUTTON => if self.show_only { "Shows Next" } else { "Casts" }.into(),
            BARS => match self.bars { Bars::All => "All Shown", Bars::First => "Bar 1", Bars::FirstTwo => "Bars 1 and 2" }.into(),
            HEAL => format!("{}%", self.heal),
            ATTACK => on_off(self.attack),
            REACH => match self.reach { Reach::Auto => "Auto", Reach::Close => "Close", Reach::Spell => "Spell Range" }.into(),
            STRIP => on_off(self.strip),
            SIZE => format!("{}%", self.size),
            HISTORY => if self.hold_history { "Hold" } else { "Tap" }.into(),
            _ => String::new(),
        }
    }

    /// A row moved a step (`d`'s sign); false at a slider's end.
    pub fn change(&mut self, item: i32, d: i32) -> bool {
        let was = *self;
        match item {
            LAYOUT => self.layout = step(&Layout::ALL, self.layout, d),
            BUTTON => self.show_only = !self.show_only,
            BARS => self.bars = step(&[Bars::All, Bars::First, Bars::FirstTwo], self.bars, d),
            HEAL => self.heal = (i32::from(self.heal) + d.signum() * 5).clamp(HEAL_MIN.into(), HEAL_MAX.into()) as u8,
            ATTACK => self.attack = !self.attack,
            REACH => self.reach = step(&[Reach::Auto, Reach::Close, Reach::Spell], self.reach, d),
            STRIP => self.strip = !self.strip,
            SIZE => self.size = (i32::from(self.size) + d.signum() * i32::from(SIZE_STEP)).clamp(SIZE_MIN.into(), SIZE_MAX.into()) as u16,
            HISTORY => self.hold_history = !self.hold_history,
            _ => {}
        }
        *self != was
    }

    /// The lines `client.opt` keeps: what is not the default.
    pub fn save(&self, out: &mut String) {
        let d = Settings::default();
        let mut line = |k: &str, v: &str| {
            let _ = writeln!(out, "onehand.{k}={v}");
        };
        if self.layout != d.layout {
            line("layout", self.layout.key());
        }
        if self.show_only {
            line("button", "shows");
        }
        match self.bars {
            Bars::All => {}
            Bars::First => line("bars", "1"),
            Bars::FirstTwo => line("bars", "2"),
        }
        if self.heal != d.heal {
            line("heal", &self.heal.to_string());
        }
        if !self.attack {
            line("attack", "off");
        }
        match self.reach {
            Reach::Auto => {}
            Reach::Close => line("reach", "close"),
            Reach::Spell => line("reach", "spell"),
        }
        if !self.strip {
            line("strip", "off");
        }
        if self.size != d.size {
            line("size", &self.size.to_string());
        }
        if self.hold_history {
            line("history", "hold");
        }
    }

    /// A line `save` wrote (its key past `onehand.`); one not understood
    /// changes nothing.
    pub fn load(&mut self, key: &str, value: &str) {
        match key {
            "layout" => {
                if let Some(&l) = Layout::ALL.iter().find(|l| l.key() == value) {
                    self.layout = l;
                }
            }
            "button" => self.show_only = value == "shows",
            "bars" => self.bars = match value { "1" => Bars::First, "2" => Bars::FirstTwo, _ => Bars::All },
            "heal" => if let Ok(v) = value.parse::<u8>() { self.heal = v.clamp(HEAL_MIN, HEAL_MAX) },
            "attack" => self.attack = value != "off",
            "reach" => self.reach = match value { "close" => Reach::Close, "spell" => Reach::Spell, _ => Reach::Auto },
            "strip" => self.strip = value != "off",
            "size" => if let Ok(v) = value.parse::<u16>() { self.size = v.clamp(SIZE_MIN, SIZE_MAX) },
            "history" => self.hold_history = value == "hold",
            _ => {}
        }
    }
}

// ---- the layouts --------------------------------------------------------------

/// A layout's keys and buttons before the player changes any.
pub fn preset(layout: Layout) -> Binds {
    let mut b = Binds::default();
    let keys: &[(&str, &str)] = match layout {
        Layout::Off => &[],
        // the wheel's click steers with nothing held; the side buttons are
        // the thumb's. A mouse with neither has the strip
        Layout::Mouse => &[("smart_button", "mouse4"), ("next_target", "mouse5"), ("steering_lock", "mouse3")],
        Layout::LeftKeys => &[
            ("smart_button", "space"), ("action_menu", "q"), ("go_to_target", "f"), ("talk", "e"), ("use", "r"), ("jump", "v"),
        ],
        Layout::RightKeys => &[
            ("walk_forward", "i"), ("walk_back", "k"), ("walk_left", "j"), ("walk_right", "l"),
            ("smart_button", "space"), ("next_target", "o"), ("action_menu", "u"), ("go_to_target", "p"),
            ("talk", "n"), ("autorun", "m"), ("jump", "h"), ("clear_target", "."),
        ],
        Layout::NumberPad => &[
            ("walk_forward", "num8"), ("walk_back", "num5"), ("walk_left", "num4"), ("walk_right", "num6"),
            ("smart_button", "num0"), ("next_target", "num+"), ("action_menu", "num/"), ("go_to_target", "num9"),
            ("talk", "num7"), ("autorun", "num*"), ("jump", "num."), ("clear_target", "num-"),
        ],
        Layout::LeftPad | Layout::RightPad => &[],
    };
    for &(row, key) in keys {
        b.bind_key(row_named(row).expect("a layout's row"), key);
    }
    let (rows, fields): (&[(&str, u16)], &[(u16, u16)]) = match layout {
        // (the field, the button it is put on): R1's next target on L1, □'s
        // talk on the d-pad's down, ✕'s attack on its left, △ on its right,
        // L3's autorun on Select
        Layout::LeftPad => (
            &[("smart_button", bit::L2), ("action_menu", bit::L3), ("go_to_target", bit::UP)],
            &[(bit::R1, bit::L1), (bit::SQUARE, bit::DOWN), (bit::CROSS, bit::LEFT), (bit::TRIANGLE, bit::RIGHT), (bit::L3, bit::SELECT)],
        ),
        // R1, □, ✕ and Start are the hand's own already; ○ runs on
        Layout::RightPad => (&[("smart_button", bit::R2), ("action_menu", bit::R3), ("go_to_target", bit::TRIANGLE)], &[(bit::L3, bit::CIRCLE)]),
        _ => (&[], &[]),
    };
    for &(row, button) in rows {
        b.bind_row_button(row_named(row).expect("a layout's row"), bit_index(button).expect("one button"));
    }
    for &(field, button) in fields {
        b.bind_button(bit_index(field).expect("one field"), bit_index(button).expect("one button"));
    }
    b.drop_inner_keys();
    b
}

/// The number pad's key by its place, while its layout is on: its digits are
/// the top row's to every other layout.
pub fn number_pad_name(code: winit::keyboard::KeyCode) -> Option<&'static str> {
    use winit::keyboard::KeyCode as C;
    Some(match code {
        C::Numpad0 => "num0",
        C::Numpad1 => "num1",
        C::Numpad2 => "num2",
        C::Numpad3 => "num3",
        C::Numpad4 => "num4",
        C::Numpad5 => "num5",
        C::Numpad6 => "num6",
        C::Numpad7 => "num7",
        C::Numpad8 => "num8",
        C::Numpad9 => "num9",
        C::NumpadAdd => "num+",
        C::NumpadSubtract => "num-",
        C::NumpadMultiply => "num*",
        C::NumpadDivide => "num/",
        C::NumpadDecimal => "num.",
        // (its Enter stays Enter: the chat line in play, a box's OK)
        _ => return None,
    })
}

/// Defaults on the Controls page: the layout as it comes, the macros kept
/// but for a trigger on one of its keys.
pub fn defaults(layout: Layout, now: &Binds) -> Binds {
    let mut d = preset(layout);
    let free = |k: &str| (0..crate::binds::ROWS.len()).all(|r| d.key(r) != Some(k));
    let mut macros = now.controls_defaults().macros;
    for m in &mut macros {
        m.triggers.retain(|t| t.iter().all(|i| !matches!(i, crate::binds::Input::Key(k) if !free(k))));
    }
    d.macros = macros;
    d
}

/// With a window up (or the map, or the Action Menu), what a layout's key is
/// there: the walk's keys the arrows, the Smart Button's ✕ (E), the Action
/// Menu's Escape, the talk's □ (Q). None: the key is itself. The keys are
/// `b`'s, so a key the player moved works the windows from where it is.
pub fn window_key(layout: Layout, b: &Binds, name: &str) -> Option<&'static str> {
    if !layout.on() {
        return None;
    }
    const AS: [(&str, &str); 9] = [
        ("walk_forward", "up"), ("walk_back", "down"), ("walk_left", "left"), ("walk_right", "right"),
        ("smart_button", "e"), ("action_menu", "escape"), ("talk", "q"), ("next_target", "tab"), ("go_to_target", "pagedown"),
    ];
    // the mouse points at a window by itself, and its wheel scrolls it
    if layout == Layout::Mouse || layout.pad() {
        return None;
    }
    let row = AS.iter().find(|(r, _)| row_named(r).and_then(|r| b.profile_key(r, crate::binds::pc_shortcuts()).or_else(|| b.key(r))) == Some(name));
    row.map(|&(_, to)| to)
}

/// A half controller's inputs, before the player's buttons (`binds`): the
/// right half's stick walks, and with a window up the hand's buttons are the
/// window's (`frame`).
#[derive(Clone, Copy, Debug, Default)]
pub struct PadHand {
    window: bool,
    /// the buttons held as a window came or went: nothing until let go, so
    /// the press that opened a window does not press in it
    held_over: u16,
    /// the stick's ways pushed far enough to be the d-pad's
    ways: u16,
    /// a page awaits a button, and those down as it began or ended to: the
    /// press that asked for it is not the one it takes
    capturing: bool,
    over: u16,
}

/// The stick is the d-pad's way past the first, until it is back within the
/// second, so a shaking hand at the edge does not repeat it.
const WAY_ON: f32 = 0.6;
const WAY_OFF: f32 = 0.35;

impl PadHand {
    /// Before `frame` and before a page's capture (`binds::PadEdge`), which
    /// read the hand's buttons as different ones.
    pub fn capture(&mut self, layout: Layout, report: &mut Report, capturing: bool) {
        if !layout.pad() {
            (self.capturing, self.over) = (capturing, 0);
            return;
        }
        if capturing != self.capturing {
            self.capturing = capturing;
            self.over = report.buttons;
        }
        self.over &= report.buttons;
        report.buttons &= !self.over;
    }

    /// `report` as the layout has it; `window`: a window is up; `map`: it is
    /// the map, zoomed by R1 and L1, one of which each half lacks. True when
    /// the buttons are the game's own then, not the layout's.
    pub fn frame(&mut self, layout: Layout, report: &mut Report, window: bool, map: bool) -> bool {
        if !layout.pad() {
            *self = PadHand { capturing: self.capturing, ..PadHand::default() };
            return false;
        }
        if window != self.window {
            self.window = window;
            self.held_over = report.buttons;
        }
        self.held_over &= report.buttons;
        report.buttons &= !self.held_over;
        // rx, ry, lx, ly
        let [rx, ry, lx, ly] = report.sticks;
        let stick = if layout == Layout::RightPad { [rx, ry] } else { [lx, ly] };
        report.sticks = if layout == Layout::RightPad { [0.0, 0.0, rx, ry] } else { [0.0, 0.0, lx, ly] };
        if !window {
            self.ways = 0;
            return false;
        }
        report.sticks = [0.0; 4];
        let mut ways = 0;
        for (v, way) in [(-stick[1], bit::UP), (stick[1], bit::DOWN), (-stick[0], bit::LEFT), (stick[0], bit::RIGHT)] {
            let edge = if self.ways & way != 0 { WAY_OFF } else { WAY_ON };
            if v > edge {
                ways |= way;
            }
        }
        // one way at a time: the one already pushed
        if ways.count_ones() > 1 {
            ways = if self.ways & ways != 0 { self.ways & ways } else { ways & (bit::UP | bit::DOWN) };
        }
        self.ways = ways;
        let swaps: &[(u16, u16)] = if layout == Layout::RightPad {
            if map { &[(bit::R2, bit::CROSS), (bit::R3, bit::TRIANGLE), (bit::START, bit::L1)] } else { &[(bit::R2, bit::CROSS), (bit::R3, bit::TRIANGLE)] }
        } else if map {
            &[(bit::L2, bit::CROSS), (bit::L3, bit::TRIANGLE), (bit::UP, bit::R1), (bit::DOWN, bit::L1)]
        } else {
            &[(bit::L2, bit::CROSS), (bit::L3, bit::TRIANGLE), (bit::SELECT, bit::SQUARE)]
        };
        let was = report.buttons;
        for &(from, to) in swaps {
            if was & from != 0 {
                report.buttons = report.buttons & !from | to;
            }
        }
        report.buttons |= ways;
        true
    }
}

// ---- the Smart Button's presses ------------------------------------------------

/// A press counts when none came for this long before it.
pub const APART_MS: i64 = 400;
/// How long the button goes on by itself, and from when it says so.
const RUN_MS: i64 = 180_000;
const SOON_MS: i64 = 30_000;
/// What it says is shown this long after a press.
const USED_MS: i64 = 20_000;
/// A walk this far starts that again.
const STRIDE: f32 = 10.0;
/// The wait after a wrong way.
const AGAIN_MS: i64 = 10_000;

/// The four ways, as the HUD writes them.
pub const WAYS: [&str; 4] = ["Up", "Down", "Left", "Right"];

/// What the HUD shows over the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// a way to press (an index of [`WAYS`])
    Way(usize),
    Walk,
}

/// The Smart Button's presses on a server that limits auto-cast: which of
/// them count. A server without limits asks nothing of this.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    last: Option<i64>,
    from: Option<i64>,
    at: Option<[f32; 3]>,
    way: Option<usize>,
    tries: u8,
    wait: i64,
    /// when the Smart Button or Go To Target was last asked for
    used: Option<i64>,
}

impl Pace {
    /// A press at `ms`: whether it counts.
    pub fn press(&mut self, ms: i64) -> bool {
        self.used = Some(ms);
        self.last.replace(ms).is_none_or(|t| ms - t >= APART_MS) && !self.resting(ms)
    }

    /// The share of the wait since the last press still to go, for the ring.
    pub fn wait(&self, ms: i64) -> f32 {
        self.last.map_or(0.0, |t| ((APART_MS - (ms - t)) as f32 / APART_MS as f32).clamp(0.0, 1.0))
    }

    /// Go To Target asked at `ms`: whether it goes.
    pub fn go(&mut self, ms: i64) -> bool {
        self.used = Some(ms);
        !self.resting(ms)
    }

    pub fn resting(&self, ms: i64) -> bool {
        self.from.is_some_and(|f| ms - f >= RUN_MS)
    }

    fn renew(&mut self, ms: i64) {
        *self = Pace { last: self.last, from: Some(ms), at: self.at, used: self.used, ..Default::default() };
    }

    /// A frame with the player at `at`, `led` there by something other than
    /// its own hand (Go To Target, a follow, the server); `pick` a number
    /// for the way. Entering the world and a change of zone are a start.
    pub fn frame(&mut self, ms: i64, at: [f32; 3], led: bool, pick: u32) {
        let far = |a: [f32; 3]| glam::Vec3::from(a).distance(glam::Vec3::from(at));
        if self.from.is_none() {
            self.at = Some(at);
            self.renew(ms);
        }
        match self.at {
            Some(a) if !led && far(a) < STRIDE => {}
            Some(a) if !led && far(a) < STRIDE * 4.0 => {
                self.at = Some(at);
                self.renew(ms);
            }
            _ => self.at = Some(at),
        }
        if self.cue_due(ms) && self.way.is_none() {
            self.way = Some(pick as usize % 4);
        }
    }

    #[cfg(test)]
    pub fn asked(&mut self, ms: i64) {
        self.from = Some(ms - RUN_MS);
        self.used = Some(ms);
    }

    fn cue_due(&self, ms: i64) -> bool {
        self.from.is_some_and(|f| ms - f >= RUN_MS - SOON_MS)
    }

    pub fn cue(&self, ms: i64) -> Option<Cue> {
        if !self.cue_due(ms) || self.used.is_none_or(|u| ms - u > USED_MS) {
            return None;
        }
        if self.tries >= 2 {
            return Some(Cue::Walk);
        }
        self.way.filter(|_| ms >= self.wait).map(Cue::Way)
    }

    /// Way `w` pressed, or its arrow clicked.
    pub fn way(&mut self, w: usize, ms: i64, pick: u32) {
        let Some(Cue::Way(asked)) = self.cue(ms) else { return };
        if w == asked {
            self.renew(ms);
        } else {
            self.tries += 1;
            self.wait = ms + AGAIN_MS;
            self.way = Some(pick as usize % 4);
        }
    }
}

// ---- what the HUD draws ---------------------------------------------------------

/// What a click on one of the mode's buttons is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// a key of the default layout, pressed and let go (`binds::ROWS`)
    Key(&'static str),
    Follow,
    Clear,
    /// a key held a moment: a camera's turn, a step
    Hold(&'static str),
    /// an ability bar's or an item bar's slot (`Play::bar_slot_key`)
    Slot(u8, u8),
    /// an ability the Smart Button uses, or leaves alone
    Use(i64),
    Page(i8),
    Close,
    Way(u8),
}

/// One button.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub label: String,
    /// on (autorun running, the attack going), written as well as coloured
    pub on: bool,
    /// it would do something now
    pub ready: bool,
    pub press: Press,
}

impl Tile {
    pub fn new(label: impl Into<String>, press: Press) -> Tile {
        Tile { label: label.into(), on: false, ready: true, press }
    }

    pub fn lit(self, on: bool) -> Tile {
        Tile { on, ..self }
    }

    pub fn ready(self, ready: bool) -> Tile {
        Tile { ready, ..self }
    }
}

/// The Action Menu up: ten buttons in two rows, then the page's and Close.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Menu {
    pub title: String,
    pub tiles: Vec<Option<Tile>>,
    /// the button the keys are on (`menu_move`)
    pub sel: usize,
}

pub const ACROSS: usize = 5;
pub const TILES: usize = 2 * ACROSS;
/// The third row's buttons, after the tiles.
pub const FOOT: [(&str, Press); 3] = [("< Page", Press::Page(-1)), ("Page >", Press::Page(1)), ("Close", Press::Close)];

/// The button a way (an index of [`WAYS`]) goes to from `sel`.
pub fn menu_move(sel: usize, way: usize) -> usize {
    let (row, col) = if sel < TILES { (sel / ACROSS, sel % ACROSS) } else { (2, sel - TILES) };
    let across = |r: usize| if r == 2 { FOOT.len() } else { ACROSS };
    let (row, col) = match way {
        0 | 1 => {
            let to = (row + if way == 0 { 2 } else { 1 }) % 3;
            // the nearest over or under it
            let over = (col as f32 + 0.5) * across(to) as f32 / across(row) as f32;
            (to, (over as usize).min(across(to) - 1))
        }
        2 => (row, (col + across(row) - 1) % across(row)),
        _ => (row, (col + 1) % across(row)),
    };
    row * ACROSS + col
}

/// The mode's part of the HUD.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// the button strip (Extended's On-Screen Buttons): the first across the
    /// top, the rest two and two
    pub strip: Vec<Tile>,
    /// the wait between two presses still to go, 0 to 1
    pub wait: f32,
    pub cue: Option<Cue>,
    pub menu: Option<Menu>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_the_default_and_keeps_no_line() {
        let s = Settings::default();
        assert!(!s.layout.on());
        let mut out = String::new();
        s.save(&mut out);
        assert_eq!(out, "", "nothing kept");
        assert_eq!(preset(Layout::Off), Binds::default(), "no key moved");
    }

    #[test]
    fn every_choice_is_kept_and_read_back() {
        let mut s = Settings::default();
        for &item in ITEMS {
            for _ in 0..3 {
                assert!(s.change(item, 1) || matches!(item, HEAL | SIZE), "{item}");
                let mut text = String::new();
                s.save(&mut text);
                let mut back = Settings::default();
                for l in text.lines() {
                    let (k, v) = l.split_once('=').unwrap();
                    back.load(k.strip_prefix("onehand.").unwrap(), v);
                }
                assert_eq!(back, s, "{text}");
                assert!(!s.value(item).is_empty());
            }
        }
        let mut bad = Settings::default();
        for (k, v) in [("layout", "three hands"), ("heal", "x"), ("heal", "255"), ("size", "9999"), ("nothing", "1")] {
            bad.load(k, v);
        }
        assert_eq!((bad.layout, bad.heal, bad.size), (Layout::Off, HEAL_MAX, SIZE_MAX), "kept in range");
    }

    #[test]
    fn a_layouts_keys_are_unique_and_read_back_from_their_file() {
        for &l in &Layout::ALL[1..] {
            let b = preset(l);
            let back = Binds::from_text(&b.to_text());
            for (r, row) in crate::binds::ROWS.iter().enumerate() {
                assert_eq!(back.key(r), b.key(r), "{l:?} {}", row.id);
                assert_eq!(back.row_button(r), b.row_button(r), "{l:?} {}", row.id);
                if let Some(k) = b.key(r).filter(|k| !k.is_empty()) {
                    let on: Vec<&str> = (0..crate::binds::ROWS.len()).filter(|&o| b.key(o) == Some(k)).map(|o| crate::binds::ROWS[o].id).collect();
                    assert_eq!(on, [row.id], "{l:?}: {k}");
                    assert!(!inner(k) || row.keys.first() == Some(&k), "{l:?}: {} left on {k}", row.id);
                }
            }
            assert_eq!(back.remap(0xFFFF), b.remap(0xFFFF), "{l:?}");
        }
    }

    /// Every layout has every one of a fight's inputs within the one hand.
    #[test]
    fn a_fight_is_within_the_hand() {
        use crate::binds::Alias;
        let left = ["w", "a", "s", "d", "space", "tab", "q", "e", "f", "x"];
        let right = ["i", "j", "k", "l", "space", "o", "u", "n", "p", "m"];
        let number = ["num8", "num4", "num5", "num6", "num0", "num+", "num/", "num7", "num9", "num*"];
        for (l, hand) in [(Layout::LeftKeys, left), (Layout::RightKeys, right), (Layout::NumberPad, number)] {
            let b = preset(l);
            let does = ["w", "a", "s", "d", SMART, "tab", ACTIONS, "q", GO, "x"];
            for (key, what) in hand.into_iter().zip(does) {
                for pc in [false, true] {
                    let is = match b.profile_alias(key, pc) { Alias::Same => key, Alias::To(k) => k, a => panic!("{l:?} {key}: {a:?}") };
                    assert_eq!(is, what, "{l:?} {key} (PC {pc})");
                }
            }
        }
        let half = |l, buttons: &[u16]| {
            let b = preset(l);
            let mut fields = 0;
            let mut rows = Vec::new();
            for &p in buttons {
                fields |= b.remap(p);
                rows.extend(b.row_of_button(bit_index(p).unwrap()).map(|r| crate::binds::ROWS[r].id));
            }
            rows.sort();
            assert_eq!(rows, ["action_menu", "go_to_target", "smart_button"], "{l:?}");
            for need in [bit::R1, bit::SQUARE, bit::CROSS, bit::L3] {
                assert!(fields & need != 0, "{l:?} has {}", bit::name(need));
            }
        };
        half(Layout::LeftPad, &[bit::L1, bit::L2, bit::L3, bit::UP, bit::DOWN, bit::LEFT, bit::RIGHT, bit::SELECT]);
        half(Layout::RightPad, &[bit::R1, bit::R2, bit::R3, bit::CROSS, bit::SQUARE, bit::CIRCLE, bit::TRIANGLE, bit::START]);
    }

    #[test]
    fn a_window_is_worked_by_the_same_hand() {
        let mut b = preset(Layout::LeftKeys);
        let at = |b: &Binds, k| window_key(Layout::LeftKeys, b, k);
        assert_eq!([at(&b, "w"), at(&b, "a"), at(&b, "space"), at(&b, "q"), at(&b, "e")], [Some("up"), Some("left"), Some("e"), Some("escape"), Some("q")]);
        assert_eq!(at(&b, "m"), None, "itself");
        b.bind_key(row_named("smart_button").unwrap(), "g");
        assert_eq!((at(&b, "g"), at(&b, "space")), (Some("e"), None), "from where the player put it");
        assert_eq!(window_key(Layout::Off, &b, "w"), None, "the control: off");
        assert_eq!(window_key(Layout::Mouse, &preset(Layout::Mouse), "w"), None, "the mouse points");
    }

    /// Defaults under a layout is the layout again with the macros kept, but
    /// for a trigger on a key the layout uses.
    #[test]
    fn defaults_keep_the_macros() {
        use crate::binds::Input;
        let mut b = preset(Layout::NumberPad);
        b.bind_key(row_named("smart_button").unwrap(), "num1");
        b.macros[0].frequency = 7;
        b.macros[0].triggers = vec![vec![Input::Key("b".into())], vec![Input::Key("num0".into())]];
        let d = defaults(Layout::NumberPad, &b);
        assert_eq!(d.key(row_named("smart_button").unwrap()), Some("num0"));
        assert_eq!((d.macros[0].frequency, d.macros[0].triggers.len()), (7, 1));
        let mut plain = d.clone();
        plain.macros = preset(Layout::NumberPad).macros;
        assert_eq!(plain, preset(Layout::NumberPad), "the control: all else as it comes");
    }

    #[test]
    fn the_right_half_walks_and_works_a_window() {
        let mut h = PadHand::default();
        let r = |buttons, rx, ry| Report { buttons, sticks: [rx, ry, 0.0, 0.0], ..Default::default() };
        let mut p = r(bit::R2, 0.0, -1.0);
        assert!(!h.frame(Layout::RightPad, &mut p, false, false));
        assert_eq!((p.sticks, p.buttons), ([0.0, 0.0, 0.0, -1.0], bit::R2), "the right stick walks");
        // a window comes up with R2 still down: not a press in it
        let mut p = r(bit::R2, 0.0, 0.0);
        assert!(h.frame(Layout::RightPad, &mut p, true, false));
        assert_eq!(p.buttons, 0, "held over");
        h.frame(Layout::RightPad, &mut r(0, 0.0, 0.0), true, false);
        let mut p = r(bit::R2, 0.0, 0.9);
        h.frame(Layout::RightPad, &mut p, true, false);
        assert_eq!((p.buttons, p.sticks), (bit::CROSS | bit::DOWN, [0.0; 4]), "R2 accepts, the stick is the d-pad");
        let mut p = r(0, 0.0, 0.45);
        h.frame(Layout::RightPad, &mut p, true, false);
        assert_eq!(p.buttons, bit::DOWN, "a shake short of the middle lets go of nothing");
        let mut p = r(0, 0.0, 0.2);
        h.frame(Layout::RightPad, &mut p, true, false);
        assert_eq!(p.buttons, 0);
        let mut p = r(bit::R2, 0.3, 0.3);
        assert!(!h.frame(Layout::Off, &mut p, true, false));
        assert_eq!((p.buttons, p.sticks), (bit::R2, [0.3, 0.3, 0.0, 0.0]), "the control: off, untouched");
        // each half zooms the map both ways
        for (l, near, far) in [(Layout::LeftPad, bit::UP, bit::DOWN), (Layout::RightPad, bit::R1, bit::START)] {
            for (b, to) in [(near, bit::R1), (far, bit::L1)] {
                let mut h = PadHand::default();
                h.frame(l, &mut r(0, 0.0, 0.0), true, true);
                let mut p = r(b, 0.0, 0.0);
                h.frame(l, &mut p, true, true);
                assert_eq!(p.buttons, to, "{l:?}");
            }
        }
    }

    /// The accept that asks a page for a button is not the button it takes:
    /// it is let go and pressed again to be; and taken, it does not ask
    /// again while it is still down.
    #[test]
    fn a_half_controller_moves_its_buttons() {
        use crate::binds::PadEdge;
        for (l, accept) in [(Layout::LeftPad, bit::L2), (Layout::RightPad, bit::R2)] {
            let (mut h, mut e) = (PadHand::default(), PadEdge::default());
            let b = preset(l);
            let mut frame = |buttons, capturing| {
                let mut r = Report { buttons, ..Default::default() };
                h.capture(l, &mut r, capturing);
                if !capturing && h.frame(l, &mut r, true, false) { e.frame(r.buttons, false, true, &Binds::default()) } else { e.frame(r.buttons, capturing, true, &b) }
            };
            frame(0, false);
            assert_eq!(frame(accept, false).fields, bit::CROSS, "the row asks");
            assert_eq!(frame(accept, true).took, None, "{l:?}: still down from asking");
            frame(0, true);
            assert_eq!(frame(accept, true).took, Some(bit_index(accept).unwrap()), "pressed again");
            assert_eq!(frame(accept, false).fields, 0, "taken and still down: asks nothing");
            frame(0, false);
            assert_eq!(frame(accept, false).fields, bit::CROSS);
        }
    }

    /// While the options are up the keys are the layout's that opened them,
    /// through every other and Off, so what was picked can be saved; closed,
    /// the new one's.
    #[test]
    fn the_options_are_worked_by_the_hand_that_opened_them() {
        use crate::settings;
        settings::testing::reset(false);
        let set = |layout| settings::set_client(settings::ClientOptions { onehand: Settings { layout, ..Default::default() }, ..Default::default() });
        for from in [Layout::LeftKeys, Layout::RightKeys, Layout::NumberPad] {
            set(from);
            options_up(true);
            let ways = |b: &Binds| ["walk_forward", "walk_right", "smart_button", "action_menu"].map(|r| b.key(row_named(r).unwrap()).and_then(|k| window_key(hand(), b, k)));
            for l in Layout::ALL {
                set(l);
                options_up(true);
                assert_eq!(hand(), from);
                assert_eq!(settings::with_hand_binds(ways), [Some("up"), Some("right"), Some("e"), Some("escape")], "{from:?} with {l:?} picked");
            }
            set(Layout::Off);
            options_up(false);
            assert_eq!(hand(), Layout::Off);
        }
    }

    /// Those with no letters under the hand get the screen's keyboard,
    /// whatever was pressed before; the control: the keyboard's sides do not.
    #[test]
    fn a_line_can_be_typed_with_no_letter_keys() {
        use crate::settings;
        settings::testing::reset(false);
        for (l, compact) in [(Layout::Mouse, false), (Layout::NumberPad, false), (Layout::LeftPad, false), (Layout::RightPad, false), (Layout::LeftKeys, true), (Layout::Off, true)] {
            settings::set_client(settings::ClientOptions { onehand: Settings { layout: l, ..Default::default() }, ..Default::default() });
            assert_eq!(crate::editbox::compact_face(true, true), compact, "{l:?}");
        }
        assert_eq!(["num8", "num0", "num/", "num7"].map(number_pad_types), [Some(138), Some(134), Some(27), None]);
    }

    #[test]
    fn a_press_counts_once_apart_from_the_last() {
        let taps = |every: i64| {
            let mut p = Pace::default();
            p.frame(0, [0.0; 3], false, 0);
            (0..10_000 / every).filter(|i| p.press(1000 + i * every)).count()
        };
        assert_eq!([taps(33), taps(100), taps(200), taps(399)], [1; 4], "too close: the first alone");
        assert_eq!(taps(400), 25, "apart: every one");
        let mut p = Pace::default();
        assert!(p.press(1000), "the first");
        assert!(!p.press(1120), "a double press is one");
        assert!((p.wait(1320) - 0.5).abs() < 0.01);
        assert!(p.press(1520));
    }

    #[test]
    fn a_walk_or_the_way_shown_goes_on() {
        let still = [5.0, 0.0, 5.0];
        let mut p = Pace::default();
        p.frame(0, still, false, 0);
        p.frame(RUN_MS - SOON_MS - 1, still, false, 2);
        assert_eq!(p.cue(RUN_MS - SOON_MS - 1), None);
        let t = RUN_MS - SOON_MS;
        p.frame(t, still, false, 2);
        assert_eq!(p.cue(t), None, "nothing is shown to one who is not using it");
        assert!(p.press(t), "still going");
        assert_eq!(p.cue(t), Some(Cue::Way(2)));
        assert!(!p.press(RUN_MS), "then resting");
        assert!(!p.go(RUN_MS), "Go To Target too");
        assert_eq!(p.cue(RUN_MS + USED_MS + 1), None, "gone when it is left alone");
        let mut q = p;
        q.way(2, RUN_MS, 0);
        assert!(q.press(RUN_MS + 1000) && q.cue(RUN_MS + 1000).is_none(), "the way shown goes on");
        // a wrong one waits, a second leaves the walk
        p.way(0, RUN_MS, 1);
        assert_eq!(p.cue(RUN_MS + 1), None);
        p.way(1, RUN_MS + 1, 1);
        assert_eq!(p.tries, 1, "nothing is asked while it waits");
        assert_eq!(p.cue(RUN_MS + AGAIN_MS), Some(Cue::Way(1)));
        p.way(3, RUN_MS + AGAIN_MS, 1);
        let t = RUN_MS + 3 * AGAIN_MS;
        p.press(t);
        assert_eq!(p.cue(t), Some(Cue::Walk));
        // led there, a shuffle and a jump across the world are no walk
        p.frame(t, [16.0, 0.0, 5.0], true, 0);
        assert!(p.resting(t), "led");
        p.frame(t, [16.0, 0.0, 9.0], false, 0);
        assert!(p.resting(t), "a shuffle");
        p.frame(t, [900.0, 0.0, 9.0], false, 0);
        assert!(p.resting(t), "moved by the server");
        p.frame(t, [900.0, 0.0, 20.0], false, 0);
        assert!(!p.resting(t) && p.cue(t).is_none(), "a walk");
    }

    /// Every button of the Action Menu is reached by the four ways alone, and
    /// each way comes back round.
    #[test]
    fn the_menu_is_walked_by_four_ways() {
        let most = TILES + FOOT.len();
        let mut seen = std::collections::BTreeSet::from([0]);
        let mut todo = vec![0];
        while let Some(s) = todo.pop() {
            for w in 0..4 {
                let to = menu_move(s, w);
                assert!(to < most, "{s} {w}: {to}");
                if seen.insert(to) {
                    todo.push(to);
                }
            }
        }
        assert_eq!(seen.len(), most);
        assert_eq!((menu_move(0, 3), menu_move(0, 2), menu_move(0, 1), menu_move(9, 1), menu_move(12, 1)), (1, 4, 5, 12, 4));
    }
}
