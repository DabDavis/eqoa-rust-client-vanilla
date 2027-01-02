//! The quest marks on the map (the user: "add quest markers for givers to the
//! map too", "only if eligible for the class/level", "on the quest icon on the
//! map have hover tooltip with quest info"): what a server sends for the
//! player (`net::session::OP_QUEST_MARKERS_DATA`, go-eqoa-server's), or on a
//! server that sends none (the reference server) the client's own guide's (`questguide`,
//! each card's first line "<NPC> (guide)"), a gold "!" at each giver of a
//! quest the player may take and a
//! "?" where a step of its quests can be done now (Jibrish, 2027-01-02: "only
//! for completion steps of a quest", the "!" "only for new unlogged quests"):
//! somebody to talk to, a hand-in with all it asks held, a place to reach. A
//! hand-in not yet all held has a grey "?" ('Industry standard is "grey ?" for a
//! quest completion step that you haven't done the pre-requisits on'), and a
//! repeatable quest's "!" and "?" are blue. Where creatures are to be hunted has
//! two small crossed swords, a seller of what a step asks a coin bag, and a
//! travel NPC on the way no mark, only its row in the list. All are over the map's other markers
//! (`markers`), each with a card of its quests drawn as theirs are: the name
//! and levels, the start of the offer or the step's journal line, and the
//! rewards or what the step needs. As a marker's, the card shows under the
//! mouse, for a finger that tapped the mark (tapped again, the waypoint goes
//! on it; a click puts it there at once) and under the pad's middle cross once
//! the map is panned. Quest Markers (Extended's Quests page, and the map's own
//! J or R3) hides them, and then the server is asked for none. An ability
//! quest's mark (petition 2285, a player's "highlights the ability quest
//! differently compared to other quest", the owner's yes of 2026-11-17: a
//! quest the server flags as giving the player's class an ability,
//! `net::session::QUEST_FLAG_ABILITY`, or the guide's own `ability`) has its name
//! on the card in green ([`ABILITY`]) with " - Ability" after it whatever its kind, as on the minimap
//! and the tracker; a step's mark keeps the colour that says what to do there.
//!
//! The quest filters (the owner, 2026-12-09: "When they click quests lets add
//! some filters ... spell quests ... armor quests ... quests that eventually
//! unlock a new place ... Epic/path quests ... Hunt & Gather quests", "show you
//! the next one on the chain ... it should say that its for level 40"): on a
//! server that takes one (`net::session::QUEST_MARKS_FILTERS`), the Quests
//! button (J, R3) opens a list ([`FilterList`]) of [`Filter`]'s rows and Hide
//! New Quests (the player's own stay); a filter is kept (`settings::quest_filter`) and told to the server,
//! whose set is then the filter's quests and the quests that lead to them, and
//! the next of each chain the player's level keeps from it, flagged for later
//! (`net::session::QUEST_FLAG_LATER`): such a mark is faded ([`LATER`]) and
//! its card says the level ("For level 40"). Weres & Vampires (the owner,
//! 2026-12-10; Live petition 5996: a player did a quest not knowing it opens
//! the ratwere line) is the were lines', the werehunters' and the vampires'
//! quests; a server that takes it says on such a card "Starts the ratwere
//! line", and one before it shows every quest for it.

use super::view::View;
use net::session::{QuestMark, QuestSide};
use render::ui::{Quad, Ui};

/// A quest to take's mark: gold, as the game's own gold words are.
pub const TAKE: [f32; 4] = [1.0, 0.82, 0.25, 1.0];
/// A step's "?" where there is somebody to see or a place to reach: gold, as the
/// "?" over the NPC's head.
pub const STEP: [f32; 4] = TAKE;
/// The ring of a hunt's crossed swords: the creatures a step kills or loots, red.
pub const HUNT: [f32; 4] = [1.0, 0.35, 0.3, 1.0];
/// An ability quest's name on a card (whatever the mark) and the tracker: green, apart from the gold, the pale, the orange and the
/// waypoints' magenta.
pub const ABILITY: [f32; 4] = [0.4, 1.0, 0.55, 1.0];
/// A step's "?" while it cannot be done yet (a hand-in not all held): grey.
pub const WAIT: [f32; 4] = [0.66, 0.67, 0.7, 1.0];
/// The "!" and "?" of quests that may every one be done again (the owner, 2027-01-01:
/// "use a blue ! for repeatable quests").
pub const REPEAT: [f32; 4] = [0.35, 0.65, 1.0, 1.0];
/// What an ability quest's name says after it on a card.
pub const ABILITY_TAG: &str = " - Ability";
/// A mark whose quests are all for later (a filter's, `QUEST_FLAG_LATER`):
/// faded, whatever its kind.
pub const LATER: [f32; 4] = [0.62, 0.6, 0.55, 1.0];
/// A quest for later's line on a card: the level it is taken at.
const LATER_LINE: [f32; 4] = [1.0, 0.6, 0.35, 1.0];

/// The map's quest filters (the Quests list), each kept by its key
/// (`settings::quest_filter`): every quest, or one kind of quest and the
/// quests that lead to it (go-eqoa-server's `markFilter*` bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Spells,
    Armor,
    Places,
    Epic,
    Hunt,
    Weres,
    /// class masteries unlocked, and gear of any kind: only from a server that
    /// sorts them (`net::session::QUEST_MARKS_FILTERS_MORE`)
    Mastery,
    Gear,
}

impl Filter {
    /// The list's filters, in its order.
    pub const LIST: [Filter; 9] = [Filter::All, Filter::Hunt, Filter::Spells, Filter::Armor, Filter::Gear, Filter::Mastery, Filter::Weres, Filter::Epic, Filter::Places];

    /// Whether only a server that sorts more kinds takes it.
    pub fn more(self) -> bool {
        matches!(self, Filter::Mastery | Filter::Gear)
    }

    /// Whether a search for `words` (lower case) means this kind: by its name
    /// or what players call it.
    pub fn called(self, words: &str) -> bool {
        let names = match self {
            Filter::All => return false,
            Filter::Hunt => "hunt & gather quests|hunt and gather quests|h&g|hng|gathering",
            Filter::Spells => "spell quests|spells|ability quests|abilities",
            Filter::Armor => "armor quests|armour quests",
            Filter::Gear => "gear quests|weapon quests|jewelry quests|item quests",
            Filter::Mastery => "cm unlocks|cm quests|class mastery unlocks|mastery quests",
            Filter::Weres => "wereforms|were quests|weres & vampires|werewolf quests|vampire quests",
            Filter::Epic => "epic & path quests|epic and path quests|path quests",
            Filter::Places => "new places|place quests|unlock quests",
        };
        words.chars().count() >= 2 && names.split('|').any(|n| n.starts_with(words) || n.split(' ').any(|w| w.starts_with(words)))
    }

    /// Its row in the list and on the Quests button.
    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Spells => "Spells",
            Filter::Armor => "Armor",
            Filter::Places => "New Places",
            Filter::Epic => "Epic & Path",
            Filter::Hunt => "Hunt & Gather",
            Filter::Weres => "Wereforms",
            Filter::Mastery => "CM Unlocks",
            Filter::Gear => "Gear",
        }
    }

    /// Its key in the options file.
    pub fn key(self) -> &'static str {
        match self {
            Filter::All => "all",
            Filter::Spells => "spells",
            Filter::Armor => "armor",
            Filter::Places => "places",
            Filter::Epic => "epic",
            Filter::Hunt => "hunt",
            Filter::Weres => "weres",
            Filter::Mastery => "mastery",
            Filter::Gear => "gear",
        }
    }

    /// The filter a key names (every quest for one it does not).
    pub fn from_key(k: &str) -> Filter {
        Filter::LIST.into_iter().find(|f| f.key() == k).unwrap_or_default()
    }

    /// Its bit as the server takes it (0 every quest).
    pub fn bits(self) -> u8 {
        match self {
            Filter::All => 0,
            Filter::Spells => 1,
            Filter::Armor => 2,
            Filter::Places => 4,
            Filter::Epic => 8,
            Filter::Hunt => 16,
            Filter::Weres => 32,
            Filter::Mastery => 64,
            Filter::Gear => 128,
        }
    }
}

/// A row of the Quests list: a filter, or the marks hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Show(Filter),
    Hide,
}

/// The list's rows: the filters, then Hide New Quests.
pub fn rows() -> Vec<Row> {
    Filter::LIST.into_iter().map(Row::Show).chain([Row::Hide]).collect()
}

/// A row's words.
pub fn row_label(r: Row) -> &'static str {
    match r {
        Row::Show(f) => f.label(),
        Row::Hide => "Hide New Quests",
    }
}

/// The Quests list: whether it is up and its selected row.
#[derive(Clone, Debug, Default)]
pub struct FilterList {
    pub open: bool,
    pub sel: usize,
}

/// A badge's inside under its glyph, and its outline.
const BADGE: [f32; 4] = [0.08, 0.07, 0.05, 0.92];
const OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
/// The card's lines: the NPC, a quest's name, its line, its detail.
const NPC: [f32; 4] = [0.95, 0.93, 0.86, 1.0];
const NAME: [f32; 4] = [1.0, 0.82, 0.25, 1.0];
const LINE: [f32; 4] = [1.0, 0.97, 0.85, 1.0];
const DETAIL: [f32; 4] = [0.72, 0.9, 1.0, 1.0];

/// The marks the server sent last, and the one a finger tapped.
#[derive(Default)]
pub struct QuestMarks {
    pub marks: Vec<QuestMark>,
    /// the mark whose card a finger tapped up (`Map::click`)
    pub pinned: Option<usize>,
}

impl QuestMarks {
    /// The frame's set (the session's, none with Quest Markers off); a new
    /// one lets the tapped card go.
    pub fn set(&mut self, marks: &[QuestMark]) {
        if self.marks != marks {
            self.marks = marks.to_vec();
            self.pinned = None;
        }
    }

    /// The marks of world `world` (`gWorldInfo`'s index), with their indices.
    pub fn of_world(&self, world: i32) -> impl Iterator<Item = (usize, &QuestMark)> {
        self.marks.iter().enumerate().filter(move |(_, m)| m.world as i32 == world)
    }

    /// The mark under window pixel `s` of view `v` in a `size` window, of
    /// world `world`: the nearest within `reach` window pixels of its middle.
    pub fn under(&self, world: i32, v: View, size: (u32, u32), s: [f32; 2], reach: f32) -> Option<usize> {
        self.of_world(world)
            .filter(|(_, m)| drawn(m.kind))
            .map(|(i, m)| {
                let p = v.to_window(size, [m.x, m.z]);
                (i, (p[0] - s[0]).hypot(p[1] - s[1]), pictured(m.kind))
            })
            .filter(|&(_, d, _)| d <= reach)
            // (of two at one NPC the one with a letter, as it is drawn)
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)))
            .map(|(i, _, _)| i)
    }
}

/// Whether a mark of `kind` is a picture, no letter: a hunt's swords, a
/// seller's bag.
pub fn pictured(kind: u8) -> bool {
    matches!(kind, 3 | 6)
}

/// Whether a mark of `kind` is drawn: a travel NPC on the way (5) is in the list
/// alone (a coachman has his horse).
pub fn drawn(kind: u8) -> bool {
    kind != 5
}

/// A mark's glyph (none for one without a letter) and colour: its kind's,
/// blue for quests to take or steps to do whose quests may all be done again,
/// faded for one whose
/// quests are all for later (`QuestMark::later`).
pub fn look(kind: u8, later: bool, repeat: bool) -> (&'static str, [f32; 4]) {
    let (glyph, color) = match kind {
        1 => ("!", TAKE),
        3 => ("", HUNT),
        4 => ("?", WAIT),
        5 | 6 => ("", STEP),
        _ => ("?", STEP),
    };
    (glyph, if later { LATER } else if repeat && matches!(kind, 1 | 2) { REPEAT } else { color })
}

/// Whose a quest is, as the map says it, and its colour: as the towns' names
/// have it, light blue the good's, pink the evil's (Jibrish, 2027-01-01: "note
/// if the quest is evil, good or neutral").
pub fn side_words(s: QuestSide) -> Option<(&'static str, [f32; 4])> {
    match s {
        QuestSide::Good => Some(("Good", super::markers::GOOD)),
        QuestSide::Evil => Some(("Evil", super::markers::EVIL)),
        QuestSide::Neutral => Some(("Neutral", super::markers::NEUTRAL)),
        QuestSide::Unknown => None,
    }
}

/// The sides of quests together, each once: "Evil", "Good/Evil"; none known,
/// none. Of several sides the colour is the neutral's.
pub fn sides_words(sides: impl Iterator<Item = QuestSide>) -> Option<(String, [f32; 4])> {
    let mut all: Vec<QuestSide> = sides.collect();
    all.sort();
    all.dedup();
    let known: Vec<(&str, [f32; 4])> = all.into_iter().filter_map(side_words).collect();
    let color = if known.len() == 1 { known[0].1 } else { super::markers::NEUTRAL };
    (!known.is_empty()).then(|| (known.iter().map(|k| lang::text(k.0)).collect::<Vec<_>>().join("/"), color))
}

/// Mark `m`'s card: its lines and their colours (wrapped when drawn,
/// `markers::draw_lines_card`), the NPC first, then each quest's name and
/// levels, its line and its detail.
pub fn card(m: &QuestMark) -> Vec<(String, [f32; 4])> {
    let mut out = vec![(m.npc.clone(), NPC)];
    for q in &m.quests {
        let levels = match q.levels {
            (0, 0) => String::new(),
            (a, b) if a == b => format!(" (level {a})"),
            (a, b) => format!(" (levels {a}-{b})"),
        };
        if q.ability {
            out.push((format!("{}{}{}", lang::server(&q.name), lang::text(&levels), lang::text(ABILITY_TAG)), ABILITY));
        } else {
            out.push((format!("{}{}", lang::server(&q.name), lang::text(&levels)), NAME));
        }
        if let Some((side, color)) = side_words(q.side) {
            out.push((format!("{side} quest"), color));
        }
        // a filter's quest for later: the level it is taken at
        if q.later {
            out.push((format!("For level {}: not yet", q.levels.0.max(1)), LATER_LINE));
        }
        for (text, color) in [(&q.line, LINE), (&q.detail, DETAIL)] {
            if !text.trim().is_empty() {
                out.push((lang::server(text).into_owned(), color));
            }
        }
    }
    out
}

/// The marks as the minimap's (`mini::Mark`): a quest to take a gold "!"
/// (`QuestOffer`), a step to do a "?" (`QuestStep`), a hunt crossed swords
/// (`QuestHunt`), a seller a bag (`QuestSeller`), a hand-in not all
/// held a grey "?" (`QuestWait`), each with its card for a tooltip.
pub fn mini_marks(marks: &[QuestMark]) -> Vec<super::mini::Mark> {
    use super::mini::{Mark, MarkKind};
    marks
        .iter()
        .filter(|m| drawn(m.kind))
        .map(|m| Mark { kind: match m.kind { 1 => MarkKind::QuestOffer, 3 => MarkKind::QuestHunt, 4 => MarkKind::QuestWait, 6 => MarkKind::QuestSeller, _ => MarkKind::QuestStep }, world: m.world as i32, at: [m.x, m.z], tip: card(m), later: m.later(), repeat: m.repeat() })
        .collect()
}

fn rect(ui: &mut Ui, white: usize, r: [f32; 4], color: [f32; 4]) {
    ui.push(Quad { tex: white, blend: 3, pos: [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]], uv: [[0.5, 0.5]; 4], color, clip: None });
}

/// A convex shape of corners `c` (in units of `r` about `p`).
fn shape(ui: &mut Ui, white: usize, p: [f32; 2], r: f32, c: &[[f32; 2]], color: [f32; 4]) {
    let at = |q: [f32; 2]| [p[0] + q[0] * r, p[1] + q[1] * r];
    for w in c[1..].windows(2) {
        ui.push(Quad { tex: white, blend: 3, pos: [at(c[0]), at(w[0]), at(w[1]), at(w[1])], uv: [[0.5, 0.5]; 4], color, clip: None });
    }
}

const STEEL: [f32; 4] = [0.88, 0.91, 0.96, 1.0];
const HILT: [f32; 4] = [0.95, 0.7, 0.25, 1.0];
const BAG: [f32; 4] = [0.78, 0.55, 0.28, 1.0];

/// Two small crossed swords about `p`, `r` frame pixels to a tip (Jibrish,
/// 2027-01-02, for where to hunt), dark round their edges.
pub fn draw_swords(ui: &mut Ui, white: usize, p: [f32; 2], r: f32) {
    // along a sword from its pommel (-1) to its tip (1), and across it
    let bar = |s: f32, a: f32, b: f32, w: f32, tip: f32| -> Vec<[f32; 2]> {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        [[a, -w], [b, -w], [b + tip, 0.0], [b, w], [a, w]].map(|[l, c]| [s * (l + c) * D, (c - l) * D]).to_vec()
    };
    for s in [1.0, -1.0] {
        for (g, blade, hilt) in [(0.13, BADGE, BADGE), (0.0, STEEL, HILT)] {
            shape(ui, white, p, r, &bar(s, -0.5, 0.78 + g * 0.5, 0.13 + g, 0.22 + g), blade);
            shape(ui, white, p, r, &bar(s, -1.0 - g, -0.5, 0.1 + g, 0.0), hilt);
            shape(ui, white, p, r, &bar(s, -0.56 - g, -0.38 + g, 0.36 + g, 0.0), hilt);
        }
    }
}

/// A small coin bag about `p`, `r` frame pixels from its middle to its foot.
pub fn draw_bag(ui: &mut Ui, white: usize, p: [f32; 2], r: f32) {
    for (g, bag, tie) in [(0.13, BADGE, BADGE), (0.0, BAG, TAKE)] {
        let body: Vec<[f32; 2]> = (0..16).map(|i| i as f32 * std::f32::consts::TAU / 16.0).map(|a| [a.cos() * (0.78 + g), 0.34 + a.sin() * (0.62 + g)]).collect();
        shape(ui, white, p, r, &body, bag);
        shape(ui, white, p, r, &[[-0.5 - g, -0.95 - g], [0.5 + g, -0.95 - g], [0.24 + g, -0.3], [-0.24 - g, -0.3]], bag);
        shape(ui, white, p, r, &[[-0.36 - g, -0.5 - g], [0.36 + g, -0.5 - g], [0.36 + g, -0.3 + g], [-0.36 - g, -0.3 + g]], tie);
    }
    // a coin on it
    shape(ui, white, p, r, &[[0.0, 0.04], [0.3, 0.36], [0.0, 0.68], [-0.3, 0.36]], TAKE);
}

/// A [`pictured`] mark's picture.
pub fn draw_picture(ui: &mut Ui, white: usize, kind: u8, p: [f32; 2], r: f32) {
    if kind == 3 { draw_swords(ui, white, p, r) } else { draw_bag(ui, white, p, r) }
}

/// A mark as drawn: its kind, whether all for later and whether all may be done
/// again (`look`), and its frame point.
pub type Shown = (u8, bool, bool, [f32; 2]);

/// The marks at their frame points (their kinds,
/// whether for later, whether they may be done again), `r` frame pixels from a badge's middle to its edge and
/// `o` its ring: dark inside a ring of the mark's colour, its glyph over it in
/// the map's words; a [`pictured`] mark has its picture.
pub fn draw_marks(ui: &mut Ui, assets: &crate::ui::UiAssets, vui: &vi::ui::Vui, white: usize, shown: &[Shown], r: f32, o: f32) {
    for &(kind, later, repeat, p) in shown {
        for (grow, color) in [(o * 2.0, OUTLINE), (o, look(kind, later, repeat).1), (0.0, BADGE)] {
            rect(ui, white, [p[0] - r - grow, p[1] - r - grow, p[0] + r + grow, p[1] + r + grow], color);
        }
        if pictured(kind) {
            draw_picture(ui, white, kind, p, r * 0.88);
        }
    }
    let mut raster = assets.raster(ui);
    for &(kind, later, repeat, p) in shown.iter().filter(|m| !pictured(m.0)) {
        let (glyph, color) = look(kind, later, repeat);
        vui.draw_centered_string_ex(&mut raster, &vi::ui::wide(glyph), p[0].round() as i32, p[1].round() as i32, color, 0, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::session::MarkQuest;

    fn mark(kind: u8, world: u8, x: f32, z: f32) -> QuestMark {
        QuestMark {
            kind,
            world,
            x,
            z,
            npc: "Malsis".into(),
            quests: vec![MarkQuest { name: "The pincers".into(), levels: (1, 10), line: "You there, will you prove your worth?".into(), detail: "430 XP, Smoldering Aura".into(), ability: false, later: false, repeat: false, side: Default::default() }],
        }
    }

    /// The mark under a pointer is the nearest of the world shown within
    /// reach; the controls: another world's mark at the same place is never
    /// under it, and past reach none is. A new set lets a tapped card go, the
    /// same set keeps it.
    #[test]
    fn the_mark_under_a_pointer() {
        let v = View { center: [100.0, 200.0], scale: 1.0 };
        let size = (1280, 720);
        let set = [mark(2, 3, 100.0, 200.0), mark(1, 0, 100.0, 200.0), mark(1, 0, 140.0, 200.0)];
        let mut q = QuestMarks::default();
        q.set(&set);
        let at = v.to_window(size, [100.0, 200.0]);
        assert_eq!(q.under(0, v, size, [at[0] + 3.0, at[1]], 10.0), Some(1), "world 0's, the nearer");
        assert_eq!(q.under(3, v, size, at, 10.0), Some(0), "world 3's at the same place");
        assert_eq!(q.under(0, v, size, [at[0] + 25.0, at[1]], 10.0), None, "past reach");
        q.pinned = Some(1);
        q.set(&set);
        assert_eq!(q.pinned, Some(1), "the same set keeps the tap");
        q.set(&[mark(1, 0, 101.0, 200.0)]);
        assert_eq!(q.pinned, None, "a new set lets it go");
    }

    /// A travel NPC on the way says the trip in the list, as it has no mark to
    /// point at. The controls: one sent with no trip, and a step's NPC, are named.
    #[test]
    fn a_travel_npcs_row_says_the_trip() {
        let of = |kind, detail: &str| QuestMark { npc: "Coachman Ronks".into(), quests: vec![MarkQuest { name: "Bound".into(), detail: detail.into(), ..Default::default() }], ..mark(kind, 0, 0.0, 0.0) };
        let sub = |m: &QuestMark| super::super::panel::quest_entry(0, m, None).sub;
        assert_eq!(sub(&of(5, "Ride the coach to Halas")), "Ride the coach to Halas");
        assert_eq!((sub(&of(5, "")).as_str(), sub(&of(2, "Ride the coach to Halas")).as_str()), ("Coachman Ronks", "Coachman Ronks"));
    }

    /// Of a picture and a "!" or "?" at one NPC the pointer finds the one
    /// with a letter, whichever the server sent first.
    #[test]
    fn a_letter_goes_before_a_picture() {
        let v = View { center: [0.0, 0.0], scale: 1.0 };
        for (set, want) in [([mark(3, 0, 0.0, 0.0), mark(1, 0, 0.0, 0.0)], 1), ([mark(2, 0, 0.0, 0.0), mark(6, 0, 0.0, 0.0)], 0)] {
            let mut m = QuestMarks::default();
            m.set(&set);
            assert_eq!(m.under(0, v, (100, 100), v.to_window((100, 100), [0.0, 0.0]), 5.0), Some(want));
        }
        let mut m = QuestMarks::default();
        m.set(&[mark(5, 0, 0.0, 0.0)]);
        assert_eq!(m.under(0, v, (100, 100), v.to_window((100, 100), [0.0, 0.0]), 5.0), None, "no mark, no card");
    }

    /// On the minimap a giver's mark is a quest to take, a step's a step
    /// to do and a hunt's a hunt, each at its place in its world with its card;
    /// a travel NPC has none; the control: no marks, none there.
    #[test]
    fn the_minimap_has_the_marks() {
        use super::super::mini::MarkKind;
        let got = mini_marks(&[mark(1, 0, 10.0, 20.0), mark(2, 3, 30.0, 40.0), mark(3, 0, 50.0, 60.0), mark(4, 0, 70.0, 80.0), mark(5, 0, 1.0, 2.0), mark(6, 0, 90.0, 95.0)]);
        let kinds: Vec<(MarkKind, i32, [f32; 2])> = got.iter().map(|m| (m.kind, m.world, m.at)).collect();
        assert_eq!(kinds, [(MarkKind::QuestOffer, 0, [10.0, 20.0]), (MarkKind::QuestStep, 3, [30.0, 40.0]), (MarkKind::QuestHunt, 0, [50.0, 60.0]), (MarkKind::QuestWait, 0, [70.0, 80.0]), (MarkKind::QuestSeller, 0, [90.0, 95.0])]);
        assert_eq!(got[0].tip, card(&mark(1, 0, 10.0, 20.0)), "its card for a tooltip");
        assert!(mini_marks(&[]).is_empty());
    }

    /// A giver's "!" and a step's "?" are gold; a hand-in not all held has a grey
    /// "?"; a hunt and a seller have a picture, a
    /// travel NPC on the way no mark; the card
    /// names the NPC, then each quest with its levels, its line and its
    /// detail; the control: an empty detail adds no line.
    #[test]
    fn the_card_is_the_marks_quests() {
        assert_eq!(look(1, false, false), ("!", TAKE));
        assert_eq!(look(2, false, false), ("?", STEP));
        assert_eq!(look(3, false, false), ("", HUNT));
        assert_eq!(look(4, false, false), ("?", WAIT));
        assert_eq!(look(6, false, false).0, "");
        assert!(pictured(3) && pictured(6) && !drawn(5) && [1, 2, 3, 4, 6].iter().all(|&k| drawn(k)));
        let mut m = mark(1, 0, 0.0, 0.0);
        m.quests.push(MarkQuest { name: "Kellina's ring".into(), levels: (4, 4), line: "Find my ring.".into(), detail: String::new(), ability: false, later: false, repeat: false, side: Default::default() });
        let lines = card(&m);
        let text: Vec<&str> = lines.iter().map(|(s, _)| s.as_str()).collect();
        assert_eq!(text, ["Malsis", "The pincers (levels 1-10)", "You there, will you prove your worth?", "430 XP, Smoldering Aura", "Kellina's ring (level 4)", "Find my ring."]);
        assert_eq!([lines[0].1, lines[1].1, lines[2].1, lines[3].1], [NPC, NAME, LINE, DETAIL]);
    }

    /// An ability quest (petition 2285) has its name on the card green with the
    /// tag, the mark's other quests as they were; repeatable quests' "!" and "?"
    /// are blue, a hand-in not all held grey whatever its quest.
    #[test]
    fn an_ability_quest_is_marked_apart() {
        assert_eq!((look(1, false, true), look(2, false, true), look(4, false, true)), (("!", REPEAT), ("?", REPEAT), ("?", WAIT)));
        let mut m = mark(1, 0, 0.0, 0.0);
        assert!(!m.ability());
        m.quests.push(MarkQuest { name: "Kick".into(), levels: (5, 5), line: "Learn to kick.".into(), detail: "Kick".into(), ability: true, later: false, repeat: false, side: Default::default() });
        assert!(m.ability(), "one ability quest on it");
        let lines = card(&m);
        assert_eq!(lines[1], ("The pincers (levels 1-10)".to_string(), NAME), "the other quest as it was");
        assert_eq!(lines[4], (format!("Kick (level 5){ABILITY_TAG}"), ABILITY));
    }

    /// A filter's quest for later (the owner's "it should say that its for
    /// level 40"): its card says the level under its name, and a mark whose
    /// quests are all for later is faded whatever its kind or ability, on
    /// the map and the minimap. The controls: a mark with a quest to take now
    /// keeps its colour, and a quest to take now says no level.
    #[test]
    fn a_quest_for_later_says_its_level_and_is_faded() {
        let mut m = mark(1, 0, 0.0, 0.0);
        m.quests[0] = MarkQuest { name: "Path of the Warrior".into(), levels: (40, 60), line: String::new(), detail: "Leads to the epic".into(), ability: true, later: true, repeat: false, side: Default::default() };
        assert!(m.later());
        let lines = card(&m);
        assert_eq!(lines[2], ("For level 40: not yet".to_string(), LATER_LINE), "{lines:?}");
        for kind in [1, 2, 3, 4, 6] {
            assert_eq!(look(kind, true, true).1, LATER);
        }
        assert!(mini_marks(&[m.clone()])[0].later);
        m.quests.push(MarkQuest { name: "Spark".into(), levels: (3, 60), ..Default::default() });
        assert!(!m.later(), "one to take now");
        assert!(!card(&m).iter().any(|(s, _)| s.contains("level 3:")), "the control: no level said for it");
    }

    /// The list's rows: every quest, Hunt & Gather first after it, and Hide New
    /// Quests last; each filter a bit of its own, its key read back.
    #[test]
    fn the_filters_are_listed_and_kept() {
        let labels: Vec<&str> = rows().into_iter().map(row_label).collect();
        assert_eq!(labels, ["All", "Hunt & Gather", "Spells", "Armor", "Gear", "CM Unlocks", "Wereforms", "Epic & Path", "New Places", "Hide New Quests"]);
        assert_eq!(Filter::LIST.iter().fold(0u8, |a, f| { assert_eq!(a & f.bits(), 0); a | f.bits() }), 255);
        for f in Filter::LIST {
            assert_eq!(Filter::from_key(f.key()), f);
        }
    }

    /// A mark says whose its quests are: on its card under each quest, in the
    /// list before a quest to take's name, in a search; sides together each
    /// once. The control: a side not told says nothing anywhere.
    #[test]
    fn a_mark_says_whose_quest_it_is() {
        let of = |side| QuestMark { npc: "Tanadril N`Thael".into(), quests: vec![MarkQuest { name: "The Ceremony".into(), levels: (17, 60), side, ..Default::default() }], ..mark(1, 0, 0.0, 0.0) };
        let evil = of(QuestSide::Evil);
        assert!(card(&evil).contains(&("Evil quest".to_string(), super::super::markers::EVIL)));
        let e = super::super::panel::quest_entry(0, &evil, None);
        assert_eq!(e.sub, "Evil: The Ceremony");
        assert!(e.more.contains("evil quest"));
        let none = of(QuestSide::Unknown);
        assert!(!card(&none).iter().any(|l| l.0.ends_with(" quest")), "the control");
        assert_eq!(super::super::panel::quest_entry(0, &none, None).sub, "The Ceremony");
        let words = |s: &[QuestSide]| sides_words(s.iter().copied()).map(|w| w.0);
        assert_eq!(words(&[QuestSide::Evil, QuestSide::Good, QuestSide::Evil]).as_deref(), Some("Good/Evil"));
        assert_eq!(words(&[QuestSide::Unknown]), None);
        assert_eq!([0, 1, 8 | 4, 16 | 1, 32].map(QuestSide::of), [QuestSide::Unknown, QuestSide::Unknown, QuestSide::Good, QuestSide::Evil, QuestSide::Neutral]);
    }
}
