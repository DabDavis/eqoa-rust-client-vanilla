//! The quest marks on the map (the user: "add quest markers for givers to the
//! map too", "only if eligible for the class/level", "on the quest icon on the
//! map have hover tooltip with quest info"): what a server sends for the
//! player (`net::session::OP_QUEST_MARKERS_DATA`, go-eqoa-server's), or on a
//! server that sends none (the reference server) the client's own guide's (`questguide`,
//! each card's first line "<NPC> (guide)"), a gold "!" at each giver of a
//! quest the player may take and a
//! "?" where a step of its quests is to be done (pale at an NPC to see, warmer
//! where a kill or loot step's creatures are), over the map's other markers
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
//! `net::session::QUEST_FLAG_ABILITY`, or the guide's own `ability`) is ringed
//! and lettered green ([`ABILITY`]) whatever its kind, its name on the card in
//! green with " - Ability" after it, as on the minimap and the tracker.
//!
//! The quest filters (the owner, 2026-12-09: "When they click quests lets add
//! some filters ... spell quests ... armor quests ... quests that eventually
//! unlock a new place ... Epic/path quests ... Hunt & Gather quests", "show you
//! the next one on the chain ... it should say that its for level 40"): on a
//! server that takes one (`net::session::QUEST_MARKS_FILTERS`), the Quests
//! button (J, R3) opens a list ([`FilterList`]) of [`Filter`]'s rows and Hide
//! Quests; a filter is kept (`settings::quest_filter`) and told to the server,
//! whose set is then the filter's quests and the quests that lead to them, and
//! the next of each chain the player's level keeps from it, flagged for later
//! (`net::session::QUEST_FLAG_LATER`): such a mark is faded ([`LATER`]) and
//! its card says the level ("For level 40"). Weres & Vampires (the owner,
//! 2026-12-10; Live petition 5996: a player did a quest not knowing it opens
//! the ratwere line) is the were lines', the werehunters' and the vampires'
//! quests; a server that takes it says on such a card "Starts the ratwere
//! line", and one before it shows every quest for it.

use super::view::View;
use net::session::QuestMark;
use render::ui::{Quad, Ui};

/// A quest to take's mark: gold, as the game's own gold words are.
pub const TAKE: [f32; 4] = [1.0, 0.82, 0.25, 1.0];
/// A step's at an NPC: pale, a quest under way.
pub const STEP: [f32; 4] = [0.85, 0.9, 1.0, 1.0];
/// A hunt's: the creatures a step kills or loots, warmer.
pub const HUNT: [f32; 4] = [1.0, 0.6, 0.35, 1.0];
/// An ability quest's mark, whatever its kind, and its name on a card and
/// the tracker: green, apart from the gold, the pale, the orange and the
/// waypoints' magenta.
pub const ABILITY: [f32; 4] = [0.4, 1.0, 0.55, 1.0];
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
}

impl Filter {
    /// The list's filters, in its order.
    pub const LIST: [Filter; 7] = [Filter::All, Filter::Spells, Filter::Armor, Filter::Places, Filter::Epic, Filter::Hunt, Filter::Weres];

    /// Its row in the list and on the Quests button.
    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All Quests",
            Filter::Spells => "Spells",
            Filter::Armor => "Armor",
            Filter::Places => "New Places",
            Filter::Epic => "Epic & Path",
            Filter::Hunt => "Hunt & Gather",
            Filter::Weres => "Weres & Vampires",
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
        }
    }
}

/// A row of the Quests list: a filter, or the marks hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Show(Filter),
    Hide,
}

/// The list's rows: the filters, then Hide Quests.
pub fn rows() -> Vec<Row> {
    Filter::LIST.into_iter().map(Row::Show).chain([Row::Hide]).collect()
}

/// A row's words.
pub fn row_label(r: Row) -> &'static str {
    match r {
        Row::Show(f) => f.label(),
        Row::Hide => "Hide Quests",
    }
}

/// The Quests list: whether it is up and its selected row.
#[derive(Clone, Debug, Default)]
pub struct FilterList {
    pub open: bool,
    pub sel: usize,
}

impl FilterList {
    /// Up, on the row of what is shown now: the marks hidden, or the filter.
    pub fn show(&mut self, shown: bool, filter: Filter) {
        let now = if shown { Row::Show(filter) } else { Row::Hide };
        self.open = true;
        self.sel = rows().iter().position(|&r| r == now).unwrap_or(0);
    }

    /// Up (`d` -1) or down (1) a row, stopping at the ends.
    pub fn step(&mut self, d: i32) {
        self.sel = (self.sel as i32 + d).clamp(0, rows().len() as i32 - 1) as usize;
    }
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
            .map(|(i, m)| {
                let p = v.to_window(size, [m.x, m.z]);
                (i, (p[0] - s[0]).hypot(p[1] - s[1]))
            })
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

/// A mark's glyph and colour: its kind's, green for an ability quest's,
/// faded for one whose quests are all for later (`QuestMark::later`).
pub fn look(kind: u8, ability: bool, later: bool) -> (&'static str, [f32; 4]) {
    let (glyph, color) = match kind {
        1 => ("!", TAKE),
        3 => ("?", HUNT),
        _ => ("?", STEP),
    };
    (glyph, if later { LATER } else if ability { ABILITY } else { color })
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
/// (`QuestOffer`), a step to do a "?" (`QuestStep`), an ability quest's
/// green, each with its card for a tooltip.
pub fn mini_marks(marks: &[QuestMark]) -> Vec<super::mini::Mark> {
    use super::mini::{Mark, MarkKind};
    marks
        .iter()
        .map(|m| Mark { kind: if m.kind == 1 { MarkKind::QuestOffer } else { MarkKind::QuestStep }, world: m.world as i32, at: [m.x, m.z], tip: card(m), ability: m.ability(), later: m.later() })
        .collect()
}

fn rect(ui: &mut Ui, white: usize, r: [f32; 4], color: [f32; 4]) {
    ui.push(Quad { tex: white, blend: 3, pos: [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]], uv: [[0.5, 0.5]; 4], color, clip: None });
}

/// A mark as drawn: its kind, whether an ability quest's and whether all for
/// later (`look`), and its frame point.
pub type Shown = (u8, bool, bool, [f32; 2]);

/// The marks at their frame points (their kinds, whether an ability quest's,
/// whether for later), `r` frame pixels from a badge's middle to its edge and
/// `o` its ring: dark inside a ring of the mark's colour, its glyph over it in
/// the map's words.
pub fn draw_marks(ui: &mut Ui, assets: &crate::ui::UiAssets, vui: &vi::ui::Vui, white: usize, shown: &[Shown], r: f32, o: f32) {
    for &(kind, ability, later, p) in shown {
        for (grow, color) in [(o * 2.0, OUTLINE), (o, look(kind, ability, later).1), (0.0, BADGE)] {
            rect(ui, white, [p[0] - r - grow, p[1] - r - grow, p[0] + r + grow, p[1] + r + grow], color);
        }
    }
    let mut raster = assets.raster(ui);
    for &(kind, ability, later, p) in shown {
        let (glyph, color) = look(kind, ability, later);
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
            quests: vec![MarkQuest { name: "The pincers".into(), levels: (1, 10), line: "You there, will you prove your worth?".into(), detail: "430 XP, Smoldering Aura".into(), ability: false, later: false }],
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

    /// On the minimap a giver's mark is a quest to take, a step's and a
    /// hunt's a step to do, each at its place in its world with its card;
    /// the control: no marks, none there.
    #[test]
    fn the_minimap_has_the_marks() {
        use super::super::mini::MarkKind;
        let got = mini_marks(&[mark(1, 0, 10.0, 20.0), mark(2, 3, 30.0, 40.0), mark(3, 0, 50.0, 60.0)]);
        let kinds: Vec<(MarkKind, i32, [f32; 2])> = got.iter().map(|m| (m.kind, m.world, m.at)).collect();
        assert_eq!(kinds, [(MarkKind::QuestOffer, 0, [10.0, 20.0]), (MarkKind::QuestStep, 3, [30.0, 40.0]), (MarkKind::QuestStep, 0, [50.0, 60.0])]);
        assert_eq!(got[0].tip, card(&mark(1, 0, 10.0, 20.0)), "its card for a tooltip");
        assert!(mini_marks(&[]).is_empty());
    }

    /// A giver's "!" is gold, a step's "?" pale, a hunt's warmer; the card
    /// names the NPC, then each quest with its levels, its line and its
    /// detail; the control: an empty detail adds no line.
    #[test]
    fn the_card_is_the_marks_quests() {
        assert_eq!(look(1, false, false), ("!", TAKE));
        assert_eq!(look(2, false, false), ("?", STEP));
        assert_eq!(look(3, false, false), ("?", HUNT));
        let mut m = mark(1, 0, 0.0, 0.0);
        m.quests.push(MarkQuest { name: "Kellina's ring".into(), levels: (4, 4), line: "Find my ring.".into(), detail: String::new(), ability: false, later: false });
        let lines = card(&m);
        let text: Vec<&str> = lines.iter().map(|(s, _)| s.as_str()).collect();
        assert_eq!(text, ["Malsis", "The pincers (levels 1-10)", "You there, will you prove your worth?", "430 XP, Smoldering Aura", "Kellina's ring (level 4)", "Find my ring."]);
        assert_eq!([lines[0].1, lines[1].1, lines[2].1, lines[3].1], [NPC, NAME, LINE, DETAIL]);
    }

    /// An ability quest's mark (petition 2285) is green whatever its kind,
    /// its glyph the kind's; its name on the card green with the tag, the
    /// mark's other quests as they were; on the minimap it is an ability
    /// quest's. The controls: a mark of no ability quest keeps its kind's
    /// colour, on the map and the minimap.
    #[test]
    fn an_ability_quest_is_marked_apart() {
        for kind in [1, 2, 3] {
            assert_eq!(look(kind, true, false), (look(kind, false, false).0, ABILITY), "kind {kind}");
            assert_ne!(look(kind, false, false).1, ABILITY);
        }
        let mut m = mark(1, 0, 0.0, 0.0);
        assert!(!m.ability());
        m.quests.push(MarkQuest { name: "Kick".into(), levels: (5, 5), line: "Learn to kick.".into(), detail: "Kick".into(), ability: true, later: false });
        assert!(m.ability(), "one ability quest on it");
        let lines = card(&m);
        assert_eq!(lines[1], ("The pincers (levels 1-10)".to_string(), NAME), "the other quest as it was");
        assert_eq!(lines[4], (format!("Kick (level 5){ABILITY_TAG}"), ABILITY));
        let mini = mini_marks(&[m, mark(2, 0, 1.0, 1.0)]);
        assert_eq!(mini.iter().map(|k| k.ability).collect::<Vec<_>>(), [true, false]);
    }

    /// A filter's quest for later (the owner's "it should say that its for
    /// level 40"): its card says the level under its name, and a mark whose
    /// quests are all for later is faded whatever its kind or ability, on
    /// the map and the minimap. The controls: a mark with a quest to take now
    /// keeps its colour, and a quest to take now says no level.
    #[test]
    fn a_quest_for_later_says_its_level_and_is_faded() {
        let mut m = mark(1, 0, 0.0, 0.0);
        m.quests[0] = MarkQuest { name: "Path of the Warrior".into(), levels: (40, 60), line: String::new(), detail: "Leads to the epic".into(), ability: true, later: true };
        assert!(m.later());
        let lines = card(&m);
        assert_eq!(lines[2], ("For level 40: not yet".to_string(), LATER_LINE), "{lines:?}");
        for kind in [1, 2, 3] {
            assert_eq!(look(kind, true, true).1, LATER);
        }
        assert!(mini_marks(&[m.clone()])[0].later);
        m.quests.push(MarkQuest { name: "Spark".into(), levels: (3, 60), ..Default::default() });
        assert!(!m.later(), "one to take now");
        assert!(!card(&m).iter().any(|(s, _)| s.contains("level 3:")), "the control: no level said for it");
    }

    /// The list's rows are the filters and Hide Quests, opened on what is
    /// shown; a filter's key comes back as itself, an unknown one as every
    /// quest; the bits are the server's.
    #[test]
    fn the_quests_list_and_its_filters() {
        let r = rows();
        assert_eq!(r.len(), 8);
        assert_eq!((r[0], r[7]), (Row::Show(Filter::All), Row::Hide));
        assert_eq!(
            r.iter().map(|&x| row_label(x)).collect::<Vec<_>>(),
            ["All Quests", "Spells", "Armor", "New Places", "Epic & Path", "Hunt & Gather", "Weres & Vampires", "Hide Quests"]
        );
        let mut l = FilterList::default();
        l.show(true, Filter::Epic);
        assert_eq!((l.open, r[l.sel]), (true, Row::Show(Filter::Epic)));
        l.show(false, Filter::Epic);
        assert_eq!(r[l.sel], Row::Hide, "hidden: on Hide Quests");
        l.step(1);
        assert_eq!(l.sel, 7, "stops at the end");
        l.sel = 0;
        l.step(-1);
        assert_eq!(l.sel, 0, "and the start");
        for f in Filter::LIST {
            assert_eq!(Filter::from_key(f.key()), f);
        }
        assert_eq!(Filter::from_key("nonsense"), Filter::All);
        assert_eq!(Filter::LIST.map(Filter::bits), [0, 1, 2, 4, 8, 16, 32]);
    }
}
