//! The map: the client's own (the game has none; F3 20261021). M opens
//! it full screen over the game, on the player's area; it is drawn from the
//! game's own terrain off the player's disc, zone by zone while the game
//! plays (`build`: each zone's terrain from straight above, the light
//! pinned, no fog), and kept so it is drawn once (`store`); the names are the
//! game's (`ZoneName`'s grid and `gWorldInfo`'s world names, read out of
//! CLIENT at run time, the words out of WORDS.TXT). A marker shows the player
//! and the way it faces, the group's members their compass colours' dots.
//!
//! It takes the keys while it is up, as a window does: Escape, M or △ close
//! it; the wheel, the right stick, + and - (L1 and R1 a step) zoom out to the
//! whole world and back in; a drag, the left stick, the arrows, WASD and the
//! d-pad pan; ✕, Space or Home goes back to the player and follows it. A
//! finger drags it and two pinch it. There is no pad combination to open it
//! yet (a tester's "TBD"): a pad reaches it by M on a keyboard, or by a click or
//! a tap on the HUD's compass, which opens it too (the touch screen's way).
//!
//! The places (`places`, petition 1479): the Places button, P or Start opens
//! a list of the worlds the map can draw and the towns of the one shown; a
//! world or a town picked is shown in place of the player's (read off the
//! disc into the map's own library, drawn as the player's is), "Where I am",
//! Center or closing the map brings the player's back.
//!
//! A waypoint (F3 20261026-000207, a player's suggestion; the user's choice:
//! personal, any server, nothing sent): a click or a tap on the map puts a
//! magenta diamond there, one a world, and a click on it takes it away; □
//! (Q on a keyboard) puts it at the map's middle once the map is panned off
//! the player (a cross marks the middle for a pad), and takes it away while
//! the map follows the player or when it is at the middle. The HUD's compass
//! shows it as a dot on its rim the way it shows the group (`hud`'s
//! `draw_patch`), at any distance; reached (within `ARRIVE`) it goes. Kept
//! per world in this window's `waypoints.opt` (`settings::waypoints`).
//!
//! The target (F3 20261026-231048, Liav's: "Submitting a waypoint with an
//! NPC targeted uses the NPC's coordinates for the waypoint. No target uses
//! your own coordinates. May cause confusion though?"; the user's choice:
//! both, □'s waypoint and Suggest's spot): while the map follows the player,
//! □ puts the waypoint on the target's spot (whoever is targeted and in view,
//! a merchant, a quest giver, a creature, another player; never the player)
//! and takes it away there, and a white ring marks the target on the map. A
//! target out of view (in no entity slot) leaves □ as it was. So that nothing
//! moves under the player, what they chose on the map comes first: once the
//! map is panned □ goes on its middle as before, the target or not. Suggest
//! takes, in order (`suggest`): a waypoint put since the map was opened; the
//! place the mouse points at once it has moved over the map (the pad's cross
//! once panned); the target, its name already typed into the edit box, so
//! the player sees whose spot it is (`take_suggest_target`); a waypoint from
//! before (Liav's report had one 13,000 units off); the map's middle, the
//! player's own place while it follows.
//!
//! The group's waypoint (`group_waypoint`, F3 20261026-212034, a player's
//! "Long-press square on map to set a group waypoint"; the user's choice:
//! over the group's chat): □ held `HOLD` (Q held), O, a click with Shift held
//! or a finger held still on the map asks Play to tell the group
//! (`take_group_ask`): □ held and O at □'s spot (the middle once panned, else
//! the target, else the player's own place: come to me), a click or a finger
//! at the spot under it (a marker's own spot on one). It is drawn orange under
//! the personal one with its sender's name, on the minimap and the compass
//! too, one at a time; a click on it (or □ where the personal one would go)
//! takes it away, as reaching it does.
//!
//! The markers (`markers`, F3 pass 18, the user's): EQOA-Data's XP camps, a
//! cream badge with its levels, and every coach, a little horse,
//! each with a card of what it is (a camp's levels, the guide's note,
//! rare creatures and drops; a coach's town, coachman and route) under the
//! mouse, under a finger that tapped it (tapped again, the waypoint goes on
//! it; a click puts it there at once) or under the pad's middle cross. X
//! shows or hides them, as Extended's Map Markers does.
//!
//! The community's markers (`community`, the user's: "Players can submit
//! waypoints to be added to the in-game map. Submissions would require
//! official approval, similar to our spellfx"): the list a GM accepted on
//! eqoaclassic, for every player on any server, a pin each with its card, shown
//! and hidden with the markers. L3 (N on a keyboard, the Suggest button)
//! suggests one: this world's waypoint, else the place under the pointer (the
//! pad's cross once the map is panned), else the map's middle; Play asks its
//! name and a note in the game's edit box (`play::mapsuggest`), and the map
//! says what the list answered.
//!
//! Over them the quest marks a server sends, or the client's own guide makes
//! on a server that sends none (`quests`, `questguide`; the user's: "add quest
//! markers for givers to the map too"): a gold "!" at a giver of a quest the
//! player may take, a "?" where a step can be done now, crossed swords where one is hunted for, each with a card of its
//! quests that answers the pointer as a marker's does and before it. On a
//! server that takes a quest filter the kinds of quest (`quests::Filter`: Hunt
//! & Gather, Spells, Armor and the rest) are buttons beside the map, and J's list.
//!
//! What is shown, and where to go (`panel`, Jibrish, 2027-01-01): a switch for
//! each kind of mark, the player's own quests and what is near listed under
//! them, worked by a mouse, a finger or a pad each its own way (`panel::Way`).

// the names of a world's dark corners (`beyond`: Tunaria's south-west, "Frontiers")
pub mod beyond;
pub mod build;
pub mod cells;
pub mod chrome;
pub mod community;
pub mod group_waypoint;
// where the map and the minimap show nothing (`hidden`: Night 4's false floors)
pub mod hidden;
// the minimap inside: the floors under the ceiling (`indoor`)
pub mod indoor;
pub mod markers;
mod markers_data;
// the minimap, in play under the quick menus (`mini`)
pub mod mini;
pub mod picture;
mod ports;
// the list of places another world or a town is shown from (`places`)
pub mod panel;
pub mod places;
pub mod planes;
pub mod quests;
pub mod store;
// natively (a page has nothing to call it; it compiles there as main.rs's
// commands do)
pub mod tool;
pub mod view;

use crate::pointer::{self, Glyphs, key};
use build::Builder;
use cells::{CELL, OVERVIEW_LEVELS, TILE};
use render::map::{MapLayer, MapQuad};
use render::ui::{Quad, Ui, WHOLE, frame_from_window};
use render::wgpu;
use std::collections::BTreeMap;
use view::View;
use web_time::{Duration, Instant};

/// The world's file in the library, in play (the viewer's file 0).
pub const WORLD_FILE: usize = 0;

/// Build time a frame, while the map is up and behind the game: at most
/// these, and at most this share of the frame's length, so a display faster
/// than 60 a second keeps most of its rate (at 165 the map up builds 2.1 ms
/// a frame, behind the game 0.7).
const OPEN_BUDGET: (Duration, f32) = (Duration::from_millis(6), 0.35);
const PLAY_BUDGET: (Duration, f32) = (Duration::from_millis(2), 0.12);
/// How long after a world is entered the map starts drawing behind the
/// game (the walk's own zones are read first).
const PLAY_DELAY: Duration = Duration::from_secs(5);
/// The browser's heap past which the map behind the game draws only the
/// ground round the player: a tab ran out at 1136 MB while the map was
/// drawing the world (ticket 5109). The open map draws as before, and
/// pictures already kept still load.
#[cfg(target_arch = "wasm32")]
const WEB_HEAP_CROWDED: f64 = 1.0e9;

/// Whether memory is short (a browser's alone).
fn crowded() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::web::heap_bytes() >= WEB_HEAP_CROWDED;
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Tiles held on the GPU at once (512 across with their mips, 1.4 MB each),
/// and the scale (world units a pixel) below which they are wanted: where an
/// overview texel (15.6 units) is more than two pixels across.
const MAX_TILES: usize = 40;
const TILE_SCALE: f32 = 2000.0 / 128.0 / 2.0;
/// The most tiles a window's limit (`tile_limit`) goes to (180 MB).
const MOST_TILES: usize = 128;

/// The tiles held for a `size` window: as many as its cells at the scale
/// tiles are first wanted (`TILE_SCALE`), a row and a column more for the
/// edges, at least `MAX_TILES` and at most `MOST_TILES` (Heirloom 4571: a
/// 3440x1440 window shows 15 by 7 cells there, and held only the 40 nearest
/// the middle, the rest the overview's coarse picture: grainy).
fn tile_limit(size: (u32, u32)) -> usize {
    let across = |px: u32| (px as f32 * TILE_SCALE / cells::CELL).ceil() as usize + 1;
    (across(size.0) * across(size.1)).clamp(MAX_TILES, MOST_TILES)
}

/// A zoom step (L1, R1, + and -, a wheel's notch), and the right stick's
/// and the held keys' zoom and pan a second at full push.
const ZOOM_STEP: f32 = 1.25;
const ZOOM_RATE: f32 = 3.0;
/// pan, in window heights a second
const PAN_RATE: f32 = 0.9;
/// A press moves this far (window pixels) before it is a drag.
const SLOP: f32 = 5.0;

/// Colours: outside the world, a cell not drawn yet, the grid's lines, the
/// marker and its outline.
const OUTSIDE: [f32; 4] = [0.04, 0.05, 0.07, 1.0];
const NOT_DRAWN: [f32; 4] = [0.17, 0.18, 0.21, 1.0];
const GRID: [f32; 4] = [1.0, 1.0, 1.0, 0.12];
const MARKER: [f32; 4] = [1.0, 0.86, 0.2, 1.0];
const OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
/// The waypoint's colour on the map and on the compass: magenta, which no
/// group member's (green, blue, cyan, yellow) nor the player's marker is.
pub const WAYPOINT: [f32; 4] = [1.0, 0.3, 0.85, 1.0];
/// How near the waypoint the player must come (world units, about two
/// seconds' run) for it to be reached and taken away.
pub const ARRIVE: f32 = 15.0;

/// A group member's colour on the map and the minimap, by its index (the
/// compass's: 1 green, 2 blue, 3 cyan, the rest yellow).
pub(crate) fn member_color(index: usize) -> [f32; 4] {
    match index {
        1 => [0.0, 1.0, 0.0, 1.0],
        2 => [0.2, 0.4, 1.0, 1.0],
        3 => [0.0, 1.0, 1.0, 1.0],
        _ => [1.0, 1.0, 0.0, 1.0],
    }
}

/// CLIENT's part: `gWorldInfo`'s grid bounds and world names, by world.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorldNames {
    pub bounds: [Option<[i32; 4]>; 6],
    pub names: [Option<u16>; 6],
}

impl WorldNames {
    pub fn from_image(img: &crate::client_image::ClientImage) -> Self {
        WorldNames {
            bounds: std::array::from_fn(|w| crate::client_image::world_bounds(img, w as i32)),
            names: std::array::from_fn(|w| crate::client_image::world_name_word(img, w as i32)),
        }
    }
}

/// What the map is given each frame.
pub struct Context<'a> {
    pub lib: &'a esf::Library,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub format: wgpu::TextureFormat,
    pub size: (u32, u32),
    /// the frame's length, seconds
    pub dt: f32,
    /// the player's place and heading
    pub player: Option<([f32; 3], f32)>,
    /// `gWorldInfo`'s index of the world played in
    pub world: i32,
    /// the world's grid's origin (x, z), for the ninth
    pub origin: [f32; 2],
    /// the group's other members: their place and index (the compass's colours)
    pub group: Vec<([f32; 3], usize)>,
    /// in a group (the legend names the group's waypoint then)
    pub in_group: bool,
    /// the target's place (x, z) in the player's world while it is in view,
    /// never the player's own (□ and Suggest take it, the map rings it)
    pub target: Option<[f32; 2]>,
    /// the pad's sticks (rx, ry, lx, ly), the map's while it is up
    pub sticks: [f32; 4],
    /// a keyboard is in use (the legend names its keys, else the pad's)
    pub keyboard: bool,
    pub words: Option<&'a vi::strtab::StringTable>,
    /// the HUD's `VIUI`, once SUPPORT's atlas is here (the pad's glyphs)
    pub vui: Option<&'a vi::ui::Vui>,
    /// the quest marks a server sent (`quests`) while it offers them, or the
    /// client's own guide's on one that offers none (`questguide`), none with
    /// Quest Markers off; `None` with neither (the guide's first seconds in
    /// the world)
    pub quest_marks: Option<&'a [net::session::QuestMark]>,
    /// the server takes a quest filter (`net::session::QUEST_MARKS_FILTERS`):
    /// the Quests button opens the Quests list (`quests::FilterList`); and the
    /// class masteries' and the gear's (`net::session::QUEST_MARKS_FILTERS_MORE`)
    pub quest_filters: bool,
    pub quest_filters_more: bool,
    /// the player's level (the camps near it are shown), none not known
    pub level: Option<u8>,
    /// a finger was used last, on no keyboard (`panel::Way`)
    pub touch: bool,
}

/// A world's map.
struct World {
    /// its file's name, the disc it came off (`era`: Tunaria off the 2002
    /// disc is another map), and its `gWorldInfo` index
    name: String,
    era: esf::Era,
    index: i32,
    builder: Builder,
    /// the overview texture
    overview: Option<usize>,
    /// tiles on the GPU: (texture, the frame last wanted)
    tiles: BTreeMap<usize, (usize, u64)>,
    made: Instant,
    /// the view it was last left at
    view: Option<View>,
}

/// What a map holds most of, taken out of it (`Map::heavy`).
pub struct Heavy {
    _layers: Option<Layers>,
    _worlds: [Option<build::Heavy>; 2],
    _shown: Option<esf::Library>,
}

/// A world shown that is not the player's (`places`): its index, its file,
/// the map's own library holding that file (opened deferred, as the game
/// opens a world: none until its read is in), the read under way, and the
/// town to show once it is drawn.
struct Shown {
    index: i32,
    name: String,
    lib: Option<esf::Library>,
    arrival: Option<crate::stream::Arrival>,
    town: Option<usize>,
}

/// The GPU's part: the pictures' layer and the chrome's (ArialUI, UI.CSF's
/// art for the pad's glyphs), the chrome in the art of the library's view it
/// was made in (`era`, F9).
struct Layers {
    map: MapLayer,
    white: usize,
    ui: Ui,
    assets: crate::ui::UiAssets,
    view: esf::Era,
}

#[derive(Clone, Copy, Debug)]
struct Press {
    at: [f32; 2],
    right: bool,
    dragged: bool,
}

#[derive(Default)]
pub struct Map {
    /// up, full screen, with the keys
    pub open: bool,
    view: Option<View>,
    /// the view goes with the player
    follow: bool,
    /// held: pan up, down, left, right; zoom in, out
    held: [bool; 6],
    press: Option<Press>,
    cursor: [f32; 2],
    /// the window's size last frame
    size: (u32, u32),
    world: Option<World>,
    pub names: WorldNames,
    layers: Option<Layers>,
    /// the frame count, for the tiles' last use
    frame: u64,
    /// where the chrome's buttons and the pad's glyphs were drawn (frame
    /// points), for a pointer
    buttons: Vec<chrome::Button>,
    button_taps: crate::touch::Taps,
    glyphs: Glyphs,
    /// zoom steps waiting for the window's size (a key before a frame)
    steps: i32,
    /// the last frame's line for the log
    reported: Option<(usize, usize)>,
    /// the waypoints by `gWorldInfo` index, (x, z) (`click`); read out of
    /// the settings at the first use (`read_waypoints`)
    waypoints: BTreeMap<i32, [f32; 2]>,
    waypoints_read: bool,
    /// the quest marks the server sent and the one a finger tapped (`quests`)
    pub quests: quests::QuestMarks,
    /// the Quests list (its filters, `quests::FilterList`), and whether the
    /// server takes a filter (`Context::quest_filters`): without, the
    /// Quests button shows or hides the marks as before
    pub quest_list: quests::FilterList,
    quest_filters: bool,
    quest_filters_more: bool,
    /// the list beside the map (`panel`), what works it, the player's level and
    /// group, and how many quests to take there are, shown or not
    pub panel: panel::Panel,
    way: panel::Way,
    level: Option<u8>,
    in_group: bool,
    new_quests: usize,
    /// the d-pad held on the list: which way and until its next step
    step_hold: Option<(i32, f32)>,
    /// the marker whose card a finger tapped up (`click`), and whether the
    /// mouse is over the map (its cursor's card); `hover_world`, a world
    /// point taken as the pointer's (`mapshot`'s `EQOA_MAP_HOVER`)
    pinned: Option<markers::Marker>,
    pointer_seen: bool,
    pub hover_world: Option<[f32; 2]>,
    /// the coaches' horse (`markers::horse`), on the map's layer, made again
    /// with it
    horse: Option<usize>,
    /// the build's time a frame, open or not, in place of the usual
    /// (`EQOA_MAP_BUDGET` in ms, `mapshot`'s measurements)
    pub budget: Option<Duration>,
    /// the minimap's own (`mini`): its zoom, whether it is drawn this
    /// frame, where, and the tiles it keeps on the GPU
    pub mini: mini::Mini,
    /// the community's markers, their asks and a suggestion's (`community`)
    pub community: community::Community,
    /// a keyboard was in use last frame (a pad's cross is not then)
    keyboard: bool,
    /// the personal waypoint was put while the map is up this time (Suggest
    /// takes it first, `suggest`)
    waypoint_fresh: bool,
    /// the target's place and the player's world, as the last frame had them
    /// (`Context::target`, `Context::world`): □'s spot and Suggest's
    target: Option<[f32; 2]>,
    player_world: i32,
    /// Suggest's spot was the target's (Play types its name into the box)
    suggest_target: bool,
    /// □ held: for how long (seconds, by the clock) and whether its long
    /// press has gone (`hold`)
    square_hold: Option<(f32, bool)>,
    /// Shift is held (the viewer's): a click puts the group's waypoint
    pub shift: bool,
    /// Ctrl (or ⌘) is held (the viewer's), and the server offered a GM's
    /// travel by the map (`net::session::Session::map_travel`, Play's every
    /// frame): together, a click asks to travel to its spot (`take_travel_ask`)
    pub ctrl: bool,
    pub travel: bool,
    travel_ask: Option<community::Spot>,
    /// the group's waypoint, and the spot the player asked the group to be
    /// told of (`take_group_ask`)
    group_mark: Option<group_waypoint::GroupMark>,
    group_ask: Option<community::Spot>,
    /// the player has been farther than `ARRIVE` from the group's waypoint
    /// since it came: only then is it reached (the sender's own, put where
    /// they stand, would go at once)
    group_armed: bool,
    /// when the player last told the group of one (the session's clock, ms;
    /// `group_wait`)
    group_told: Option<u32>,
    /// the list of places (`places`), a world shown in place of the player's
    /// (asked or drawn), and the player's world's map waiting meanwhile
    pub places: places::Picker,
    shown: Option<Shown>,
    home: Option<World>,
    /// the minimap inside a building, a cave or a dungeon (`indoor`)
    pub indoor: indoor::Indoor,
    /// the player's place (x, z) last frame; the town the map was opened on
    /// (Town Map First, `show`) and the world's view it stands in for
    player_at: Option<[f32; 2]>,
    town: Option<usize>,
    town_back: Option<View>,
    /// the camp level filter (Heirloom petition 3889, `markers::fits`): a
    /// creature level, the camps whose levels hold it shown and no others;
    /// and whether the map asked Play's edit box for one (`take_level_ask`)
    pub camp_level: Option<u8>,
    level_ask: bool,
    /// while the edit box asks the level: whether the map followed the
    /// player, for its return (`resume`)
    pub level_follow: Option<bool>,
}

/// O on a keyboard while the map is up (`keyboard`): the group's waypoint at
/// □'s spot at once. No pad key has it; □ held is the pad's.
pub const KEY_GROUP: i32 = 0x7E31_0001;
/// P on a keyboard, Start on a pad and the Places button: the list of places
/// (`places`) opened or closed; and a row of it taken (a click on it), the
/// row's index past `KEY_PLACE_ROW`.
pub const KEY_PLACES: i32 = 0x7E31_0002;
pub const KEY_PLACE_ROW: i32 = 0x7E32_0000;
/// A row of the Quests list taken (a click on it), the row's index past it
/// (`quests::rows`).
pub const KEY_QUEST_ROW: i32 = 0x7E33_0000;
/// M on a keyboard while the map is up: on the town's map (Town Map First)
/// the world's view, else the map closed (as △).
pub const KEY_M: i32 = 0x7E31_0003;
/// L on a keyboard and the Level button (Heirloom petition 3889): a
/// creature level asked in the edit box, the camps for it lit
/// (`Map::camp_level`). No pad key has it (every one is the map's): the
/// button, or `/camplevel`.
pub const KEY_LEVEL: i32 = 0x7E31_0004;
/// A keyboard's own keys and the chrome's buttons, no pad's: the map panned,
/// zoomed a step, back on the player, every marker (X) and the towns' names
/// (T) shown or hidden, the quests' kinds (J), More and the list itself.
pub const KEY_PAN: i32 = 0x7E31_0010;
pub const KEY_IN: i32 = 0x7E31_0014;
pub const KEY_OUT: i32 = 0x7E31_0015;
pub const KEY_FIND: i32 = 0x7E31_0016;
pub const KEY_MARKERS: i32 = 0x7E31_0017;
pub const KEY_TOWNS: i32 = 0x7E31_0018;
pub const KEY_QUESTS: i32 = 0x7E31_0019;
pub const KEY_MORE: i32 = 0x7E31_001A;
pub const KEY_LIST: i32 = 0x7E31_001B;
/// The list's (`panel`): the panel itself (nothing), its search, the camps of
/// the player's level or of every one, its rows moved.
pub const KEY_PANEL: i32 = 0x7E31_0020;
pub const KEY_SEARCH: i32 = 0x7E31_0021;
pub const KEY_SEARCH_OFF: i32 = 0x7E31_0022;
pub const KEY_LEVEL_MINE: i32 = 0x7E31_0023;
pub const KEY_LEVEL_ALL: i32 = 0x7E31_0024;
pub const KEY_ROWS_UP: i32 = 0x7E31_0025;
pub const KEY_ROWS_DOWN: i32 = 0x7E31_0026;
/// A kind's switch, a pad's tab, a row of More and a row of the list, the
/// index past it.
pub const KEY_KIND: i32 = 0x7E34_0000;
pub const KEY_TAB: i32 = 0x7E35_0000;
pub const KEY_MORE_ROW: i32 = 0x7E36_0000;
pub const KEY_ROW: i32 = 0x7E37_0000;
/// The index of key `k` past `base`, if it is one of its.
fn past(k: i32, base: i32) -> Option<usize> {
    (base..base + 0x1_0000).contains(&k).then(|| (k - base) as usize)
}
/// The highest level the filter takes.
pub const LEVEL_MAX: u8 = 75;

impl Map {
    /// Its pictures on the card, the renderers its worlds are drawn by and the
    /// library of a world shown, the map done with: to be let go off the
    /// window's thread (`letgo`).
    pub fn heavy(&mut self) -> Heavy {
        Heavy {
            _layers: self.layers.take(),
            _worlds: [&mut self.world, &mut self.home].map(|w| w.as_mut().map(|w| w.builder.heavy())),
            _shown: self.shown.as_mut().and_then(|s| s.lib.take()),
        }
    }

    /// Opens the map on the player's area (the view it was last left at, or
    /// the opening one, centred on the player). The mouse points at nothing
    /// until it moves over the map, and no waypoint is this time's yet
    /// (Suggest's spot, `suggest`). Nothing with Extended's Map off.
    pub fn show(&mut self) {
        if !crate::settings::map() {
            return;
        }
        self.open = true;
        self.follow = true;
        self.held = [false; 6];
        self.press = None;
        self.pointer_seen = false;
        self.waypoint_fresh = false;
        self.square_hold = None;
        self.open_on_town();
    }

    /// Town Map First (Live petition 5650, "pressing M in a city should open
    /// that city's map instead of the world map"): with the player in a town
    /// of the world mapped (`places::town_at`), the map opens close in on it
    /// as the list of places shows a town (`centre_on`), the world's view as
    /// it was kept for M (✕ on a pad, `world_view`). Nothing with the row off,
    /// outside every town, or before the world's map is made.
    fn open_on_town(&mut self) {
        self.town = None;
        self.town_back = None;
        if !crate::settings::town_map() || self.shown.is_some() {
            return;
        }
        let Some(w) = self.world.as_ref().filter(|w| w.index == self.player_world) else { return };
        let Some(t) = self.player_at.and_then(|p| places::town_at(w.index, p)) else { return };
        let Some((_, at)) = places::town(t) else { return };
        self.town_back = self.view.or(w.view);
        self.centre_on(at);
        self.town = Some(t);
    }

    /// From the town's map to the world's view as it was (`open_on_town`),
    /// following the player; whether the town's map was up.
    fn world_view(&mut self) -> bool {
        if self.town.take().is_none() {
            return false;
        }
        let back = self.town_back.take();
        self.view = back;
        if let Some(w) = self.world.as_mut() {
            w.view = back;
        }
        self.follow = true;
        true
    }

    /// The town the map was opened on (Town Map First), while its map is up.
    pub fn town(&self) -> Option<usize> {
        self.town
    }

    /// Closes the map; its tiles leave the GPU (they come back from the
    /// cache when it is opened again), the overview stays.
    pub fn close(&mut self) {
        self.button_taps.forget();
        self.town = None;
        self.town_back = None;
        self.places.open = false;
        self.quest_list.open = false;
        self.panel.close();
        self.step_hold = None;
        // the player's own world's map again (`places`)
        self.unpick();
        self.open = false;
        self.held = [false; 6];
        self.press = None;
        self.square_hold = None;
        let tiles = self.world.as_mut().map(|w| std::mem::take(&mut w.tiles)).unwrap_or_default();
        if let Some(l) = self.layers.as_mut() {
            for (t, _) in tiles.into_values() {
                l.map.free(t);
            }
        }
    }

    /// A new graphics device in place of a lost one (`gpulost`): the layers
    /// and every picture made on the old one go, made again on the new one
    /// at the next frame (the world's map out of its cache), the map left
    /// open or shut as it is.
    pub fn device_changed(&mut self) {
        self.indoor.forget();
        self.layers = None;
        self.world = None;
        self.home = None;
        self.horse = None;
    }

    /// Extended's Map off (`Play::map_frame`, every frame it is): closed, and
    /// what it made let go of (the world's build, its pictures on the GPU,
    /// the minimap's), as a map never made; made again once it is on, out of
    /// the cache (`store`). The waypoints, the group's waypoint and the
    /// worlds' names stay.
    pub fn off(&mut self) {
        if self.open {
            self.close();
        }
        self.mini_off();
        if self.layers.is_some() || self.world.is_some() {
            crate::say("map: off, its pictures let go");
        }
        self.layers = None;
        self.world = None;
        self.home = None;
        self.shown = None;
        self.indoor.forget();
        self.horse = None;
        self.reported = None;
    }

    /// A key (the pad's codes, `SetKey`'s: 128 + the field) while the map is
    /// up. Whether the map took it (every key, while it is up).
    pub fn key(&mut self, k: i32, down: bool) -> bool {
        if !self.open {
            return false;
        }
        let hold = |held: &mut [bool; 6], i: usize| held[i] = down;
        // the list of places takes the keys it moves by while it is up, as
        // the Quests list does (its own key, R3, closing it)
        if self.places.open && self.places_key(k, down) {
            return true;
        }
        if self.quest_list.open && self.quest_list_key(k, down) {
            return true;
        }
        if self.panel.more.is_some() && self.more_key(k, down) {
            return true;
        }
        if !down && matches!(k, key::UP | key::DOWN) {
            self.step_hold = None;
        }
        // a press anywhere else ends the typing
        if down && !matches!(k, KEY_SEARCH | KEY_PANEL | KEY_ROWS_UP | KEY_ROWS_DOWN) {
            self.panel.typing = false;
        }
        match k {
            KEY_PAN..KEY_IN => hold(&mut self.held, (k - KEY_PAN) as usize),
            key::R2 => hold(&mut self.held, 4),
            key::L2 => hold(&mut self.held, 5),
            key::SQUARE => self.square_key(down),
            _ if !down => {}
            KEY_PLACES => self.toggle_places(),
            key::START | KEY_MORE => {
                (self.places.open, self.quest_list.open) = (false, false);
                self.panel.more = Some(0);
            }
            key::TRIANGLE => self.close(),
            // M: from the town's map the world's view, else closed
            KEY_M => {
                if !self.world_view() {
                    self.close();
                }
            }
            // Find me: the player again, back on its own world (`places`);
            // from the town's map, the world's view about the player
            KEY_FIND | key::R3 => {
                self.unpick();
                self.world_view();
                self.follow = true;
                self.panel.sel = None;
            }
            // the list's row, the waypoint put there or taken away
            key::CROSS => self.take_row(self.panel.selected().unwrap_or(0)),
            KEY_GROUP => self.group_square(),
            KEY_LEVEL => self.level_ask = true,
            KEY_MARKERS => self.toggle_markers(),
            KEY_QUESTS => {
                if self.quest_filters && crate::settings::quest_helper() {
                    self.toggle_quest_list();
                } else {
                    self.turn_kind(panel::Kind::New);
                }
            }
            KEY_TOWNS | key::SELECT => self.toggle_towns(),
            key::L3 => self.suggest(),
            KEY_IN => self.steps -= 1,
            KEY_OUT => self.steps += 1,
            KEY_LIST => {
                let on = !crate::settings::client().map_list;
                self.keep(crate::settings::set_map_part(|c| c.map_list = on), &format!("the list {}", if on { "shown" } else { "hidden" }));
            }
            key::L1 | key::R1 => self.tab(if k == key::R1 { 1 } else { -1 }),
            key::UP | key::DOWN => {
                let d = if k == key::UP { -1 } else { 1 };
                self.step_hold = Some((d, STEP_FIRST));
                self.step_row(d);
            }
            key::LEFT | key::RIGHT => self.sideways(if k == key::RIGHT { 1 } else { -1 }),
            key::CIRCLE => self.turn_kind(self.kind()),
            KEY_SEARCH => {
                self.panel.typing = true;
                self.held = [false; 6];
            }
            KEY_SEARCH_OFF => self.search(String::new()),
            KEY_LEVEL_MINE | KEY_LEVEL_ALL => self.every_level(k == KEY_LEVEL_ALL),
            KEY_ROWS_UP | KEY_ROWS_DOWN => {
                let page = self.panel.shown.saturating_sub(1).max(1) as i32;
                self.panel.scroll(if k == KEY_ROWS_UP { -page } else { page });
            }
            k => {
                if let Some(i) = past(k, KEY_PLACE_ROW) {
                    self.take_place(i);
                } else if let Some(i) = past(k, KEY_QUEST_ROW) {
                    self.take_quest_row(i);
                } else if let Some(i) = past(k, KEY_MORE_ROW) {
                    self.take_more(i);
                } else if let Some(i) = past(k, KEY_ROW) {
                    self.take_row(i);
                } else if let Some(&kind) = past(k, KEY_KIND).and_then(|i| panel::KINDS.get(i)) {
                    self.turn_kind(kind);
                } else if let Some(i) = past(k, KEY_TAB).filter(|&i| i < panel::KINDS.len()) {
                    self.tab(i as i32 - self.panel.tab as i32);
                }
            }
        }
        true
    }

    /// What was turned said in the log, and that it was not kept.
    fn keep(&self, kept: Result<(), String>, what: &str) {
        match kept {
            Ok(()) => crate::say(&format!("map: {what}")),
            Err(e) => crate::say(&format!("map: {what}, not kept: {e}")),
        }
    }

    /// The pad's kind of thing (`panel::KINDS`).
    fn kind(&self) -> panel::Kind {
        panel::KINDS[self.panel.tab.min(panel::KINDS.len() - 1)]
    }

    /// The pad's kind moved `d`, round the ends; its list from the top.
    fn tab(&mut self, d: i32) {
        let n = panel::KINDS.len() as i32;
        self.panel.tab = (self.panel.tab as i32 + d).rem_euclid(n) as usize;
        (self.panel.sel, self.panel.top) = (None, 0);
    }

    fn turn_kind(&mut self, kind: panel::Kind) {
        kind.turn();
        (self.pinned, self.quests.pinned, self.community.pinned) = (None, None, None);
        self.panel.top = 0;
    }

    /// The camps of every level, or those near the player's; a level asked for
    /// let go.
    fn every_level(&mut self, all: bool) {
        self.camp_level = None;
        self.keep(crate::settings::set_map_part(|c| c.map_all_levels = all), if all { "camps of every level" } else { "camps near the player's level" });
        (self.pinned, self.panel.top) = (None, 0);
    }

    /// The d-pad's left and right: the quests' kinds, the camps' levels, else a
    /// page of the list.
    fn sideways(&mut self, d: i32) {
        match self.kind() {
            panel::Kind::New if self.quest_filters => {
                let kinds: Vec<quests::Row> = self.quest_rows().into_iter().filter(|r| *r != quests::Row::Hide).collect();
                let now = kinds.iter().position(|&r| r == quests::Row::Show(self.quest_kind())).unwrap_or(0) as i32;
                if let quests::Row::Show(f) = kinds[(now + d).rem_euclid(kinds.len() as i32) as usize] {
                    self.show_quests(f);
                }
            }
            panel::Kind::Camps => self.every_level(self.camp_level.is_some() || !crate::settings::client().map_all_levels),
            _ => self.panel.scroll(d * self.panel.shown.max(1) as i32),
        }
    }

    /// The quests' kind in force: the one kept, every quest where the server
    /// does not sort that one.
    fn quest_kind(&self) -> quests::Filter {
        let f = crate::settings::quest_filter();
        if !self.quest_filters || f.more() && !self.quest_filters_more { quests::Filter::All } else { f }
    }

    /// The Quests list's rows, those the server sorts.
    fn quest_rows(&self) -> Vec<quests::Row> {
        quests::rows().into_iter().filter(|r| self.quest_filters_more || !matches!(r, quests::Row::Show(f) if f.more())).collect()
    }

    /// The quests to take of kind `f` shown, and kept.
    fn show_quests(&mut self, f: quests::Filter) {
        let kept = crate::settings::set_quest_filter(f).and_then(|()| crate::settings::set_map_part(|c| c.map_new_quests = true));
        self.keep(kept, &format!("quests: {}", f.label()));
        (self.quests.pinned, self.panel.sel, self.panel.top) = (None, None, 0);
    }

    fn search(&mut self, words: String) {
        self.panel.search = words;
        (self.panel.sel, self.panel.top) = (None, 0);
    }

    /// The list's row `d` on from the one selected (the first with none), the
    /// map brought to it.
    fn step_row(&mut self, d: i32) {
        let n = self.panel.rows.len() as i32;
        if n == 0 {
            return;
        }
        let i = self.panel.selected().map_or(0, |i| (i as i32 + d).clamp(0, n - 1)) as usize;
        self.show_row(i);
    }

    /// Row `i` selected and its place shown in the middle, near enough to see
    /// what is round it.
    fn show_row(&mut self, i: usize) {
        /// World units a window pixel, at most.
        const NEAR: f32 = 8.0;
        let Some(e) = self.panel.rows.get(i) else { return };
        let (id, at) = (e.id, e.at);
        self.panel.sel = Some((id, at));
        self.panel.reveal(i);
        (self.pinned, self.quests.pinned, self.community.pinned) = (None, None, None);
        if matches!(id, panel::Id::Filter(_)) {
            return;
        }
        self.follow = false;
        if let Some(v) = self.view.as_mut() {
            v.center = at;
            v.scale = v.scale.min(NEAR);
        }
    }

    /// Row `i` taken: its place shown and the waypoint put there, or taken away
    /// where it is there already; a kind of quest's (a search's), that kind
    /// shown.
    fn take_row(&mut self, i: usize) {
        let Some(e) = self.panel.rows.get(i) else { return };
        let (id, at) = (e.id, e.at);
        if let panel::Id::Filter(f) = id {
            self.show_quests(f);
            return self.search(String::new());
        }
        let Some(world) = self.world.as_ref().map(|w| w.index) else { return };
        self.show_row(i);
        self.read_waypoints();
        let there = self.waypoints.get(&world) == Some(&at);
        self.set_waypoint(world, (!there).then_some(at));
    }

    /// More's rows now: the group's only in one, the quests' kinds only where
    /// the server sorts them.
    fn more_rows(&self) -> Vec<(panel::More, &'static str, &'static str, i32)> {
        panel::MORE.into_iter().filter(|m| match m.0 {
            panel::More::Group => self.in_group,
            panel::More::Quests => self.quest_filters,
            _ => true,
        }).collect()
    }

    /// A key while More is up: up and down move it, ✕ takes the row, △, Start
    /// and its button close it. Whether it took the key.
    fn more_key(&mut self, k: i32, down: bool) -> bool {
        let Some(sel) = self.panel.more else { return false };
        let n = self.more_rows().len() as i32;
        match k {
            key::UP | key::DOWN | key::CROSS | key::TRIANGLE | key::START | KEY_MORE if !down => {}
            key::UP | key::DOWN => self.panel.more = Some((sel as i32 + if k == key::UP { -1 } else { 1 }).clamp(0, n - 1) as usize),
            key::CROSS => self.take_more(sel),
            key::TRIANGLE | key::START | KEY_MORE => self.panel.more = None,
            _ => return false,
        }
        true
    }

    fn take_more(&mut self, i: usize) {
        self.panel.more = None;
        if let Some(&(_, _, _, k)) = self.more_rows().get(i) {
            self.key(k, true);
            self.key(k, false);
        }
    }

    /// What the map's switches let through now (`panel::show`).
    fn shown_now(&self) -> markers::Show {
        panel::show(self.level, self.camp_level)
    }

    /// Everything the list could name of the world shown, and how many of each
    /// kind (`panel::KINDS`' order).
    fn entries(&self) -> (Vec<panel::Entry>, [usize; 6]) {
        let Some(w) = self.world.as_ref() else { return Default::default() };
        let (world, plane) = (w.index, self.plane());
        let from = self.player_at.filter(|_| self.home.is_none());
        let away = |at: [f32; 2]| from.map(|p| (at[0] - p[0]).hypot(at[1] - p[1]));
        let searching = !self.panel.search.trim().is_empty();
        let mut counts = [0; 6];
        let mut out = Vec::new();
        for (i, m) in self.quests.of_world(world).filter(|(_, m)| planes::shows(plane, [m.x, m.z])) {
            let e = panel::quest_entry(i, m, away([m.x, m.z]));
            counts[(e.kind == panel::Kind::New) as usize] += m.quests.len().max(1);
            out.push(e);
        }
        counts[1] = self.new_quests;
        let levels = markers::Show { camps: Some(self.shown_now().camps.unwrap_or_else(|| panel::levels(self.level, self.camp_level))), travel: true };
        for m in markers::of_world(world).filter(|m| planes::shows(plane, m.at())) {
            let camp = matches!(m, markers::Marker::Camp(_));
            if levels.has(m) {
                counts[if camp { 2 } else { 3 }] += 1;
            } else if !searching {
                continue;
            }
            out.push(panel::marker_entry(m, away(m.at())));
        }
        for (i, t) in markers::towns_of(world).filter(|(_, t)| planes::shows(plane, t.at)) {
            counts[4] += 1;
            out.push(panel::Entry { id: panel::Id::Town(i), kind: panel::Kind::Towns, at: t.at, name: t.name.into(), sub: lang::text("Town").into(), away: away(t.at), icon: panel::Icon::Town, more: String::new() });
        }
        for (i, m) in self.community.of_world(world).filter(|(_, m)| planes::shows(plane, m.at)) {
            counts[5] += 1;
            out.push(panel::Entry { id: panel::Id::Tip(i), kind: panel::Kind::Tips, at: m.at, name: m.name.clone(), sub: m.note.clone(), away: away(m.at), icon: panel::Icon::Tip(m.kind), more: String::new() });
        }
        if searching && self.quest_filters {
            out.extend(self.quest_rows().into_iter().filter_map(|r| if let quests::Row::Show(f) = r { Some(panel::filter_entry(f)) } else { None }));
        }
        (out, counts)
    }

    /// The list as it is to be drawn (`panel::draw`), its rows kept for what
    /// presses them; none while it is hidden and no list is up in its place.
    fn sheet(&mut self, words: Option<&vi::strtab::StringTable>) -> Option<panel::Sheet> {
        let c = crate::settings::client();
        let (all, counts) = self.entries();
        let (rows, mine) = panel::rows(all, self.way, self.kind(), &self.panel.search);
        self.panel.rows = rows;
        self.panel.scroll(0);
        let menu = if self.places.open {
            let shown = self.shown_index();
            let rows = self.place_rows().iter().map(|&r| (self.place_label(r, words), "", r == places::Row::World(shown.unwrap_or(-1)) || (r == places::Row::Here && self.shown.is_none()))).collect();
            Some(panel::Menu { title: "Change map", rows, sel: self.places.sel, top: self.places.top, row_key: KEY_PLACE_ROW, close_key: KEY_PLACES })
        } else if self.quest_list.open {
            let now = if panel::Kind::New.on() { quests::Row::Show(self.quest_kind()) } else { quests::Row::Hide };
            let rows = self.quest_rows().into_iter().map(|r| (quests::row_label(r).to_string(), "", r == now)).collect();
            Some(panel::Menu { title: "Kinds of quest", rows, sel: self.quest_list.sel, top: 0, row_key: KEY_QUEST_ROW, close_key: KEY_QUESTS })
        } else {
            self.panel.more.map(|sel| panel::Menu { title: "More", rows: self.more_rows().into_iter().map(|m| (m.1.to_string(), m.2, false)).collect(), sel, top: 0, row_key: KEY_MORE_ROW, close_key: KEY_MORE })
        };
        if !c.map_list && menu.is_none() {
            return None;
        }
        let kinds = if self.quest_filters { self.quest_rows().into_iter().enumerate().filter_map(|(i, r)| if let quests::Row::Show(f) = r { Some((f, i)) } else { None }).collect() } else { Vec::new() };
        Some(panel::Sheet {
            way: self.way,
            tab: self.panel.tab,
            kinds: panel::KINDS.iter().zip(counts).map(|(&k, n)| (k, k.on(), n)).collect(),
            level: self.level,
            asked: self.camp_level,
            all_levels: c.map_all_levels,
            quest_kinds: kinds,
            quest_kind: self.quest_kind(),
            search: self.panel.search.clone(),
            typing: self.panel.typing,
            rows: self.panel.rows.clone(),
            mine,
            from: self.player_at.filter(|_| self.home.is_none()),
            sel: self.panel.selected(),
            top: self.panel.top,
            menu,
        })
    }

    /// A mouse button on the map: a drag pans it; let go undragged, a click
    /// (a right click is △, as on every window).
    pub fn mouse_button(&mut self, right: bool, down: bool, at: [f32; 2]) -> Option<crate::mouse::Click> {
        self.cursor = at;
        if down {
            if self.press.is_none() {
                self.press = Some(Press { at, right, dragged: false });
            }
            return None;
        }
        let p = self.press.filter(|p| p.right == right)?;
        self.press = None;
        if p.dragged {
            return None;
        }
        let (x, y) = (p.at[0] as f64, p.at[1] as f64);
        Some(if right { crate::mouse::Click::Right(x, y) } else { crate::mouse::Click::Target(x, y) })
    }

    /// The pointer moved: a held button past the slop drags the map.
    pub fn mouse_moved(&mut self, at: [f32; 2]) {
        let d = [at[0] - self.cursor[0], at[1] - self.cursor[1]];
        self.cursor = at;
        self.pointer_seen = true;
        let listed = self.press.is_some_and(|p| self.over_panel(p.at));
        if let Some(p) = self.press.as_mut().filter(|_| !listed) {
            if p.dragged {
                self.drag(d);
            } else if ((at[0] - p.at[0]).powi(2) + (at[1] - p.at[1]).powi(2)).sqrt() > SLOP {
                // from where it was pressed: what was under the pointer stays there
                p.dragged = true;
                let from = [at[0] - p.at[0], at[1] - p.at[1]];
                self.drag(from);
            }
        }
    }

    /// The pointer left, or the window lost the focus (□ let go with it: no
    /// release comes for it).
    pub fn let_go(&mut self) {
        self.button_taps.forget();
        self.press = None;
        self.held = [false; 6];
        self.pointer_seen = false;
        self.square_hold = None;
    }

    /// The wheel's `lines` (up positive: in) about window pixel `at` (the
    /// middle when none): the point under the pointer stays under it, so
    /// the map stops following the player unless the pointer is on it.
    pub fn wheel(&mut self, lines: f32, at: Option<[f32; 2]>) {
        if lines == 0.0 {
            return;
        }
        // over the list: its rows
        if at.is_some_and(|at| self.over_panel(at)) {
            return self.panel.scroll(if lines > 0.0 { -2 } else { 2 });
        }
        let size = self.size;
        let middle = [size.0 as f32 / 2.0, size.1 as f32 / 2.0];
        let at = at.unwrap_or(middle);
        if (at[0] - middle[0]).abs() > SLOP || (at[1] - middle[1]).abs() > SLOP {
            self.follow = false;
        }
        self.zoom(ZOOM_STEP.powf(-lines), at);
    }

    /// Whether window pixel `at` is on the list beside the map.
    fn over_panel(&self, at: [f32; 2]) -> bool {
        let f = frame_from_window(self.size, at);
        self.buttons.iter().any(|(r, k)| *k == KEY_PANEL && f[0] >= r[0] as f32 && f[0] < r[2] as f32 && f[1] >= r[1] as f32 && f[1] < r[3] as f32)
    }

    /// A finger's drag (window pixels) and a pinch (the wheel's lines, apart
    /// positive: `touch.rs`'s, a tenth closer a line, so the map follows the
    /// fingers).
    pub fn touch(&mut self, dx: f32, dy: f32, pinch: f32) {
        if dx != 0.0 || dy != 0.0 || pinch != 0.0 {
            // a finger, no mouse: no cursor's card
            self.pointer_seen = false;
        }
        if dx != 0.0 || dy != 0.0 {
            self.drag([dx, dy]);
        }
        if pinch != 0.0 {
            let size = self.size;
            self.zoom(0.9f32.powf(pinch), [size.0 as f32 / 2.0, size.1 as f32 / 2.0]);
        }
    }

    /// The plane of the world shown that the player is on (`planes`): none
    /// where the world is one, or on a world looked at from the list of places.
    fn plane(&self) -> Option<[f32; 4]> {
        let w = self.world.as_ref().filter(|w| self.home.is_none() && w.index == self.player_world)?;
        planes::at(w.index, self.player_at?)
    }

    /// What the view is kept inside: the player's plane, else the world.
    fn extent(&self) -> Option<[f32; 4]> {
        let w = self.world.as_ref()?;
        Some(self.plane().unwrap_or_else(|| w.builder.cells.extent()))
    }

    fn drag(&mut self, d: [f32; 2]) {
        if let Some(v) = self.view.as_mut() {
            v.drag(d);
            self.follow = false;
        }
    }

    fn zoom(&mut self, k: f32, at: [f32; 2]) {
        let size = self.size;
        let Some(extent) = self.extent() else { return };
        if let Some(v) = self.view.as_mut() {
            v.zoom(k, at, size, view::limits(extent, size));
        }
    }

    /// What a pointer at frame point `f` presses on the map's chrome: a
    /// button's key, the pad glyph's (a finger may miss by a little);
    /// nothing on the map itself (a drag pans it, a click is `click`'s).
    pub fn point(&self, f: [f32; 2], finger: bool) -> Vec<i32> {
        let slop = if finger { pointer::FINGER } else { 0.0 };
        match self.glyphs.at(f, slop).or_else(|| self.button_at(f, 0.0)).or_else(|| self.button_at(f, slop)) {
            Some(k) => vec![k],
            None => Vec::new(),
        }
    }

    fn button_at(&self, [x, y]: [f32; 2], slop: f32) -> Option<i32> {
        self.buttons.iter().rev().find(|(r, _)| {
            x >= r[0] as f32 - slop && x < r[2] as f32 + slop &&
            y >= r[1] as f32 - slop && y < r[3] as f32 + slop
        }).map(|b| b.1)
    }

    /// The map's buttons in a `size` window's pixels while it is up (none
    /// shut): where a tap is theirs (`touch_button`), which the touch pad,
    /// drawn over the map, leaves clear (`TouchPad::under_map`).
    pub fn button_rects(&self, size: (u32, u32)) -> Vec<[f32; 4]> {
        if !self.open {
            return Vec::new();
        }
        let window = |x: f32, y: f32| render::ui::window_from_frame(size, [x, y]);
        self.buttons.iter().map(|(r, _)| {
            let (a, b) = (window(r[0] as f32, r[1] as f32), window(r[2] as f32, r[3] as f32));
            [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
        }).collect()
    }

    /// A visible map button owns its tap even when a virtual pad button lies underneath.
    pub fn touch_button(&mut self, id: u64, phase: crate::touch::Phase, at: [f32; 2], size: (u32, u32)) -> bool {
        if !self.open {
            return false;
        }
        let frame = |px| render::ui::frame_from_window(size, px);
        let owns = match phase {
            crate::touch::Phase::Started => self.button_at(frame(at), 0.0).is_some(),
            _ => self.button_taps.tracks(id),
        };
        if !owns {
            return false;
        }
        if let Some(start) = self.button_taps.touch(id, phase, at, size)
            && let Some(key) = self.button_at(frame(start), 0.0)
            && self.button_at(frame(at), 0.0).or_else(|| self.button_at(frame(at), pointer::FINGER)) == Some(key)
        {
            self.key(key, true);
            self.key(key, false);
        }
        true
    }

    /// A click or a tap at window pixel `s` on the map itself (not on its
    /// chrome: `point` found nothing there): on the waypoint (within
    /// `view::waypoint_reach`, a finger's miss more) it takes it away, else
    /// on the group's it takes that away, else it puts this world's waypoint
    /// there, on the world's ground. With Shift held it asks the group to be
    /// told of the spot under it instead (`spot_under`), and a GM's with Ctrl
    /// (or ⌘) held, while the server offers it (`travel`), asks to travel
    /// there (`take_travel_ask`). Whether it did any.
    pub fn click(&mut self, s: [f32; 2], finger: bool) -> bool {
        let (true, Some(v), Some(w)) = (self.open, self.view, self.world.as_ref()) else { return false };
        let (world, extent, size) = (w.index, self.extent().unwrap_or_else(|| w.builder.cells.extent()), self.size);
        let plane = self.plane();
        self.panel.typing = false;
        if self.ctrl && self.travel && !finger {
            let Some(at) = self.spot_under(s, finger) else { return false };
            self.travel_ask = Some(community::Spot { world, at });
            return true;
        }
        if self.shift && !finger {
            let Some(at) = self.spot_under(s, finger) else { return false };
            self.ask_group(world, at);
            return true;
        }
        self.read_waypoints();
        if let Some(at) = self.waypoints.get(&world).filter(|&&at| planes::shows(plane, at)) {
            let p = v.to_window(size, *at);
            if (p[0] - s[0]).hypot(p[1] - s[1]) <= view::waypoint_reach(size, finger) {
                self.set_waypoint(world, None);
                return true;
            }
        }
        if let Some(g) = self.group_mark.as_ref().filter(|g| g.world == world && planes::shows(plane, g.at)) {
            let p = v.to_window(size, g.at);
            if (p[0] - s[0]).hypot(p[1] - s[1]) <= view::waypoint_reach(size, finger) {
                self.clear_group_waypoint("taken away");
                return true;
            }
        }
        // a quest mark (`quests`), over the markers, as a marker is: a tap
        // shows its card, a click (or a second tap) puts the waypoint on it
        if let Some(i) = self.quests.under(world, v, size, s, view::marker_reach(size, finger)).filter(|&i| planes::shows(plane, [self.quests.marks[i].x, self.quests.marks[i].z])) {
            self.pinned = None;
            if finger && self.quests.pinned != Some(i) {
                self.quests.pinned = Some(i);
                return true;
            }
            self.quests.pinned = None;
            let at = [self.quests.marks[i].x, self.quests.marks[i].z];
            self.set_waypoint(world, Some(at));
            return true;
        }
        self.quests.pinned = None;
        // a community marker (`community`), over the camps and coaches, as a
        // marker is
        if let Some(i) = panel::Kind::Tips.on().then(|| self.community.under(world, v, size, s, view::marker_reach(size, finger), self.pin_size(v))).flatten().filter(|&i| planes::shows(plane, self.community.marks[i].at)) {
            self.pinned = None;
            if finger && self.community.pinned != Some(i) {
                self.community.pinned = Some(i);
                return true;
            }
            self.community.pinned = None;
            let at = self.community.marks[i].at;
            self.set_waypoint(world, Some(at));
            return true;
        }
        self.community.pinned = None;
        // a marker: a tap shows its card, a click (or a second tap) puts the
        // waypoint on it
        if let Some(m) = markers::under(world, v, size, s, finger, self.shown_now()).filter(|m| planes::shows(plane, m.at())) {
            if finger && self.pinned != Some(m) {
                self.pinned = Some(m);
                return true;
            }
            self.pinned = None;
            // several camps in one badge: closer in, where they come apart
            let many = matches!(m, markers::Marker::Camp(i) if markers::camp_groups(world, v, size, self.shown_now()).iter().any(|g| g[0] == i && g.len() > 1));
            if many && v.scale > view::MIN_SCALE * 1.01 {
                self.follow = false;
                if let Some(v) = self.view.as_mut() {
                    v.center = m.at();
                    v.scale = (v.scale * 0.5).max(view::MIN_SCALE);
                }
                return true;
            }
            self.set_waypoint(world, Some(m.at()));
            return true;
        }
        self.pinned = None;
        let at = v.to_world(size, s);
        if at[0] < extent[0] || at[0] > extent[2] || at[1] < extent[1] || at[1] > extent[3] {
            return false;
        }
        self.set_waypoint(world, Some(at));
        true
    }

    /// The spot a click or a tap at window pixel `s` names, as `click` puts
    /// the waypoint: a quest mark's, a community marker's or a camp's or
    /// coach's under it (those two while the markers show), else the
    /// ground's within the world's edge; none past it.
    fn spot_under(&self, s: [f32; 2], finger: bool) -> Option<[f32; 2]> {
        let (Some(v), Some(w)) = (self.view, self.world.as_ref()) else { return None };
        let (world, extent, size) = (w.index, self.extent().unwrap_or_else(|| w.builder.cells.extent()), self.size);
        let plane = self.plane();
        let reach = view::marker_reach(size, finger);
        if let Some(i) = self.quests.under(world, v, size, s, reach).filter(|&i| planes::shows(plane, [self.quests.marks[i].x, self.quests.marks[i].z])) {
            return Some([self.quests.marks[i].x, self.quests.marks[i].z]);
        }
        if let Some(i) = panel::Kind::Tips.on().then(|| self.community.under(world, v, size, s, reach, self.pin_size(v))).flatten().filter(|&i| planes::shows(plane, self.community.marks[i].at)) {
            return Some(self.community.marks[i].at);
        }
        if let Some(m) = markers::under(world, v, size, s, finger, self.shown_now()).filter(|m| planes::shows(plane, m.at())) {
            return Some(m.at());
        }
        let at = v.to_world(size, s);
        (at[0] >= extent[0] && at[0] <= extent[2] && at[1] >= extent[1] && at[1] <= extent[3]).then_some(at)
    }

    /// A finger held still on the map at window pixel `s` (`touch`'s long
    /// press, not on the chrome): the group asked to be told of the spot
    /// under it, as a click with Shift held asks. Whether it asked.
    pub fn long_press(&mut self, s: [f32; 2]) -> bool {
        let (true, Some(w)) = (self.open, self.world.as_ref()) else { return false };
        let world = w.index;
        let f = frame_from_window(self.size, s);
        if !self.point(f, true).is_empty() {
            return false;
        }
        let Some(at) = self.spot_under(s, true) else { return false };
        self.ask_group(world, at);
        true
    }

    /// The group to be told of a spot (Play's, `take_group_ask`).
    fn ask_group(&mut self, world: i32, at: [f32; 2]) {
        self.group_ask = Some(community::Spot { world, at });
    }

    /// The spot the player asked the group to be told of, once: Play says it
    /// in the group's chat (`play::groupmark`).
    pub fn take_group_ask(&mut self) -> Option<community::Spot> {
        self.group_ask.take()
    }

    /// The spot a GM's Ctrl+click asked to travel to, once: Play asks the
    /// server (`Play::take_map_travel`).
    pub fn take_travel_ask(&mut self) -> Option<community::Spot> {
        self.travel_ask.take()
    }

    /// A line under the map's title for a few seconds (the community list's
    /// answers' place).
    pub fn notice(&mut self, line: &str) {
        self.community.notice(line);
    }

    /// How long (ms) before the player may tell the group of another
    /// waypoint, `group_waypoint::EVERY_MS` after the last (`now` the
    /// session's clock); none when they may.
    pub fn group_wait(&self, now: u32) -> Option<u32> {
        let gone = now.wrapping_sub(self.group_told?);
        (gone < group_waypoint::EVERY_MS).then(|| group_waypoint::EVERY_MS - gone)
    }

    /// The player told the group of a waypoint at `now` (`group_wait`).
    pub fn group_told(&mut self, now: u32) {
        self.group_told = Some(now);
    }

    /// The group's waypoint now (`group_waypoint`): another, or the first.
    pub fn set_group_waypoint(&mut self, mark: group_waypoint::GroupMark) {
        crate::say(&format!("map: the group's waypoint at ({:.0}, {:.0}) in world {}, from {}", mark.at[0], mark.at[1], mark.world, mark.from));
        self.group_mark = Some(mark);
        self.group_armed = false;
    }

    /// The group's waypoint gone (`why`, for the log).
    pub fn clear_group_waypoint(&mut self, why: &str) {
        if let Some(g) = self.group_mark.take() {
            crate::say(&format!("map: the group's waypoint from {} {why}", g.from));
        }
    }

    /// The group's waypoint and who put it.
    pub fn group_mark(&self) -> Option<&group_waypoint::GroupMark> {
        self.group_mark.as_ref()
    }

    /// The group's waypoint in world `world` (x, z): the compass's dot.
    pub fn group_waypoint(&self, world: i32) -> Option<[f32; 2]> {
        self.group_mark.as_ref().filter(|g| g.world == world).map(|g| g.at)
    }

    /// The group's waypoint kept while the player is in a group and its
    /// sender is a member of it (`is_member`, by name): gone when either is
    /// no longer so.
    pub fn keep_group_waypoint(&mut self, in_group: bool, is_member: impl Fn(&str) -> bool) {
        if self.group_mark.as_ref().is_some_and(|g| !in_group || !is_member(&g.from)) {
            self.clear_group_waypoint(if in_group { "went: its sender left the group" } else { "went: out of the group" });
        }
    }

    /// World `world`'s name as the map's title has it: `gWorldInfo`'s word,
    /// else, for the world mapped (one past CLIENT's six), its file's.
    pub fn world_title(&self, world: i32, words: Option<&vi::strtab::StringTable>) -> Option<String> {
        self.world_word(world, |n| words.map(|t| t.get(n, 0).to_string()))
    }

    /// `world_title` in English, whatever language is drawn: the name the
    /// group's line says, which every member's client reads back.
    fn world_said(&self, world: i32, words: Option<&vi::strtab::StringTable>) -> Option<String> {
        self.world_word(world, |n| words.map(|t| t.english(n, 0).to_string()))
    }

    fn world_word(&self, world: i32, words: impl Fn(i32) -> Option<String>) -> Option<String> {
        let word = self.names.names.get(usize::try_from(world).ok()?).copied().flatten();
        if let Some(n) = word.and_then(|n| words(n as i32)).filter(|s| s != "(null)" && !s.is_empty()) {
            return Some(n);
        }
        let w = self.world.as_ref().filter(|w| w.index == world)?;
        Some(title_case(w.name.split('.').next().unwrap_or(""))).filter(|s| !s.is_empty())
    }

    /// The world a name names (`world_said`'s, in any case): one of
    /// CLIENT's six, else the world mapped.
    pub fn world_named(&self, name: &str, words: Option<&vi::strtab::StringTable>) -> Option<i32> {
        let mut worlds: Vec<i32> = (0..6).collect();
        if let Some(w) = self.world.as_ref().filter(|w| !(0..6).contains(&w.index)) {
            worlds.push(w.index);
        }
        worlds.into_iter().find(|&i| self.world_said(i, words).is_some_and(|t| t.eq_ignore_ascii_case(name)))
    }

    /// The area a spot is in: its cell's name, as the map's names and title
    /// have it (`cells::name`), when there is one: in English, as it is said.
    pub fn area_of(&self, spot: community::Spot, words: Option<&vi::strtab::StringTable>) -> Option<String> {
        // the Plane of Sky's: its isle (`skyisles`; a waypoint has no height, so of two isles over one another the lower)
        if spot.world == crate::skyisles::WORLD
            && let Some(isle) = crate::skyisles::isle(spot.at[0], f32::NAN, spot.at[1])
        {
            return Some(isle.to_string());
        }
        let bounds = self.names.bounds.get(usize::try_from(spot.world).ok()?).copied().flatten();
        let n = cells::name(spot.world, bounds, (spot.at[0] / CELL) as i32, (spot.at[1] / CELL) as i32)?;
        words.map(|t| t.english(n as i32, 0).to_string()).filter(|s| s != "(null)" && !s.is_empty())
    }

    /// What the group is told of `spot` (`group_waypoint::line`): none for a
    /// world the map cannot name.
    pub fn group_line(&self, spot: community::Spot, words: Option<&vi::strtab::StringTable>) -> Option<String> {
        let world = self.world_said(spot.world, words)?;
        Some(group_waypoint::line(&world, spot.at, self.area_of(spot, words).as_deref()))
    }

    /// ○ (X on a keyboard): the markers shown or hidden, kept (Extended's
    /// Map Markers).
    fn toggle_markers(&mut self) {
        let on = !crate::settings::map_markers();
        if let Err(e) = crate::settings::set_map_markers(on) {
            crate::say(&format!("map: markers {}, not kept: {e}", if on { "shown" } else { "hidden" }));
        }
        self.pinned = None;
        crate::say(&format!("map: markers {}", if on { "shown" } else { "hidden" }));
    }

    /// Kinds of quest (J on a keyboard, More's) on a server that takes a
    /// quest filter: the Quests list opened on what is shown (the list of
    /// places closed), or closed.
    fn toggle_quest_list(&mut self) {
        if self.quest_list.open {
            self.quest_list.open = false;
            return;
        }
        self.places.open = false;
        self.panel.more = None;
        let now = if panel::Kind::New.on() { quests::Row::Show(self.quest_kind()) } else { quests::Row::Hide };
        self.quest_list.open = true;
        self.quest_list.sel = self.quest_rows().iter().position(|&r| r == now).unwrap_or(0);
        self.held = [false; 6];
    }

    /// A key while the Quests list is up: up and down move it, ✕ takes the
    /// row, △ and R3 close it. Whether it took the key.
    fn quest_list_key(&mut self, k: i32, down: bool) -> bool {
        match k {
            key::UP | key::DOWN => {
                if down {
                    let n = self.quest_rows().len() as i32;
                    self.quest_list.sel = (self.quest_list.sel as i32 + if k == key::UP { -1 } else { 1 }).clamp(0, n - 1) as usize;
                }
                true
            }
            key::CROSS => {
                if down {
                    self.take_quest_row(self.quest_list.sel);
                }
                true
            }
            key::TRIANGLE | KEY_QUESTS => {
                if down {
                    self.quest_list.open = false;
                }
                true
            }
            _ => false,
        }
    }

    /// The quests' kinds' row `i` taken, off the list or its button beside the
    /// map: a kind shows its quests to take (the server told by Play's
    /// `agree_quests`; its button pressed again, every quest), Hide New Quests
    /// hides the quests to take. The player's own quests stay, whichever.
    fn take_quest_row(&mut self, i: usize) {
        let Some(&row) = self.quest_rows().get(i) else { return };
        let listed = std::mem::take(&mut self.quest_list.open);
        match row {
            quests::Row::Show(f) if !listed && f == self.quest_kind() => self.show_quests(quests::Filter::All),
            quests::Row::Show(f) => self.show_quests(f),
            quests::Row::Hide => {
                if panel::Kind::New.on() {
                    self.turn_kind(panel::Kind::New);
                }
            }
        }
    }

    /// The towns' names shown or hidden (T, Select), and kept.
    fn toggle_towns(&mut self) {
        let on = !crate::settings::map_towns();
        if let Err(e) = crate::settings::set_map_towns(on) {
            crate::say(&format!("map: town names {}, not kept: {e}", if on { "shown" } else { "hidden" }));
        }
        crate::say(&format!("map: town names {}", if on { "shown" } else { "hidden" }));
    }

    /// The marker whose card shows: the one a finger tapped, else the one
    /// under the mouse (not while it drags the map), else, for a pad, the
    /// one under the middle cross once the map is panned; none while the
    /// markers are hidden.
    fn card_marker(&self, keyboard: bool) -> Option<markers::Marker> {
        let (Some(v), Some(w)) = (self.view, self.world.as_ref()) else { return None };
        let (size, show) = (self.size, self.shown_now());
        let plane = self.plane();
        if let Some(m) = self.pinned.filter(|m| show.has(*m) && m.world() == w.index && planes::shows(plane, m.at())) {
            return Some(m);
        }
        if let Some(p) = self.hover_world {
            return markers::under(w.index, v, size, v.to_window(size, p), false, show).filter(|m| planes::shows(plane, m.at()));
        }
        if self.pointer_seen
            && !self.on_chrome()
            && !self.press.is_some_and(|p| p.dragged)
            && let Some(m) = markers::under(w.index, v, size, self.cursor, false, show).filter(|m| planes::shows(plane, m.at()))
        {
            return Some(m);
        }
        if !self.follow && !keyboard {
            return markers::under(w.index, v, size, [size.0 as f32 / 2.0, size.1 as f32 / 2.0], false, show).filter(|m| planes::shows(plane, m.at()));
        }
        None
    }

    /// The world's place (x, z) the chrome names under its title: under the
    /// mouse while it is over the map, else, for a pad, under the middle
    /// cross once the map is panned (as `card_marker` picks a card's).
    fn pointer_world(&self, keyboard: bool) -> Option<[f32; 2]> {
        let v = self.view?;
        let size = self.size;
        if let Some(p) = self.hover_world {
            return Some(p);
        }
        if self.pointer_seen && !self.on_chrome() {
            return Some(v.to_world(size, self.cursor));
        }
        (!self.follow && !keyboard).then(|| v.to_world(size, [size.0 as f32 / 2.0, size.1 as f32 / 2.0]))
    }

    /// The quest mark whose card shows (`quests`), as `card_marker` picks a
    /// marker's: the one a finger tapped, else the one under the mouse (not
    /// while it drags the map), else, for a pad, the one under the middle
    /// cross once the map is panned.
    fn card_quest(&self, keyboard: bool) -> Option<usize> {
        let (Some(v), Some(w)) = (self.view, self.world.as_ref()) else { return None };
        let (size, world) = (self.size, w.index);
        let reach = view::marker_reach(size, false);
        if let Some(i) = self.quests.pinned.filter(|&i| self.quests.marks.get(i).is_some_and(|m| m.world as i32 == world)) {
            return Some(i);
        }
        if let Some(p) = self.hover_world {
            return self.quests.under(world, v, size, v.to_window(size, p), reach);
        }
        if self.pointer_seen
            && !self.on_chrome()
            && !self.press.is_some_and(|p| p.dragged)
            && let Some(i) = self.quests.under(world, v, size, self.cursor, reach)
        {
            return Some(i);
        }
        if !self.follow && !keyboard {
            return self.quests.under(world, v, size, [size.0 as f32 / 2.0, size.1 as f32 / 2.0], reach);
        }
        None
    }

    /// The community marker whose card shows (`community`), as `card_quest`
    /// picks a quest mark's; none while the markers are hidden.
    fn card_community(&self, keyboard: bool) -> Option<usize> {
        let (true, Some(v), Some(w)) = (panel::Kind::Tips.on(), self.view, self.world.as_ref()) else { return None };
        let (size, world) = (self.size, w.index);
        let (reach, r) = (view::marker_reach(size, false), self.pin_size(v));
        if let Some(i) = self.community.pinned.filter(|&i| self.community.marks.get(i).is_some_and(|m| m.world == world)) {
            return Some(i);
        }
        if let Some(p) = self.hover_world {
            return self.community.under(world, v, size, community::head(v.to_window(size, p), r), reach, r);
        }
        if self.pointer_seen
            && !self.on_chrome()
            && !self.press.is_some_and(|p| p.dragged)
            && let Some(i) = self.community.under(world, v, size, self.cursor, reach, r)
        {
            return Some(i);
        }
        if !self.follow && !keyboard {
            let m = [size.0 as f32 / 2.0, size.1 as f32 / 2.0];
            return self.community.under(world, v, size, community::head(m, r), reach, r);
        }
        None
    }

    /// A pin's size in this view (`view::pin_radius`): smaller far out.
    fn pin_size(&self, v: View) -> f32 {
        view::pin_radius(self.size, v.scale > markers::COMPACT_FROM).0
    }

    /// The card to show, a quest mark's or a marker's: the quest mark's
    /// (`card_quest`) first, the marks being over the markers, but a marker
    /// a finger tapped keeps its card.
    fn cards(&self, keyboard: bool) -> (Option<usize>, Option<markers::Marker>) {
        let marker = self.card_marker(keyboard);
        let plane = self.plane();
        let quest = self.card_quest(keyboard).filter(|&i| self.quests.marks.get(i).is_some_and(|m| planes::shows(plane, [m.x, m.z]))).filter(|&i| self.quests.pinned == Some(i) || marker.is_none() || marker != self.pinned);
        if quest.is_some() { (quest, None) } else { (None, marker) }
    }

    /// The coaches' horse put on the map's layer, once it is there.
    fn put_horse(&mut self, cx: &Context) {
        if let (None, Some(l)) = (self.horse, self.layers.as_mut()) {
            self.horse = Some(l.ui.add_texture(cx.device, cx.queue, markers::HORSE, markers::HORSE, &markers::horse()));
        }
    }

    /// L3 (N on a keyboard, the Suggest button): a spot of this world asked
    /// to be suggested to the community's list (`community`), the one the
    /// player chose last: this world's waypoint put since the map was
    /// opened; else the place under the pointer (not a pointer on the
    /// chrome: the button's own) or under a pad's cross once the map is
    /// panned (`pointer_world`); else, while the map follows the player, the
    /// target's spot (`target_spot`); else a waypoint from before; else the
    /// map's middle. Play takes it (`take_suggest`) and asks its name, the
    /// target's already typed when the spot is the target's
    /// (`take_suggest_target`).
    fn suggest(&mut self) {
        let (Some(v), Some(w)) = (self.view, self.world.as_ref()) else { return };
        let world = w.index;
        self.read_waypoints();
        let waypoint = self.waypoints.get(&world).copied();
        let pointer = if self.on_chrome() { None } else { self.pointer_world(self.keyboard) };
        let target = self.target_spot().filter(|_| self.follow);
        let at = waypoint.filter(|_| self.waypoint_fresh).or(pointer).or(target).or(waypoint).unwrap_or(v.center);
        self.suggest_target = target.is_some_and(|t| (t[0] - at[0]).hypot(t[1] - at[1]) < 0.5);
        self.community.ask(community::Spot { world, at });
    }

    /// Whether the spot the map last asked to suggest is the target's
    /// (Play types the target's name into the box), once.
    pub fn take_suggest_target(&mut self) -> bool {
        std::mem::take(&mut self.suggest_target)
    }

    /// Whether the mouse is over the chrome's buttons (`point`'s).
    fn on_chrome(&self) -> bool {
        if !self.pointer_seen {
            return false;
        }
        let f = frame_from_window(self.size, self.cursor);
        self.buttons.iter().any(|b| f[0] >= b.0[0] as f32 && f[0] < b.0[2] as f32 && f[1] >= b.0[1] as f32 && f[1] < b.0[3] as f32)
    }

    /// The spot the map asked to suggest, once (`suggest`): Play's to ask
    /// its name (`play::mapsuggest`).
    pub fn take_suggest(&mut self) -> Option<community::Spot> {
        self.community.take_spot()
    }

    /// Whether the map asked for a camp level (`KEY_LEVEL`), once.
    pub fn take_level_ask(&mut self) -> bool {
        std::mem::take(&mut self.level_ask)
    }

    /// The d-pad held on the list: another row after a while, then quicker.
    fn hold_step(&mut self, dt: f32) {
        let Some((d, left)) = self.step_hold else { return };
        if left > dt {
            self.step_hold = Some((d, left - dt));
            return;
        }
        self.step_hold = Some((d, STEP_NEXT));
        self.step_row(d);
    }

    /// Whether the map follows the player.
    pub fn following(&self) -> bool {
        self.follow
    }

    /// The map up again where it was (after the edit box a suggestion took):
    /// its view kept, following the player or not as it was.
    pub fn resume(&mut self, follow: bool) {
        self.show();
        self.follow = follow;
    }

    /// The map panned off the player (`false`) or following it, for a test
    /// beside it (`play::mapsuggest`).
    #[cfg(test)]
    pub fn follow_for_test(&mut self, on: bool) {
        self.follow = on;
    }

    /// □ pressed or let go (Q on a keyboard, held as it is: `keyboard`): let
    /// go before `group_waypoint::HOLD` it is □'s waypoint (`square`); held
    /// that long, the group's (`hold`, by the clock), and its release
    /// nothing. A repeat while it is down is nothing.
    fn square_key(&mut self, down: bool) {
        match (down, self.square_hold) {
            (true, None) => self.square_hold = Some((0.0, false)),
            (true, Some(_)) => {}
            (false, Some((_, false))) => {
                self.square_hold = None;
                self.square();
            }
            (false, _) => self.square_hold = None,
        }
    }

    /// □ held on by `dt` seconds of the clock (every frame drawn while the
    /// map is up): at `group_waypoint::HOLD` the group's waypoint, once.
    fn hold(&mut self, dt: f32) {
        let Some((held, false)) = self.square_hold else { return };
        let held = held + dt.max(0.0);
        let long = held >= group_waypoint::HOLD;
        self.square_hold = Some((held, long));
        if long {
            self.group_square();
        }
    }

    /// □ (Q on a keyboard), the spot chosen on the map first: once the map
    /// is panned off the player, the waypoint at its middle (taken away when
    /// it is there, or the group's there taken away); while the map follows
    /// the player, on the target's spot while one is in view (taken away when
    /// it is there already), else taken away (the middle is the player,
    /// where a waypoint is already reached), the group's when there is no
    /// waypoint of the player's own.
    fn square(&mut self) {
        let (Some(v), Some(w)) = (self.view, self.world.as_ref()) else { return };
        let (world, size) = (w.index, self.size);
        self.read_waypoints();
        let reach = view::waypoint_reach(size, false);
        let near = |a: [f32; 2], b: [f32; 2]| {
            let (p, q) = (v.to_window(size, a), v.to_window(size, b));
            (p[0] - q[0]).hypot(p[1] - q[1]) <= reach
        };
        let mine = self.waypoints.get(&world).copied();
        let group = self.group_waypoint(world);
        if !self.follow {
            if mine.is_some_and(|m| near(m, v.center)) {
                self.set_waypoint(world, None);
            } else if group.is_some_and(|g| near(g, v.center)) {
                self.clear_group_waypoint("taken away");
            } else {
                self.set_waypoint(world, Some(v.center));
            }
        } else if let Some(t) = self.target_spot() {
            let at = if mine.is_some_and(|m| near(m, t)) { None } else { Some(t) };
            self.set_waypoint(world, at);
        } else if mine.is_some() {
            self.set_waypoint(world, None);
        } else if group.is_some() {
            self.clear_group_waypoint("taken away");
        }
    }

    /// □ held (`hold`) or O: the group asked to be told of □'s spot (Play's,
    /// `take_group_ask`): the map's middle once it is panned, else the
    /// target's spot, else the player's own place (the middle while the map
    /// follows the player: come to me).
    fn group_square(&mut self) {
        let (Some(v), Some(w)) = (self.view, self.world.as_ref()) else { return };
        let world = w.index;
        let at = if self.follow { self.target_spot().unwrap_or(v.center) } else { v.center };
        self.ask_group(world, at);
    }

    /// The target's place (x, z) while it is in view in the player's world
    /// and that is the world mapped (the last frame's, `Context::target`).
    fn target_spot(&self) -> Option<[f32; 2]> {
        let w = self.world.as_ref()?;
        self.target.filter(|_| w.index == self.player_world)
    }

    /// The target's place as the map has it, for a test beside it
    /// (`play::groupmark`).
    #[cfg(test)]
    pub fn target_for_test(&mut self, at: Option<[f32; 2]>) {
        self.target = at;
    }

    /// □ held on by `dt` seconds (`hold`), for a test beside it.
    #[cfg(test)]
    pub fn hold_for_test(&mut self, dt: f32) {
        self.hold(dt);
    }

    /// The waypoint of world `world` (`gWorldInfo`'s index), (x, z), when
    /// one is set: the compass's dot.
    pub fn waypoint(&self, world: i32) -> Option<[f32; 2]> {
        self.waypoints.get(&world).copied()
    }

    /// The waypoints out of the settings, the first time they are wanted.
    fn read_waypoints(&mut self) {
        if !self.waypoints_read {
            self.waypoints_read = true;
            self.waypoints = crate::settings::waypoints().into_iter().collect();
        }
    }

    /// World `world`'s waypoint put at `at` (none: taken away), and kept;
    /// put, it is this time's (`suggest`).
    fn set_waypoint(&mut self, world: i32, at: Option<[f32; 2]>) {
        self.read_waypoints();
        self.waypoint_fresh = at.is_some();
        match at {
            Some(p) => {
                self.waypoints.insert(world, p);
                crate::say(&format!("map: waypoint at ({:.0}, {:.0}) in world {world}", p[0], p[1]));
            }
            None => {
                if self.waypoints.remove(&world).is_none() {
                    return;
                }
                crate::say(&format!("map: waypoint in world {world} taken away"));
            }
        }
        let list: Vec<(i32, [f32; 2])> = self.waypoints.iter().map(|(&w, &p)| (w, p)).collect();
        crate::settings::save_waypoints(&list);
    }

    /// The waypoint of the world the player is in taken away once the player
    /// comes within `ARRIVE` of it; the group's too, once the player has been
    /// farther than that from it since it came (`group_armed`).
    fn arrive(&mut self, player: Option<([f32; 3], f32)>, world: i32) {
        let Some((p, _)) = player else { return };
        let near = |at: [f32; 2]| (p[0] - at[0]).hypot(p[2] - at[1]) <= ARRIVE;
        if let Some(at) = self.group_waypoint(world) {
            if !near(at) {
                self.group_armed = true;
            } else if self.group_armed {
                self.clear_group_waypoint("reached");
            }
        }
        let Some(at) = self.waypoints.get(&world).copied() else { return };
        if near(at) {
            crate::say("map: waypoint reached");
            self.set_waypoint(world, None);
        }
    }

    /// The worlds the list of places offers (`places`): CLIENT's six that
    /// have a name and a file, then the server's own held here.
    pub fn place_worlds(&self) -> Vec<i32> {
        let rules = crate::s2::get();
        let mut v: Vec<i32> = (0..6).filter(|&w| self.names.names[w as usize].is_some() && rules.world_file(w as i64).is_some()).collect();
        for (id, _) in crate::serverworlds::held_worlds() {
            if !v.contains(&(id as i32)) {
                v.push(id as i32);
            }
        }
        // a world shown or played in is always there
        for w in [self.world.as_ref().map(|w| w.index), self.home.as_ref().map(|w| w.index)].into_iter().flatten() {
            if !v.contains(&w) {
                v.push(w);
            }
        }
        v
    }

    /// The world the list's towns are of: the one asked for while its read
    /// is under way, else the one shown.
    fn shown_index(&self) -> Option<i32> {
        self.shown.as_ref().map(|s| s.index).or(self.world.as_ref().map(|w| w.index))
    }

    /// The player's world's index as the map has it.
    fn home_index(&self) -> Option<i32> {
        self.home.as_ref().or(self.world.as_ref()).map(|w| w.index)
    }

    /// The list of places' rows now.
    pub fn place_rows(&self) -> Vec<places::Row> {
        places::rows(&self.place_worlds(), self.shown_index().unwrap_or(-1))
    }

    /// A row's words: "Where I am", a world's name, a town's indented.
    pub fn place_label(&self, r: places::Row, words: Option<&vi::strtab::StringTable>) -> String {
        match r {
            places::Row::Here => "Where I am".to_string(),
            places::Row::World(w) => self.world_title(w, words).or_else(|| crate::serverworlds::held_worlds().into_iter().find(|h| h.0 as i32 == w).map(|h| h.1)).unwrap_or_else(|| format!("World {w}")),
            places::Row::Town(i) => format!("   {}", places::town_name(i)),
        }
    }

    /// Places (P, Start, the button): the list opened on what is shown, or
    /// closed.
    fn toggle_places(&mut self) {
        if self.places.open {
            self.places.open = false;
            return;
        }
        self.quest_list.open = false;
        let rows = self.place_rows();
        let at = match &self.shown {
            Some(s) => places::Row::World(s.index),
            None => places::Row::Here,
        };
        self.places.show(&rows, at);
        self.held = [false; 6];
    }

    /// A key while the list is up: up and down move it, ✕ takes the row, △
    /// closes it. Whether it took the key.
    fn places_key(&mut self, k: i32, down: bool) -> bool {
        match k {
            key::UP | key::DOWN => {
                if down {
                    let n = self.place_rows().len();
                    self.places.step(if k == key::UP { -1 } else { 1 }, n);
                }
                true
            }
            key::CROSS => {
                if down {
                    self.take_place(self.places.sel);
                }
                true
            }
            key::TRIANGLE => {
                if down {
                    self.places.open = false;
                }
                true
            }
            _ => false,
        }
    }

    /// Row `i` taken: "Where I am" the player's world again, following it (the
    /// list closed); a world shown (its towns come under it, the list stays);
    /// a town shown close in on its world (the list closed).
    fn take_place(&mut self, i: usize) {
        let rows = self.place_rows();
        let Some(&row) = rows.get(i) else { return };
        // a place picked: the town's map is left as the world's is
        self.town = None;
        self.town_back = None;
        let home = self.home_index();
        match row {
            places::Row::Here => {
                self.unpick();
                self.follow = true;
                self.places.open = false;
            }
            places::Row::World(w) => {
                if Some(w) == home {
                    self.unpick();
                    self.follow = true;
                } else {
                    self.pick(w, None);
                }
                let rows = self.place_rows();
                self.places.select(&rows, places::Row::World(w));
            }
            places::Row::Town(t) => {
                let Some((w, at)) = places::town(t) else { return };
                if Some(w) == home {
                    self.unpick();
                    self.centre_on(at);
                } else {
                    self.pick(w, Some(t));
                }
                self.places.open = false;
            }
        }
    }

    /// The view on `at`, close in (`places::TOWN_SCALE`), not following.
    fn centre_on(&mut self, at: [f32; 2]) {
        self.follow = false;
        let v = View { center: at, scale: places::TOWN_SCALE };
        self.view = Some(v);
        if let Some(w) = self.world.as_mut() {
            w.view = Some(v);
        }
    }

    /// World `index` asked to be shown (`town`: then that town in it): its
    /// file read as the game reads a world (`stream::open_world`, its zones
    /// left on the disc); shown once it is in (`take_shown`). Already shown,
    /// only the town.
    fn pick(&mut self, index: i32, town: Option<usize>) {
        if let Some(s) = self.shown.as_mut().filter(|s| s.index == index) {
            match (s.lib.is_some(), town.and_then(places::town)) {
                (true, Some((_, at))) => self.centre_on(at),
                (false, _) => s.town = town,
                _ => {}
            }
            return;
        }
        let Some(name) = crate::s2::get().world_file(index as i64) else {
            self.notice("That world is not on this disc");
            return;
        };
        // no arrival: nothing round a place read ahead (a page's reads)
        let arrival = crate::stream::open_world(&name, -1.0e7, -1.0e7);
        crate::say(&format!("map: world {index} ({name}) asked for"));
        self.shown = Some(Shown { index, name, lib: None, arrival: Some(arrival), town });
    }

    /// The player's world's map back (`places`): the world shown let go (its
    /// pictures off the GPU) and the view where it was left.
    fn unpick(&mut self) {
        self.shown = None;
        let Some(home) = self.home.take() else { return };
        if let Some(old) = self.world.replace(home) {
            self.free_world(old);
        }
        self.view = self.world.as_ref().and_then(|w| w.view);
        self.reported = None;
    }

    /// A world's pictures off the GPU.
    fn free_world(&mut self, old: World) {
        if let Some(l) = self.layers.as_mut() {
            if let Some(t) = old.overview {
                l.map.free(t);
            }
            for (t, _) in old.tiles.values() {
                l.map.free(*t);
            }
        }
    }

    /// The world asked for (`pick`) once its read is in: its map begun in the
    /// map's own library and shown, the player's waiting (`home`); a world
    /// that would not open said, and the player's kept.
    fn take_shown(&mut self, cx: &Context) {
        let Some(s) = self.shown.as_mut() else { return };
        if s.lib.is_some() {
            return;
        }
        let Some(a) = s.arrival.as_ref() else { return };
        let Some(got) = a.borrow_mut().take() else { return };
        s.arrival = None;
        let (index, name, town) = (s.index, s.name.clone(), s.town);
        let opened = match got {
            Ok(o) => o,
            Err(e) => {
                crate::say(&format!("map: world {index} ({name}) would not open: {e}"));
                self.shown = None;
                self.notice("That world would not open");
                return;
            }
        };
        let mut lib = esf::Library::new();
        lib.add_from(name.clone(), opened.container, opened.era);
        let Some(world) = self.make_world(cx, &lib, name, index) else {
            self.shown = None;
            self.notice("That world has no map");
            return;
        };
        if let Some(s) = self.shown.as_mut() {
            s.lib = Some(lib);
        }
        self.show_world(world, town);
    }

    /// `world` shown in place of the player's (`take_shown`), on `town` when
    /// one was asked for, else on its middle; the player's waits (`home`).
    fn show_world(&mut self, world: World, town: Option<usize>) {
        match self.home {
            // another world shown before: let go
            Some(_) => {
                if let Some(old) = self.world.replace(world) {
                    self.free_world(old);
                }
            }
            None => self.home = self.world.replace(world),
        }
        self.reported = None;
        self.follow = false;
        let size = self.size;
        match town.and_then(places::town) {
            Some((_, at)) => self.centre_on(at),
            None => {
                let e = self.world.as_ref().map(|w| w.builder.cells.extent()).unwrap_or_default();
                let v = View { center: [(e[0] + e[2]) / 2.0, (e[1] + e[3]) / 2.0], scale: view::opening_scale(size) * 2.0 };
                self.view = Some(v);
            }
        }
    }

    /// CLIENT's part, once its image is here.
    pub fn client_data(&mut self, img: &crate::client_image::ClientImage) {
        self.names = WorldNames::from_image(img);
    }

    /// One frame: the world's map made or carried on (a few milliseconds of
    /// its build, behind the game too), and while it is up the view moved by
    /// what is held and its quads made.
    pub fn frame(&mut self, cx: &Context) {
        self.frame += 1;
        self.size = cx.size;
        self.keyboard = cx.keyboard;
        self.target = cx.target;
        self.player_world = cx.world;
        self.player_at = cx.player.map(|(p, _)| [p[0], p[2]]);
        self.way = if cx.touch && !cx.keyboard { panel::Way::Touch } else if cx.keyboard { panel::Way::Mouse } else { panel::Way::Pad };
        (self.level, self.in_group) = (cx.level.filter(|&n| n > 0), cx.in_group);
        if self.open {
            self.hold(cx.dt);
            self.hold_step(cx.dt);
        }
        // the quests to take only while their switch is on; the player's own
        // always (`panel::Kind::New`)
        let marks = cx.quest_marks.unwrap_or_default();
        self.new_quests = marks.iter().filter(|m| m.kind == 1 && m.world as i32 == cx.world).map(|m| m.quests.len().max(1)).sum();
        if panel::Kind::New.on() || self.new_quests == 0 && marks.iter().all(|m| m.kind != 1) {
            self.quests.set(marks);
        } else {
            self.quests.set(&marks.iter().filter(|m| m.kind != 1).cloned().collect::<Vec<_>>());
        }
        (self.quest_filters, self.quest_filters_more) = (cx.quest_filters, cx.quest_filters && cx.quest_filters_more);
        if !self.quest_filters {
            self.quest_list.open = false;
        }
        self.community.frame(self.open);
        self.read_waypoints();
        self.arrive(cx.player, cx.world);
        let name = cx.lib.files.get(WORLD_FILE).map(|f| f.0.clone()).unwrap_or_default();
        let era = cx.lib.era_of(WORLD_FILE);
        let mut r = renew(self.layers.as_ref().map(|l| l.view), cx.lib.view(), self.home.as_ref().or(self.world.as_ref()).map(|w| (w.name.as_str(), w.era)), &name, era);
        // HD Map turned on or off: the world's map made again at the new
        // detail, from its own cache, looking where it was
        if !r.world && self.home.is_none() && self.world.as_ref().is_some_and(|w| w.builder.tile != cells::tile_px()) {
            r.world = true;
            r.keep_view = true;
        }
        if r.layers || r.world {
            // the player's world again first (`places`): a new world, or the
            // art turned, makes it again
            self.places.open = false;
            self.unpick();
        }
        let looking = self.view;
        if r.layers {
            // their textures go with them, the world's pictures among them
            // (and the minimap's inside picture)
            self.indoor.forget();
            self.layers = None;
            self.world = None;
            self.horse = None;
        }
        self.layers(cx);
        if r.world {
            self.new_world(cx, name);
            if r.keep_view && let Some(w) = self.world.as_mut() {
                self.view = looking;
                w.view = looking;
            }
        }
        self.take_shown(cx);
        // a world shown that is not the player's reads out of its own library
        let lib = match (&self.shown, self.home.is_some()) {
            (Some(Shown { lib: Some(l), .. }), true) => l,
            _ => cx.lib,
        };
        let Some(w) = self.world.as_mut() else { return };
        // the build: harder while the map is up, behind the game a while after the world was entered
        let focus = match (self.open, self.view, cx.player) {
            (true, Some(v), _) => v.center,
            (_, _, Some((p, _))) => [p[0], p[2]],
            _ => w.builder.cells.extent()[..2].try_into().unwrap(),
        };
        let budget = match self.budget {
            Some(b) => Some(b),
            None if self.open => Some(budget(OPEN_BUDGET, cx.dt)),
            None => (w.made.elapsed() >= PLAY_DELAY).then(|| budget(PLAY_BUDGET, cx.dt)),
        };
        let near_only = !self.open && crowded();
        if near_only && !w.builder.near_only {
            crate::say("map: memory is short: behind the game only the ground round you is drawn");
        }
        w.builder.near_only = near_only;
        if let Some(b) = budget {
            w.builder.step(lib, &build::Gpu { device: cx.device, queue: cx.queue }, focus, b);
        }
        self.put_horse(cx);
        let Some(w) = self.world.as_mut() else { return };
        let progress = w.builder.progress();
        if w.builder.done() && self.reported != Some(progress) {
            crate::say(&format!("{} in {:.1} s ({:.2} s of it working, the longest frame's {:.1} ms)", w.builder.describe(), w.builder.stats.took.unwrap_or_default().as_secs_f64(), w.builder.stats.busy.as_secs_f64(), w.builder.stats.worst.as_secs_f64() * 1e3));
            self.reported = Some(progress);
        }
        // what the build made, onto the GPU (the minimap's tiles too)
        if let Some(l) = self.layers.as_mut() {
            Self::take_pictures(w, l, cx, self.open, self.view, self.frame, &self.mini.wanted);
        }
        if !self.open {
            return;
        }
        self.steer(cx.size, cx.dt, cx.sticks, cx.player.map(|p| [p.0[0], p.0[2]]));
        self.want_tiles(cx.size);
        self.compose(cx);
    }

    /// The layers, made with the first frame.
    fn layers(&mut self, cx: &Context) {
        if let Some(l) = self.layers.as_mut() {
            // a texture pack's stand-ins read since, as the HUD's layer
            // takes them (the same pictures: `texpack::picture`)
            l.assets.poll(&mut l.ui, cx.device, cx.queue);
            return;
        }
        let mut map = MapLayer::new(cx.device, cx.format);
        let white = map.texture(cx.device, 1, 1, 1);
        map.write(cx.queue, white, [0, 0], 1, 1, &[255; 4]);
        let mut ui = Ui::new(cx.device, cx.format, render::DEPTH_FORMAT);
        let mut assets = crate::ui::UiAssets::default();
        assets.add_white(&mut ui, cx.device, cx.queue);
        // the files as the library's view has them (`esf::Library::in_view`:
        // the 2002 disc's UI.CSF ahead of Frontiers', whose surfaces it lacks
        // still go up after it, and the atlas's sheet Frontiers' in both,
        // `UiAssets::add_surfaces_of`)
        let files = cx.lib.in_view();
        for &i in &files {
            if cx.lib.files[i].0.eq_ignore_ascii_case("UI.CSF") {
                assets.add_surfaces_of(&mut ui, cx.device, cx.queue, cx.lib, i);
            }
        }
        let id = vi::ui::font_id() as i32;
        let font = files.iter().map(|&i| &cx.lib.files[i].1).find_map(|c| (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(c, i).filter(|f| f.id == id)));
        if let Some(f) = font {
            assets.font = Some(crate::language::add_font(&mut ui, cx.device, cx.queue, &f));
        }
        self.layers = Some(Layers { map, white, ui, assets, view: cx.lib.view() });
    }

    /// The world played in changed (or the first): its map begun, its
    /// pictures from the cache or made.
    fn new_world(&mut self, cx: &Context, name: String) {
        if let (Some(old), Some(l)) = (self.world.take(), self.layers.as_mut()) {
            if let Some(t) = old.overview {
                l.map.free(t);
            }
            for (t, _) in old.tiles.values() {
                l.map.free(*t);
            }
        }
        self.view = None;
        self.reported = None;
        // its `gWorldInfo` index by its file (the player's world number
        // changes with a teleport before the library has the new file)
        let index = crate::play::WORLD_FILES.iter().position(|f| f.eq_ignore_ascii_case(&name)).map_or(cx.world, |i| i as i32);
        self.world = self.make_world(cx, cx.lib, name, index);
    }

    /// The map of the world in `lib`'s `WORLD_FILE` (the game's library, or
    /// the map's own for a world shown from the list of places), its
    /// pictures from the cache or made; none for a file that is no world.
    fn make_world(&mut self, cx: &Context, lib: &esf::Library, name: String, index: i32) -> Option<World> {
        let c = lib.files.get(WORLD_FILE).map(|f| &f.1)?;
        let base = c.roots.first().and_then(|&r| c.child(r, 0x8200))?;
        let bounds: Vec<[f32; 4]> = vi::world::World::<vi::fpu::Ee>::proxies(c, base).iter().map(|b| [b.min.x.0, b.min.z.0, b.max.x.0, b.max.z.0]).collect();
        if bounds.is_empty() {
            return None;
        }
        let ranges: Vec<(u64, usize)> = (0..lib.zone_count(WORLD_FILE)).map(|z| lib.zone_range(WORLD_FILE, z).unwrap_or((0, 0))).collect();
        let key = cells::cache_key(&name, &c.data, &ranges);
        let tile = cells::tile_px();
        let key = if tile == TILE { key } else { cells::hd_key(&key) };
        let store = store::open(&key);
        let source = source(lib);
        let mut builder = Builder::new(WORLD_FILE, &bounds, store, source);
        builder.tile = tile;
        let overview = self.layers.as_mut().map(|l| {
            let (w, h) = builder.cells.overview_size();
            l.map.texture(cx.device, w.max(1), h.max(1), OVERVIEW_LEVELS)
        });
        crate::say(&format!("map: {name}, {} zones in {} x {} cells, kept as {key}", bounds.len(), builder.cells.cols, builder.cells.rows));
        Some(World { name, era: lib.era_of(WORLD_FILE), index, builder, overview, tiles: BTreeMap::new(), made: Instant::now(), view: None })
    }

    /// The build's overview cells into the overview; its tiles onto the GPU
    /// when the view wants them, or the minimap (`mini`: its zones), the rest
    /// in the cache for later.
    #[allow(clippy::too_many_arguments)]
    fn take_pictures(w: &mut World, l: &mut Layers, cx: &Context, open: bool, v: Option<View>, frame: u64, mini: &[usize]) {
        for (zi, px) in w.builder.cells_out.drain(..) {
            if let (Some(t), Some(cell)) = (w.overview, w.builder.cells.cell_of.get(zi).copied().flatten()) {
                l.map.write(cx.queue, t, w.builder.cells.overview_at(cell), cells::OVERVIEW, cells::OVERVIEW, &px);
            }
        }
        let mut wanted = match (open, v) {
            (true, Some(v)) => wanted_tiles(&w.builder.cells, v, cx.size),
            _ => Vec::new(),
        };
        wanted.extend_from_slice(mini);
        for (zi, px) in std::mem::take(&mut w.builder.tiles_out) {
            if !wanted.contains(&zi) || w.tiles.contains_key(&zi) {
                continue;
            }
            let n = w.builder.tile;
            if px.len() != (n * n * 4) as usize {
                continue;
            }
            let t = l.map.texture(cx.device, n, n, render::map::full_chain(n, n));
            l.map.write(cx.queue, t, [0, 0], n, n, &px);
            w.tiles.insert(zi, (t, frame));
        }
        for t in let_go(&mut w.tiles, frame, tile_limit(cx.size)) {
            l.map.free(t);
        }
    }

    /// The view in a `size` window for a frame `dt` seconds long: made at
    /// the first frame up (where it was last left, else the opening one),
    /// following the `player` (x, z) until moved, moved by the held keys and
    /// the sticks (rx, ry, lx, ly) by the time, zoomed by the steps.
    fn steer(&mut self, size: (u32, u32), dt: f32, sticks: [f32; 4], player: Option<[f32; 2]>) {
        let Some(extent) = self.extent() else { return };
        let Some(w) = self.world.as_mut() else { return };
        let limits = view::limits(extent, size);
        let v = self.view.get_or_insert_with(|| w.view.unwrap_or(View { center: [(extent[0] + extent[2]) / 2.0, (extent[1] + extent[3]) / 2.0], scale: view::opening_scale(size) }));
        if self.follow
            && let Some(p) = player
        {
            v.center = p;
        }
        let dt = dt.clamp(0.0, 0.1);
        // the keys held and the left stick pan; the right stick's y and the
        // triggers zoom (up: in)
        let axis = |neg: bool, pos: bool| pos as i32 as f32 - neg as i32 as f32;
        let mut pan = [axis(self.held[2], self.held[3]), axis(self.held[0], self.held[1])];
        for (p, s) in pan.iter_mut().zip([sticks[2], sticks[3]]) {
            if s * s > *p * *p {
                *p = s;
            }
        }
        if pan != [0.0, 0.0] {
            let px = PAN_RATE * size.1 as f32 * dt;
            v.drag([-pan[0] * px, -pan[1] * px]);
            self.follow = false;
        }
        let z = (sticks[1] + axis(self.held[4], self.held[5])).clamp(-1.0, 1.0);
        let middle = [size.0 as f32 / 2.0, size.1 as f32 / 2.0];
        if z != 0.0 {
            v.zoom(ZOOM_RATE.powf(z * dt), middle, size, limits);
        }
        if self.steps != 0 {
            v.zoom(ZOOM_STEP.powi(self.steps), middle, size, limits);
            self.steps = 0;
        }
        v.scale = v.scale.clamp(limits.0, limits.1);
        v.keep_in(extent);
        w.view = Some(*v);
    }

    /// The tiles the view wants asked for: of the cache, else nothing (the
    /// overview stands in until a tile is drawn).
    fn want_tiles(&mut self, size: (u32, u32)) {
        let (Some(w), Some(v)) = (self.world.as_mut(), self.view) else { return };
        for zi in wanted_tiles(&w.builder.cells, v, size) {
            match w.tiles.get_mut(&zi) {
                Some(t) => t.1 = self.frame,
                None => {
                    w.builder.want_tile(zi);
                }
            }
        }
    }

    /// This frame's quads: the overview and the tiles; the grid, the
    /// group and the marker; the chrome (`chrome::draw`).
    fn compose(&mut self, cx: &Context) {
        let (quest, card) = self.cards(cx.keyboard);
        // a community marker's card over a marker's, but a marker a finger
        // tapped keeps its own
        let shared = if quest.is_none() { self.card_community(cx.keyboard).filter(|&i| self.community.marks.get(i).is_some_and(|m| planes::shows(self.plane(), m.at))).filter(|_| card.is_none() || card != self.pinned) } else { None };
        let pointer = self.pointer_world(cx.keyboard).map(|p| format!("x {:.0}, z {:.0}", p[0], p[1]));
        let horse = self.horse;
        let target = self.target_spot();
        let sheet = self.sheet(cx.words);
        let show = self.shown_now();
        let opening = self.shown.as_ref().filter(|s| s.lib.is_none()).map(|s| s.index);
        let opening = opening.map(|i| format!("Opening {}...", self.place_label(places::Row::World(i), cx.words)));
        let plane = self.plane();
        let (Some(w), Some(v), Some(l)) = (self.world.as_ref(), self.view, self.layers.as_mut()) else { return };
        // the player is drawn on its own world alone (`places`: another shown)
        let here = self.home.is_none();
        let player = cx.player.filter(|_| here);
        let group: &[([f32; 3], usize)] = if here { &cx.group } else { &[] };
        let shows = |at: [f32; 2]| planes::shows(plane, at);
        let group_mark = self.group_mark.as_ref().filter(|g| g.world == w.index && shows(g.at));
        let size = cx.size;
        let cells = &w.builder.cells;
        let extent = cells.extent();
        let rect_of = |r: [f32; 4]| {
            let (a, b) = (v.to_window(size, [r[0], r[1]]), v.to_window(size, [r[2], r[3]]));
            [a[0], a[1], b[0], b[1]]
        };
        let full = [0.0, 0.0, 1.0, 1.0];
        l.map.quads.clear();
        l.map.quads.push(MapQuad::rect(l.white, [0.0, 0.0, size.0 as f32, size.1 as f32], full, OUTSIDE));
        // the world, or the plane of it the player is on (`planes`)
        let held = plane.unwrap_or(extent);
        let world_rect = rect_of(held);
        let on_plane = |c: usize| {
            let r = cells.rect(c);
            planes::shows(plane, [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0])
        };
        // a cell with a zone not drawn yet; one with none stays outside
        for cell in (0..cells.len()).filter(|&c| cells.zone_at[c].is_some() && on_plane(c)) {
            l.map.quads.push(MapQuad::rect(l.white, rect_of(cells.rect(cell)), full, NOT_DRAWN));
        }
        if let Some(t) = w.overview {
            let (ew, eh) = (extent[2] - extent[0], extent[3] - extent[1]);
            let uv = [(held[0] - extent[0]) / ew, (held[1] - extent[1]) / eh, (held[2] - extent[0]) / ew, (held[3] - extent[1]) / eh];
            l.map.quads.push(MapQuad::rect(t, world_rect, uv, [1.0; 4]));
        }
        for (&zi, &(t, _)) in &w.tiles {
            if let Some(cell) = cells.cell_of[zi].filter(|&c| on_plane(c)) {
                l.map.quads.push(MapQuad::rect(t, rect_of(cells.rect(cell)), full, [1.0; 4]));
            }
        }
        // over the pictures, a plain square where the floor would give a puzzle away (`hidden`)
        for r in hidden::covers(w.index, held) {
            l.map.quads.push(MapQuad::rect(l.white, rect_of(r), full, hidden::COVER));
        }
        // over it, against the window, in the frame's units
        let ui = &mut l.ui;
        ui.begin(size);
        let f = |p: [f32; 2]| frame_from_window(size, p);
        let Some(white) = l.assets.white else { return };
        let solid = |ui: &mut Ui, r: [f32; 4], color: [f32; 4]| {
            let (a, b) = (f([r[0], r[1]]), f([r[2], r[3]]));
            ui.push(Quad { tex: white, blend: 3, pos: [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]], uv: [[0.5, 0.5]; 4], color, clip: None });
        };
        // the grid, where a cell is big enough to see
        if CELL / v.scale >= 48.0 {
            for c in 0..=((held[2] - held[0]) / CELL).round() as i32 {
                let x = v.to_window(size, [held[0] + c as f32 * CELL, 0.0])[0];
                solid(ui, [x - 0.5, world_rect[1], x + 0.5, world_rect[3]], GRID);
            }
            for r in 0..=((held[3] - held[1]) / CELL).round() as i32 {
                let y = v.to_window(size, [0.0, held[1] + r as f32 * CELL])[1];
                solid(ui, [world_rect[0], y - 0.5, world_rect[2], y + 0.5], GRID);
            }
        }
        // what the chrome shows: the names, the title, the build's progress
        let words = cx.words;
        let word = |id: i32| words.map(|t| t.get(id, 0).to_string()).filter(|s| s != "(null)" && !s.is_empty());
        let bounds = self.names.bounds.get(w.index.max(0) as usize).copied().flatten();
        let mut names = Vec::new();
        let k = (f([1.0, 0.0])[0] - f([0.0, 0.0])[0]).max(1e-6);
        let font = l.assets.font.map(|fo| (ui.fonts[fo].height as f32, fo));
        // the Plane of Sky's isles by name, each on its own (`skyisles::labels`), in the cells' names' place: the
        // biggest first, a name that would cover another's moved above or below it, else left out
        let sky = w.index == crate::skyisles::WORLD;
        let mut sky_names: Vec<([f32; 2], String)> = Vec::new();
        if sky && let Some((h, fo)) = font {
            let wanted: Vec<([f32; 2], &str)> = crate::skyisles::labels().iter().map(|&(n, at)| (v.to_window(size, at), n)).collect();
            let rects: Vec<[f32; 4]> = wanted
                .iter()
                .map(|&(at, n)| {
                    let half = ui.fonts[fo].string_width(&vi::ui::wide(n)) as f32 / k / 2.0 + 2.0;
                    [at[0] - half, at[1] - h / k / 2.0, at[0] + half, at[1] + h / k / 2.0]
                })
                .collect();
            for ((_, n), spot) in wanted.iter().zip(crate::skyisles::place_labels(&rects)) {
                let Some(q) = spot else { continue };
                let mid = [(q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0];
                if (0.0..size.0 as f32).contains(&mid[0]) && (0.0..size.1 as f32).contains(&mid[1]) {
                    sky_names.push((f(mid), n.to_string()));
                }
            }
        }
        // a name many squares share (Open Sea) says nothing where it stands: the
        // title has it under the player
        const SHARED: usize = 6;
        let ids: Vec<Option<i32>> = (0..cells.len()).map(|c| { let (c, r) = cells.col_row(c); cells::name(w.index, bounds, c, r).map(|n| n as i32) }).collect();
        for cell in (0..cells.len()).filter(|&c| !sky && on_plane(c)) {
            let rect = rect_of(cells.rect(cell));
            if rect[2] < 0.0 || rect[0] > size.0 as f32 || rect[3] < 0.0 || rect[1] > size.1 as f32 {
                continue;
            }
            let Some(id) = ids[cell].filter(|id| ids.iter().filter(|i| **i == Some(*id)).count() < SHARED) else { continue };
            let Some(n) = word(id) else { continue };
            let tw = font.map_or(0, |(_, fo)| ui.fonts[fo].string_width(&vi::ui::wide(&n))) as f32 / k;
            let mid = [(rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0];
            let on = (0.0..size.0 as f32).contains(&mid[0]) && (0.0..size.1 as f32).contains(&mid[1]);
            if on && rect[2] - rect[0] >= tw + 16.0 && rect[3] - rect[1] >= font.map_or(16.0, |h| h.0) / k * 2.0 {
                names.push((f(mid), n));
            }
        }
        // the dark corners to name (`beyond`), in frame units, placed clear of the chrome once it is laid out
        let corners: Vec<(Vec<[f32; 4]>, &str)> = beyond::of_world(w.index)
            .map(|a| {
                let pieces = a
                    .rects
                    .iter()
                    .map(|&r| {
                        let r = rect_of(r);
                        let (p, q) = (f([r[0], r[1]]), f([r[2], r[3]]));
                        [p[0], p[1], q[0], q[1]]
                    })
                    .collect();
                (pieces, a.name)
            })
            .collect();
        // the waypoint's distance under its diamond, while the player is in its world
        let waypoint = self.waypoints.get(&w.index).copied().filter(|&at| shows(at));
        if let (Some(at), Some((p, _)), true) = (waypoint, cx.player, cx.world == w.index) {
            let s = v.to_window(size, at);
            let r = view::waypoint_radius(size).0;
            names.push((f([s[0], s[1] + r * 2.8]), crate::focus::away(&format!("{:.0}", (p[0] - at[0]).hypot(p[2] - at[1])))));
        }
        // the group's, with whose it is (`group_waypoint`)
        if let (Some(g), Some((p, _)), true) = (group_mark, cx.player, cx.world == w.index) {
            let s = v.to_window(size, g.at);
            let r = view::waypoint_radius(size).0;
            let from = g.from.trim_end_matches(['\0', ' ']);
            names.push((f([s[0], s[1] + r * 2.8]), format!("{from}: {}", crate::focus::away(&format!("{:.0}", (p[0] - g.at[0]).hypot(p[2] - g.at[1]))))));
        }
        let world_name = self.names.names.get(w.index.max(0) as usize).copied().flatten().and_then(|n| word(n as i32)).unwrap_or_else(|| title_case(w.name.split('.').next().unwrap_or("")));
        let area = match player {
            Some((p, _)) => {
                let (c, r) = ((p[0] / CELL) as i32, (p[2] / CELL) as i32);
                cells::name(w.index, bounds, c, r).and_then(|n| word(n as i32)).map(|n| match word(cells::ninth(p[0], p[2], cx.origin)) {
                    Some(d) => format!("{n} ({d})"),
                    None => n,
                })
            }
            // another world (`places`): the area at the view's middle
            None => cells::name(w.index, bounds, (v.center[0] / CELL) as i32, (v.center[1] / CELL) as i32).and_then(|n| word(n as i32)),
        };
        let (built, of) = w.builder.progress();
        let mut c = chrome::Chrome {
            corners: [f([0.0, 0.0]), f([size.0 as f32, size.1 as f32])],
            // the Plane of Sky's isle the player stands on (`skyisles`): "Plane of Sky (Night Chain 1)"
            title: match (player.and_then(|(p, _)| crate::skyisles::place(w.index, p[0], p[1], p[2])), area) {
                (Some(isle), _) => isle,
                (None, Some(a)) => format!("{world_name}: {a}"),
                (None, None) => world_name,
            },
            names,
            progress: (built < of).then_some((built, of)),
            sheet,
            way: self.way,
            pointer,
            notice: opening.or_else(|| self.community.notice_now().map(str::to_string)),
            travel: self.travel,
            town: self.town.is_some(),
        };
        let fallback;
        let vui = match cx.vui {
            Some(v) => v,
            None => {
                fallback = vi::ui::Vui::new(words.cloned().unwrap_or_default(), Default::default(), Vec::new());
                &fallback
            }
        };
        // the isles' names clear of the chrome's panels and words (its legend, its title)
        if !sky_names.is_empty() {
            let panels = match font {
                Some(font) => chrome::footprint(&panel::UiPen { ui: &mut *ui, white, font, horse, vui, glyphs: Vec::new() }, &c),
                None => Vec::new(),
            };
            let h = font.map_or(16.0, |f| f.0);
            for (at, n) in sky_names {
                let half = font.map_or(0, |(_, fo)| ui.fonts[fo].string_width(&vi::ui::wide(&n))) as f32 / 2.0;
                let r = [at[0] - half, at[1] - h / 2.0, at[0] + half, at[1] + h / 2.0];
                if !panels.iter().any(|q| r[0] < q[2] && q[0] < r[2] && r[1] < q[3] && q[1] < r[3]) {
                    c.names.push((at, n));
                }
            }
        }
        // the dark corners' names in the middle of what is shown of them, clear of the chrome (`beyond`)
        if !corners.is_empty() {
            let panels = match font {
                Some(font) => chrome::footprint(&panel::UiPen { ui: &mut *ui, white, font, horse, vui, glyphs: Vec::new() }, &c),
                None => Vec::new(),
            };
            let h = font.map_or(16.0, |f| f.0);
            let window = [c.corners[0][0], c.corners[0][1], c.corners[1][0], c.corners[1][1]];
            for (pieces, n) in corners {
                let tw = font.map_or(0, |(_, fo)| ui.fonts[fo].string_width(&vi::ui::wide(n))) as f32;
                if let Some(at) = pieces.into_iter().find_map(|block| beyond::place(block, window, tw, h, &panels)) {
                    c.names.push((at, n.to_string()));
                }
            }
        }
        // where the chrome will go, for what keeps clear of it
        let footprint = match font {
                Some(font) => chrome::footprint(&panel::UiPen { ui: &mut *ui, white, font, horse, vui, glyphs: Vec::new() }, &c),
                None => Vec::new(),
            };
        // the names, then the group and the player over them, then the rest
        chrome::names(&mut l.assets.raster(ui), vui, &c, crate::settings::map_towns().then_some(w.index));
        // the markers (`markers`): the coach routes, the coaches' horses,
        // then the camps' badges over them, under the group and the player
        let camps: Vec<(Vec<usize>, [f32; 2])>;
        // what the words under the quests' marks keep clear of: the coaches first
        let mut taken: Vec<[f32; 4]> = Vec::new();
        {
            let (lo, hi) = ([-40.0, -40.0], [size.0 as f32 + 40.0, size.1 as f32 + 40.0]);
            let (on, off, half, shade) = view::route_dash(size);
            let mut pieces = Vec::new();
            for r in markers::routes_of(w.index).filter(|r| show.travel && shows(r.a) && shows(r.b)) {
                let lit = r.of(card);
                let (a, b) = (v.to_window(size, r.a), v.to_window(size, r.b));
                for (p, q) in markers::dashes(a, b, [lo[0], lo[1], hi[0], hi[1]], on, if lit { 0.0 } else { off }) {
                    pieces.push((f(p), f(q), lit));
                }
            }
            markers::draw_routes(ui, white, &pieces, half * k, shade * k);
            let inside = |p: [f32; 2]| p[0] >= lo[0] && p[1] >= lo[1] && p[0] <= hi[0] && p[1] <= hi[1];
            let (r, o) = view::horse_radius(size, v.scale > markers::COMPACT_FROM);
            for m in markers::of_world(w.index).filter(|&m| show.has(m) && shows(m.at())) {
                let p = v.to_window(size, m.at());
                match m {
                    markers::Marker::Coach(_) if inside(p) => {
                        let (q, e) = (f(p), (r + o) * k);
                        taken.push([q[0] - e, q[1] - e, q[0] + e, q[1] + e]);
                        markers::draw_horse(ui, white, horse, q, r * k, o * k);
                    }
                    markers::Marker::Port(_) if inside(p) => markers::draw_port(ui, white, f(p), r * k * 0.85),
                    _ => {}
                }
            }
            camps = markers::camp_groups(w.index, v, size, show)
                .into_iter()
                .filter(|g| shows(markers::Marker::Camp(g[0]).at()))
                .map(|g| {
                    let p = v.to_window(size, markers::Marker::Camp(g[0]).at());
                    (g, p)
                })
                .collect();
            if let Some(font) = font {
                let near: Vec<(Vec<usize>, [f32; 2])> = camps.iter().filter(|(_, p)| inside(*p)).map(|(g, p)| (g.clone(), f(*p))).collect();
                markers::draw_camps(ui, white, font, &near, v.scale);
            }
            // the community's pins (`community`) over the camps
            let pins: Vec<(community::Kind, [f32; 2])> = self
                .community
                .of_world(w.index)
                .filter(|(_, m)| panel::Kind::Tips.on() && shows(m.at))
                .map(|(_, m)| (m.kind, v.to_window(size, m.at)))
                .filter(|(_, p)| p[0] >= lo[0] && p[1] >= lo[1] && p[0] <= hi[0] && p[1] <= hi[1])
                .map(|(k, p)| (k, f(p)))
                .collect();
            let (r, o) = view::pin_radius(size, v.scale > markers::COMPACT_FROM);
            community::draw_pins(ui, white, &pins, r * k, o * k);
        }
        // the towns' names over them, the biggest first, clear of the
        // player's arrow, the chrome and the map's own names (a town the map
        // names itself is left to it)
        let quest_rects: Vec<[f32; 4]> = self
            .quests
            .of_world(w.index)
            .filter(|(_, m)| quests::drawn(m.kind) && shows([m.x, m.z]))
            .map(|(_, m)| {
                let p = f(v.to_window(size, [m.x, m.z]));
                let (r, o) = view::quest_radius(size);
                let e = (r + o * 2.0) * k;
                // (and the word under one to take)
                let under = if m.kind == 1 { font.map_or(0.0, |f| f.0 * markers::WORD_SIZE) } else { 0.0 };
                [p[0] - e, p[1] - e, p[0] + e, p[1] + e + under]
            })
            .collect();
        let mut town_rects: Vec<[f32; 4]> = Vec::new();
        if let (true, Some((h, fo))) = (crate::settings::map_towns(), font) {
            let t = markers::name_scale(v.scale);
            let pad = [3.0 * t, 1.0 * t];
            let mut obstacles: Vec<[f32; 4]> = c
                .names
                .iter()
                .map(|(p, n)| {
                    let w = ui.fonts[fo].string_width(&vi::ui::wide(n)).max(0) as f32;
                    [p[0] - w / 2.0, p[1] - h / 2.0, p[0] + w / 2.0, p[1] + h / 2.0]
                })
                .collect();
            obstacles.extend_from_slice(&footprint);
            obstacles.extend_from_slice(&quest_rects);
            if let Some((p, _)) = player {
                let at = f(v.to_window(size, [p[0], p[2]]));
                let (r, o) = view::marker_radius(size);
                let e = (r + o) * k * 1.25;
                obstacles.push([at[0] - e, at[1] - e, at[0] + e, at[1] + e]);
            }
            // a town the map names itself is left to that name, in its colour
            // (`markers::area_color`)
            let cands: Vec<(usize, [f32; 2], [f32; 2])> = markers::towns_of(w.index)
                .filter(|(_, town)| shows(town.at) && !c.names.iter().any(|(_, n)| markers::same_name(n, town.name) && markers::area_color(w.index, n).is_some()))
                .map(|(i, town)| {
                    let width = ui.fonts[fo].string_width(&vi::ui::wide(town.name)).max(0) as f32 * t;
                    (i, f(v.to_window(size, town.at)), [width + pad[0] * 2.0, h * t + pad[1] * 2.0])
                })
                .collect();
            let gap = view::name_gap(size, v.scale > markers::COMPACT_FROM) * k;
            let (bw, bh) = (view::badge_room(size).0 * 0.5 * k, view::badge_room(size).1 * 0.6 * k);
            let badges: Vec<[f32; 4]> = camps.iter().map(|(_, p)| f(*p)).map(|p| [p[0] - bw, p[1] - bh, p[0] + bw, p[1] + bh]).collect();
            let placed = markers::place_names(&cands, gap, &obstacles, &badges, [c.corners[0][0], c.corners[0][1], c.corners[1][0], c.corners[1][1]]);
            markers::draw_towns(ui, white, fo, &placed, t, pad);
            town_rects.extend(placed.iter().map(|(_, r)| *r));
        }
        // the community markers' names in close (`community`), as the towns'
        // are, clear of them too
        if let (true, true, Some((h, fo))) = (panel::Kind::Tips.on(), v.scale < markers::NAMES_FROM, font) {
            let t = markers::name_scale(v.scale);
            let pad = [3.0 * t, 1.0 * t];
            let mut obstacles: Vec<[f32; 4]> = c
                .names
                .iter()
                .map(|(p, n)| {
                    let w = ui.fonts[fo].string_width(&vi::ui::wide(n)).max(0) as f32;
                    [p[0] - w / 2.0, p[1] - h / 2.0, p[0] + w / 2.0, p[1] + h / 2.0]
                })
                .collect();
            obstacles.extend_from_slice(&footprint);
            obstacles.extend_from_slice(&town_rects);
            if let Some((p, _)) = player {
                let at = f(v.to_window(size, [p[0], p[2]]));
                let (r, o) = view::marker_radius(size);
                let e = (r + o) * k * 1.25;
                obstacles.push([at[0] - e, at[1] - e, at[0] + e, at[1] + e]);
            }
            let (r, _) = view::pin_radius(size, false);
            let mut names = Vec::new();
            let cands: Vec<(usize, [f32; 2], [f32; 2])> = self
                .community
                .of_world(w.index)
                .filter(|(_, m)| shows(m.at))
                .map(|(_, m)| {
                    names.push(m.name.clone());
                    // (as `community::draw_names` draws it)
                    let width = lang::plain(|| ui.fonts[fo].string_width(&vi::ui::wide(&m.name))).max(0) as f32 * t;
                    (names.len() - 1, f(community::head(v.to_window(size, m.at), r)), [width + pad[0] * 2.0, h * t + pad[1] * 2.0])
                })
                .collect();
            let placed = markers::place_names(&cands, r * k * 1.6, &obstacles, &[], [c.corners[0][0], c.corners[0][1], c.corners[1][0], c.corners[1][1]]);
            community::draw_names(ui, white, fo, &placed, &names, t, pad);
        }
        // the quest marks (`quests`) over the markers and the towns' names,
        // under the group and the player; the quests to take first, so a step
        // of the player's own ("?") is drawn over a "!" beside it
        let (lo, hi) = ([-40.0, -40.0], [size.0 as f32 + 40.0, size.1 as f32 + 40.0]);
        let mut marks: Vec<quests::Shown> = self
            .quests
            .of_world(w.index)
            .filter(|(_, m)| quests::drawn(m.kind) && shows([m.x, m.z]))
            .map(|(_, m)| (m.kind, m.later(), m.repeat(), v.to_window(size, [m.x, m.z])))
            .filter(|(_, _, _, p)| p[0] >= lo[0] && p[1] >= lo[1] && p[0] <= hi[0] && p[1] <= hi[1])
            .map(|(kind, later, repeat, p)| (kind, later, repeat, f(p)))
            .collect();
        // the pictures first, under every letter, then the quests to take,
        // those for later under them
        marks.sort_by_key(|&(kind, later, _, _)| (!quests::pictured(kind), kind != 1, !later));
        let (r, o) = view::quest_radius(size);
        // marks of one look that would cover one another are one, with how many
        // quests there are there
        let counts: Vec<([f32; 2], usize)> = {
            let mut kept: Vec<(quests::Shown, usize, Vec<net::session::QuestSide>)> = Vec::new();
            for m in marks {
                let of = self.quests.of_world(w.index).find(|(_, q)| q.kind == m.0 && f(v.to_window(size, [q.x, q.z])) == m.3).map(|(_, q)| q);
                let n = of.map_or(1, |q| q.quests.len().max(1));
                // whose the quests to take are; the player's own are its already
                let sides: Vec<net::session::QuestSide> = of.filter(|q| q.kind == 1).map(|q| q.quests.iter().map(|q| q.side).collect()).unwrap_or_default();
                let e = (r + o * 2.0) * 2.0 * k;
                match kept.iter_mut().find(|(q, _, _)| (q.0, q.1, q.2) == (m.0, m.1, m.2) && (q.3[0] - m.3[0]).abs() < e && (q.3[1] - m.3[1]).abs() < e) {
                    Some(q) => {
                        q.1 += n;
                        q.2.extend(sides);
                    }
                    None => kept.push((m, n, sides)),
                }
            }
            // the words first, so that no mark beside one is under it
            if let Some(font) = font {
                for (m, _, sides) in &kept {
                    if let Some((word, color)) = quests::sides_words(sides.iter().copied()) {
                        markers::draw_word(ui, white, font, [m.3[0], m.3[1] + (r + o * 2.0) * k], &word, color, &mut taken);
                    }
                }
            }
            let shown: Vec<quests::Shown> = kept.iter().map(|q| q.0).collect();
            quests::draw_marks(ui, &l.assets, vui, white, &shown, r * k, o * k);
            kept.into_iter().map(|(m, n, _)| (m.3, n)).collect()
        };
        if let Some(font) = font {
            for (p, n) in counts {
                markers::draw_count(ui, white, font, [p[0] + r * k + 1.0, p[1] - r * k], n);
            }
        }
        // the group's members, their compass colours (1 green, 2 blue, 3 cyan, the rest yellow)
        for (pos, index) in group.iter().filter(|(p, _)| shows([p[0], p[2]])) {
            let p = v.to_window(size, [pos[0], pos[2]]);
            let color = match index {
                1 => [0.0, 1.0, 0.0, 1.0],
                2 => [0.2, 0.4, 1.0, 1.0],
                3 => [0.0, 1.0, 1.0, 1.0],
                _ => [1.0, 1.0, 0.0, 1.0],
            };
            let (r, o) = view::member_radius(size);
            solid(&mut *ui, [p[0] - r - o, p[1] - r - o, p[0] + r + o, p[1] + r + o], OUTLINE);
            solid(&mut *ui, [p[0] - r, p[1] - r, p[0] + r, p[1] + r], color);
        }
        // the target (`Context::target`, □'s and Suggest's spot while the map
        // follows the player): a white ring round it, as the minimap rings it
        if let Some(t) = target.filter(|&t| shows(t)) {
            let p = v.to_window(size, t);
            let (r, o) = view::member_radius(size);
            let (rr, th) = (r * 2.4, o.max(1.0));
            for (grow, color) in [(o, OUTLINE), (0.0, [1.0; 4])] {
                let (a, t) = (rr + grow, th + grow * 2.0);
                for e in [[p[0] - a, p[1] - a, p[0] + a, p[1] - a + t], [p[0] - a, p[1] + a - t, p[0] + a, p[1] + a], [p[0] - a, p[1] - a, p[0] - a + t, p[1] + a], [p[0] + a - t, p[1] - a, p[0] + a, p[1] + a]] {
                    solid(&mut *ui, e, color);
                }
            }
        }
        // the list's row last taken or moved to: a white ring, wide enough for a
        // camp's badge
        if let Some((_, at)) = self.panel.sel.filter(|&(id, at)| !matches!(id, panel::Id::Filter(_)) && shows(at)) {
            let p = v.to_window(size, at);
            let ((w, h), o) = (view::badge_room(size), view::member_radius(size).1.max(1.0) * 1.5);
            let (x, y) = (w * 0.62, h * 0.8);
            for (g, color) in [(o * 0.6, OUTLINE), (0.0, [1.0; 4])] {
                for e in [[p[0] - x - g, p[1] - y - g, p[0] + x + g, p[1] - y + o + g], [p[0] - x - g, p[1] + y - o - g, p[0] + x + g, p[1] + y + g], [p[0] - x - g, p[1] - y - g, p[0] - x + o + g, p[1] + y + g], [p[0] + x - o - g, p[1] - y - g, p[0] + x + g, p[1] + y + g]] {
                    solid(&mut *ui, e, color);
                }
            }
        }
        // the waypoints, diamonds (`click`), under the player's marker: the
        // group's (`group_waypoint`) under the player's own
        for (at, color) in [(group_mark.map(|g| g.at), group_waypoint::COLOR), (waypoint, WAYPOINT)] {
            let Some(at) = at else { continue };
            let p = v.to_window(size, at);
            let (r, o) = view::waypoint_radius(size);
            for (rr, color) in [(r + o * 1.5, OUTLINE), (r, color)] {
                let d = [[p[0], p[1] - rr], [p[0] + rr, p[1]], [p[0], p[1] + rr], [p[0] - rr, p[1]]].map(f);
                ui.push(Quad { tex: white, blend: 3, pos: d, uv: [[0.5, 0.5]; 4], color, clip: None });
            }
        }
        // the middle, where □ puts the waypoint, once the map is panned off
        // the player (for a pad: a mouse or a finger points at the place)
        if !self.follow && !cx.keyboard {
            let m = [size.0 as f32 / 2.0, size.1 as f32 / 2.0];
            let (r, o) = view::waypoint_radius(size);
            let (arm, half) = (r * 1.4, o * 0.75);
            for (grow, color) in [(o, OUTLINE), (0.0, chrome::NAME)] {
                solid(&mut *ui, [m[0] - arm - grow, m[1] - half - grow, m[0] + arm + grow, m[1] + half + grow], color);
                solid(&mut *ui, [m[0] - half - grow, m[1] - arm - grow, m[0] + half + grow, m[1] + arm + grow], color);
            }
        }
        // the player: the HUD's size at every zoom (`view::marker_radius`)
        if let Some((p, h)) = player {
            let at = v.to_window(size, [p[0], p[2]]);
            let (r, o) = view::marker_radius(size);
            for (rr, color) in [(r + o, OUTLINE), (r, MARKER)] {
                let d = view::dart(at, h, rr).map(f);
                ui.push(Quad { tex: white, blend: 3, pos: d, uv: [[0.5, 0.5]; 4], color, clip: None });
            }
        }
        // the card of the quest mark or the marker under the pointer, over the
        // rest but the chrome (between the chrome's title and its legend)
        let band = chrome::clear_band(&footprint, c.corners);
        let left = c.corners[0][0] + if c.sheet.is_some() { panel::width(self.way) + 6.0 } else { 0.0 };
        let win = [[left, band[0]], [c.corners[1][0], band[1]]];
        if let Some(m) = quest.and_then(|i| self.quests.marks.get(i)) {
            markers::draw_lines_card(ui, &l.assets, vui, white, quests::card(m), f(v.to_window(size, [m.x, m.z])), win);
        } else if let Some(m) = shared.and_then(|i| self.community.marks.get(i)) {
            let r = view::pin_radius(size, v.scale > markers::COMPACT_FROM).0;
            markers::draw_lines_card(ui, &l.assets, vui, white, m.card(), f(community::head(v.to_window(size, m.at), r)), win);
        } else if let Some(m) = card {
            // a camp drawn with others: what is there
            let group = match m {
                markers::Marker::Camp(i) => camps.iter().find(|(g, _)| g.len() > 1 && g.contains(&i)),
                _ => None,
            };
            let (lines, p) = group.map_or_else(|| (m.card(), v.to_window(size, m.at())), |(g, p)| (markers::group_card(g), *p));
            markers::draw_lines_card(ui, &l.assets, vui, white, lines, f(p), win);
        }
        if let Some(font) = font {
            let mut pen = panel::UiPen { ui: &mut *ui, white, font, horse, vui, glyphs: Vec::new() };
            let (buttons, shown) = chrome::draw(&mut pen, &c);
            let glyphs = pen.glyphs;
            (self.buttons, self.panel.shown) = (buttons, shown);
            let mut r = l.assets.raster(ui);
            for (g, at) in glyphs {
                vui.blit(&mut r, g, at);
            }
            self.glyphs = r.glyphs;
        }
        // laid out against the window: cut to it, not to the frame
        for q in &mut ui.quads {
            q.clip = Some(WHOLE);
        }
    }

    /// The map over the frame, while it is up: its own pass into `target`
    /// (`depth` its depth buffer), laid out on a `window` window and drawn
    /// into a `size` target (the window's, or the Render Scale's frame).
    pub fn draw(&self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, window: (u32, u32), size: (u32, u32)) {
        let (true, Some(l)) = (self.open, self.layers.as_ref()) else { return };
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("map"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        l.map.draw(device, &mut pass, window);
        l.ui.draw(device, &mut pass, size);
    }

    /// The map's state (a shot's last lines, a report).
    pub fn describe(&self) -> String {
        let mut waypoints: String = self.waypoints.iter().map(|(w, p)| format!(", a waypoint in world {w} at ({:.0}, {:.0})", p[0], p[1])).collect();
        if let Some(g) = &self.group_mark {
            waypoints.push_str(&format!(", the group's waypoint from {} in world {} at ({:.0}, {:.0})", g.from, g.world, g.at[0], g.at[1]));
        }
        if !crate::settings::map_markers() {
            waypoints.push_str(", markers hidden");
        }
        if !crate::settings::map_towns() {
            waypoints.push_str(", town names hidden");
        }
        if !crate::settings::quest_markers() {
            waypoints.push_str(", quest marks hidden");
        } else if !self.quests.marks.is_empty() {
            waypoints.push_str(&format!(", {} quest marks", self.quests.marks.len()));
        }
        waypoints.push_str(&self.community.describe());
        match &self.world {
            Some(w) => format!("{}{}{waypoints}", w.builder.describe(), if self.open { ", up" } else { "" }),
            None => format!("map: no world{waypoints}"),
        }
    }
}

/// A frame's build time, `b`'s most or its share of a frame `dt` seconds
/// long, whichever is less (a frame counted no shorter than 1/240 s).
fn budget(b: (Duration, f32), dt: f32) -> Duration {
    b.0.min(Duration::from_secs_f32(dt.max(1.0 / 240.0) * b.1))
}

/// The tiles worth having for view `v` in a `size` window: the cells it
/// shows, nearest its middle first, while an overview texel would be more
/// than two pixels across.
/// The tiles let go past `limit` (`tile_limit`; their textures, to free): the least
/// lately wanted first, never one wanted this frame or the last (`frame`;
/// the asks stamp after the pictures are taken): the view's 40 and the
/// minimap's zones together could pass the limit, and a tile let go while on
/// screen was asked for again the next frame and made again, over and over,
/// the overview's coarse picture showing between (Heirloom 4565: a
/// 3440-wide window, the map grainy and a 1.2 s frame every 2 s).
fn let_go(tiles: &mut BTreeMap<usize, (usize, u64)>, frame: u64, limit: usize) -> Vec<usize> {
    let mut out = Vec::new();
    while tiles.len() > limit {
        let Some((&zi, &(t, used))) = tiles.iter().min_by_key(|(_, (_, used))| *used) else { break };
        if used + 1 >= frame {
            break;
        }
        tiles.remove(&zi);
        out.push(t);
    }
    out
}

fn wanted_tiles(cells: &cells::Cells, v: View, size: (u32, u32)) -> Vec<usize> {
    if v.scale > TILE_SCALE {
        return Vec::new();
    }
    let s = v.shown(size);
    let mut out: Vec<(f32, usize)> = (0..cells.len())
        .filter_map(|cell| {
            let zi = cells.zone_at[cell]?;
            let r = cells.rect(cell);
            if r[2] < s[0] || r[0] > s[2] || r[3] < s[1] || r[1] > s[3] {
                return None;
            }
            let (dx, dz) = ((r[0] + r[2]) / 2.0 - v.center[0], (r[1] + r[3]) / 2.0 - v.center[1]);
            Some((dx * dx + dz * dz, zi))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().take(tile_limit(size)).map(|(_, zi)| zi).collect()
}

/// How a keyboard key works the map while it is up, by its name (the
/// viewer's: the cursor block, Home, Page Up and Down by name, a character
/// as itself in lower case, and "escape", "backspace", "enter", "space"):
/// the pad's key it is, and how: `Press::Once` on a press, `Press::Step` on
/// each press and repeat, `Press::Held` while it is down.
pub fn keyboard(name: &str) -> Option<(i32, Hold)> {
    Some(match name {
        // X: the markers shown or hidden; T: the towns' names
        "x" => (KEY_MARKERS, Hold::Once),
        "t" => (KEY_TOWNS, Hold::Once),
        "escape" | "backspace" => (key::TRIANGLE, Hold::Once),
        // M: the world's view from the town's map (Town Map First), else
        // closed as Escape closes it
        "m" => (KEY_M, Hold::Once),
        "space" | "enter" | "home" => (KEY_FIND, Hold::Once),
        // Q is the keyboard's □ (`binds`' "talk" row): the waypoint, held
        // the group's (its release counts, `Map::square_key`)
        "q" => (key::SQUARE, Hold::Held),
        // O: the group's waypoint at once (`binds`' "map_group_waypoint" row;
        // G was its key till the attack took G, 2026-11-09)
        "o" => (KEY_GROUP, Hold::Once),
        // J (the journal's letter): the quests' kinds
        "j" => (KEY_QUESTS, Hold::Once),
        // N is L3: a community marker suggested (`community`)
        "n" => (key::L3, Hold::Once),
        // P: the list of places (`places`)
        "p" => (KEY_PLACES, Hold::Once),
        // L: the camp level filter (petition 3889)
        "l" => (KEY_LEVEL, Hold::Once),
        // H: the list beside the map; F: its search
        "h" => (KEY_LIST, Hold::Once),
        "f" | "/" => (KEY_SEARCH, Hold::Once),
        "+" | "=" | "pageup" => (KEY_IN, Hold::Step),
        "-" | "_" | "pagedown" => (KEY_OUT, Hold::Step),
        "up" | "w" => (KEY_PAN, Hold::Held),
        "down" | "s" => (KEY_PAN + 1, Hold::Held),
        "left" | "a" => (KEY_PAN + 2, Hold::Held),
        "right" | "d" => (KEY_PAN + 3, Hold::Held),
        _ => return None,
    })
}

/// The d-pad held on the list: seconds to its second row, and between the rest.
const STEP_FIRST: f32 = 0.35;
const STEP_NEXT: f32 = 0.09;

/// How a keyboard key acts (`keyboard`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    Once,
    Step,
    Held,
}

impl Map {
    /// A list is up in the rows' place: the places, the quests' kinds or More.
    fn menu_up(&self) -> bool {
        self.places.open || self.quest_list.open || self.panel.more.is_some()
    }

    /// A key typed into the search: a letter, Space, Backspace; Enter takes the
    /// row selected, else the first, the arrows move through them, Escape lets
    /// the search go. Whether it was the search's.
    fn type_key(&mut self, name: &str) -> bool {
        const MOST: usize = 24;
        let mut words = self.panel.search.clone();
        match name {
            "escape" => {
                self.panel.typing = false;
                self.search(String::new());
            }
            "enter" => {
                self.panel.typing = false;
                self.take_row(self.panel.selected().unwrap_or(0));
            }
            "up" => self.step_row(-1),
            "down" => self.step_row(1),
            "backspace" => {
                words.pop();
                self.search(words);
            }
            "space" | " " => {
                words.push(' ');
                self.search(words);
            }
            n if n.chars().count() == 1 => {
                if words.chars().count() < MOST {
                    words.push_str(n);
                    self.search(words);
                }
            }
            _ => {}
        }
        true
    }

    /// A keyboard key by name (`keyboard`), pressed or let go, `repeat` when
    /// the system repeats it: the map's key, as it acts.
    pub fn keyboard_key(&mut self, name: &str, down: bool, repeat: bool) {
        if down && self.panel.typing && self.type_key(name) {
            return;
        }
        // Escape lets a search go before the map
        if down && matches!(name, "escape" | "backspace") && !self.panel.search.is_empty() && !self.menu_up() {
            return self.search(String::new());
        }
        match keyboard(name) {
            // a list up in the rows' place takes the arrows and Enter
            Some((k, _)) if self.menu_up() && (k == KEY_FIND || k == KEY_PAN || k == KEY_PAN + 1) => {
                let k = if k == KEY_FIND { key::CROSS } else { [key::UP, key::DOWN][(k - KEY_PAN) as usize] };
                if k != key::CROSS || !repeat {
                    self.key(k, down);
                }
            }
            Some((k, Hold::Once)) if down && !repeat => {
                self.key(k, true);
            }
            Some((k, Hold::Step)) if down => {
                self.key(k, true);
            }
            Some((k, Hold::Held)) if !repeat => {
                self.key(k, down);
            }
            _ => {}
        }
    }
}

/// Whether frame point `f` (the HUD's own, before its left side moves out
/// in a wide window or its top up a tall one) is on the compass's rose (`DrawCompass`: 44 pixels
/// across about (39, 54)), which a click or a tap opens the map from.
pub fn on_compass(f: [f32; 2]) -> bool {
    (f[0] - 39.0).powi(2) + (f[1] - 54.0).powi(2) <= 22.0 * 22.0
}

/// What the player's dart on the minimap and the map turns with (Extended >
/// Map's Map Pointer; petition 1848, "minimap pointer should turn the way you
/// move the camera when looking around. similar to the way the compass
/// moves"): the way the character faces (the walk's heading, as it always
/// was), or the way the camera looks (the eye's heading, the compass's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pointer {
    #[default]
    Facing,
    Camera,
}

impl Pointer {
    pub fn other(self) -> Pointer {
        match self {
            Pointer::Facing => Pointer::Camera,
            Pointer::Camera => Pointer::Facing,
        }
    }

    /// Its name on the Extended page.
    pub fn name(self) -> &'static str {
        match self {
            Pointer::Facing => "Facing",
            Pointer::Camera => "Camera",
        }
    }

    /// Its word in `client.opt`'s line.
    pub fn key(self) -> &'static str {
        match self {
            Pointer::Facing => "facing",
            Pointer::Camera => "camera",
        }
    }

    pub fn from_key(k: &str) -> Option<Pointer> {
        match k {
            "facing" => Some(Pointer::Facing),
            "camera" => Some(Pointer::Camera),
            _ => None,
        }
    }

    /// The dart's heading: `facing` (the walk's) or `camera` (the eye's, the
    /// compass's), by this choice.
    pub fn heading(self, facing: f32, camera: f32) -> f32 {
        match self {
            Pointer::Facing => facing,
            Pointer::Camera => camera,
        }
    }
}

/// The heading the player's dart is drawn at this frame (`Context::player`),
/// by Map Pointer (`settings::map_pointer`): each window's own walk and camera.
pub fn pointer_heading(facing: f32, camera: f32) -> f32 {
    crate::settings::map_pointer().heading(facing, camera)
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
}

/// Where the map reads zones it draws: natively the disc on a thread of its
/// own, in a page the page's reads (`stream::source_for`).
/// What a frame makes again of the map (`Map::frame`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Renew {
    /// the layers: the art swapped (F9, `era`) since they were made, so the
    /// chrome (UI.CSF's art, ArialUI) is made in the library's view now; the
    /// world's pictures were on them and go with them
    layers: bool,
    /// the world's map begun: a world first, another file, the same file off
    /// the other disc (Tunaria off the 2002 disc is another map, its own
    /// cache), or its pictures gone with the layers
    world: bool,
    /// where the map was looking kept: the same world's file (the same ground)
    keep_view: bool,
}

/// `Renew` for a frame: the layers' view (`None`: not made yet), the
/// library's view, the world mapped (its file and disc), and the world in
/// the library now.
fn renew(layers: Option<esf::Era>, view: esf::Era, mapped: Option<(&str, esf::Era)>, name: &str, era: esf::Era) -> Renew {
    let swapped = layers.is_some_and(|l| l != view);
    let world = swapped || mapped.is_none_or(|(n, e)| n != name || e != era);
    let keep_view = world && mapped.is_some_and(|(n, _)| n == name);
    Renew { layers: swapped, world, keep_view }
}

fn source(lib: &esf::Library) -> Option<Box<dyn crate::stream::ZoneSource>> {
    if !lib.is_deferred(WORLD_FILE) {
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    {
        crate::stream::source_for(lib, WORLD_FILE)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // off the disc the world came off (`era`: Tunaria off the 2002 disc)
        let name = lib.files[WORLD_FILE].0.clone();
        let image = crate::era::image_of(lib.era_of(WORLD_FILE))?;
        let z = crate::stream::FileZones::open(std::path::Path::new(&image), &name)?;
        Some(Box::new(build::ThreadZones::new(Box::new(z))))
    }
}

#[cfg(test)]
mod tests;

/// A map without a GPU for the tests here and beside it (`play`'s pointer).
#[cfg(test)]
pub mod testing {
    use super::*;

    /// Tunaria's layout: a zone a 2,000 square, x 2,000..28,000, z 0..34,000.
    pub fn tunaria() -> Vec<[f32; 4]> {
        (0..17).flat_map(|r| (1..14).map(move |c| [c as f32 * CELL, r as f32 * CELL, (c + 1) as f32 * CELL, (r + 1) as f32 * CELL])).collect()
    }

    pub const FREEPORT: [f32; 2] = [25300.0, 15200.0];

    /// A map up over Tunaria (`gWorldInfo` 0) in a `size` window, its view
    /// made on the player at Freeport.
    pub fn up(size: (u32, u32)) -> Map {
        let mut m = Map {
            world: Some(World { name: "TUNARIA.ESF".into(), era: esf::Era::Frontiers, index: 0, builder: Builder::new(WORLD_FILE, &tunaria(), None, None), overview: None, tiles: BTreeMap::new(), made: Instant::now(), view: None }),
            size,
            ..Default::default()
        };
        m.show();
        m.steer(size, 0.0, [0.0; 4], Some(FREEPORT));
        m
    }
}
