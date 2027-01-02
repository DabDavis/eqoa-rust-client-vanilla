//! The new player's tutorial (jibrish, 2026-12-31: "World of warcraft simple tutorial. Short,
//! sweet, don't overwhelm the player, make it very simple"; 2027-01-01: "a modern, functional
//! tutorial for new players that really guides them through the first 10 levels", and "we need
//! to be sure this function as a progressing tutorial, not just a bunch of pop ups they hit
//! 'dont show me' on and they are gone"). The client's own; no picture is off a disc.
//!
//! It is a list of things to do (`GOALS`), in four chapters. One is up at a time, and only
//! doing it ticks it off: the first quest taken, the town's boon on, a quest handed in, a fight
//! won. The one up is the first not done that can be (`Tutorial::open`), so a player who goes
//! another way is followed, and nothing waits on what the character cannot do yet. What is done
//! is kept by the character (`tutorial.opt`) and goes on at the next login. The last is level
//! 10. The quests lead: a card names whom to see, with an arrow and how far.
//!
//! No button loses it. Hide makes it a small bar that still says what is next and the way, and
//! it opens again with each chapter; Later puts one thing off for a while, not done. `/tips off`
//! pauses it where it is, and `/tips` goes on.
//!
//! A few cards tell of a moment instead (`TIPS`: hurt, dead, a scroll to learn), for a little
//! while over the one up. A player with no tutorial, or `/tips all`, gets every card to read.
//!
//! On for a new character, off in the same place: the switch on creation's last page (`want`),
//! held by the name until it first enters the world (`enter`). A character made before has none.
//!
//! It is never a window: the game goes on under it, and it does not take ✕ or Enter. Select and
//! Backspace are its own while the card is open: Hide, or held (`HOLD`) Later.

use crate::binds::{self, Binds};
use crate::input::bit;
use crate::pointer::Hits;
use crate::settings::qol;
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// What a card teaches. Its place is its bit in `tutorial.opt`: new ones go at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Move,
    Quest,
    Boon,
    /// the first quest handed in, the second, the third, and five of them
    First,
    Second,
    Third,
    Fifth,
    Wear,
    Train,
    Bind,
    Coach,
    Abilities,
    Map,
    Switch,
    Fight,
    Loot,
    Sell,
    Bank,
    Group,
    Ready,
    Rest,
    Death,
    Debt,
    Scroll,
    Shop,
    Options,
    Shout,
}

pub struct Card {
    pub topic: Topic,
    /// its picture's id in the 2D layer (`finderwelcome`'s number space, no DictID)
    pub id: u32,
    png: &'static [u8],
    pub title: &'static str,
}

macro_rules! cards {
    ($($t:ident $id:literal $png:literal $title:literal;)*) => {
        [$(Card { topic: Topic::$t, id: $id, png: include_bytes!(concat!("tutorial/", $png, ".png")), title: $title }),*]
    };
}

/// Every card.
pub const CARDS: [Card; 27] = cards! {
    Move 0x7EDB_0201 "move" "Take a Walk";
    Quest 0x7EDB_0204 "quest" "Take Your First Quest";
    Boon 0x7EDB_0214 "boon" "Get Your Bonus XP";
    First 0x7EDB_0204 "quest" "Finish Your First Quest";
    Second 0x7EDB_0204 "quest" "Finish a Second Quest";
    Third 0x7EDB_0207 "fight" "Finish a Third Quest";
    Fifth 0x7EDB_0204 "quest" "Finish Five Quests";
    Wear 0x7EDB_0205 "wear" "Put On New Gear";
    Train 0x7EDB_0209 "train" "Spend Training Points";
    Bind 0x7EDB_020D "bind" "Visit a Spiritmaster";
    Coach 0x7EDB_020E "coach" "Visit a Coachman";
    Abilities 0x7EDB_020B "book" "Open Your Spellbook";
    Map 0x7EDB_0206 "map" "Open Your Map";
    Switch 0x7EDB_0210 "options" "PC or Controller";
    Fight 0x7EDB_0207 "fight" "Win a Fight";
    Loot 0x7EDB_020C "sell" "Loot a Body";
    Sell 0x7EDB_020C "sell" "Visit a Merchant";
    Bank 0x7EDB_0212 "bank" "Visit a Banker";
    Group 0x7EDB_0211 "group" "Look for a Group";
    Ready 0x7EDB_0213 "ready" "Reach Level 10";
    Rest 0x7EDB_0202 "rest" "Catch Your Breath";
    Death 0x7EDB_0203 "death" "Back on Your Feet";
    Debt 0x7EDB_0203 "death" "Experience Debt";
    Scroll 0x7EDB_0208 "shop" "A New Ability";
    Shop 0x7EDB_0208 "shop" "New Abilities";
    Options 0x7EDB_0210 "options" "Make It Yours";
    Shout 0x7EDB_020F "shout" "Ask Anything";
};

/// The chapters, and the things to do in each, in their order.
pub const CHAPTERS: [&str; 4] = ["First Steps", "Getting Ready", "Out Hunting", "On Your Own"];
pub const GOALS: [(u8, Topic); 20] = {
    use Topic::*;
    [
        (0, Move), (0, Quest), (0, Boon), (0, First), (0, Wear),
        (1, Train), (1, Bind), (1, Coach), (1, Second), (1, Abilities), (1, Map), (1, Switch),
        (2, Fight), (2, Loot), (2, Third), (2, Sell),
        (3, Bank), (3, Group), (3, Fifth), (3, Ready),
    ]
};
/// What a moment calls for, the one that matters more first.
const TIPS: [Topic; 7] = {
    use Topic::*;
    [Death, Debt, Rest, Scroll, Shout, Shop, Options]
};
/// `/tips all`: the cards to read, one after another.
pub const TOUR: [Topic; 20] = {
    use Topic::*;
    [Move, Switch, Quest, Boon, First, Map, Fight, Loot, Rest, Wear, Train, Abilities, Shop, Bind, Coach, Sell, Bank, Shout, Group, Ready]
};

/// The levels the class's own quests are at, up to where the tutorial ends.
pub const QUEST_LEVELS: [i32; 7] = [1, 2, 3, 4, 5, 7, 10];
/// The level it ends at.
pub const LAST_LEVEL: i32 = 10;

fn card(t: Topic) -> &'static Card {
    CARDS.iter().find(|c| c.topic == t).expect("every topic has a card")
}

pub fn is_spiritmaster(n: &str) -> bool {
    n.starts_with("Spiritmaster ") || n.starts_with("Spiritbinder ")
}

pub fn is_coachman(n: &str) -> bool {
    n.starts_with("Coachman ") || n.starts_with("Coachwoman ")
}

/// The map's marks beside what each means, in one picture side by side.
pub const MARKS_ID: u32 = 0x7EDB_020A;
const MARKS_PNG: &[u8] = include_bytes!("tutorial/marks.png");
pub const MARKS: [&str; 4] = ["New quest", "Next step", "Good XP", "Coach"];
const PICTURE: i32 = 256;
const MARK: i32 = 64;

/// The picture of the card up alone, and the map's marks with the map's: each id and how it
/// is read (a weak machine holds no more of them than it shows).
pub fn pictures(t: Topic) -> impl Iterator<Item = (u32, &'static [u8])> {
    let c = card(t);
    std::iter::once((c.id, c.png)).chain((t == Topic::Map).then_some((MARKS_ID, MARKS_PNG)))
}

pub fn picture(png: &[u8]) -> Option<esf::Image> {
    crate::texpack::read_png(png).ok()
}

// ---- what it goes by -----------------------------------------------------------------------

/// Who has the player's next quest, and where from the player: `to` across and down the map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Giver {
    pub name: String,
    /// what the quest says of it
    pub line: String,
    pub level: i32,
    pub to: [f32; 2],
}

/// What the guide sees of the character (`Play::tutorial_see`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct See {
    pub level: i32,
    pub exp: i64,
    pub fighting: bool,
    /// out of half its health
    pub hurt: bool,
    pub well: bool,
    /// it died since it entered, and stands again
    pub died: bool,
    /// the quests it is on, and whether one of them has something to hunt
    pub quests: Vec<String>,
    pub hunt: bool,
    /// the nearest of what it hunts
    pub prey: Option<Giver>,
    /// how many quests it has handed in (`Seen`)
    pub finished: u32,
    /// the server says who has quests (`quest_marks_offer`)
    pub marks: bool,
    pub giver: Option<Giver>,
    /// whom the quests it is on send it to next, the nearest first
    pub steps: Vec<Giver>,
    /// what the server says the boon gives ("4x experience for 4 hours")
    pub boon: Option<String>,
    /// the nearest town's announcement board, which gives the boon
    pub board: Option<Giver>,
    /// something carried that an empty place would take, and a scroll it can learn from
    pub wear: Option<String>,
    pub worn: usize,
    pub scroll: Option<String>,
    /// an ability on no bar
    pub unslotted: bool,
    /// things carried to sell
    pub loot: usize,
    pub grouped: bool,
    /// the camera's heading, which the arrow turns by
    pub heading: f32,
}

impl Topic {
    /// Whether this player is ever shown it: not what the character or the server has not.
    pub fn shown(self, w: &Way) -> bool {
        match self {
            Topic::Map => w.map,
            Topic::Group => w.finder,
            Topic::Boon => w.boon,
            _ => true,
        }
    }

    fn goal(self) -> bool {
        GOALS.iter().any(|g| g.1 == self)
    }

    /// A moment's card: whether the moment is now.
    fn due(self, s: &See) -> bool {
        match self {
            Topic::Rest => s.hurt && !s.fighting,
            Topic::Scroll => s.scroll.is_some(),
            Topic::Shout => s.level >= 3,
            Topic::Shop | Topic::Options => s.level >= 4,
            Topic::Death => s.died,
            Topic::Debt => s.died && s.level >= DEBT_LEVEL,
            _ => false,
        }
    }

    /// It does not wait for its turn among the moments.
    fn now(self) -> bool {
        matches!(self, Topic::Rest | Topic::Death)
    }

    /// What it says is for after it is done too: it stays to be read.
    fn teaches(self) -> bool {
        matches!(self, Topic::Bind | Topic::Coach | Topic::Sell | Topic::Bank)
    }

    /// The quests one is about, as it counts them.
    fn count(self) -> Option<u32> {
        match self {
            Topic::First => Some(1),
            Topic::Second => Some(2),
            Topic::Third => Some(3),
            Topic::Fifth => Some(5),
            _ => None,
        }
    }

    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// The level a death leaves experience debt from (`ExpCost`, `viexperience.cpp`).
const DEBT_LEVEL: i32 = 6;

/// Where the quests lead now: what is hunted, whom a step is with, who has the next one.
fn lead(s: &See) -> Option<&Giver> {
    if s.hunt { s.prey.as_ref() } else { s.steps.first().or(s.giver.as_ref()) }
}

/// The way the quest under way goes on, under a card of something else to do: who leaves that
/// for later still knows where to go.
fn aside(t: Topic, s: &See) -> Option<&Giver> {
    matches!(t, Topic::Wear | Topic::Train | Topic::Abilities | Topic::Map | Topic::Switch | Topic::Loot | Topic::Sell | Topic::Bank | Topic::Group).then(|| lead(s)).flatten().filter(|_| !s.quests.is_empty())
}

/// The way a card shows.
fn way_of(t: Topic, s: &See) -> Option<&Giver> {
    match t {
        Topic::Quest => s.giver.as_ref(),
        Topic::Boon => s.board.as_ref(),
        Topic::Bind => s.steps.iter().find(|v| is_spiritmaster(&v.name)),
        Topic::Coach => s.steps.iter().find(|v| is_coachman(&v.name)),
        Topic::First | Topic::Second | Topic::Third | Topic::Fifth => lead(s),
        Topic::Ready if s.level < LAST_LEVEL => lead(s),
        _ => None,
    }
}

// ---- the words ---------------------------------------------------------------------------

/// What the player last used, from the title on: the first card is up before anything is
/// pressed in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keys,
    Pad,
    Touch,
}

static DEVICE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn used(d: Device) {
    DEVICE.store(d as u8, std::sync::atomic::Ordering::Relaxed);
}

pub fn last_used(d: Device) -> bool {
    DEVICE.load(std::sync::atomic::Ordering::Relaxed) == d as u8
}

/// What the player holds and has, which the words go by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    /// a controller or the touch screen's pad, not the keyboard
    pub pad: bool,
    pub touch: bool,
    /// the PC interface: its number keys use the bar
    pub pc: bool,
    /// the mouse and touch work in the world (not an [OG] character's)
    pub mouse: bool,
    pub map: bool,
    /// the server has the group finder
    pub finder: bool,
    /// and jumps
    pub jump: bool,
    /// and its towns' boards give a boon the character has not
    pub boon: bool,
}

/// The key on the row `id`, as a player reads it.
fn key(b: &Binds, id: &str) -> String {
    binds::row_named(id).and_then(|r| b.key(r)).map_or_else(|| "-".into(), |k| {
        let k = binds::display_key(k);
        if k.chars().count() == 1 { k.to_uppercase() } else { k }
    })
}

/// The glyph of the button that does `field`'s work (a touch screen's are never moved).
fn button(b: &Binds, w: &Way, field: u16) -> &'static str {
    let i = binds::bit_index(field).unwrap_or(0);
    binds::glyph(if w.touch { i } else { b.button(i) })
}

/// A card's words: what to do, and a line about it ("" for none).
pub fn words(t: Topic, w: &Way, s: &See, b: &Binds) -> (String, String) {
    let k = |id: &str| key(b, id);
    let g = |f: u16| button(b, w, f).to_string();
    let text = |s: &str| lang::text(s).into_owned();
    // the same button in either hand
    let or = |f: u16, id: &str| if w.pad { g(f) } else { k(id) };
    let (attack, talk, menu) = (or(bit::CROSS, "attack"), or(bit::SQUARE, "talk"), or(bit::START, "start_menu"));
    // the PC interface has the windows on keys of their own (`eqoamenu`)
    let own = |id: &str| {
        let at = binds::row_named(id).filter(|_| w.pc && !w.pad).and_then(|r| b.profile_key(r, true)).filter(|k| !k.is_empty());
        at.map_or_else(String::new, |k| binds::display(k))
    };
    let window = |id: &str, with: &str, without: &str| {
        let key = own(id);
        if key.is_empty() { lang::fill(without, &[&menu]) } else { lang::fill(with, &[&key]) }
    };
    // (a name is no word to translate)
    let item = |i: &Option<String>, with: &str, without: &str| i.as_ref().map_or_else(|| text(without), |n| lang::fill(with, &[n]));
    match t {
        Topic::Move if w.pad => (text("Walk with the left stick."), text("Look with the right stick. Click the left one to keep running.")),
        Topic::Move => (
            lang::fill("Walk with {} {} {} {}.", &[&k("walk_forward"), &k("walk_left"), &k("walk_back"), &k("walk_right")]),
            if w.mouse && w.jump { lang::fill("Hold right mouse to look. {} keeps you running. {} jumps.", &[&k("autorun"), &k("jump")]) } else if w.mouse { lang::fill("Hold right mouse to look. {} keeps you running.", &[&k("autorun")]) } else { lang::fill("{} and {} turn the camera.", &[&k("look_left"), &k("look_right")]) },
        ),
        Topic::Quest => (
            s.giver.as_ref().map_or_else(|| text("Talk to your class's teacher."), |v| lang::fill("Talk to {}.", &[&v.name])),
            if w.mouse && !w.pad {
                lang::fill("Right-click, or press {} up close. Pick the first answer.", &[&talk])
            } else {
                lang::fill("Press {} up close. Pick the first answer.", &[&talk])
            },
        ),
        Topic::Boon => (
            s.boon.as_ref().map_or_else(|| text("Your town gives a free XP boost."), |v| lang::fill("Get {}, free.", &[v])),
            text("Say yes at the Announcements stone in town. Quests count too!"),
        ),
        Topic::First | Topic::Second | Topic::Third | Topic::Fifth => quest_words(t.count().unwrap_or(1), w, s, &talk),
        Topic::Loot => (lang::fill("Press {} on a body to loot it.", &[&attack]), text("Wear it, sell it, or bring it to who asked for it.")),
        Topic::Switch => (
            if w.pad { lang::fill("Press {}, choose Options, then Mode at the top.", &[&menu]) } else { lang::fill("Press {}. Mode, at the top, changes your screen.", &[&k("settings")]) },
            text("PC: mouse and keyboard. Controller: the classic look."),
        ),
        Topic::Map if w.touch => (text("Tap the compass to open it. Look for these:"), String::new()),
        Topic::Map if w.pad => (text("Click the compass, or give Map a button in Controls. Look for these:"), String::new()),
        Topic::Map => (lang::fill("Press {} to open it. Look for these:", &[&k("map")]), String::new()),
        Topic::Wear => (
            item(&s.wear, "You can wear the {}.", "Wear what you find and earn."),
            window("menu_inventory", "Press {}, pick it, then Equip.", "Press {}, choose Inventory, pick it, then Equip."),
        ),
        Topic::Fight => (
            lang::fill("{} picks a target. {} attacks.", &[&or(bit::R1, "next_target"), &attack]),
            text("Win one fight. Red names are too strong."),
        ),
        Topic::Rest => (text("Hurt? Step back and rest."), text("Health and power come back by themselves.")),
        Topic::Train => (
            text("Spend your training points."),
            if w.pc && !w.pad && crate::settings::client().eqoa_button { text("Click EQOA at the bottom right, then Character.") } else { lang::fill("Press {}, choose Character, then Summary.", &[&menu]) },
        ),
        Topic::Abilities => (
            window("menu_abilities", "Press {} to open it.", "Press {}, then choose Abilities."),
            // a server may have put them there already (a new character's, a quest's)
            match (w.pad, w.pc, s.unslotted) {
                (false, true, true) => text("Put them on your bar. Keys 1 to 0 use them."),
                (false, true, false) => text("They are on your bar. Keys 1 to 0 use them."),
                (false, false, true) => lang::fill("Put them on your bar. Arrows pick one, {} uses it.", &[&k("use")]),
                (false, false, false) => lang::fill("They are on your bar. Arrows pick one, {} uses it.", &[&k("use")]),
                (true, _, true) => lang::fill("Put them on your bar. The D-pad picks one, {} uses it.", &[&g(bit::CIRCLE)]),
                (true, _, false) => lang::fill("They are on your bar. The D-pad picks one, {} uses it.", &[&g(bit::CIRCLE)]),
            },
        ),
        Topic::Scroll => (
            item(&s.scroll, "You can learn {}.", "Scrolls teach you new abilities."),
            window("menu_inventory", "Press {}, pick it, then Use.", "Press {}, choose Inventory, pick it, then Use."),
        ),
        Topic::Shop => (text("Merchants in town sell new abilities."), text("New ones open at levels 4 and 8. They are cheap.")),
        Topic::Bind => (text("A Spiritmaster binds you to a town."), text("You return there when you die, or if you type /stuck.")),
        Topic::Coach => (text("Talking to a coachman signs you in."), text("Sign in at each town you visit, then ride between them.")),
        Topic::Sell => (text("Any merchant buys what you loot."), text("Talk to one, choose Buy or Sell, then pick an item.")),
        Topic::Shout => (
            lang::fill("Press {} and type /shout, then your message.", &[&or(bit::R3, "chat")]),
            text("The whole server hears it. People like to help!"),
        ),
        Topic::Group => (text("Type /lfg to open the Group Finder."), text("Press Look for group and it finds one that fits you.")),
        Topic::Options => (
            if w.pad { lang::fill("Press {}, then choose Options.", &[&menu]) } else { lang::fill("Press {} for Options.", &[&k("settings")]) },
            text(if w.pad { "Controls: your buttons. Extended: graphics and HUD." } else { "Controls: your keys. Extended: graphics and HUD." }),
        ),
        Topic::Death => (
            text("It happens! You return to where you are bound."),
            text(if s.level >= DEBT_LEVEL { "You owe some XP now: half of what you earn pays it." } else { "You lost some coins. Before level 6, no XP is lost." }),
        ),
        Topic::Debt => (text("From level 6, dying leaves you owing XP."), text("Half of what you earn pays it off. Keep playing!")),
        Topic::Bank => (text("Leave spare coins with a banker."), text("Dying takes some of what you carry, never the bank's.")),
        Topic::Ready if s.level == LAST_LEVEL => (text("You know your way around now. Well played!"), text("Your next class quests are at levels 13, 15 and 20.")),
        Topic::Ready if s.level < LAST_LEVEL && (!s.quests.is_empty() || s.giver.is_some()) => quest_words(0, w, s, &talk),
        Topic::Ready if s.level < LAST_LEVEL && s.level > 0 => (
            lang::fill("You are level {}. Hunt, explore, and do quests.", &[&s.level.to_string()]),
            lang::fill("Your teacher has a new quest at level {}.", &[&QUEST_LEVELS.iter().find(|l| **l > s.level).unwrap_or(&LAST_LEVEL).to_string()]),
        ),
        Topic::Ready => (text("That's it. Have fun!"), text("See these again with /tips all")),
    }
}

/// A card about the quests, as they stand: whom to see, or what to hunt. `of` how many.
fn quest_words(of: u32, w: &Way, s: &See, talk: &str) -> (String, String) {
    let text = |s: &str| lang::text(s).into_owned();
    if s.hunt {
        return (text("Your quest needs something from creatures."), text("Follow the ? on your map. Loot them, then bring it back."));
    }
    if let Some(v) = s.steps.first() {
        // the server's own words for the step, when they are few
        let line = if (1..=STEP_WORDS).contains(&v.line.chars().count()) { v.line.clone() } else { text("Talking hands over what they asked for.") };
        return (lang::fill("Next, talk to {}.", &[&v.name]), line);
    }
    if !s.quests.is_empty() {
        return (text("Do what your quest asks."), text(if w.map { "It is listed under your map." } else { "Look at it in the Start menu, under Quests." }));
    }
    let does = s.giver.as_ref().map_or_else(|| text("Ask your class's teacher for a quest."), |v| lang::fill("{} has a quest for you.", &[&v.name]));
    (does, if of > 3 { lang::fill("{} of {} quests done.", &[&s.finished.min(of).to_string(), &of.to_string()]) } else { lang::fill("Press {} up close. Pick the first answer.", &[talk]) })
}

/// The steps to a giver, in fives.
fn steps(to: [f32; 2]) -> String {
    let n = (to[0].hypot(to[1]) / 5.0).round() as i32 * 5;
    if n <= 10 { lang::text("Right here!").into_owned() } else { lang::fill("{} steps", &[&n.to_string()]) }
}

/// The arrow to `to` as a camera of heading `h` ((sin h, cos h) across and down the map) has
/// it, up being ahead: its corners round `at` in fan order, `r` to its tip.
fn arrow(at: [i32; 2], to: [f32; 2], h: f32, r: f32) -> [[i32; 2]; 4] {
    let (sin, cos) = h.sin_cos();
    let (ahead, right) = (to[0] * sin + to[1] * cos, to[1] * sin - to[0] * cos);
    let n = ahead.hypot(right).max(0.001);
    let d = [right / n, -ahead / n];
    let p = |a: f32, s: f32| [(at[0] as f32 + (d[0] * a - d[1] * s) * r).round() as i32, (at[1] as f32 + (d[1] * a + d[0] * s) * r).round() as i32];
    [p(1.0, 0.0), p(-0.8, 0.75), p(-0.4, 0.0), p(-0.8, -0.75)]
}

// ---- what is kept --------------------------------------------------------------------------

/// The most characters kept in the file.
const KEPT: usize = 64;

fn lines() -> Vec<String> {
    crate::settings::tutorial_kept().lines().map(str::to_string).collect()
}

fn keep(mut l: Vec<String>) {
    let over = l.len().saturating_sub(KEPT);
    l.drain(..over);
    if !crate::settings::keep_tutorial(&l.join("\n")) {
        eprintln!("tutorial: could not be kept");
    }
}

/// Create pressed for `name`: the tutorial wanted or not, until it enters the world.
pub fn want(name: &str, on: bool) {
    let line = format!("new {}", name.to_lowercase());
    let mut l = lines();
    let had = l.len();
    l.retain(|k| *k != line);
    if on {
        l.push(line);
    } else if l.len() == had {
        return;
    }
    keep(l);
}

/// How far a character is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    /// what is done, and the moments told of: a bit a topic
    topics: u32,
    /// the quests handed in
    finished: u32,
    /// the furthest chapter it came to
    chapter: u8,
    /// made small by Hide, and paused by `/tips off`
    small: bool,
    off: bool,
}

/// A character in the world: how far it is, none for one with no tutorial. A new one's begins;
/// an older character that has the name is not it.
pub fn enter(id: i64, name: &str, level: i32) -> Option<Seen> {
    let (new, at) = (format!("new {}", name.to_lowercase()), format!("at {id} "));
    let l = lines();
    if let Some(k) = l.iter().find_map(|k| k.strip_prefix(&at)) {
        let mut v = k.split(' ');
        let mut n = || v.next().unwrap_or("");
        let (topics, finished, chapter, flags) = (u32::from_str_radix(n(), 16).ok()?, n().parse().unwrap_or(0), n().parse().unwrap_or(0), n());
        return Some(Seen { topics, finished, chapter, small: flags.contains('s'), off: flags.contains('o') });
    }
    if level > 1 || !l.contains(&new) {
        return None;
    }
    keep(l.into_iter().filter(|k| *k != new).collect());
    stand(id, Some(Seen::default()));
    Some(Seen::default())
}

/// How far the character is, kept, or its tutorial over.
fn stand(id: i64, seen: Option<Seen>) {
    let mine = format!("at {id} ");
    let mut l = lines();
    l.retain(|k| !k.starts_with(&mine));
    if let Some(s) = seen {
        l.push(format!("{mine}{:x} {} {} {}{}-", s.topics, s.finished, s.chapter, if s.small { "s" } else { "" }, if s.off { "o" } else { "" }));
    }
    keep(l);
}

// ---- the tutorial, running -----------------------------------------------------------------

/// Select or Backspace held this long is Later (ms).
const HOLD: i64 = 900;
/// How long what is done says so, one that is still to be read, and the last.
const PRAISE: i64 = 2_000;
const PRAISE_READ: i64 = 9_000;
const PRAISE_LAST: i64 = 30_000;
/// How long a moment's card is up, and the quiet between two of them.
const STAY: i64 = 15_000;
const TIP_GAP: i64 = 60_000;
const GAP_NOW: i64 = 2_500;
/// How long Later puts a thing off.
const LATER: i64 = 300_000;
/// Experience this soon after a fight is the fight's, and a quest gone this near to experience
/// was handed in (ms).
const WON: i64 = 6_000;
/// The most of the server's own words for a step a card takes.
const STEP_WORDS: usize = 90;

const NEXT: i32 = 1;
const SKIP: i32 = 2;
const BODY: i32 = 3;
const OPEN: i32 = 4;

#[derive(Default)]
pub struct Tutorial {
    id: i64,
    /// how far the character is, none when it has no tutorial or it is over
    seen: Option<Seen>,
    /// `/tips all`: the place in `TOUR`
    tour: Option<usize>,
    card: Option<Topic>,
    /// what the card says was done, and since when that shows
    done: bool,
    since: Option<i64>,
    /// how long the card has been on the screen, and the last frame it was
    stood: i64,
    last: Option<i64>,
    /// the last thing to do that was up: coming back to it is no news
    goal: Option<Topic>,
    /// put off, and until when
    later: Vec<(Topic, i64)>,
    /// when the last moment's card went
    tipped: Option<i64>,
    /// what the card up was last drawn of
    said: Option<See>,
    /// the quests it was on, its level and experience, and when those last rose, a quest last
    /// went, and it last fought
    on: Option<Vec<String>>,
    xp: Option<(i32, i64)>,
    rose: Option<i64>,
    gone: Option<i64>,
    fought: Option<i64>,
    /// what the server says the boon gives, none while there is none to have
    pub boon: Option<String>,
    /// where the player stood as the card came (the first one's)
    pub from: Option<[f32; 3]>,
    /// drawn in the last frame: its button is its own only then
    up: bool,
    /// its button held, since when; and that it was held long enough, until it is let go
    held: Option<i64>,
    spent: bool,
    /// what it saw last, and when it looked (`Play::run_tutorial`)
    pub see: See,
    pub looked: Option<i64>,
    /// the player lies dead, or did since it entered
    pub dead: bool,
    pub died: bool,
    /// how far left of where it is drawn the card is on the screen (`Anchor::Left`)
    pub shift: i32,
    window: Window,
    hits: Hits,
}

impl Tutorial {
    /// The character in the world.
    pub fn enter(&mut self, id: i64, name: &str, level: i32) {
        *self = Tutorial { id, seen: enter(id, name, level), ..Default::default() };
    }

    /// `/tips`: on with the tutorial, open; with none to go on with, every card to read.
    pub fn start(&mut self) {
        match &mut self.seen {
            Some(s) => {
                (s.off, s.small) = (false, false);
                self.tour = None;
                self.show(None);
                stand(self.id, self.seen);
            }
            None => self.read(),
        }
    }

    /// `/tips all`: every card to read, one after another.
    pub fn read(&mut self) {
        self.tour = Some(0);
        self.show(Some(TOUR[0]));
    }

    /// A new character's tutorial from its beginning (`EQOA_TUTORIAL`, a test's).
    pub fn begin(&mut self) {
        *self = Tutorial { id: self.id, boon: self.boon.take(), seen: Some(Seen::default()), ..Default::default() };
        stand(self.id, self.seen);
    }

    /// `/tips off`: paused where it is.
    pub fn pause(&mut self) {
        self.tour = None;
        self.show(None);
        if let Some(s) = &mut self.seen {
            s.off = true;
            stand(self.id, self.seen);
        }
    }

    /// Over for good: level 10.
    fn finish(&mut self) {
        *self = Tutorial { id: self.id, ..Default::default() };
        stand(self.id, None);
    }

    pub fn on(&self) -> bool {
        self.seen.is_some_and(|s| !s.off) || self.tour.is_some()
    }

    /// A tutorial to go on with, paused or not.
    pub fn has(&self) -> bool {
        self.seen.is_some()
    }

    pub fn touring(&self) -> bool {
        self.tour.is_some()
    }

    pub fn topic(&self) -> Option<Topic> {
        self.card
    }

    fn ticked(&self, t: Topic) -> bool {
        self.seen.is_some_and(|s| s.topics & t.bit() != 0)
    }

    /// What is done and how many there are: a thing this server or character has not is none.
    pub fn progress(&self, w: &Way) -> (usize, usize) {
        let all = GOALS.iter().filter(|g| g.1.shown(w) || self.ticked(g.1));
        all.fold((0, 0), |(n, of), g| (n + self.ticked(g.1) as usize, of + 1))
    }

    fn show(&mut self, card: Option<Topic>) {
        (self.card, self.done, self.since, self.stood, self.last, self.from) = (card, false, None, 0, None, None);
        self.said = None;
    }

    /// Whether a thing can be done now.
    fn open(&self, t: Topic, w: &Way, s: &See) -> bool {
        let quest = !s.quests.is_empty() || s.giver.is_some() || !s.marks;
        let begun = s.finished > 0 || s.level >= 2;
        t.shown(w)
            && match t {
                Topic::Boon => !s.quests.is_empty() || begun,
                Topic::First | Topic::Second | Topic::Third | Topic::Fifth => quest,
                Topic::Wear => s.wear.is_some(),
                Topic::Train => s.level >= 2,
                // the second quest sends the player to both
                Topic::Bind | Topic::Coach => way_of(t, s).is_some() || s.level >= 3,
                Topic::Abilities | Topic::Map | Topic::Switch => begun,
                Topic::Fight => s.hunt || s.level >= 2 && !quest || s.level >= 4,
                Topic::Loot => self.ticked(Topic::Fight),
                Topic::Sell => s.level >= 3 && s.loot > 0 || s.level >= 4,
                Topic::Bank => s.level >= 4,
                Topic::Group => s.level >= 5,
                _ => true,
            }
    }

    /// The thing to do now: the first not done that can be, and is not put off.
    fn next(&self, w: &Way, s: &See, now: i64) -> (u8, Topic) {
        let off = |t: Topic| self.later.iter().any(|l| l.0 == t && now < l.1);
        *GOALS.iter().find(|g| !self.ticked(g.1) && self.open(g.1, w, s) && !off(g.1)).unwrap_or(&GOALS[GOALS.len() - 1])
    }

    /// The moment's card whose moment is now.
    fn tip(&self, s: &See, now: i64) -> Option<Topic> {
        let quiet = self.tipped.map_or(i64::MAX, |t| now - t);
        TIPS.into_iter().find(|&t| {
            // (the thing to do is up a while first)
            let turn = t.now() && quiet >= GAP_NOW || quiet >= TIP_GAP && self.stood >= STAY && !s.fighting;
            !self.ticked(t) && t.due(s) && turn
        })
    }

    /// The player did `t`. One that is to be read comes up for it, whatever was.
    pub fn saw(&mut self, t: Topic) {
        let up = self.card == Some(t) && self.tour.is_none();
        if !t.goal() {
            self.done |= up;
            return;
        }
        if self.ticked(t) {
            return;
        }
        let Some(seen) = &mut self.seen else { return };
        seen.topics |= t.bit();
        stand(self.id, self.seen);
        if up {
            self.done = true;
        } else if t.teaches() && self.tour.is_none() && !self.done {
            self.show(Some(t));
            self.done = true;
        }
    }

    /// What the character has done since it was last looked at: a quest gone with experience is
    /// one handed in (gone without, it was dropped, or the world is another), experience out of
    /// a fight one won.
    pub fn look(&mut self, s: &See, now: i64) {
        let near = |t: Option<i64>| t.is_some_and(|t| now - t <= WON);
        if s.fighting {
            self.fought = Some(now);
        }
        let xp = (s.level, s.exp);
        if self.xp.replace(xp).is_some_and(|was| xp > was) {
            self.rose = Some(now);
            if near(self.fought) {
                self.saw(Topic::Fight);
            }
        }
        if self.on.replace(s.quests.clone()).is_some_and(|was| was.iter().any(|q| !s.quests.contains(q))) {
            self.gone = Some(now);
        }
        if near(self.gone) && near(self.rose) {
            (self.gone, self.rose) = (None, None);
            if let Some(seen) = &mut self.seen {
                seen.finished += 1;
                stand(self.id, self.seen);
            }
        }
        let finished = self.seen.map_or(0, |x| x.finished);
        if !s.quests.is_empty() || finished > 0 {
            self.saw(Topic::Quest);
        }
        for t in [Topic::First, Topic::Second, Topic::Third, Topic::Fifth] {
            if t.count().is_some_and(|n| finished >= n) {
                self.saw(t);
            }
        }
        if finished > 0 && s.worn > 0 && s.wear.is_none() {
            self.saw(Topic::Wear);
        }
        if s.grouped {
            self.saw(Topic::Group);
        }
    }

    /// The card goes: one done, one read, a moment's.
    fn drop_card(&mut self, s: &See, now: i64) {
        let Some(t) = self.card else { return };
        self.show(None);
        if t == Topic::Ready {
            return self.finish();
        }
        if !t.goal()
            && let Some(seen) = &mut self.seen
        {
            self.tipped = Some(now);
            seen.topics |= t.bit() | if t == Topic::Death && s.level >= DEBT_LEVEL { Topic::Debt.bit() } else { 0 };
            stand(self.id, self.seen);
        }
    }

    /// The tour's next card.
    fn turn(&mut self, w: &Way) {
        let Some(i) = self.tour else { return };
        self.tour = (i + 1..TOUR.len()).find(|&k| TOUR[k].shown(w));
        self.show(self.tour.map(|k| TOUR[k]));
    }

    /// What it sees, as the card up tells of it.
    fn told(&self, s: &See) -> See {
        // (done, it says what it said: whom it named may have nothing more to offer)
        if self.done && let Some(k) = &self.said {
            return k.clone();
        }
        See { boon: self.boon.clone(), finished: self.seen.map_or(0, |x| x.finished), ..s.clone() }
    }

    /// Nothing of it on the screen this frame.
    pub fn hide(&mut self) {
        self.up = false;
        self.held = None;
        self.last = None;
        self.hits.clear();
    }

    /// Before it is drawn: what is done and praised goes, and what is next comes. The sound to
    /// make.
    pub fn frame(&mut self, w: &Way, s: &See, now: i64) -> Option<i32> {
        if !self.on() {
            return None;
        }
        if self.held.is_some_and(|t| now - t >= HOLD) {
            (self.held, self.spent) = (None, true);
            self.put_off(w, s, now);
        }
        if self.tour.is_some() {
            return None;
        }
        let s = &See { boon: self.boon.clone(), finished: self.seen.map_or(0, |x| x.finished), ..s.clone() };
        self.stood += self.last.map_or(0, |l| (now - l).clamp(0, 1000));
        self.last = Some(now);
        if let Some(t) = self.card {
            if self.done {
                let since = *self.since.get_or_insert(now);
                if now - since < if t == Topic::Ready { PRAISE_LAST } else if t.teaches() { PRAISE_READ } else { PRAISE } {
                    return (since == now).then_some(13);
                }
                self.drop_card(s, now);
                if !self.on() {
                    return None;
                }
            } else if !t.goal() {
                if self.stood < STAY {
                    return None;
                }
                self.drop_card(s, now);
            }
        }
        if let Some(t) = self.tip(s, now) {
            self.show(Some(t));
            return Some(11);
        }
        let (chapter, t) = self.next(w, s, now);
        if t == Topic::Ready && s.level >= LAST_LEVEL && self.card == Some(t) {
            self.saw(t);
            // (ticked at a login before, it is still to say so)
            self.done = true;
            return None;
        }
        if self.card == Some(t) {
            return None;
        }
        self.show(Some(t));
        if let Some(seen) = self.seen.as_mut().filter(|x| chapter > x.chapter) {
            (seen.chapter, seen.small) = (chapter, false);
            stand(self.id, self.seen);
        }
        (self.goal.replace(t) != Some(t)).then_some(11)
    }

    /// Later: the thing up is put off, not done. A moment's card, or one done, just goes; the
    /// tour ends.
    fn put_off(&mut self, w: &Way, s: &See, now: i64) {
        let Some(t) = self.card else { return };
        if self.tour.is_some() {
            self.tour = None;
            self.show(None);
        } else if self.done || !t.goal() {
            self.drop_card(s, now);
        } else if t != Topic::Ready {
            self.later.retain(|l| l.0 != t);
            self.later.push((t, now + LATER));
            self.show(None);
            self.frame(w, s, now);
        }
    }

    /// Its one button: the tour's next card, a card read, or the thing to do made small and open.
    fn tap(&mut self, w: &Way, s: &See, now: i64) {
        if self.tour.is_some() {
            return self.turn(w);
        }
        if self.done || self.card.is_some_and(|t| !t.goal()) {
            return self.drop_card(s, now);
        }
        if let Some(seen) = &mut self.seen {
            seen.small = !seen.small;
            stand(self.id, self.seen);
        }
    }

    /// Whether it is the small bar now: hidden, or a fight going on that it is not about.
    fn small(&self, s: &See) -> bool {
        self.tour.is_none() && (self.seen.is_some_and(|x| x.small) || s.fighting && !matches!(self.card, Some(Topic::Fight)))
    }

    /// Its button (Select, Backspace) down or up; true when it was the card's. A pad's Select is
    /// the game's (first person) while the bar is small.
    pub fn button(&mut self, w: &Way, s: &See, down: bool, now: i64) -> bool {
        if down {
            if !self.up || w.pad && self.small(s) {
                return false;
            }
            self.held.get_or_insert(now);
            return true;
        }
        if std::mem::take(&mut self.spent) {
            return true;
        }
        let Some(t) = self.held.take() else { return false };
        if self.up && now - t < HOLD {
            self.tap(w, s, now);
        }
        true
    }

    /// A press at frame point `p`: whether it was on the card.
    pub fn press(&mut self, w: &Way, s: &See, p: [f32; 2], now: i64) -> bool {
        match self.hits.at([p[0] + self.shift as f32, p[1]]).filter(|_| self.up) {
            Some(NEXT | OPEN) => self.tap(w, s, now),
            Some(SKIP) => self.put_off(w, s, now),
            Some(_) => {}
            None => return false,
        }
        true
    }

    /// The small bar: what is next, and the way.
    fn draw_small(&mut self, vui: &Vui, r: &mut dyn crate::ui::Layout, w: &Way, s: &See, b: &Binds, t: Topic, [mid, top]: [i32; 2]) {
        let r = &mut crate::ui::TextScale::new(r, SCALE);
        let (x0, x1) = (mid - WIDTH / 2, mid + WIDTH / 2);
        // (its lines are measured by the card's own window)
        self.window.init(vui, r, [mid, 0], WIDTH, 1, 0);
        let way = way_of(t, s).filter(|_| !self.done);
        let count = { let (n, of) = self.progress(w); format!("{n}/{of}") };
        let room = WIDTH - 2 * 10 - 40 - if way.is_some() { 92 } else { 0 };
        let does = if self.done { lang::text("Well done!").into_owned() } else { words(t, w, s, b).0 };
        let lines = lang::plain(|| crate::ui::wrap(&self.window, vui, r, &wide(&does), room));
        let h = lines.len().max(1) as i32 * LINE + 10;
        plate(vui, r, [x0, top, x1, top + h], PLATE);
        let say = |win: &Window, r: &mut dyn Raster, s: &[u16], at: [i32; 2], c| lang::plain(|| win.draw_text_internal(vui, r, s, at[0], at[1] + LINE / 2, c, 0));
        say(&self.window, r, &wide(&count), [x0 + 8, top + 5], SOFT_INK);
        for (k, l) in lines.iter().enumerate() {
            say(&self.window, r, l, [x0 + 50, top + 5 + k as i32 * LINE], UI_COLORS[0]);
        }
        if let Some(v) = way {
            let at = [x1 - 92, top + h / 2];
            r.fill_fan(EDGE, arrow(at, v.to, s.heading, 10.0));
            r.fill_fan(ARROW, arrow(at, v.to, s.heading, 7.5));
            say(&self.window, r, &wide(&steps(v.to)), [x1 - 78, at[1] - LINE / 2], UI_COLORS[0]);
        }
        self.hits.push([x0, top, x1, top + h], OPEN);
        self.up = true;
    }

    /// The card, its top at `top` and its middle at `mid`.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn crate::ui::Layout, w: &Way, s: &See, b: &Binds, [mid, top]: [i32; 2]) {
        self.hits.clear();
        self.up = false;
        let Some(t) = self.card else { return };
        let card = card(t);
        let s = &self.told(s);
        self.said = Some(s.clone());
        if self.small(s) {
            return self.draw_small(vui, r, w, s, b, t, [mid, top]);
        }
        let (does, tip) = words(t, w, s, b);
        let map = t == Topic::Map;
        let other = aside(t, s).filter(|_| self.tour.is_none());
        let way = way_of(t, s).or(other).filter(|_| !self.done);
        let r = &mut crate::ui::TextScale::new(r, SCALE);
        let room = WIDTH - TEXT_X - EDGE_X;
        let wrap = |win: &Window, r: &dyn Raster, s: &str| if s.is_empty() { Vec::new() } else { crate::ui::wrap(win, vui, r, &wide(s), room) };
        let (does, tip) = lang::plain(|| (wrap(&self.window, r, &does), wrap(&self.window, r, &tip)));
        let text = (does.len() + tip.len()) as i32 * LINE + if tip.is_empty() { 0 } else { GAP } + if map { 2 * MARK_H + GAP } else { 0 } + if way.is_some() { MARK_H + GAP } else { 0 };
        let body = text.max(PIC);
        self.window.init(vui, r, [mid, 0], WIDTH, 1, 0);
        // (as tall as the card, not as so many of the game's rows)
        self.window.size[1] = HEAD + body + 2 * GAP + LINE + BUTTON_H + FOOT;
        let title = match t {
            Topic::Ready if self.done => "Level 10!",
            Topic::Ready if self.tour.is_some() => "You're Ready!",
            _ if self.done && t.goal() => "Well done!",
            _ => card.title,
        };
        self.window.set_title(Some(&wide(&lang::text(title))));
        self.window.open(false);
        self.window.center[1] = top + self.window.size[1] / 2;
        self.window.draw(vui, r);
        let [x0, y0] = self.window.top_left();
        let (x1, y1) = (x0 + self.window.size[0], y0 + self.window.size[1]);
        let pic = [x0 + EDGE_X, y0 + HEAD];
        vui.fill_rectangle(r, [[pic[0] - 1, pic[1] - 1], [pic[0] + PIC + 1, pic[1] + PIC + 1]], EDGE);
        r.stretch_blit(card.id, 0, pic, [PIC, PIC], [0, 0], [PICTURE, PICTURE], 3, 1.0);
        let (x, mut y) = (x0 + TEXT_X, y0 + HEAD);
        let say = |r: &mut dyn Raster, s: &[u16], at: [i32; 2], c| lang::plain(|| self.window.draw_text_internal(vui, r, s, at[0], at[1] + LINE / 2, c, 0));
        for l in &does {
            say(r, l, [x, y], UI_COLORS[0]);
            y += LINE;
        }
        y += GAP;
        for l in &tip {
            say(r, l, [x, y], SOFT_INK);
            y += LINE;
        }
        if map {
            for (k, what) in MARKS.iter().enumerate() {
                let k = k as i32;
                let at = [x + (k % 2) * (room / 2), y + (k / 2) * MARK_H];
                r.stretch_blit(MARKS_ID, 0, at, [MARK_H - 2, MARK_H - 2], [k * MARK, 0], [MARK, MARK], 3, 1.0);
                say(r, &wide(&lang::text(what)), [at[0] + MARK_H + 2, at[1] + (MARK_H - LINE) / 2], UI_COLORS[0]);
            }
        }
        // the way there: an arrow as the camera looks, and how far
        if let Some(v) = way {
            let at = [x + MARK_H / 2, y + GAP + MARK_H / 2];
            r.fill_fan(EDGE, arrow(at, v.to, s.heading, 11.0));
            r.fill_fan(ARROW, arrow(at, v.to, s.heading, 8.5));
            let far = if other.is_some() { lang::fill("Your quest: {}", &[&steps(v.to)]) } else { steps(v.to) };
            say(r, &wide(&far), [x + MARK_H + 6, at[1] - LINE / 2], UI_COLORS[0]);
        }
        // how far along, and the buttons
        self.hits.push([x0, y0, x1, y1], BODY);
        let y = y1 - FOOT - BUTTON_H;
        let (n, of) = self.tour.map_or_else(|| self.progress(w), |i| {
            let shown = |n: usize| TOUR[..n].iter().filter(|t| t.shown(w)).count();
            (shown(i + 1), shown(TOUR.len()))
        });
        // a pad, and a player with no mouse, have the button named on it
        let (pad, keys) = (w.pad && !w.touch, !w.pad && !w.mouse);
        let own = if pad { "Select: " } else if keys { "Bksp: " } else { "" };
        let goal = self.tour.is_none() && t.goal() && !self.done;
        let last = self.tour.is_some() && t == Topic::Ready;
        let next = format!("{own}{}", lang::text(if goal { "Hide" } else if last { "Done" } else if self.tour.is_some() { "Next" } else { "Got it" }));
        let wide_as = |win: &Window, r: &dyn Raster, s: &str| (win.text_width(vui, r, &wide(s)) + 16).max(BUTTON_W);
        let on = [x1 - EDGE_X - wide_as(&self.window, r, &next), y, x1 - EDGE_X, y + BUTTON_H];
        self.face(vui, r, &next, on, NEXT, GOLD);
        let mut left = on[0];
        let other = if goal && t != Topic::Ready { Some("Later") } else if self.tour.is_some() && !last { Some("End") } else { None };
        if let Some(o) = other {
            let o = format!("{}{}", if own.is_empty() { "" } else { "Hold: " }, lang::text(o));
            let x = on[0] - 6 - wide_as(&self.window, r, &o);
            self.face(vui, r, &o, [x, y, on[0] - 6, y + BUTTON_H], SKIP, PLATE);
            left = x;
        }
        // the chapter and how many are done, over them, and a bar in the room they leave
        let say = |win: &Window, r: &mut dyn Raster, s: &str, x: i32| lang::plain(|| win.draw_text_internal(vui, r, &wide(s), x, y - GAP - LINE / 2, SOFT_INK, 0));
        let count = lang::fill("{} of {}", &[&n.to_string(), &of.to_string()]);
        let count_w = self.window.text_width(vui, r, &wide(&count));
        say(&self.window, r, &count, x1 - EDGE_X - count_w);
        if self.tour.is_none() {
            let k = self.goal.and_then(|g| GOALS.iter().find(|x| x.1 == g)).map_or(0, |g| g.0 as usize);
            say(&self.window, r, &lang::fill("Chapter {}: {}", &[&(k + 1).to_string(), &lang::text(CHAPTERS[k])]), x0 + EDGE_X);
        }
        let (x, m) = (x0 + EDGE_X, y + BUTTON_H / 2);
        let long = left - 10 - x;
        if long >= 20 {
            plate(vui, r, [x, m - 3, x + long, m + 3], PLATE);
            plate(vui, r, [x, m - 3, x + (long * n as i32 / of.max(1) as i32).max(3), m + 3], GOLD);
        }
        self.up = true;
    }

    fn face(&mut self, vui: &Vui, r: &mut dyn Raster, s: &str, a: [i32; 4], hit: i32, c: [f32; 4]) {
        plate(vui, r, a, c);
        let s = wide(s);
        let x = a[0] + (a[2] - a[0] - self.window.text_width(vui, r, &s)) / 2;
        lang::plain(|| self.window.draw_text_internal(vui, r, &s, x, (a[1] + a[3]) / 2, UI_COLORS[0], 0));
        self.hits.push(a, hit);
    }

    /// Where a button of it is: Hide or Next, Later or End, the small bar.
    #[cfg(test)]
    pub fn hit(&self, next: bool) -> [f32; 2] {
        let is = |id: i32| if next { matches!(id, NEXT | OPEN) } else { id == SKIP };
        (0..480).flat_map(|y| (-200..840).map(move |x| [x as f32, y as f32])).find(|&p| self.hits.at([p[0] + self.shift as f32, p[1]]).is_some_and(is)).unwrap()
    }
}

/// The card's measures, in the frame's pixels.
pub const WIDTH: i32 = 330;
const SCALE: f32 = 0.8;
const PIC: i32 = 66;
const EDGE_X: i32 = 20;
const TEXT_X: i32 = EDGE_X + PIC + 10;
const HEAD: i32 = 24;
const FOOT: i32 = 14;
const LINE: i32 = 15;
const GAP: i32 = 5;
const MARK_H: i32 = 19;
const BUTTON_H: i32 = 19;
const BUTTON_W: i32 = 64;
const EDGE: [f32; 4] = [0.35, 0.29, 0.20, 1.0];
const PLATE: [f32; 4] = [0.83, 0.78, 0.66, 1.0];
const GOLD: [f32; 4] = [0.90, 0.72, 0.30, 1.0];
const ARROW: [f32; 4] = [0.80, 0.16, 0.10, 1.0];
const SOFT_INK: [f32; 4] = [0.27, 0.20, 0.10, 1.0];

fn plate(vui: &Vui, r: &mut dyn Raster, a: [i32; 4], c: [f32; 4]) {
    vui.fill_rectangle(r, [[a[0], a[1]], [a[2], a[3]]], EDGE);
    vui.fill_rectangle(r, [[a[0] + 1, a[1] + 1], [a[2] - 1, a[3] - 1]], c);
}

/// Whether the character has the mouse and touch in the world.
pub fn mouse() -> bool {
    !qol::off(qol::NO_MOUSE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PC: Way = Way { pad: false, touch: false, pc: true, mouse: true, map: true, finder: true, jump: true, boon: true };

    fn who(n: &str) -> Giver {
        Giver { name: n.into(), to: [30.0, -40.0], level: 1, ..Default::default() }
    }

    /// A new character at its start, its first quest there to take.
    fn start() -> See {
        See { level: 1, well: true, marks: true, giver: Some(who("Juno Felligan")), ..Default::default() }
    }

    struct Run {
        t: Tutorial,
        s: See,
        w: Way,
        now: i64,
    }

    impl Run {
        /// Time passes, as the game has it.
        fn go(&mut self, ms: i64) -> Option<Topic> {
            for _ in 0..ms / 100 {
                self.now += 100;
                self.t.look(&self.s, self.now);
                self.t.frame(&self.w, &self.s, self.now);
                self.t.up = self.t.card.is_some();
            }
            self.t.card
        }

        /// The player does what is up; the next thing up once it is praised.
        fn did(&mut self, t: Topic) -> Option<Topic> {
            self.t.saw(t);
            self.go(PRAISE_READ + 300)
        }

        fn take(&mut self, q: &str, step: &str) {
            (self.s.quests, self.s.giver, self.s.steps) = (vec![q.into()], None, vec![who(step)]);
        }

        /// The quest handed in: gone, and its experience.
        fn hand_in(&mut self, level: i32) {
            (self.s.quests, self.s.steps, self.s.hunt, self.s.giver) = (Vec::new(), Vec::new(), false, Some(who("Juno Felligan")));
            (self.s.level, self.s.exp) = (level, self.s.exp + 100);
        }

        fn tap(&mut self) {
            assert!(self.t.button(&self.w, &self.s, true, self.now));
            assert!(self.t.button(&self.w, &self.s, false, self.now + 50));
        }

        fn hold(&mut self) {
            assert!(self.t.button(&self.w, &self.s, true, self.now));
            self.go(HOLD + 100);
            assert!(self.t.button(&self.w, &self.s, false, self.now), "let go of, it is the card's still");
        }
    }

    fn new_one() -> Run {
        crate::settings::testing::reset(false);
        want("Arwen", true);
        let mut t = Tutorial::default();
        t.enter(4, "Arwen", 1);
        t.boon = Some("4x experience for 4 hours".into());
        Run { t, s: start(), w: PC, now: 0 }
    }

    #[test]
    fn the_pictures_are_read() {
        for (id, png) in CARDS.iter().flat_map(|c| pictures(c.topic)) {
            let i = picture(png).unwrap();
            let want = if id == MARKS_ID { [4 * MARK, MARK] } else { [PICTURE; 2] };
            assert_eq!([i.width as i32, i.height as i32], want, "{id:x}");
        }
        // one id is one picture, and every card is a thing to do or a moment's
        for a in &CARDS {
            assert!(CARDS.iter().all(|b| (a.id == b.id) == (a.png == b.png)) && a.id != MARKS_ID, "{:?}", a.topic);
            assert!(a.topic.goal() != TIPS.contains(&a.topic), "{:?}", a.topic);
        }
        assert!(GOALS.windows(2).all(|g| g[0].0 <= g[1].0) && GOALS.last().unwrap().1 == Topic::Ready);
    }

    /// On when asked for at creation; a new character's alone. The controls: another name, an old
    /// character of the name, one turned off.
    #[test]
    fn a_new_character_has_it_unless_turned_off() {
        let _ = new_one();
        want("Brakk", true);
        want("Brakk", false);
        want("Dora", true);
        assert_eq!((enter(1, "Brakk", 1), enter(2, "Cleo", 1), enter(3, "Dora", 20), enter(5, "Arwen", 1)), (None, None, None, None));
    }

    /// From the first step to level 10: each thing comes as the one before is done, and it is
    /// over with all of them ticked.
    #[test]
    fn the_first_ten_levels() {
        use Topic::*;
        let mut r = new_one();
        assert_eq!(r.go(200), Some(Move));
        assert_eq!(r.go(600_000), Some(Move), "only doing it moves it on");
        assert_eq!(r.did(Move), Some(Quest));
        r.take("A Tunic", "Tailor McQuaid");
        assert_eq!(r.go(3000), Some(Boon), "taken: the boon, before the quest pays");
        assert_eq!(r.did(Boon), Some(First));
        r.s.wear = Some("Rogue's Tunic".into());
        r.hand_in(2);
        assert_eq!(r.go(3000), Some(Wear));
        (r.s.wear, r.s.worn) = (None, 1);
        assert_eq!(r.go(3000), Some(Train));
        assert_eq!(r.did(Train), Some(Second));
        r.take("The Spiritmaster and the Coachman", "Spiritmaster Dean");
        assert_eq!(r.go(500), Some(Bind), "the quest sends the player there");
        r.s.steps = vec![who("Coachman Dudley")];
        assert_eq!(r.did(Bind), Some(Coach));
        r.s.steps = vec![who("Juno Felligan")];
        assert_eq!(r.did(Coach), Some(Second));
        r.hand_in(3);
        assert_eq!(r.go(3000), Some(Abilities));
        assert_eq!(r.did(Abilities), Some(Map));
        assert_eq!(r.did(Map), Some(Switch));
        assert_eq!(r.did(Switch), Some(Third));
        r.take("Rat Fur", "x");
        (r.s.hunt, r.s.prey) = (true, Some(who("large rat")));
        assert_eq!(r.go(500), Some(Fight));
        r.s.fighting = true;
        r.go(2000);
        (r.s.fighting, r.s.exp) = (false, r.s.exp + 50);
        assert_eq!(r.go(3000), Some(Loot), "won");
        assert_eq!(r.did(Loot), Some(Third));
        (r.s.hunt, r.s.steps, r.s.loot) = (false, vec![who("Juno Felligan")], 3);
        r.hand_in(4);
        assert_eq!(r.go(3000), Some(Sell));
        assert_eq!(r.did(Sell), Some(Bank));
        r.did(Bank);
        let n = r.t.progress(&PC);
        assert_eq!(n, (17, 20));
        assert_eq!(r.t.next(&PC, &r.s, r.now).1, Fifth, "level 4: a group comes at 5");
        for l in [5, 5] {
            r.take("Bandits", "x");
            r.go(500);
            r.hand_in(l);
            r.go(8000);
        }
        assert_eq!(r.t.next(&PC, &r.s, r.now).1, Group);
        r.s.grouped = true;
        r.s.giver = None;
        r.go(20_000);
        assert_eq!(r.t.next(&PC, &r.s, r.now).1, Ready);
        assert!(words(Ready, &PC, &r.s, &Binds::default()).1.contains("level 7"));
        r.s.level = 10;
        r.go(200_000);
        assert!(!r.t.on() && !r.t.has(), "done with");
        r.t.enter(4, "Arwen", 10);
        assert!(!r.t.has());
    }

    /// No button loses it: Hide makes it small, and it goes on and ticks; a new chapter opens it.
    #[test]
    fn hidden_it_goes_on() {
        let mut r = new_one();
        r.go(200);
        r.tap();
        assert!(r.t.small(&r.s) && r.t.card == Some(Topic::Move));
        assert_eq!(r.did(Topic::Move), Some(Topic::Quest));
        assert!(r.t.small(&r.s), "the next thing, small too");
        // a login later
        r.t.enter(4, "Arwen", 1);
        assert_eq!(r.go(300), Some(Topic::Quest));
        assert!(r.t.small(&r.s));
        let pad = Way { pad: true, ..PC };
        assert!(!r.t.button(&pad, &r.s, true, r.now), "Select is the game's while it is small");
        r.take("A Tunic", "x");
        r.go(3000);
        r.did(Topic::Boon);
        assert!(r.t.small(&r.s));
        r.hand_in(2);
        r.go(5000);
        assert_eq!(r.t.card, Some(Topic::Train));
        assert!(!r.t.small(&r.s), "chapter 2");
        r.s.fighting = true;
        assert!(r.t.small(&r.s), "out of the way of a fight");
    }

    /// Later puts one thing off, not done, and it comes back; the last cannot be put off.
    #[test]
    fn later_is_not_done() {
        let mut r = new_one();
        r.go(200);
        r.did(Topic::Move);
        r.take("A Tunic", "x");
        assert_eq!(r.go(3000), Some(Topic::Boon));
        r.hold();
        assert_eq!(r.t.card, Some(Topic::First));
        assert!(!r.t.ticked(Topic::Boon));
        assert_eq!(r.go(LATER - 5000), Some(Topic::First));
        assert_eq!(r.go(10_000), Some(Topic::Boon), "back");
        (r.s.quests, r.s.marks) = (Vec::new(), true);
        r.s.giver = None;
        r.t.seen.as_mut().unwrap().topics = GOALS.iter().filter(|g| g.1 != Topic::Ready).fold(0, |b, g| b | g.1.bit());
        assert_eq!(r.go(300), Some(Topic::Ready));
        r.hold();
        assert_eq!(r.t.card, Some(Topic::Ready));
        assert!(r.t.on());
    }

    /// `/tips off` pauses it where it is, over a login too, and `/tips` goes on from there.
    #[test]
    fn paused_it_keeps_its_place() {
        let mut r = new_one();
        r.go(200);
        r.did(Topic::Move);
        let at = r.t.progress(&PC);
        r.t.pause();
        assert!(!r.t.on() && r.t.has());
        r.t.enter(4, "Arwen", 1);
        assert!(!r.t.on() && r.t.has() && r.go(1000).is_none());
        r.t.start();
        assert_eq!((r.go(300), r.t.progress(&PC)), (Some(Topic::Quest), at));
    }

    /// What is done out of its turn is ticked as it is done, and one to be read says so.
    #[test]
    fn done_out_of_turn() {
        let mut r = new_one();
        r.go(200);
        r.t.saw(Topic::Map);
        assert_eq!((r.go(300), r.t.ticked(Topic::Map)), (Some(Topic::Move), true));
        r.t.saw(Topic::Coach);
        assert_eq!(r.go(300), Some(Topic::Coach), "met: what the coachman is for");
        r.tap();
        assert_eq!(r.go(300), Some(Topic::Move));
        r.t.saw(Topic::Coach);
        assert_eq!(r.go(300), Some(Topic::Move), "once");
    }

    /// A quest dropped is not one handed in, nor is a world's change, and a quest's own
    /// experience is no fight won.
    #[test]
    fn only_what_is_done_counts() {
        let mut r = new_one();
        r.take("A Tunic", "x");
        r.go(1000);
        r.s.quests.clear();
        r.go(20_000);
        r.s.exp += 10;
        r.go(1000);
        assert_eq!(r.t.seen.unwrap().finished, 0);
        r.take("A Tunic", "x");
        r.go(20_000);
        r.hand_in(2);
        r.go(1000);
        assert_eq!(r.t.seen.unwrap().finished, 1);
        assert!(!r.t.ticked(Topic::Fight));
    }

    /// A moment's card comes over the thing to do for a while and gives it back; it is no tick.
    #[test]
    fn a_moment_comes_and_goes() {
        let mut r = new_one();
        r.go(5000);
        let was = r.t.progress(&PC);
        r.s.died = true;
        assert_eq!(r.go(300), Some(Topic::Death));
        assert_eq!(r.go(STAY + 1000), Some(Topic::Move));
        r.s.hurt = true;
        assert_eq!(r.go(3000), Some(Topic::Rest));
        r.tap();
        assert_eq!((r.go(300), r.t.progress(&PC)), (Some(Topic::Move), was));
        assert_eq!(r.go(300_000), Some(Topic::Move), "each once");
        r.s.level = 4;
        assert_eq!(r.go(300), Some(Topic::Shout));
    }

    /// A server with no boon, map or group finder: fewer things to do, none of them those.
    #[test]
    fn what_is_not_there_is_no_step() {
        let mut r = new_one();
        r.w = Way { boon: false, map: false, finder: false, ..PC };
        assert_eq!(r.t.progress(&r.w).1, 17);
        r.go(200);
        r.did(Topic::Move);
        r.take("A Tunic", "x");
        assert_eq!(r.go(3000), Some(Topic::First));
    }

    /// The PC interface's cards name its own window keys, and a pad's the Start menu.
    #[test]
    fn the_pc_cards_name_the_windows_keys() {
        crate::settings::testing::reset(false);
        let (b, s) = (Binds::default(), See::default());
        let all = |w: &Way| [Topic::Wear, Topic::Scroll, Topic::Abilities].map(|t| { let (a, c) = words(t, w, &s, &b); a + " " + &c });
        let pc = all(&PC);
        assert!(pc[0].contains("Press I,") && pc[1].contains("Press I,") && pc[2].contains("Press K "), "{pc:?}");
        for line in all(&Way { pc: false, ..PC }) {
            assert!(line.contains("choose") && !line.contains("Press -"), "{line}");
        }
    }

    /// `/tips all` is for reading: it ticks nothing, and the tutorial goes on after.
    #[test]
    fn the_tour() {
        let mut r = new_one();
        r.go(200);
        r.t.read();
        r.w = Way { finder: false, ..PC };
        let mut n = 0;
        while r.t.touring() {
            n += 1;
            r.go(300);
            r.tap();
        }
        assert_eq!((n, r.t.progress(&PC).0), (TOUR.len() - 1, 0));
        assert_eq!(r.go(300), Some(Topic::Move));
        let mut old = Tutorial::default();
        old.start();
        assert!(old.touring(), "an older character's /tips");
    }

    /// The words name the player's own keys and buttons, and are short.
    #[test]
    fn the_words_follow_the_controls() {
        let (mut b, s) = (Binds::default(), See { wear: Some("Militia Bracer".into()), scroll: Some("Minor Shielding".into()), ..start() });
        let pad = Way { pad: true, pc: false, ..PC };
        assert_eq!(words(Topic::Move, &PC, &s, &b).0, "Walk with W A S D.");
        assert_eq!(words(Topic::Quest, &PC, &s, &b).0, "Talk to Juno Felligan.");
        assert!(words(Topic::Fight, &pad, &s, &b).0.starts_with("|8 picks a target. |x"));
        b.bind_key(binds::row_named("attack").unwrap(), "y");
        assert!(words(Topic::Fight, &PC, &s, &b).0.contains("Y attacks"));
        let q = |s: &See| words(Topic::Second, &PC, s, &b);
        assert_eq!(q(&s).0, "Juno Felligan has a quest for you.");
        // told to put abilities on the bar only while one is on none
        assert!(words(Topic::Abilities, &PC, &See { unslotted: true, ..s.clone() }, &b).1.starts_with("Put them"));
        assert!(words(Topic::Abilities, &PC, &s, &b).1.starts_with("They are"));
        let on = See { quests: vec!["q".into()], steps: vec![Giver { line: "Get a tunic.".into(), ..who("Tailor McQuaid") }], ..s.clone() };
        assert_eq!(q(&on), ("Next, talk to Tailor McQuaid.".into(), "Get a tunic.".into()));
        assert!(q(&See { hunt: true, ..on.clone() }).0.contains("creatures"));
        // gear to put on does not hide where the quest goes
        assert_eq!(aside(Topic::Wear, &on).map(|g| g.name.as_str()), Some("Tailor McQuaid"));
        assert!(aside(Topic::Wear, &s).is_none() && aside(Topic::Move, &on).is_none());
        let long = See { boon: Some("150% experience for 2 hours and 30 minutes".into()), ..on.clone() };
        for w in [PC, pad, Way { touch: true, ..pad }, Way { pc: false, mouse: false, map: false, ..PC }] {
            for s in [s.clone(), See { level: 10, ..Default::default() }, See { level: 6, ..Default::default() }, See::default(), long.clone()] {
                for c in &CARDS {
                    let (does, tip) = words(c.topic, &w, &s, &b);
                    assert!(!does.is_empty() && !does.contains("{}") && !tip.contains("{}"), "{does} {tip}");
                    assert!(does.len() <= 70 && tip.len() <= 64, "{does} {tip}");
                }
            }
        }
    }

    /// The arrow points up at what the camera looks at, and right of it to its right: facing
    /// down the map, right is the map's left.
    #[test]
    fn the_arrow_turns_with_the_camera() {
        use std::f32::consts::{FRAC_PI_2, PI};
        let tip = |to, h| arrow([0, 0], to, h, 10.0)[0];
        assert_eq!(tip([0.0, 50.0], 0.0), [0, -10], "ahead");
        assert_eq!(tip([-50.0, 0.0], 0.0), [10, 0], "to the right");
        assert_eq!(tip([0.0, 50.0], FRAC_PI_2), [10, 0], "looking right across the map, down is to the right");
        assert_eq!(tip([0.0, 50.0], PI), [0, 10], "behind");
        assert_eq!((steps([30.0, -40.0]), steps([3.0, 4.0])), ("50 steps".into(), "Right here!".into()));
    }
}
