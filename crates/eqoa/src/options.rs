//! The options: `VIGameOptions` (the settings the Options window shows; the
//! login half of the record is not kept here) and `VIWndOptions`, the window
//! the start menu's Options opens: a menu of Game, Interface, Sound and Save
//! Changes, each page a list of rows whose value left and right change.
//! Camera, pitch, volumes, output, battle music and the soft keyboard change
//! as they are moved; Faction Messages, Loot Messages, Auto Attack and
//! Vibration only once saved. Save asks first (`VIWndMessage`), shows
//! "Saving..." for four frames, keeps them (`SaveOptions`: the card's
//! `game.opt`, here `settings::save`) and applies; Triangle on the menu puts
//! every setting back as it was and applies.
//!
//! The client's own on the game's Interface page: Profanity Filter under its
//! rows (a GM's petition 1490), Off, Medium (only racial slurs) or
//! High (petition 1625), High by default as the game is at every login; it is the server's filter of what the player hears, told to a
//! server that asks for it (go-eqoa-server's 0x7E60,
//! `Session::agree_profanity_filter`), taken by Save Changes and put back by
//! Triangle as an Extended row is.
//!
//! Its Game page is the game's three rows: the client's Mercenary Numbers,
//! a fourth there from 2026-11-28, went with every other mercenary row to
//! Extended's Mercenaries folder on 2026-12-09 (jibrish: "put mercenary menu
//! options in a new mercenary menu under options > extended"), listed where
//! the server has mercenaries (go-eqoa-server's 0x7E5B heard, `mercs_here`):
//! Visibility (Others' Mercs, Group Mercs and Raid Mercs, whether those mercs
//! are drawn in the world, `Play::merc_hidden`; Merc Names; Mercs in Raid
//! List) and Numbers & DPS Meter (Mercenary Numbers, the merc's two number
//! colours, Hide in DPS Meter, Own DPS Meter Rows).
//!
//! The client's own, beside the game's: an Extended row between Sound and
//! Save Changes (the menu a row longer), its words the client's (no
//! WORDS.TXT entry). It opens a menu of its own over the options menu, drawn
//! as that one is, of four groups (a GM's petitions 1631 and 1634,
//! 2026-11-11: `GROUPS`): Graphics (Video, World, Lighting, Characters,
//! natively Textures, Weather), UI (HUD, HUD Layout, Name Plates, Map, Number Colors,
//! Merc Colors, DPS Meter, Chat, Chat Tabs, Minimap Colors), Other (General, Combat,
//! Camera, natively Sound, Movement, Settings Transfer), Touch Controls (Size & Look, Layout: every row of the touch
//! screen's pad, a GM's petition 2084) and the Multi-boxing
//! settings. A group opens a menu of its
//! categories in the place of the groups' (`CATEGORIES`), the Multi-boxing
//! settings, a group of one, its page at once. Longer category pages take
//! the menu's place so all their rows fit (`MENU_MOST`). The rows by the
//! categories they were on before the groups
//! (where a row went since is said in `ALL_CATEGORIES`):
//! - Video: Display (natively: Window or Full Screen, the window's own as
//!   F11 and Alt+Enter toggle it, `display`: it changes at once and stays,
//!   kept with the window's place, and Triangle leaves it), Brightness (a
//!   slider, `settings::curve`), Frame Rate (30, 60 or the display's,
//!   `settings::frame_due`), VSync (natively: a frame shown only at the
//!   display's refresh, or at once; `settings::vsync`, the surface's present
//!   mode in `viewer`) and Loading Screens
//!   (Longer: a long trip's loading screen up at least a second, as a PS2's
//!   disc read keeps it; Instant: down as soon as the place is in,
//!   `loading::Screen::hold_far`); Field of View (2026-11-27, Heirloom
//!   petition 3336: a slider and its number, 45 to 95 degrees up the
//!   height in fives, the game's 55 by default, `walker::Walker::view`);
//! - World (the user's, 2026-10-25): Fog (a slider: the game's distance fog
//!   and far plane in the middle, off at the left, thicker to the right,
//!   `fog`), Mipmaps (On, the game's: the textures' mip levels sampled by
//!   depth as the GS samples them, `render::gs_lod_k`; Off: the base level
//!   alone, `render::set_mipmaps`), Flora (a slider and its number since
//!   2026-11-15, the owner's "like we have a slider for fog": the share of
//!   the plants the game grows round the camera that is drawn, 100, the
//!   game's, to 0, none, in tens, `flora::kept`; On or Off before),
//!   Environment (a slider and its number, as Flora's: the effect volumes,
//!   ground fog, dust, leaves, light shafts and flocks, `fx`, 100 as the game
//!   draws them, below their fans fainter and fewer of a flock's birds, 0
//!   none), Ground Fog (PS2, the game's look: the effect
//!   volumes' fog blended as the GS blends it into the PS2's 16-bit frame,
//!   `render::fog16`; Exact: at eight bits a channel, a brighter cloud) and
//!   Art (Frontiers' or the 2002 disc's, `era`,
//!   as F9 swaps it: drawn as it moves, the 2002 disc asked for the first
//!   time), Item Art (Match World, Frontiers or Pre-Frontiers: armour, robes,
//!   helms and item icons off either disc whatever Art draws, `era::dress`;
//!   what is held in hand is the same on both discs) and Improved Water (2026-12-07, the owner's: Off, the game's
//!   water; On, its surfaces rippled, glinting in the sun, reflecting the
//!   sky and what stands by them and fading at the shore, `render::water`,
//!   `water_surfaces`; the zones in built again with their water, one at a
//!   time, as zones stream in), Improved Sky (2026-12-08, the owner's: Off,
//!   the game's sky; On, the game's sky shaded, its distance fog in the
//!   sky's colour, a nearer layer of its clouds and more stars by night,
//!   `sky::improved`, `render::skyglow`, from the next frame);
//! - Lighting (2026-11-08): Dynamic Lighting (Off, the PS2's: the strip
//!   programs' light per vertex, the personal light the one point light;
//!   On: the light per fragment, and the fires, placed lights, spells and
//!   glowing weapons lighting what is round them, `lights`, `render::lit`),
//!   Personal Light (2026-12-08, players' tickets: On, the game's light
//!   round the player's own character by night; Off, none under any
//!   lighting, every other light as it is, `Play::point_light`)
//!   and Sun Shadows (Off, the sun through everything as on a PS2; On, with
//!   Dynamic Lighting on: walls, roofs, trees, characters and hills casting
//!   shadows that move with the sun, `render::sunshadow`; on without it,
//!   the page says what they need),
//!   Light Shadows (2026-11-09: Off, the fires, the personal light and the
//!   spells lighting through everything; On, with Dynamic Lighting on: what
//!   stands between a surface and one of those lights casting a shadow
//!   away from it, as Sun Shadows' from the sun, `render::lightshadow`; on
//!   without it, the page says what they need), Shadow Distance (a slider
//!   and its number: how far out Sun Shadows and Light Shadows reach, the
//!   game's 250 to 1000 in 125s: the sun's cascades' far edge, and from the 8
//!   lights shadowed (4 in a page and on Android) to every light Dynamic
//!   Lighting draws, `render::Renderer::set_shadow_distance`),
//!   Ambient Occlusion (Off, the game's picture; On: the opaque scene's
//!   creases, corners and contacts darkened per pixel, `render::ao`),
//!   Particles (2026-11-09; PS2, the game's look: the particles of blend
//!   mode 3, the Red Swarming Death's swarm, the flies and stench of the
//!   rotting, smoke, blended as the GS blends them into the PS2's 16-bit
//!   frame, `render::Renderer::set_ps2_particles`, as Ground Fog's fog;
//!   Exact: at eight bits a channel, where many faint puffs pile up into a
//!   darker mass; here because World's page is full) and Spell Effects
//!   (2026-12-06, jibrish: a slider and its number, how many spell visuals
//!   play at once, the PS2's 24 to 96 in eights, 64 by default: 24 the
//!   game's own playbacks and particles; above it more of each, the
//!   player's own first, `spells::Spells::set_limit`, and a server that
//!   offers it told, `Play::agree_spell_effects`);
//! - Weather (2026-11-15, World's page full): Weather (a slider and its
//!   number: the share of the rain's and the snow's drops drawn and the
//!   splashes' brightness, 100, the game's, to 0 in tens,
//!   `weather::Weather::render`; the sky, the sound and the lightning the
//!   weather's own);
//! - Faction Tracker (2026-11-26, Heirloom petition 3216): Faction Tracker
//!   (Off by default; On, the faction picked in the faction window or by
//!   `/track faction` drawn on the HUD with its standing where the server
//!   offers it, `factiontrack`) and Faction Tracker Shows (Number, Bar, Both);
//! - Foliage (2026-11-26, Heirloom petition 3197; World's page full):
//!   Foliage Density (Retail, the game's radial flora; 2x or 3x, as many
//!   again a pass grown by the game's rule off seeds of their own, and that
//!   many more drawn, `vi::flora::System::density`) and Foliage Reacts (Off,
//!   the game's; On, the plants round a player or a creature leaning away
//!   from it and easing back, `flora::React`), Foliage Distance (2026-11-27,
//!   Heirloom petition 3356: Retail, the game's 40 units; 1.5x, 2x or 3x,
//!   2x the most in a page and on a phone, the field growing in over its
//!   outer quarter, `vi::flora::System::distance`);
//! - UI: Ability Bars (the game's 2, or 3 or 4: the HUD's quick menus and
//!   the spell book's slots, `hudmenu`), Stacked Spell Bars (2026-11-13,
//!   a player's ticket 1913, Off by default: On, on a computer, every bar shown
//!   as a row of five above the chat box at 95% with no name bar, in one
//!   column or two (HUD Layout's Spell Bar Layout), each slot a key on the
//!   Controls page; `hudmenu::Stacked`), Update Notices (one setting for
//!   every window: off, the game never asks to restart into a newer build,
//!   which starts the next time the game does; `update::asks`, and a page's
//!   Reload notice, `web/main.js`), Text (Sharp or Smooth: the game's font
//!   scaled to the window with even strokes, or filtered as the PS2 filters
//!   it, `render::ui::TextFilter`) and HUD (Nearest, the game's and the
//!   default; or Sharp: the 2D layer's other textures scaled with every texel
//!   as wide as every other, as Text's Sharp draws a font, at a cost,
//!   `render::ui::HudFilter`);
//! - HUD Layout (2026-11-11, the server owner's "lets add click to drag HUD
//!   UI elements and also reset button"): Move HUD (Off; On: once the menu is
//!   left, the HUD's pieces outlined and dragged with the mouse or a finger,
//!   a bar at the top with Lock and Reset, `hudlayout`; not kept, as it is a
//!   mode, and Triangle leaves it) and Reset HUD (Reset: every piece back
//!   where the game puts it at once, kept, by ✕, left or right); Spell Bar
//!   Layout (2026-11-18, the server owner's "stack 4 spell bars, or 2 columns
//!   of 2, side by side": Stacked, the default, or 2 Columns, how the Stacked
//!   Spell Bars stand with Ability Bars at 3 or 4, `hudmenu::Layout`; off
//!   where the server keeps the game's two bars); Utility Bar Layout (the
//!   same day: Upper Left, the default, or Below, where the item quick slots
//!   and the weapon sets stand while the spell bars are stacked,
//!   `hudmenu::UtilityLayout`; turned, the Utility Bars go where it puts
//!   them, a move of theirs forgotten; off with the stacked bars);
//! - Controller: Controller Focus (which controllers this window reads:
//!   Auto, Window, Pad 1 to 4 or Off, `input::pick`, kept for each window of
//!   the client open, `multibox`; what it reads now is said beside Back),
//!   Capture Controller (one setting for every window), and the touch
//!   screen's pad (`touch`; 2026-11-09, a GM's petition 1386): Touch
//!   Stick Size and Touch Button Size (sliders and their numbers: the sticks
//!   and the buttons, each 50 to 200% of the pad as it was in fives, drawn
//!   larger than it was only as far as the window has room, `touch::layout`;
//!   where it has none for the size asked the page says the size drawn), Touch
//!   Opacity (10 to 200% of its own in tens) and Touch Edge (how far in from
//!   the window's left and right edges it keeps, 0 to 10% of the window's
//!   shorter side); they took over Touch Pad Size (the whole pad's 50 to 100,
//!   which an older client.opt's line gives both sizes); and Move Touch Pad
//!   (off by default. In play, drag any stick or button, or pinch both sizes.
//!   Save commits the preview and locks the pad. Cancel discards it),
//!   Button Layout (Classic, or Bottom: Select and Start low between
//!   the sticks, `touch::Opts::low_start`, petition 2084) and Reset Touch Pad
//!   (the sizes, the edge and every move back, by ✕, left or right). Since
//!   2026-11-14 they are all Touch Controls' (Size & Look, Layout);
//! - Camera: Camera Distance (a slider: the follow orbit's zoom-out ceiling,
//!   8 to 50, `camstyle`), 3rd Person Turn Speed and 1st Person Turn Speed
//!   (stick and keyboard, each 25% to 300% of the game's speed,
//!   `camstyle::turn_speed`), Screen Shake and First Person Body (Off by
//!   default; On: the player's own arms, weapon and lower body drawn in
//!   first person, `play::fp_body_geometry`, Heirloom ticket 4021);
//! - VR (Early Alpha), on Windows, a warning always under its rows:
//!   VR Headset (Off by default; On, at a second press: the game in a VR
//!   headset from its next start, `vr`), View Lock, Voice Commands and Fill
//!   Window (On by default: the desktop window filled with the left eye's
//!   picture; Off: all of it, between black bars);
//! - VR Controls, on Windows: Snap Turn (Smooth, 30 Degrees by
//!   default, 45 Degrees: how far a push turns in it, `vr::snap`) and Turn
//!   Direction (Right Is Right by default, As in the Game: which way the
//!   camera's stick turns in it, `mouse::right_is_right`) and Motion
//!   Controllers (Right Hand by default, Left Hand, Off: the hand that
//!   points, `vr::hands`) and Spell Ring (On by default, `vr::ring`);
//! - Characters: Level of Detail (On: the game's levels of an LOD body; Off:
//!   its near level out to its off distance, `lod.rs`), NPC/PC Display (a
//!   slider and its number: the NPCs and players kept in view, the game's 24
//!   to 204 in eights, on a server that offers more) and NPC/PC View
//!   Distance (a slider and its number: how far they are drawn, the game's
//!   100 to 1000 in fifties, `lod::view_dist`, and looked for on a server
//!   that offers it; both told the server by `Play::agree_entity_view`, and
//!   in the world the legend says what this server gives while either is
//!   chosen), Name Distance (a slider and its number: how far from where
//!   the game's camera could be a name plate is drawn, the game's 22, then
//!   30 to 200 in tens, `play::PlateView`) and Overlapping Names (Hide, the
//!   game's: a name whose plate meets a nearer one's is not drawn; Show,
//!   every one, the nearest over the rest: `play::labels`), Shadows (On,
//!   the game's: the characters' blob shadows, `shadows`; Off: none; on
//!   World until Ground Fog took its row, 2026-10-30) and Feet on Slopes
//!   (On, by default since the owner's of 2026-11-26: a biped's legs fitted
//!   to the ground under each foot as drawn, `feet`; Off, the game's: the
//!   uphill foot in the hill) and Footprints (Off, the game's, by default;
//!   On: prints in sand and snow where the characters near walk,
//!   `footprints`);
//! - Sound: Sound in Background (one setting for every window: off, a window
//!   not in front is not heard, `audio::set_heard`) and natively Output
//!   Device (Default, the system's, followed when it changes, or a device
//!   the system lists, the default while it is not connected: `audio`'s
//!   `retarget`; its page says where the sound plays now);
//! - Textures, natively (2026-11-08): Texture Packs (Off, the game's: every
//!   texture its own; On: one a PCSX2 replacement pack in
//!   `textures/SLUS-20744/replacements` names drawn as the pack has it,
//!   `texpack`; its page says how many the packs hold, and where) and Dump
//!   Textures (Off; On: each texture made written to `textures/SLUS-20744/
//!   dumps` under the names PCSX2 gives it, and how many beside Back), each
//!   making every texture again as it moves; the `textures` folder is
//!   beside the program (2026-11-09; in the settings where the program's
//!   folder cannot be written to, which the page then says, and on
//!   Android), and on a computer Texture Folder (Open) shows it in the
//!   system's file manager, the page saying where it is
//!   (`texpack::open_folder`); Precache Textures (On by default; On: every file of a
//!   pack made ready in memory as the pack is read, within its budget, the
//!   zones' and what is drawn first, `texcache`), Pack Compression (Auto, a
//!   pack larger than the card's budget kept as BC7, the budget counted at 4
//!   GB at most; Off; On) and Rebuild
//!   Pack Cache (Rebuild: the disk cache's files taken away and the pack
//!   read anew);
//! - Map (2026-11-09, the user's "also add the map and quest helper we had in
//!   a former update"): Map (On: the client's own map on M and the compass's
//!   click, the minimap, the waypoints on the compass and the group's
//!   waypoint, `map`; Off: none of them, the game's own), Minimap (On: the
//!   map round the player under the quick menus, `map::mini`; N turns it
//!   too), Map Pointer (Facing: the player's dart on the minimap and the
//!   map turns with the way the character faces, as it always did; Camera:
//!   with the way the camera looks, as the compass turns, so swinging the
//!   camera standing still turns it; petition 1848, Facing by default),
//!   Minimap Scroll Frame (on HUD Layout's page, Map's being full; On: the minimap framed as the quick menu's
//!   scroll, its parchment round the map and a roller across its top and
//!   its bottom, the owner's of 2026-11-13; Off: the window's frame it had
//!   before, `map::mini::draw_scroll`), Map
//!   Markers (On: the map's XP camps and coaches, `map::markers`;
//!   the map's own X or ○ turns it too), Quest Helper (On: the quests' marks
//!   on the map and the minimap and their tracker, from a server that sends
//!   them, else the client's own guide, `questguide`, `map::quests`; Off:
//!   none, and no server asked for them) and Quest Tracker (On: the HUD's
//!   list of the quests under way, each step counted, under the minimap,
//!   `tracker`). Each but Map Pointer defaults to On; the Map and the Quest Helper Off are
//!   the game as it is without them;
//! - Number Colors (2026-11-09, the server owner's "we can add the number
//!   colors to extended menu"): Your Damage, Your Procs, Your Heals, Pet
//!   Damage, Pet Procs and Pet Heals, each Default (the game's own colour) or
//!   one of `numcolor::PALETTE`, its value drawn in it: the floating numbers of
//!   the player's own figures and its pet's in that colour, by what made them,
//!   where the server says (go-eqoa-server's tags, asked for while any row is
//!   not Default: `Session::agree_number_tags`); every row Default by default;
//! - Combat (2026-11-10, the server owner's "lets add dps meters, will work
//!   solo, group, raid"): DPS Meter (Off by default; On: the HUD's damage meter
//!   of the player's group under the quest tracker, where the server keeps one,
//!   `dpsmeter`, the server asked for it: `Session::agree_dps_meter`), DPS Meter
//!   Shows (Fight: the fight under way, or the last; Overall: every fight since
//!   the login; the panel's title and `/dps` turn it too) and Reset DPS Meter
//!   (Reset: the meter cleared and the server's fight under way dropped, by ✕,
//!   left or right, as Texture Folder opens; `dpsmeter::ask_reset`), the page
//!   saying when this server keeps no meter; Auto-Cast (2026-11-11: On, the
//!   quick bars' slots marked auto used by the client itself, `autocast`; Off,
//!   none) and Auto Target (Off by default; On: with no target or a dead one,
//!   the nearest creature fighting the player targeted); Weapon Swap Back (Off
//!   by default; On: a weapon set used again puts back what it took off, the
//!   server's, work board 1581: `gear::use_message`); Auto Weapon Swap (Off by
//!   default; On: an ability whose weapon the hands do not hold has the server
//!   take up the first weapon set that holds it, `Play::use_skill_tail`);
//! - Chat (2026-11-10, a GM's petition 1463: "This should be off by
//!   default for ps2 players and a toggle option"): Item Links (On by default:
//!   items linked from the inventory into the chat line, drawn purple in the
//!   chat box and opened in a window, `itemlink`, the server asked for them:
//!   `Session::agree_item_links`; Off: none, the server sends the plain names a
//!   PS2 gets), the page saying when this server has no links; Chat Always
//!   Shown (2026-11-13, a player's ticket 1914, Off by default: On, the chat box
//!   stays open at its five rows, the last lines in it, never sliding away);
//!   R2 Channel Switch (2026-11-18, the server owner's, Off by default: On,
//!   with R2 held the d-pad's left and right step the chat channel, Say,
//!   Group, Shout, Guild, `Play::chat_channel_step`, not the item links).
//! - Settings Transfer (2026-12-07, jibrish: "would it be possible to give
//!   players the option to import UI settings between clients / characters?",
//!   then "Build both"; `acctsettings`, Other's): Save to Account (this
//!   device's settings kept on the server for the account as PC, Controller or
//!   Touch, by ✕, left or right), Load from Account (left and right pick
//!   among the sets the account keeps, "PC - Dec 7"; ✕ once asks, ✕ again
//!   puts the set in place of the settings here, the graphics staying this
//!   device's), both "Not on this server" where no server offers it (a PS2's
//!   server, the title); Copy Settings Code (the options as text on the
//!   clipboard, no UI and no keys), Copy UI Code (the UI alone) and Copy
//!   Keybinds Code (the keys, buttons and macros alone; jibrish, 2026-12-08),
//!   natively the system's clipboard, in a page the browser's (Android has
//!   none, which the page says), and Paste Settings Code (the game's edit box
//!   for any of the codes, Enter loading it), in the world on any server. What was
//!   loaded is what Triangle on the menu puts back (`WndOptions::loaded`).
//! - Multi-boxing settings (2026-11-11, petition 1634): natively Slow in
//!   Background (On by default since 2026-12-08: a window not in front, or
//!   covered or minimised, draws at the game's 30 a second; Off: at its
//!   Frame Rate as in front, the default from 2026-11-11; each window's own,
//!   as Controller Focus is), then Controller Focus, Capture Controller and
//!   Sound in Background.
//! Triangle goes back a step: a page to its group's categories (a lone
//! category's to the groups), the categories to the groups, the groups to
//! the options menu. They change as they are moved, Triangle on the options
//! menu puts them back, and Save Changes keeps them with the game's
//! (`client.opt`).
//!
//! Auto Save Options (Other > General; a player's ticket 2002, 2026-11-13, Off
//! by default, the game's): On, every step back (a page to the menu, an
//! Extended page or menu up a step, the Controls and Macros pages) keeps what
//! was changed as Save Changes does, the game's, the client's and the keys
//! (`WndOptions::keep`), and Triangle on the options menu saves as Save
//! Changes' Yes does ("Saving...", then kept and applied) instead of putting
//! them back. It takes effect from the step back after it is turned.
//!
//! The client's own Controls page after it (`bindpage`): every key and
//! button of the default layout, moved by pressing the one to put there,
//! kept by Save Changes (`keys.opt`) and put back by Triangle as the rest.
//! Then its Macros page (`macropage`; the user, 2026-11-10: "lets also add
//! it as its own menu entry"): PCSX2's sixteen macros, kept and put back
//! with the keys. The menu's window has a row for each of the three (the
//! game's has seven rows; this one ten), its bottom where a nine-row one's
//! was, so the title's menu under it stays in view; the pages open where
//! the game's open, round the game's middle (`CENTER`).
//!
//! A pointer (`pointer`): a menu row is chosen at once; a page's row is
//! reached with up and down (a page knows which setting its row is only as
//! it draws, so left and right must wait for it), its label then steps its
//! value on, left or right of a value's middle (a slider's knob) is left or
//! right; the box's choices are taken at once.

#![allow(clippy::too_many_arguments)]

use crate::bindpage::ControlsPage;
use crate::macropage::MacrosPage;
use crate::pc_cursor;
use crate::pointer::{Hits, key, rows_rect};
use crate::settings::{BRIGHTNESS_STEPS, CAMERA_MAX, CAMERA_MIN, CAMERA_STEP, ClientOptions, ENTITY_SLOTS_GAME, ENTITY_SLOTS_MAX, ENTITY_SLOTS_STEP, ENTITY_VIEW_GAME, ENTITY_VIEW_MAX, ENTITY_VIEW_STEP, Focus, FrameRate, HUD_SCALE_MAX, HUD_SCALE_MIN, NAME_DISTANCE_GAME, NAME_DISTANCE_MAX, NAMEPLATE_MIN, SHADOW_DISTANCE_GAME, SHADOW_DISTANCE_MAX, SHADOW_DISTANCE_STEP, TOUCH_EDGE_MAX, TOUCH_EDGE_STEP, TOUCH_OPACITY_MAX, TOUCH_OPACITY_MIN, TOUCH_OPACITY_STEP, TOUCH_SIZE_MAX, TOUCH_SIZE_MIN, TOUCH_SIZE_STEP, TURN_MAX, TURN_MIN, TURN_STEP};
use vi::fpu::{Ee, F};
use vi::ui::{Raster, UI_COLORS, Vui, Window, wide};

/// `VIGetFeatureFlags()`: 0x300 in every live game (0x100 the eight songs
/// and Random, 0x200 Vibration).
const FEATURES: u32 = 0x300;

/// `VIGameOptions`' settings, by the Options window's labels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameOptions {
    /// `m_language` (+0x04): the Battle Music track: 0 none, 1..8, 9 Random
    pub battle: u8,
    /// `m_x05`: Sound Output, 1 Stereo
    pub stereo: u8,
    /// `m_x06`: 3rd Person Camera, 0 Tether, 1 Follow
    pub follow: u8,
    /// `m_x07`: Camera Pitch Axis, 1 Inverted
    pub inverted: u8,
    /// `m_musicVolume` (+0x08): shown as Fx Volume, sound class 0
    pub fx_volume: F<Ee>,
    /// `m_effectVolume` (+0x0C): shown as Music Volume, sound class 1
    pub music_volume: F<Ee>,
    /// `m_x91`: Soft Keyboard, 1 Compact
    pub compact: u8,
    /// `m_x92`: no damage numbers while set
    pub no_damage: u8,
    /// `m_x93` / `m_x94`: faction / loot messages off while set
    pub no_faction: u8,
    pub no_loot: u8,
    /// `m_x95`: Auto Attack (a toggle, not held)
    pub auto_attack: u8,
    /// `m_x97`: Vibration
    pub vibration: u8,
}

impl Default for GameOptions {
    /// `SetDefaults`.
    fn default() -> Self {
        GameOptions {
            battle: if FEATURES & 0x100 != 0 { 9 } else { 0 },
            stereo: 1,
            follow: 0,
            inverted: 0,
            fx_volume: F::ONE,
            music_volume: F::ONE,
            compact: 0,
            no_damage: 0,
            no_faction: 0,
            no_loot: 0,
            // on from the start (the user, 2026-11-07: "make auto attack on by
            // default"): off, the attack button must be held, and a new player's
            // tap swings once and stops, which reads as a laggy server. CLIENT's
            // SetDefaults leaves it 0; a saved game.opt keeps its own
            auto_attack: 1,
            vibration: 1,
        }
    }
}

/// What the window asks of the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OptionsUp {
    /// `SetSoundClassVolume(class, v)`
    Volume(i32, F<Ee>),
    /// `SetOutputMode(stereo)`
    Output(bool),
    /// the Sound page's preview of the Battle Music choice (`m_music`):
    /// a track (0 silence), until `PreviewEnd`
    Preview(i32),
    PreviewEnd,
    /// `SetVisible(false)` and `ApplyOptions`
    Apply,
    /// Settings Transfer's row's ✕ (`acctsettings`): play's to do (in the
    /// world; nothing before it)
    Transfer(crate::acctsettings::Row),
}

/// `VIWndMessage`: a titled box of text and its choices, Yes/No here.
#[derive(Default)]
struct Message {
    title: Vec<u16>,
    text: Vec<u16>,
    prompt: i32,
    center: [i32; 2],
    width: i32,
    rows: i32,
    sel: i32,
    visible: bool,
    window: Window,
    /// the choices drawn (for a pointer)
    hits: Hits,
}

impl Message {
    /// A pointer at frame point `p`: a choice taken at once (✕).
    fn point(&mut self, p: [f32; 2]) -> Option<i32> {
        self.sel = self.hits.at(p)?;
        Some(key::CROSS)
    }

    /// `Setup(title, text, prompt, center, width)`.
    fn setup(&mut self, vui: &Vui, r: &mut dyn Raster, title: Vec<u16>, text: Vec<u16>, prompt: i32, center: [i32; 2], width: i32) {
        self.title = title;
        self.text = text;
        self.prompt = prompt;
        self.center = center;
        self.width = width;
        self.window.init(vui, r, center, width, 20, 0);
        self.rows = self.window.count_lines(vui, r, &self.text, width - 80) + 3;
        self.sel = 0;
    }

    /// `OnMessage` 295: the focus opens it; a two-choice box starts on the
    /// second choice.
    fn focus(&mut self, vui: &Vui, r: &dyn Raster) {
        self.window.close(true);
        self.window.init(vui, r, self.center, self.width, self.rows, 0);
        self.window.open(false);
        let t = self.title.clone();
        self.window.set_title(Some(&t));
        self.sel = if self.prompt == 0 { 0 } else { 1 };
    }

    /// `OnKeyDown`: left and right move, Enter or X closes it with the
    /// choice (307).
    fn key(&mut self, key: i32, now: i64, cues: &mut Vec<i32>) -> Option<i32> {
        match key {
            17 | 136 => {
                if self.sel > 0 {
                    self.sel -= 1;
                    self.window.reset_tick_pulse(now);
                    cues.push(11);
                }
            }
            18 | 137 => {
                if self.sel < (self.prompt != 0) as i32 {
                    self.sel += 1;
                    self.window.reset_tick_pulse(now);
                    cues.push(11);
                }
            }
            13 | 134 => {
                self.visible = false;
                cues.push(if self.prompt == 0 || self.sel == 0 { 13 } else { 8 });
                return Some(self.sel);
            }
            _ => {}
        }
        None
    }

    /// `OnDrawSelf`.
    fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, focused: bool) {
        if !focused {
            self.window.reset_tick_pulse(vui.time);
        }
        let col = [self.window.size[0] / 3, self.window.size[0] / 3 * 2];
        self.window.draw(vui, r);
        let c0 = UI_COLORS[0];
        let width = self.window.size[0];
        let text = self.text.clone();
        self.window.text_box(vui, r, &text, 40, 1, width - 80, self.rows - 2, c0, 8);
        let w = |id: i32| vui.words.get(id, vui.language).to_string();
        let lit = |s: String, on: bool| wide(&if on { format!("|q{s}|w") } else { s });
        let row = self.rows - 1;
        self.hits.clear();
        match self.prompt {
            0 => {
                self.window.text_box(vui, r, &lit(w(786), true), 0, row, width, 1, c0, 8);
                self.hits.push(rows_rect(&self.window, vui, r, width / 2 - 80, row, 160, 1), 0);
            }
            p => {
                let (a, b) = if p == 1 { (786, 213) } else { (21, 22) };
                self.window.text_box(vui, r, &lit(w(a), self.sel == 0), col[0] - 100, row, 200, 1, c0, 8);
                self.window.text_box(vui, r, &lit(w(b), self.sel == 1), col[1] - 100, row, 200, 1, c0, 8);
                self.hits.push(rows_rect(&self.window, vui, r, col[0] - 80, row, 160, 1), 0);
                self.hits.push(rows_rect(&self.window, vui, r, col[1] - 80, row, 160, 1), 1);
            }
        }
    }
}

/// `VIWndOptions`.
#[derive(Default)]
pub struct WndOptions {
    /// `m_sel`: the menu's row (3 is the client's Extended, 4 its Controls,
    /// 5 its Macros, 6 Save Changes)
    sel: i32,
    /// `m_page`: -1 the menu, 0 Game, 1 Interface, 2 Sound, 3 Extended, 4
    /// Controls, 5 Macros
    page: i32,
    /// `m_row`: the page's row
    row: i32,
    /// Extended's: the folder whose menu is open (its place in
    /// `top_folders`), none while its first menu, the folders', has the keys;
    /// and that menu's row
    grp: Option<usize>,
    grp_sel: i32,
    /// the folder open inside it (its place in that folder's `entries`),
    /// none while that folder's menu or a page of it has the keys; and the
    /// inner folder's menu's row
    sub: Option<usize>,
    sub_sel: i32,
    /// the category whose page is open (its place in `CATEGORIES`), none
    /// while a menu has the keys; and the folder's menu's row
    cat: Option<usize>,
    cat_sel: i32,
    /// A reset or rebuild row pressed once (its item): a second press while
    /// it stays chosen carries it out (`arm`), and the page says so
    armed: Option<i32>,
    /// In the world, what this server gives (`Play::agree_entity_view` sets
    /// it), the Characters page's legend's while NPC/PC Display or View
    /// Distance is chosen; none on the title
    pub server_note: Option<String>,
    /// In the world on a server that keeps no damage meter, that it keeps
    /// none (`Play::agree_dps_meter` sets it), the Combat page's legend's
    pub meter_note: Option<String>,
    /// And on one whose meter counts damage alone (layout 1), that it does,
    /// while DPS Meter Columns or Sort is chosen
    pub meter_heal_note: Option<String>,
    pub meter_merc_note: Option<&'static str>,
    /// Mercs as Own Rows' note: the server sends no merc's own figures (a
    /// layout before 5).
    pub meter_merc_rows_note: Option<&'static str>,
    /// The Faction Tracker page's legend (`Play::agree_faction_track` sets
    /// it): that this server keeps none, or the faction followed, or how to
    /// pick one
    pub faction_note: Option<String>,
    /// In the world on a server that offers no item links, that it has none
    /// (`Play::agree_item_links` sets it), the Chat page's legend's
    pub links_note: Option<String>,
    /// `m_item`: what the page's row changes (set as the page is drawn)
    item: i32,
    /// the values as the window opened, put back by Triangle
    saved: GameOptions,
    /// the client's own as it opened, put back with them
    saved_client: ClientOptions,
    /// The separate HUD layout authority, captured for Options' Cancel.
    saved_spell_bar_scale: u16,
    spell_bar_scale_edited: bool,
    /// The Save Changes box carries the account's notice (`settings::ACCOUNT_NOTICE`).
    notice: bool,
    /// the keys and buttons as it opened, put back with them
    saved_binds: crate::binds::Binds,
    /// the Controls page and the Macros page, and the sounds they made
    /// drawing (a held key's steps)
    controls: ControlsPage,
    macros: MacrosPage,
    controls_cues: Vec<i32>,
    /// `m_edit93` .. `m_edit97`: the four settings only Save commits, held
    /// the way the window holds them (faction and loot ON while set)
    edit: [u8; 4],
    save_count: i32,
    message: Message,
    window: Window,
    window2: Window,
    window3: Window,
    /// Extended's menu of folders, drawn as the options menu is, over it; a
    /// folder's menu, drawn the same, in its place; and a folder's in that
    /// one, in its
    window4: Window,
    window5: Window,
    window6: Window,
    /// the preview last asked for
    preview: Option<i32>,
    /// what was drawn where, for a pointer: the menu's rows, or Extended's
    /// categories (their index), a page's labels (`LABEL` + row), the left
    /// and right of its values (`LABEL` + `HIT_ROWS` + row, `LABEL` + 2
    /// `HIT_ROWS` + row); and when
    hits: Hits,
    now: i64,
    /// what Save or Load HUD Layout's ✕ said, on that row's page note
    /// until the row is left or turned (petition 3266)
    hud_said: Option<(i32, String)>,
    /// Settings Transfer's rows (`acctsettings`): what the server offers and
    /// lists, Load's pick, what a ✕ said; play keeps it current
    pub transfer: crate::acctsettings::Rows,
    /// Extended's Search (`Search`)
    search: Search,
}

/// Extended's Search (the owner's of 2026-12-14: "so player can find what
/// they need"): the first menu's last row opens the edit box (`editbox`,
/// the keyboard, a pad's soft keyboard or a finger), and the words typed
/// list the rows whose label, page or folders hold every one of them
/// (`search_rows`), each as "Row - Page"; ✕ on one opens its page on it
/// (`go_to_row`), where Back walks up the folders as from any page, and
/// Back from the list is the first menu again.
#[derive(Default)]
struct Search {
    edit: crate::editbox::EditBox,
    /// the edit box has the keys
    editing: bool,
    /// the words last searched for, and the rows found: (page, row's item)
    query: String,
    results: Vec<(usize, i32)>,
    /// the list has the keys, and its chosen row; its window
    open: bool,
    sel: i32,
    window: Window,
}

/// The first menu's row that opens Search, after the folders.
const SEARCH_ROW: &str = "Search...";
/// Search's title, its edit box's and its list's.
const SEARCH: &str = "Search Options";
/// The most rows Search lists (the rest: a line saying how many more).
const SEARCH_MOST: usize = 12;
/// The longest search the edit box takes.
const SEARCH_LEN: usize = 40;

/// The Extended rows whose words hold every word of `query` (case aside):
/// the row's label, its page's name and its folders', on the pages shown
/// here, each row once (where it is first listed); those whose own label
/// holds them all first. None for no words.
fn search_rows(query: &str) -> Vec<(usize, i32)> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(usize, i32)> = Vec::new();
    for c in (0..CATEGORIES.len()).filter(|&c| page_shown(c)) {
        let cat = category(c);
        for &item in cat.items {
            let label = label_of(item);
            if label.is_empty() || out.iter().any(|&(_, i)| i == item) {
                continue;
            }
            let hay = format!("{label} {} {}", cat.name, CATEGORIES[c].folder.join(" ")).to_lowercase();
            if words.iter().all(|w| hay.contains(w.as_str())) {
                out.push((c, item));
            }
        }
    }
    let own = |item: i32| words.iter().all(|w| label_of(item).to_lowercase().contains(w.as_str()));
    out.sort_by_key(|&(_, i)| !own(i));
    out
}

/// Search's list's lines: each row found as "Row - Page", up to
/// `SEARCH_MOST`, and then how many more; or that nothing matches.
fn search_lines(results: &[(usize, i32)]) -> Vec<String> {
    if results.is_empty() {
        return vec!["Nothing matches: try other words".to_string()];
    }
    let mut out: Vec<String> = results.iter().take(SEARCH_MOST).map(|&(c, i)| format!("{} - {}", lang::text(label_of(i)), lang::text(category(c).name))).collect();
    if results.len() > SEARCH_MOST {
        out.push(format!("{} more: add a word", results.len() - SEARCH_MOST));
    }
    out
}

impl WndOptions {
    /// Search's edit box has the keys: typed characters are its
    /// (`viewer`: Backspace 8, Enter 13, Escape 27, the arrows 17 and 18).
    pub fn typing(&self) -> bool {
        (self.page == 3 && self.search.editing) || (self.page == 5 && self.macros.typing)
    }

    /// Search's edit box opened over Extended's first menu, on the words
    /// last searched for.
    fn begin_search(&mut self, now: i64) {
        let e = &mut self.search.edit;
        e.set_rows(1);
        e.set_max_length(SEARCH_LEN);
        e.set_allow_spaces(true);
        e.set_center(CENTER);
        e.set_text(&wide(&self.search.query));
        e.title = wide(SEARCH);
        e.purpose = 0;
        e.focus(now);
        self.search.editing = true;
    }

    /// Search's list for the words in its edit box, over the first menu.
    fn show_search(&mut self, vui: &Vui, r: &dyn Raster) {
        let q = String::from_utf16_lossy(&self.search.edit.text).trim().to_string();
        self.search.query = q.clone();
        if q.is_empty() {
            return;
        }
        self.search.results = search_rows(&q);
        self.search.sel = 0;
        self.search.open = true;
        let lines = search_lines(&self.search.results).len();
        Self::extended_window(vui, r, &self.window, &mut self.search.window, 440, lines, &format!("{}: {q}", lang::text(SEARCH)));
    }

    /// Row `item` of page `c` opened as the folders would open it: its
    /// folder's menu (and the folder's in it), the page, the row chosen.
    fn go_to_row(&mut self, vui: &Vui, r: &dyn Raster, c: usize, item: i32) {
        let f = CATEGORIES[c].folder;
        let tops = top_folders();
        let Some(g) = tops.iter().position(|&t| t == f[0]) else { return };
        self.search.open = false;
        self.grp = Some(g);
        self.grp_sel = g as i32;
        self.sub = None;
        self.cat = None;
        let outer = &f[..1];
        let es = entries(outer);
        if lone(outer).is_none() {
            Self::extended_window(vui, r, &self.window, &mut self.window5, 300, es.len(), tops[g]);
        }
        if f.len() > 1 {
            let k = es.iter().position(|&e| e == Entry::Folder(f[1])).unwrap_or(0);
            self.cat_sel = k as i32;
            self.sub = Some(k);
            let inner = entries(&f[..2]);
            self.sub_sel = inner.iter().position(|&e| e == Entry::Page(c)).unwrap_or(0) as i32;
            if lone(&f[..2]).is_none() {
                Self::extended_window(vui, r, &self.window, &mut self.window6, 300, inner.len(), &titled(outer, f[1]));
            }
        } else {
            self.cat_sel = es.iter().position(|&e| e == Entry::Page(c)).unwrap_or(0) as i32;
        }
        self.open_category(vui, r, c);
        self.row = category(c).items.iter().position(|&i| i == item).unwrap_or(0) as i32;
    }

    /// A pointer at frame point `p` (`pointer`): the box's choices; a menu
    /// row (the options menu's, or Extended's categories) chosen at once
    /// (✕); a page's row reached with up and down, its label then its value
    /// stepped on (right), left or right of a value's middle (a slider's
    /// knob) left or right. Nothing while saving. The keys to press.
    pub fn point(&mut self, p: [f32; 2]) -> Vec<i32> {
        if self.message.visible {
            return self.message.point(p).into_iter().collect();
        }
        if self.save_count != 0 {
            return Vec::new();
        }
        if self.page == 4 {
            return self.controls.point(p);
        }
        if self.page == 5 {
            if self.macros.typing {
                return self.macros.edit_point(p);
            }
            return self.macros.point(p);
        }
        if self.typing() {
            return self.search.edit.point(p).flatten().into_iter().collect();
        }
        let Some(h) = self.hits.at(p) else { return Vec::new() };
        if self.page == -1 && matches!(h, MODE_PC_HIT | MODE_PAD_HIT) {
            self.sel = MODE_ROW;
            return vec![if h == MODE_PC_HIT { key::LEFT } else { key::RIGHT }];
        }
        let k = h % HIT_ROWS;
        if h < LABEL {
            // a menu: `Prev`/`Next` start the tick's pulse over
            if self.page == 3 && self.search.open {
                self.search.sel = k;
            } else if self.page == 3 && self.grp.is_none() {
                self.grp_sel = k;
            } else if self.page == 3 && self.sub.is_some() {
                self.sub_sel = k;
            } else if self.page == 3 {
                self.cat_sel = k;
            } else {
                self.sel = k;
            }
            self.window.reset_tick_pulse(self.now);
            return vec![key::CROSS];
        }
        let mut keys = crate::pointer::steps(self.row, k, key::UP, key::DOWN);
        if self.cursor_row(k).is_some() {
            // Both the label and the whole Select button activate this row.
            keys.push(key::CROSS);
            return keys;
        }
        match h / HIT_ROWS {
            1 if keys.is_empty() => keys.push(key::RIGHT),
            2 => keys.push(key::LEFT),
            3 => keys.push(key::RIGHT),
            _ => {}
        }
        keys
    }
    /// `OnMessage` 295 with the focus coming from outside: the window (300
    /// wide, seven rows and one each for Extended, Controls and Macros,
    /// titled 788) opening, the values kept, the menu. Its bottom is where
    /// the nine-row window's was before Macros came (the rows past it grow
    /// upward, clear of the title's menu under it).
    pub fn open(&mut self, vui: &Vui, r: &dyn Raster, o: &GameOptions) {
        self.window.close(true);
        self.window.init(vui, r, CENTER, 300, MENU_ROWS, 0);
        let mut nine = Window::default();
        nine.init(vui, r, CENTER, 300, 9, 0);
        self.window.center[1] -= self.window.bottom_right()[1] - nine.bottom_right()[1];
        self.window.open(false);
        self.window.set_title(Some(&wide(vui.words.get(788, vui.language))));
        self.message.visible = false;
        self.saved = *o;
        self.saved_client = crate::settings::client();
        self.saved_spell_bar_scale = crate::hudlayout::piece_scale_percent(crate::hudlayout::Piece::SpellBars);
        self.spell_bar_scale_edited = false;
        self.saved_binds = crate::settings::binds();
        self.edit = [(o.no_faction == 0) as u8, (o.no_loot == 0) as u8, o.auto_attack, o.vibration];
        self.sel = 0;
        self.page = -1;
        self.grp = None;
        self.grp_sel = 0;
        self.sub = None;
        self.sub_sel = 0;
        self.cat = None;
        self.cat_sel = 0;
        self.armed = None;
        self.item = -1;
        self.save_count = 0;
        self.transfer.disarm();
        self.transfer.said = None;
        // a preview still playing is left for `draw`, which ends it (the
        // menu's page wants none): forgetting it here kept it playing
        // (petition 2129)
    }

    /// Settings Transfer put a set in place (`acctsettings`, `o` the game's
    /// options read again): what Triangle on the menu puts back made what was
    /// loaded, so it cannot undo the load, and the four settings only Save
    /// commits held as loaded, so Save does not put the old ones back.
    pub fn loaded(&mut self, o: &GameOptions) {
        self.saved = *o;
        self.saved_client = crate::settings::client();
        self.saved_binds = crate::settings::binds();
        self.saved_spell_bar_scale = crate::hudlayout::piece_scale_percent(crate::hudlayout::Piece::SpellBars);
        self.spell_bar_scale_edited = false;
        self.edit = [(o.no_faction == 0) as u8, (o.no_loot == 0) as u8, o.auto_attack, o.vibration];
    }

    /// The Sound page's preview, if one is playing, let go of: whether it
    /// was (`Play` then ends it, the window closed under it).
    pub fn take_preview(&mut self) -> bool {
        self.preview.take().is_some()
    }

    /// The Controls page straight from play (F1, the HUD's "F1 Controls"):
    /// the window opened as from the start menu, on its Controls row and
    /// page; Triangle goes back to the menu as from there.
    pub fn open_controls(&mut self, vui: &Vui, r: &dyn Raster, o: &GameOptions) {
        self.open(vui, r, o);
        self.sel = 4;
        self.select(vui, r, &mut Vec::new(), &mut Vec::new());
    }

    /// The Macros page straight from play (`eqoamenu`), as `open_controls`.
    pub fn open_macros(&mut self, vui: &Vui, r: &dyn Raster, o: &GameOptions) {
        self.open(vui, r, o);
        self.sel = 5;
        self.select(vui, r, &mut Vec::new(), &mut Vec::new());
    }

    /// A key let go: the Controls or Macros page's held direction ends.
    pub fn release(&mut self, key: i32) {
        if self.page == 5 && self.macros.typing {
            self.macros.edit_key_up(key);
            return;
        }
        if self.typing() {
            self.search.edit.key_up(key);
            return;
        }
        match self.page {
            4 => {
                self.controls.key(key, false, self.now, &mut Vec::new());
            }
            5 => {
                self.macros.key(key, false, self.now, &mut Vec::new());
            }
            _ => {}
        }
    }

    pub fn scroll_controls(&mut self, lines: f32) {
        if self.page == 4 && !self.message.visible {
            self.controls.scroll(lines);
        }
    }

    /// What the Controls or Macros page waits for, if anything: a key, a
    /// button, or (Macros') a trigger.
    pub fn capturing(&self) -> Option<crate::bindpage::Column> {
        match self.page {
            _ if self.message.visible => None,
            4 => self.controls.capture,
            5 => self.macros.capturing(),
            _ => None,
        }
    }

    /// A key pressed while a page waits (`binds::name_of`).
    pub fn capture_key(&mut self, vui: &Vui, name: &str, cues: &mut Vec<i32>) {
        match self.capturing().map(|_| self.page) {
            Some(4) => self.controls.capture_key(vui, name, cues),
            Some(5) => self.macros.capture_key(vui, name, cues),
            _ => {}
        }
    }

    /// A key let go while the Macros page waits for a trigger: one of the
    /// trigger's, and it is kept.
    pub fn capture_key_up(&mut self, vui: &Vui, name: &str, cues: &mut Vec<i32>) {
        if self.capturing().is_some() && self.page == 5 {
            self.macros.capture_key_up(vui, name, cues);
        }
    }

    /// A controller's button pressed while a page waits (its bit index,
    /// before any remap).
    pub fn capture_button(&mut self, vui: &Vui, phys: u8, cues: &mut Vec<i32>) {
        match self.capturing().map(|_| self.page) {
            Some(4) => self.controls.capture_button(vui, phys, cues),
            Some(5) => self.macros.capture_button(phys, cues),
            _ => {}
        }
    }

    /// A controller's button let go while the Macros page waits.
    pub fn capture_button_up(&mut self, vui: &Vui, phys: u8, cues: &mut Vec<i32>) {
        if self.capturing().is_some() && self.page == 5 {
            self.macros.capture_button_up(vui, phys, cues);
        }
    }

    /// The controllers' sticks while the Macros page waits for a trigger.
    pub fn capture_axes(&mut self, vui: &Vui, sticks: [f32; 4], cues: &mut Vec<i32>) {
        if self.capturing().is_some() && self.page == 5 {
            self.macros.capture_axes(vui, sticks, cues);
        }
    }

    /// The sounds the Controls page made as it drew (a held key's steps).
    pub fn take_cues(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.controls_cues)
    }

    /// `OnKeyDown`; the message box's while it is up.
    pub fn key(&mut self, vui: &Vui, r: &mut dyn Raster, o: &mut GameOptions, key: i32, now: i64, cues: &mut Vec<i32>, ups: &mut Vec<OptionsUp>) {
        if self.message.visible {
            // 307: Yes commits the four held settings and saves
            if self.message.key(key, now, cues) == Some(0) {
                if std::mem::take(&mut self.notice) {
                    crate::settings::account_notice_seen();
                }
                self.take_held(o);
                self.save_count = 4;
            }
            return;
        }
        if self.save_count != 0 {
            return;
        }
        if self.page == 5 && self.macros.typing {
            self.macros.edit_key(vui, &*r, key, now, cues);
            return;
        }
        if self.typing() {
            match self.search.edit.key(vui, &*r, key, now, cues) {
                crate::editbox::EditUp::Done(_) => {
                    self.search.editing = false;
                    self.show_search(vui, &*r);
                }
                crate::editbox::EditUp::Cancel => self.search.editing = false,
                crate::editbox::EditUp::None => {}
            }
            return;
        }
        if self.page == 4 {
            if self.controls.key(key, true, now, cues) {
                self.back(cues);
                self.keep(o);
            }
            return;
        }
        if self.page == 5 {
            if self.macros.key(key, true, now, cues) {
                self.back(cues);
                self.keep(o);
            }
            return;
        }
        match key {
            19 | 138 => self.prev(now, cues),
            20 | 139 => self.next(now, cues),
            17 | 136 => self.change(o, -1, cues, ups),
            18 | 137 => self.change(o, 1, cues, ups),
            13 | 134 => {
                if self.select(vui, r, cues, ups) {
                    let w = |id: i32| wide(vui.words.get(id, vui.language));
                    // the account's options (petition 1621): said in the box until a Yes
                    let mut text = w(1634);
                    self.notice = crate::settings::account_notice_due();
                    if self.notice {
                        text.extend(wide(&format!(" {}", crate::settings::ACCOUNT_NOTICE)));
                    }
                    self.message.setup(vui, r, w(1633), text, 2, CENTER, 300);
                    self.message.visible = true;
                    self.message.focus(vui, r);
                }
            }
            // a step back: kept there with Auto Save Options on (`keep`)
            27 | 132 if !self.back(cues) => self.keep(o),
            // Triangle on the menu with Auto Save Options on: saved as Save
            // Changes' Yes saves ("Saving...", then kept and applied), no box
            27 | 132 if crate::settings::auto_save() => {
                self.take_held(o);
                self.save_count = 4;
            }
            27 | 132 => {
                let s = self.saved;
                o.follow = s.follow;
                o.inverted = s.inverted;
                o.battle = s.battle;
                o.stereo = s.stereo;
                o.fx_volume = s.fx_volume;
                o.music_volume = s.music_volume;
                o.compact = s.compact;
                o.no_damage = s.no_damage;
                crate::settings::set_client(self.saved_client);
                crate::settings::drop_one_hand_changes();
                crate::settings::set_binds(self.saved_binds.clone());
                if self.spell_bar_scale_edited {
                    crate::hudlayout::set_piece_scale_percent(crate::hudlayout::Piece::SpellBars, self.saved_spell_bar_scale);
                    self.spell_bar_scale_edited = false;
                }
                ups.push(OptionsUp::Volume(0, o.fx_volume));
                ups.push(OptionsUp::Volume(1, o.music_volume));
                ups.push(OptionsUp::Apply);
            }
            _ => {}
        }
    }

    /// The four settings only Save commits (`m_edit93` .. `m_edit97`) taken
    /// into the options, as Save Changes' Yes takes them.
    fn take_held(&self, o: &mut GameOptions) {
        o.no_faction = (self.edit[0] == 0) as u8;
        o.no_loot = (self.edit[1] == 0) as u8;
        o.auto_attack = self.edit[2];
        o.vibration = self.edit[3];
    }

    /// A step back (a page to the menu, an Extended page or menu up a step)
    /// with Auto Save Options on (a player's ticket 2002): everything changed
    /// kept as Save Changes keeps it (the four held settings taken,
    /// `settings::save`: game.opt, client.opt and keys.opt), with no box and
    /// no "Saving...", and what Triangle on the menu would put back made
    /// what was kept. Off, nothing: the game's, only Save Changes keeps them.
    fn keep(&mut self, o: &mut GameOptions) {
        if !crate::settings::auto_save() {
            return;
        }
        self.take_held(o);
        // nothing changed since the window opened or last kept: nothing written
        if *o == self.saved && crate::settings::client() == self.saved_client && crate::settings::binds() == self.saved_binds && !self.spell_bar_scale_edited {
            return;
        }
        crate::settings::save(o);
        self.saved = *o;
        self.saved_client = crate::settings::client();
        self.saved_binds = crate::settings::binds();
        self.saved_spell_bar_scale = crate::hudlayout::piece_scale_percent(crate::hudlayout::Piece::SpellBars);
        self.spell_bar_scale_edited = false;
    }

    /// The row up and down move: the options menu's, Extended's
    /// categories', or a page's.
    fn at(&mut self) -> &mut i32 {
        match (self.page, self.grp, self.sub, self.cat) {
            (-1, _, _, _) => &mut self.sel,
            (3, None, _, _) if self.search.open => &mut self.search.sel,
            (3, None, _, _) => &mut self.grp_sel,
            (3, Some(_), Some(_), None) => &mut self.sub_sel,
            (3, Some(_), None, None) => &mut self.cat_sel,
            _ => &mut self.row,
        }
    }

    /// `Prev`.
    fn prev(&mut self, now: i64, cues: &mut Vec<i32>) {
        self.armed = None;
        let first = if self.page == -1 { MODE_ROW } else { 0 };
        let at = self.at();
        if *at > first {
            *at -= 1;
            self.window.reset_tick_pulse(now);
            cues.push(11);
        } else {
            cues.push(9);
        }
    }

    /// `Next`: the last row of each page; Interface gains Vibration; the
    /// menu's Extended and Controls are the client's, and so are Extended's
    /// categories and their pages.
    fn next(&mut self, now: i64, cues: &mut Vec<i32>) {
        self.armed = None;
        let last = match (self.page, self.grp, self.cat) {
            (-1, _, _) => MENU.len() as i32 - 1,
            (3, None, _) if self.search.open => self.search.results.len().min(SEARCH_MOST) as i32 - 1,
            // the folders, and Search after them
            (3, None, _) => top_folders().len() as i32,
            (3, Some(_), None) => entries(&self.path()).len() as i32 - 1,
            (3, _, Some(c)) => category(c).items.len() as i32 - 1,
            (page, _, _) => {
                let mut last = [2, 3, 3];
                if FEATURES & 0x100 != 0 {
                    last[1] = 4;
                }
                // the client's Profanity Filter under the game's rows
                last[1] += 1;
                // and the client's sound rows under Sound's
                last[2] += SOUND_ROWS.len() as i32;
                last[page as usize]
            }
        };
        let at = self.at();
        if *at < last {
            *at += 1;
            self.window.reset_tick_pulse(now);
            cues.push(11);
        } else {
            cues.push(9);
        }
    }

    /// `Decrement` (`d` -1) and `Increment` (1): the item's value; a volume
    /// stops at its end with sound 9. Items from 12 on are the client's
    /// Extended rows (`EXTENDED_ITEMS`): Level of Detail, Screen Shake (18),
    /// Capture Controller (19) and Sound in Background (21) turn over,
    /// Brightness (13), Fog (20), Camera Distance (15) and both turn speeds
    /// step as a volume does (stopping at their ends with sound 9),
    /// Frame Rate (14) goes round 30, 60 and the display's, Controller Focus
    /// (16) round its seven and Ability Bars (22) round 2, 3 and 4 as Battle
    /// Music goes round its tracks; NPC/PC Display (23) steps by eights from
    /// the game's 24 as a slider does, 200 to 204 its last, and NPC/PC View
    /// Distance (24) by fifties from the game's 100 to 1000; Art (25) and
    /// VSync (26) turn over, VSync natively only (a page's stays on with
    /// sound 9: the browser paces it); Name Distance (27) by tens from the
    /// game's 22 to 200 (`step_name_distance`); Touch Stick Size (59) and
    /// Touch Button Size (60) by fives from 50 to 200, Touch Opacity (61) by
    /// tens from 10 to 200 and Touch Edge (62) by ones from 0 to 10, each as
    /// a slider; Text (30) goes between Sharp and
    /// Smooth; Update Notices (29), Overlapping Names (34, Hide and Show),
    /// Mipmaps (35), Loading Screens (38, Longer and Instant), Texture Packs
    /// (50), Dump Textures (51), the Map (41), Minimap (42), Map Markers (43),
    /// the Quest Helper (44), Quest Tracker (45) and Minimap Scroll Frame (91)
    /// turn over, Map Pointer (87)
    /// between Facing and Camera; Texture Folder (55) shows the
    /// folder (`texpack::open_folder`: sound 8, or 9 with none to show);
    /// Output Device (32) goes round the system default and the devices
    /// listed (`step_output`); Display (33) turns the window over (`display`);
    /// the Number Colors rows (64 to 69) go round Default and
    /// `numcolor::PALETTE`; Settings Transfer's Load from Account (431) goes
    /// round the account's sets, and its Save to Account (430), Copy Settings
    /// Code (432), Copy UI Code (434), Copy Keybinds Code (435) and Paste
    /// Settings Code (433) do what their ✕ does
    /// (`transfer_act`). A slider (`slider_at`) makes its own
    /// sound, as a volume does; every other row sound 11.
    fn change(&mut self, o: &mut GameOptions, d: i32, cues: &mut Vec<i32>, ups: &mut Vec<OptionsUp>) {
        if self.page == -1 && self.sel == MODE_ROW {
            self.choose_ui(d < 0, cues);
            return;
        }
        // A pointer click can select a row and change its value before the next draw.
        if self.page == 3
            && let Some(cat) = self.cat
            && let Some(&item) = category(cat).items.get(self.row as usize)
        {
            self.item = item;
        }
        let tracks = if FEATURES & 0x100 != 0 { 10 } else { 3 };
        let volume = |v: &mut F<Ee>, cues: &mut Vec<i32>| {
            if (d < 0 && F::ZERO < *v) || (d > 0 && *v < F::ONE) {
                *v = volume_step(*v, d);
                cues.push(11);
            } else {
                cues.push(9);
            }
        };
        // a row the server turns off (`settings::qol`) does not change: its
        // page says so (`page_note`)
        if crate::settings::qol::item_off(self.item, TARGET_LEVEL) {
            cues.push(9);
            return;
        }
        match self.item {
            0 => o.follow = (o.follow != 1) as u8,
            1 => o.inverted = (o.inverted == 0) as u8,
            2 => o.battle = ((o.battle as i32 + if d < 0 { tracks - 1 } else { 1 }) % tracks) as u8,
            3 => volume(&mut o.fx_volume, cues),
            4 => volume(&mut o.music_volume, cues),
            5 => {
                o.stereo ^= 1;
                ups.push(OptionsUp::Output(o.stereo != 0));
            }
            6 => o.compact ^= 1,
            7 => o.no_damage = (o.no_damage == 0) as u8,
            8..=11 => self.edit[self.item as usize - 8] ^= 1,
            // Profanity Filter (Interface, the client's row): the server told
            // from the next frame (`Session::agree_profanity_filter`), kept by
            // Save Changes as an Extended row is
            PROFANITY => {
                let mut c = crate::settings::client();
                c.profanity_filter = c.profanity_filter.step(d);
                crate::settings::set_client(c);
            }
            // Slow in Background: this window's (petition 1634)
            SLOW_UNFOCUSED => crate::settings::set_slow_unfocused(!crate::settings::slow_unfocused()),
            16 => {
                let all = Focus::ALL;
                let at = all.iter().position(|&f| f == crate::settings::focus()).unwrap_or(0);
                crate::settings::set_focus(all[(at + if d < 0 { all.len() - 1 } else { 1 }) % all.len()]);
            }
            // Settings Transfer: Load from Account steps round the account's
            // sets (nothing before the server's list); the others' left and
            // right are their ✕, as Texture Folder's are (`select`)
            TRANSFER_LOAD => cues.push(if self.transfer.offered && self.transfer.step(d) { 11 } else { 9 }),
            item if transfer_row(item).is_some() => {
                if let Some(row) = transfer_row(item) {
                    self.transfer_act(row, cues, ups);
                }
            }
            item if extended(item) => {
                let mut c = crate::settings::client();
                // a slider's step, or sound 9 at its end
                let mut slide = |v: &mut u8, lo: u8, hi: u8, by: u8| {
                    if (d < 0 && *v > lo) || (d > 0 && *v < hi) {
                        *v = (*v as i32 + d.signum() * by as i32).clamp(lo as i32, hi as i32) as u8;
                        cues.push(11);
                    } else {
                        cues.push(9);
                    }
                };
                match self.item {
                    item if crate::accessibility::Vision::item(item) => {
                        c.vision.change(item, d);
                    }
                    item if crate::onehand::Settings::item(item) => cues.push(if c.onehand.change(item, d) { 11 } else { 9 }),
                    pc_cursor::SYSTEM..=pc_cursor::ARROW => c.pc_cursor.select(self.item),
                    CURSOR_SIZE => cues.push(if c.pc_cursor.step_size(d) { 11 } else { 9 }),
                    12 => c.lod = !c.lod,
                    18 => c.screen_shake = !c.screen_shake,
                    // A/D Keys (petition 2909): Strafe or Turn, the keyboard's
                    // walk from the next frame (`viewer::controls`)
                    AD_KEYS => c.ad_turn = !c.ad_turn,
                    FIRST_PERSON_BODY => c.first_person_body = !c.first_person_body,
                    // Combat Text: the game's numbers or Split Rows, for the
                    // next number (`damage`)
                    COMBAT_TEXT => c.combat_text = c.combat_text.step(),
                    19 => c.capture = !c.capture,
                    21 => c.background_sound = !c.background_sound,
                    // Art (`era`): drawn as it moves, the window's (`viewer`
                    // turns the library's view when the setting does)
                    25 => c.art = crate::era::other(c.art),
                    // Item Art (`era::dress`): Match World, Frontiers, Pre-Frontiers
                    ITEM_ART => {
                        const ALL: [Option<esf::Era>; 3] = [None, Some(esf::Era::Frontiers), Some(esf::Era::Y2002)];
                        let at = ALL.iter().position(|&v| v == c.item_art).unwrap_or(0) as i32;
                        c.item_art = ALL[(at + d.signum()).rem_euclid(3) as usize];
                    }
                    26 if cfg!(target_arch = "wasm32") => cues.push(9),
                    26 => c.vsync = !c.vsync,
                    SHOW_FPS => c.show_fps = !c.show_fps,
                    // Update Notices (`update::asks`)
                    29 => c.update_notices = !c.update_notices,
                    // Language (`language`): the words read at the next start,
                    // their file downloaded now if it is not here (`langpack`)
                    LANGUAGE => match crate::language::step(c.language, d) {
                        Some(l) => {
                            c.language = l;
                            crate::langpack::pick(l);
                        }
                        None => cues.push(9),
                    },
                    // Auto Download (`langpack::open`)
                    LANGUAGE_AUTO => c.language_auto = !c.language_auto,
                    // Overlapping Names: the plates kept from the next
                    // frame (`play::labels`)
                    34 => c.overlapping_names = !c.overlapping_names,
                    // Raid List: the server told from the next frame
                    // (`Session::agree_raid_roster`)
                    49 => c.raid_list = !c.raid_list,
                    // Raid Mercenaries: the raid list's mercs' rows drawn or
                    // not from the next frame (`Play::raid_rows`), and the
                    // other groups' mercs in L1's cycle or not (`cycle_target`)
                    88 => c.raid_mercs = !c.raid_mercs,
                    // Pet Effects: the server told from the next frame
                    // (`Session::agree_pet_effects`), the row under the pet's
                    // bar drawn or not (`hud`)
                    58 => c.pet_effects = !c.pet_effects,
                    // Power Bars: the server told from the next frame
                    // (`Session::agree_power_bars`), the bars drawn or not
                    // under the group's, the pet's and the raid list's health
                    86 => c.power_bars = !c.power_bars,
                    // Health Numbers: the percentages drawn or not over the
                    // bars from the next frame (`hud`, `raidlist`)
                    HEALTH_NUMBERS => c.health_numbers = !c.health_numbers,
                    // Group Effects: the server told from the next frame
                    // (`Session::agree_group_effects`), the members' tiny
                    // icons drawn or not (`hud`)
                    GROUP_EFFECTS => c.group_effects = !c.group_effects,
                    // Debuff Icons (petitions 2997, 3020): Target Window, Name
                    // Plate, Off; the server told from the next frame
                    // (`Session::agree_npc_debuffs`), the icons drawn in the
                    // target box (`hud`) or under the plates (`play`)
                    NPC_DEBUFFS => c.npc_debuffs = c.npc_debuffs.step(d),
                    // Buff Window: the server told from the next frame
                    // (`Session::agree_buffs`), ours or the game's strip
                    // drawn (`buffwnd`)
                    83 => c.buff_window = !c.buff_window,
                    // Buff Timers (petition 2924): the time left drawn or not
                    // on the Buff Window's icons from the next frame
                    // (`buffwnd::timers`)
                    BUFF_TIMERS => c.buff_timers = !c.buff_timers,
                    BLOOD_COUNT => c.blood_count = !c.blood_count,
                    // Stat Window (petition 2925): the panel drawn or not
                    // from the next frame (`statwnd`)
                    STAT_WINDOW => c.stat_window = !c.stat_window,
                    // Stat Maximums (petition 6972): Summary's caps drawn or
                    // not from the next frame (`trainer::stat_text`)
                    STAT_MAXES => c.stat_maxes = !c.stat_maxes,
                    // Item Slot Icons (petitions 2926, 2928): Item or Slot,
                    // the quick slots drawn so from the next frame (`hudmenu`)
                    ITEM_ICONS => c.item_icons = !c.item_icons,
                    // Bar Counts (Heirloom petition 4928): the next frame
                    BAR_COUNTS => c.bar_counts = !c.bar_counts,
                    // Inventory (petition 3118): the item menu's grid or the
                    // game's list, its order and the comparison, from the
                    // next frame (`itemmenu`)
                    INVENTORY_STYLE => c.inventory_bags = !c.inventory_bags,
                    BAG_SORT => c.bag_sort = c.bag_sort.step(d),
                    COMPARE_GEAR => c.compare_gear = c.compare_gear.step(d),
                    // Load HUD Layout (petition 2947): the next name; ✕ loads it (`select`)
                    HUD_PROFILE => {
                        crate::hudlayout::step_picked(d);
                        self.hud_said = None;
                    }
                    // Save HUD Layout (petition 3266): a new layout or a
                    // kept name to save over; ✕ saves (`select`)
                    HUD_SAVE => {
                        crate::hudlayout::step_save_pick(d);
                        self.hud_said = None;
                    }
                    // Mouseover Casting (petition 2960): the next cast on
                    MOUSEOVER_CAST => c.mouseover_cast = c.mouseover_cast.step(d),
                    // Spell Cooldowns (petition 2946): the bars from the next frame
                    SPELL_COOLDOWNS => c.spell_cooldowns = !c.spell_cooldowns,
                    // Quest Markers: the server told from the next frame
                    // (`Session::agree_head_marks`), the marks drawn or not
                    // over the NPCs' names (`Play::plates`)
                    85 => c.head_marks = !c.head_marks,
                    // Target Level: drawn or not from the next frame
                    // (`hud::draw_target`)
                    TARGET_LEVEL => c.target_level = !c.target_level,
                    TARGET_OF_TARGET => c.target_of_target_bar = !c.target_of_target_bar,
                    // Own Name Plate: the player's plate from the next frame
                    // (`Play::plates`)
                    OWN_PLATE => c.own_plate = !c.own_plate,
                    // Mercenary Names: Show, Hide Others, Hide All round, the
                    // plates from the next frame (`Play::plates`)
                    MERC_NAMES => c.merc_names = c.merc_names.step(d),
                    // Mercenaries > Visibility: others', the group's and the
                    // raid's mercs drawn or not from the next frame
                    // (`Play::merc_hidden`)
                    MERC_OTHERS => c.merc_others = !c.merc_others,
                    MERC_GROUP => c.merc_group = !c.merc_group,
                    MERC_RAID => c.merc_raid = !c.merc_raid,
                    // Mercenary Numbers (on the game's Game page until
                    // 2026-12-09): the floating numbers mercs make drawn or
                    // not, the server told (`Play::agree_number_tags`)
                    MERC_NUMBERS => c.merc_numbers = !c.merc_numbers,
                    // Coach Talk on Arrival: from the next coach's arrival
                    // (`Play::coach_talk_frame`)
                    COACH_TALK => c.coach_talk = !c.coach_talk,
                    // Strafe Speed: Retail or Match Forward, the walk's from
                    // the next frame (`walker::move_stick_matched`)
                    STRAFE_SPEED => c.strafe_match = !c.strafe_match,
                    // Stick Dead Zone: Default, then 5% to 60%, round; the
                    // pads' from the next frame (`input::Gamepads::poll`)
                    STICK_DEAD_ZONE_ROW => c.stick_dead_zone = crate::input::step_dead_zone(c.stick_dead_zone, d),
                    // Foliage Density: Retail, 2x, 3x round (the swatches
                    // grown again at the next frame, `flora::Flora::frame`)
                    FOLIAGE_DENSITY => {
                        let n = vi::flora::DENSITY_MOST as i32;
                        c.foliage_density = ((c.foliage_density.clamp(1, vi::flora::DENSITY_MOST) as i32 - 1 + d.signum() + n).rem_euclid(n) + 1) as u8;
                    }
                    // Foliage Reacts: the plants lean from the next frame
                    // (`flora::React`)
                    FOLIAGE_REACTS => c.foliage_reacts = !c.foliage_reacts,
                    // Foliage Distance: Retail, 1.5x, 2x, 3x round (2x the
                    // most in a page and on a phone), the swatches grown
                    // again at the next frame (`flora::Flora::frame`)
                    FOLIAGE_DISTANCE => c.foliage_distance = foliage_distance_step(crate::settings::foliage_distance_drawn(&c), d),
                    // Master Volume: a step, stopping at the ends (as the
                    // game's volumes stop), heard from the next frame
                    // (`audio::set_master`)
                    MASTER_VOLUME => {
                        let v = crate::settings::master_volume_step(c.master_volume, d);
                        cues.push(if v == c.master_volume { 9 } else { 11 });
                        c.master_volume = v;
                    }
                    // Minimap Colors: round Default and the palette, the
                    // squares from the next frame (`Play::mini_view`)
                    300..=306 => {
                        if let Some(row) = crate::minimapcolor::row_of_item(self.item) {
                            c.minimap_colors[row] = crate::numcolor::step(c.minimap_colors[row], d);
                        }
                    }
                    crate::minimapcolor::SPELLS_SHOWN_ITEM => c.minimap_spells_mine = !c.minimap_spells_mine,
                    // Loading Tips: from the next loading screen (`tips`)
                    84 => c.loading_tips = !c.loading_tips,
                    POINT_POPUPS => c.point_popups = !c.point_popups,
                    // the Map: the map, the minimap and the waypoints from
                    // the next frame (`Play::map_frame`; off, an open map
                    // closes)
                    41 => c.map = !c.map,
                    // Town Map First: from the next M (`map::Map::show`)
                    TOWN_MAP => c.town_map = !c.town_map,
                    // HD Map: from the next world's map (`map::Map`)
                    MAP_HD => c.map_hd = !c.map_hd,
                    // Minimap: drawn or not from the next frame (`map::mini`)
                    42 => c.minimap = !c.minimap,
                    // Map Pointer: the dart on the minimap and the map turned
                    // with the walk or the camera from the next frame
                    // (`map::pointer_heading`)
                    87 => c.map_pointer = c.map_pointer.other(),
                    // Minimap Scroll Frame: the scroll or the window's frame
                    // round the minimap from the next frame (`map::mini`)
                    91 => c.minimap_scroll = !c.minimap_scroll,
                    // Group Finder Button: in the minimap's corner or not
                    FINDER_BUTTON => c.finder_button = !c.finder_button,
                    // EQOA Button: it and its slots on the HUD or not
                    EQOA_BUTTON => c.eqoa_button = !c.eqoa_button,
                    // Map Markers: the map's camps and coaches from its next
                    // frame (`map::markers`)
                    43 => c.map_markers = !c.map_markers,
                    // the Quest Helper and its Quest Tracker: the server told
                    // from the next frame (`Play::agree_quests`), the marks
                    // and the HUD's list drawn or not
                    44 => c.quest_helper = !c.quest_helper,
                    45 => c.quest_tracker = !c.quest_tracker,
                    // Texture Packs and Dump Textures: set from the next
                    // frame, every texture made again (`texpack::sync`,
                    // `viewer`'s `retexture`)
                    50 => c.texture_packs = !c.texture_packs,
                    51 => c.dump_textures = !c.dump_textures,
                    // Texture Pack Memory: the pack's budget from the next
                    // texture made (`viewer`, `render::set_pack_memory`),
                    // round Auto, 512 MB, 1, 2, 4 and 8 GB (Heavy)
                    PACK_MEMORY => {
                        let all = crate::settings::PACK_MEMORIES;
                        let at = all.iter().position(|&k| k == c.pack_memory).unwrap_or(0);
                        c.pack_memory = all[(at + if d < 0 { all.len() - 1 } else { 1 }) % all.len()];
                    }
                    // Texture Folder: shown either way, as ✕ shows it
                    // (`select`)
                    55 => cues.push(if crate::texpack::open_folder() { 8 } else { 9 }),
                    // Precache Textures and Pack Compression: the pack made
                    // again from the next frame (`texpack::sync`)
                    PACK_PRECACHE => c.pack_precache = !c.pack_precache,
                    PACK_COMPRESS => c.pack_compress = (c.pack_compress + if d < 0 { 2 } else { 1 }) % 3,
                    // Rebuild Pack Cache: done either way, as ✕ does it, at a
                    // second press (`arm`)
                    PACK_REBUILD => {
                        if self.arm(cues) {
                            crate::texpack::rebuild_cache();
                            cues.push(8);
                        }
                    }
                    // a Graphics Preset row: its preset's rows from the next
                    // frame, as each row's own change is, at a second press
                    // (`preset_press`), as ✕ does it (`select`)
                    item if preset_of_row(item).is_some() => self.preset_press(&mut c, cues),
                    // Text: every font drawn from the next frame (`viewer`)
                    30 => c.text = c.text.other(),
                    // Loading Screens: the next long trip's (`loading`)
                    38 => c.loading_longer = !c.loading_longer,
                    // HUD: every texture of the 2D layer but the fonts from
                    // the next frame (`viewer`, `render::ui::set_hud_filter`)
                    40 => c.hud = c.hud.other(),
                    // Mipmaps: every texture's levels from the next frame
                    // (`viewer`, `render::set_mipmaps`)
                    35 => c.mipmaps = !c.mipmaps,
                    // Flora: that share of the plants from the next frame, at
                    // 0 let go (`viewer`, `flora`)
                    36 => slide(&mut c.flora, 0, crate::settings::SHARE_FULL, crate::settings::SHARE_STEP),
                    // Environment: the effect volumes so from the next frame,
                    // at 0 none (`viewer`, `fx`)
                    37 => slide(&mut c.environment, 0, crate::settings::SHARE_FULL, crate::settings::SHARE_STEP),
                    // Weather: the rain's and snow's drops so from the next
                    // frame (`weather`)
                    WEATHER => slide(&mut c.weather, 0, crate::settings::SHARE_FULL, crate::settings::SHARE_STEP),
                    // Shadows: drawn or not from the next frame (`viewer`, `shadows`)
                    46 => c.shadows = !c.shadows,
                    // Feet on Slopes: the legs fitted or not from the next
                    // frame (`feet`)
                    FEET_ON_SLOPES => c.feet_on_slopes = !c.feet_on_slopes,
                    // Were Form Armor: each were form made anew at once
                    // (`play::bare_were`)
                    WERE_FORM_ARMOR => c.were_form_armor = !c.were_form_armor,
                    // Footprints: laid from the next frame, or all let go
                    // (`viewer`, `footprints`)
                    FOOTPRINTS => c.footprints = !c.footprints,
                    // Improved Water: the water drawn so from the next frame
                    // (`viewer`, `render::water`)
                    IMPROVED_WATER => c.improved_water = !c.improved_water,
                    // Character Reflections: from the next frame, with
                    // Improved Water (`viewer`, `render::water`)
                    CHARACTER_REFLECTIONS => c.character_reflections = !c.character_reflections,
                    // Improved Sky: the sky shaded so from the next frame
                    // (`sky::improved`, `render::skyglow`)
                    IMPROVED_SKY => c.improved_sky = !c.improved_sky,
                    // World Distance: Retail, 1.5x, 2x, 3x round (2x the most
                    // in a page and on a phone), the zones streamed in or let
                    // go at the next frame (`stream::Streamer::update`)
                    WORLD_DISTANCE => c.world_distance = world_distance_step(crate::settings::world_distance_drawn(&c), d),
                    // Ground Fog: the fog's fans from the next frame (`fx`,
                    // `render::fog16`)
                    47 => c.ps2_fog = !c.ps2_fog,
                    // Sun Shadows: cast or not from the next frame, with
                    // Dynamic Lighting on (`viewer`, `render::sunshadow`)
                    53 => c.sun_shadows = !c.sun_shadows,
                    // Light Shadows: cast or not from the next frame, with
                    // Dynamic Lighting on (`viewer`, `render::lightshadow`)
                    56 => c.light_shadows = !c.light_shadows,
                    // Ray Tracing: Sun Shadows traced or drawn from the next
                    // frame, on a card that traces (`viewer`, `render::rt`);
                    // turned on, Vulkan tried again where a try failed
                    // (`gpustart::turned_on`)
                    RAY_TRACING => {
                        c.ray_tracing = !c.ray_tracing;
                        #[cfg(not(target_arch = "wasm32"))]
                        if c.ray_tracing {
                            crate::gpustart::turned_on();
                        }
                    }
                    // Traced Light: Off, Sky Light, Bounce Light in turn,
                    // from the next frame (`viewer`, `render::rtgi`)
                    TRACED_LIGHT => c.traced_light = (c.traced_light as i32 + d.signum()).rem_euclid(3) as u8,
                    // Dark Places: Painted Fill or Torches Only, from the
                    // next frame, nothing made again (`render::rt::Dark`)
                    DARK_PLACES => c.dark_places = (c.dark_places as i32 + d.signum()).rem_euclid(2) as u8,
                    TRACED_REFLECTIONS => c.traced_reflections = !c.traced_reflections,
                    // VR Headset: read as the game starts (`vr::headset::open`)
                    // off at once, on at a second press: the page's warning
                    // (`VR_WARNING`) taken first (`arm`)
                    VR_HEADSET => {
                        if c.vr_headset {
                            c.vr_headset = false;
                        } else if self.arm(cues) {
                            c.vr_headset = true;
                            cues.push(8);
                        }
                    }
                    // Snap Turn: from the next push (`viewer::App::sticks`)
                    SNAP_TURN => {
                        let all = crate::settings::SNAP_TURNS;
                        let at = all.iter().position(|&v| v == c.snap_turn).unwrap_or(0) as i32;
                        c.snap_turn = all[(at + d.signum()).rem_euclid(all.len() as i32) as usize];
                    }
                    // Turn Direction: from the next push (`mouse::right_is_right`)
                    VR_TURN => c.vr_turn_game = !c.vr_turn_game,
                    // Motion Controllers: from the next frame (`viewer::App::vr_hands`)
                    VR_HAND => {
                        use crate::vr::hands::Main;
                        let all = [Main::Right, Main::Left, Main::Off];
                        let at = all.iter().position(|&v| v == c.vr_hand).unwrap_or(0) as i32;
                        c.vr_hand = all[(at + d.signum()).rem_euclid(3) as usize];
                    }
                    // Spell Ring: from the next frame (`vr::ring`)
                    VR_RING => c.vr_ring = !c.vr_ring,
                    // View Lock: off at once, on at a second press, as it can
                    // make one sick; from the next frame (`vr::lock`)
                    VR_LOCK => {
                        if c.vr_lock {
                            c.vr_lock = false;
                        } else if self.arm(cues) {
                            c.vr_lock = true;
                            cues.push(8);
                        }
                    }
                    // Voice Commands: from the next hold (`vr::voice`)
                    VR_VOICE => c.vr_voice = !c.vr_voice,
                    // Fill Window: from the next frame (`vr::headset`)
                    VR_FILL => c.vr_fill = !c.vr_fill,
                    // Shadow Distance: a step of 125 from the game's 250 to
                    // 1000, the shadows' reach from the next frame (`viewer`)
                    57 => {
                        let v = c.shadow_distance as i32 + d.signum() * SHADOW_DISTANCE_STEP as i32;
                        if (SHADOW_DISTANCE_GAME as i32..=SHADOW_DISTANCE_MAX as i32).contains(&v) {
                            c.shadow_distance = v as u16;
                            cues.push(11);
                        } else {
                            cues.push(9);
                        }
                    }
                    // Field of View: a step of 5 degrees from 45 to 95, the
                    // game's 55 between; the world drawn and culled through it
                    // from the next frame (`walker::Walker::view`)
                    FIELD_OF_VIEW => slide(&mut c.fov, crate::settings::FOV_MIN, crate::settings::FOV_MAX, crate::settings::FOV_STEP),
                    // Ambient Occlusion: its passes over the world from the
                    // next frame (`viewer`, `render::ao`)
                    54 => c.ambient_occlusion = !c.ambient_occlusion,
                    // Personal Light: the player's own light lit or not from
                    // the next frame, under every lighting (`Play::point_light`)
                    PERSONAL_LIGHT => c.personal_light = !c.personal_light,
                    // Texture Filtering: Off, 2x, 4x, 8x, 16x round, from the
                    // next frame (`viewer`, `render::set_anisotropy`)
                    TEXTURE_FILTERING => {
                        let all = render::ANISOTROPY_STEPS;
                        let at = all.iter().position(|&k| k == c.texture_filtering).unwrap_or(0);
                        c.texture_filtering = all[(at + if d < 0 { all.len() - 1 } else { 1 }) % all.len()];
                    }
                    // Edge Smoothing and Glow: their passes from the next
                    // frame (`viewer`, `render::finish`); Glow Off, Halo,
                    // Full round
                    EDGE_SMOOTHING => c.edge_smoothing = !c.edge_smoothing,
                    GLOW => {
                        let all = GLOW_LOOKS;
                        let at = all.iter().position(|&(k, _)| k == c.glow).unwrap_or(0);
                        c.glow = all[(at + if d < 0 { all.len() - 1 } else { 1 }) % all.len()].0;
                    }
                    TERRAIN_BLENDING => c.terrain_blending = !c.terrain_blending,
                    PROCEDURAL_GRASS => c.procedural_grass = !c.procedural_grass,
                    WET_SURFACES => c.wet_surfaces = !c.wet_surfaces,
                    // Underwater Life: Off, Light, Full, from the next frame
                    // (`sealife`)
                    UNDERWATER_LIFE => c.underwater_life = (c.underwater_life as i32 + d.signum()).rem_euclid(3) as u8,
                    // Advanced Weather: Off, On, Ultra, from the next frame
                    // (`tempest`)
                    ADVANCED_WEATHER => c.advanced_weather = (c.advanced_weather as i32 + d.signum()).rem_euclid(3) as u8,
                    MATERIAL_DETAIL => c.material_detail = !c.material_detail,
                    // HDR Lighting: Dynamic Lighting's range from the next
                    // frame (`viewer`, `render::set_hdr`)
                    HDR_LIGHTING => c.hdr_lighting = !c.hdr_lighting,
                    // Particles: their blend from the next frame (`viewer`,
                    // `render::Renderer::set_ps2_particles`)
                    63 => c.ps2_particles = !c.ps2_particles,
                    // Spell Effects: on to the next of 24, 32 .. 96 (a number
                    // between, one client.opt held, to the one past it); the
                    // spells' limits from the next frame and the server told
                    // (`Play::spells_frame`, `Play::agree_spell_effects`)
                    SPELL_EFFECTS => {
                        let (lo, hi, by) = (crate::settings::SPELL_FX_GAME as i32, crate::settings::SPELL_FX_MAX as i32, crate::settings::SPELL_FX_STEP as i32);
                        let v = c.spell_effects as i32;
                        if (d < 0 && v > lo) || (d > 0 && v < hi) {
                            let off = v - lo;
                            let to = if d > 0 { lo + (off / by + 1) * by } else { lo + (off - 1).div_euclid(by) * by };
                            c.spell_effects = to.clamp(lo, hi) as u8;
                            cues.push(11);
                        } else {
                            cues.push(9);
                        }
                    }
                    // Number Colors: round Default and the palette, the next
                    // number drawn in it and the server told from the next
                    // frame whether to tag them (`Session::agree_number_tags`)
                    64..=69 | 80 | 81 | crate::numcolor::TAKEN_ITEM => {
                        if let Some(row) = crate::numcolor::row_of_item(self.item) {
                            c.number_colors[row] = crate::numcolor::step(c.number_colors[row], d);
                        }
                    }
                    // DPS Meter: the server told from the next frame
                    // (`Session::agree_dps_meter`), the panel drawn or not
                    70 => c.dps_meter = !c.dps_meter,
                    // DPS Meter Shows: the panel's view from the next frame
                    71 => c.dps_view = c.dps_view.other(),
                    // DPS Meter Columns: round the DPS alone, with the HPS,
                    // with the HPS and Power, from the next frame (`dpsmeter`)
                    DPS_COLUMNS => c.dps_columns = c.dps_columns.step(d),
                    // DPS Meter Sort: round the columns shown
                    DPS_SORT => c.dps_sort = c.dps_sort.step(c.dps_columns, d),
                    DPS_HIDE_MERCS => c.dps_hide_mercenary = !c.dps_hide_mercenary,
                    // Mercs as Own Rows: each merc a row of its own, from the
                    // next frame (`dpsmeter`)
                    DPS_MERC_ROWS => c.dps_merc_rows = !c.dps_merc_rows,
                    // DPS Meter Lines: round All, 5, 10, 15, 20, 25
                    DPS_LINES => c.dps_lines = crate::dpsmeter::lines_step(c.dps_lines, d),
                    // Faction Tracker: the server told from the next frame
                    // (`Session::agree_faction_track`), the panel drawn or not
                    FACTION_TRACK => c.faction_track = !c.faction_track,
                    // Faction Tracker Shows: round Number, Bar, Both
                    FACTION_TRACK_STYLE => c.faction_track_style = c.faction_track_style.step(d),
                    // Item Links: the server told from the next frame
                    // (`Session::agree_item_links`), the chat box's links drawn
                    // or plain, the windows closed when off (`itemlink`)
                    73 => c.item_links = !c.item_links,
                    // Chat Always Shown (ticket 1914): the box from the next
                    // frame (`chat::WndChat::always`)
                    89 => c.chat_always = !c.chat_always,
                    // HUD Scale: the interface's own (the Controller's,
                    // petition 2912), the HUD drawn and pointed at so from the
                    // next frame (`hudlayout::scale`)
                    HUD_SCALE if c.pc_mode => slide(&mut c.hud_scale, HUD_SCALE_MIN, HUD_SCALE_MAX, 5),
                    HUD_SCALE => slide(&mut c.controller_hud_scale, HUD_SCALE_MIN, HUD_SCALE_MAX, 5),
                    // Nameplate Size: the interface's own (the Controller's,
                    // petition 2908 and the owner's of 2026-11-24)
                    NAMEPLATE_SCALE if c.pc_mode => slide(&mut c.nameplate_scale, NAMEPLATE_MIN, 200, 5),
                    NAMEPLATE_SCALE => slide(&mut c.controller_nameplate_scale, NAMEPLATE_MIN, 200, 5),
                    // the numbers' sizes (petition 3807), from the next number
                    370..=373 => {
                        if let Some(row) = crate::numsize::row_of_item(self.item) {
                            slide(&mut c.number_sizes[row], crate::numsize::MIN, crate::numsize::MAX, crate::numsize::STEP);
                        }
                    }
                    CHAT_WIDTH => slide(&mut c.chat_width, 50, 125, 5),
                    CHAT_ROWS => slide(&mut c.chat_rows, 3, 12, 1),
                    // Hotkey Label Size (petition 2945): the PC bars' key
                    // names from the next frame (`hudmenu::shortcut_label`)
                    HOTKEY_LABEL => slide(&mut c.hotkey_label_scale, crate::settings::HOTKEY_LABEL_MIN, 100, 5),
                    CHAT_OPACITY => slide(&mut c.chat_opacity, 0, 100, 5),
                    CHAT_FADE_DELAY => slide(&mut c.chat_fade_seconds, 0, 120, 1),
                    // Chat Text Size (the client's own): every chat window's
                    // text a pixel taller or shorter a press, from the next
                    // frame (`ui::TextScale`)
                    CHAT_TEXT_SIZE => slide(&mut c.chat_text_size, crate::settings::CHAT_TEXT_MIN, crate::settings::CHAT_TEXT_MAX, 1),
                    // Wake on New Chat: Off, Active Tab, Any Tab (petition 2953)
                    CHAT_WAKE_ON_MESSAGE => {
                        let at = if !c.chat_wake_on_message { 0 } else if c.chat_wake_any_tab { 2 } else { 1 };
                        let next = (at + d.signum()).rem_euclid(3);
                        c.chat_wake_on_message = next != 0;
                        c.chat_wake_any_tab = next == 2;
                    }
                    SPELL_BAR_SIZE => {
                        let piece = crate::hudlayout::Piece::SpellBars;
                        let old = crate::hudlayout::piece_scale_percent(piece);
                        let next = (old as i32 + d.signum() * 5).clamp(50, 200) as u16;
                        if next != old {
                            crate::hudlayout::set_piece_scale_percent(piece, next);
                            self.spell_bar_scale_edited = true;
                            cues.push(11);
                        } else { cues.push(9); }
                    }
                    INLINE_CHAT => c.inline_chat = !c.inline_chat,
                    // Stacked Spell Bars (ticket 1913): from the next frame
                    // (`hudmenu::Stacked`)
                    90 => c.stacked_bars = !c.stacked_bars,
                    ITEM_QUICKBARS => c.second_item_bar = !c.second_item_bar,
                    // Spell Bar Opacity (ticket 1953): the stacked bars' frames
                    // from the next frame (`hudmenu::HudMenus::draw_stacked`)
                    SPELL_BAR_OPACITY => slide(&mut c.spell_bar_opacity, 0, 100, 10),
                    // Slot Highlight (petition 7366): the chosen slot's outline
                    // from the next frame (`hudmenu::slot_highlight`)
                    SLOT_HIGHLIGHT => c.slot_highlight = crate::numcolor::step(c.slot_highlight, d),
                    // Spell Bar Layout (2026-11-18): Stacked or 2 Columns, the
                    // stacked bars from the next frame
                    // (`hudmenu::HudMenus::draw_stacked`)
                    SPELL_BAR_LAYOUT => c.spell_bar_layout = c.spell_bar_layout.other(),
                    // Utility Bar Layout (2026-11-18): Upper Left or Below,
                    // the Utility Bars put where it has them (a move of
                    // theirs, from the other side, forgotten)
                    UTILITY_LAYOUT => {
                        c.utility_layout = c.utility_layout.other();
                        crate::hudlayout::reset_piece(crate::hudlayout::Piece::UtilityBars);
                    }
                    // Pets Pass Through (ticket 1977): every creature's capsule
                    // set again from the next frame (`Play::place_actors`)
                    PETS_PASS => c.pets_pass = !c.pets_pass,
                    PLAYERS_PASS => c.players_pass = !c.players_pass,
                    // Same Shortcuts on Every Character (ticket 1987): the
                    // account's quick-chat menus from the next frame
                    // (`Play::sync_shortcuts`)
                    SHARED_SHORTCUTS => c.shared_shortcuts = !c.shared_shortcuts,
                    // Auto Save Options (ticket 2002): from the next step
                    // back (`WndOptions::keep`)
                    AUTO_SAVE => c.auto_save = !c.auto_save,
                    // the Chat Tabs rows (ticket 1951): the kind's lines to
                    // Main or a tab, round Main and the four (LFG's closed too,
                    // after the last), from the next
                    // line (`chat::WndChat::set_tabs`)
                    item if chat_tab_kind(item).is_some() => {
                        let k = chat_tab_kind(item).unwrap_or(0);
                        let closed = crate::chat::TABS as i32 + 1;
                        let n = closed + i32::from(item == CHAT_TAB_LFG);
                        let at = if c.chat_tabs[k] == crate::chat::LFG_CLOSED { closed } else { c.chat_tabs[k] as i32 };
                        let to = (at + if d < 0 { n - 1 } else { 1 }).rem_euclid(n);
                        c.chat_tabs[k] = if to == closed { crate::chat::LFG_CLOSED } else { to as u8 };
                    }
                    // Auto-Cast and Auto Target (`autocast`): from the next
                    // game frame
                    78 => c.auto_cast = !c.auto_cast,
                    79 => c.auto_target = !c.auto_target,
                    // Auto-Cast Group Heals (petition 3915): the next auto heal
                    AUTO_HEAL_GROUP => c.auto_heal_group = !c.auto_heal_group,
                    // Auto Target Swap (petition 3921): the next game frame
                    AUTO_TARGET_SWAP => c.auto_target_swap = !c.auto_target_swap,
                    // Auto-Cast Take Turns (petitions 4909, 4910): the next
                    // auto cast
                    AUTO_TAKE_TURNS => c.auto_take_turns = !c.auto_take_turns,
                    // the Music Player (`jukebox`): on or off at the next
                    // frame (`Play`'s `Sound::jukebox`); with no disc tracks
                    // it stays off
                    MUSIC_PLAYER => {
                        crate::jukebox::set_playing(!crate::jukebox::playing());
                        if crate::jukebox::count() == 0 {
                            cues.push(9);
                        }
                    }
                    // Music Track: round the disc's list, the new one started
                    // while the player is on
                    MUSIC_TRACK => c.music_track = crate::jukebox::step(d).min(255) as u8,
                    MUSIC_SHUFFLE => c.music_shuffle = !c.music_shuffle,
                    MUSIC_REPEAT => c.music_repeat = crate::jukebox::repeat_step(c.music_repeat, d),
                    // Weapon Swap Back (work board 1581): a weapon set's next
                    // 0x0022 (`gear::use_message`)
                    WEAPON_SWAP_BACK => c.weapon_swap_back = !c.weapon_swap_back,
                    // Auto Weapon Swap (jibrish, 2026-12-07): the next
                    // ability's 0x0032 (`Play::use_skill_tail`)
                    AUTO_WEAPON_SWAP => c.auto_weapon_swap = !c.auto_weapon_swap,
                    // Auto Loot (petition 3008): the next corpse opened
                    // (`Play::auto_loot`)
                    AUTO_LOOT => c.auto_loot = !c.auto_loot,
                    // Attack With Abilities (petition 3015): the next attack
                    // ability (`Play::attack_with_ability`)
                    ATTACK_ABILITIES => c.attack_abilities = !c.attack_abilities,
                    // R2 Channel Switch: R2's next hold (`Play::chat_channel_step`)
                    R2_CHANNELS => c.r2_channels = !c.r2_channels,
                    HOLD_SCROLL => c.hold_scroll = !c.hold_scroll,
                    // Move Touch Pad: the pad's parts dragged and pinched once
                    // the menu is left (`touch::editing`); a mode, not kept
                    MOVE_TOUCH => crate::touch::set_editing(!crate::touch::editing()),
                    // Button Layout: Classic or Bottom, the pad laid out so
                    // from the next frame
                    TOUCH_LAYOUT => c.touch_low_start = !c.touch_low_start,
                    // Reset Touch Pad: the sizes, the edge and every move the
                    // pad's as it was (kept as the other rows are)
                    RESET_TOUCH => {
                        if self.arm(cues) {
                            let tall = crate::touch::tall_here();
                            c = c.with_touch_opts(tall, &crate::touch::reset_opts(c.touch_opts(tall)));
                            cues.push(8);
                        }
                    }
                    // Move HUD: the HUD's pieces dragged once the menu is left
                    // (`hudlayout`); not an option kept, so Triangle leaves it
                    76 => crate::hudlayout::set_unlocked(!crate::hudlayout::unlocked()),
                    // Reset HUD: every piece back at once, kept, either way
                    // as ✕ does it (`select`)
                    77 => {
                        if self.arm(cues) {
                            crate::hudlayout::reset();
                            cues.push(8);
                        }
                    }
                    // Reset DPS Meter: done either way, as ✕ does it (`select`)
                    72 => {
                        if self.arm(cues) {
                            crate::dpsmeter::ask_reset();
                            cues.push(8);
                        }
                    }
                    // Dynamic Lighting: the world lit per fragment or the
                    // PS2's way from the next frame (`viewer`, `lights`)
                    52 => c.dynamic_lighting = !c.dynamic_lighting,
                    // Output Device: the sound opened there from the next
                    // frame (`audio::retarget`)
                    32 => step_output(&mut c, &crate::audio::outputs().listed.map(|l| l.1).unwrap_or_default(), d),
                    // Display: the window's own, carried out on the next
                    // frame (`display`, `viewer`)
                    33 => crate::display::ask(!crate::display::full()),
                    22 if c.pc_mode => c.pc_action_rows = 1 + (c.pc_action_rows.clamp(1, 4) - 1 + if d < 0 { 3 } else { 1 }) % 4,
                    22 => {
                        let (lo, n) = (crate::settings::ABILITY_BARS_GAME, crate::hudmenu::MAX_BARS as u8 - crate::settings::ABILITY_BARS_GAME + 1);
                        c.ability_bars = lo + (c.ability_bars.saturating_sub(lo).min(n - 1) + if d < 0 { n - 1 } else { 1 }) % n;
                    }
                    13 => slide(&mut c.brightness, 0, BRIGHTNESS_STEPS, 1),
                    // Max Brightness and Saturation: the world's levels from
                    // the next frame (`viewer`, `settings::levels`)
                    MAX_BRIGHTNESS => slide(&mut c.max_brightness, crate::settings::MAX_BRIGHTNESS_MIN, crate::settings::MAX_BRIGHTNESS_MAX, crate::settings::MAX_BRIGHTNESS_STEP),
                    SATURATION => slide(&mut c.saturation, crate::settings::SATURATION_MIN, crate::settings::SATURATION_MAX, crate::settings::SATURATION_STEP),
                    23 => {
                        // on to the next of 24, 32 .. 200, 204 (a number
                        // between them, one client.opt held, to the one past it)
                        let (lo, hi, by) = (ENTITY_SLOTS_GAME as i32, ENTITY_SLOTS_MAX as i32, ENTITY_SLOTS_STEP as i32);
                        let v = c.entity_slots as i32;
                        if (d < 0 && v > lo) || (d > 0 && v < hi) {
                            let off = v - lo;
                            let to = if d > 0 { lo + (off / by + 1) * by } else { lo + (off - 1).div_euclid(by) * by };
                            c.entity_slots = to.clamp(lo, hi) as u8;
                            cues.push(11);
                        } else {
                            cues.push(9);
                        }
                    }
                    20 => slide(&mut c.fog, 0, crate::fog::STEPS, 1),
                    // the touch rows: the pad drawn and touched so from the
                    // next frame (`viewer`, `touch::layout`, `TouchPad::draw`)
                    // the sizes and the edge of the window as it is held now,
                    // upright or sideways (`touch_shape`)
                    59 | 60 | 62 => {
                        let tall = crate::touch::tall_here();
                        let mut t = c.touch_shape(tall);
                        match self.item {
                            59 => slide(&mut t.stick, TOUCH_SIZE_MIN, TOUCH_SIZE_MAX, TOUCH_SIZE_STEP),
                            60 => slide(&mut t.buttons, TOUCH_SIZE_MIN, TOUCH_SIZE_MAX, TOUCH_SIZE_STEP),
                            _ => slide(&mut t.edge, 0, TOUCH_EDGE_MAX, TOUCH_EDGE_STEP),
                        }
                        c.set_touch_shape(tall, t);
                    }
                    61 => slide(&mut c.touch_opacity, TOUCH_OPACITY_MIN, TOUCH_OPACITY_MAX, TOUCH_OPACITY_STEP),
                    15 => slide(&mut c.camera_distance, CAMERA_MIN, CAMERA_MAX, CAMERA_STEP),
                    THIRD_PERSON_TURN | FIRST_PERSON_TURN => {
                        let t = if self.item == FIRST_PERSON_TURN { &mut c.first_person_turn } else { &mut c.third_person_turn };
                        if (d < 0 && *t > TURN_MIN) || (d > 0 && *t < TURN_MAX) {
                            *t = (*t as i32 + d.signum() * TURN_STEP as i32).clamp(TURN_MIN as i32, TURN_MAX as i32) as u16;
                            cues.push(11);
                        } else {
                            cues.push(9);
                        }
                    }
                    27 => step_name_distance(&mut c, d, cues),
                    24 => {
                        let v = &mut c.entity_view;
                        if (d < 0 && *v > ENTITY_VIEW_GAME) || (d > 0 && *v < ENTITY_VIEW_MAX) {
                            *v = (*v as i32 + d.signum() * ENTITY_VIEW_STEP as i32).clamp(ENTITY_VIEW_GAME as i32, ENTITY_VIEW_MAX as i32) as u16;
                            cues.push(11);
                        } else {
                            cues.push(9);
                        }
                    }
                    14 => {
                        let all = FrameRate::ALL;
                        let at = all.iter().position(|&r| r == crate::settings::frame_rate()).unwrap_or(0);
                        c.frame_rate = Some(all[(at + if d < 0 { all.len() - 1 } else { 1 }) % all.len()]);
                    }
                    _ => {}
                }
                crate::settings::set_client(c);
            }
            _ => {}
        }
        // (Texture Folder, Reset DPS Meter and Settings Transfer's rows make
        // their own sound)
        let inert = (self.item == 26 && cfg!(target_arch = "wasm32")) || self.item == MASTER_VOLUME || self.item == 55 || self.item == 72 || self.item == 77 || self.item == RESET_TOUCH || self.item == CHAT_FADE_DELAY || transfer_row(self.item).is_some() || preset_of_row(self.item).is_some();
        let slides = matches!(self.item, 3 | 4) || slider_at(self.item).is_some();
        if !slides && !inert && ((0..=11).contains(&self.item) || extended(self.item)) {
            cues.push(11);
        }
        // the game snaps under 0.05 to silence; the finer steps under 0.1
        // (`volume_step`, Heirloom petition 3261) snap only what is left of
        // a float's error
        if d < 0 {
            if o.fx_volume < FINE_SNAP {
                o.fx_volume = F::ZERO;
            }
            if o.music_volume < FINE_SNAP {
                o.music_volume = F::ZERO;
            }
        } else {
            if F::new(0.95) < o.fx_volume {
                o.fx_volume = F::ONE;
            }
            if F::new(0.95) < o.music_volume {
                o.music_volume = F::ONE;
            }
        }
        // a volume: on the device as snapped (0 silent), and kept the moment
        // it changes (`settings::keep_volumes`), the client's own: the game
        // keeps it only with Save Changes and Triangle on the menu puts it
        // back, so a volume turned down came back at the menu's Triangle, or
        // at the next world entry or start when the window closed another
        // way (the owner, 2026-11-17: "players turn off sound or turn it down
        // and the sounds or music comes back"). What Triangle puts back is
        // the volume kept.
        if matches!(self.item, 3 | 4) {
            let (cls, v) = if self.item == 3 { (0, o.fx_volume) } else { (1, o.music_volume) };
            ups.push(OptionsUp::Volume(cls, v));
            self.saved.fx_volume = o.fx_volume;
            self.saved.music_volume = o.music_volume;
            crate::settings::keep_volumes(o.fx_volume, o.music_volume);
        }
    }

    /// `Select`: X on the menu opens a page (its window 440 wide, six to
    /// eight rows, an empty title; the client's Controls and Macros 600 wide
    /// over the middle of the frame, as many rows as fit), the client's
    /// Extended its menu of categories (a window as the menu's, titled
    /// Extended, over it) and X there a category's page (`page_window`), or
    /// on Save Changes asks (true).
    fn select(&mut self, vui: &Vui, r: &dyn Raster, cues: &mut Vec<i32>, ups: &mut Vec<OptionsUp>) -> bool {
        if self.page == -1 && self.sel == MODE_ROW {
            self.choose_ui(!crate::settings::pc_mode(), cues);
            return false;
        }
        if self.page == 3 && self.search.open {
            match self.search.results.get(self.search.sel.max(0) as usize).copied().filter(|_| (self.search.sel as usize) < SEARCH_MOST) {
                Some((c, item)) => {
                    cues.push(8);
                    self.go_to_row(vui, r, c, item);
                }
                None => cues.push(9),
            }
            return false;
        }
        if self.page == 3 && self.grp.is_none() && self.grp_sel == top_folders().len() as i32 {
            cues.push(8);
            self.begin_search(self.now);
            return false;
        }
        if self.page == 3 && self.grp.is_none() {
            cues.push(8);
            let tops = top_folders();
            let g = self.grp_sel.clamp(0, tops.len() as i32 - 1) as usize;
            self.grp = Some(g);
            self.sub = None;
            self.cat_sel = 0;
            let p = self.path();
            match lone(&p) {
                // a folder of one page: its page at once
                Some(c) => self.open_category(vui, r, c),
                None => Self::extended_window(vui, r, &self.window, &mut self.window5, 300, entries(&p).len(), tops[g]),
            }
            return false;
        }
        if self.page == 3 && self.cat.is_none() {
            cues.push(8);
            let outer = self.path();
            let es = entries(&outer);
            let k = (if self.sub.is_some() { self.sub_sel } else { self.cat_sel }).clamp(0, es.len() as i32 - 1) as usize;
            match es[k] {
                Entry::Page(c) => self.open_category(vui, r, c),
                // a folder in the folder: its menu in the folder's place
                // (`folders_fit`: a folder in one holds pages alone)
                Entry::Folder(f) => {
                    self.sub = Some(k);
                    self.sub_sel = 0;
                    let p = self.path();
                    match lone(&p) {
                        Some(c) => self.open_category(vui, r, c),
                        None => Self::extended_window(vui, r, &self.window, &mut self.window6, 300, entries(&p).len(), &titled(&outer, f)),
                    }
                }
            }
            return false;
        }
        // A click may move the highlight and confirm before the next draw.
        if let Some(item) = self.cursor_row(self.row) {
            let mut c = crate::settings::client();
            c.pc_cursor.select(item);
            crate::settings::set_client(c);
            cues.push(11);
            return false;
        }
        // ✕ on Texture Folder shows it, as left and right do (`change`); on
        // any other row of a page it does nothing, as on the game's
        if self.page == 3 && self.cat.is_some() && self.item == 55 {
            cues.push(if crate::texpack::open_folder() { 8 } else { 9 });
            return false;
        }
        // and on a Graphics Preset row puts its preset on, at a second press
        // (`preset_press`)
        if self.page == 3 && self.cat.is_some() && preset_of_row(self.item).is_some() {
            let mut c = crate::settings::client();
            self.preset_press(&mut c, cues);
            crate::settings::set_client(c);
            return false;
        }
        // and on Rebuild Pack Cache rebuilds it, at a second press (`arm`)
        if self.page == 3 && self.cat.is_some() && self.item == PACK_REBUILD {
            if self.arm(cues) {
                crate::texpack::rebuild_cache();
                cues.push(8);
            }
            return false;
        }
        // and on Reset DPS Meter it resets, as left and right do, at a second
        if self.page == 3 && self.cat.is_some() && self.item == 72 {
            if self.arm(cues) {
                crate::dpsmeter::ask_reset();
                cues.push(8);
            }
            return false;
        }
        if self.page == 3 && self.cat.is_some() && self.item == DPS_HIDE_MERCS {
            if crate::settings::qol::item_off(self.item, TARGET_LEVEL) {
                cues.push(9);
            } else {
                crate::settings::toggle_dps_hide_mercenary();
                cues.push(11);
            }
            return false;
        }
        if self.page == 3 && self.cat.is_some() && self.item == DPS_MERC_ROWS {
            if crate::settings::qol::item_off(self.item, TARGET_LEVEL) {
                cues.push(9);
            } else {
                crate::settings::toggle_dps_merc_rows();
                cues.push(11);
            }
            return false;
        }
        // Settings Transfer's rows: play's to do, where they can be done
        if self.page == 3
            && self.cat.is_some()
            && let Some(row) = transfer_row(self.item)
        {
            self.transfer_act(row, cues, ups);
            return false;
        }
        // Load HUD Layout: the one shown loaded (petition 2947)
        if self.page == 3 && self.cat.is_some() && self.item == HUD_PROFILE {
            match crate::hudlayout::picked() {
                Some(name) => {
                    crate::hudlayout::load_profile(&name);
                    self.hud_said = Some((HUD_PROFILE, format!("Loaded {name}")));
                    cues.push(8);
                }
                None => cues.push(9),
            }
            return false;
        }
        // Save HUD Layout: the HUD as it is kept under the row's name
        // (petition 3266)
        if self.page == 3 && self.cat.is_some() && self.item == HUD_SAVE {
            let (kept, said) = crate::hudlayout::save_picked();
            cues.push(if kept { 8 } else { 9 });
            self.hud_said = Some((HUD_SAVE, said));
            return false;
        }
        // Reset HUD Layout the same; Move HUD turns, as left and right turn it
        if self.page == 3 && self.cat.is_some() && self.item == 77 {
            if self.arm(cues) {
                crate::hudlayout::reset();
                cues.push(8);
            }
            return false;
        }
        // Reset Touch Layout and Move Controls the same (`change`)
        if self.page == 3 && self.cat.is_some() && self.item == RESET_TOUCH {
            if self.arm(cues) {
                let c = crate::settings::client();
                let tall = crate::touch::tall_here();
                crate::settings::set_client(c.with_touch_opts(tall, &crate::touch::reset_opts(c.touch_opts(tall))));
                cues.push(8);
            }
            return false;
        }
        if self.page == 3 && self.cat.is_some() && self.item == MOVE_TOUCH {
            crate::touch::set_editing(!crate::touch::editing());
            cues.push(11);
            return false;
        }
        if self.page == 3 && self.cat.is_some() && self.item == 76 {
            crate::hudlayout::set_unlocked(!crate::hudlayout::unlocked());
            cues.push(11);
            return false;
        }
        if self.page != -1 {
            cues.push(9);
            return false;
        }
        cues.push(8);
        self.row = 0;
        let rows = match self.sel {
            0 => 6,
            // with the client's Profanity Filter a row more
            1 => {
                if FEATURES & 0x200 != 0 {
                    9
                } else {
                    8
                }
            }
            // with the client's sound rows (`SOUND_ROWS`) under the game's
            2 => 7 + SOUND_ROWS.len() as i32,
            3 => {
                self.page = 3;
                self.grp = None;
                self.grp_sel = 0;
                self.sub = None;
                self.sub_sel = 0;
                self.cat = None;
                self.cat_sel = 0;
                self.armed = None;
                self.search.open = false;
                self.search.editing = false;
                Self::extended_window(vui, r, &self.window, &mut self.window4, 300, top_folders().len() + 1, EXTENDED);
                return false;
            }
            4 | 5 => {
                self.page = self.sel;
                if self.sel == 4 {
                    self.controls.reset();
                } else {
                    self.macros.reset();
                }
                self.window2.close(true);
                self.window2.init(vui, r, [320, 224], 600, ControlsPage::window_rows(vui.font_height(r)), 0);
                self.window2.open(false);
                self.window2.set_title(Some(&wide(if self.sel == 4 { CONTROLS } else { MACROS_PAGE })));
                return false;
            }
            _ => return true,
        };
        self.page = self.sel;
        self.page_window(vui, r, rows);
        false
    }

    /// An Extended menu or long page, as tall as its entries and legend.
    /// Extra rows grow upward from the Options menu's bottom edge so the
    /// title screen's menu stays clear.
    fn extended_window(vui: &Vui, r: &dyn Raster, menu: &Window, w: &mut Window, width: i32, entries: usize, title: &str) {
        let bottom = |w: &Window| w.top_left()[1] + w.size[1];
        w.close(true);
        w.init(vui, r, CENTER, width, menu_rows(entries), 0);
        w.open(false);
        w.set_title(Some(&wide(title)));
        w.center[1] += bottom(menu) - bottom(w);
    }

    /// Category `c`'s page open on its first row, titled where it is: the
    /// folder's name and its own ("HUD > Action Bars"; over a short menu the
    /// page hides that menu's title, and a long page takes its place).
    fn open_category(&mut self, vui: &Vui, r: &dyn Raster, c: usize) {
        self.cat = Some(c);
        self.row = 0;
        self.armed = None;
        let cat = category(c);
        let path = self.path();
        let entries = page_entries(cat);
        let long = entries > STANDARD_PAGE_ITEMS;
        // the Preset page's its menu entry's, "Graphics: High"
        let title = if cat.name == PRESET_PAGE { preset_label(&crate::settings::client()) } else { titled(&path, cat.name) };
        if long {
            Self::extended_window(vui, r, &self.window, &mut self.window2, 440, entries, &title);
        } else {
            self.page_window(vui, r, menu_rows(entries));
            self.window2.set_title(Some(&wide(&title)));
        }
    }

    /// The folders open, from the first menu's: its folder, and the folder
    /// in it where one is open.
    fn path(&self) -> Vec<&'static str> {
        let mut p = Vec::new();
        let Some(top) = self.grp.and_then(|g| top_folders().get(g).copied()) else { return p };
        p.push(top);
        if let Some(Entry::Folder(f)) = self.sub.and_then(|s| entries(&p).get(s).copied()) {
            p.push(f);
        }
        p
    }

    /// A reset's or a rebuild's press (jibrish, 2026-12-07: what cannot be
    /// taken back asks twice): the first arms it (sound 11, the page saying
    /// so, `page_note`), the second, while the row stays chosen, carries it
    /// out (true).
    fn arm(&mut self, cues: &mut Vec<i32>) -> bool {
        if self.armed == Some(self.item) {
            self.armed = None;
            true
        } else {
            self.armed = Some(self.item);
            cues.push(11);
            false
        }
    }

    /// A Graphics Preset row's press (left, right or ✕; jibrish, 2026-12-08,
    /// "low/medium/high/ultra"): the first arms it ("Press again to apply"),
    /// the second puts its preset's rows into `c` (sound 8), every other row
    /// as it was, kept as any row's change is (Save Changes); a row whose
    /// preset the rows are already does nothing (sound 9). Ray Tracing turned
    /// on so starts as its own row does (`gpustart::turned_on`).
    fn preset_press(&mut self, c: &mut ClientOptions, cues: &mut Vec<i32>) {
        let Some(p) = preset_of_row(self.item) else { return };
        if crate::presets::Preset::of(c) == Some(p) {
            self.armed = None;
            cues.push(9);
            return;
        }
        if self.arm(cues) {
            let was = c.ray_tracing;
            *c = p.apply(*c);
            // the page's title names the preset now ("Graphics: High")
            self.window2.set_title(Some(&wide(&preset_label(c))));
            #[cfg(not(target_arch = "wasm32"))]
            if c.ray_tracing && !was {
                crate::gpustart::turned_on();
            }
            #[cfg(target_arch = "wasm32")]
            let _ = was;
            cues.push(8);
        }
    }

    /// A standard page's window, 440 wide and `rows` high, over the menu's
    /// middle. Pages above eight rows share the top of an eight-row page
    /// and give up the empty title bar so the menus around it stay clear.
    fn page_window(&mut self, vui: &Vui, r: &dyn Raster, rows: i32) {
        self.window2.close(true);
        self.window2.init(vui, r, CENTER, 440, rows, 0);
        self.window2.open(false);
        if rows > 8 {
            self.window2.set_title(None);
            let mut eight = Window::default();
            eight.init(vui, r, CENTER, 440, 8, 0);
            eight.set_title(Some(&[]));
            self.window2.center[1] += eight.top_left()[1] - self.window2.top_left()[1];
        } else {
            self.window2.set_title(Some(&[]));
        }
    }

    /// `Back`: Triangle on a page goes back to the menu (on a category's,
    /// to its folder's menu, from there to the folder's it is in, if any, to
    /// Extended's folders, and from there to the menu; a folder's one page to
    /// the menu above that folder); on the menu, true to close.
    fn back(&mut self, cues: &mut Vec<i32>) -> bool {
        cues.push(8);
        self.armed = None;
        if self.page == 3 && self.search.open {
            self.search.open = false;
            return false;
        }
        if self.page == 3 && self.cat.is_some() {
            self.cat = None;
            // a folder of one page went with its page
            if self.sub.is_some() && lone(&self.path()).is_some() {
                self.sub = None;
            }
            if self.sub.is_none() && self.grp.is_some() && lone(&self.path()).is_some() {
                self.grp = None;
            }
            return false;
        }
        if self.page == 3 && self.sub.is_some() {
            self.sub = None;
            return false;
        }
        if self.page == 3 && self.grp.is_some() {
            self.grp = None;
            return false;
        }
        if self.page >= 0 {
            self.page = -1;
            return false;
        }
        true
    }

    /// `OnDrawSelf`: the Sound page previews the Battle Music choice, the
    /// menu, the page, then "Saving..." for four frames before the save
    /// (`SaveOptions`), which keeps them and applies.
    pub fn draw(&mut self, vui: &Vui, r: &mut dyn Raster, o: &GameOptions, ups: &mut Vec<OptionsUp>) {
        self.now = vui.time;
        self.hits.clear();
        let focused = !self.message.visible;
        if !focused {
            self.window.reset_tick_pulse(vui.time);
        }
        // m_music: on the Sound page Play(track), Random as Stop (silence
        // here too); off it StopNow, which hands the slot back
        let want = (self.page == 2).then_some(if o.battle < 9 { o.battle as i32 } else { 0 });
        if want != self.preview {
            ups.push(match want {
                Some(t) => OptionsUp::Preview(t),
                None => OptionsUp::PreviewEnd,
            });
            self.preview = want;
        }
        // Extended's categories stand in the menu's place (its window, where
        // it is): the menu under them would show its words through theirs
        if self.page == 3 {
            self.item = -1;
        } else {
            self.draw_menu(vui, r);
        }
        match self.page {
            0 => self.draw_game(vui, r, o),
            1 => self.draw_interface(vui, r, o),
            2 => self.draw_sound(vui, r, o),
            3 => {
                // A long page has its own title and takes the menu's place.
                if self.cat.is_none_or(|c| page_entries(category(c)) <= STANDARD_PAGE_ITEMS) {
                    let p = self.path();
                    // the deepest menu open, a folder's one page over the menu above it
                    if self.grp.is_none() || p.get(..1).is_some_and(|f| lone(f).is_some()) {
                        self.draw_groups(vui, r);
                    } else if self.sub.is_some() && lone(&p).is_none() {
                        self.draw_inner(vui, r);
                    } else {
                        self.draw_categories(vui, r);
                    }
                }
                if let Some(c) = self.cat {
                    self.draw_category(vui, r, c);
                }
                if self.search.editing {
                    self.search.edit.draw(vui, r, vui.time, &mut self.controls_cues);
                }
            }
            4 => self.controls.draw(vui, r, &mut self.window2, &mut self.controls_cues),
            5 => {
                self.macros.draw(vui, r, &mut self.window2, &mut self.controls_cues);
                self.macros.draw_edit(vui, r, &mut self.controls_cues);
            }
            _ => {}
        }
        let w = |id: i32| wide(vui.words.get(id, vui.language));
        if self.save_count != 0 {
            self.save_count -= 1;
            self.window3.init(vui, r, CENTER, 400, 3, 0);
            self.window3.open(true);
            self.window3.draw(vui, r);
            let width = self.window3.size[0];
            self.window3.text_box(vui, r, &w(1615), 40, 0, width - 80, 3, UI_COLORS[0], 8);
            if self.save_count == 0 {
                // SaveOptions: VIGameOptions::Save (a failure is said and
                // play goes on), then it closes and applies
                crate::settings::save(o);
                ups.push(OptionsUp::Apply);
            }
        }
        if self.message.visible {
            self.message.draw(vui, r, true);
        }
    }

    fn choose_ui(&mut self, pc: bool, cues: &mut Vec<i32>) {
        let was_pc = crate::settings::pc_mode();
        match crate::settings::set_ui_mode(pc) {
            Ok(()) => {
                // A mode switch is immediate; backing out still discards
                // other options according to the usual Save Changes rules.
                self.saved_client = self.saved_client.with_interface(crate::settings::client());
                // Each UI profile owns its HUD layout. A successful switch
                // accepts the outgoing profile's current scale and starts a
                // new Cancel baseline on the incoming one.
                if pc != was_pc {
                    self.saved_spell_bar_scale = crate::hudlayout::piece_scale_percent(crate::hudlayout::Piece::SpellBars);
                    self.spell_bar_scale_edited = false;
                }
                cues.push(11);
            }
            Err(e) => {
                crate::say(&format!("Could not save the interface selection: {e}"));
                cues.push(9);
            }
        }
    }

    /// A Settings Transfer row's ✕ (and Save's, Copy's and Paste's left and
    /// right): asked of play (sound 8) where it can be done, Load from
    /// Account's at its second ✕ (the first asks, sound 11); else the page
    /// says why (sound 9): Save and Load where no server offers them, Load
    /// with nothing saved, Copy on Android, the code rows before the world.
    fn transfer_act(&mut self, row: crate::acctsettings::Row, cues: &mut Vec<i32>, ups: &mut Vec<OptionsUp>) {
        use crate::acctsettings::{NOT_HERE, Row};
        let t = &mut self.transfer;
        let refused = match row {
            Row::Save | Row::Load if !t.offered => Some(NOT_HERE),
            Row::Load if t.picked().is_none() => Some("None saved on this account"),
            Row::Copy | Row::CopyUi | Row::CopyKeys if cfg!(target_os = "android") => Some("Use Save to Account"),
            Row::Copy | Row::CopyUi | Row::CopyKeys | Row::Paste if !t.in_world => Some("Only in the world"),
            _ => None,
        };
        if let Some(why) = refused {
            t.said = Some((row, why.to_string()));
            cues.push(9);
            return;
        }
        if row == Row::Load && !t.arm() {
            cues.push(11);
            return;
        }
        t.said = match row {
            Row::Save => Some((row, "Saving...".to_string())),
            Row::Load => Some((row, "Loading...".to_string())),
            Row::Copy | Row::CopyUi | Row::CopyKeys | Row::Paste => None,
        };
        ups.push(OptionsUp::Transfer(row));
        cues.push(8);
    }

    /// `DrawMenu`: UI Mode, Game, Interface, Sound, Extended, Controls
    /// and Macros, Save Changes, the selected one lit, and the legend two
    /// rows under the last.
    fn draw_menu(&mut self, vui: &Vui, r: &mut dyn Raster) {
        self.item = -1;
        self.window.draw(vui, r);
        let w = |id: i32| match id {
            -1 => EXTENDED.to_string(),
            -2 => CONTROLS.to_string(),
            -3 => MACROS_PAGE.to_string(),
            id => vui.words.get(id, vui.language).to_string(),
        };
        let width = self.window.size[0];
        let mode_focus = self.page == -1 && self.sel == MODE_ROW;
        let pc = crate::settings::pc_mode();
        self.window.text_box(vui, r, &wide("Mode"), 30, 0, 76, 1, UI_COLORS[mode_focus as usize], 0);
        if mode_focus { self.window.tick_r(vui, r, 25, 0, true); }
        for (name, selected, x, w, hit) in [("PC", pc, 106, 54, MODE_PC_HIT), ("Controller", !pc, 162, 124, MODE_PAD_HIT)] {
            self.window.draw_frame(vui, r, x, 0, w, 1, if selected { 96 } else { 64 });
            self.window.text_box(vui, r, &wide(name), x + 2, 0, w - 4, 1, UI_COLORS[selected as usize], 8);
            if self.page == -1 {
                let mut bounds = rows_rect(&self.window, vui, r, x, 0, w, 1);
                bounds[0] = self.window.top_left()[0] + x;
                self.hits.push(bounds, hit);
            }
        }
        for (k, id) in MENU.into_iter().enumerate() {
            let on = self.sel == k as i32;
            let s = if on { format!("|q{}|w", w(id)) } else { w(id) };
            self.window.text_box(vui, r, &wide(&s), 40, k as i32 + 1, width - 80, 1, UI_COLORS[on as usize], 8);
            if self.page == -1 {
                self.hits.push(rows_rect(&self.window, vui, r, 40, k as i32 + 1, width - 80, 1), k as i32);
            }
        }
        let legend = wide(&format!("|x {}   |t {}", w(212), w(753)));
        self.window.text(vui, r, &legend, 40, MENU_ROWS - 1, UI_COLORS[0], 0);
    }

    /// A page's rows: its labels, the tick, and each value in its frame
    /// (the arrows on the selected one); a value `None` is a slider drawn by
    /// the caller. The pages start a row down.
    fn draw_rows(&mut self, vui: &Vui, r: &mut dyn Raster, labels: &[Vec<u16>], values: &[Option<Vec<u16>>]) {
        self.draw_rows_painted(vui, r, labels, values, &[]);
    }

    fn cursor_row(&self, row: i32) -> Option<i32> {
        if self.page != 3 { return None; }
        let &item = category(self.cat?).items.get(row as usize)?;
        matches!(item, pc_cursor::SYSTEM..=pc_cursor::ARROW).then_some(item)
    }

    /// The rows over the open page's first item (`page_lead`).
    fn lead(&self) -> i32 {
        if self.page != 3 { return 0; }
        self.cat.map_or(0, |c| page_lead(category(c)))
    }

    /// `draw_rows` with a value drawn in its own colour where `paints` gives
    /// one (a Number Colors row's, `numcolor::swatch`), shadowed so a light
    /// one reads on the window; every other as the game's pages draw them.
    fn draw_rows_painted(&mut self, vui: &Vui, r: &mut dyn Raster, labels: &[Vec<u16>], values: &[Option<Vec<u16>>], paints: &[Option<[f32; 4]>]) {
        self.window2.draw(vui, r);
        let width = self.window2.size[0];
        let first = self.lead() + 1;
        for (k, label) in labels.iter().enumerate() {
            let c = UI_COLORS[(self.row == k as i32) as usize];
            self.window2.text_box(vui, r, label, 40, k as i32 + first, width - 80, 1, c, 0);
            self.hits.push(rows_rect(&self.window2, vui, r, 40, k as i32 + first, width - 176 - 48, 1), LABEL + k as i32);
        }
        if (0..labels.len() as i32).contains(&self.row) {
            self.window2.tick_r(vui, r, 36, self.row + first, true);
        }
        for (k, v) in values.iter().enumerate() {
            let Some(v) = v else { continue };
            let row = k as i32 + first;
            let arrows = self.row == k as i32 && self.cursor_row(self.row).is_none();
            self.window2.draw_frame(vui, r, width - 176, row, 132, 1, if arrows { 96 } else { 64 });
            let (c, shadow) = paints.get(k).copied().flatten().map_or((UI_COLORS[0], 0), |c| (c, 1));
            if shadow != 0 && crate::accessibility::Vision::item(self.item) {
                // A pale sample needs a dark field on the parchment.
                let x = self.window2.top_left()[0] + width - 176;
                let y = self.window2.row_center(vui, r, row)[1] - 5;
                let height = vui.font_height(r) - 7;
                vui.fill_rectangle(r, [[x,y],[x+132,y+height]], [0.0,0.0,0.0,1.0]);
            }
            self.window2.text_box(vui, r, v, width - 176, row, 132, 1, c, 8 | 2 | shadow);
            // the frame's two halves (its side arrows are glyphs)
            let at = self.window2.top_left()[0] + width - 176;
            self.halves(rows_rect(&self.window2, vui, r, width - 176, row, 132, 1), at - 4, at + 66, at + 136, k as i32);
        }
    }

    /// A value's left and right, `x0..mid` and `mid..x1` over the rows of
    /// `rr`, as row `k`'s (for a pointer).
    fn halves(&mut self, rr: [i32; 4], x0: i32, mid: i32, x1: i32, k: i32) {
        self.hits.push([x0, rr[1], mid, rr[3]], LABEL + HIT_ROWS + k);
        self.hits.push([mid, rr[1], x1, rr[3]], LABEL + 2 * HIT_ROWS + k);
    }

    /// The pages' legend: Triangle, Back.
    fn back_legend(&mut self, vui: &Vui, r: &mut dyn Raster, row: i32) {
        let s = wide(&format!("|t {}", vui.words.get(750, vui.language)));
        self.window2.text(vui, r, &s, 40, row, UI_COLORS[0], 0);
    }

    /// `DrawGamePage`: Faction Messages, Loot Messages, Damage Numbers, the
    /// game's three (the client's Mercenary Numbers was a fourth until
    /// 2026-12-09: it is on Extended > Mercenaries now).
    fn draw_game(&mut self, vui: &Vui, r: &mut dyn Raster, o: &GameOptions) {
        let on_off = |v: u8| Some(wide(vui.words.get(if v != 0 { 551 } else { 552 }, vui.language)));
        let items = [8, 9, 7];
        let labels = words(vui, &[738, 739, 759]);
        let values = vec![on_off(self.edit[0]), on_off(self.edit[1]), on_off((o.no_damage == 0) as u8)];
        self.item = items.get(self.row as usize).copied().unwrap_or(self.item);
        let n = labels.len() as i32;
        self.draw_rows(vui, r, &labels, &values);
        self.back_legend(vui, r, n + 2);
    }

    /// `DrawInterfacePage`: Auto Attack, 3rd Person Camera, Camera Pitch
    /// Axis, Soft Keyboard and (feature 0x200) Vibration; then the client's
    /// Profanity Filter (a GM's petition 1490), its words the
    /// client's.
    fn draw_interface(&mut self, vui: &Vui, r: &mut dyn Raster, o: &GameOptions) {
        let mut items = vec![10, 0, 1, 6];
        let word = |id: i32| Some(wide(vui.words.get(id, vui.language)));
        let on_off = |v: u8| word(if v != 0 { 551 } else { 552 });
        let mut labels = vec![1792, 747, 752, 794];
        let mut values = vec![on_off(self.edit[2]), word(if o.follow != 0 { 68 } else { 805 }), word(if o.inverted != 0 { 779 } else { 784 }), word(if o.compact != 0 { 755 } else { 802 })];
        if FEATURES & 0x200 != 0 {
            items.push(11);
            labels.push(1604);
            values.push(on_off(self.edit[3]));
        }
        items.push(PROFANITY);
        values.push(Some(wide(crate::settings::profanity_filter().label())));
        self.item = items.get(self.row as usize).copied().unwrap_or(self.item);
        let mut labels = words(vui, &labels);
        labels.push(wide(PROFANITY_LABEL));
        let n = labels.len() as i32;
        self.draw_rows(vui, r, &labels, &values);
        self.back_legend(vui, r, n + 2);
    }

    /// `DrawSoundPage`: Battle Music, Fx Volume, Music Volume, Sound Output;
    /// then the client's sound rows (`SOUND_ROWS`: Master Volume, natively
    /// Playback Device, Sound in Background), and while Playback Device is
    /// chosen, beside Back, where the sound plays now (`audio::playing`).
    fn draw_sound(&mut self, vui: &Vui, r: &mut dyn Raster, o: &GameOptions) {
        let items: Vec<i32> = [2, 3, 4, 5].into_iter().chain(SOUND_ROWS.iter().copied()).collect();
        self.item = items.get(self.row as usize).copied().unwrap_or(self.item);
        // Playback Device's round: the system's devices listed while it shows
        if SOUND_ROWS.contains(&32) {
            crate::audio::want_listing();
        }
        let word = |id: i32| Some(wide(vui.words.get(id, vui.language)));
        // sTracks: None, Song 1..8, Random
        let tracks = [517, 795, 796, 797, 798, 799, 1576, 1577, 1578, 1630];
        let track = word(tracks.get(o.battle as usize).copied().unwrap_or(517));
        let mut labels = words(vui, &[751, 772, 782, 801]);
        labels.extend(SOUND_ROWS.iter().map(|&i| wide(label_of(i))));
        let mut values = vec![track, None, None, word(if o.stereo != 0 { 804 } else { 781 })];
        values.extend(SOUND_ROWS.iter().map(|&i| value_text(vui, i)));
        self.draw_rows(vui, r, &labels, &values);
        let width = self.window2.size[0];
        self.window2.draw_hscroll(vui, r, width - 180, 2, 140, o.fx_volume.0, if self.row == 1 { 32 } else { 0 });
        self.window2.draw_hscroll(vui, r, width - 180, 3, 140, o.music_volume.0, if self.row == 2 { 32 } else { 0 });
        // each slider's left and right of its knob
        let knob = vui.entry(166).uv1[0];
        let at = self.window2.top_left()[0] + width - 180;
        for (k, v) in [(1, o.fx_volume.0), (2, o.music_volume.0)] {
            let mid = at + (v * (140 - knob) as f32) as i32 + knob / 2;
            self.halves(rows_rect(&self.window2, vui, r, width - 180, k + 1, 140, 1), at - 4, mid, at + 144, k);
        }
        let legend = labels.len() as i32 + 2;
        self.back_legend(vui, r, legend);
        if self.item == 32 && !cfg!(target_arch = "wasm32") {
            self.legend_note(vui, r, legend, &output_note());
        }
    }

    /// Extended's first menu: its folders (`top_folders`), the selected one lit,
    /// and the legend, laid out as the options menu is (`draw_menu`: a row
    /// down, the legend two under the last) in a window as its (`select`),
    /// over it; its rows answer a pointer only while it has the keys (no
    /// group's menu or page open).
    fn draw_groups(&mut self, vui: &Vui, r: &mut dyn Raster) {
        let mut names = top_folders();
        names.push(SEARCH_ROW);
        let (sel, live) = (self.grp_sel, self.grp.is_none() && !self.search.open && !self.search.editing);
        Self::draw_menu_of(vui, r, &mut self.window4, &mut self.hits, &names, sel, live);
        if self.search.open && self.grp.is_none() {
            let lines = search_lines(&self.search.results);
            let names: Vec<&str> = lines.iter().map(String::as_str).collect();
            Self::draw_menu_of(vui, r, &mut self.search.window, &mut self.hits, &names, self.search.sel, true);
        }
    }

    /// The open folder's menu, as the folders' (`draw_groups`), in its
    /// place: its pages, and a folder in it marked " >" (another menu, not
    /// a page).
    fn draw_categories(&mut self, vui: &Vui, r: &mut dyn Raster) {
        let p = self.path();
        let names = entry_names(&entries(&p[..p.len().min(1)]));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (sel, live) = (self.cat_sel, self.cat.is_none() && self.sub.is_none());
        Self::draw_menu_of(vui, r, &mut self.window5, &mut self.hits, &names, sel, live);
    }

    /// The menu of the folder open inside a folder, the same, in that one's
    /// place.
    fn draw_inner(&mut self, vui: &Vui, r: &mut dyn Raster) {
        let names = entry_names(&entries(&self.path()));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (sel, live) = (self.sub_sel, self.cat.is_none());
        Self::draw_menu_of(vui, r, &mut self.window6, &mut self.hits, &names, sel, live);
    }

    /// One of Extended's menus in `w`: `names` from its first row, `sel` lit,
    /// a pointer's rows while it has the keys (`live`), the legend two under.
    fn draw_menu_of(vui: &Vui, r: &mut dyn Raster, w: &mut Window, hits: &mut Hits, names: &[&str], sel: i32, live: bool) {
        w.draw(vui, r);
        let width = w.size[0];
        for (k, name) in names.iter().enumerate() {
            let on = sel == k as i32;
            let s = if on { format!("|q{name}|w") } else { name.to_string() };
            w.text_box(vui, r, &wide(&s), 40, k as i32 + 1, width - 80, 1, UI_COLORS[on as usize], 8);
            if live {
                hits.push(rows_rect(w, vui, r, 40, k as i32 + 1, width - 80, 1), k as i32);
            }
        }
        let words = |id: i32| vui.words.get(id, vui.language);
        let legend = wide(&format!("|x {}   |t {}", words(212), words(750)));
        w.text(vui, r, &legend, 40, names.len() as i32 + 2, UI_COLORS[0], 0);
    }

    /// A category's page (`CATEGORIES`), laid out as the game's pages are (a
    /// row down, the legend two under the last): each row's label, its value
    /// in its frame (`value_text`) or its slider (`slider_at`: each side of
    /// the knob for a pointer, and a number before it where it has one);
    /// under them the Back legend and, beside it, the category's note
    /// (`Note`).
    fn draw_category(&mut self, vui: &Vui, r: &mut dyn Raster, c: usize) {
        let cat = category(c);
        self.item = cat.items.get(self.row as usize).copied().unwrap_or(self.item);
        // Load from Account's first ✕ is forgotten once its row is left
        if self.item != TRANSFER_LOAD {
            self.transfer.disarm();
        }
        // a reset armed (`arm`) and left by a pointer: put down
        if self.armed.is_some_and(|a| a != self.item) {
            self.armed = None;
        }
        let labels: Vec<Vec<u16>> = cat.items.iter().map(|&i| {
            // ("Track" is also the quest journal's, to follow a quest)
            if i == MUSIC_TRACK && lang::on() {
                return wide(&lang::text("Music track"));
            }
            wide(if i == 22 && crate::settings::pc_mode() { "Spell Bar Rows" } else { label_of(i) })
        }).collect();
        let values: Vec<Option<Vec<u16>>> = cat.items.iter().map(|&i| transfer_row(i).map_or_else(|| value_text(vui, i), |row| Some(wide(&self.transfer.value(row))))).collect();
        let paints: Vec<Option<[f32; 4]>> = cat.items.iter().map(|&i| value_paint(i)).collect();
        self.draw_rows_painted(vui, r, &labels, &values, &paints);
        let width = self.window2.size[0];
        let first = page_lead(cat) + 1;
        if first > 1 {
            self.window2.text_box(vui, r, &wide(PACK_WARNING), 40, 1, width - 80, PACK_WARNING_ROWS, PACK_WARNING_COLOR, 8);
        }
        let knob = vui.entry(166).uv1[0];
        let at = self.window2.top_left()[0] + width - 180;
        // a number ends before its slider's left arrow, two units off it:
        // room after the longest label for NPC/PC Distance's 1000 (F3
        // 20261025-071119: six units off, it ran into the label)
        let end = width - 180 - (vui.entry(128).uv1[0] + 3) - 2;
        for (k, &item) in cat.items.iter().enumerate() {
            let Some((t, number)) = slider_at(item) else { continue };
            let k = k as i32;
            self.window2.draw_hscroll(vui, r, width - 180, k + first, 140, t, if self.row == k { 32 } else { 0 });
            let mid = at + (t * (140 - knob) as f32) as i32 + knob / 2;
            self.halves(rows_rect(&self.window2, vui, r, width - 180, k + first, 140, 1), at - 4, mid, at + 144, k);
            if let Some(n) = number {
                // with its unit where that stands clear of the label, bare
                // where it would not (a long label's: F3 20261025-071119, a
                // number run into its label)
                let with = wide(&format!("{n}{}", slider_unit(item)));
                let clear = 40 + self.window2.text_width(vui, r, &labels[k as usize]) + 6;
                let s = if end - self.window2.text_width(vui, r, &with) >= clear { with } else { wide(&n.to_string()) };
                self.window2.text_box(vui, r, &s, 40, k + first, end - 40, 1, UI_COLORS[(self.row == k) as usize], 0x10);
            }
        }
        if cat.note == Note::Vr {
            let at = cat.items.len() as i32 + 1;
            self.window2.text_box(vui, r, &wide(VR_WARNING_HEAD), 40, at, width - 80, 1, VR_WARNING_COLOR, 8);
            self.window2.text_box(vui, r, &wide(VR_WARNING), 40, at + 1, width - 80, VR_WARNING_ROWS, UI_COLORS[0], 0);
        }
        let legend = page_entries(cat) as i32 + 2;
        self.back_legend(vui, r, legend);
        if let Some(note) = self.page_note(c) {
            self.legend_note(vui, r, legend, &note);
        }
    }

    /// A page's note beside its Back legend on row `legend`, right-aligned.
    fn legend_note(&mut self, vui: &Vui, r: &mut dyn Raster, legend: i32, note: &str) {
        let width = self.window2.size[0];
        let after = 40 + self.window2.text_width(vui, r, &wide(&format!("|t {}", vui.words.get(750, vui.language)))) + 16;
        self.window2.text_box(vui, r, &wide(note), after, legend, width - 40 - after, 1, UI_COLORS[0], 0x10 | 2);
    }

    /// What category `c`'s page says beside its Back legend (`Note`), its
    /// row being the one drawn last (`item`).
    fn page_note(&self, c: usize) -> Option<String> {
        if crate::settings::qol::item_off(self.item, TARGET_LEVEL) && CATEGORIES[c].items.contains(&self.item) {
            return Some(OFF_HERE.to_string());
        }
        if crate::settings::qol::item_default_off(self.item) && CATEGORIES[c].items.contains(&self.item) {
            return Some(DEFAULT_OFF_HERE.to_string());
        }
        // a reset or a rebuild pressed once (`arm`): the second press wanted
        if self.armed == Some(self.item) && CATEGORIES[c].items.contains(&self.item) {
            return Some(if self.item == PACK_REBUILD {
                "Press again to rebuild"
            } else if preset_of_row(self.item).is_some() {
                "Press again to apply"
            } else if self.item == VR_HEADSET {
                "Press again if you accept"
            } else if self.item == VR_LOCK {
                "Can cause nausea: press again"
            } else {
                "Press again to reset"
            }
            .to_string());
        }
        match CATEGORIES[c].note {
            Note::Vr | Note::VrControls => Some(match self.item {
                VR_HEADSET => "Takes effect at next start",
                VR_TURN => "Which way the stick turns",
                VR_HAND => "The hand that points",
                VR_RING => "Hold the pointing hand's grip",
                VR_LOCK => "Moving your head moves nothing",
                VR_VOICE => "Say \"voice help\" for the list",
                VR_FILL => "No black bars on the PC screen",
                _ => "Turning in the headset",
            }.to_string()),
            Note::Movement => match self.item {
                PLAYERS_PASS => Some("Always on in Heroic Raids".to_string()),
                STICK_DEAD_ZONE_ROW => Some("Raise it if a stick drifts".to_string()),
                _ => None,
            },
            Note::Reads => Some(touch_note(self.item, &crate::settings::client().touch_opts(crate::touch::tall_here()), crate::touch::drawn_here).unwrap_or_else(crate::input::reads)),
            Note::Server => self.server_note.clone().filter(|_| matches!(self.item, 23 | 24)),
            Note::Scale => match self.item {
                TEXTURE_FILTERING => Some("Less shimmer at a slant".to_string()),
                EDGE_SMOOTHING => Some("Smooths jagged edges".to_string()),
                _ => None,
            },
            Note::Textures if cfg!(target_arch = "wasm32") => None,
            Note::Textures => crate::texpack::note(self.item),
            Note::Lighting => match self.item {
                53 => sun_note(&crate::settings::client()),
                56 => light_note(&crate::settings::client()),
                RAY_TRACING => Some(ray_note(&crate::settings::client(), tracer(false))),
                TRACED_LIGHT => Some(traced_note(&crate::settings::client(), tracer(true))),
                DARK_PLACES => Some(dark_note(&crate::settings::client())),
                TRACED_REFLECTIONS => Some(reflect_note(&crate::settings::client(), tracer(true))),
                SPELL_EFFECTS => Some(spell_effects_note(crate::settings::client().spell_effects)),
                ADVANCED_WEATHER => Some(advanced_weather_note(&crate::settings::client()).to_string()),
                UNDERWATER_LIFE => Some(underwater_life_note(&crate::settings::client()).to_string()),
                MATERIAL_DETAIL => {
                    let c = crate::settings::client();
                    Some(if c.material_detail && !c.dynamic_lighting { "Needs Dynamic Lighting" } else { "Relief and highlights" }.to_string())
                }
                HDR_LIGHTING => Some(hdr_note(&crate::settings::client())),
                GLOW => Some(glow_note(crate::settings::client().glow).to_string()),
                PERSONAL_LIGHT => Some(personal_note(crate::settings::client().personal_light).to_string()),
                _ => None,
            },
            Note::Meter => match self.item {
                DPS_COLUMNS | DPS_SORT => self.meter_note.clone().or_else(|| self.meter_heal_note.clone()),
                70..=72 | DPS_LINES => self.meter_note.clone(),
                _ => None,
            },
            // the Mercenaries pages: whose mercs a Visibility row covers,
            // what Merc Names' Hide Others keeps, and the meter's rows' notes
            // as they had on the DPS Meter's page (30 letters at most: the
            // page's width beside Back, as the real window draws it)
            Note::Mercs => match self.item {
                MERC_OTHERS => Some("Not in your group or raid".to_string()),
                MERC_GROUP => Some("Your own merc always shows".to_string()),
                MERC_RAID => Some("Your raid's other groups".to_string()),
                MERC_NAMES => Some("Hide Others keeps your own".to_string()),
                88 => Some("Raid list rows, group cycling".to_string()),
                MERC_NUMBERS => Some("Floating numbers mercs make".to_string()),
                DPS_HIDE_MERCS => self.meter_note.clone().or_else(|| self.meter_merc_note.map(str::to_string)),
                DPS_MERC_ROWS => self.meter_note.clone().or_else(|| self.meter_merc_rows_note.map(str::to_string)).or_else(|| Some("Off: in its hirer's row".to_string())),
                _ => None,
            },
            Note::Faction => match self.item {
                FACTION_TRACK | FACTION_TRACK_STYLE => self.faction_note.clone(),
                _ => None,
            },
            Note::Links => match self.item {
                73 => self.links_note.clone(),
                CHAT_FADE_DELAY => Some("Off: no fade; otherwise fades after inactivity".to_string()),
                CHAT_TEXT_SIZE => Some(format!("The game's size is {}", crate::settings::CHAT_TEXT_GAME)),
                CHAT_WAKE_ON_MESSAGE => Some(if crate::settings::client().chat_wake_any_tab { "A line for any tab wakes the chat" } else { "A line for the tab shown wakes its pane" }.to_string()),
                _ => None,
            },
            Note::TouchLayout => match self.item {
                MOVE_TOUCH if crate::touch::editing() => Some("Leave the menu, drag controls, then tap Save".to_string()),
                MOVE_TOUCH => Some("Turn on to move each stick or button".to_string()),
                TOUCH_LAYOUT => Some("Bottom: Start and Select between the sticks".to_string()),
                RESET_TOUCH => Some(if crate::touch::tall_here() { "Resets the upright layout only" } else { "Resets the sideways layout only" }.to_string()),
                _ => None,
            },
            Note::Hud => match self.item {
                HUD_SAVE | HUD_PROFILE if self.hud_said.as_ref().is_some_and(|s| s.0 == self.item) => self.hud_said.as_ref().map(|s| s.1.clone()),
                HUD_SAVE => Some("Saves the HUD as it is now".to_string()),
                HUD_PROFILE if crate::hudlayout::picked().is_some() => Some("Puts this layout on the HUD".to_string()),
                76 if crate::hudlayout::unlocked() => Some(if crate::settings::pc_mode() { "Drag, pin or unpin each piece" } else { "Leave the menu and drag the pieces; the minimap's corner resizes it" }.to_string()),
                pc_cursor::SYSTEM => Some("Uses your usual pointer and size".to_string()),
                pc_cursor::ARROW => Some("The blue menu arrow, pointing up and left".to_string()),
                CURSOR_SIZE if crate::settings::client().pc_cursor.is_system() => Some("Size applies to custom cursors".to_string()),
                SPELL_BAR_SIZE => Some("Also adjustable by dragging in Move HUD".to_string()),
                ITEM_QUICKBARS if !crate::settings::pc_mode() => Some("Unstacked, a page after the items".to_string()),
                _ => None,
            },
            Note::ChatTabs => Some("Name a tab in chat: /tabname 1 Loot".to_string()),
            Note::Preset => preset_of_row(self.item).map(|p| if p == crate::settings::recommended() { "Recommended for this device" } else { p.about() }.to_string()),
            Note::Shortcuts => match self.item {
                SHARED_SHORTCUTS => Some("L2's menus on every character of the account".to_string()),
                AUTO_SAVE => Some("Back saves your changes".to_string()),
                item => transfer_row(item).map(|row| self.transfer.note(row)),
            },
            Note::ColorVision => Some(if self.item == SLOT_HIGHLIGHT { "The chosen slot on the bars" } else { "Auto follows mode or contrast" }.to_string()),
            Note::CustomColors => Some("Editing enables Custom".to_string()),
            Note::OneHand => Some("Controls page changes its keys".to_string()),
            Note::None => None,
            Note::Language => Some(crate::language::note(crate::settings::language())),
            Note::World => match self.item {
                CHARACTER_REFLECTIONS => Some(mirror_note(&crate::settings::client())),
                ITEM_ART => Some("Armor, robes, helms, icons".to_string()),
                _ => None,
            },
        }
    }
}

/// What Controller's page says beside Back while Touch Stick Size, Touch
/// Button Size or Touch Edge is chosen (`drawn` answers the sizes the pad is
/// drawn at in its window as `o` asks, `touch::drawn_here`): where the window
/// has no room for a size asked, the size it is drawn at (the larger comes
/// down first: `touch::layout`), named when only one is; none otherwise
/// (the page says what this window reads).
fn touch_note(item: i32, o: &crate::touch::Opts, drawn: impl Fn(&crate::touch::Opts) -> Option<[f32; 2]>) -> Option<String> {
    if !matches!(item, 59 | 60 | 62) {
        return None;
    }
    let [s, b] = drawn(o)?;
    // in whole percent, never above what is drawn
    let pct = |v: f32| (v * 100.0 + 1e-3).floor() as u32;
    match (s < o.stick, b < o.buttons) {
        (true, true) => Some(format!("Drawn at {}% here", pct(s.max(b)))),
        (true, false) => Some(format!("Sticks drawn at {}% here", pct(s))),
        (false, true) => Some(format!("Buttons drawn at {}% here", pct(b))),
        (false, false) => None,
    }
}

/// What the Sound page says beside Back while Playback Device is chosen:
/// where the sound plays now (`audio::playing`).
fn output_note() -> String {
    match crate::audio::playing() {
        Some(d) => format!("Plays on {d}"),
        None => "No output now".to_string(),
    }
}

/// What Lighting's page says beside Back while Sun Shadows are chosen: that
/// they need Dynamic Lighting, when they are on and it is off (they are
/// drawn only with it).
fn sun_note(c: &ClientOptions) -> Option<String> {
    (c.sun_shadows && !c.dynamic_lighting).then(|| "Sun Shadows need Dynamic Lighting".to_string())
}

/// And while Light Shadows are chosen: the same of them.
fn light_note(c: &ClientOptions) -> Option<String> {
    (c.light_shadows && !c.dynamic_lighting).then(|| "Light Shadows need Dynamic Lighting".to_string())
}

/// Glow's values in turn, each with its name on the row: Off, then Halo (round
/// bright things) and Full (over them too, as Glow was first made; the owner,
/// 2026-12-07: "add the old glow, and this new glow as options people can
/// choose between").
const GLOW_LOOKS: [(render::finish::GlowLook, &str); 3] =
    [(render::finish::GlowLook::Off, "Off"), (render::finish::GlowLook::Halo, "Halo"), (render::finish::GlowLook::Full, "Full")];

/// The name Glow's row shows for `g`.
fn glow_name(g: render::finish::GlowLook) -> &'static str {
    GLOW_LOOKS.iter().find(|(k, _)| *k == g).map_or("Off", |(_, n)| n)
}

/// Glow's page note for `g`: what the next value does while it is off, and
/// what the one chosen is.
fn glow_note(g: render::finish::GlowLook) -> &'static str {
    match g {
        render::finish::GlowLook::Off => "Fires and spells glow",
        render::finish::GlowLook::Halo => "Glow round bright things",
        render::finish::GlowLook::Full => "Glow over bright things too",
    }
}

/// And while Personal Light is chosen: what it does.
fn personal_note(on: bool) -> &'static str {
    if on { "Your light round you by night" } else { "Others' lights stay on" }
}

/// And while HDR Lighting is chosen: that it needs Dynamic Lighting, when it
/// is on and that is off; otherwise what it does.
fn hdr_note(c: &ClientOptions) -> String {
    if c.hdr_lighting && !c.dynamic_lighting { "Needs Dynamic Lighting".to_string() } else { "Lights shine past full".to_string() }
}

/// Where ray tracing stands here, for the Lighting page's notes (`tracer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
enum Tracer {
    /// the game's adapter traces (for Traced Light and Traced Reflections:
    /// and gives a ray's hit back)
    Here,
    /// it cannot on the API the game is on (DirectX 12, which here compiles
    /// with FXC: no ray queries; OpenGL), where Vulkan's might: tried in play
    /// once Ray Tracing is on (`gpustart::Vulkan::Tries`), or (`false`)
    /// never, the API chosen by hand (`Needed`)
    Vulkan(bool),
    /// that try stopped the game or failed here before: tried again when the
    /// player turns Ray Tracing on (`gpustart::Vulkan::Failed`)
    VulkanFailed,
    /// nothing here traces (a page's, a card without ray queries, Vulkan's
    /// looked at and found unable)
    No,
}

/// What `Tracer` the Lighting page's notes have now: the adapter's own
/// (`render::rt::adapter_has`, with `gi` `adapter_has_gi`), else what Vulkan
/// is to Ray Tracing here (`gpustart::vulkan`).
fn tracer(gi: bool) -> Tracer {
    if if gi { render::rt::adapter_has_gi() } else { render::rt::adapter_has() } {
        return Tracer::Here;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use crate::gpustart::Vulkan;
        match crate::gpustart::vulkan(render::rt::adapter_api(), gi) {
            Vulkan::Tries => Tracer::Vulkan(true),
            Vulkan::Needed => Tracer::Vulkan(false),
            Vulkan::Failed => Tracer::VulkanFailed,
            Vulkan::None | Vulkan::Cannot => Tracer::No,
        }
    }
    #[cfg(target_arch = "wasm32")]
    Tracer::No
}

/// What the ray tracing rows say where this device cannot trace (`t`): why,
/// or what it tries; none where it can.
fn tracer_note(t: Tracer) -> Option<&'static str> {
    // short: the page's foot shows some 24 letters beside Back
    if cfg!(target_arch = "wasm32") {
        return Some("Needs the desktop game");
    }
    match t {
        Tracer::Here => None,
        Tracer::Vulkan(true) => Some("Needs Vulkan; tries it"),
        Tracer::Vulkan(false) => Some("Needs Vulkan"),
        Tracer::VulkanFailed => Some("Vulkan failed; Off, On retries"),
        Tracer::No => Some("This card cannot trace"),
    }
}

/// What ray tracing on needs of the options that it lacks, if anything: Sun
/// Shadows (it traces theirs), drawn with Dynamic Lighting.
fn tracing_needs(c: &ClientOptions) -> Option<&'static str> {
    if !c.sun_shadows {
        Some("Needs Sun Shadows on")
    } else if !c.dynamic_lighting {
        Some("Needs Dynamic Lighting")
    } else {
        None
    }
}

/// And while Ray Tracing is chosen: what it does here, or why it cannot
/// (`t`: where ray tracing stands here, `tracer`). With Sun Shadows on it
/// traces them, and Light Shadows too while they are on
/// (`render::Renderer::lamps_traced`): no map drawn for either.
fn ray_note(c: &ClientOptions, t: Tracer) -> String {
    if let Some(n) = tracer_note(t) {
        n
    } else if let Some(n) = tracing_needs(c).filter(|_| c.ray_tracing) {
        n
    } else {
        "No shadow maps drawn"
    }
    .to_string()
}

/// Advanced Weather's note: what it is, and whose light the storm takes.
fn advanced_weather_note(c: &crate::settings::ClientOptions) -> &'static str {
    match c.advanced_weather {
        0 => "Puddles, lit fog, lying snow",
        _ if c.weather == 0 => "Needs Weather above 0",
        _ if !(c.dynamic_lighting && c.sun_shadows) => "Best with Sun Shadows",
        _ if c.ray_tracing => "Ray traced storms",
        _ => "Storms lit by the world",
    }
}

/// Underwater Life's note: what it is, and that the water over it looks
/// best as Improved Water.
fn underwater_life_note(c: &crate::settings::ClientOptions) -> &'static str {
    match c.underwater_life {
        0 => "Fish, plants and crabs",
        _ if !c.improved_water => "Best with Improved Water",
        1 => "Fewer fish and plants",
        _ => "Fish, plants and crabs",
    }
}

/// And while Traced Light is chosen: what its way does, or what it needs
/// (`t` as Ray Tracing's, with a ray's hit given back).
fn traced_note(c: &ClientOptions, t: Tracer) -> String {
    if let Some(n) = tracer_note(t) {
        n
    } else if c.traced_light > 0 && !c.ray_tracing {
        "Needs Ray Tracing on"
    } else if let Some(n) = tracing_needs(c).filter(|_| c.traced_light > 0) {
        n
    } else {
        match c.traced_light {
            1 => "Shade where sky is hidden",
            2 => "Sun and sky light traced",
            _ => "Light traced, not painted",
        }
    }
    .to_string()
}

/// And while Dark Places is chosen: what its way does where the sky does not
/// light a place, or that it is Bounce Light's (Sky Light keeps the painted
/// light everywhere; Traced Light's own row says what that needs).
fn dark_note(c: &ClientOptions) -> String {
    if c.traced_light != 2 {
        "For Traced Light Bounce"
    } else if c.dark_places == 1 {
        "Only lamps light the dark"
    } else {
        "Game's painted light kept"
    }
    .to_string()
}

/// And while Traced Reflections is chosen: what it does, or what it needs
/// (`t` as Traced Light's).
fn reflect_note(c: &ClientOptions, t: Tracer) -> String {
    if let Some(n) = tracer_note(t) {
        n
    } else if c.traced_reflections && !c.ray_tracing {
        "Needs Ray Tracing on"
    } else if let Some(n) = tracing_needs(c).filter(|_| c.traced_reflections) {
        n
    } else if c.traced_reflections && !c.improved_water {
        "Needs Improved Water on"
    } else {
        "Water mirrors by a ray"
    }
    .to_string()
}

/// And while Character Reflections is chosen: what it needs, or does.
fn mirror_note(c: &ClientOptions) -> String {
    // short: the page's foot shows some 24 letters beside Back
    if cfg!(target_arch = "wasm32") {
        "Needs the desktop game"
    } else if c.character_reflections && !c.improved_water {
        "Needs Improved Water on"
    } else {
        "Characters show in water"
    }
    .to_string()
}

/// And while Spell Effects is chosen: what its number means.
fn spell_effects_note(n: u8) -> String {
    if n <= crate::settings::SPELL_FX_GAME { "The PS2's own spell visuals".to_string() } else { "The PS2 shows 24 at once".to_string() }
}

/// The client's words for its own pages (no WORDS.TXT entry): the menu's
/// rows, Extended's categories and its rows (`EXTENDED_ITEMS`). (WORDS.TXT's
/// "CONTROLS", 1039, is in capitals and used by none of the game's modules.)
const EXTENDED: &str = "Extended";
const CONTROLS: &str = "Controls";
const MACROS_PAGE: &str = "Macros";

/// The options menu's rows, by their words: Game, Interface, Sound (773,
/// 778, 800), the client's Extended, Controls and Macros, Save Changes
/// (482).
const MENU: [i32; 7] = [773, 778, 800, -1, -2, -3, 482];
// Row zero of the frame was the top margin. Keep the game's menu and page IDs.
const MODE_ROW: i32 = -1;
const MODE_PC_HIT: i32 = 400;
const MODE_PAD_HIT: i32 = 401;

/// The menu's window: a row down, its rows, a row clear, the legend.
const MENU_ROWS: i32 = MENU.len() as i32 + 3;

/// The game's middle for the options' windows (`VIWndOptions`' 320, 246):
/// the pages, the box and "Saving..." open round it.
const CENTER: [i32; 2] = [320, 246];

/// Extended's rows, by the item each changes (`change`), and their labels.
/// A row is drawn by its item (`value_text`, or `slider_at` for a slider)
/// and shown on the page of the category that lists it (`CATEGORIES`).
const EXTENDED_ITEMS: &[(i32, &str)] = &[
    (600, "Colorblind Mode"),
    (crate::onehand::LAYOUT, "One-Handed Mode"),
    (crate::onehand::BUTTON, "Smart Button"),
    (crate::onehand::BARS, "Smart Button Uses"),
    (crate::onehand::HEAL, "Heal Below"),
    (crate::onehand::ATTACK, "Starts the Attack"),
    (crate::onehand::REACH, "Go To Target Stops"),
    (crate::onehand::STRIP, "On-Screen Buttons"),
    (crate::onehand::SIZE, "On-Screen Button Size"),
    (crate::onehand::HISTORY, "Chat History Key"),
    (601, "High Contrast"),
    (602, "Con labels"),
    (603, "Combat signs"),
    (604, "Bar markers"),
    (605, "Map symbols"),
    (607, "Effect marks"),
    (608, "Chat tags"),
    (610, "Red con"),
    (611, "Yellow con"),
    (612, "White con"),
    (613, "Dark blue con"),
    (614, "Light blue con"),
    (615, "Green con"),
    (616, "Damage dealt"),
    (617, "Damage received"),
    (618, "Healing"),
    (619, "Health"),
    (620, "Power"),
    (621, "Active effect"),
    (622, "Debuff"),
    (623, "NPC"),
    (624, "Player"),
    (625, "Pet"),
    (626, "Mercenary"),
    (627, "PvP"),
    (628, "Spell merchant"),
    (629, "Smith"),
    (630, "Merchant"),
    (631, "Banker"),
    (632, "Trainer"),
    (633, "Coach"),
    (634, "Quest giver"),
    (635, "Say"),
    (636, "Tells"),
    (637, "Group"),
    (638, "Guild"),
    (639, "Shouts"),
    (640, "Combat"),
    (641, "Loot"),
    (642, "Rolls"),
    (643, "Experience"),
    (644, "System"),
    (645, "Raid"),
    (646, "Show [PC]"),
    (647, "Show [NPC]"),
    (648, "Show [Pet]"),
    (649, "Show [Merc]"),
    (650, "Show [PvP]"),
    (12, "Level of Detail"),
    (13, "Brightness"),
    (14, "Frame Rate Limit"),
    (SHOW_FPS, "Show FPS"),
    (15, "Camera Distance"),
    (16, "Controller Focus"),
    (THIRD_PERSON_TURN, "3rd Person Turn Speed"),
    (FIRST_PERSON_TURN, "1st Person Turn Speed"),
    (18, "Screen Shake"),
    (19, "Capture Controller"),
    (20, "Fog"),
    (21, "Sound in Background"),
    (22, "Ability Bars"),
    (23, "Characters Shown"),
    (24, "Draw Distance"),
    (25, "World Art"),
    (26, "VSync"),
    (27, "Name Distance"),
    (29, "Update Notices"),
    (LANGUAGE, "Language"),
    (LANGUAGE_AUTO, "Auto Download"),
    (30, "Text Filter"),
    (32, "Playback Device"),
    (33, "Display Mode"),
    (34, "Overlapping Names"),
    (35, "Mipmaps"),
    (36, "Foliage Shown"),
    (37, "Ambient Effects"),
    (38, "Loading Screens"),
    (40, "HUD Art Filter"),
    (41, "Map"),
    (42, "Minimap"),
    (43, "Camp & Coach Markers"),
    (44, "Quest Helper"),
    (45, "Quest Tracker"),
    (46, "Round Shadows"),
    (47, "Ground Fog Style"),
    (49, "Raid List"),
    (50, "Texture Packs"),
    (51, "Dump Textures"),
    (52, "Dynamic Lighting"),
    (53, "Sun Shadows"),
    (54, "Ambient Occlusion"),
    (55, "Open Texture Folder"),
    (56, "Light Shadows"),
    (57, "Shadow Distance"),
    (58, "Pet Buffs"),
    (59, "Stick Size"),
    (60, "Button Size"),
    (61, "Opacity"),
    (62, "Edge Margin"),
    (63, "Particle Style"),
    (64, crate::numcolor::LABELS[0]),
    (65, crate::numcolor::LABELS[1]),
    (66, crate::numcolor::LABELS[2]),
    (67, crate::numcolor::LABELS[3]),
    (68, crate::numcolor::LABELS[4]),
    (69, crate::numcolor::LABELS[5]),
    (70, "DPS Meter"),
    (71, "DPS Meter Shows"),
    (72, "Reset DPS Meter"),
    (73, "Item Links"),
    (76, "Move HUD"),
    (77, "Reset HUD Layout"),
    (78, "Auto-Cast"),
    (79, "Auto-Target"),
    (80, crate::numcolor::LABELS[6]),
    (81, crate::numcolor::LABELS[7]),
    (SLOW_UNFOCUSED, "Slow in Background"),
    (83, "Buff Window"),
    (84, "Loading Tips"),
    (85, "Overhead Quest Marks"),
    (86, "Power Bars"),
    (87, "Map Pointer"),
    (88, "Mercs in Raid List"),
    (89, "Chat Always Shown"),
    (90, "Stacked Spell Bars"),
    (91, "Minimap Scroll Frame"),
    (92, "Say"),
    (93, "Tells"),
    (94, "Group"),
    (95, "Guild"),
    (96, "Shouts"),
    (97, "Combat"),
    (98, "Loot"),
    (99, "Rolls"),
    (100, "Experience"),
    (101, "System"),
    (SPELL_BAR_OPACITY, "Spell Bar Opacity"),
    (SLOT_HIGHLIGHT, "Slot Highlight"),
    (PETS_PASS, "Walk Through Pets"),
    (PLAYERS_PASS, "Walk Through Players"),
    (SHARED_SHORTCUTS, "Shared Shortcuts"),
    (AUTO_SAVE, "Auto-Save Settings"),
    (MOVE_TOUCH, "Move Controls"),
    (RESET_TOUCH, "Reset Touch Layout"),
    (TOUCH_LAYOUT, "Button Layout"),
    (CHAT_TAB_RAID, "Raid"),
    (CHAT_TAB_LFG, "LFG"),
    (TARGET_LEVEL, "Target Level"),
    (WEATHER, "Weather"),
    (ADVANCED_WEATHER, "Advanced Weather"),
    (UNDERWATER_LIFE, "Underwater Life"),
    (WEAPON_SWAP_BACK, "Weapon Swap Back"),
    (R2_CHANNELS, "R2 Changes Channel"),
    (HOLD_SCROLL, "Hold to Scroll"),
    (PACK_MEMORY, "Pack Memory"),
    (PACK_PRECACHE, "Precache Textures"),
    (PACK_COMPRESS, "Pack Compression"),
    (PACK_REBUILD, "Rebuild Pack Cache"),
    (SPELL_BAR_LAYOUT, "Spell Bar Layout"),
    (UTILITY_LAYOUT, "Utility Bar Layout"),
    (HEALTH_NUMBERS, "Health Numbers"),
    (POINT_POPUPS, "Point Popups"),
    (GROUP_EFFECTS, "Group Buffs"),
    (HUD_SCALE, "HUD Size"),
    (pc_cursor::SYSTEM, pc_cursor::label(pc_cursor::SYSTEM)),
    (pc_cursor::CREST, pc_cursor::label(pc_cursor::CREST)),
    (pc_cursor::LEAF, pc_cursor::label(pc_cursor::LEAF)),
    (pc_cursor::FANG, pc_cursor::label(pc_cursor::FANG)),
    (pc_cursor::ARROW, pc_cursor::label(pc_cursor::ARROW)),
    (CURSOR_SIZE, "Cursor Size"),
    (NAMEPLATE_SCALE, "Name Plate Size"),
    (CHAT_WIDTH, "Chat Width"),
    (CHAT_ROWS, "Chat Rows"),
    (CHAT_OPACITY, "Chat Opacity"),
    (INLINE_CHAT, "Type in Chat Box"),
    (CHAT_FADE_DELAY, "Chat Fade Delay"),
    (SPELL_BAR_SIZE, "Spell Bar Size"),
    (CHAT_WAKE_ON_MESSAGE, "Show on New Message"),
    (CHAT_TEXT_SIZE, "Chat Text Size"),
    (AD_KEYS, "A/D Keys"),
    (BUFF_TIMERS, "Buff Timers"),
    (BLOOD_COUNT, "Blood Count"),
    (STAT_WINDOW, "Stat Window"),
    (STAT_MAXES, "Stat Maximums"),
    (ITEM_ICONS, "Item Slot Icons"),
    (BAR_COUNTS, "Bar Counts"),
    (HOTKEY_LABEL, "Hotkey Label Size"),
    (SPELL_COOLDOWNS, "Spell Cooldowns"),
    (HUD_PROFILE, "Load HUD Layout"),
    (MOUSEOVER_CAST, "Mouseover Casting"),
    (ITEM_QUICKBARS, "Item Quickbars"),
    (NPC_DEBUFFS, "Debuff Icons"),
    (AUTO_LOOT, "Auto-Loot"),
    (ATTACK_ABILITIES, "Attack With Abilities"),
    (DPS_COLUMNS, "DPS Meter Columns"),
    (DPS_SORT, "DPS Meter Sort"),
    (INVENTORY_STYLE, "Inventory Style"),
    (BAG_SORT, "Bag Sort"),
    (COMPARE_GEAR, "Compare Gear"),
    // (on Mercenaries > Numbers & DPS Meter, named for the meter there)
    (DPS_HIDE_MERCS, "Hide in DPS Meter"),
    (DPS_MERC_ROWS, "Own DPS Meter Rows"),
    (DPS_LINES, "DPS Meter Lines"),
    (crate::numcolor::TAKEN_ITEM, crate::numcolor::LABELS[crate::numcolor::TAKEN]),
    (OWN_PLATE, "Own Name Plate"),
    (COACH_TALK, "Coach Talk on Arrival"),
    (STRAFE_SPEED, "Strafe Speed"),
    (STICK_DEAD_ZONE_ROW, "Stick Dead Zone"),
    (TARGET_OF_TARGET, "Target of Target"),
    (300, crate::minimapcolor::LABELS[0]),
    (301, crate::minimapcolor::LABELS[1]),
    (302, crate::minimapcolor::LABELS[2]),
    (303, crate::minimapcolor::LABELS[3]),
    (304, crate::minimapcolor::LABELS[4]),
    (305, crate::minimapcolor::LABELS[5]),
    (306, crate::minimapcolor::LABELS[6]),
    (crate::minimapcolor::SPELLS_SHOWN_ITEM, "Spell Merchants Shown"),
    (FOLIAGE_DENSITY, "Foliage Density"),
    (FOLIAGE_REACTS, "Foliage Reacts"),
    (FOLIAGE_DISTANCE, "Foliage Distance"),
    (FACTION_TRACK, "Faction Tracker"),
    (FACTION_TRACK_STYLE, "Faction Tracker Style"),
    (MASTER_VOLUME, "Master Volume"),
    (HUD_SAVE, "Save HUD Layout"),
    (TOWN_MAP, "Town Map First"),
    (MAP_HD, "HD Map"),
    (FINDER_BUTTON, "Group Finder Button"),
    (EQOA_BUTTON, "EQOA Button"),
    (FEET_ON_SLOPES, "Feet on Slopes"),
    (FOOTPRINTS, "Footprints"),
    (WERE_FORM_ARMOR, "Were Form Armor"),
    (FIELD_OF_VIEW, "Field of View"),
    (MAX_BRIGHTNESS, "Max Brightness"),
    (SATURATION, "Saturation"),
    (MERC_NAMES, "Merc Names"),
    (MERC_OTHERS, "Others' Mercs"),
    (MERC_GROUP, "Group Mercs"),
    (MERC_RAID, "Raid Mercs"),
    (MERC_NUMBERS, "Mercenary Numbers"),
    (crate::numsize::ITEMS[0], crate::numsize::LABELS[0]),
    (crate::numsize::ITEMS[1], crate::numsize::LABELS[1]),
    (crate::numsize::ITEMS[2], crate::numsize::LABELS[2]),
    (crate::numsize::ITEMS[3], crate::numsize::LABELS[3]),
    (COMBAT_TEXT, "Combat Text"),
    (AUTO_HEAL_GROUP, "Auto-Cast Group Heals"),
    (AUTO_TARGET_SWAP, "Auto-Target Swap"),
    (AUTO_TAKE_TURNS, "Auto-Cast Take Turns"),
    (MUSIC_PLAYER, "Music Player"),
    (MUSIC_TRACK, "Track"),
    (MUSIC_SHUFFLE, "Shuffle"),
    (MUSIC_REPEAT, "Repeat"),
    (SPELL_EFFECTS, "Spell Effect Limit"),
    (IMPROVED_WATER, "Improved Water"),
    (CHARACTER_REFLECTIONS, "Character Reflections"),
    (IMPROVED_SKY, "Improved Sky"),
    (ITEM_ART, "Item Art (ALPHA)"),
    (PRESET_LOW, "Low"),
    (PRESET_MEDIUM, "Medium"),
    (PRESET_HIGH, "High"),
    (PRESET_ULTRA, "Ultra"),
    (PRESET_ORIGINAL, "Original"),
    (WORLD_DISTANCE, "World Distance"),
    (TEXTURE_FILTERING, "Texture Filtering"),
    (EDGE_SMOOTHING, "Edge Smoothing"),
    (GLOW, "Glow"),
    (HDR_LIGHTING, "HDR Lighting"),
    (MATERIAL_DETAIL, "Material Detail"),
    (TERRAIN_BLENDING, "Terrain Blending"),
    (PROCEDURAL_GRASS, "Procedural Grass"),
    (WET_SURFACES, "Wet Surfaces"),
    (PERSONAL_LIGHT, "Personal Light"),
    (RAY_TRACING, "Ray Tracing"),
    (TRACED_LIGHT, "Traced Light"),
    (TRACED_REFLECTIONS, "Traced Reflections"),
    #[cfg(windows)]
    (VR_HEADSET, "VR Headset"),
    #[cfg(windows)]
    (SNAP_TURN, "Snap Turn"),
    #[cfg(windows)]
    (VR_TURN, "Turn Direction"),
    #[cfg(windows)]
    (VR_HAND, "Motion Controllers"),
    #[cfg(windows)]
    (VR_RING, "Spell Ring"),
    #[cfg(windows)]
    (VR_LOCK, "View Lock"),
    #[cfg(windows)]
    (VR_VOICE, "Voice Commands"),
    #[cfg(windows)]
    (VR_FILL, "Fill Window"),
    (DARK_PLACES, "Dark Places"),
    (AUTO_WEAPON_SWAP, "Auto Weapon Swap"),
    (TRANSFER_SAVE, "Save to Account"),
    (TRANSFER_LOAD, "Load from Account"),
    (TRANSFER_COPY, "Copy Settings Code"),
    (TRANSFER_COPY_UI, "Copy UI Code"),
    (TRANSFER_COPY_KEYS, "Copy Keybinds Code"),
    (TRANSFER_PASTE, "Paste Settings Code"),
    (FIRST_PERSON_BODY, "First Person Body"),
];

/// What a page says beside Back while a row the server turns off is chosen
/// (`settings::qol`, go-eqoa-server's `world.vanilla_ui`).
const OFF_HERE: &str = "Off on this server";
/// And while the Map or the Minimap is, where they are off until turned on
/// (`settings::qol::MAP`).
const DEFAULT_OFF_HERE: &str = "Off by default on this server";

const CHAT_TAB_RAID: i32 = 109;
const CHAT_TAB_LFG: i32 = 510;
/// One Chat Tabs row for each kind, in `chat::Kind::ALL`'s order.
const CHAT_TAB_ITEMS: [i32; crate::chat::KINDS] = [92, 93, 94, 95, 96, 97, 98, 99, 100, 101, CHAT_TAB_RAID, CHAT_TAB_LFG];

/// The kind (`chat::Kind::ALL`'s index) a Chat Tabs row sends to a tab.
fn chat_tab_kind(item: i32) -> Option<usize> {
    CHAT_TAB_ITEMS.iter().position(|&id| id == item)
}

/// Spell Bar Opacity's item (a player's ticket 1953).
const SPELL_BAR_OPACITY: i32 = 102;
/// Slot Highlight's (petition 7366).
const SLOT_HIGHLIGHT: i32 = 296;
/// Pets Pass Through's item (Thorinoak's ticket 1977).
const PETS_PASS: i32 = 103;
const PLAYERS_PASS: i32 = 441;
/// Same Shortcuts on Every Character's item (Piedpiper's ticket 1987).
const SHARED_SHORTCUTS: i32 = 104;
/// Auto Save Options' item (a player's ticket 2002).
const AUTO_SAVE: i32 = 105;
/// Move Touch Pad's, Reset Touch Pad's and Button Layout's items (the server
/// owner's of 2026-11-14, "the apk client cant resize or move touch pad
/// display"; a GM's petition 2084).
const MOVE_TOUCH: i32 = 106;
const RESET_TOUCH: i32 = 107;
const TOUCH_LAYOUT: i32 = 108;
/// Target Level's item (Live petition 5130). 120, not the next free, is this
/// lane's (sibling lanes may take 110 onwards).
const TARGET_LEVEL: i32 = 120;
/// Weather's item (2026-11-15, with Flora's and Environment's sliders). 130,
/// not the next free, is this lane's, as Target Level's 120.
const WEATHER: i32 = 130;
/// Weapon Swap Back's item (a GM, 2026-11-16, work board 1581). 140, not
/// the next free, as Weather's 130.
const WEAPON_SWAP_BACK: i32 = 140;
/// Auto Weapon Swap's item (jibrish, 2026-12-07), under Weapon Swap Back. 420,
/// not the next free, as Weapon Swap Back's 140 (402 onward are Picture's).
const AUTO_WEAPON_SWAP: i32 = 420;
/// Settings Transfer's rows (jibrish, 2026-12-07, `acctsettings`): Save to
/// Account, Load from Account, Copy Settings Code (Copy UI Code and Copy
/// Keybinds Code after it, below) and Paste Settings Code,
/// Other's last category. 430 on, not the next free, as Auto Weapon Swap's 420.
const TRANSFER_SAVE: i32 = 430;
const TRANSFER_LOAD: i32 = 431;
const TRANSFER_COPY: i32 = 432;
const TRANSFER_PASTE: i32 = 433;
/// Copy UI Code and Copy Keybinds Code (jibrish, 2026-12-08), shown between
/// Copy Settings Code and Paste Settings Code: 434 and 435, the next free.
const TRANSFER_COPY_UI: i32 = 434;
const TRANSFER_COPY_KEYS: i32 = 435;

/// The Settings Transfer row of an item, if it is one.
fn transfer_row(item: i32) -> Option<crate::acctsettings::Row> {
    use crate::acctsettings::Row;
    Some(match item {
        TRANSFER_SAVE => Row::Save,
        TRANSFER_LOAD => Row::Load,
        TRANSFER_COPY => Row::Copy,
        TRANSFER_COPY_UI => Row::CopyUi,
        TRANSFER_COPY_KEYS => Row::CopyKeys,
        TRANSFER_PASTE => Row::Paste,
        _ => return None,
    })
}
/// R2 Channel Switch's item (the server owner, 2026-11-18). 150, not the next
/// free, as Weapon Swap Back's 140.
const R2_CHANNELS: i32 = 150;
/// Texture Pack Memory's item (the owner's report of 2026-11-18, "some
/// textures are not being loaded from texture packs"). 160, not the next
/// free, as R2 Channel Switch's 150.
pub(crate) const PACK_MEMORY: i32 = 160;
/// Precache Textures, Pack Compression and Rebuild Pack Cache's items (the
/// owner's of 2026-11-18, "lets look at PCSX2 how they do texture packs like
/// precaching and we can make a better version"). 170, 180 and 190, as
/// Texture Pack Memory's 160.
pub(crate) const PACK_PRECACHE: i32 = 170;
pub(crate) const PACK_COMPRESS: i32 = 180;
pub(crate) const PACK_REBUILD: i32 = 190;
/// Spell Bar Layout's item (the server owner, 2026-11-18: "When players turn
/// on 4 they need to be able to stack 4 spell bars, or 2 columns of 2, side by
/// side"). 200, not the next free, as Rebuild Pack Cache's 190; the server's
/// `qol::SPELL_BARS` turns it off with the bars.
pub(crate) const SPELL_BAR_LAYOUT: i32 = 200;
/// Utility Bar Layout's item (the server owner, 2026-11-18: "They can go in
/// the upper left, side by side vertical, or down below and the player
/// decides"). 210, as Spell Bar Layout's 200; off with the stacked bars.
pub(crate) const UTILITY_LAYOUT: i32 = 210;
/// Health Numbers' item (Live petition 5393, Spoony: "add the option to
/// overlay health as a number, or percentage, over party bars. Including
/// pets."). 220, as Utility Bar Layout's 210; the server's `qol::POWER_BARS`
/// turns it off with Power Bars.
pub(crate) const HEALTH_NUMBERS: i32 = 220;
/// Point Popups' item (Heirloom petition 4583): the training and mastery
/// points' windows, or their words in the chat.
pub(crate) const POINT_POPUPS: i32 = 499;
/// Group Effects' item (jibrish, 2026-11-22: "add very small / tiny icon
/// versions for the buffs group members have"). 230, as Health Numbers' 220;
/// the server's `qol::PET_EFFECTS` turns it off with Pet Effects.
pub(crate) const GROUP_EFFECTS: i32 = 230;
/// Debuff Icons' item (Heirloom petition 2997: "Debuffs cast on evil NPCs
/// (combat) give an icon under their ID plate with remaining time on the
/// debuff"). 260, not the next free (sibling lanes may take 258 onwards); the
/// server's `qol::PET_EFFECTS` turns it off with Pet Effects.
pub(crate) const NPC_DEBUFFS: i32 = 260;
/// Auto Loot's item (Heirloom petition 3008), with General's rows (Combat's
/// page is full). 270, not the next free, as Debuff Icons' 260; the server's
/// `qol::AUTO_CAST` turns it off with Auto-Cast.
pub(crate) const AUTO_LOOT: i32 = 270;
/// Attack With Abilities' item (Heirloom petition 3015), with Combat's rows;
/// off with Auto-Cast, as Auto Loot.
pub(crate) const ATTACK_ABILITIES: i32 = 271;
/// Auto-Cast Group Heals' item (Heirloom petition 3915), under Auto-Cast on
/// Combat's page (a long page since); off with Auto-Cast. 380, not the next
/// free, as Debuff Icons' 260.
pub(crate) const AUTO_HEAL_GROUP: i32 = 380;
/// Auto Target Swap's item (Heirloom petition 3921), under Auto Target on
/// Combat's page (a long page since); off with Auto-Cast. 381, not the next
/// free, as Debuff Icons' 260 (380 is Auto-Cast Group Heals', built beside it).
pub(crate) const AUTO_TARGET_SWAP: i32 = 381;
/// Auto-Cast Take Turns' item (Heirloom petitions 4909, 4910), after Auto
/// Target Swap on Combat's page; off with Auto-Cast. 382, beside 380 and 381.
pub(crate) const AUTO_TAKE_TURNS: i32 = 382;
/// The Music Player's rows (the owner, 2026-12-19: "a mp3 player that plays
/// the discs songs", `jukebox`), a page of Gameplay's: the player on or off,
/// the track by name, Shuffle, Repeat. 502-505.
pub(crate) const MUSIC_PLAYER: i32 = 502;
pub(crate) const MUSIC_TRACK: i32 = 503;
pub(crate) const MUSIC_SHUFFLE: i32 = 504;
pub(crate) const MUSIC_REPEAT: i32 = 505;
/// Spell Effects' item (jibrish, 2026-12-06: "make this adjustable ... default
/// PC is 64 but they can turn it down to 24 and maybe increase it to 96"): how
/// many spell visuals play at once (`settings::ClientOptions::spell_effects`),
/// on Graphics' Lighting page after Particles. 390, not the next free, as
/// Auto-Cast Group Heals' 380.
pub(crate) const SPELL_EFFECTS: i32 = 390;
/// The picture's finish (the owner, 2026-12-07: "build all ... as optional
/// toggles"), each off by default: Texture Filtering (Off, 2x .. 16x) and
/// Edge Smoothing on Graphics' Image Quality page, HDR Lighting
/// on its Lighting page after Shadow Distance and Glow at that page's foot.
/// 397 on, past Settings Preset's 395 and Improved Water's 396 (their own
/// branches) and the mode box's 400 and 401.
pub(crate) const TEXTURE_FILTERING: i32 = 397;
pub(crate) const EDGE_SMOOTHING: i32 = 398;
pub(crate) const GLOW: i32 = 399;
pub(crate) const HDR_LIGHTING: i32 = 402;
const MATERIAL_DETAIL: i32 = 489;
/// Item Art (Graphics > World, under Art; `ClientOptions::item_art`): armour,
/// robes, helms and item icons off either disc, whatever Art draws.
const ITEM_ART: i32 = 570;
const TERRAIN_BLENDING: i32 = 490;
const PROCEDURAL_GRASS: i32 = 491;
const WET_SURFACES: i32 = 492;
/// Advanced Weather's item (2026-12-26; `ClientOptions::advanced_weather`),
/// under Weather.
const ADVANCED_WEATHER: i32 = 540;
/// Underwater Life's item (2027-01-01; `ClientOptions::underwater_life`),
/// under Effects (World has all the rows it can).
const UNDERWATER_LIFE: i32 = 695;

/// Ray Tracing's item (Extended > Graphics > Ray Tracing, 2026-12-07): Sun Shadows traced
/// on a card that traces rays (`render::rt`). 403, not the next free: 395
/// to 399 and 402 are other branches' (Settings Preset, Improved Water,
/// Texture Filtering, Edge Smoothing, Glow, HDR Lighting).
pub(crate) const RAY_TRACING: i32 = 403;
/// Traced Light's item (Extended > Graphics > Ray Tracing, 2026-12-07): the light that
/// fills a scene traced with Ray Tracing (`render::rtgi`), after Ray
/// Tracing's row.
pub(crate) const TRACED_LIGHT: i32 = 404;
/// Traced Reflections' item (Extended > Graphics > Ray Tracing, 2026-12-07): Improved
/// Water's reflections a ray through the world with Ray Tracing
/// (`render::rt::reflect`), after Traced Light's row. 405, the next free
/// (420 and 430 to 433 are other branches').
pub(crate) const TRACED_REFLECTIONS: i32 = 405;
/// The VR Headset page's items (Extended > System, on Windows): the game in a
/// VR headset from its next start (`vr`), and how far a push turns in it
/// (`vr::snap`). 530 to 533: 507 is Were Form Armor's, and others below are open branches'.
const VR_HEADSET: i32 = 530;
const SNAP_TURN: i32 = 531;
/// The hand that points (`vr::hands`).
const VR_HAND: i32 = 532;
/// The desktop window filled with an eye's picture (`vr::headset`).
const VR_FILL: i32 = 533;
/// The picture held to the head (`vr::lock`), and `vr::voice`. (534 to 540 are
/// near other open branches'.)
const VR_LOCK: i32 = 550;
const VR_VOICE: i32 = 551;
/// The spell ring round the pointing hand (`vr::ring`).
const VR_RING: i32 = 552;
/// Which way the camera's stick turns in the headset (`mouse::right_is_right`).
const VR_TURN: i32 = 553;
/// VR Headset's page's warning, always on it (Jibrish, 2026-12-26: "the menus
/// need to CLEARLY say this is an early alpha"): its heading, and its words in
/// `VR_WARNING_ROWS` rows. VR Headset turns on at a second press under it.
const VR_WARNING_HEAD: &str = "EARLY ALPHA: USE WITH CARE";
const VR_WARNING: &str = "VR is unfinished and may have bugs, freezes or flicker. It may cause nausea, dizziness or eye strain: stop at once if you feel unwell. You can't see the room around you: clear your play area and be aware of your surroundings.";
const VR_WARNING_ROWS: i32 = 7;
const VR_WARNING_COLOR: [f32; 4] = [0.6, 0.05, 0.02, 1.0];
/// Texture Packs' page's warning, in red over its rows (Jibrish,
/// 2026-12-28), in `PACK_WARNING_ROWS` rows with a row clear under them.
const PACK_WARNING: &str = "WARNING: CAUSES LAG. An 8gb graphics card is the recommended minimum, 12gb is recommended. With 12gb+, set pack memory to 8gb. Under 8gb, use at your own risk: it will lag.";
const PACK_WARNING_ROWS: i32 = 6;
const PACK_WARNING_COLOR: [f32; 4] = [0.75, 0.03, 0.02, 1.0];
/// Dark Places' item (Extended > Graphics > Ray Tracing, 2026-12-07): how Traced Light's
/// Bounce Light draws caves, dungeons and rooms (`render::rt::Dark`), after
/// Traced Light's row. 406, the next free.
pub(crate) const DARK_PLACES: i32 = 406;
/// DPS Meter Columns' and DPS Meter Sort's items (Heirloom petition 3030:
/// "DPS meter should have options to include healing per second, and if
/// possible power provided per second"). 272 and 273, not the next free, as
/// Debuff Icons' 260 (270 and 271 were taken by Auto Loot and Attack With
/// Abilities, built beside them); the server's `qol::DPS_METER` turns them off
/// with the meter.
pub(crate) const DPS_COLUMNS: i32 = 272;
pub(crate) const DPS_SORT: i32 = 273;
const SHOW_FPS: i32 = 274;
/// Language's item (Extended > System > Language, 2026-12-25). 520, clear of
/// the numbers open branches take.
pub(crate) const LANGUAGE: i32 = 520;
/// Auto Download's, under it: a language's file, and newer ones, fetched by a
/// start in it (jibrish, 2026-12-26).
pub(crate) const LANGUAGE_AUTO: i32 = 521;
/// Own Name Plate's item (Heirloom petition 3081), with Name Plates' rows.
/// 291, not the next free, as Damage Taken's 290 (`numcolor::TAKEN_ITEM`).
const OWN_PLATE: i32 = 291;
/// Mercenary Names' item, on Name Plates' page until 2026-12-09 (now
/// Mercenaries > Visibility). 365, beside Mercenary Numbers' 360, not the
/// next free (sibling lanes take the next ones).
const MERC_NAMES: i32 = 365;
/// Mercenaries > Visibility's (2026-12-09): others', the group's and the
/// raid's mercs drawn or not (`settings::mercs_shown`). 470 on, clear of the
/// numbers open branches take.
const MERC_OTHERS: i32 = 470;
const MERC_GROUP: i32 = 471;
const MERC_RAID: i32 = 472;
/// Coach Talk on Arrival's (Heirloom petition 3091) and Strafe Speed's (Live
/// petition 5633) items, on Other's Movement page; the server's
/// `qol::AUTO_CAST` turns them off with the automation.
pub(crate) const COACH_TALK: i32 = 292;
pub(crate) const STRAFE_SPEED: i32 = 293;
/// Stick Dead Zone (petition 7358): `input::step_dead_zone`.
const STICK_DEAD_ZONE_ROW: i32 = 295;
pub(crate) const TARGET_OF_TARGET: i32 = 294;
/// Foliage's rows (Heirloom petition 3197, 2026-11-26): Foliage Density
/// (Retail, 2x, 3x: `vi::flora::System::density`) and Foliage Reacts (Off,
/// On: `flora::React`), on Graphics' Foliage page. 320, not the next free.
pub(crate) const FOLIAGE_DENSITY: i32 = 320;
/// Master Volume's (Heirloom petition 3261, 2026-11-26): the whole output
/// turned down under the game's Fx and Music Volume (`audio::set_master`),
/// on Other's Sound page. 340, not the next free.
pub(crate) const MASTER_VOLUME: i32 = 340;
/// Save HUD Layout's (Heirloom petition 3266): the HUD kept under a name from
/// the options (`hudlayout::save_picked`), on UI's HUD Layout page with Load
/// HUD Layout (`HUD_PROFILE`) and Reset HUD.
pub(crate) const HUD_SAVE: i32 = 341;
/// Town Map First's (Live petition 5650): M in a town opens the map on the
/// town (`map::Map::show`), on UI's Map page.
pub(crate) const TOWN_MAP: i32 = 342;
/// Group Finder Button's (the owner's of 2026-12-28, on by default): the
/// group finder's icon in the minimap's corner, on UI's Map page.
pub(crate) const FINDER_BUTTON: i32 = 344;
/// EQOA Button's (jibrish, 2027-01-01, on by default): the PC interface's button for
/// everything and its slots (`eqoamenu`), on HUD's HUD Layout page; the Controller has none.
pub(crate) const EQOA_BUTTON: i32 = 345;
/// HD Map's (Heirloom 4576, off by default): the map's zone pictures at
/// twice the detail, on UI's Map page.
pub(crate) const MAP_HD: i32 = 488;
/// Feet on Slopes' (the owner's of 2026-11-26, on by default): a biped's legs
/// fitted to the ground under each foot (`feet`), on Graphics' Characters page.
pub(crate) const FEET_ON_SLOPES: i32 = 343;
/// Footprints' (the owner's of 2026-12-16, off by default): prints in sand and
/// snow (`footprints`), under Feet on Slopes. 500, past every other.
pub(crate) const FOOTPRINTS: i32 = 500;
const WERE_FORM_ARMOR: i32 = 507;
/// Hold to Scroll's (Heirloom petition 4830, off by default): a direction held
/// on a controller keeps walking the ability bar, on HUD's Action Bars page.
pub(crate) const HOLD_SCROLL: i32 = 501;
/// Improved Water (2026-12-07, Graphics > World; `ClientOptions::improved_water`).
pub(crate) const IMPROVED_WATER: i32 = 396;
/// Character Reflections (2026-12-08, Graphics > World, with Improved Water;
/// `ClientOptions::character_reflections`).
pub(crate) const CHARACTER_REFLECTIONS: i32 = 409;
/// Improved Sky (2026-12-08, Graphics > World; `ClientOptions::improved_sky`).
pub(crate) const IMPROVED_SKY: i32 = 407;
/// Graphics Preset's rows (jibrish, 2026-12-08: "add to the top of this for
/// graphics defaults low/medium/high/ultra"): Low, Medium, High and Ultra
/// (`presets::Preset`), each putting its Graphics rows on at a second press
/// (`arm`), on the Preset page, the Graphics folder's first entry. 410 to
/// 413, not the next free: 406 is Dark Places' and 408 World Distance's
/// (their branches).
pub(crate) const PRESET_LOW: i32 = 410;
pub(crate) const PRESET_MEDIUM: i32 = 411;
pub(crate) const PRESET_HIGH: i32 = 412;
pub(crate) const PRESET_ULTRA: i32 = 413;
/// The PS2 game's look (jibrish, 2026-12-29), the page's last row. 595, past
/// the ones about it.
pub(crate) const PRESET_ORIGINAL: i32 = 595;
/// The Preset page's rows, in `presets::Preset::ALL`'s order.
const PRESET_ROWS: &[i32] = &[PRESET_LOW, PRESET_MEDIUM, PRESET_HIGH, PRESET_ULTRA, PRESET_ORIGINAL];
/// The Preset page's name in the code (`ALL_CATEGORIES`, tests); a player
/// sees it as `preset_label` names it (jibrish, 2026-12-08: "rename it from
/// "preset" to "Graphics: High" etc"), in the Graphics menu and the page's
/// title.
const PRESET_PAGE: &str = "Preset";

/// The Preset page's entry in the Graphics menu and its title: "Graphics:"
/// and the preset `c`'s rows are ("Graphics: High"), Custom when none.
fn preset_label(c: &ClientOptions) -> String {
    format!("{}: {}", lang::text(F_GRAPHICS[0]), lang::text(crate::presets::Preset::of(c).map_or("Custom", |p| p.name())))
}

/// The preset a Preset row puts on.
fn preset_of_row(item: i32) -> Option<crate::presets::Preset> {
    PRESET_ROWS.iter().position(|&i| i == item).map(|k| crate::presets::Preset::ALL[k])
}

/// World Distance (2026-12-08, Graphics > World, under Fog;
/// `ClientOptions::world_distance`): the ground, trees and buildings drawn
/// out to 1.5, 2 or 3 times the game's 900 (`stream::Radii`). 406 is Dark
/// Places' (its branch).
pub(crate) const WORLD_DISTANCE: i32 = 408;
/// Personal Light (2026-12-08, Graphics > Lighting & Shadows, under Dynamic
/// Lighting; `ClientOptions::personal_light`): the player's own light round
/// them, On (the game's) or Off. 409 to 414 left to other branches' rows.
pub(crate) const PERSONAL_LIGHT: i32 = 415;

/// World Distance a step on (`d` > 0) or back, round this build's steps
/// (`settings::world_distance_most`).
pub(crate) fn world_distance_step(now: u16, d: i32) -> u16 {
    let most = crate::settings::world_distance_most();
    let steps: Vec<u16> = crate::settings::WORLD_DISTANCES.into_iter().filter(|&v| v <= most).collect();
    let n = steps.len() as i32;
    let at = steps.iter().position(|&v| v == now).unwrap_or(0) as i32;
    steps[(at + d.signum() + n).rem_euclid(n) as usize]
}

/// World Distance's value as the row shows it.
pub(crate) fn world_distance_name(v: u16) -> &'static str {
    match v {
        150 => "1.5x",
        200 => "2x",
        300 => "3x",
        _ => "Retail",
    }
}
pub(crate) const FOLIAGE_REACTS: i32 = 321;
/// Foliage Distance's (Heirloom petition 3356, 2026-11-27): the plants drawn
/// out to 1.5, 2 or 3 times the game's 40 units (`vi::flora::System::distance`),
/// on Graphics' Foliage page.
pub(crate) const FOLIAGE_DISTANCE: i32 = 322;

/// Foliage Distance a step on (`d` > 0) or back, round this build's steps
/// (`settings::foliage_distance_most`).
pub(crate) fn foliage_distance_step(now: u16, d: i32) -> u16 {
    let most = crate::settings::foliage_distance_most();
    let steps: Vec<u16> = crate::settings::FOLIAGE_DISTANCES.into_iter().filter(|&v| v <= most).collect();
    let n = steps.len() as i32;
    let at = steps.iter().position(|&v| v == now).unwrap_or(0) as i32;
    steps[(at + d.signum() + n).rem_euclid(n) as usize]
}

/// Foliage Distance's value as the row shows it.
pub(crate) fn foliage_distance_name(v: u16) -> &'static str {
    match v {
        150 => "1.5x",
        200 => "2x",
        300 => "3x",
        _ => "Retail",
    }
}
/// Field of View's (Heirloom petition 3336, the owner's of 2026-11-27): the
/// world's view up the height, 45 to 95 degrees, the game's 55 by default
/// (`settings::ClientOptions::fov`, `walker::Walker::view`), on Graphics'
/// Video page. 350, not the next free.
pub(crate) const FIELD_OF_VIEW: i32 = 350;
/// Max Brightness and Saturation (Heirloom ticket 4338, a player: "max nits
/// brightness and varying color saturation levels", jibrish's yes of
/// 2026-12-10), under Brightness on Graphics' Display page
/// (`settings::ClientOptions::max_brightness`, `saturation`).
pub(crate) const MAX_BRIGHTNESS: i32 = 480;
pub(crate) const SATURATION: i32 = 481;
/// The Faction Tracker's rows (Heirloom petition 3216, 2026-11-26): Faction
/// Tracker (Off, On: `factiontrack`) and Faction Tracker Shows (Number, Bar,
/// Both), on UI's Faction Tracker page.
pub(crate) const FACTION_TRACK: i32 = 330;
pub(crate) const FACTION_TRACK_STYLE: i32 = 331;
/// Inventory's rows (Heirloom petition 3118): Inventory Style (Retail List
/// or Bags, `bags`), Bag Sort, Compare Gear (`compare`). An [OG] account's
/// (`qol::LOCKED`) read as the game's and do not turn.
pub(crate) const INVENTORY_STYLE: i32 = 275;
pub(crate) const BAG_SORT: i32 = 276;
pub(crate) const COMPARE_GEAR: i32 = 277;
pub(crate) const DPS_HIDE_MERCS: i32 = 278;
/// Mercs as Own Rows' item (Heirloom petition 3136: "Can we keep the option to
/// see each merc's DPS individually?"), with the DPS Meter's rows: each merc a
/// row of its own on a server of layout 5 (`dpsmeter`). Off by default.
pub(crate) const DPS_MERC_ROWS: i32 = 279;
/// DPS Meter Lines' item (Heirloom petition 3397): the most rows the meter
/// shows, All (as many as fit, the default) or 5 to 25 (`dpsmeter::LINES`).
pub(crate) const DPS_LINES: i32 = 281;

const CURSOR_SIZE: i32 = 656;
const HUD_SCALE: i32 = 240;
const NAMEPLATE_SCALE: i32 = 241;
const CHAT_WIDTH: i32 = 242;
const CHAT_ROWS: i32 = 243;
const CHAT_OPACITY: i32 = 244;
const INLINE_CHAT: i32 = 245;
const CHAT_FADE_DELAY: i32 = 246;
pub(crate) const SPELL_BAR_SIZE: i32 = 247;
pub(crate) const ITEM_QUICKBARS: i32 = 258;
const CHAT_WAKE_ON_MESSAGE: i32 = 248;
/// Chat Text Size's item (`settings::ClientOptions::chat_text_size`), with
/// Chat's rows in both interfaces.
const CHAT_TEXT_SIZE: i32 = 249;
/// A/D Keys' item (petition 2909). 250, as Interface Size's 240s.
const AD_KEYS: i32 = 250;
/// Third person keeps the original shared slider's item.
const THIRD_PERSON_TURN: i32 = 17;
const FIRST_PERSON_TURN: i32 = 506;
/// First Person Body's item (Heirloom ticket 4021: "see your arms and
/// weapons in first person"), on Gameplay's Camera page: the player's own
/// body drawn in first person, its head left out (`play::fp_body_geometry`).
/// 440, not the next free: 409 on are other branches'.
const FIRST_PERSON_BODY: i32 = 440;
/// Combat Text at Damage Numbers (jibrish, 2026-12-11): Classic or Split Rows
/// (`damage::Layout`).
pub(crate) const COMBAT_TEXT: i32 = 374;
/// HUD Extras' rows (petitions 2924-2928): Buff Timers (the Buff Window's
/// time left on each icon), Stat Window (`statwnd`), Item Slot Icons (the
/// item quick slots' items' own icons, `hudmenu`).
pub(crate) const BUFF_TIMERS: i32 = 251;
/// Blood Count's item (Heirloom petition 4730): a vampire's Units of Blood on
/// an icon of the Buff Window's own.
pub(crate) const BLOOD_COUNT: i32 = 493;
pub(crate) const STAT_WINDOW: i32 = 252;
/// Stat Maximums' item (Live petition 6972, the owner's yes 2026-12-25):
/// Character > Summary's stat caps shown or not.
pub(crate) const STAT_MAXES: i32 = 494;
pub(crate) const ITEM_ICONS: i32 = 253;
/// Bar Counts' item (Heirloom petition 4928, the owner's yes 2026-12-19):
/// counts on the item quick slots and a ranged weapon set's ammunition, after
/// Item Slot Icons on Action Bars; off with the spell bars' extras. 383, the
/// next free after Auto-Cast Take Turns' 382.
pub(crate) const BAR_COUNTS: i32 = 383;
/// Spell Cooldowns (petition 2946), with HUD Extras' rows.
pub(crate) const SPELL_COOLDOWNS: i32 = 255;
/// Mouseover Casting (petition 2960), with Combat's rows (the PC's).
pub(crate) const MOUSEOVER_CAST: i32 = 257;
/// HUD Layouts (petition 2947): the named layouts `/hud save` kept, stepped
/// through with left and right, the one shown loaded with ✕.
const HUD_PROFILE: i32 = 256;
/// Hotkey Label Size % (petition 2945), with the PC's Interface Size rows.
const HOTKEY_LABEL: i32 = 254;

/// Slow in Background's item (a GM's petition 1634; on by default since
/// 2026-12-08: a window not in front draws at the game's 30; natively: a
/// page's pace in the back is the browser's).
const SLOW_UNFOCUSED: i32 = 82;

/// What a category's page says beside its Back legend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Note {
    /// that the language chosen is the next start's (`language::note`)
    Language,
    /// where a one-handed layout's keys are changed (`onehand`)
    OneHand,
    ColorVision,
    CustomColors,
    None,
    /// what a row of the VR Headset page does (that VR Headset waits for the
    /// next start), and the warning under the rows
    Vr,
    /// what a row of VR Controls does
    VrControls,
    Movement,
    /// what Character Reflections needs, or does, while it is chosen
    /// (`mirror_note`)
    World,
    /// what this window reads (`input::reads`); while a touch size or
    /// Touch Edge is chosen and the window has no room for a size asked, the
    /// size drawn (`touch_note`)
    Reads,
    /// what this server gives (`WndOptions::server_note`), while NPC/PC
    /// Display or Distance is chosen
    Server,
    /// what Texture Filtering or Edge Smoothing does, while it is chosen
    Scale,
    /// how many replacements the packs hold and where, how many textures
    /// have been dumped while Dump Textures is chosen, or where the folder
    /// is while Texture Folder is (`texpack::note`), natively
    Textures,
    /// that Sun Shadows or Light Shadows need Dynamic Lighting, while they
    /// are chosen and on and it is off (`sun_note`, `light_note`)
    Lighting,
    /// that this server keeps no meter, while a DPS Meter row is chosen
    /// (`WndOptions::meter_note`, which play sets)
    Meter,
    /// the Mercenaries pages': whose mercs a Visibility row covers, what a
    /// merc row does, and the meter's notes for its merc rows
    Mercs,
    /// that this server has no item links, while Item Links is chosen
    /// (`WndOptions::links_note`, which play sets)
    Links,
    /// what the Faction Tracker follows, or that this server keeps none
    /// (`WndOptions::faction_note`, which play sets)
    Faction,
    /// how the HUD's pieces move while Move HUD is on and chosen (`hudlayout`)
    Hud,
    /// how a chat tab is named (`/tabname`), on the Chat Tabs page
    ChatTabs,
    /// how the touch pad is moved while Move Touch Pad is on and chosen, and
    /// where Button Layout's Bottom puts Select and Start while it is chosen
    TouchLayout,
    /// what Shared Shortcuts and Auto-Save Settings do, while they are
    /// chosen; what a Settings Transfer row does, or what its ✕ said
    /// (`acctsettings::Rows::note`)
    Shortcuts,
    /// what a Graphics Preset row's preset is, or that it is the one
    /// recommended for this device (`settings::recommended`)
    Preset,
}

/// One of Extended's pages: its name, its rows (their items, in the page's
/// order, both interfaces' together: `category` gives each its own), its
/// note, and the folders it is filed in (`folder`: a folder of the first
/// menu, then a folder inside that one, if any). The folders' menus are made
/// from the pages (`entries`): a folder lists its pages, and the folders in
/// it, in the order their first page comes in `ALL_CATEGORIES`.
#[derive(Clone, Copy)]
struct Category {
    name: &'static str,
    items: &'static [i32],
    note: Note,
    folder: &'static [&'static str],
}

/// Extended's first menu (jibrish, 2026-12-07: "The extended menu is getting
/// unruly ... make sure everything is categorized together correctly,
/// obviously named, and easy to navigate", "sub foldered", "industry best
/// practices"): a folder for each thing on the screen or kind of play, in
/// place of petition 1631's Graphics, UI and Other (UI had filled its menu's
/// fifteen rows, and its new rows went wherever a page had room).
const F_GRAPHICS: &[&str] = &["Graphics"];
const F_HUD: &[&str] = &["HUD"];
const F_CHAT: &[&str] = &["Chat"];
const F_MAP: &[&str] = &["Map & Quests"];
const F_COMBAT: &[&str] = &["Combat"];
/// the floating numbers' sizes and colours: a folder in Combat, named as the
/// game's Game page names them (Damage Numbers)
const F_DAMAGE_NUMBERS: &[&str] = &["Combat", "Damage Numbers"];
const F_GAMEPLAY: &[&str] = &["Gameplay"];
/// every mercenary row together (jibrish, 2026-12-09: "put mercenary menu
/// options in a new mercenary menu under options > extended"), listed where
/// the server has mercs (`folder_shown`)
const F_MERCS: &[&str] = &["Mercenaries"];
/// the touch screen's pad (petition 2084), listed where a touch screen has
/// been used (`folder_shown`)
const F_TOUCH: &[&str] = &["Touch Screen"];
const F_SYSTEM: &[&str] = &["System"];
const F_ACCESS: &[&str] = &["Accessibility"];

/// Extended's pages, each a page of `MENU_MOST` rows at most, in their
/// folders' order. A row the server turns off says so on its page
/// (`page_note`); a row neither interface shows here is in no page.
const ALL_CATEGORIES: [Category; 52] = [
    // Graphics: Display (natively Display Mode first, F3 20261024-201507: full
    // screen was F11's alone), the picture's quality, the lights with every
    // row Dynamic Lighting carries under it, the effects, the world, its
    // plants, the characters, and (natively) the texture packs
    // the Graphics Preset first (2026-12-08): it sets rows of every page
    // after it
    Category { name: PRESET_PAGE, items: PRESET_ROWS, note: Note::Preset, folder: F_GRAPHICS },
    Category { name: "Display", items: DISPLAY, note: Note::None, folder: F_GRAPHICS },
    Category { name: "Image Quality", items: &[TEXTURE_FILTERING, EDGE_SMOOTHING, 35], note: Note::Scale, folder: F_GRAPHICS },
    // the lights (jibrish, 2026-12-07: "make sure the new lighting settings
    // we are working on right now go into the right places, such as glow"):
    // Dynamic Lighting, the shadows it draws, then how bright light gets,
    // HDR Lighting with Glow beside it (a glow's strength or halo, when they
    // come, under Glow), Ambient Occlusion last; ray tracing's rows a page of
    // their own after it (`lighting_rows_in_their_places`). Personal Light
    // (2026-12-08) under Dynamic Lighting: a light, lit under every lighting
    Category { name: "Lighting & Shadows", items: &[52, PERSONAL_LIGHT, 53, 56, 57, HDR_LIGHTING, GLOW, MATERIAL_DETAIL, 54], note: Note::Lighting, folder: F_GRAPHICS },
    // ray tracing's (2026-12-07): Ray Tracing, which needs Sun Shadows (its
    // note says so), then what needs it; Dark Places (2026-12-07) under
    // Traced Light, whose Bounce Light it shapes
    Category { name: "Ray Tracing", items: &[RAY_TRACING, TRACED_LIGHT, DARK_PLACES, TRACED_REFLECTIONS], note: Note::Lighting, folder: F_GRAPHICS },
    // what the effect volumes and spells draw, and the weather
    Category { name: "Effects", items: &[SPELL_EFFECTS, 63, 37, 47, WEATHER, ADVANCED_WEATHER, UNDERWATER_LIFE], note: Note::Lighting, folder: F_GRAPHICS },
    // World Distance under Fog: past the game's fog only Fog turned down
    // shows the farther ground
    Category { name: "World", items: &[20, WORLD_DISTANCE, IMPROVED_WATER, CHARACTER_REFLECTIONS, IMPROVED_SKY, 25, ITEM_ART, TERRAIN_BLENDING, WET_SURFACES], note: Note::World, folder: F_GRAPHICS },
    Category { name: "Foliage", items: &[36, FOLIAGE_DENSITY, FOLIAGE_DISTANCE, FOLIAGE_REACTS, PROCEDURAL_GRASS], note: Note::None, folder: F_GRAPHICS },
    Category { name: "Characters", items: &[23, 24, 12, 46, FEET_ON_SLOPES, FOOTPRINTS, WERE_FORM_ARMOR], note: Note::Server, folder: F_GRAPHICS },
    Category { name: "Texture Packs", items: TEXTURES, note: Note::Textures, folder: F_GRAPHICS },
    // HUD: its layout, its size and sharpness, the spell and utility bars,
    // the windows of the player's own state, the group's and raid's bars, the
    // target's box, the name plates and the PC mouse pointer
    Category { name: "HUD Layout", items: &[EQOA_BUTTON, 76, HUD_SAVE, HUD_PROFILE, 77], note: Note::Hud, folder: F_HUD },
    Category { name: "Size & Sharpness", items: &[HUD_SCALE, 40, 30], note: Note::None, folder: F_HUD },
    Category { name: "Action Bars", items: ACTION_BARS, note: Note::Hud, folder: F_HUD },
    Category { name: "Status Windows", items: &[83, BUFF_TIMERS, BLOOD_COUNT, STAT_WINDOW, STAT_MAXES, POINT_POPUPS, FACTION_TRACK, FACTION_TRACK_STYLE], note: Note::Faction, folder: F_HUD },
    // the pet's buff icons beside the group's: the server turns both off at
    // once (Mercs in Raid List on Mercenaries > Visibility since 2026-12-09)
    Category { name: "Group & Raid", items: &[86, HEALTH_NUMBERS, GROUP_EFFECTS, 58, 49], note: Note::None, folder: F_HUD },
    // Debuff Icons in the target box by default (petition 3020)
    Category { name: "Target", items: &[TARGET_OF_TARGET, TARGET_LEVEL, NPC_DEBUFFS], note: Note::None, folder: F_HUD },
    // (Merc Names on Mercenaries > Visibility since 2026-12-09)
    Category { name: "Name Plates", items: &[27, NAMEPLATE_SCALE, 34, OWN_PLATE], note: Note::None, folder: F_HUD },
    Category { name: "Mouse", items: &[pc_cursor::SYSTEM, pc_cursor::CREST, pc_cursor::LEAF, pc_cursor::FANG, pc_cursor::ARROW, CURSOR_SIZE], note: Note::Hud, folder: F_HUD },
    // Chat: the box and its typing, then where each kind of line goes
    Category { name: "Chat Window", items: CHAT_WINDOW, note: Note::Links, folder: F_CHAT },
    Category { name: "Chat Tabs", items: &CHAT_TAB_ITEMS, note: Note::ChatTabs, folder: F_CHAT },
    // Map & Quests
    Category { name: "Map", items: &[41, 42, TOWN_MAP, MAP_HD, 87, 91, FINDER_BUTTON, 43], note: Note::None, folder: F_MAP },
    Category { name: "Quests", items: &[44, 45, 85], note: Note::None, folder: F_MAP },
    Category { name: "Minimap Colors", items: &[300, 301, 302, 303, 304, 305, 306, crate::minimapcolor::SPELLS_SHOWN_ITEM], note: Note::None, folder: F_MAP },
    // Combat: the automation, the attacks and weapon sets, the floating
    // numbers (a folder of their own), the meter
    Category { name: "Casting & Targeting", items: AUTO_CAST_PAGE, note: Note::None, folder: F_COMBAT },
    Category { name: "Attacks & Weapons", items: &[ATTACK_ABILITIES, WEAPON_SWAP_BACK, AUTO_WEAPON_SWAP], note: Note::None, folder: F_COMBAT },
    Category { name: "Combat Text", items: &[COMBAT_TEXT], note: Note::None, folder: F_DAMAGE_NUMBERS },
    Category { name: "Number Sizes", items: &crate::numsize::ITEMS, note: Note::None, folder: F_DAMAGE_NUMBERS },
    // (the merc's two colours, and the meter's two merc rows, on
    // Mercenaries > Numbers & DPS Meter since 2026-12-09)
    Category { name: "Number Colors", items: NUMBER_COLORS, note: Note::None, folder: F_DAMAGE_NUMBERS },
    Category { name: "DPS Meter", items: &[70, 71, DPS_COLUMNS, DPS_SORT, DPS_LINES, 72], note: Note::Meter, folder: F_COMBAT },
    // Gameplay
    // First Person Body (Heirloom ticket 4021) under Screen Shake
    Category { name: "Camera", items: &[15, THIRD_PERSON_TURN, FIRST_PERSON_TURN, 18, FIRST_PERSON_BODY], note: Note::None, folder: F_GAMEPLAY },
    Category { name: "Movement & Travel", items: &[AD_KEYS, STRAFE_SPEED, STICK_DEAD_ZONE_ROW, PETS_PASS, PLAYERS_PASS, COACH_TALK], note: Note::Movement, folder: F_GAMEPLAY },
    Category { name: "Loot & Inventory", items: &[AUTO_LOOT, INVENTORY_STYLE, BAG_SORT, COMPARE_GEAR], note: Note::None, folder: F_GAMEPLAY },
    // the Music Player (2026-12-19): the disc's music in the zone's place
    Category { name: "Music Player", items: &[MUSIC_PLAYER, MUSIC_TRACK, MUSIC_SHUFFLE, MUSIC_REPEAT], note: Note::None, folder: F_GAMEPLAY },
    // Mercenaries (2026-12-09): which mercs are drawn in the world (others',
    // the group's, the raid's: "toggle visibility of other peoples, group,
    // raid mercenary's"), then their names and raid list rows; then their
    // floating numbers, those numbers' colours and their DPS Meter rows,
    // every merc row gathered from where it was
    Category { name: "Visibility", items: &[MERC_OTHERS, MERC_GROUP, MERC_RAID, MERC_NAMES, 88], note: Note::Mercs, folder: F_MERCS },
    Category { name: "Numbers & DPS Meter", items: &[MERC_NUMBERS, 80, 81, DPS_HIDE_MERCS, DPS_MERC_ROWS], note: Note::Mercs, folder: F_MERCS },
    // Touch Screen (petition 2084): the pad's sizes, then its place
    Category { name: "Size & Opacity", items: &[59, 60, 61, 62], note: Note::Reads, folder: F_TOUCH },
    Category { name: "Touch Layout", items: &[MOVE_TOUCH, TOUCH_LAYOUT, RESET_TOUCH], note: Note::TouchLayout, folder: F_TOUCH },
    // System: the client itself, what is kept and shared, several windows
    Category { name: "Updates & Loading", items: &[29, 38, 84], note: Note::None, folder: F_SYSTEM },
    // the words' language, taken at the next start
    Category { name: "Language", items: &[LANGUAGE, LANGUAGE_AUTO], note: Note::Language, folder: F_SYSTEM },
    // what is kept and shared, Settings Transfer's rows (`acctsettings`) after
    // the two that were here
    Category { name: "Saving & Sharing", items: &[AUTO_SAVE, SHARED_SHORTCUTS, TRANSFER_SAVE, TRANSFER_LOAD, TRANSFER_COPY, TRANSFER_COPY_UI, TRANSFER_COPY_KEYS, TRANSFER_PASTE], note: Note::Shortcuts, folder: F_SYSTEM },
    Category { name: "Multi-boxing", items: MULTIBOX, note: Note::Reads, folder: F_SYSTEM },
    Category { name: "VR (Early Alpha)", items: VR, note: Note::Vr, folder: F_SYSTEM },
    // its turning and its hands, on a page of their own: the warning takes half of the first
    Category { name: "VR Controls", items: VR_CONTROLS, note: Note::VrControls, folder: F_SYSTEM },
    // the frame count (a page's; `PERFORMANCE`)
    Category { name: "Performance", items: PERFORMANCE, note: Note::None, folder: F_SYSTEM },
    Category { name: "One-Handed", items: crate::onehand::ITEMS, note: Note::OneHand, folder: F_ACCESS },
    // Slot Highlight (petition 7366) with the colours, though no mode moves it
    Category { name: "Color Vision", items: &[600, 601, 602, 603, 604, 605, 607, 608, SLOT_HIGHLIGHT], note: Note::ColorVision, folder: F_ACCESS },
    Category { name: "Name Tags", items: &[646, 647, 648, 649, 650], note: Note::ColorVision, folder: F_ACCESS },
    Category { name: "Custom Con Colors", items: &[610, 611, 612, 613, 614, 615], note: Note::CustomColors, folder: F_ACCESS },
    Category { name: "Custom Combat", items: &[616, 617, 618, 619, 620, 621, 622], note: Note::CustomColors, folder: F_ACCESS },
    Category { name: "Custom Names", items: &[623, 624, 625, 626, 627], note: Note::CustomColors, folder: F_ACCESS },
    Category { name: "Custom Map", items: &[628, 629, 630, 631, 632, 633, 634], note: Note::CustomColors, folder: F_ACCESS },
    Category { name: "Custom Chat", items: &[635, 636, 637, 638, 639, 640, 641, 642, 643, 644, 645], note: Note::CustomColors, folder: F_ACCESS },
];
const CATEGORIES: &[Category] = &ALL_CATEGORIES;

/// Action Bars' rows, both interfaces': Item Quickbars next to the bars'
/// count (the Controller's Ability Bars, the PC's Spell Bar Rows: item 22
/// either way), the Controller's Stacked Spell Bars and Spell Bar Layout,
/// the PC's Spell Bar Size and Hotkey Label Size (`category`).
const ACTION_BARS: &[i32] = &[22, ITEM_QUICKBARS, 90, SPELL_BAR_LAYOUT, UTILITY_LAYOUT, ITEM_ICONS, BAR_COUNTS, SPELL_BAR_SIZE, SPELL_BAR_OPACITY, HOTKEY_LABEL, SPELL_COOLDOWNS, HOLD_SCROLL];
const ACTION_BARS_PC: &[i32] = &[22, ITEM_QUICKBARS, UTILITY_LAYOUT, ITEM_ICONS, BAR_COUNTS, SPELL_BAR_SIZE, SPELL_BAR_OPACITY, HOTKEY_LABEL, SPELL_COOLDOWNS];
const ACTION_BARS_PAD: &[i32] = &[22, ITEM_QUICKBARS, 90, SPELL_BAR_LAYOUT, UTILITY_LAYOUT, ITEM_ICONS, SPELL_BAR_OPACITY, SPELL_COOLDOWNS, HOLD_SCROLL];
/// Status Windows' rows with a controller: Bar Counts at their end, the
/// controller's Action Bars page holding its nine already.
const STATUS_WINDOWS_PAD: &[i32] = &[83, BUFF_TIMERS, BLOOD_COUNT, STAT_WINDOW, STAT_MAXES, POINT_POPUPS, FACTION_TRACK, FACTION_TRACK_STYLE, BAR_COUNTS];
/// Chat Window's: the PC's sizes, fade, wake and typing in the box, the
/// Controller's R2 Changes Channel.
const CHAT_WINDOW: &[i32] = &[89, CHAT_TEXT_SIZE, CHAT_WIDTH, CHAT_ROWS, CHAT_OPACITY, CHAT_FADE_DELAY, CHAT_WAKE_ON_MESSAGE, INLINE_CHAT, R2_CHANNELS, 73];
const CHAT_WINDOW_PC: &[i32] = &[89, CHAT_TEXT_SIZE, CHAT_WIDTH, CHAT_ROWS, CHAT_OPACITY, CHAT_FADE_DELAY, CHAT_WAKE_ON_MESSAGE, INLINE_CHAT, 73];
const CHAT_WINDOW_PAD: &[i32] = &[89, CHAT_TEXT_SIZE, R2_CHANNELS, 73];
/// Casting & Targeting's: Mouseover Casting the mouse's (petition 2960).
const AUTO_CAST_PAGE: &[i32] = &[78, AUTO_HEAL_GROUP, AUTO_TAKE_TURNS, 79, AUTO_TARGET_SWAP, MOUSEOVER_CAST];
const AUTO_CAST_PAD: &[i32] = &[78, AUTO_HEAL_GROUP, AUTO_TAKE_TURNS, 79, AUTO_TARGET_SWAP];

/// Category `i` as this interface has it: the pages whose rows differ
/// between the PC's and the Controller's (`ACTION_BARS`, `CHAT_WINDOW`,
/// `AUTO_CAST_PAGE`) with this one's.
fn category(i: usize) -> Category {
    let mut cat = CATEGORIES[i];
    let pc = crate::settings::pc_mode();
    cat.items = match cat.name {
        "Mouse" if !pc => &[],
        "HUD Layout" if !pc => &[76, HUD_SAVE, HUD_PROFILE, 77],
        "Action Bars" if pc => ACTION_BARS_PC,
        "Action Bars" => ACTION_BARS_PAD,
        "Chat Window" if pc => CHAT_WINDOW_PC,
        "Chat Window" => CHAT_WINDOW_PAD,
        "Casting & Targeting" if !pc => AUTO_CAST_PAD,
        "Status Windows" if !pc => STATUS_WINDOWS_PAD,
        _ => cat.items,
    };
    cat
}

/// Whether a folder of the first menu is listed: Touch Screen once a touch
/// screen has been used here (`touch::used`), Mercenaries where the server
/// has mercs (`mercs_here`; none on Live, nor before a login), every other
/// always.
fn folder_shown(folder: &str) -> bool {
    (folder != F_TOUCH[0] || crate::touch::used()) && (folder != F_MERCS[0] || mercs_here())
}

thread_local! {
    static MERCS_HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the server played on has mercenaries: it sent their list
/// (go-eqoa-server's 0x7E5B, `Play::agree_number_tags` says so each frame).
/// Extended lists its Mercenaries folder then.
pub(crate) fn mercs_here() -> bool {
    MERCS_HERE.with(|m| m.get())
}

/// The server's mercenaries heard of, or not (`mercs_here`).
pub(crate) fn set_mercs_here(on: bool) {
    MERCS_HERE.with(|m| m.set(on));
}

/// Number Colors' rows: `numcolor::ITEMS` but the merc's two (Merc Damage,
/// Merc Heals: Mercenaries > Numbers & DPS Meter since 2026-12-09).
const NUMBER_COLORS: &[i32] = &[64, 65, 66, 67, 68, 69, crate::numcolor::TAKEN_ITEM];

/// Whether page `i` is listed: it has rows here and its folder is.
fn page_shown(i: usize) -> bool {
    !category(i).items.is_empty() && folder_shown(CATEGORIES[i].folder[0])
}

/// What a folder's menu lists: a page (its place in `CATEGORIES`), or a
/// folder inside it (its name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Page(usize),
    Folder(&'static str),
}

impl Entry {
    fn name(self) -> &'static str {
        match self {
            Entry::Page(c) => CATEGORIES[c].name,
            Entry::Folder(f) => f,
        }
    }
}

/// The first menu's folders, in their pages' order: each with a page listed.
fn top_folders() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for i in (0..CATEGORIES.len()).filter(|&i| page_shown(i)) {
        let f = CATEGORIES[i].folder[0];
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// The menu of the folder at `path` (a folder of the first menu, then one in
/// it): its listed pages, and the folders in it, in their pages' order.
fn entries(path: &[&str]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for i in (0..CATEGORIES.len()).filter(|&i| page_shown(i)) {
        let f = CATEGORIES[i].folder;
        if f.len() < path.len() || f[..path.len()] != *path {
            continue;
        }
        let e = if f.len() == path.len() { Entry::Page(i) } else { Entry::Folder(f[path.len()]) };
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// A menu's words for its entries: a page's name, a folder's marked " >"
/// (it opens another menu).
fn entry_names(es: &[Entry]) -> Vec<String> {
    es.iter()
        .map(|e| match e {
            // the Preset page's: the preset the rows are now
            Entry::Page(_) if e.name() == PRESET_PAGE => preset_label(&crate::settings::client()),
            Entry::Page(_) => e.name().to_string(),
            Entry::Folder(f) => format!("{} >", lang::text(f)),
        })
        .collect()
}

/// The folder at `path`'s one page when it lists nothing else, opened with
/// it from the menu above.
fn lone(path: &[&str]) -> Option<usize> {
    match entries(path)[..] {
        [Entry::Page(c)] => Some(c),
        _ => None,
    }
}

/// Every page of Extended as the menus have it: its name, its rows, and the
/// entry to press in each menu down to it (for a picture of each).
#[cfg(test)]
pub(crate) fn testing_pages() -> Vec<(&'static str, usize, Vec<usize>)> {
    let mut out = Vec::new();
    for (g, f) in top_folders().into_iter().enumerate() {
        if let Some(c) = lone(&[f]) {
            out.push((CATEGORIES[c].name, category(c).items.len(), vec![g]));
            continue;
        }
        for (k, e) in entries(&[f]).into_iter().enumerate() {
            match e {
                Entry::Page(c) => out.push((CATEGORIES[c].name, category(c).items.len(), vec![g, k])),
                Entry::Folder(i) => {
                    for (n, e) in entries(&[f, i]).into_iter().enumerate() {
                        if let Entry::Page(c) = e {
                            out.push((CATEGORIES[c].name, category(c).items.len(), vec![g, k, n]));
                        }
                    }
                }
            }
        }
    }
    out
}

/// A row's place as a player reads it: "Extended > Combat > DPS Meter", the
/// folders and the page that list it (both interfaces' rows); "Options >
/// Sound" for the client's rows on the game's Sound page (`SOUND_ROWS`); none
/// for a row in no page. Help and chat lines name places by it, so a page
/// moved is never named where it was.
pub(crate) fn path_of(item: i32) -> Option<String> {
    if SOUND_ROWS.contains(&item) {
        return Some(format!("{} > {}", lang::text("Options"), lang::text(SOUND_PAGE)));
    }
    let c = CATEGORIES.iter().find(|c| c.items.contains(&item))?;
    Some(std::iter::once(EXTENDED).chain(c.folder.iter().copied()).chain(std::iter::once(c.name)).map(lang::text).collect::<Vec<_>>().join(" > "))
}

/// A window's title naming where it is: a folder's own name, or the folder it
/// is in and its name ("Combat > Damage Numbers").
fn titled(path: &[&str], name: &str) -> String {
    match path.last() {
        Some(p) => format!("{} > {}", lang::text(p), lang::text(name)),
        None => name.to_string(),
    }
}

/// Display's rows: natively Display Mode first (F3 20261024-201507: full
/// screen was F11's alone); a page's browser handles full screen. Field of
/// View last: a device's, kept with it as the other Graphics rows are
/// (`acctsettings`'s graphics keys). Max Brightness and Saturation under
/// Brightness, the picture's other levels.
#[cfg(not(target_arch = "wasm32"))]
const DISPLAY: &[i32] = &[33, 14, 26, 13, MAX_BRIGHTNESS, SATURATION, FIELD_OF_VIEW];
#[cfg(target_arch = "wasm32")]
const DISPLAY: &[i32] = &[14, 26, 13, MAX_BRIGHTNESS, SATURATION, FIELD_OF_VIEW];

/// VR Headset's rows, where there is VR (`vr`), and VR Controls'; the pages are
/// listed nowhere else.
#[cfg(windows)]
const VR: &[i32] = &[VR_HEADSET, VR_LOCK, VR_VOICE, VR_FILL];
#[cfg(windows)]
const VR_CONTROLS: &[i32] = &[SNAP_TURN, VR_TURN, VR_HAND, VR_RING];
#[cfg(not(windows))]
const VR: &[i32] = &[];
#[cfg(not(windows))]
const VR_CONTROLS: &[i32] = &[];

/// Performance's rows (jibrish, 2026-12-08: "make sure the option to turn on
/// show fps or not is under options > extended > system", then "add it to
/// the other clients as well"): Show FPS, the frame count on a page's status
/// line (`web`) and in a window's corner (`fpsmeter`).
const PERFORMANCE: &[i32] = &[SHOW_FPS];

/// The client's rows on the game's Sound page, after its four (2026-12-07:
/// all the sound in one place, as Profanity Filter is on Interface's): Master
/// Volume (petition 3261), natively Playback Device (a page's output is the
/// browser's), and Sound in Background.
#[cfg(not(target_arch = "wasm32"))]
const SOUND_ROWS: &[i32] = &[MASTER_VOLUME, 32, 21];
#[cfg(target_arch = "wasm32")]
const SOUND_ROWS: &[i32] = &[MASTER_VOLUME, 21];
/// The game's Sound page's name (WORDS.TXT 800), as path_of names it.
const SOUND_PAGE: &str = "Sound";

/// Multi-boxing's rows: natively Slow in Background first (a page's pace in
/// the back is the browser's), then Controller Focus and Capture Controller
/// (Sound in Background is the Sound page's).
#[cfg(not(target_arch = "wasm32"))]
const MULTIBOX: &[i32] = &[SLOW_UNFOCUSED, 16, 19];
#[cfg(target_arch = "wasm32")]
const MULTIBOX: &[i32] = &[16, 19];

/// Texture Packs' rows (natively; a page has none): the packs, their memory,
/// the cache's making (the owner's of 2026-11-18, "lets look at PCSX2 how
/// they do texture packs like precaching"), Dump Textures, on a computer
/// Texture Folder, showing the folder beside the program
/// (`texpack::open_folder`; an Android app's is in its own storage, which no
/// file manager shows), and Rebuild Pack Cache last.
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
const TEXTURES: &[i32] = &[50, PACK_MEMORY, PACK_PRECACHE, PACK_COMPRESS, 51, 55, PACK_REBUILD];
#[cfg(target_os = "android")]
const TEXTURES: &[i32] = &[50, PACK_MEMORY, PACK_PRECACHE, PACK_COMPRESS, 51, PACK_REBUILD];
#[cfg(target_arch = "wasm32")]
const TEXTURES: &[i32] = &[];

/// Texture Pack Memory's value: Auto, or its MB as "512 MB", "1 GB"; past 4
/// GB flagged "(Heavy)" (the owner's of 2026-12-09: "make sure to flag it
/// that its gpu intensive / memory intensive"; its note says why,
/// `texpack::note`).
fn pack_memory_text(mb: u16) -> String {
    match mb {
        0 => "Auto".to_string(),
        mb if mb > 4096 => format!("{} GB (Heavy)", mb / 1024),
        mb if mb % 1024 == 0 => format!("{} GB", mb / 1024),
        mb => format!("{mb} MB"),
    }
}

/// The most an Extended menu or long page can hold: its rows and legend
/// are as tall as the original fifteen-category menu, which fit.
const MENU_MOST: usize = 15;

/// The most pages a folder's menu lists, and the most folders the first
/// menu does (jibrish's "easy to navigate": a short list at every step,
/// well under the window's `MENU_MOST`).
const FOLDER_MOST: usize = 10;

/// Whether two names are the same (a `const fn`'s `==`).
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether every folder lists 1 to `FOLDER_MOST` entries and the first
/// menu as many folders at most, a folder is at most two deep (a folder of
/// the first menu, a folder in it), every page's name is its own, and each
/// folder's pages come together (so its menu reads as the list has them).
const fn folders_fit(cats: &[Category]) -> bool {
    let (mut tops, mut i) = (0, 0);
    while i < cats.len() {
        let f = cats[i].folder;
        if f.is_empty() || f.len() > 2 {
            return false;
        }
        // a name its own
        let mut j = 0;
        while j < i {
            if same(cats[j].name, cats[i].name) {
                return false;
            }
            j += 1;
        }
        // a new folder of the first menu: the one before it is done with
        if i == 0 || !same(cats[i - 1].folder[0], f[0]) {
            let mut k = 0;
            while k < i {
                if same(cats[k].folder[0], f[0]) {
                    return false;
                }
                k += 1;
            }
            tops += 1;
            // its entries: its pages and the folders in it
            let (mut n, mut k) = (0, i);
            while k < cats.len() && same(cats[k].folder[0], f[0]) {
                let g = cats[k].folder;
                if g.len() == 1 || k == i || cats[k - 1].folder.len() == 1 || !same(cats[k - 1].folder[1], g[1]) {
                    n += 1;
                }
                k += 1;
            }
            if n > FOLDER_MOST {
                return false;
            }
        }
        i += 1;
    }
    tops > 0 && tops <= FOLDER_MOST
}

const _: () = assert!(folders_fit(CATEGORIES), "a folder's menu would be too long, too deep or out of order");

/// Extended's menus (`draw_groups`, `draw_categories`): the entries from the
/// first row, the legend two under the last, as the options menu's six and
/// its legend on its eighth row of nine (`draw_menu`), the window as tall as
/// they are (F3 20261026-135758: a category drawn on the menu's legend row).
const fn menu_rows(entries: usize) -> i32 {
    entries as i32 + 3
}

/// The rows over a category's first item: Texture Packs' warning and a row
/// clear (the browser's page has no rows, so none).
const fn page_lead(cat: Category) -> i32 {
    if matches!(cat.note, Note::Textures) && !cat.items.is_empty() { PACK_WARNING_ROWS + 1 } else { 0 }
}

/// The rows a category's page is sized for: its items, what is over them
/// (`page_lead`), and on VR Headset's the warning right under them, its
/// heading and its rows (the page is as tall as one can be).
const fn page_entries(cat: Category) -> usize {
    page_lead(cat) as usize + cat.items.len() + if matches!(cat.note, Note::Vr) { 1 + VR_WARNING_ROWS as usize } else { 0 }
}

/// A standard page fits six items and its legend over the category menu.
/// Longer pages take the menu's place and can be as tall as it can be.
const STANDARD_PAGE_ITEMS: usize = 6;

/// Whether every category's page holds its rows (`MENU_MOST`).
const fn pages_fit(cats: &[Category]) -> bool {
    let mut i = 0;
    while i < cats.len() {
        if page_entries(cats[i]) > MENU_MOST {
            return false;
        }
        i += 1;
    }
    true
}

const _: () = assert!(pages_fit(CATEGORIES), "a category's page would be too tall");

/// Whether `item` is one of Extended's rows.
fn extended(item: i32) -> bool {
    EXTENDED_ITEMS.iter().any(|&(i, _)| i == item)
}

/// An Extended row's label.
fn label_of(item: i32) -> &'static str {
    EXTENDED_ITEMS.iter().find(|&&(i, _)| i == item).map_or("", |&(_, l)| l)
}

/// An Extended row's value as its frame shows it; none for a slider
/// (`slider_at`).
fn value_text(vui: &Vui, item: i32) -> Option<Vec<u16>> {
    let c = crate::settings::client();
    let on_off = |on: bool| wide(vui.words.get(if on { 551 } else { 552 }, vui.language));
    Some(match item {
        i if crate::accessibility::Vision::item(i) => wide(c.vision.value(i)),
        i if crate::onehand::Settings::item(i) => wide(&c.onehand.value(i)),
        pc_cursor::SYSTEM..=pc_cursor::ARROW => wide(if item == c.pc_cursor.row() { "Selected" } else { "Select" }),
        CURSOR_SIZE => return None,
        12 => on_off(c.lod),
        14 => wide(match crate::settings::frame_rate() {
            FrameRate::Thirty => "30",
            FrameRate::Sixty => "60",
            FrameRate::Display => "Display",
        }),
        16 => wide(&match crate::settings::focus() {
            Focus::Off => vui.words.get(552, vui.language).to_string(),
            f => crate::input::focus_name(f),
        }),
        18 => on_off(c.screen_shake),
        AD_KEYS => wide(if c.ad_turn { "Turn" } else { "Strafe" }),
        FIRST_PERSON_BODY => on_off(c.first_person_body),
        COMBAT_TEXT => wide(c.combat_text.name()),
        19 => on_off(c.capture),
        21 => on_off(c.background_sound),
        SLOW_UNFOCUSED => on_off(c.slow_unfocused[crate::multibox::place()]),
        22 if c.pc_mode => wide(&c.pc_action_rows.to_string()),
        22 => wide(&c.ability_bars.to_string()),
        25 => wide(match c.art {
            esf::Era::Frontiers => "Frontiers",
            esf::Era::Y2002 => "2002",
        }),
        ITEM_ART => wide(match c.item_art {
            None => "Match World",
            Some(esf::Era::Frontiers) => "Frontiers",
            Some(esf::Era::Y2002) => "Pre-Frontiers",
        }),
        26 => on_off(crate::settings::vsync()),
        SHOW_FPS => on_off(c.show_fps),
        29 => on_off(c.update_notices),
        LANGUAGE => wide(lang::language(c.language).map_or("English", |l| l.name)),
        LANGUAGE_AUTO => on_off(c.language_auto),
        41 => on_off(c.map),
        TOWN_MAP => on_off(c.town_map),
        MAP_HD => on_off(c.map_hd),
        42 => on_off(c.minimap),
        87 => wide(c.map_pointer.name()),
        91 => on_off(c.minimap_scroll),
        FINDER_BUTTON => on_off(c.finder_button),
        EQOA_BUTTON => on_off(c.eqoa_button),
        43 => on_off(c.map_markers),
        44 => on_off(c.quest_helper),
        45 => on_off(c.quest_tracker),
        34 => on_off(c.overlapping_names),
        49 => on_off(c.raid_list),
        58 => on_off(c.pet_effects),
        86 => on_off(c.power_bars),
        HEALTH_NUMBERS => on_off(c.health_numbers),
        GROUP_EFFECTS => on_off(c.group_effects),
        // Off in the game's word, as an on/off row's
        NPC_DEBUFFS if c.npc_debuffs == crate::settings::DebuffIcons::Off => on_off(false),
        NPC_DEBUFFS => wide(c.npc_debuffs.name()),
        88 => on_off(c.raid_mercs),
        83 => on_off(c.buff_window),
        BUFF_TIMERS => on_off(c.buff_timers),
        BLOOD_COUNT => on_off(c.blood_count),
        STAT_WINDOW => on_off(c.stat_window),
        STAT_MAXES => on_off(c.stat_maxes),
        ITEM_ICONS => wide(if c.item_icons { "Item" } else { "Slot" }),
        BAR_COUNTS => on_off(c.bar_counts),
        ITEM_QUICKBARS if crate::settings::qol::off(crate::settings::qol::SPELL_BARS) => on_off(false),
        ITEM_QUICKBARS => wide(if c.second_item_bar { "2" } else { "1" }),
        INVENTORY_STYLE => wide(if crate::settings::inventory_bags() { "Bags" } else { "Retail List" }),
        BAG_SORT => wide(c.bag_sort.name()),
        COMPARE_GEAR if crate::settings::qol::off(crate::settings::qol::LOCKED) => on_off(false),
        COMPARE_GEAR => wide(c.compare_gear.name()),
        SPELL_COOLDOWNS => on_off(c.spell_cooldowns),
        MOUSEOVER_CAST => wide(c.mouseover_cast.name()),
        HUD_PROFILE => wide(&crate::hudlayout::picked().unwrap_or_else(|| "None saved".to_string())),
        HUD_SAVE => wide(&crate::hudlayout::save_target().unwrap_or_else(|| "New Layout".to_string())),
        85 => on_off(c.head_marks),
        TARGET_LEVEL => on_off(c.target_level),
        TARGET_OF_TARGET => on_off(c.target_of_target_bar),
        OWN_PLATE => on_off(c.own_plate),
        MERC_NAMES => wide(c.merc_names.name()),
        MERC_OTHERS => wide(shown_hidden(c.merc_others)),
        MERC_GROUP => wide(shown_hidden(c.merc_group)),
        MERC_RAID => wide(shown_hidden(c.merc_raid)),
        MERC_NUMBERS => on_off(c.merc_numbers),
        COACH_TALK => on_off(c.coach_talk),
        STRAFE_SPEED => wide(if c.strafe_match { "Match Forward" } else { "Retail" }),
        STICK_DEAD_ZONE_ROW => wide(&match c.stick_dead_zone {
            0 => "Default".to_string(),
            p => format!("{p}%"),
        }),
        MASTER_VOLUME => wide(&format!("{}%", c.master_volume.min(100))),
        FOLIAGE_DENSITY => wide(match c.foliage_density {
            2 => "2x",
            3 => "3x",
            _ => "Retail",
        }),
        FOLIAGE_REACTS => on_off(c.foliage_reacts),
        FOLIAGE_DISTANCE => wide(foliage_distance_name(crate::settings::foliage_distance_drawn(&c))),
        FACTION_TRACK => on_off(c.faction_track),
        FACTION_TRACK_STYLE => wide(c.faction_track_style.name()),
        300..=306 => wide(crate::numcolor::name(c.minimap_colors[crate::minimapcolor::row_of_item(item)?])),
        crate::minimapcolor::SPELLS_SHOWN_ITEM => wide(if c.minimap_spells_mine { "My Class" } else { "All" }),
        84 => on_off(c.loading_tips),
        POINT_POPUPS => on_off(c.point_popups),
        50 => on_off(c.texture_packs),
        51 => on_off(c.dump_textures),
        PACK_MEMORY => wide(&pack_memory_text(c.pack_memory)),
        PACK_PRECACHE => on_off(c.pack_precache),
        PACK_COMPRESS => wide(["Auto", "Off", "On"][c.pack_compress.min(2) as usize]),
        PACK_REBUILD => wide("Rebuild"),
        55 => wide("Open"),
        35 => on_off(c.mipmaps),
        46 => on_off(c.shadows),
        FEET_ON_SLOPES => on_off(c.feet_on_slopes),
        WERE_FORM_ARMOR => on_off(c.were_form_armor),
        FOOTPRINTS => on_off(c.footprints),
        IMPROVED_WATER => on_off(c.improved_water),
        CHARACTER_REFLECTIONS => on_off(c.character_reflections),
        IMPROVED_SKY => on_off(c.improved_sky),
        // a Graphics Preset row: Current while the rows are its preset's
        item if preset_of_row(item).is_some() => wide(if crate::presets::Preset::of(&c) == preset_of_row(item) { "Current" } else { "Apply" }),
        WORLD_DISTANCE => wide(world_distance_name(crate::settings::world_distance_drawn(&c))),
        47 => wide(if c.ps2_fog { "PS2" } else { "Exact" }),
        53 => on_off(c.sun_shadows),
        56 => on_off(c.light_shadows),
        RAY_TRACING => on_off(c.ray_tracing),
        TRACED_REFLECTIONS => on_off(c.traced_reflections),
        VR_HEADSET => on_off(c.vr_headset),
        VR_RING => on_off(c.vr_ring),
        VR_LOCK => on_off(c.vr_lock),
        VR_VOICE => on_off(c.vr_voice),
        VR_FILL => on_off(c.vr_fill),
        VR_HAND => wide(match c.vr_hand {
            crate::vr::hands::Main::Right => "Right Hand",
            crate::vr::hands::Main::Left => "Left Hand",
            crate::vr::hands::Main::Off => "Off",
        }),
        VR_TURN => wide(if c.vr_turn_game { "As in the Game" } else { "Right Is Right" }),
        SNAP_TURN => wide(&match c.snap_turn {
            0 => "Smooth".to_string(),
            d => format!("{d} Degrees"),
        }),
        TRACED_LIGHT => wide(match c.traced_light {
            // (the light's, not the colour of that name)
            1 => return Some(wide(&lang::meaning("Sky", "light"))),
            2 => "Bounce",
            _ => "Off",
        }),
        DARK_PLACES => wide(if c.dark_places == 1 { "Torches Only" } else { "Painted Fill" }),
        54 => on_off(c.ambient_occlusion),
        TEXTURE_FILTERING if c.texture_filtering > 1 => wide(&format!("{}x", c.texture_filtering)),
        TEXTURE_FILTERING => on_off(false),
        EDGE_SMOOTHING => on_off(c.edge_smoothing),
        GLOW if c.glow != render::finish::GlowLook::Off => wide(glow_name(c.glow)),
        GLOW => on_off(false),
        HDR_LIGHTING => on_off(c.hdr_lighting),
        TERRAIN_BLENDING => on_off(c.terrain_blending),
        PROCEDURAL_GRASS => on_off(c.procedural_grass),
        WET_SURFACES => on_off(c.wet_surfaces),
        UNDERWATER_LIFE => wide(match c.underwater_life {
            1 => "Light",
            2 => "Full",
            _ => "Off",
        }),
        ADVANCED_WEATHER => wide(match c.advanced_weather {
            1 => "On",
            2 => "Ultra",
            _ => "Off",
        }),
        MATERIAL_DETAIL => on_off(c.material_detail),
        63 => wide(if c.ps2_particles { "PS2" } else { "Exact" }),
        64..=69 | 80 | 81 | crate::numcolor::TAKEN_ITEM => wide(crate::numcolor::name(c.number_colors[crate::numcolor::row_of_item(item)?])),
        70 => on_off(c.dps_meter),
        71 => wide(c.dps_view.name()),
        DPS_COLUMNS => wide(c.dps_columns.name()),
        DPS_SORT => wide(c.dps_sort.fit(c.dps_columns).name()),
        DPS_HIDE_MERCS => on_off(c.dps_hide_mercenary),
        DPS_MERC_ROWS => on_off(c.dps_merc_rows),
        DPS_LINES => wide(&crate::dpsmeter::lines_name(c.dps_lines)),
        72 => wide("Reset"),
        76 => on_off(crate::hudlayout::unlocked()),
        MOVE_TOUCH => on_off(crate::touch::editing()),
        RESET_TOUCH => wide("Reset"),
        TOUCH_LAYOUT => wide(if c.touch_low_start { "Bottom" } else { "Classic" }),
        77 => wide("Reset"),
        73 => on_off(c.item_links),
        89 => on_off(c.chat_always),
        CHAT_FADE_DELAY => if c.chat_fade_seconds == 0 { wide("Off") } else { wide(&format!("{} s", c.chat_fade_seconds)) },
        CHAT_WAKE_ON_MESSAGE => wide(if !c.chat_wake_on_message { "Off" } else if c.chat_wake_any_tab { "Any Tab" } else { "Active Tab" }),
        INLINE_CHAT => on_off(c.inline_chat),
        PETS_PASS => on_off(c.pets_pass),
        PLAYERS_PASS => on_off(c.players_pass),
        SHARED_SHORTCUTS => on_off(c.shared_shortcuts),
        AUTO_SAVE => on_off(c.auto_save),
        item if chat_tab_kind(item).is_some() => {
            let t = c.chat_tabs[chat_tab_kind(item).unwrap_or(0)] as usize;
            if t == 0 {
                wide("Main")
            } else if t == crate::chat::LFG_CLOSED as usize {
                wide("Closed")
            } else {
                let own = crate::chat::tab_name_text(&c.chat_tab_names[t - 1]);
                wide(&if own.is_empty() { format!("Tab {t}") } else { format!("{t}: {own}") })
            }
        }
        90 => on_off(c.stacked_bars),
        // Spell Bar Layout: Off where the server keeps the game's two bars
        SPELL_BAR_LAYOUT if crate::settings::qol::off(crate::settings::qol::SPELL_BARS) => on_off(false),
        SPELL_BAR_LAYOUT => wide(c.spell_bar_layout.name()),
        UTILITY_LAYOUT if crate::settings::qol::off(crate::settings::qol::SPELL_BARS) => on_off(false),
        UTILITY_LAYOUT => wide(c.utility_layout.name()),
        78 => on_off(c.auto_cast),
        79 => on_off(c.auto_target),
        AUTO_HEAL_GROUP => on_off(c.auto_heal_group),
        AUTO_TARGET_SWAP => on_off(c.auto_target_swap),
        AUTO_TAKE_TURNS => on_off(c.auto_take_turns),
        MUSIC_PLAYER => on_off(crate::jukebox::playing()),
        MUSIC_TRACK => wide(&crate::jukebox::track_name()),
        MUSIC_SHUFFLE => on_off(c.music_shuffle),
        MUSIC_REPEAT => wide(crate::jukebox::repeat_name(c.music_repeat)),
        WEAPON_SWAP_BACK => on_off(c.weapon_swap_back),
        AUTO_WEAPON_SWAP => on_off(c.auto_weapon_swap),
        AUTO_LOOT => on_off(c.auto_loot),
        ATTACK_ABILITIES => on_off(c.attack_abilities),
        R2_CHANNELS => on_off(c.r2_channels),
        HOLD_SCROLL => on_off(c.hold_scroll),
        SLOT_HIGHLIGHT => wide(crate::numcolor::name(c.slot_highlight)),
        52 => on_off(c.dynamic_lighting),
        PERSONAL_LIGHT => on_off(c.personal_light),
        38 => wide(if c.loading_longer { "Longer" } else { "Instant" }),
        40 => wide(match c.hud {
            render::ui::HudFilter::Nearest => "Nearest",
            render::ui::HudFilter::Sharp => "Sharp",
        }),
        30 => wide(match c.text {
            render::ui::TextFilter::Sharp => "Sharp",
            render::ui::TextFilter::Smooth => "Smooth",
        }),
        32 => wide(c.output.as_ref().map_or(SYSTEM_DEFAULT, |d| d.as_str())),
        33 => wide(if crate::display::full() { "Full Screen" } else { "Window" }),
        _ => return None,
    })
}

/// The colour an Extended row's value is drawn in, none for the windows'
/// own: a Number Colors row's colour (Default none), Slot Highlight's.
fn value_paint(item: i32) -> Option<[f32; 4]> {
    if crate::accessibility::Vision::item(item) {
        return crate::accessibility::current().swatch(item);
    }
    // a Minimap Colors row's too (petition 3092)
    if let Some(row) = crate::minimapcolor::row_of_item(item) {
        return crate::numcolor::swatch(crate::settings::client().minimap_colors[row]);
    }
    if item == SLOT_HIGHLIGHT {
        return crate::numcolor::swatch(crate::settings::client().slot_highlight);
    }
    let row = crate::numcolor::row_of_item(item)?;
    crate::numcolor::swatch(crate::settings::client().number_colors[row])
}

/// Output Device's value for the system's default ("System Default" is too
/// wide for a value's frame; the page's note says the device it is).
const SYSTEM_DEFAULT: &str = "Default";

/// Output Device (item 32) moved a step: round the system's default and the
/// devices the system lists (`names`, the lister's last), the one chosen kept
/// in the round while it is not listed (not connected now), after them.
fn step_output(c: &mut ClientOptions, names: &[String], d: i32) {
    let mut all: Vec<Option<crate::settings::DeviceName>> = vec![None];
    all.extend(names.iter().map(|n| Some(crate::settings::DeviceName::new(n))));
    if let Some(chosen) = c.output.filter(|d| !names.iter().any(|n| d.same(n))) {
        all.push(Some(chosen));
    }
    let at = all.iter().position(|o| *o == c.output).unwrap_or(0);
    c.output = all[(at + if d < 0 { all.len() - 1 } else { 1 }) % all.len()];
}

/// An Extended row's slider, if it is one: where its knob is (0 to 1), and
/// the number shown before it where it has one.
/// The Fx and Music Volume's steps under the game's lowest (0.1; Heirloom
/// petition 3261, "the game's sound is loud even at the lowest setting"):
/// left from 0.1 goes 0.05, 0.02, 0.01, then silence, and right back up the
/// same way; at and over 0.1 a step is the game's 0.1. A volume kept before
/// (any tenth) steps as it did.
const FINE_VOLUMES: [f32; 4] = [0.01, 0.02, 0.05, 0.1];
/// What is snapped to silence turning a volume down: under the finest step.
const FINE_SNAP: F<Ee> = F::new(0.005);

fn volume_step(v: F<Ee>, d: i32) -> F<Ee> {
    let step = F::<Ee>::new(0.1);
    // a hair either side of a step, for a tenth summed in floats
    let near = F::<Ee>::new(0.001);
    let top = F::<Ee>::new(0.1);
    if d < 0 {
        if top + near < v {
            let n = v - step;
            // a tenth summed short of 0.1 is 0.1
            return if n < top - near { top } else { n };
        }
        FINE_VOLUMES.iter().rev().map(|&f| F::<Ee>::new(f)).find(|&f| f + near < v).unwrap_or(F::ZERO)
    } else {
        if top - near <= v {
            let n = v + step;
            return if F::ONE < n { F::ONE } else { n };
        }
        FINE_VOLUMES.iter().map(|&f| F::<Ee>::new(f)).find(|&f| v + near < f).unwrap_or(top)
    }
}

/// What a slider's number counts, after it: percent for a share or a size
/// (jibrish, 2026-12-07: units in the value, not the label), nothing for a
/// count or a distance.
fn slider_unit(item: i32) -> &'static str {
    match item {
        CURSOR_SIZE => " px",
        HUD_SCALE | NAMEPLATE_SCALE | CHAT_WIDTH | CHAT_OPACITY | SPELL_BAR_SIZE | SPELL_BAR_OPACITY | HOTKEY_LABEL | 370..=373 | 36 | 37 | WEATHER | MAX_BRIGHTNESS | SATURATION => "%",
        _ => "",
    }
}

fn slider_at(item: i32) -> Option<(f32, Option<u16>)> {
    let c = crate::settings::client();
    let touch = c.touch_shape(crate::touch::tall_here());
    let at = |v: f32, lo: f32, hi: f32| (v - lo) / (hi - lo);
    Some(match item {
        CURSOR_SIZE => c.pc_cursor.slider(),
        13 => (c.brightness as f32 / BRIGHTNESS_STEPS as f32, None),
        20 => (c.fog as f32 / crate::fog::STEPS as f32, None),
        15 => (at(c.camera_distance as f32, CAMERA_MIN as f32, CAMERA_MAX as f32), None),
        THIRD_PERSON_TURN => (at(c.third_person_turn as f32, TURN_MIN as f32, TURN_MAX as f32), None),
        FIRST_PERSON_TURN => (at(c.first_person_turn as f32, TURN_MIN as f32, TURN_MAX as f32), None),
        23 => (at(c.entity_slots as f32, ENTITY_SLOTS_GAME as f32, ENTITY_SLOTS_MAX as f32), Some(c.entity_slots as u16)),
        24 => (at(c.entity_view as f32, ENTITY_VIEW_GAME as f32, ENTITY_VIEW_MAX as f32), Some(c.entity_view)),
        27 => name_distance_slider(&c),
        59 => (at(touch.stick as f32, TOUCH_SIZE_MIN as f32, TOUCH_SIZE_MAX as f32), Some(touch.stick as u16)),
        60 => (at(touch.buttons as f32, TOUCH_SIZE_MIN as f32, TOUCH_SIZE_MAX as f32), Some(touch.buttons as u16)),
        61 => (at(c.touch_opacity as f32, TOUCH_OPACITY_MIN as f32, TOUCH_OPACITY_MAX as f32), Some(c.touch_opacity as u16)),
        62 => (touch.edge as f32 / TOUCH_EDGE_MAX as f32, Some(touch.edge as u16)),
        57 => (at(c.shadow_distance as f32, SHADOW_DISTANCE_GAME as f32, SHADOW_DISTANCE_MAX as f32), Some(c.shadow_distance)),
        FIELD_OF_VIEW => (at(c.fov as f32, crate::settings::FOV_MIN as f32, crate::settings::FOV_MAX as f32), Some(c.fov as u16)),
        MAX_BRIGHTNESS => (at(c.max_brightness as f32, crate::settings::MAX_BRIGHTNESS_MIN as f32, crate::settings::MAX_BRIGHTNESS_MAX as f32), Some(c.max_brightness as u16)),
        SATURATION => (at(c.saturation as f32, crate::settings::SATURATION_MIN as f32, crate::settings::SATURATION_MAX as f32), Some(c.saturation as u16)),
        SPELL_EFFECTS => (at(c.spell_effects as f32, crate::settings::SPELL_FX_GAME as f32, crate::settings::SPELL_FX_MAX as f32), Some(c.spell_effects as u16)),
        SPELL_BAR_OPACITY => (c.spell_bar_opacity as f32 / 100.0, Some(c.spell_bar_opacity as u16)),
        SPELL_BAR_SIZE => {
            let n = crate::hudlayout::piece_scale_percent(crate::hudlayout::Piece::SpellBars);
            (at(n as f32, 50.0, 200.0), Some(n))
        }
        HUD_SCALE => {
            let v = c.display_ui().hud_scale;
            (at(v as f32, HUD_SCALE_MIN as f32, HUD_SCALE_MAX as f32), Some(v as u16))
        }
        NAMEPLATE_SCALE => {
            let v = c.display_ui().nameplate_scale;
            (at(v as f32, NAMEPLATE_MIN as f32, 200.0), Some(v as u16))
        }
        370..=373 => {
            let v = c.number_sizes[crate::numsize::row_of_item(item)?];
            (at(v as f32, crate::numsize::MIN as f32, crate::numsize::MAX as f32), Some(v as u16))
        }
        CHAT_WIDTH => (at(c.chat_width as f32, 50.0, 125.0), Some(c.chat_width as u16)),
        CHAT_ROWS => (at(c.chat_rows as f32, 3.0, 12.0), Some(c.chat_rows as u16)),
        HOTKEY_LABEL => (at(c.hotkey_label_scale as f32, crate::settings::HOTKEY_LABEL_MIN as f32, 100.0), Some(c.hotkey_label_scale as u16)),
        CHAT_OPACITY => (c.chat_opacity as f32 / 100.0, Some(c.chat_opacity as u16)),
        CHAT_TEXT_SIZE => {
            let v = c.chat_text_size.clamp(crate::settings::CHAT_TEXT_MIN, crate::settings::CHAT_TEXT_MAX);
            (at(v as f32, crate::settings::CHAT_TEXT_MIN as f32, crate::settings::CHAT_TEXT_MAX as f32), Some(v as u16))
        }
        36 => share_slider(c.flora),
        37 => share_slider(c.environment),
        WEATHER => share_slider(c.weather),
        _ => return None,
    })
}

/// Flora's, Environment's and Weather's slider (items 36, 37, `WEATHER`):
/// none at the left, all of it, the game's, at the right, and the percent.
fn share_slider(v: u8) -> (f32, Option<u16>) {
    (v as f32 / crate::settings::SHARE_FULL as f32, Some(v as u16))
}

/// Name Distance (item 27): its slider's knob, the game's 22 at the left
/// and 200 at the right, and the number before it.
fn name_distance_slider(c: &ClientOptions) -> (f32, Option<u16>) {
    ((c.name_distance - NAME_DISTANCE_GAME) as f32 / (NAME_DISTANCE_MAX - NAME_DISTANCE_GAME) as f32, Some(c.name_distance as u16))
}

/// Name Distance (item 27) moved a step: on by tens from the game's 22 to
/// 200 (`settings::step_name_distance`), sound 11, or sound 9 at either end.
fn step_name_distance(c: &mut ClientOptions, d: i32, cues: &mut Vec<i32>) {
    match crate::settings::step_name_distance(c.name_distance, d) {
        Some(v) => {
            c.name_distance = v;
            cues.push(11);
        }
        None => cues.push(9),
    }
}

/// A page's pointer notes (`point`): a menu row below `LABEL`, a row's label
/// at `LABEL` + its row, its value's left half `HIT_ROWS` past that and its
/// right half twice past; a page has fewer rows than `HIT_ROWS` (until
/// 2026-10-23 ten, which the Extended page's eleventh row, Ability Bars,
/// outgrew: its notes read as the first row's).
const HIT_ROWS: i32 = 100;

/// The Interface page's client row, Profanity Filter (`draw_interface`), its
/// item past every Extended one's.
const PROFANITY: i32 = 74;
const PROFANITY_LABEL: &str = "Profanity Filter";
/// Mercenary Numbers' item: the Game page's client row until 2026-12-09, now
/// on Mercenaries > Numbers & DPS Meter. 360, not the next free (sibling
/// lanes take the next ones).
const MERC_NUMBERS: i32 = 360;

/// A Mercenaries > Visibility row's value.
fn shown_hidden(shown: bool) -> &'static str {
    if shown { "Shown" } else { "Hidden" }
}
const LABEL: i32 = HIT_ROWS;

/// WORDS.TXT's entries `ids`, wide.
fn words(vui: &Vui, ids: &[i32]) -> Vec<Vec<u16>> {
    ids.iter().map(|&id| wide(vui.words.get(id, vui.language))).collect()
}

#[cfg(test)]
mod tests {
    /// No two options share a number: two features built side by side each
    /// took 507 (2026-12-27), and one row would have drawn and turned the
    /// other's.
    #[test]
    fn no_two_options_share_a_number() {
        let source = include_str!("options.rs");
        let mut seen = std::collections::HashMap::new();
        for line in source.lines() {
            let line = line.strip_prefix("pub(crate) ").or(line.strip_prefix("pub ")).unwrap_or(line);
            let Some((name, n)) = line.strip_prefix("const ").and_then(|l| l.split_once(": i32 = ")) else { continue };
            let Some(n) = n.split(';').next().and_then(|n| n.parse::<i32>().ok()).filter(|n| (500..600).contains(n)) else { continue };
            assert_eq!(seen.insert(n, name), None, "{n} is {name} too");
        }
        assert!(seen.len() > 3, "the control: the numbers are read: {seen:?}");
    }

    #[test]
    fn walk_through_players_toggles_beside_pets() {
        use crate::pointer::testing::{vui, NullRaster};
        use crate::settings;

        settings::testing::reset(false);
        let c = CATEGORIES.iter().position(|c| c.name == "Movement & Travel").unwrap();
        assert!(category(c).items.windows(2).any(|pair| pair == [PETS_PASS, PLAYERS_PASS]));
        let vui = vui();
        let mut window = WndOptions::default();
        let mut options = GameOptions::default();
        window.open(&vui, &NullRaster, &options);
        window.item = PLAYERS_PASS;
        assert!(window.page_note(c).unwrap().contains("Heroic Raids"));
        assert!(!settings::client().players_pass);
        for (step, on) in [(1, true), (-1, false)] {
            window.change(&mut options, step, &mut Vec::new(), &mut Vec::new());
            assert_eq!(settings::client().players_pass, on);
            assert!(settings::client().pets_pass);
            assert_eq!(value_text(&vui, PLAYERS_PASS), Some(wide(vui.words.get(if on { 551 } else { 552 }, vui.language))));
        }
    }

    #[test]
    fn item_quickbars_option_is_next_to_the_spell_bar_count() {
        use crate::pointer::testing::{vui, NullRaster};
        use crate::settings::{self, testing};

        testing::reset(false);
        let hud = (0..CATEGORIES.len()).find(|&i| CATEGORIES[i].name == "Action Bars").unwrap();
        assert_eq!(&category(hud).items[..2], &[22, ITEM_QUICKBARS]);
        settings::set_ui_mode(true).unwrap();
        assert_eq!(&category(hud).items[..2], &[22, ITEM_QUICKBARS]);
        let vui = vui();
        let mut window = WndOptions::default();
        let mut options = GameOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        window.open(&vui, &NullRaster, &options);
        window.item = ITEM_QUICKBARS;
        assert_eq!(value_text(&vui, ITEM_QUICKBARS), Some(wide("1")));
        window.change(&mut options, 1, &mut cues, &mut ups);
        assert_eq!(value_text(&vui, ITEM_QUICKBARS), Some(wide("2")));
        window.key(&vui, &mut NullRaster, &mut options, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert_eq!(value_text(&vui, ITEM_QUICKBARS), Some(wide("1")));
    }

    #[test]
    fn pc_fade_and_spell_size_are_discoverable_and_use_existing_settings_lifecycle() {
        use crate::pointer::testing::{vui, NullRaster};
        use crate::settings::{self, testing};
        let piece = crate::hudlayout::Piece::SpellBars;
        testing::reset(false);
        crate::hudlayout::testing_reset();
        let hud = (0..CATEGORIES.len()).find(|&i| CATEGORIES[i].name == "Action Bars").unwrap();
        let chat = (0..CATEGORIES.len()).find(|&i| CATEGORIES[i].name == "Chat Window").unwrap();
        assert!(!category(hud).items.contains(&SPELL_BAR_SIZE));
        assert!(!category(chat).items.contains(&CHAT_FADE_DELAY));
        assert!(!category(chat).items.contains(&CHAT_WAKE_ON_MESSAGE));
        settings::set_ui_mode(true).unwrap();
        assert!(category(hud).items.contains(&SPELL_BAR_SIZE));
        assert!(category(chat).items.contains(&CHAT_FADE_DELAY));
        assert!(category(chat).items.contains(&CHAT_WAKE_ON_MESSAGE));
        // Action Bars is a long page: it takes the menu's place, as Chat Tabs does
        assert!(category(hud).items.len() <= MENU_MOST);
        // Chat Window is a long page too
        assert!(category(chat).items.len() <= MENU_MOST);
        let vui = vui();
        let mut options = GameOptions::default();
        let mut window = WndOptions::default();
        let mut cues = Vec::new();
        let mut ups = Vec::new();
        let scale = || crate::hudlayout::piece_scale_percent(piece);
        crate::hudlayout::set_piece_scale_percent(piece, 100);
        window.open(&vui, &NullRaster, &options);
        window.item = SPELL_BAR_SIZE;
        window.change(&mut options, 1, &mut cues, &mut ups);
        assert_eq!(scale(), 105);
        assert_eq!(slider_at(SPELL_BAR_SIZE).unwrap().1, Some(105));
        window.key(&vui, &mut NullRaster, &mut options, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert_eq!(scale(), 100, "Cancel restores an edited size");

        window.open(&vui, &NullRaster, &options);
        crate::hudlayout::set_piece_scale_percent(piece, 150);
        window.key(&vui, &mut NullRaster, &mut options, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert_eq!(scale(), 150, "Cancel does not revert an unrelated layout change");

        window.open(&vui, &NullRaster, &options);
        window.item = SPELL_BAR_SIZE;
        window.change(&mut options, 1, &mut cues, &mut ups);
        assert_eq!(scale(), 155);
        window.save_count = 1;
        window.draw(&vui, &mut NullRaster, &mut options, &mut ups);
        window.open(&vui, &NullRaster, &options);
        window.item = SPELL_BAR_SIZE;
        window.change(&mut options, 1, &mut cues, &mut ups);
        window.key(&vui, &mut NullRaster, &mut options, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert_eq!(scale(), 155, "Save makes the edited layout the next Cancel baseline");

        // Chat Text Size: a step of one each press, the game's 21 to 32 and
        // down to 14, sound 9 past either end, Cancel puts it back, Save keeps it
        window.open(&vui, &NullRaster, &options);
        window.item = CHAT_TEXT_SIZE;
        assert_eq!(settings::client().chat_text_size, settings::CHAT_TEXT_GAME);
        assert_eq!(slider_at(CHAT_TEXT_SIZE).unwrap().1, Some(21));
        for expected in 22..=settings::CHAT_TEXT_MAX {
            window.change(&mut options, 1, &mut cues, &mut ups);
            assert_eq!(settings::client().chat_text_size, expected);
        }
        cues.clear();
        window.change(&mut options, 1, &mut cues, &mut ups);
        assert_eq!((settings::client().chat_text_size, cues.as_slice()), (settings::CHAT_TEXT_MAX, &[9][..]), "the top's end");
        assert_eq!(slider_at(CHAT_TEXT_SIZE).unwrap(), (1.0, Some(32)));
        for expected in (settings::CHAT_TEXT_MIN..settings::CHAT_TEXT_MAX).rev() {
            window.change(&mut options, -1, &mut cues, &mut ups);
            assert_eq!(settings::client().chat_text_size, expected);
        }
        cues.clear();
        window.change(&mut options, -1, &mut cues, &mut ups);
        assert_eq!((settings::client().chat_text_size, cues.as_slice()), (settings::CHAT_TEXT_MIN, &[9][..]), "the bottom's end");
        window.key(&vui, &mut NullRaster, &mut options, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert_eq!(settings::client().chat_text_size, settings::CHAT_TEXT_GAME, "Cancel restores the text size");
        window.open(&vui, &NullRaster, &options);
        window.item = CHAT_TEXT_SIZE;
        window.change(&mut options, 1, &mut cues, &mut ups);
        window.change(&mut options, 1, &mut cues, &mut ups);
        window.save_count = 1;
        window.draw(&vui, &mut NullRaster, &mut options, &mut ups);
        let saved = String::from_utf8(testing::kept("client.opt").expect("Save Changes wrote client options")).unwrap();
        assert!(saved.contains("chat_text_size=23
"), "text size persisted: {saved}");
        assert_eq!(settings::chat_text_scale(), 23.0 / 21.0);

        window.open(&vui, &NullRaster, &options);
        window.item = CHAT_FADE_DELAY;
        assert_eq!(String::from_utf16_lossy(&value_text(&vui, CHAT_FADE_DELAY).unwrap()), "Off");
        for expected in 1..=120 {
            window.change(&mut options, 1, &mut cues, &mut ups);
            assert_eq!(settings::client().chat_fade_seconds, expected);
        }
        assert_eq!(String::from_utf16_lossy(&value_text(&vui, CHAT_FADE_DELAY).unwrap()), "120 s");
        window.key(&vui, &mut NullRaster, &mut options, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert_eq!(settings::client().chat_fade_seconds, 0, "Cancel restores fade delay");

        window.open(&vui, &NullRaster, &options);
        window.item = CHAT_FADE_DELAY;
        for _ in 0..10 { window.change(&mut options, 1, &mut cues, &mut ups); }
        window.item = CHAT_WAKE_ON_MESSAGE;
        window.change(&mut options, 1, &mut cues, &mut ups);
        assert!(settings::client().chat_wake_on_message);
        window.save_count = 1;
        window.draw(&vui, &mut NullRaster, &mut options, &mut ups);
        let saved = String::from_utf8(testing::kept("client.opt").expect("Save Changes wrote client options")).unwrap();
        assert!(saved.contains("chat_fade_seconds=10\n"), "fade delay persisted: {saved}");
        assert!(saved.contains("chat_wake_on_message=on\n"), "wake choice persisted: {saved}");

        window.open(&vui, &NullRaster, &options);
        window.item = SPELL_BAR_SIZE;
        window.change(&mut options, 1, &mut cues, &mut ups);
        assert_eq!(scale(), 160);
        window.choose_ui(true, &mut cues);
        assert!(window.spell_bar_scale_edited, "reselecting the same mode is not a profile switch");
        window.choose_ui(false, &mut cues);
        assert!(!window.spell_bar_scale_edited);
        let controller_scale = scale();
        window.key(&vui, &mut NullRaster, &mut options, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert_eq!(scale(), controller_scale, "Cancel cannot alter the controller layout");
        settings::set_ui_mode(true).unwrap();
        assert_eq!(scale(), 160, "switching profile accepts the outgoing PC layout");
        assert_eq!(settings::client().chat_fade_seconds, 10, "the PC chat delay is restored with its profile");
        assert!(settings::client().chat_wake_on_message, "the PC wake choice is restored with its profile");
        testing::reset(false);
        crate::hudlayout::testing_reset();
    }
    use super::*;

    #[test]
    fn first_row_switches_profiles_by_pad_keyboard_and_pointer() {
        use crate::pointer::{key, testing::{NullRaster, vui}};
        use crate::settings;
        settings::testing::reset(false);
        let mut w = WndOptions::default();
        let (vui, mut r, mut o) = (vui(), NullRaster, GameOptions::default());
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        assert_eq!((w.sel, w.page, settings::pc_mode()), (0, -1, false), "opens on Game, as the game's menu: X there never switches the mode");
        w.key(&vui, &mut r, &mut o, key::UP, 0, &mut cues, &mut ups);
        assert_eq!(w.sel, MODE_ROW, "the mode row is above Game");
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        assert!(settings::pc_mode());
        w.key(&vui, &mut r, &mut o, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert!(settings::pc_mode(), "leaving the menu keeps the explicit choice");
        w.open(&vui, &r, &o);
        w.draw(&vui, &mut r, &o, &mut ups);
        let button = rows_rect(&w.window, &vui, &r, 162, 0, 124, 1);
        let y = (button[1] + 4) as f32;
        let left = w.window.top_left()[0];
        assert_eq!(w.point([(left + 159) as f32, y]), [key::LEFT], "right edge of PC");
        assert!(w.point([(left + 161) as f32, y]).is_empty(), "gap between buttons");
        let click = w.point([(left + 163) as f32, y]);
        assert_eq!(click, [key::RIGHT]);
        w.key(&vui, &mut r, &mut o, click[0], 0, &mut cues, &mut ups);
        assert!(!settings::pc_mode());
        let chat = CATEGORIES.iter().position(|c| c.name == "Chat Window").unwrap();
        assert_eq!(category(chat).items, CHAT_WINDOW_PAD, "the Controller's: no PC chat sizes");
        w.key(&vui, &mut r, &mut o, 17, 0, &mut cues, &mut ups);
        assert_eq!(category(chat).items, CHAT_WINDOW_PC, "the PC's");
        w.key(&vui, &mut r, &mut o, 13, 0, &mut cues, &mut ups);
        assert!(!settings::pc_mode());
    }

    /// The four held settings change only when saved; the live ones at
    /// Auto Attack is on from the start (the user's choice); everything else
    /// is CLIENT's SetDefaults.
    #[test]
    fn auto_attack_on_by_default() {
        let o = GameOptions::default();
        assert_eq!(o.auto_attack, 1);
        assert_eq!((o.stereo, o.follow, o.vibration, o.no_loot), (1, 0, 1, 0));
    }

    /// The Sound page previews the Battle Music choice until the page is
    /// left; the window opened again over a preview still playing (petition
    /// 2129: closed under it) ends it at its first draw, where `open` used to
    /// forget it with the track playing. The control: on the page, drawn
    /// again, nothing more is asked.
    #[test]
    fn opening_the_window_ends_a_preview_left_playing() {
        use crate::pointer::key;
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions { battle: 3, ..Default::default() };
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 2;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        assert_eq!(w.page, 2, "the Sound page");
        ups.clear();
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!(ups, vec![OptionsUp::Preview(3)]);
        ups.clear();
        w.draw(&vui, &mut r, &o, &mut ups);
        assert!(ups.is_empty(), "the control: still on the page, nothing more: {ups:?}");
        // closed under it (a teleport's mode 0), then opened again
        w.open(&vui, &r, &o);
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!(ups, vec![OptionsUp::PreviewEnd], "ended, not forgotten");
        assert!(!w.take_preview());
    }

    /// Game's page is the game's three rows, on a server with mercenaries too
    /// (Mercenary Numbers, its fourth until 2026-12-09, is on Extended >
    /// Mercenaries): down stops at Damage Numbers, whose right turns it off
    /// and leaves Mercenary Numbers alone.
    #[test]
    fn the_game_page_is_the_games_three_rows_with_mercs_too() {
        use crate::pointer::key;
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let mut ups = Vec::new();
        let mut press = |w: &mut WndOptions, o: &mut GameOptions, k: i32| {
            w.key(&vui, &mut NullRaster, o, k, 0, &mut Vec::new(), &mut ups);
            w.draw(&vui, &mut NullRaster, o, &mut ups);
        };
        for mercs in [false, true] {
            set_mercs_here(mercs);
            w.open(&vui, &NullRaster, &o);
            press(&mut w, &mut o, key::CROSS);
            for _ in 0..4 {
                press(&mut w, &mut o, key::DOWN);
            }
            assert_eq!((w.page, w.row, w.item, w.window2.rows), (0, 2, 7, 6), "Damage Numbers the last, mercs={mercs}");
            press(&mut w, &mut o, key::RIGHT);
            assert_eq!(o.no_damage, 1, "Damage Numbers off");
            assert!(crate::settings::merc_numbers(), "the control: Mercenary Numbers is not it");
            press(&mut w, &mut o, key::TRIANGLE);
            press(&mut w, &mut o, key::TRIANGLE);
            assert_eq!(o.no_damage, 0, "put back");
        }
        set_mercs_here(false);
        crate::settings::testing::reset(false);
    }

    /// Extended's Mercenaries folder (jibrish, 2026-12-09): listed only where
    /// the server has mercenaries, after Gameplay; its two pages hold every
    /// merc row, and none is left where it was (Name Plates, Group & Raid,
    /// Number Colors, DPS Meter, the game's Game page). Others', Group and
    /// Raid Mercs go Shown, Hidden and back, kept by Save Changes, put back by
    /// Triangle; Mercenary Numbers turns there as it did on Game's page.
    #[test]
    fn the_mercenaries_folder_holds_every_merc_row() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{self, testing};
        testing::reset(false);
        set_mercs_here(false);
        assert!(!top_folders().contains(&"Mercenaries"), "no mercs here: no Mercenaries");
        assert_eq!(path_of(MERC_NAMES).as_deref(), Some("Extended > Mercenaries > Visibility"), "a row's place is named even unlisted");
        set_mercs_here(true);
        let tops = top_folders();
        let at = tops.iter().position(|&f| f == "Mercenaries").expect("listed with mercs");
        assert_eq!(tops.get(at - 1), Some(&"Gameplay"), "after Gameplay: {tops:?}");
        let names: Vec<_> = entries(F_MERCS).iter().map(|e| e.name()).collect();
        assert_eq!(names, ["Visibility", "Numbers & DPS Meter"]);
        let page = |name: &str| category(CATEGORIES.iter().position(|c| c.name == name).unwrap()).items.to_vec();
        assert_eq!(page("Visibility"), [MERC_OTHERS, MERC_GROUP, MERC_RAID, MERC_NAMES, 88]);
        assert_eq!(page("Numbers & DPS Meter"), [MERC_NUMBERS, 80, 81, DPS_HIDE_MERCS, DPS_MERC_ROWS]);
        for (name, gone) in [("Name Plates", MERC_NAMES), ("Group & Raid", 88), ("Number Colors", 80), ("Number Colors", 81), ("DPS Meter", DPS_HIDE_MERCS), ("DPS Meter", DPS_MERC_ROWS)] {
            assert!(!page(name).contains(&gone), "{gone} left on {name}");
        }
        assert_eq!(label_of(MERC_OTHERS), "Others' Mercs");
        assert_eq!((label_of(MERC_GROUP), label_of(MERC_RAID), label_of(MERC_NUMBERS)), ("Group Mercs", "Raid Mercs", "Mercenary Numbers"));
        // the rows by the keys
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.draw(&vui, &mut r, &o, &mut ups);
        for k in [key::DOWN, key::DOWN, key::DOWN, key::CROSS] {
            w.key(&vui, &mut r, &mut o, k, 0, &mut cues, &mut ups);
            w.draw(&vui, &mut r, &o, &mut ups);
        }
        go(&mut w, &vui, &mut o, "Visibility");
        assert_eq!((w.item, value_text(&vui, MERC_OTHERS)), (MERC_OTHERS, Some(wide("Hidden"))), "others' hidden by default, as the server has them");
        assert_eq!(settings::mercs_shown(), (false, true, true), "the group's and the raid's shown");
        assert!(w.page_note(w.cat.unwrap()).is_some_and(|n| n.contains("Not in your group")), "the row's note");
        let mut press = |w: &mut WndOptions, o: &mut GameOptions, k: i32| {
            w.key(&vui, &mut NullRaster, o, k, 0, &mut cues, &mut ups);
            w.draw(&vui, &mut NullRaster, o, &mut ups);
        };
        press(&mut w, &mut o, key::RIGHT);
        assert_eq!((settings::mercs_shown(), value_text(&vui, MERC_OTHERS)), ((true, true, true), Some(wide("Shown"))), "others' shown");
        press(&mut w, &mut o, key::DOWN);
        press(&mut w, &mut o, key::LEFT);
        assert_eq!((w.item, settings::mercs_shown()), (MERC_GROUP, (true, false, true)), "the group's");
        press(&mut w, &mut o, key::DOWN);
        press(&mut w, &mut o, key::RIGHT);
        assert_eq!((w.item, settings::mercs_shown()), (MERC_RAID, (true, false, false)), "the raid's");
        press(&mut w, &mut o, key::RIGHT);
        assert_eq!(settings::mercs_shown(), (true, false, true), "two values: back");
        press(&mut w, &mut o, key::RIGHT);
        // kept as `settings` writes them: those not their default only
        let text = settings::client().to_text();
        assert!(["merc_others=shown", "merc_group=hidden", "merc_raid=hidden"].iter().all(|l| text.lines().any(|t| t == *l)), "{text}");
        let back = settings::ClientOptions::from_text(&text);
        assert_eq!((back.merc_others, back.merc_group, back.merc_raid), (true, false, false), "read back");
        assert!(!settings::ClientOptions::default().to_text().contains("merc_"), "nothing written while every row is its default");
        // Mercenary Numbers, on the next page
        for k in path_to(&w, MERC_NUMBERS) {
            press(&mut w, &mut o, k);
        }
        assert_eq!((w.item, value_text(&vui, MERC_NUMBERS)), (MERC_NUMBERS, Some(wide(vui.words.get(551, vui.language)))), "On by default");
        press(&mut w, &mut o, key::RIGHT);
        assert!(!settings::merc_numbers(), "off");
        // Triangle back to the options menu, and there: every row as it was
        while w.page != -1 {
            press(&mut w, &mut o, key::TRIANGLE);
        }
        press(&mut w, &mut o, key::TRIANGLE);
        assert_eq!((settings::mercs_shown(), settings::merc_numbers()), ((false, true, true), true), "put back");
        // each row's note fits beside Back (the real window cut a longer one
        // short with "...")
        for item in page("Visibility").into_iter().chain(page("Numbers & DPS Meter")) {
            w.item = item;
            let c = CATEGORIES.iter().position(|c| c.items.contains(&item)).unwrap();
            if let Some(n) = w.page_note(c) {
                assert!(n.chars().count() <= 30, "{n}: wider than the page has room for");
            }
        }
        set_mercs_here(false);
        testing::reset(false);
    }

    /// The Interface page's last row is the client's Profanity Filter (petition
    /// 1490): down to it past the game's five, right steps it High -> Off ->
    /// Medium in the client's settings (what Play tells the server; petition
    /// 1625's tiers), left back, Triangle on the menu puts it back to High. The
    /// control: the row above it (Vibration) leaves it alone.
    #[test]
    fn the_interface_page_turns_the_profanity_filter() {
        use crate::pointer::key;
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 1;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        assert_eq!(w.page, 1);
        for _ in 0..4 {
            w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        }
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!(w.item, 11, "Vibration");
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        use crate::settings::Profanity;
        assert_eq!(crate::settings::profanity_filter(), Profanity::High, "the control: Vibration is not it");
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!((w.row, w.item), (5, PROFANITY), "the last row, and no row past it");
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert_eq!(crate::settings::profanity_filter(), Profanity::Off, "turned off");
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert_eq!(crate::settings::profanity_filter(), Profanity::Medium, "Medium");
        w.key(&vui, &mut r, &mut o, key::LEFT, 0, &mut cues, &mut ups);
        w.key(&vui, &mut r, &mut o, key::LEFT, 0, &mut cues, &mut ups);
        assert_eq!(crate::settings::profanity_filter(), Profanity::High, "left back round to High");
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        // Triangle to the menu, Triangle there: every setting as it was
        w.key(&vui, &mut r, &mut o, key::TRIANGLE, 0, &mut cues, &mut ups);
        w.key(&vui, &mut r, &mut o, key::TRIANGLE, 0, &mut cues, &mut ups);
        assert_eq!(crate::settings::profanity_filter(), Profanity::High, "put back to High");
        crate::settings::testing::reset(false);
    }

    /// once; Triangle on the menu puts the live ones back.
    #[test]
    fn held_settings_wait_for_save() {
        let mut w = WndOptions::default();
        let mut o = GameOptions { auto_attack: 0, ..GameOptions::default() };
        w.saved = o;
        w.edit = [1, 1, 0, 1];
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.item = 10; // Auto Attack
        w.change(&mut o, 1, &mut cues, &mut ups);
        assert_eq!((w.edit[2], o.auto_attack), (1, 0), "held until Save");
        w.item = 0; // 3rd Person Camera: live
        w.change(&mut o, 1, &mut cues, &mut ups);
        assert_eq!(o.follow, 1);
        w.item = 2; // Battle Music wraps both ways over ten
        w.change(&mut o, 1, &mut cues, &mut ups);
        assert_eq!(o.battle, 0);
        w.change(&mut o, -1, &mut cues, &mut ups);
        assert_eq!(o.battle, 9);
        assert_eq!(cues, vec![11, 11, 11, 11]);
        // Yes on the save box commits the held four
        w.message.visible = true;
        w.message.prompt = 2;
        w.message.sel = 0;
        // (no Vui needed for the message's keys)
        let sel = w.message.key(134, 0, &mut cues);
        assert_eq!(sel, Some(0));
        // as WndOptions::key does on Yes
        o.auto_attack = w.edit[2];
        assert_eq!(o.auto_attack, 1);
        // Triangle on the menu: back() closes
        w.page = 1;
        assert!(!w.back(&mut cues), "a page goes back to the menu first");
        assert!(w.back(&mut cues));
    }

    /// A volume stops at its ends with sound 9; nine steps down from 1 reach
    /// the game's lowest, 0.1, and four finer ones (0.05, 0.02, 0.01:
    /// Heirloom petition 3261) silence, exactly 0; up again the same way.
    #[test]
    fn volumes_stop_at_their_ends() {
        let mut w = WndOptions { item: 3, ..Default::default() };
        let mut o = GameOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.change(&mut o, 1, &mut cues, &mut ups);
        assert_eq!(cues, vec![9], "already at 1");
        for _ in 0..9 {
            w.change(&mut o, -1, &mut cues, &mut ups);
        }
        assert!((o.fx_volume.0 - 0.1).abs() < 0.001, "the game's lowest: {}", o.fx_volume.0);
        let mut fine = Vec::new();
        for _ in 0..4 {
            w.change(&mut o, -1, &mut cues, &mut ups);
            fine.push(o.fx_volume.0);
        }
        assert_eq!(fine, vec![0.05, 0.02, 0.01, 0.0], "the finer steps under it");
        assert_eq!(o.fx_volume, F::ZERO);
        assert_eq!(cues.len(), 14);
        assert!(cues[1..].iter().all(|&c| c == 11));
        assert_eq!(ups.last(), Some(&OptionsUp::Volume(0, F::ZERO)));
        w.change(&mut o, -1, &mut cues, &mut ups);
        assert_eq!(cues.last(), Some(&9));
        assert_ne!(o.music_volume, F::ZERO, "the other volume is untouched");
        let mut up = Vec::new();
        for _ in 0..5 {
            w.change(&mut o, 1, &mut cues, &mut ups);
            up.push(o.fx_volume.0);
        }
        assert_eq!(up[..4], [0.01, 0.02, 0.05, 0.1], "back up the same steps");
        assert!((up[4] - 0.2).abs() < 0.001, "then the game's tenths: {}", up[4]);
    }

    /// The steps on their own: a tenth kept by an older build (summed in
    /// floats, a hair off) steps by tenths down to 0.1 and then finely; a
    /// value between the fine steps goes to the next one its way. The
    /// control: over 0.1 a step is the game's 0.1.
    #[test]
    fn volume_steps_under_the_games_lowest() {
        let f = |v: f32| F::<Ee>::new(v);
        assert!((volume_step(f(0.3), -1).0 - 0.2).abs() < 0.001, "the control: a tenth");
        assert!((volume_step(f(0.199_999_99), -1).0 - 0.1).abs() < 0.001);
        assert_eq!(volume_step(f(0.100_000_01), -1).0, 0.05, "0.1 kept a hair over");
        assert_eq!(volume_step(f(0.099_999_99), -1).0, 0.05, "and a hair under");
        assert_eq!(volume_step(f(0.03), -1).0, 0.02);
        assert_eq!(volume_step(f(0.03), 1).0, 0.05);
        assert_eq!(volume_step(f(0.0), 1).0, 0.01);
        assert_eq!(volume_step(f(0.01), -1).0, 0.0);
        assert_eq!(volume_step(f(0.95), 1), F::ONE, "no further than 1");
    }

    /// Language: a page of its own under System, its value the language's own
    /// name, the change the next start's, as its note says in the room there
    /// is. Every language is there with no file of any on the device
    /// (`langpack` fetches one that is picked; a unit test asks for nothing).
    #[test]
    fn language_under_system() {
        use crate::pointer::testing::vui;
        use crate::settings::{self, ClientOptions};
        settings::testing::reset(false);
        assert_eq!(path_of(LANGUAGE).as_deref(), Some("Extended > System > Language"));
        assert_eq!(value_text(&vui(), LANGUAGE), Some(wide("English")));
        let c = CATEGORIES.iter().position(|c| c.items.contains(&LANGUAGE)).unwrap();
        let mut w = WndOptions { page: 3, cat: Some(c), item: LANGUAGE, ..Default::default() };
        assert!(w.page_note(c).is_some_and(|n| n.chars().count() <= 30));
        let mut cues = Vec::new();
        w.change(&mut GameOptions::default(), 1, &mut cues, &mut Vec::new());
        assert_eq!((settings::language(), cues.contains(&9)), ("es", false));
        let mut round = vec!["en", "es"];
        while settings::language() != "en" {
            w.change(&mut GameOptions::default(), 1, &mut cues, &mut Vec::new());
            round.push(settings::language());
            assert!(w.page_note(c).is_some_and(|n| n.chars().count() <= 30));
        }
        assert_eq!(round, ["en", "es", "pt-BR", "fr", "de", "ru", "ja", "ko", "zh-CN", "pl", "tr", "en"]);
        assert!(!lang::on(), "nothing changes until the next start");
        settings::set_client(ClientOptions { language: "de", ..settings::client() });
        assert_eq!(value_text(&vui(), LANGUAGE), Some(wide("Deutsch")));
        assert!(settings::language_auto() && value_text(&vui(), LANGUAGE_AUTO).is_some());
        w.row = 1;
        w.change(&mut GameOptions::default(), 1, &mut cues, &mut Vec::new());
        assert_eq!((settings::language_auto(), settings::language()), (false, "de"));
        w.change(&mut GameOptions::default(), 1, &mut cues, &mut Vec::new());
        assert!(settings::language_auto(), "and back: two values");
        settings::testing::reset(false);
    }

    /// Show FPS (jibrish, 2026-12-08: "make sure the option to turn on show
    /// fps or not is under options > extended > system", then "add it to the
    /// other clients as well"): on System > Performance in every client, and
    /// on no Graphics page.
    #[test]
    fn show_fps_under_system() {
        crate::settings::testing::reset(false);
        let shown = |item: i32| (0..CATEGORIES.len()).any(|c| page_shown(c) && category(c).items.contains(&item));
        let perf = CATEGORIES.iter().position(|c| c.name == "Performance").expect("System's Performance page");
        assert_eq!(CATEGORIES[perf].folder, F_SYSTEM, "Performance is System's");
        assert!(CATEGORIES.iter().filter(|c| c.folder[0] == F_GRAPHICS[0]).all(|c| !c.items.contains(&SHOW_FPS)), "on no Graphics page");
        assert_eq!(path_of(SHOW_FPS).as_deref(), Some("Extended > System > Performance"));
        assert!(shown(SHOW_FPS) && page_shown(perf), "listed in a page");
        crate::settings::testing::reset(false);
    }

    /// Where the lighting rows still being built go (jibrish, 2026-12-07:
    /// "make sure the new lighting settings we are working on right now go
    /// into the right places, such as glow"): Glow right after HDR Lighting on
    /// Lighting & Shadows, and any row named for glow, HDR, bloom or a halo
    /// there with them; ray tracing's rows (client pull request 92: Ray
    /// Tracing, Traced Light, Traced Reflections) on a page of their own,
    /// "Ray Tracing", after Lighting & Shadows, Ray Tracing first. A branch's
    /// row put anywhere else fails here once it merges.
    #[test]
    fn lighting_rows_in_their_places() {
        let page = |item: i32| CATEGORIES.iter().find(|c| c.items.contains(&item)).map(|c| c.name);
        let lit = CATEGORIES.iter().find(|c| c.name == "Lighting & Shadows").unwrap();
        let at = |item: i32| lit.items.iter().position(|&i| i == item);
        assert_eq!(at(GLOW), at(HDR_LIGHTING).map(|k| k + 1), "Glow right after HDR Lighting");
        assert_eq!(lit.items[0], 52, "Dynamic Lighting first, what it carries under it");
        for &(item, label) in EXTENDED_ITEMS {
            let l = label.to_ascii_lowercase();
            if ["glow", "hdr", "bloom", "halo"].iter().any(|w| l.contains(w)) {
                assert_eq!(page(item), Some("Lighting & Shadows"), "{label}: with Glow and HDR Lighting");
            }
            if l.starts_with("ray tracing") || l.starts_with("traced ") {
                assert_eq!(page(item), Some("Ray Tracing"), "{label}: on Ray Tracing's page");
            }
        }
        if let Some(rt) = CATEGORIES.iter().position(|c| c.name == "Ray Tracing") {
            assert_eq!((CATEGORIES[rt - 1].name, CATEGORIES[rt].folder), ("Lighting & Shadows", F_GRAPHICS), "Ray Tracing after Lighting & Shadows");
            assert_eq!(label_of(CATEGORIES[rt].items[0]), "Ray Tracing", "its switch first, what needs it under it");
        }
    }

    /// The game's Sound page (2026-12-07: all the sound in one place): its
    /// four rows, then the client's (`SOUND_ROWS`: Master Volume, natively
    /// Playback Device, Sound in Background), its window a row taller for
    /// each; down walks them all and stops at the last with sound 9; Sound in
    /// Background turns over there; Triangle on the menu puts it back.
    #[test]
    fn the_sound_page_has_the_clients_sound_rows() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        let mut press = |w: &mut WndOptions, o: &mut GameOptions, k: i32, cues: &mut Vec<i32>| {
            w.key(&vui, &mut r, o, k, 0, cues, &mut ups);
            w.draw(&vui, &mut NullRaster, o, &mut ups);
        };
        w.open(&vui, &NullRaster, &o);
        w.draw(&vui, &mut NullRaster, &o, &mut Vec::new());
        for k in [key::DOWN, key::DOWN, key::CROSS] {
            press(&mut w, &mut o, k, &mut cues);
        }
        assert_eq!((w.page, w.row, w.item, w.window2.rows), (2, 0, 2, 7 + SOUND_ROWS.len() as i32), "Sound, on Battle Music");
        let mut seen = vec![w.item];
        for _ in 0..3 + SOUND_ROWS.len() {
            press(&mut w, &mut o, key::DOWN, &mut cues);
            seen.push(w.item);
        }
        assert_eq!(seen, [2, 3, 4, 5].into_iter().chain(SOUND_ROWS.iter().copied()).collect::<Vec<_>>(), "the game's four, then the client's");
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, cues.last()), (21, Some(&9)), "Sound in Background the last");
        assert!(crate::settings::background_sound(), "on: a window behind others keeps its sound");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((crate::settings::background_sound(), cues.last()), (false, Some(&11)), "off");
        assert_eq!(value_text(&vui, 21), Some(wide(vui.words.get(552, vui.language))));
        assert_eq!(label_of(32), "Playback Device", "beside the game's Sound Output, not a second Output");
        assert_eq!(path_of(21).as_deref(), Some("Options > Sound"));
        press(&mut w, &mut o, key::TRIANGLE, &mut cues);
        press(&mut w, &mut o, key::TRIANGLE, &mut cues);
        assert!(crate::settings::background_sound(), "Triangle on the menu puts it back");
        crate::settings::testing::reset(false);
    }

    /// Master Volume (petition 3261): the Sound page's first client row,
    /// natively before Playback Device; left and right step it through its
    /// percents, stopping at the ends with sound 9; kept in the client's
    /// options.
    #[test]
    fn master_volume_steps_and_is_kept() {
        crate::settings::testing::reset(false);
        assert_eq!(SOUND_ROWS[0], MASTER_VOLUME);
        let mut w = WndOptions { item: MASTER_VOLUME, page: 2, ..Default::default() };
        let mut o = GameOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        assert_eq!(crate::settings::client().master_volume, 100, "the game's");
        w.change(&mut o, 1, &mut cues, &mut ups);
        assert_eq!((crate::settings::client().master_volume, cues.clone()), (100, vec![9]), "already at the top");
        cues.clear();
        for _ in 0..12 {
            w.change(&mut o, -1, &mut cues, &mut ups);
        }
        assert_eq!(crate::settings::client().master_volume, 5);
        assert_eq!(crate::settings::master_gain(), 0.05);
        for _ in 0..5 {
            w.change(&mut o, -1, &mut cues, &mut ups);
        }
        assert_eq!(crate::settings::client().master_volume, 0);
        assert_eq!(cues.iter().filter(|&&c| c == 11).count(), 15);
        assert_eq!(cues.last(), Some(&9), "stops at silence");
        assert!(ups.is_empty(), "not the game's volumes");
        assert_eq!(crate::settings::master_volume_step(33, -1), 30, "off the steps: the next one down");
        assert_eq!(crate::settings::master_volume_step(33, 1), 40);
    }

    /// A pointer on the options: a menu row chosen at once; a page's row
    /// reached by up and down, then its label steps it on; left or right of
    /// a value's middle, or of a slider's knob, is left or right; the save
    /// box's choices taken at once; nothing while saving.
    #[test]
    fn a_pointer_on_the_options() {
        use crate::pointer::key;
        use crate::pointer::testing::{NullRaster, mid, vui};
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        w.open(&vui, &r, &o);
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.draw(&vui, &mut r, &o, &mut ups);
        let menu = |w: &WndOptions, k: i32| mid(rows_rect(&w.window, &vui, &NullRaster, 40, k + 1, 200, 1));
        assert_eq!(w.point(menu(&w, 2)), vec![key::CROSS]);
        assert_eq!(w.sel, 2, "Sound");
        assert!(w.point([5.0, 5.0]).is_empty());
        // ✕ opens the Sound page: rows Battle Music, two sliders, Output
        w.key(&vui, &mut r, &mut o, 134, 0, &mut cues, &mut ups);
        assert_eq!(w.page, 2);
        w.draw(&vui, &mut r, &o, &mut ups);
        let width = w.window2.size[0];
        let left = w.window2.top_left()[0];
        let label = |w: &WndOptions, k: i32| mid(rows_rect(&w.window2, &vui, &NullRaster, 40, k + 1, 100, 1));
        let y = |w: &WndOptions, k: i32| w.window2.row_center(&vui, &NullRaster, k + 1)[1] as f32;
        assert_eq!(w.point(label(&w, 3)), vec![key::DOWN, key::DOWN, key::DOWN], "up and down to it");
        assert_eq!(w.row, 0, "the keys move it, not the pointer");
        // the value frame of row 0 (Battle Music): its halves
        let frame = (left + width - 176) as f32;
        assert_eq!(w.point([frame + 20.0, y(&w, 0)]), vec![key::LEFT]);
        assert_eq!(w.point([frame + 110.0, y(&w, 0)]), vec![key::RIGHT]);
        assert_eq!(w.point(label(&w, 0)), vec![key::RIGHT], "the selected row's label steps it on");
        // a slider: left and right of its knob (Music Volume, row 2)
        let slider = (left + width - 180) as f32;
        assert_eq!(w.point([slider + 20.0, y(&w, 2)]), vec![key::DOWN, key::DOWN, key::LEFT], "volume 1: the knob at the right end");
        o.music_volume = F::ZERO;
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!(w.point([slider + 20.0, y(&w, 2)]), vec![key::DOWN, key::DOWN, key::RIGHT], "volume 0: the knob at the left end");
        // back to the menu, Save Changes (past the client's Extended,
        // Controls and Macros): the box's choices
        w.key(&vui, &mut r, &mut o, 132, 0, &mut cues, &mut ups);
        w.sel = 6;
        w.key(&vui, &mut r, &mut o, 134, 0, &mut cues, &mut ups);
        assert!(w.message.visible);
        w.draw(&vui, &mut r, &o, &mut ups);
        let mw = w.message.window.size[0];
        let yes = mid(rows_rect(&w.message.window, &vui, &NullRaster, mw / 3 - 50, w.message.rows - 1, 100, 1));
        assert_eq!(w.message.sel, 1, "a two-choice box starts on the second");
        assert_eq!(w.point(yes), vec![key::CROSS]);
        assert_eq!(w.message.sel, 0, "Yes");
        assert!(w.point(menu(&w, 1)).is_empty(), "the menu behind the box");
        // saving: nothing
        w.message.visible = false;
        w.save_count = 4;
        assert!(w.point(menu(&w, 1)).is_empty());
    }

    /// Extended by the pad: down three rows on the menu and ✕ opens its
    /// categories (Video lit, left and right changing nothing there); ✕
    /// opens a category's page on its first row, down walks its rows and
    /// stops at its last with sound 9, Triangle goes back to the categories
    /// and from them to the menu. Each row's left and right as it was on the
    /// one page: Level of Detail turns over, Brightness, Fog, Camera Distance
    /// and both turn speeds stop at their ends with sound 9, Frame Rate goes
    /// round from the platform's; Triangle on the menu puts them back; Save
    /// Changes keeps them, and the game's, where nothing was kept before (the
    /// control).
    /// The keys from where `w` is on Extended to `item`'s row: back to the
    /// folders' menu, to its folder and in, to its page (or the folder in it,
    /// and in, and to its page) and in (a folder of one page opens with it),
    /// down to its row.
    fn path_to(w: &WndOptions, item: i32) -> Vec<i32> {
        let c = (0..CATEGORIES.len()).find(|&c| page_shown(c) && category(c).items.contains(&item)).expect("a listed row");
        let folder = CATEGORIES[c].folder;
        let mut keys = Vec::new();
        // back to the first menu: the page, then each menu still open
        let p = w.path();
        if w.cat.is_some() {
            keys.push(key::TRIANGLE);
        }
        if w.sub.is_some() && lone(&p).is_none() {
            keys.push(key::TRIANGLE);
        }
        if w.grp.is_some() && p.get(..1).is_none_or(|f| lone(f).is_none()) {
            keys.push(key::TRIANGLE);
        }
        let step = |keys: &mut Vec<i32>, from: i32, to: usize| {
            let d = to as i32 - from;
            keys.extend(std::iter::repeat_n(if d < 0 { key::UP } else { key::DOWN }, d.unsigned_abs() as usize));
            keys.push(key::CROSS);
        };
        let g = top_folders().iter().position(|&f| f == folder[0]).unwrap();
        step(&mut keys, w.grp_sel, g);
        if lone(&folder[..1]).is_none() {
            let es = entries(&folder[..1]);
            let at = es.iter().position(|&e| e == if folder.len() == 1 { Entry::Page(c) } else { Entry::Folder(folder[1]) }).unwrap();
            step(&mut keys, 0, at);
            if folder.len() == 2 && lone(folder).is_none() {
                let at = entries(folder).iter().position(|&e| e == Entry::Page(c)).unwrap();
                step(&mut keys, 0, at);
            }
        }
        let row = category(c).items.iter().position(|&i| i == item).unwrap();
        keys.extend(std::iter::repeat_n(key::DOWN, row));
        keys
    }

    /// Category `name`'s page opened by the keys from where `w` is on
    /// Extended (`path_to` its first row), drawn.
    fn go(w: &mut WndOptions, vui: &Vui, o: &mut GameOptions, name: &str) {
        use crate::pointer::testing::NullRaster;
        let c = CATEGORIES.iter().position(|c| c.name == name).expect("a category");
        for k in path_to(w, category(c).items[0]) {
            w.key(vui, &mut NullRaster, o, k, 0, &mut Vec::new(), &mut Vec::new());
            w.draw(vui, &mut NullRaster, o, &mut Vec::new());
        }
        assert_eq!((w.cat, w.row), (Some(c), 0), "{name}'s page");
    }

    #[test]
    fn the_extended_pages() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{self, testing};
        testing::reset(false);
        crate::touch::note_used();
        set_mercs_here(true);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions { auto_attack: 0, ..GameOptions::default() };
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        let mut press = |w: &mut WndOptions, o: &mut GameOptions, k: i32, cues: &mut Vec<i32>| {
            w.key(&vui, &mut r, o, k, 0, cues, &mut ups);
            w.draw(&vui, &mut NullRaster, o, &mut ups);
        };
        // each row reached by the keys, the way the menus go (`path_to`)
        macro_rules! goto {
            ($item:expr) => {
                for k in path_to(&w, $item) {
                    press(&mut w, &mut o, k, &mut cues);
                }
            };
        }
        w.open(&vui, &NullRaster, &o);
        w.draw(&vui, &mut NullRaster, &o, &mut Vec::new());
        for k in [key::DOWN, key::DOWN, key::DOWN, key::CROSS] {
            press(&mut w, &mut o, k, &mut cues);
        }
        assert_eq!((w.sel, w.page, w.grp, w.grp_sel, w.cat, w.item), (3, 3, None, 0, None, -1), "Extended's folders, Graphics lit");
        cues.clear();
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(cues.is_empty(), "left and right are nothing on the folders: {cues:?}");
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert_eq!((w.grp, w.cat, w.cat_sel, w.item), (Some(0), None, 0, -1), "Graphics' menu, Preset lit");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(cues, [8], "left and right are nothing on a folder's menu");
        assert_eq!(settings::client(), settings::ClientOptions::default());
        let preset_entry = || entry_names(&entries(&["Graphics"]))[0].clone();
        assert_eq!(preset_entry(), "Graphics: Custom", "the defaults, from before presets, are none of them");
        // Preset (jibrish, 2026-12-08): Low, Medium, High, Ultra, each put on
        // at a second press, a row whose preset the rows are doing nothing
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert_eq!((w.page, w.cat, w.row, w.item), (3, Some(0), 0, PRESET_LOW), "Preset, on Low");
        let title = |w: &WndOptions| String::from_utf16_lossy(&w.window2.title.chars());
        assert_eq!(title(&w), "Graphics: Custom", "titled as its entry, not Graphics > Preset");
        assert_eq!(PRESET_ROWS.iter().map(|&i| value_text(&vui, i)).collect::<Vec<_>>(), vec![Some(wide("Apply")); 5]);
        assert_eq!(w.page_note(0).as_deref(), Some("Everything off"));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((cues.last(), w.page_note(0).as_deref()), (Some(&11), Some("Press again to apply")), "armed");
        assert_eq!(settings::client(), settings::ClientOptions::default(), "nothing yet");
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert_eq!(cues.last(), Some(&8), "applied");
        assert_eq!(crate::presets::Preset::of(&settings::client()), Some(crate::presets::Preset::Low));
        assert_eq!((settings::client().flora, settings::client().entity_slots, settings::client().brightness), (0, 24, settings::ClientOptions::default().brightness));
        assert_eq!((value_text(&vui, PRESET_LOW), value_text(&vui, PRESET_MEDIUM)), (Some(wide("Current")), Some(wide("Apply"))));
        assert_eq!((preset_entry(), title(&w)), ("Graphics: Low".to_string(), "Graphics: Low".to_string()), "the entry and the title name it at once");
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert_eq!((cues.last(), w.armed), (Some(&9), None), "Low again: nothing to do");
        // Medium, the device's own before its adapter is known: armed, then
        // left for High, which a press arms and does not put on (the control)
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, w.page_note(0).as_deref()), (PRESET_MEDIUM, Some("Recommended for this device")));
        press(&mut w, &mut o, key::CROSS, &mut cues);
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, w.armed), (PRESET_HIGH, None), "a row left is put down");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(crate::presets::Preset::of(&settings::client()), Some(crate::presets::Preset::Low), "one press of High: still Low");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(crate::presets::Preset::of(&settings::client()), Some(crate::presets::Preset::High));
        assert!(settings::client().hdr_lighting && settings::client().entity_slots == 96);
        let high = settings::client();
        assert!(high.material_detail && high.terrain_blending && high.wet_surfaces && !high.procedural_grass);
        // a row of the preset's moved by hand: Custom
        settings::set_client(settings::ClientOptions { spell_effects: 40, ..settings::client() });
        assert_eq!((preset_entry(), value_text(&vui, PRESET_HIGH)), ("Graphics: Custom".to_string(), Some(wide("Apply"))));
        // Original (jibrish, 2026-12-29), the last row: the PS2 game's look
        press(&mut w, &mut o, key::DOWN, &mut cues);
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, w.page_note(0).as_deref()), (PRESET_ORIGINAL, Some("As it looked on the PS2")));
        press(&mut w, &mut o, key::CROSS, &mut cues);
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert_eq!((preset_entry(), settings::client().flora, settings::client().shadows), ("Graphics: Original".to_string(), 100, true));
        settings::set_client(settings::ClientOptions::default());
        press(&mut w, &mut o, key::TRIANGLE, &mut cues);
        assert_eq!((w.cat, w.cat_sel), (None, 0), "back on Graphics' menu, Preset lit");
        press(&mut w, &mut o, key::DOWN, &mut cues);
        // Display: Display Mode, Frame Rate Limit, VSync, Brightness
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert_eq!((w.page, w.cat, w.row, w.item), (3, Some(1), 0, 33), "Display, on Display Mode");
        assert_eq!(cues.last(), Some(&8));
        crate::display::seen(false);
        assert_eq!(value_text(&vui, 33), Some(wide("Window")), "the window as it is");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((crate::display::full(), cues.last()), (true, Some(&11)), "full screen, shown at once");
        assert_eq!(value_text(&vui, 33), Some(wide("Full Screen")));
        assert_eq!(crate::display::take(), Some(true), "for the viewer to carry out");
        crate::display::seen(true);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((crate::display::full(), crate::display::take()), (false, Some(false)), "and back: a window");
        crate::display::seen(false);
        goto!(13);
        assert_eq!(w.item, 13, "Brightness");
        for _ in 0..6 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::client().brightness, 10);
        assert_eq!(&cues[cues.len() - 2..], &[11, 9], "the last step, then its end");
        goto!(14);
        assert_eq!(w.item, 14, "Frame Rate");
        assert_eq!(settings::frame_rate(), FrameRate::Display, "the platform's");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().frame_rate, Some(FrameRate::Thirty), "round to 30");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().frame_rate, Some(FrameRate::Sixty));
        goto!(26);
        assert_eq!(w.item, 26, "VSync");
        assert!(settings::vsync(), "on: a frame only at the display's refresh");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::vsync(), cues.last()), (false, Some(&11)), "off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::vsync(), "and back: two values");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        // Texture Filtering: Off (the GS's one sample), then 2x to 16x round
        goto!(TEXTURE_FILTERING);
        assert_eq!(w.item, TEXTURE_FILTERING, "Texture Filtering, Image Quality's first row since Render Scale went (2026-12-08)");
        assert_eq!((settings::client().texture_filtering, value_text(&vui, TEXTURE_FILTERING)), (1, Some(wide(vui.words.get(552, vui.language)))), "Off, the game's picture");
        for want in [2u8, 4, 8, 16, 1] {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::client().texture_filtering, cues.last()), (want, Some(&11)));
        }
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((settings::client().texture_filtering, value_text(&vui, TEXTURE_FILTERING)), (16, Some(wide("16x"))), "and the other way");
        assert_eq!(w.page_note(w.cat.unwrap()), Some("Less shimmer at a slant".to_string()));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().texture_filtering, 1);
        // Edge Smoothing: Off, then On
        goto!(EDGE_SMOOTHING);
        assert_eq!(w.item, EDGE_SMOOTHING, "Edge Smoothing");
        assert!(!settings::client().edge_smoothing, "off, the game's picture");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().edge_smoothing, cues.last()), (true, Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().edge_smoothing, "and back: two values");
        // Field of View: a slider and its number, the game's 55 two steps
        // from the left (45), 5 degrees a press, 95 at the right
        goto!(FIELD_OF_VIEW);
        assert_eq!(w.item, FIELD_OF_VIEW, "Field of View");
        assert_eq!((settings::fov(), slider_at(FIELD_OF_VIEW)), (55, Some((0.2, Some(55)))), "the game's 55");
        for want in [50u8, 45, 45] {
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!(settings::fov(), want);
        }
        assert_eq!(cues.last(), Some(&9), "nothing under 45");
        for want in [50u8, 55, 60, 65, 70, 75, 80, 85, 90, 95] {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::fov(), cues.last()), (want, Some(&11)));
        }
        assert_eq!(slider_at(FIELD_OF_VIEW), Some((1.0, Some(95))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::fov(), cues.last()), (95, Some(&9)), "nothing past 95");
        for _ in 0..8 {
            press(&mut w, &mut o, key::LEFT, &mut cues);
        }
        assert_eq!(settings::fov(), 55, "and back to the game's");
        // Max Brightness (Heirloom ticket 4338): a slider in percent, 100
        // at the right by default, a point a press down to 50
        goto!(MAX_BRIGHTNESS);
        assert_eq!(w.item, MAX_BRIGHTNESS, "Max Brightness");
        assert_eq!((settings::client().max_brightness, slider_at(MAX_BRIGHTNESS), slider_unit(MAX_BRIGHTNESS)), (100, Some((1.0, Some(100))), "%"));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(cues.last(), Some(&9), "nothing past 100");
        for want in [99u8, 98, 97] {
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!((settings::client().max_brightness, cues.last()), (want, Some(&11)));
        }
        for _ in 0..60 {
            press(&mut w, &mut o, key::LEFT, &mut cues);
        }
        assert_eq!((settings::client().max_brightness, slider_at(MAX_BRIGHTNESS), cues.last()), (50, Some((0.0, Some(50))), Some(&9)), "50 the least");
        // Saturation: 100 mid-bar, a point a press, 0 to 200
        goto!(SATURATION);
        assert_eq!(w.item, SATURATION, "Saturation, under Max Brightness");
        assert_eq!((settings::client().saturation, slider_at(SATURATION)), (100, Some((0.5, Some(100)))));
        for want in [101u8, 102] {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::client().saturation, cues.last()), (want, Some(&11)));
        }
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().saturation, 101, "a point back");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().saturation, 100, "and back to the colours as drawn");
        goto!(38);
        assert_eq!(w.item, 38, "Loading Screens");
        assert!(settings::loading_longer(), "Longer, the default: a long trip's screen held");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::loading_longer(), cues.last()), (false, Some(&11)), "Instant");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::loading_longer(), "and back: two values");
        // World: Fog, Mipmaps, Flora, Environment, Ground Fog, Art, Improved Water
        goto!(20);
        assert_eq!(w.item, 20, "World, Fog");
        assert_eq!(settings::fog(), crate::fog::GAME, "the game's");
        for _ in 0..6 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::fog(), crate::fog::STEPS);
        assert_eq!(&cues[cues.len() - 2..], &[11, 9], "the last step, then its end");
        for _ in 0..11 {
            press(&mut w, &mut o, key::LEFT, &mut cues);
        }
        assert_eq!(settings::fog(), 0, "off");
        assert_eq!(cues.last(), Some(&9));
        for _ in 0..5 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::fog(), crate::fog::GAME);
        goto!(35);
        assert_eq!(w.item, 35, "Mipmaps");
        assert!(settings::client().mipmaps, "on: the game's");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().mipmaps, cues.last()), (false, Some(&11)), "off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::client().mipmaps, "and back: two values");
        // World Distance, under Fog: Retail, then 1.5x, 2x, 3x round (2x the
        // most in a page and on a phone), and back
        goto!(WORLD_DISTANCE);
        assert_eq!(w.item, WORLD_DISTANCE, "World Distance");
        assert_eq!(settings::world_distance(), 1.0, "Retail: the game's 900");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().world_distance, cues.last()), (150, Some(&11)), "1.5x");
        assert_eq!(settings::world_distance(), 1.5);
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().world_distance, 200, "2x");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::world_distance(), 1.0, "and back to Retail");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().world_distance, settings::world_distance_most(), "back from Retail: the farthest");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().world_distance, 100, "round to Retail");
        // Improved Water, World's last row: Off, the game's water, or On
        goto!(IMPROVED_WATER);
        assert_eq!(w.item, IMPROVED_WATER, "Improved Water");
        assert!(!settings::client().improved_water, "off: the game's water");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().improved_water, cues.last()), (true, Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().improved_water, "and back: two values");
        // Character Reflections, under it: Off, the water as it was, or On,
        // with Improved Water (its note says so while it is on without it)
        goto!(CHARACTER_REFLECTIONS);
        assert_eq!(w.item, CHARACTER_REFLECTIONS, "Character Reflections");
        assert!(!settings::client().character_reflections, "off: the water as it was");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().character_reflections, cues.last()), (true, Some(&11)), "on");
        assert_eq!(mirror_note(&settings::client()), "Needs Improved Water on", "on, Improved Water off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().character_reflections, "and back: two values");
        assert_eq!(mirror_note(&settings::client()), "Characters show in water", "off: what it does");
        // Improved Sky, under it: Off, the game's sky, or On
        goto!(IMPROVED_SKY);
        assert_eq!(w.item, IMPROVED_SKY, "Improved Sky");
        assert!(!settings::client().improved_sky, "off: the game's sky");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().improved_sky, cues.last()), (true, Some(&11)), "on");
        assert_eq!(crate::sky::improved(), Some(1.0), "the sky shaded, all of it");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().improved_sky, "and back: two values");
        // Flora, Environment (and Weather, on a page of its own): sliders of
        // tens, all of it, the game's, at their right end
        for (item, name) in [(36, "Flora"), (37, "Environment"), (WEATHER, "Weather")] {
            let share = || {
                let c = settings::client();
                [c.flora, c.environment, c.weather]
            };
            let at = [36, 37, WEATHER].iter().position(|&i| i == item).unwrap();
            goto!(item);
            assert_eq!(w.item, item, "{name}");
            assert_eq!(share(), [100; 3], "{name}: all of each, the game's");
            assert_eq!(slider_at(item), Some((1.0, Some(100))), "{name}: the knob at the right, its number");
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((share()[at], cues.last()), (100, Some(&9)), "{name}: no more than all");
            for _ in 0..11 {
                press(&mut w, &mut o, key::LEFT, &mut cues);
            }
            let mut want = [100; 3];
            want[at] = 0;
            assert_eq!((share(), cues.last()), (want, Some(&9)), "{name}: none, at its end, the others kept");
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((share()[at], cues.last(), slider_at(item)), (10, Some(&11), Some((0.1, Some(10)))), "{name}: a step of ten");
            for _ in 0..9 {
                press(&mut w, &mut o, key::RIGHT, &mut cues);
            }
            assert_eq!(share(), [100; 3], "{name}: and back");
        }
        goto!(47);
        assert_eq!(w.item, 47, "Ground Fog");
        assert!(settings::client().ps2_fog, "PS2: the game's look");
        assert_eq!(value_text(&vui, 47), Some(wide("PS2")));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().ps2_fog, settings::client().environment, cues.last()), (false, 100, Some(&11)), "Exact, Environment still all");
        assert_eq!(value_text(&vui, 47), Some(wide("Exact")));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::client().ps2_fog, "and back: two values");
        goto!(25);
        assert_eq!(w.item, 25, "Art, on World since 2026-10-25");
        assert_eq!(settings::art(), esf::Era::Frontiers, "Frontiers', the disc the game runs off");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::art(), cues.last()), (esf::Era::Y2002, Some(&11)), "the 2002 disc's");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::art(), esf::Era::Frontiers, "and back: two values");
        goto!(ITEM_ART);
        assert_eq!((w.item, settings::client().item_art), (ITEM_ART, None), "Item Art, as Art unless chosen");
        for (want, name) in [(Some(esf::Era::Frontiers), "Frontiers"), (Some(esf::Era::Y2002), "Pre-Frontiers"), (None, "Match World")] {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::client().item_art, value_text(&vui, ITEM_ART), settings::art()), (want, Some(wide(name)), esf::Era::Frontiers));
        }
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().item_art, Some(esf::Era::Y2002), "and round the other way");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        // Lighting: Dynamic Lighting, Off (the PS2's), then On
        goto!(52);
        assert_eq!(w.item, 52, "Lighting, Dynamic Lighting");
        assert_eq!(value_text(&vui, 52), Some(wide(vui.words.get(552, vui.language))), "Off, the PS2's light");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().dynamic_lighting, cues.last()), (true, Some(&11)), "On");
        assert_eq!(value_text(&vui, 52), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().dynamic_lighting, "and back: two values");
        // Personal Light, under it: On (the game's) by default, then Off, the
        // page saying what each does; kept (written) only when off
        goto!(PERSONAL_LIGHT);
        assert_eq!((w.item, label_of(PERSONAL_LIGHT)), (PERSONAL_LIGHT, "Personal Light"), "Personal Light");
        assert_eq!(CATEGORIES[w.cat.unwrap()].items[..2], [52, PERSONAL_LIGHT], "under Dynamic Lighting");
        assert!(settings::client().personal_light, "on: the game's");
        assert_eq!(value_text(&vui, PERSONAL_LIGHT), Some(wide(vui.words.get(551, vui.language))), "On");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Your light round you by night"));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().personal_light, settings::client().dynamic_lighting, cues.last()), (false, false, Some(&11)), "Off, Dynamic Lighting still off");
        assert_eq!(value_text(&vui, PERSONAL_LIGHT), Some(wide(vui.words.get(552, vui.language))), "Off");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Others' lights stay on"));
        assert!(settings::client().to_text().contains("personal_light=off\n"), "kept off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::client().personal_light, "and back: two values");
        assert!(!settings::client().to_text().contains("personal_light"), "on: nothing written");
        // Sun Shadows: Off, then On, which without Dynamic Lighting the page
        // says they need
        goto!(53);
        assert_eq!(w.item, 53, "Sun Shadows");
        assert_eq!(value_text(&vui, 53), Some(wide(vui.words.get(552, vui.language))), "Off");
        assert_eq!(w.page_note(w.cat.unwrap()), None, "off: no note");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().sun_shadows, cues.last()), (true, Some(&11)), "On");
        assert_eq!(value_text(&vui, 53), Some(wide(vui.words.get(551, vui.language))));
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Sun Shadows need Dynamic Lighting"), "on without Dynamic Lighting");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().sun_shadows, "and back: two values");
        // Light Shadows: the same, with their own note
        goto!(56);
        assert_eq!(w.item, 56, "Light Shadows");
        assert_eq!(value_text(&vui, 56), Some(wide(vui.words.get(552, vui.language))), "Off");
        assert_eq!(w.page_note(w.cat.unwrap()), None, "off: no note");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().light_shadows, settings::client().sun_shadows, cues.last()), (true, false, Some(&11)), "On, Sun Shadows still off");
        assert_eq!(value_text(&vui, 56), Some(wide(vui.words.get(551, vui.language))));
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Light Shadows need Dynamic Lighting"), "on without Dynamic Lighting");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().light_shadows, "and back: two values");
        // Shadow Distance: a slider and its number, the game's 250 at the
        // left, a step of 125 a press, 1000 at the right
        goto!(57);
        assert_eq!(w.item, 57, "Shadow Distance");
        assert_eq!(slider_at(57), Some((0.0, Some(250))), "the game's 250");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((settings::client().shadow_distance, cues.last()), (250, Some(&9)), "nothing under the game's");
        for want in [375u16, 500, 625, 750, 875, 1000] {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::client().shadow_distance, cues.last()), (want, Some(&11)));
        }
        assert_eq!(slider_at(57), Some((1.0, Some(1000))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().shadow_distance, cues.last()), (1000, Some(&9)), "nothing past 1000");
        for _ in 0..6 {
            press(&mut w, &mut o, key::LEFT, &mut cues);
        }
        assert_eq!(settings::client().shadow_distance, 250, "and back");
        // Ambient Occlusion, Off (the game's picture), then On
        goto!(54);
        assert_eq!(w.item, 54, "Ambient Occlusion");
        assert_eq!(value_text(&vui, 54), Some(wide(vui.words.get(552, vui.language))), "Off, the game's picture");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().ambient_occlusion, settings::client().dynamic_lighting, cues.last()), (true, false, Some(&11)), "On, Dynamic Lighting still off");
        assert_eq!(value_text(&vui, 54), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().ambient_occlusion, "and back: two values");
        // Particles, PS2 (the game's look), then Exact
        goto!(63);
        assert_eq!(w.item, 63, "Particles");
        assert!(settings::client().ps2_particles, "PS2: the game's look");
        assert_eq!(value_text(&vui, 63), Some(wide("PS2")));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().ps2_particles, settings::client().ps2_fog, cues.last()), (false, true, Some(&11)), "Exact, Ground Fog still PS2");
        assert_eq!(value_text(&vui, 63), Some(wide("Exact")));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::client().ps2_particles, "and back: two values");
        // Spell Effects: a slider and its number, 64 by default, the PS2's 24
        // at the left, a step of 8 a press, 96 at the right; the page says
        // what the number means
        goto!(SPELL_EFFECTS);
        assert_eq!(w.item, SPELL_EFFECTS, "Spell Effects, after Particles");
        assert_eq!((settings::spell_effects(), slider_at(SPELL_EFFECTS)), (64, Some((40.0 / 72.0, Some(64)))), "the default 64");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("The PS2 shows 24 at once"));
        for want in [56, 48, 40, 32, 24] {
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!((settings::spell_effects(), cues.last()), (want, Some(&11)));
        }
        assert_eq!(slider_at(SPELL_EFFECTS), Some((0.0, Some(24))), "the PS2's at the left");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("The PS2's own spell visuals"));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((settings::spell_effects(), cues.last()), (24, Some(&9)), "nothing under the PS2's");
        for _ in 0..9 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!((settings::spell_effects(), slider_at(SPELL_EFFECTS)), (96, Some((1.0, Some(96)))), "24 to 96 in 9 steps of 8");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::spell_effects(), cues.last()), (96, Some(&9)), "nothing past 96");
        settings::set_client(settings::ClientOptions { spell_effects: 70, ..settings::client() });
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::spell_effects(), 64, "a number between, as client.opt may hold, to the eight below");
        settings::set_client(settings::ClientOptions { spell_effects: 70, ..settings::client() });
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::spell_effects(), 72, "or the eight above");
        settings::set_client(settings::ClientOptions { spell_effects: 64, ..settings::client() });
        for item in [TERRAIN_BLENDING, WET_SURFACES, PROCEDURAL_GRASS] {
            goto!(item);
            let before = settings::client();
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            let after = settings::client();
            assert_eq!(after.terrain_blending, before.terrain_blending ^ (item == TERRAIN_BLENDING));
            assert_eq!(after.wet_surfaces, before.wet_surfaces ^ (item == WET_SURFACES));
            assert_eq!(after.procedural_grass, before.procedural_grass ^ (item == PROCEDURAL_GRASS));
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!(settings::client(), before);
        }
        // Material Detail can be chosen before Dynamic Lighting is on.
        goto!(MATERIAL_DETAIL);
        assert!(!settings::client().material_detail);
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert!(settings::client().material_detail && !settings::client().dynamic_lighting);
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Needs Dynamic Lighting"));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().material_detail);
        // HDR Lighting after Shadow Distance, followed by Glow.
        goto!(HDR_LIGHTING);
        assert_eq!(w.item, HDR_LIGHTING, "HDR Lighting");
        assert!(!settings::client().hdr_lighting, "off, the game's picture");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().hdr_lighting, settings::client().dynamic_lighting, cues.last()), (true, false, Some(&11)), "on, Dynamic Lighting still off");
        assert_eq!(w.page_note(w.cat.unwrap()), Some("Needs Dynamic Lighting".to_string()));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().hdr_lighting, "and back: two values");
        goto!(GLOW);
        assert_eq!(w.item, GLOW, "Glow, at Lighting's foot");
        assert_eq!(settings::client().glow, render::finish::GlowLook::Off, "off, the game's picture");
        assert_eq!(w.page_note(w.cat.unwrap()), Some("Fires and spells glow".to_string()));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().glow, cues.last()), (render::finish::GlowLook::Halo, Some(&11)), "Halo");
        assert_eq!(w.page_note(w.cat.unwrap()), Some("Glow round bright things".to_string()));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().glow, render::finish::GlowLook::Full, "Full, Glow as first made");
        assert_eq!(w.page_note(w.cat.unwrap()), Some("Glow over bright things too".to_string()));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().glow, render::finish::GlowLook::Off, "round to off: three values");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().glow, render::finish::GlowLook::Full, "back from off to Full");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().glow, render::finish::GlowLook::Off, "and off again");
        // UI: Ability Bars, Update Notices, Text, HUD, Raid List, Pet Effects
        goto!(22);
        assert_eq!(w.item, 22, "UI, Ability Bars");
        assert_eq!(settings::ability_bars(), 2, "the game's two");
        for want in [3, 4, 2] {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!(settings::ability_bars(), want, "round 2, 3 and 4");
        }
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::ability_bars(), 4, "and the other way");
        assert_eq!(cues.last(), Some(&11));
        goto!(29);
        assert_eq!(w.item, 29, "Update Notices");
        assert!(settings::update_notices(), "on: the game asks to restart into a newer build");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::update_notices(), cues.last()), (false, Some(&11)), "off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::update_notices(), "and back: two values");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        goto!(30);
        assert_eq!(w.item, 30, "Text, on UI");
        assert_eq!(settings::client().text, render::ui::TextFilter::Sharp, "Sharp, the default");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().text, cues.last()), (render::ui::TextFilter::Smooth, Some(&11)), "Smooth");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().text, render::ui::TextFilter::Sharp, "and back: two values");
        goto!(40);
        assert_eq!(w.item, 40, "HUD");
        assert_eq!((settings::client().hud, value_text(&vui, 40)), (render::ui::HudFilter::Nearest, Some(wide("Nearest"))), "Nearest, the game's and the default");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().hud, value_text(&vui, 40), cues.last()), (render::ui::HudFilter::Sharp, Some(wide("Sharp")), Some(&11)), "Sharp");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().hud, render::ui::HudFilter::Nearest, "and back: two values");
        goto!(49);
        assert_eq!(w.item, 49, "Raid List");
        assert!(settings::raid_list(), "on: a raid group's every name and health");
        assert_eq!(value_text(&vui, 49), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::raid_list(), cues.last()), (false, Some(&11)), "off: the game's bars");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::raid_list(), "and back: two values");
        goto!(86);
        assert_eq!(w.item, 86, "Power Bars");
        assert!(settings::power_bars(), "on: others' power under their health");
        assert_eq!(value_text(&vui, 86), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::power_bars(), cues.last()), (false, Some(&11)), "off: the game's bars");
        assert_eq!(value_text(&vui, 86), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::power_bars(), "and back: two values");
        goto!(HEALTH_NUMBERS);
        assert_eq!(w.item, HEALTH_NUMBERS, "Health Numbers");
        assert!(!settings::health_numbers(), "off by default: the game's bars");
        assert_eq!(value_text(&vui, HEALTH_NUMBERS), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::health_numbers(), cues.last()), (true, Some(&11)), "on: the percentages over the bars");
        assert_eq!(value_text(&vui, HEALTH_NUMBERS), Some(wide(vui.words.get(551, vui.language))));
        assert!(settings::power_bars() && settings::raid_list(), "moving no other row");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::health_numbers(), "and back: two values");
        goto!(TARGET_OF_TARGET);
        assert_eq!(w.item, TARGET_OF_TARGET);
        assert_eq!(value_text(&vui, TARGET_OF_TARGET), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert!(settings::target_of_target_bar());
        assert_eq!(value_text(&vui, TARGET_OF_TARGET), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::target_of_target_bar());
        goto!(GROUP_EFFECTS);
        assert_eq!(w.item, GROUP_EFFECTS, "Group Effects");
        assert!(settings::group_effects(), "on: the members' tiny icons beside their bars");
        assert_eq!(value_text(&vui, GROUP_EFFECTS), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::group_effects(), cues.last()), (false, Some(&11)), "off: the game's bars");
        assert_eq!(value_text(&vui, GROUP_EFFECTS), Some(wide(vui.words.get(552, vui.language))));
        assert!(settings::pet_effects() && settings::power_bars(), "moving no other row");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::group_effects(), "and back: two values");
        goto!(NPC_DEBUFFS);
        assert_eq!(w.item, NPC_DEBUFFS, "Debuff Icons");
        assert_eq!(settings::debuff_icons(), settings::DebuffIcons::Target, "the target box by default (petition 3020)");
        assert_eq!(value_text(&vui, NPC_DEBUFFS), Some(wide("Target Window")));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::debuff_icons(), cues.last()), (settings::DebuffIcons::Plate, Some(&11)), "then under the creatures' plates");
        assert_eq!(value_text(&vui, NPC_DEBUFFS), Some(wide("Name Plate")));
        assert!(settings::npc_debuffs(), "still asked of the server");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::npc_debuffs(), cues.last()), (false, Some(&11)), "off: the game's plates and box");
        assert_eq!(value_text(&vui, NPC_DEBUFFS), Some(wide(vui.words.get(552, vui.language))));
        assert!(settings::group_effects() && settings::pet_effects(), "moving no other row");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::debuff_icons(), settings::DebuffIcons::Target, "round to the target box: three values");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::debuff_icons(), settings::DebuffIcons::Off, "and back");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::debuff_icons(), settings::DebuffIcons::Target);
        goto!(MERC_NAMES);
        assert_eq!(w.item, MERC_NAMES, "Mercenary Names");
        assert_eq!(settings::merc_names(), settings::MercNames::Show, "every merc's by default");
        assert_eq!(value_text(&vui, MERC_NAMES), Some(wide("Show")));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::merc_names(), cues.last()), (settings::MercNames::Others, Some(&11)), "then the player's own only");
        assert_eq!(value_text(&vui, MERC_NAMES), Some(wide("Hide Others")));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::merc_names(), settings::MercNames::All, "then none");
        assert_eq!(value_text(&vui, MERC_NAMES), Some(wide("Hide All")));
        assert_eq!(settings::debuff_icons(), settings::DebuffIcons::Target, "moving no other row");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::merc_names(), settings::MercNames::Show, "round: three values");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::merc_names(), settings::MercNames::All, "and back");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::merc_names(), settings::MercNames::Show);
        goto!(88);
        assert_eq!(w.item, 88, "Mercs in Raid List");
        assert_eq!((settings::raid_mercs(), value_text(&vui, 88)), (false, Some(wide(vui.words.get(552, vui.language)))), "Off by default (Hidden before)");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::raid_mercs(), value_text(&vui, 88), cues.last()), (true, Some(wide(vui.words.get(551, vui.language))), Some(&11)), "On");
        assert!(settings::raid_list() && settings::power_bars(), "moving no other row");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::raid_mercs(), "and back: two values");
        goto!(58);
        assert_eq!(w.item, 58, "Pet Effects");
        assert!(settings::pet_effects(), "on: the pet's effects under its bar");
        assert_eq!(value_text(&vui, 58), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::pet_effects(), cues.last()), (false, Some(&11)), "off: the game's bar alone");
        assert_eq!(value_text(&vui, 58), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::pet_effects(), "and back: two values");
        // Controller: Controller Focus, Capture Controller, Touch Pad Size
        goto!(16);
        assert_eq!(w.item, 16, "Controller, Controller Focus");
        assert_eq!(settings::focus(), Focus::Auto);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::focus(), Focus::Off, "round to Off");
        for _ in 0..3 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::focus(), Focus::Pad(1), "Auto, Window, Pad 1");
        assert_eq!(settings::client().controller[0], Focus::Pad(1), "the first window's: this one, with nowhere to take a place");
        assert_eq!(cues.last(), Some(&11));
        goto!(19);
        assert_eq!(w.item, 19, "Capture Controller");
        assert!(!settings::capture(), "off: every window on a pad reads it");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert!(settings::capture());
        // the touch rows (they took over Touch Pad Size): each from the pad
        // as it was, to both ends, sound 9 past each
        goto!(59);
        assert_eq!(w.item, 59, "Touch Stick Size");
        assert_eq!((settings::client().touch_stick, slider_at(59)), (100, Some((50.0 / 150.0, Some(100)))), "the pad's as it was, a third along");
        for _ in 0..21 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!((settings::client().touch_stick, slider_at(59)), (200, Some((1.0, Some(200)))), "100 to 200 in 20 steps of 5");
        assert_eq!(&cues[cues.len() - 2..], &[11, 9], "the last step, then its end");
        for _ in 0..31 {
            press(&mut w, &mut o, key::LEFT, &mut cues);
        }
        assert_eq!((settings::client().touch_stick, slider_at(59), cues.last()), (50, Some((0.0, Some(50))), Some(&9)), "down to 50 in 30");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().touch_stick, 55);
        goto!(60);
        assert_eq!(w.item, 60, "Touch Button Size");
        assert_eq!((settings::client().touch_buttons, slider_at(60)), (100, Some((50.0 / 150.0, Some(100)))));
        for _ in 0..11 {
            press(&mut w, &mut o, key::LEFT, &mut cues);
        }
        assert_eq!((settings::client().touch_buttons, cues.last()), (50, Some(&9)), "100 to 50 in 10 steps of 5");
        for _ in 0..31 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!((settings::client().touch_buttons, slider_at(60), cues.last()), (200, Some((1.0, Some(200))), Some(&9)));
        goto!(61);
        assert_eq!(w.item, 61, "Touch Opacity");
        assert_eq!((settings::client().touch_opacity, slider_at(61)), (100, Some((90.0 / 190.0, Some(100)))), "its own alphas");
        for _ in 0..10 {
            press(&mut w, &mut o, key::LEFT, &mut cues);
        }
        assert_eq!((settings::client().touch_opacity, slider_at(61), cues.last()), (10, Some((0.0, Some(10))), Some(&9)), "100 to 10 in 9 steps of 10");
        for _ in 0..20 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!((settings::client().touch_opacity, cues.last()), (200, Some(&9)), "to 200 in 19");
        goto!(62);
        assert_eq!(w.item, 62, "Touch Edge");
        assert_eq!((settings::client().touch_edge, slider_at(62)), (0, Some((0.0, Some(0)))), "none");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((settings::client().touch_edge, cues.last()), (0, Some(&9)), "no less");
        for _ in 0..11 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!((settings::client().touch_edge, slider_at(62), cues.last()), (10, Some((1.0, Some(10))), Some(&9)), "0 to 10 in ones");
        assert_eq!(settings::touch_options((844, 390)), crate::touch::Opts { stick: 0.55, buttons: 2.0, opacity: 2.0, edge: 0.1, ..Default::default() }, "the pad drawn so");
        // Touch Controls' Layout (2026-11-14, petition 2084): Move Touch Pad
        // Off, On and back by right and ✕ (its note while on), a mode not
        // kept; Button Layout Classic, then Bottom, kept as a row; Reset Touch
        // Pad the sizes, the edge and the moves back, the opacity and the
        // layout left, by right or ✕, with its own sound
        crate::touch::set_editing(false);
        goto!(MOVE_TOUCH);
        assert_eq!(w.item, MOVE_TOUCH, "Layout, Move Touch Pad");
        assert_eq!(value_text(&vui, MOVE_TOUCH), Some(wide(vui.words.get(552, vui.language))), "Off");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Turn on to move each stick or button"));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((crate::touch::editing(), cues.last()), (true, Some(&11)), "on");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Leave the menu, drag controls, then tap Save"));
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert!(!crate::touch::editing(), "✕ turns it too");
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, value_text(&vui, TOUCH_LAYOUT)), (TOUCH_LAYOUT, Some(wide("Classic"))), "Button Layout");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((value_text(&vui, TOUCH_LAYOUT), settings::touch_options((844, 390)).low_start), (Some(wide("Bottom")), true));
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Bottom: Start and Select between the sticks"));
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, value_text(&vui, RESET_TOUCH)), (RESET_TOUCH, Some(wide("Reset"))), "Reset Touch Layout");
        for k in [key::RIGHT, key::CROSS] {
            settings::set_client(settings::client().with_touch_opts(false, &crate::touch::Opts { stick: 1.5, moves: [[0.1, 0.0], [0.0, 0.0], [0.0, -0.2]], ..settings::touch_options((844, 390)) }));
            assert_ne!(settings::client().touch_moves, [[0; 2]; 3], "the control: moved");
            press(&mut w, &mut o, k, &mut cues);
            assert_eq!((w.page_note(w.cat.unwrap()).as_deref(), cues.last()), (Some("Press again to reset"), Some(&11)), "the first press asks ({k})");
            assert_ne!(settings::client().touch_moves, [[0; 2]; 3], "nothing reset yet ({k})");
            press(&mut w, &mut o, k, &mut cues);
            let c = settings::client();
            assert_eq!((c.touch_stick, c.touch_buttons, c.touch_edge, c.touch_moves), (100, 100, 0, [[0; 2]; 3]), "back ({k})");
            assert_eq!((c.touch_opacity, c.touch_low_start, cues.last()), (200, true, Some(&8)), "opacity and layout left, its sound ({k})");
        }
        // Camera: Camera Distance, both turn speeds, Screen Shake
        goto!(15);
        assert_eq!(w.item, 15, "Camera, Camera Distance");
        for _ in 0..15 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::client().camera_distance, 50, "11 to 50 in 13 steps of 3");
        assert_eq!(&cues[cues.len() - 3..], &[11, 9, 9]);
        for item in [THIRD_PERSON_TURN, FIRST_PERSON_TURN] {
            goto!(item);
            let speed = || {
                let c = settings::client();
                if item == FIRST_PERSON_TURN { c.first_person_turn } else { c.third_person_turn }
            };
            assert_eq!(speed(), 100, "changing third person leaves first person at the default");
            for _ in 0..9 {
                press(&mut w, &mut o, key::RIGHT, &mut cues);
            }
            assert_eq!(speed(), 300, "100 to 300 in 8 steps of 25");
            assert_eq!(slider_at(item), Some((1.0, None)));
            assert_eq!(&cues[cues.len() - 2..], &[11, 9], "the last step, then its end");
            if item == FIRST_PERSON_TURN {
                assert_eq!(settings::client().third_person_turn, 25);
                assert_eq!(slider_at(THIRD_PERSON_TURN), Some((0.0, None)));
            }
            for _ in 0..10 {
                press(&mut w, &mut o, key::LEFT, &mut cues);
            }
            assert_eq!(speed(), 50);
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!(speed(), 25, "one more step to quarter speed");
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!(speed(), 25);
            assert_eq!(slider_at(item), Some((0.0, None)));
            assert_eq!(&cues[cues.len() - 2..], &[11, 9], "the last step, then its end");
        }
        goto!(18);
        assert_eq!(w.item, 18, "Screen Shake");
        assert!(settings::screen_shake(), "the game's shake");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert!(!settings::screen_shake());
        assert_eq!(cues.last(), Some(&11));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::screen_shake(), "turned over again");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        // First Person Body (ticket 4021): Off by default, either way turns it over
        goto!(FIRST_PERSON_BODY);
        assert_eq!(w.item, FIRST_PERSON_BODY, "First Person Body");
        assert_eq!((settings::client().first_person_body, value_text(&vui, FIRST_PERSON_BODY)), (false, Some(wide(vui.words.get(552, vui.language)))), "Off by default");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().first_person_body, value_text(&vui, FIRST_PERSON_BODY), cues.last()), (true, Some(wide(vui.words.get(551, vui.language))), Some(&11)), "On");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().first_person_body, "and Off again");
        // Characters: Level of Detail, NPC/PC Display, NPC/PC Distance
        goto!(12);
        assert_eq!(w.item, 12, "Characters, Level of Detail");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert!(!settings::client().lod);
        assert_eq!(cues.last(), Some(&11));
        goto!(23);
        assert_eq!(w.item, 23, "NPC/PC Display");
        assert_eq!(settings::entity_slots(), settings::ENTITY_SLOTS_DEFAULT as usize, "the default 48");
        settings::set_client(settings::ClientOptions { entity_slots: 24, ..settings::client() });
        assert_eq!(settings::entity_slots(), 24, "the game's 24");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((settings::entity_slots(), cues.last()), (24, Some(&9)), "no fewer than the game's");
        for _ in 0..13 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::entity_slots(), 128, "24 to 128 in 13 steps of 8");
        for _ in 0..10 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::entity_slots(), 204, "200, then the most a channel carries");
        assert_eq!(&cues[cues.len() - 2..], &[11, 11]);
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::entity_slots(), cues.last()), (204, Some(&9)), "its end");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::entity_slots(), 200, "back onto the eights");
        settings::set_client(settings::ClientOptions { entity_slots: 100, ..settings::client() });
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::entity_slots(), 96, "a number between, as client.opt may hold, to the eight below");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        goto!(24);
        assert_eq!(w.item, 24, "NPC/PC Distance");
        assert_eq!(settings::entity_view(), settings::ENTITY_VIEW_DEFAULT, "the default 200");
        settings::set_client(settings::ClientOptions { entity_view: 100, ..settings::client() });
        assert_eq!(settings::entity_view(), 100, "the game's 100");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((settings::entity_view(), cues.last()), (100, Some(&9)), "no nearer than the game's");
        for _ in 0..10 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::entity_view(), 600, "100 to 600 in 10 steps of 50");
        for _ in 0..9 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!((settings::entity_view(), cues.last()), (1000, Some(&9)), "1000, then its end");
        goto!(27);
        assert_eq!(w.item, 27, "Name Distance");
        assert_eq!(settings::client().name_distance, 22, "the game's 22");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((settings::client().name_distance, cues.last()), (22, Some(&9)), "no nearer than the game's");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().name_distance, cues.last()), (30, Some(&11)), "on to 30");
        for _ in 0..17 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::client().name_distance, 200, "30 to 200 in 17 steps of 10");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().name_distance, cues.last()), (200, Some(&9)), "its end");
        goto!(34);
        assert_eq!(w.item, 34, "Overlapping Names");
        assert!(!settings::overlapping_names(), "Off: the game's");
        assert_eq!(value_text(&vui, 34), Some(wide(vui.words.get(552, vui.language))), "Off, the game's word (Hide before)");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::overlapping_names(), cues.last()), (true, Some(&11)), "On");
        assert_eq!(value_text(&vui, 34), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::overlapping_names(), "and back: two values");
        goto!(46);
        assert_eq!(w.item, 46, "Shadows, on Characters since 2026-10-30");
        assert!(settings::client().shadows, "on: the game's");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().shadows, settings::client().ps2_fog, cues.last()), (false, true, Some(&11)), "off, Ground Fog still PS2");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::client().shadows, "and back: two values");
        // Sound in Background and Playback Device: the game's Sound page's
        // now (`the_sound_page_has_the_clients_sound_rows`), in no Extended page
        for item in SOUND_ROWS {
            assert_eq!(path_of(*item).as_deref(), Some("Options > Sound"), "{}", label_of(*item));
            assert!(CATEGORIES.iter().all(|c| !c.items.contains(item)), "{}: in no Extended page", label_of(*item));
        }
        // Textures (natively): Texture Packs and Dump Textures, each Off
        // then On; a test keeps no folder, so the note says there is none
        goto!(50);
        assert_eq!(w.item, 50, "Textures, Texture Packs");
        assert_eq!(value_text(&vui, 50), Some(wide(vui.words.get(552, vui.language))), "Off, the game's own textures");
        assert_eq!(w.page_note(w.cat.unwrap()), None, "off: no note");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert!(settings::client().texture_packs);
        assert_eq!((value_text(&vui, 50), cues.last()), (Some(wide(vui.words.get(551, vui.language))), Some(&11)));
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("No folder here"));
        // Texture Pack Memory, beside it: Auto, then round 512 MB, 1, 2, 4
        // and 8 GB (Heavy, its note saying so) and back; beside Back, what
        // the pack's textures take of it
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, value_text(&vui, PACK_MEMORY)), (PACK_MEMORY, Some(wide("Auto"))), "Texture Pack Memory, Auto");
        assert!(w.page_note(w.cat.unwrap()).is_some_and(|n| n.starts_with("Pack textures: 0 of ")), "{:?}", w.page_note(w.cat.unwrap()));
        for (mb, text) in [(512, "512 MB"), (1024, "1 GB"), (2048, "2 GB"), (4096, "4 GB"), (8192, "8 GB (Heavy)"), (0, "Auto")] {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::client().pack_memory, value_text(&vui, PACK_MEMORY), cues.last()), (mb, Some(wide(text)), Some(&11)));
            let note = w.page_note(w.cat.unwrap()).unwrap_or_default();
            assert_eq!(note.starts_with("Heavy: "), mb == 8192, "{mb}: {note}");
        }
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().pack_memory, 8192, "and the other way");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().pack_memory, 0);
        // Precache Textures under it: On (the default, the owner 2026-11-18),
        // then Off; Pack Compression: Auto, Off, On and round; Rebuild Pack
        // Cache: Rebuild, the cache (none in a test) said beside Back
        goto!(PACK_PRECACHE);
        assert_eq!((w.item, value_text(&vui, PACK_PRECACHE)), (PACK_PRECACHE, Some(wide(vui.words.get(551, vui.language)))), "Precache Textures, On");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert!(!settings::client().pack_precache);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::client().pack_precache, "two values");
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, value_text(&vui, PACK_COMPRESS)), (PACK_COMPRESS, Some(wide("Auto"))));
        for (v, text) in [(1, "Off"), (2, "On"), (0, "Auto")] {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::client().pack_compress, value_text(&vui, PACK_COMPRESS)), (v, Some(wide(text))));
        }
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::client().pack_compress, 2, "and the other way");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        goto!(PACK_REBUILD);
        assert_eq!((w.item, value_text(&vui, PACK_REBUILD)), (PACK_REBUILD, Some(wide("Rebuild"))), "Rebuild Pack Cache, the page's last");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Cache: 0 MB on disk"));
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert_eq!((cues.last(), w.page_note(w.cat.unwrap()).as_deref()), (Some(&11), Some("Press again to rebuild")), "the first press asks for a second");
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert_eq!(cues.last(), Some(&8), "rebuilt");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Cache: 0 MB on disk"), "and asks no more");
        goto!(51);
        assert_eq!(w.item, 51, "Dump Textures");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::client().dump_textures, "either way turns it over");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("0 dumped"), "how many dumped, beside Back");
        // Texture Folder: Open; with no folder here (a test's), nothing to
        // show, sound 9, by either way or ✕
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, cues.last()), (55, Some(&11)), "Texture Folder");
        assert_eq!(value_text(&vui, 55), Some(wide("Open")));
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("No folder here"), "where it is, beside Back");
        for k in [key::RIGHT, key::LEFT, key::CROSS] {
            press(&mut w, &mut o, k, &mut cues);
            assert_eq!(cues.last(), Some(&9), "none to show ({k})");
        }
        assert!(crate::texpack::testing::shown().is_empty());
        // Map & Quests: the Map, Minimap, Town Map First, Camp & Coach
        // Markers, the Quest Helper and Quest Tracker, each On then Off, one
        // moving no other (each reached on its page); Map Pointer Facing then
        // Camera, moving none of them
        for (item, on) in [(41, settings::map as fn() -> bool), (42, settings::minimap), (TOWN_MAP, settings::town_map), (FINDER_BUTTON, || settings::client().finder_button), (43, settings::map_markers), (44, settings::quest_helper), (45, settings::quest_tracker)] {
            goto!(item);
            assert_eq!(w.item, item, "{}", label_of(item));
            assert!(on(), "{}: on by default", label_of(item));
            assert_eq!(value_text(&vui, item), Some(wide(vui.words.get(551, vui.language))), "{}: On, the game's word", label_of(item));
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((on(), cues.last()), (false, Some(&11)), "{}: off", label_of(item));
            assert_eq!(value_text(&vui, item), Some(wide(vui.words.get(552, vui.language))));
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert!(on(), "{}: and back, two values", label_of(item));
        }
        {
            use crate::map::Pointer;
            goto!(87);
            assert_eq!(w.item, 87, "Map Pointer");
            assert_eq!((settings::map_pointer(), value_text(&vui, 87)), (Pointer::Facing, Some(wide("Facing"))), "Facing by default");
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::map_pointer(), value_text(&vui, 87), cues.last()), (Pointer::Camera, Some(wide("Camera")), Some(&11)), "Camera");
            assert!(settings::map() && settings::minimap(), "Map Pointer moves no other row");
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!(settings::map_pointer(), Pointer::Facing, "and back: two values");
        }
        goto!(43);
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, cues.last()), (43, Some(&9)), "Map's last row, Camp & Coach Markers");
        // Number Colors: the player's, the pet's and Damage Taken, each
        // Default (the game's colour, drawn as any value) then round the
        // palette either way, each drawn in its colour, one moving no other
        goto!(64);
        assert_eq!(w.item, 64, "Number Colors, Your Damage");
        let last = crate::numcolor::PALETTE.len() as u8;
        for item in crate::numcolor::ITEMS.into_iter().filter(|i| !matches!(i, 80 | 81)) {
            goto!(item);
            let row = crate::numcolor::row_of_item(item).unwrap();
            assert_eq!((w.item, label_of(item)), (item, crate::numcolor::LABELS[row]));
            assert_eq!(settings::number_colors(), crate::numcolor::DEFAULTS, "{}: every row as it came", label_of(item));
            assert_eq!((value_text(&vui, item), value_paint(item)), (Some(wide("Default")), None), "{}: Default, drawn as any value", label_of(item));
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::number_colors()[row], cues.last()), (1, Some(&11)), "{}: on to the first colour", label_of(item));
            assert_eq!((value_text(&vui, item), value_paint(item)), (Some(wide("White")), Some([1.0; 4])), "{}: White, in white", label_of(item));
            assert_eq!(settings::number_colors().iter().zip(crate::numcolor::DEFAULTS).filter(|(c, d)| *c != d).count(), 1, "{}: no other row moved", label_of(item));
            press(&mut w, &mut o, key::LEFT, &mut cues);
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!(settings::number_colors()[row], last, "{}: left of Default, the last", label_of(item));
            assert_eq!(value_text(&vui, item), Some(wide("Gray")));
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!(settings::number_colors()[row], 0, "{}: and round to Default", label_of(item));
        }
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.row, cues.last()), (6, Some(&9)), "Number Colors' last row: Damage Taken (the merc's two on Mercenaries)");
        // Merc Colors: Merc Damage Light Blue and Merc Heals Purple as they
        // come (the owner, petition 1613: distinct from the player's own
        // without a pick), each drawn in its colour, then round the palette,
        // Default the game's
        goto!(80);
        assert_eq!((w.item, w.row), (80, 1), "Mercenaries > Numbers & DPS Meter, Merc Damage under Mercenary Numbers");
        for (k, (item, start, next)) in [(80, "Light Blue", "Cyan"), (81, "Purple", "Blue")].into_iter().enumerate() {
            let row = 6 + k;
            assert_eq!((w.item, label_of(item)), (item, crate::numcolor::LABELS[row]));
            assert_eq!(settings::number_colors(), crate::numcolor::DEFAULTS, "{}: as it came", label_of(item));
            assert_eq!(value_text(&vui, item), Some(wide(start)), "{}: {start} by default", label_of(item));
            assert!(value_paint(item).is_some(), "{}: drawn in its colour", label_of(item));
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((value_text(&vui, item), cues.last()), (Some(wide(next)), Some(&11)), "{}: on to the next", label_of(item));
            for _ in 0..crate::numcolor::PALETTE.len() - crate::numcolor::DEFAULTS[row] as usize {
                press(&mut w, &mut o, key::RIGHT, &mut cues);
            }
            assert_eq!((settings::number_colors()[row], value_paint(item)), (0, None), "{}: round to Default, the game's", label_of(item));
            assert_eq!(value_text(&vui, item), Some(wide("Default")));
            for _ in 0..crate::numcolor::DEFAULTS[row] {
                press(&mut w, &mut o, key::RIGHT, &mut cues);
            }
            assert_eq!(settings::number_colors()[row], crate::numcolor::DEFAULTS[row], "{}: and back", label_of(item));
            press(&mut w, &mut o, key::DOWN, &mut cues);
        }
        assert_eq!((w.row, w.item, cues.last()), (3, DPS_HIDE_MERCS, Some(&11)), "the merc's colours, then Hide in DPS Meter");
        // Combat: the DPS Meter Off then On, what it shows Fight then Overall,
        // and Reset DPS Meter asking the meter's reset either way, as ✕ does
        goto!(70);
        assert_eq!(w.item, 70, "Combat, the DPS Meter");
        assert!(!settings::dps_meter(), "off by default");
        assert_eq!(value_text(&vui, 70), Some(wide(vui.words.get(552, vui.language))), "Off, the game's word");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::dps_meter(), cues.last()), (true, Some(&11)), "on");
        assert_eq!(value_text(&vui, 70), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::dps_meter(), "and back: two values");
        goto!(71);
        assert_eq!(w.item, 71, "DPS Meter Shows");
        assert_eq!((settings::dps_view(), value_text(&vui, 71)), (crate::dpsmeter::View::Fight, Some(wide("Fight"))), "the fight by default");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::dps_view(), value_text(&vui, 71), cues.last()), (crate::dpsmeter::View::Overall, Some(wide("Overall")), Some(&11)), "Overall");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!(settings::dps_view(), crate::dpsmeter::View::Fight, "and back: two values");
        // DPS Meter Columns (Heirloom petition 3030): the DPS alone by default,
        // round three values; DPS Meter Sort round those the columns show
        {
            use crate::dpsmeter::{Columns, Metric};
            press(&mut w, &mut o, key::DOWN, &mut cues);
            assert_eq!((w.item, value_text(&vui, DPS_COLUMNS)), (DPS_COLUMNS, Some(wide("DPS"))), "DPS Meter Columns, the DPS alone");
            press(&mut w, &mut o, key::DOWN, &mut cues);
            assert_eq!((w.item, value_text(&vui, DPS_SORT)), (DPS_SORT, Some(wide("DPS"))), "DPS Meter Sort, by damage");
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!(settings::client().dps_sort, Metric::Damage, "the DPS alone: nothing else to sort by");
            press(&mut w, &mut o, key::UP, &mut cues);
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::dps_columns(), value_text(&vui, DPS_COLUMNS), cues.last()), (Columns::Hps, Some(wide("DPS + HPS")), Some(&11)));
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::dps_columns(), value_text(&vui, DPS_COLUMNS)), (Columns::All, Some(wide("DPS + HPS + Power"))));
            press(&mut w, &mut o, key::DOWN, &mut cues);
            for want in [Metric::Healing, Metric::Power, Metric::Damage] {
                press(&mut w, &mut o, key::RIGHT, &mut cues);
                assert_eq!((settings::dps_sort(), value_text(&vui, DPS_SORT)), (want, Some(wide(want.name()))));
            }
            press(&mut w, &mut o, key::LEFT, &mut cues);
            assert_eq!(settings::dps_sort(), Metric::Power, "left: back round");
            press(&mut w, &mut o, key::UP, &mut cues);
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::dps_columns(), value_text(&vui, DPS_COLUMNS)), (Columns::Taken, Some(wide("DPS + Taken"))), "then the damage taken");
            press(&mut w, &mut o, key::RIGHT, &mut cues);
            assert_eq!((settings::dps_columns(), settings::dps_sort(), value_text(&vui, DPS_SORT)), (Columns::Dps, Metric::Damage, Some(wide("DPS"))), "round to the DPS alone: by damage");
            assert_eq!(w.page_note(w.cat.unwrap()), None, "no note off a server");
            w.meter_heal_note = Some("This server's meter counts damage alone".into());
            assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("This server's meter counts damage alone"), "on the columns' row");
            w.meter_heal_note = None;
            press(&mut w, &mut o, key::DOWN, &mut cues);
        }
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!(w.item, DPS_LINES, "DPS Meter Sort, then Lines (the merc's two on Mercenaries since 2026-12-09)");
        // Hide in DPS Meter and Own DPS Meter Rows, on Mercenaries > Numbers
        // & DPS Meter, turned as they were on the meter's page
        goto!(DPS_HIDE_MERCS);
        assert_eq!(w.item, DPS_HIDE_MERCS);
        assert!(!settings::client().dps_hide_mercenary);
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert!(settings::client().dps_hide_mercenary);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().dps_hide_mercenary);
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!(w.item, DPS_MERC_ROWS);
        assert!(!settings::client().dps_merc_rows, "Own DPS Meter Rows: off by default");
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert!(settings::client().dps_merc_rows);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::client().dps_merc_rows);
        goto!(DPS_LINES);
        assert_eq!((w.item, value_text(&vui, DPS_LINES), settings::client().dps_lines), (DPS_LINES, Some(wide("All")), 0), "DPS Meter Lines: All by default");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::client().dps_lines, value_text(&vui, DPS_LINES)), (5, Some(wide("5"))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert_eq!((settings::client().dps_lines, value_text(&vui, DPS_LINES)), (25, Some(wide("25"))), "left: round to 25");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().dps_lines, 0, "and back to All");
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, value_text(&vui, 72)), (72, Some(wide("Reset"))), "Reset DPS Meter");
        assert!(!crate::dpsmeter::take_reset(), "none asked yet");
        for k in [key::RIGHT, key::LEFT, key::CROSS] {
            press(&mut w, &mut o, k, &mut cues);
            assert_eq!((crate::dpsmeter::take_reset(), cues.last()), (false, Some(&11)), "the first press asks ({k})");
            press(&mut w, &mut o, k, &mut cues);
            assert_eq!((crate::dpsmeter::take_reset(), cues.last()), (true, Some(&8)), "a reset asked ({k}), its sound");
        }
        // moved off and back: asked again
        press(&mut w, &mut o, key::CROSS, &mut cues);
        press(&mut w, &mut o, key::UP, &mut cues);
        press(&mut w, &mut o, key::DOWN, &mut cues);
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert!(!crate::dpsmeter::take_reset(), "the row left: the first press put down");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Press again to reset"), "armed again");
        press(&mut w, &mut o, key::UP, &mut cues);
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!(w.page_note(w.cat.unwrap()), None, "no note off a server");
        w.meter_note = Some("This server keeps no meter".into());
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("This server keeps no meter"), "a server that keeps none said");
        // Auto-Cast On by default (no slot is auto until marked), Auto Target
        // Off by default (`autocast`), each two values
        goto!(78);
        assert_eq!(w.item, 78, "Auto-Cast");
        assert!(settings::auto_cast(), "on by default");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::auto_cast(), cues.last()), (false, Some(&11)), "off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::auto_cast(), "and back");
        // Auto-Cast Group Heals On by default (petition 3915), two values
        goto!(AUTO_HEAL_GROUP);
        assert_eq!(w.item, AUTO_HEAL_GROUP, "Auto-Cast Group Heals");
        assert!(settings::auto_heal_group(), "on by default");
        assert_eq!(value_text(&vui, AUTO_HEAL_GROUP), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::auto_heal_group(), cues.last()), (false, Some(&11)), "off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::auto_heal_group(), "and back");
        goto!(79);
        assert_eq!(w.item, 79, "Auto Target");
        assert!(!settings::auto_target(), "off by default");
        assert_eq!(value_text(&vui, 79), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::auto_target(), cues.last()), (true, Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::auto_target(), "and back");
        // Auto Target Swap Off by default (petition 3921), two values
        goto!(AUTO_TARGET_SWAP);
        assert_eq!(w.item, AUTO_TARGET_SWAP, "Auto Target Swap");
        assert!(!settings::auto_target_swap(), "off by default");
        assert_eq!(value_text(&vui, AUTO_TARGET_SWAP), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::auto_target_swap(), cues.last()), (true, Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::auto_target_swap(), "and back");
        // Weapon Swap Back Off by default (work board 1581), two values
        goto!(WEAPON_SWAP_BACK);
        assert_eq!(w.item, WEAPON_SWAP_BACK, "Weapon Swap Back");
        assert!(!settings::weapon_swap_back(), "off by default");
        assert_eq!(value_text(&vui, WEAPON_SWAP_BACK), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::weapon_swap_back(), cues.last()), (true, Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::weapon_swap_back(), "and back");
        // Auto Weapon Swap Off by default (jibrish, 2026-12-07), two values
        goto!(AUTO_WEAPON_SWAP);
        assert_eq!(w.item, AUTO_WEAPON_SWAP, "Auto Weapon Swap");
        assert!(!settings::auto_weapon_swap(), "off by default");
        assert_eq!(value_text(&vui, AUTO_WEAPON_SWAP), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::auto_weapon_swap(), cues.last()), (true, Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::auto_weapon_swap(), "and back");
        // Auto Loot Off by default (petition 3008), two values
        goto!(AUTO_LOOT);
        assert_eq!(w.item, AUTO_LOOT, "Auto Loot");
        assert!(!settings::auto_loot(), "off by default");
        assert_eq!(value_text(&vui, AUTO_LOOT), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::auto_loot(), cues.last()), (true, Some(&11)), "on");
        assert_eq!(value_text(&vui, AUTO_LOOT), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::auto_loot(), "and back");
        // Attack With Abilities Off by default (petition 3015), two values
        goto!(ATTACK_ABILITIES);
        assert_eq!(w.item, ATTACK_ABILITIES, "Attack With Abilities");
        assert!(!settings::attack_abilities(), "off by default");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::attack_abilities(), cues.last()), (true, Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::attack_abilities(), "and back");
        // Buff Timers On by default (petition 2924), two values
        goto!(BUFF_TIMERS);
        assert_eq!(w.item, BUFF_TIMERS, "Buff Timers");
        assert!(settings::buff_timers(), "on by default");
        assert_eq!(value_text(&vui, BUFF_TIMERS), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::buff_timers(), value_text(&vui, BUFF_TIMERS), cues.last()), (false, Some(wide(vui.words.get(552, vui.language))), Some(&11)), "off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::buff_timers(), "and back");
        // Stat Window Off by default (petition 2925), two values
        goto!(STAT_WINDOW);
        assert_eq!(w.item, STAT_WINDOW, "Stat Window");
        assert!(!settings::stat_window(), "off by default");
        assert_eq!(value_text(&vui, STAT_WINDOW), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::stat_window(), value_text(&vui, STAT_WINDOW), cues.last()), (true, Some(wide(vui.words.get(551, vui.language))), Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::stat_window(), "and back");
        // Item Slot Icons Item by default (petitions 2926, 2928), two values
        goto!(ITEM_ICONS);
        assert_eq!(w.item, ITEM_ICONS, "Item Slot Icons");
        assert!(settings::item_icons(), "Item by default");
        assert_eq!(value_text(&vui, ITEM_ICONS), Some(wide("Item")));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::item_icons(), value_text(&vui, ITEM_ICONS), cues.last()), (false, Some(wide("Slot")), Some(&11)), "Slot");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::item_icons(), "and back");
        // A/D Keys Strafe by default (petition 2909), two values
        goto!(AD_KEYS);
        assert_eq!(w.item, AD_KEYS, "A/D Keys");
        assert!(!settings::ad_turn(), "Strafe by default");
        assert_eq!(value_text(&vui, AD_KEYS), Some(wide("Strafe")));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::ad_turn(), value_text(&vui, AD_KEYS), cues.last()), (true, Some(wide("Turn")), Some(&11)), "Turn");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::ad_turn(), "and back");
        // HUD Scale in the Controller interface (petition 2912): its own
        // scale, 100 by default, in steps of 5, the PC's left as it was
        goto!(HUD_SCALE);
        assert_eq!((w.item, settings::pc_mode()), (HUD_SCALE, false), "HUD Scale, Controller");
        assert_eq!(slider_at(HUD_SCALE).and_then(|s| s.1), Some(100));
        press(&mut w, &mut o, key::LEFT, &mut cues);
        let c = settings::client();
        assert_eq!((c.controller_hud_scale, c.hud_scale, c.display_ui().hud_scale, cues.last()), (95, 100, 95, Some(&11)), "smaller");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().controller_hud_scale, 100, "and back");
        // Nameplate Size in the Controller interface too (petition 2908, the
        // owner's of 2026-11-24): its own, down to 30, the PC's left as it was
        goto!(NAMEPLATE_SCALE);
        assert_eq!((w.item, settings::pc_mode()), (NAMEPLATE_SCALE, false), "Nameplate Size, Controller");
        assert_eq!(slider_at(NAMEPLATE_SCALE).and_then(|s| s.1), Some(100));
        for _ in 0..20 {
            press(&mut w, &mut o, key::LEFT, &mut cues);
        }
        let c = settings::client();
        assert_eq!((c.controller_nameplate_scale, c.nameplate_scale, c.display_ui().nameplate_scale, cues.last()), (30, 100, 30, Some(&9)), "30 at the least, the end's sound");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!(settings::client().controller_nameplate_scale, 35);
        for _ in 0..13 {
            press(&mut w, &mut o, key::RIGHT, &mut cues);
        }
        assert_eq!(settings::client().controller_nameplate_scale, 100, "and back");
        // the numbers' sizes (petition 3807): each its own slider, 50 to 200
        // by tens, sound 11 a step and 9 at either end, no other row moved
        for (row, item) in crate::numsize::ITEMS.into_iter().enumerate() {
            goto!(item);
            assert_eq!((w.item, slider_at(item)), (item, Some((1.0 / 3.0, Some(100)))), "{}: the game's", label_of(item));
            for (k, n, end) in [(key::LEFT, 5, 50u8), (key::RIGHT, 15, 200)] {
                for _ in 0..n {
                    press(&mut w, &mut o, k, &mut cues);
                }
                let mut want = [100; crate::numsize::ROWS];
                want[row] = end;
                assert_eq!((settings::number_sizes(), cues.last()), (want, Some(&11)), "{}: all the way", label_of(item));
                press(&mut w, &mut o, k, &mut cues);
                assert_eq!((settings::number_sizes(), cues.last()), (want, Some(&9)), "{}: no further", label_of(item));
            }
            for _ in 0..10 {
                press(&mut w, &mut o, key::LEFT, &mut cues);
            }
            assert_eq!(settings::number_sizes(), [100; crate::numsize::ROWS], "{}: and back", label_of(item));
        }
        // R2 Channel Switch Off by default (the server owner, 2026-11-18), two values
        goto!(R2_CHANNELS);
        assert_eq!(w.item, R2_CHANNELS, "R2 Channel Switch");
        assert!(!settings::r2_channels(), "off by default");
        assert_eq!(value_text(&vui, R2_CHANNELS), Some(wide(vui.words.get(552, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::r2_channels(), cues.last()), (true, Some(&11)), "on");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(!settings::r2_channels(), "and back");
        // Chat: Item Links On by default, then Off and back (the petition 1463's
        // toggle), the page saying where the server has none
        goto!(73);
        assert_eq!(w.item, 73, "Chat, Item Links");
        assert!(settings::item_links(), "on by default");
        assert_eq!(value_text(&vui, 73), Some(wide(vui.words.get(551, vui.language))), "On, the game's word");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::item_links(), cues.last()), (false, Some(&11)), "off");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::item_links(), "and back: two values");
        assert_eq!(w.page_note(w.cat.unwrap()), None, "no note off a server");
        w.links_note = Some("This server has no item links".into());
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("This server has no item links"));
        // HUD Layout (`hudlayout`): Move HUD Off, then On and back by left,
        // right and ✕, its note while on; Reset HUD putting every piece back
        // by any of them, kept, with its own sound
        crate::hudlayout::testing_reset();
        goto!(76);
        assert_eq!(w.item, 76, "HUD Layout, Move HUD");
        assert!(!crate::hudlayout::unlocked(), "off by default");
        assert_eq!(value_text(&vui, 76), Some(wide(vui.words.get(552, vui.language))));
        assert_eq!(w.page_note(w.cat.unwrap()), None, "no note while off");
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((crate::hudlayout::unlocked(), cues.last()), (true, Some(&11)), "on");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Leave the menu and drag the pieces; the minimap's corner resizes it"));
        press(&mut w, &mut o, key::CROSS, &mut cues);
        assert!(!crate::hudlayout::unlocked(), "✕ turns it too");
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, value_text(&vui, HUD_SAVE)), (HUD_SAVE, Some(wide("New Layout"))), "Save HUD Layout");
        assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Saves the HUD as it is now"));
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, value_text(&vui, HUD_PROFILE)), (HUD_PROFILE, Some(wide("None saved"))), "Load HUD Layout");
        press(&mut w, &mut o, key::DOWN, &mut cues);
        assert_eq!((w.item, value_text(&vui, 77)), (77, Some(wide("Reset"))), "Reset HUD Layout");
        for k in [key::RIGHT, key::LEFT, key::CROSS] {
            testing::put("hud.opt", b"chat l 1 t 1\n");
            crate::hudlayout::testing_reset();
            assert!(crate::hudlayout::layout().get(crate::hudlayout::Piece::Chat).is_some(), "the control: moved");
            press(&mut w, &mut o, k, &mut cues);
            assert!(crate::hudlayout::layout().get(crate::hudlayout::Piece::Chat).is_some(), "the first press asks ({k})");
            assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some("Press again to reset"));
            press(&mut w, &mut o, k, &mut cues);
            assert_eq!(crate::hudlayout::layout(), Default::default(), "every piece back ({k})");
            assert_eq!((testing::kept("hud.opt"), cues.last()), (Some(Vec::new()), Some(&8)), "kept so, its sound ({k})");
        }
        // Minimap Scroll Frame (Map's since 2026-12-07): On by default, Off
        // and back, moving no other
        goto!(91);
        assert_eq!(w.item, 91, "Minimap Scroll Frame, on Map");
        assert!(settings::minimap_scroll(), "on by default");
        assert_eq!(value_text(&vui, 91), Some(wide(vui.words.get(551, vui.language))));
        press(&mut w, &mut o, key::RIGHT, &mut cues);
        assert_eq!((settings::minimap_scroll(), cues.last()), (false, Some(&11)), "off");
        assert!(settings::minimap() && !crate::hudlayout::unlocked(), "moving no other row");
        press(&mut w, &mut o, key::LEFT, &mut cues);
        assert!(settings::minimap_scroll(), "and back: two values");
        // Triangle: Map & Quests' menu, the folders, the menu, then closed
        // with every setting put back
        press(&mut w, &mut o, key::TRIANGLE, &mut cues);
        assert_eq!((w.grp, w.cat), (Some(3), None), "Map & Quests' menu");
        press(&mut w, &mut o, key::TRIANGLE, &mut cues);
        assert_eq!((w.grp, w.grp_sel), (None, 3), "the folders, Map & Quests lit");
        press(&mut w, &mut o, key::TRIANGLE, &mut cues);
        assert_eq!((w.page, w.sel), (-1, 3), "the menu, on Extended");
        press(&mut w, &mut o, key::TRIANGLE, &mut cues);
        assert_eq!(settings::client(), settings::ClientOptions::default());
        assert_eq!(testing::kept("client.opt"), None, "nothing kept yet");
        // again, and saved this time, Auto Attack with it; each page reached
        // by its place in its folder's menu, so a page added elsewhere moves
        // nothing here
        w.open(&vui, &NullRaster, &o);
        let place = |path: &[&str], name: &str| entries(path).iter().position(|e| e.name() == name).unwrap();
        let downs = |n: usize| std::iter::repeat_n(key::DOWN, n);
        let (display, world, gameplay) = (place(&["Graphics"], "Display"), place(&["Graphics"], "World"), top_folders().iter().position(|&f| f == "Gameplay").unwrap());
        let (brightness, turn) = (DISPLAY.iter().position(|&i| i == 13).unwrap(), place(&["Gameplay"], "Camera"));
        let keys: Vec<i32> = [key::DOWN, key::CROSS, key::RIGHT, key::TRIANGLE, key::DOWN, key::DOWN, key::CROSS]
            .into_iter()
            // Graphics > Display (past Preset): Brightness a step down
            .chain([key::CROSS])
            .chain(downs(display))
            .chain([key::CROSS])
            .chain(downs(brightness))
            .chain([key::LEFT, key::TRIANGLE])
            // Graphics > World: Fog (its first row) a step down
            .chain(downs(world - display))
            .chain([key::CROSS, key::LEFT, key::TRIANGLE, key::TRIANGLE])
            // Gameplay > Camera: third person a step up, first person a step down
            .chain(downs(gameplay))
            .chain([key::CROSS])
            .chain(downs(turn))
            .chain([key::CROSS, key::DOWN, key::RIGHT, key::DOWN, key::LEFT, key::TRIANGLE, key::TRIANGLE, key::TRIANGLE])
            // Save Changes (past Controls and Macros), Yes
            .chain([key::DOWN, key::DOWN, key::DOWN, key::CROSS, key::LEFT, key::CROSS])
            .collect();
        for k in keys {
            press(&mut w, &mut o, k, &mut cues);
        }
        assert_eq!(w.save_count, 3, "Saving... (one frame drawn)");
        for _ in 0..3 {
            w.draw(&vui, &mut NullRaster, &o, &mut ups);
        }
        let kept = String::from_utf8(testing::kept("client.opt").unwrap()).unwrap();
        assert_eq!(kept, "lod=on\nbrightness=4\ncamera_distance=11\ncamera_turn=125\nfirst_person_turn=75\nfog=4\n");
        assert_eq!(GameOptions::from_card(&testing::kept("game.opt").unwrap()).unwrap().auto_attack, 1);
        testing::reset(false);
    }

    /// Output Device goes round the system default and the devices the
    /// system lists, either way; a device chosen but not listed now (not
    /// connected) stays in the round while it is the choice, after them, so
    /// a step off it either way lands on a neighbour (the control: a round of
    /// the listed alone would find no place for it and start from the
    /// default).
    #[test]
    fn output_device_goes_round_the_listed_devices() {
        use crate::settings::DeviceName;
        let (sp, tv) = ("Speakers (Realtek(R) Audio)", "LG TV SSCR2 (NVIDIA High Definition Audio)");
        let names = vec![sp.to_string(), tv.to_string()];
        let mut c = ClientOptions::default();
        let name = |c: &ClientOptions| c.output.map(|d| d.as_str().to_string());
        step_output(&mut c, &names, 1);
        assert_eq!(name(&c).as_deref(), Some(sp));
        step_output(&mut c, &names, 1);
        assert_eq!(name(&c).as_deref(), Some(tv));
        step_output(&mut c, &names, 1);
        assert_eq!(c.output, None, "round to the system default");
        step_output(&mut c, &names, -1);
        assert_eq!(name(&c).as_deref(), Some(tv), "and the other way");
        // a device chosen and not connected now: after the listed ones
        let h = "Headphones (2- Arctis 7 Game)";
        c.output = Some(DeviceName::new(h));
        step_output(&mut c, &names, -1);
        assert_eq!(name(&c).as_deref(), Some(tv), "left of it, the last listed");
        c.output = Some(DeviceName::new(h));
        step_output(&mut c, &names, 1);
        assert_eq!(c.output, None, "right of it, round to the start");
        // nothing listed (a page, or the system says nothing): the default
        let mut d = ClientOptions::default();
        step_output(&mut d, &[], 1);
        assert_eq!(d.output, None);
    }

    /// Extended opens on its folders (jibrish, 2026-12-07): Graphics, HUD,
    /// Chat, Map & Quests, Combat, Gameplay, Touch Screen (once a touch
    /// screen is used) and System, a window as the options menu's with its
    /// bottom where that one's is, titled Extended. Each folder opens its
    /// menu, titled with it; a page there opens on its first row, titled
    /// with its name (over its folder's menu) or the folder's and its own (a
    /// long page, in the menu's place); a folder in it (Combat's Damage
    /// Numbers, marked " >") opens its own menu titled "Combat > Damage
    /// Numbers". Down walks a page's rows in the table's order; Triangle goes
    /// back a step at a time, the entry left still lit, then to the menu on
    /// Extended, then closed. (Planted: a Back from a page straight to the
    /// folders, or a page opening on the one before.)
    /// Extended's Search (the owner's of 2026-12-14): the first menu's last
    /// row opens the edit box, which takes the keyboard (the options say so,
    /// `typing`); the words typed list the rows that hold them, the row whose
    /// own label does first; ✕ on one opens its page on it, folders and all,
    /// and Back walks up from there as from any page. Back from the list is
    /// the first menu; Escape in the edit box lists nothing. Words in no row
    /// say so, and ✕ on that line does nothing (the control).
    #[test]
    fn search_finds_a_row_and_opens_its_page_on_it() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 3;
        let mut press = |w: &mut WndOptions, k: i32, cues: &mut Vec<i32>| {
            w.key(&vui, &mut r, &mut o, k, 0, cues, &mut ups);
            w.draw(&vui, &mut NullRaster, &GameOptions::default(), &mut ups);
        };
        press(&mut w, key::CROSS, &mut cues);
        let tops = top_folders();
        assert_eq!(w.window4.rows, tops.len() as i32 + 4, "the folders and Search");
        for _ in 0..tops.len() {
            press(&mut w, key::DOWN, &mut cues);
        }
        assert_eq!(w.grp_sel, tops.len() as i32, "Search, after the folders");
        press(&mut w, key::DOWN, &mut cues);
        assert_eq!((w.grp_sel, cues.last()), (tops.len() as i32, Some(&9)), "the last row");
        press(&mut w, key::CROSS, &mut cues);
        assert!(w.typing(), "the edit box has the keys");
        for c in "hd MAP".chars() {
            press(&mut w, c as i32, &mut cues);
        }
        press(&mut w, 13, &mut cues);
        assert!(!w.typing() && w.search.open, "listed");
        let (c, item) = w.search.results[0];
        assert_eq!((item, category(c).name), (MAP_HD, "Map"), "HD Map first: {:?}", search_lines(&w.search.results));
        press(&mut w, key::CROSS, &mut cues);
        assert!(!w.search.open);
        assert_eq!((w.cat, w.item), (Some(c), MAP_HD), "its page, on it");
        assert_eq!(w.path(), ["Map & Quests"], "in its folder");
        press(&mut w, key::TRIANGLE, &mut cues);
        assert_eq!((w.cat, w.grp.map(|g| tops[g])), (None, Some("Map & Quests")), "Back: its folder's menu");
        press(&mut w, key::TRIANGLE, &mut cues);
        assert_eq!(w.grp, None, "and the folders");
        // a row in another folder: that folder opened
        w.grp_sel = tops.len() as i32;
        press(&mut w, key::CROSS, &mut cues);
        for _ in 0..10 {
            press(&mut w, 8, &mut cues);
        }
        for ch in "feet".chars() {
            press(&mut w, ch as i32, &mut cues);
        }
        press(&mut w, 13, &mut cues);
        let (c, item) = w.search.results[0];
        assert_eq!(item, FEET_ON_SLOPES);
        press(&mut w, key::CROSS, &mut cues);
        assert_eq!((w.cat, w.item), (Some(c), FEET_ON_SLOPES));
        assert_eq!(w.window2.title.chars(), wide(&titled(&w.path(), category(c).name)), "titled where it is");
        // Back from the list: the folders; Escape in the edit box: no list
        while w.grp.is_some() {
            press(&mut w, key::TRIANGLE, &mut cues);
        }
        assert_eq!((w.page, w.grp), (3, None));
        w.grp_sel = tops.len() as i32;
        press(&mut w, key::CROSS, &mut cues);
        press(&mut w, 13, &mut cues);
        assert!(w.search.open, "the words kept, listed again");
        press(&mut w, key::TRIANGLE, &mut cues);
        assert!(!w.search.open && w.grp.is_none(), "Back: the folders");
        press(&mut w, key::CROSS, &mut cues);
        press(&mut w, 27, &mut cues);
        assert!(!w.typing() && !w.search.open, "Escape: nothing listed");
        // the control: words in no row
        press(&mut w, key::CROSS, &mut cues);
        for ch in "zzqx".chars() {
            press(&mut w, ch as i32, &mut cues);
        }
        press(&mut w, 13, &mut cues);
        assert!(w.search.results.is_empty() && w.search.open);
        assert_eq!(search_lines(&w.search.results), ["Nothing matches: try other words"]);
        press(&mut w, key::CROSS, &mut cues);
        assert_eq!((w.search.open, cues.last()), (true, Some(&9)), "nothing to open");
    }

    #[test]
    fn pc_cursor_from_the_mouse_and_keys() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings;
        settings::testing::reset(false);
        let mouse = CATEGORIES.iter().position(|c| c.name == "Mouse").unwrap();
        assert!(!page_shown(mouse));
        assert!(search_rows("cursor").is_empty());
        settings::set_ui_mode(true).unwrap();
        assert!(page_shown(mouse));
        for &item in category(mouse).items {
            assert_eq!(path_of(item).as_deref(), Some("Extended > HUD > Mouse"));
            assert!(search_rows(label_of(item)).contains(&(mouse, item)));
        }
        let vui = vui();
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        w.open(&vui, &NullRaster, &o);
        w.sel = 3;
        let press = |w: &mut WndOptions, o: &mut GameOptions, k| {
            w.key(&vui, &mut NullRaster, o, k, 0, &mut Vec::new(), &mut Vec::new());
            w.draw(&vui, &mut NullRaster, o, &mut Vec::new());
        };
        let click = |w: &mut WndOptions, o: &mut GameOptions, hit| {
            let point = w.hits.middle_of(hit).unwrap();
            // All keys from a click may arrive in the same frame.
            for k in w.point(point) {
                w.key(&vui, &mut NullRaster, o, k, 0, &mut Vec::new(), &mut Vec::new());
            }
            w.draw(&vui, &mut NullRaster, o, &mut Vec::new());
        };
        press(&mut w, &mut o, key::CROSS);
        go(&mut w, &vui, &mut o, "Mouse");
        assert_eq!(value_text(&vui, pc_cursor::SYSTEM), Some(wide("Selected")));
        assert_eq!(slider_at(CURSOR_SIZE).unwrap().1, Some(20));
        for (row, name) in [(1, "Qeynos Crest"), (2, "Faydark Leaf"), (3, "Neriak Fang"), (4, "Menu Arrow"), (0, "System")] {
            click(&mut w, &mut o, LABEL + (row % 3) * HIT_ROWS + row);
            assert_eq!(settings::client().pc_cursor.name(), name);
            for item in pc_cursor::SYSTEM..=pc_cursor::ARROW {
                let state = if label_of(item) == name { "Selected" } else { "Select" };
                assert_eq!(value_text(&vui, item), Some(wide(state)));
            }
        }
        click(&mut w, &mut o, LABEL + HIT_ROWS + 5);
        assert_eq!(w.item, CURSOR_SIZE);
        assert!(w.page_note(mouse).unwrap().contains("custom cursors"));
        assert_eq!(slider_at(CURSOR_SIZE), Some((0.0, Some(16))));
        press(&mut w, &mut o, key::LEFT);
        assert_eq!(slider_at(CURSOR_SIZE), Some((0.0, Some(16))));
        press(&mut w, &mut o, key::UP);
        press(&mut w, &mut o, key::CROSS);
        assert_eq!(settings::client().pc_cursor.name(), "Menu Arrow");
        assert_eq!(settings::client().pc_cursor.pixels(), 16);
        click(&mut w, &mut o, LABEL + 2 * HIT_ROWS + 5);
        assert_eq!(w.page_note(mouse), None);
        assert_eq!(slider_at(CURSOR_SIZE).unwrap().1, Some(20));
        for n in [24, 28, 32, 40, 48, 64, 64] {
            press(&mut w, &mut o, key::RIGHT);
            assert_eq!(slider_at(CURSOR_SIZE).unwrap().1, Some(n));
        }
        assert_eq!(slider_at(CURSOR_SIZE), Some((1.0, Some(64))));
        assert_eq!(slider_unit(CURSOR_SIZE), " px");
        settings::testing::reset(false);
    }

    /// Search's words: every one in the row's label, page or folders, case
    /// aside; the rows whose own label holds them first; a long list says
    /// how many more.
    #[test]
    fn accessibility_controls_and_custom_swatches_work_from_extended() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::accessibility::{MODE, CONTRAST, FIRST_COLOR, FIRST_CUE, Cue};
        use crate::settings;
        settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        w.open(&vui, &r, &o);
        w.sel = 3;
        let mut press = |w: &mut WndOptions, o: &mut GameOptions, k| {
            w.key(&vui, &mut r, o, k, 0, &mut Vec::new(), &mut Vec::new());
            w.draw(&vui, &mut NullRaster, o, &mut Vec::new());
        };
        press(&mut w, &mut o, key::CROSS);
        go(&mut w, &vui, &mut o, "Color Vision");
        assert_eq!(w.item, MODE);
        assert_eq!(value_text(&vui, MODE), Some(wide("Off")));
        assert_eq!(path_of(MODE).as_deref(), Some("Extended > Accessibility > Color Vision"));
        for label in ["Protanopia", "Deuteranopia", "Tritanopia", "Custom", "Off"] {
            press(&mut w, &mut o, key::RIGHT);
            assert_eq!(value_text(&vui, MODE), Some(wide(label)));
        }
        press(&mut w, &mut o, key::DOWN);
        press(&mut w, &mut o, key::RIGHT);
        assert_eq!(w.item, CONTRAST);
        assert!(settings::client().vision.contrast);
        press(&mut w, &mut o, key::DOWN);
        press(&mut w, &mut o, key::LEFT);
        assert_eq!(w.item, FIRST_CUE);
        assert!(!settings::client().vision.cue(Cue::Con));
        go(&mut w, &vui, &mut o, "Name Tags");
        for (i, tag) in [Cue::Player, Cue::Npc, Cue::Pet, Cue::Merc, Cue::Pvp].into_iter().enumerate() {
            if i != 0 { press(&mut w, &mut o, key::DOWN); }
            assert_eq!(value_text(&vui, w.item), Some(wide("Auto")));
            assert_eq!(value_paint(w.item), None);
            assert!(settings::client().vision.cue(tag));
            press(&mut w, &mut o, key::LEFT);
            assert_eq!(value_text(&vui, w.item), Some(wide("Off")));
            assert!(!settings::client().vision.cue(tag));
            press(&mut w, &mut o, key::LEFT);
            assert_eq!(value_text(&vui, w.item), Some(wide("On")));
            assert!(settings::client().vision.cue(tag));
        }
        assert_eq!(value_text(&vui, MODE), Some(wide("Off")));
        go(&mut w, &vui, &mut o, "Custom Con Colors");
        let before = value_paint(FIRST_COLOR).unwrap();
        press(&mut w, &mut o, key::RIGHT);
        assert_eq!(value_text(&vui, MODE), Some(wide("Custom")));
        assert_ne!(value_paint(FIRST_COLOR), Some(before));
        assert_eq!(value_paint(FIRST_COLOR), settings::client().vision.color(crate::accessibility::Ink::RedCon));
        settings::testing::reset(false);
    }

    #[test]
    fn search_rows_hold_every_word() {
        crate::settings::testing::reset(false);
        let shadows = search_rows("SHADOWS");
        assert!(shadows.len() >= 3, "{:?}", search_lines(&shadows));
        assert!(shadows.iter().all(|&(c, i)| format!("{} {} {}", label_of(i), category(c).name, CATEGORIES[c].folder.join(" ")).to_lowercase().contains("shadows")));
        let first_page_only = shadows.iter().position(|&(_, i)| !label_of(i).to_lowercase().contains("shadows"));
        if let Some(k) = first_page_only {
            assert!(shadows[k..].iter().all(|&(_, i)| !label_of(i).to_lowercase().contains("shadows")), "the labels' first");
        }
        assert!(search_rows("   ").is_empty(), "no words");
        let both = search_rows("sun shadows");
        assert!(both.iter().all(|&(_, i)| label_of(i).to_lowercase().contains("sun") || category_of_item_name(i).contains("sun")));
        let many = search_rows("a");
        assert!(many.len() > SEARCH_MOST);
        let lines = search_lines(&many);
        assert_eq!(lines.len(), SEARCH_MOST + 1);
        assert_eq!(lines.last().unwrap(), &format!("{} more: add a word", many.len() - SEARCH_MOST));
    }

    fn category_of_item_name(item: i32) -> String {
        CATEGORIES.iter().filter(|c| c.items.contains(&item)).map(|c| format!("{} {}", c.name, c.folder.join(" ")).to_lowercase()).collect()
    }

    #[test]
    fn each_folder_and_page_opens_and_back_goes_up_a_step() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        assert!(!top_folders().contains(&"Touch Screen"), "no touch screen used: no Touch Screen");
        crate::touch::note_used();
        set_mercs_here(true);
        w.open(&vui, &r, &o);
        w.sel = 3;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        let tops = top_folders();
        assert_eq!(tops, ["Graphics", "HUD", "Chat", "Map & Quests", "Combat", "Gameplay", "Mercenaries", "Touch Screen", "System", "Accessibility"]);
        // the folders' window holds them and, a row clear, the legend
        assert_eq!((w.window4.rows, w.window4.title.chars()), (tops.len() as i32 + 4, wide(EXTENDED)), "the folders' window (and Search)");
        let bottom = |w: &Window| w.top_left()[1] + w.size[1];
        assert_eq!(bottom(&w.window4), bottom(&w.window), "its bottom where the menu's is (the title's menu under it in view)");
        let mut keys = |w: &mut WndOptions, k: i32, cues: &mut Vec<i32>| {
            w.key(&vui, &mut r, &mut o, k, 0, cues, &mut ups);
            w.draw(&vui, &mut NullRaster, &o, &mut ups);
        };
        // a page opened from where `w` is: its rows walked, Back to its menu
        let walk = |w: &mut WndOptions, c: usize, menu: &[&str], keys: &mut dyn FnMut(&mut WndOptions, i32, &mut Vec<i32>), cues: &mut Vec<i32>| {
            let cat = category(c);
            let long = page_entries(cat) > STANDARD_PAGE_ITEMS;
            assert_eq!((w.cat, w.row), (Some(c), 0), "{}: its page", cat.name);
            assert_eq!(w.window2.rows, menu_rows(page_entries(cat)), "{}: its window", cat.name);
            // (the Preset page as its entry names it, "Graphics: Custom")
            let want = if cat.name == PRESET_PAGE { preset_label(&crate::settings::client()) } else { titled(menu, cat.name) };
            assert_eq!(w.window2.title.chars(), wide(&want), "{}: titled where it is", cat.name);
            let mut seen = Vec::new();
            for _ in 0..cat.items.len() {
                seen.push(w.item);
                keys(w, key::DOWN, cues);
            }
            assert_eq!(seen, cat.items, "{}: its rows in order", cat.name);
            assert_eq!((w.row, cues.last()), (cat.items.len() as i32 - 1, Some(&9)), "{}: stopped at its last", cat.name);
            keys(w, key::TRIANGLE, cues);
            assert_eq!(w.cat, None, "{}: back to its menu", cat.name);
        };
        let mut pages = 0;
        for (g, &top) in tops.iter().enumerate() {
            assert_eq!((w.page, w.grp, w.grp_sel, w.cat), (3, None, g as i32, None), "{top}: on the folders");
            keys(&mut w, key::CROSS, &mut cues);
            let es = entries(&[top]);
            assert!(es.len() > 1 && es.len() <= FOLDER_MOST, "{top}: a short menu of its own");
            assert_eq!((w.grp, w.sub, w.cat, w.cat_sel), (Some(g), None, None, 0), "{top}: its menu");
            assert_eq!((w.window5.rows, w.window5.title.chars()), (es.len() as i32 + 3, wide(top)), "{top}: its menu's window, titled");
            assert_eq!(bottom(&w.window5), bottom(&w.window), "{top}: its bottom where the menu's is");
            assert!(w.window5.top_left()[1] > 24, "{top}: its title tab on the picture");
            for (k, &e) in es.iter().enumerate() {
                keys(&mut w, key::CROSS, &mut cues);
                match e {
                    Entry::Page(c) => {
                        walk(&mut w, c, &[top], &mut keys, &mut cues);
                        pages += 1;
                    }
                    Entry::Folder(f) => {
                        let inner = entries(&[top, f]);
                        assert_eq!((w.sub, w.sub_sel, w.cat), (Some(k), 0, None), "{f}: its menu");
                        assert_eq!((w.window6.rows, w.window6.title.chars()), (inner.len() as i32 + 3, wide(&format!("{top} > {f}"))), "{f}: its window, titled where it is");
                        assert_eq!(bottom(&w.window6), bottom(&w.window), "{f}: its bottom where the menu's is");
                        for (j, &e) in inner.iter().enumerate() {
                            let Entry::Page(c) = e else { panic!("{f}: a folder in a folder") };
                            keys(&mut w, key::CROSS, &mut cues);
                            walk(&mut w, c, &[top, f], &mut keys, &mut cues);
                            pages += 1;
                            assert_eq!((w.sub, w.sub_sel), (Some(k), j as i32), "{f}: back to its menu, the page still lit");
                            keys(&mut w, key::DOWN, &mut cues);
                        }
                        assert_eq!(cues.last(), Some(&9), "{f}: no page past its last");
                        keys(&mut w, key::TRIANGLE, &mut cues);
                    }
                }
                assert_eq!((w.page, w.grp, w.sub, w.cat, w.cat_sel), (3, Some(g), None, None, k as i32), "{}: back to {top}'s menu, it still lit", e.name());
                keys(&mut w, key::DOWN, &mut cues);
            }
            assert_eq!(cues.last(), Some(&9), "{top}: no entry past its last");
            keys(&mut w, key::TRIANGLE, &mut cues);
            assert_eq!((w.page, w.grp, w.grp_sel), (3, None, g as i32), "{top}: back to the folders, it still lit");
            keys(&mut w, key::DOWN, &mut cues);
        }
        assert_eq!(pages, (0..CATEGORIES.len()).filter(|&i| page_shown(i)).count(), "every listed page reached");
        assert_eq!((w.grp_sel, cues.last()), (tops.len() as i32, Some(&11)), "past the last folder, Search");
        keys(&mut w, key::DOWN, &mut cues);
        assert_eq!(cues.last(), Some(&9), "nothing past Search");
        assert!(!w.back(&mut cues), "the folders go back to the menu");
        assert_eq!((w.page, w.sel), (-1, 3));
        assert!(w.back(&mut cues), "and the menu closes");
    }

    /// Extended's names put together from two are each translated where they
    /// are joined, a chosen row lit between its glyphs among them. The
    /// control: joined first, "Combat > DPS Meter" and "Graphics: Custom" are
    /// nothing the pack has.
    #[test]
    fn joined_names_are_translated_in_parts() {
        let _l = lang::testing("xx", "u\tGraphics\tGrafik\nu\tCustom\tEigene\nu\tCombat\tKampf\nu\tDPS Meter\tDPS-Anzeige\nu\tDamage Numbers\tSchaden\nu\tExtended\tErweitert\n");
        assert_eq!((&*lang::text("Combat > DPS Meter"), &*lang::text("Graphics: Custom")), ("Combat > DPS Meter", "Graphics: Custom"), "the control");
        assert_eq!(titled(&["Combat"], "DPS Meter"), "Kampf > DPS-Anzeige");
        assert_eq!(entry_names(&[Entry::Page(0), Entry::Folder("Damage Numbers")]), ["Grafik: Eigene", "Schaden >"]);
        assert_eq!(lang::text("|qGraphics|w"), "|qGrafik|w");
        assert_eq!(path_of(70).as_deref(), Some("Erweitert > Kampf > DPS-Anzeige"));
    }

    /// No folder of this tree is a single page (`lone` would open it with
    /// its folder), titles name the folder a page is in, and a folder in a
    /// folder is marked as one.
    #[test]
    fn no_folder_is_one_page_and_titles_name_the_place() {
        // in this tree no folder has one page; the rule, on a made-up list
        assert_eq!(lone(&["Graphics"]), None);
        assert_eq!(lone(&["Combat", "Damage Numbers"]), None);
        crate::touch::note_used();
        set_mercs_here(true);
        assert!(CATEGORIES.iter().all(|c| entries(c.folder).len() > 1), "every folder a menu of its own");
        assert_eq!(titled(&["Combat"], "DPS Meter"), "Combat > DPS Meter");
        assert_eq!(titled(&[], "Extended"), "Extended");
        assert_eq!(entry_names(&[Entry::Page(1), Entry::Folder("Damage Numbers")]), ["Display", "Damage Numbers >"]);
        // the Preset page's: the preset the rows are, Custom when none
        crate::settings::testing::reset(false);
        assert_eq!(entry_names(&[Entry::Page(0)]), ["Graphics: Custom"]);
        crate::settings::set_client(crate::presets::Preset::Ultra.apply(crate::settings::client()));
        assert_eq!(entry_names(&[Entry::Page(0)]), ["Graphics: Ultra"]);
        crate::settings::testing::reset(false);
    }

    /// Each folder's pages and their rows, natively, in each interface (a
    /// page has no Texture Packs nor Display Mode and Multi-boxing a row
    /// less): sorted by what the player looks at, no
    /// folder lists more than `FOLDER_MOST` and no page more than nine rows
    /// but Chat Tabs' twelve.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn each_folder_holds_its_kind() {
        crate::settings::testing::reset(false);
        crate::touch::note_used();
        set_mercs_here(true);
        let of = |path: &[&str]| {
            entries(path)
                .into_iter()
                .map(|e| match e {
                    Entry::Page(c) => (CATEGORIES[c].name, category(c).items.iter().map(|&i| label_of(i)).collect::<Vec<_>>()),
                    Entry::Folder(f) => (f, Vec::new()),
                })
                .collect::<Vec<_>>()
        };
        let textures: Vec<&str> = if cfg!(target_os = "android") {
            vec!["Texture Packs", "Pack Memory", "Precache Textures", "Pack Compression", "Dump Textures", "Rebuild Pack Cache"]
        } else {
            vec!["Texture Packs", "Pack Memory", "Precache Textures", "Pack Compression", "Dump Textures", "Open Texture Folder", "Rebuild Pack Cache"]
        };
        for pc in [false, true] {
            crate::settings::set_ui_mode(pc).unwrap();
            // (a Ray Tracing page, where its rows have come, is
            // `lighting_rows_in_their_places`')
            assert_eq!(
                of(&["Graphics"]).into_iter().filter(|p| p.0 != "Ray Tracing").collect::<Vec<_>>(),
                vec![
                    ("Preset", vec!["Low", "Medium", "High", "Ultra", "Original"]),
                    ("Display", vec!["Display Mode", "Frame Rate Limit", "VSync", "Brightness", "Max Brightness", "Saturation", "Field of View"]),
                    ("Image Quality", vec!["Texture Filtering", "Edge Smoothing", "Mipmaps"]),
                    ("Lighting & Shadows", vec!["Dynamic Lighting", "Personal Light", "Sun Shadows", "Light Shadows", "Shadow Distance", "HDR Lighting", "Glow", "Material Detail", "Ambient Occlusion"]),
                    ("Effects", vec!["Spell Effect Limit", "Particle Style", "Ambient Effects", "Ground Fog Style", "Weather", "Advanced Weather", "Underwater Life"]),
                    ("World", vec!["Fog", "World Distance", "Improved Water", "Character Reflections", "Improved Sky", "World Art", "Item Art (ALPHA)", "Terrain Blending", "Wet Surfaces"]),
                    ("Foliage", vec!["Foliage Shown", "Foliage Density", "Foliage Distance", "Foliage Reacts", "Procedural Grass"]),
                    ("Characters", vec!["Characters Shown", "Draw Distance", "Level of Detail", "Round Shadows", "Feet on Slopes", "Footprints", "Were Form Armor"]),
                    ("Texture Packs", textures.clone()),
                ],
                "Graphics: how the world is drawn, every row Dynamic Lighting carries on its page, under it"
            );
            let bars = if pc {
                vec!["Ability Bars", "Item Quickbars", "Utility Bar Layout", "Item Slot Icons", "Bar Counts", "Spell Bar Size", "Spell Bar Opacity", "Hotkey Label Size", "Spell Cooldowns"]
            } else {
                vec!["Ability Bars", "Item Quickbars", "Stacked Spell Bars", "Spell Bar Layout", "Utility Bar Layout", "Item Slot Icons", "Spell Bar Opacity", "Spell Cooldowns", "Hold to Scroll"]
            };
            let mut hud = vec![
                ("HUD Layout", if pc { vec!["EQOA Button", "Move HUD", "Save HUD Layout", "Load HUD Layout", "Reset HUD Layout"] } else { vec!["Move HUD", "Save HUD Layout", "Load HUD Layout", "Reset HUD Layout"] }),
                ("Size & Sharpness", vec!["HUD Size", "HUD Art Filter", "Text Filter"]),
                ("Action Bars", bars),
                ("Status Windows", if pc { vec!["Buff Window", "Buff Timers", "Blood Count", "Stat Window", "Stat Maximums", "Point Popups", "Faction Tracker", "Faction Tracker Style"] } else { vec!["Buff Window", "Buff Timers", "Blood Count", "Stat Window", "Stat Maximums", "Point Popups", "Faction Tracker", "Faction Tracker Style", "Bar Counts"] }),
                ("Group & Raid", vec!["Power Bars", "Health Numbers", "Group Buffs", "Pet Buffs", "Raid List"]),
                ("Target", vec!["Target of Target", "Target Level", "Debuff Icons"]),
                ("Name Plates", vec!["Name Distance", "Name Plate Size", "Overlapping Names", "Own Name Plate"]),
            ];
            if pc {
                hud.push(("Mouse", vec!["System", "Qeynos Crest", "Faydark Leaf", "Neriak Fang", "Menu Arrow", "Cursor Size"]));
            }
            assert_eq!(of(&["HUD"]), hud, "HUD: what is drawn over the world, pc={pc}");
            let chat = if pc {
                vec!["Chat Always Shown", "Chat Text Size", "Chat Width", "Chat Rows", "Chat Opacity", "Chat Fade Delay", "Show on New Message", "Type in Chat Box", "Item Links"]
            } else {
                vec!["Chat Always Shown", "Chat Text Size", "R2 Changes Channel", "Item Links"]
            };
            assert_eq!(
                of(&["Chat"]),
                vec![("Chat Window", chat), ("Chat Tabs", vec!["Say", "Tells", "Group", "Guild", "Shouts", "Combat", "Loot", "Rolls", "Experience", "System", "Raid", "LFG"])],
                "Chat, pc={pc}"
            );
            assert_eq!(
                of(&["Map & Quests"]),
                vec![
                    ("Map", vec!["Map", "Minimap", "Town Map First", "HD Map", "Map Pointer", "Minimap Scroll Frame", "Group Finder Button", "Camp & Coach Markers"]),
                    ("Quests", vec!["Quest Helper", "Quest Tracker", "Overhead Quest Marks"]),
                    ("Minimap Colors", crate::minimapcolor::LABELS.iter().copied().chain(["Spell Merchants Shown"]).collect()),
                ],
                "Map & Quests"
            );
            let auto = if pc { vec!["Auto-Cast", "Auto-Cast Group Heals", "Auto-Cast Take Turns", "Auto-Target", "Auto-Target Swap", "Mouseover Casting"] } else { vec!["Auto-Cast", "Auto-Cast Group Heals", "Auto-Cast Take Turns", "Auto-Target", "Auto-Target Swap"] };
            assert_eq!(
                of(&["Combat"]),
                vec![
                    ("Casting & Targeting", auto),
                    ("Attacks & Weapons", vec!["Attack With Abilities", "Weapon Swap Back", "Auto Weapon Swap"]),
                    ("Damage Numbers", vec![]),
                    ("DPS Meter", vec!["DPS Meter", "DPS Meter Shows", "DPS Meter Columns", "DPS Meter Sort", "DPS Meter Lines", "Reset DPS Meter"]),
                ],
                "Combat, pc={pc}"
            );
            assert_eq!(
                of(&["Combat", "Damage Numbers"]),
                vec![("Combat Text", vec!["Combat Text"]), ("Number Sizes", crate::numsize::LABELS.to_vec()), ("Number Colors", crate::numcolor::LABELS.iter().copied().filter(|l| !l.starts_with("Merc")).collect())],
                "the floating numbers, as the Game page names them"
            );
            assert_eq!(
                of(&["Gameplay"]),
                vec![
                    ("Camera", vec!["Camera Distance", "3rd Person Turn Speed", "1st Person Turn Speed", "Screen Shake", "First Person Body"]),
                    ("Movement & Travel", vec!["A/D Keys", "Strafe Speed", "Stick Dead Zone", "Walk Through Pets", "Walk Through Players", "Coach Talk on Arrival"]),
                    ("Loot & Inventory", vec!["Auto-Loot", "Inventory Style", "Bag Sort", "Compare Gear"]),
                    ("Music Player", vec!["Music Player", "Track", "Shuffle", "Repeat"]),
                ],
                "Gameplay"
            );
            assert_eq!(
                of(&["Mercenaries"]),
                vec![
                    ("Visibility", vec!["Others' Mercs", "Group Mercs", "Raid Mercs", "Merc Names", "Mercs in Raid List"]),
                    ("Numbers & DPS Meter", vec!["Mercenary Numbers", "Merc Damage", "Merc Heals", "Hide in DPS Meter", "Own DPS Meter Rows"]),
                ],
                "Mercenaries: every merc row together (2026-12-09)"
            );
            assert_eq!(
                of(&["Touch Screen"]),
                vec![("Size & Opacity", vec!["Stick Size", "Button Size", "Opacity", "Edge Margin"]), ("Touch Layout", vec!["Move Controls", "Button Layout", "Reset Touch Layout"])],
                "petition 2084: every touch row in a folder of its own"
            );
            assert_eq!(
                of(&["System"]),
                vec![
                    ("Updates & Loading", vec!["Update Notices", "Loading Screens", "Loading Tips"]),
                    ("Language", vec!["Language", "Auto Download"]),
                    ("Saving & Sharing", vec!["Auto-Save Settings", "Shared Shortcuts", "Save to Account", "Load from Account", "Copy Settings Code", "Copy UI Code", "Copy Keybinds Code", "Paste Settings Code"]),
                    ("Multi-boxing", vec!["Slow in Background", "Controller Focus", "Capture Controller"]),
                    #[cfg(windows)]
                    ("VR (Early Alpha)", vec!["VR Headset", "View Lock", "Voice Commands", "Fill Window"]),
                    #[cfg(windows)]
                    ("VR Controls", vec!["Snap Turn", "Turn Direction", "Motion Controllers", "Spell Ring"]),
                    ("Performance", vec!["Show FPS"]),
                ],
                "System: the client itself"
            );
            for i in (0..CATEGORIES.len()).filter(|&i| page_shown(i)) {
                let c = category(i);
                assert!(c.items.len() <= 9 || matches!(c.name, "Chat Tabs" | "Custom Chat"), "{}: {} rows", c.name, c.items.len());
            }
        }
        crate::settings::testing::reset(false);
    }

    /// VR Headset's page: Off by default and said to wait for the next start,
    /// Snap Turn round its three choices either way, both kept by Save
    /// Changes as the other rows are. The control: before it nothing is kept.
    #[cfg(windows)]
    #[test]
    fn the_vr_rows_turn_and_are_kept() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{client, save, testing};
        testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 3;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        go(&mut w, &vui, &mut o, "VR (Early Alpha)");
        let page = w.cat.unwrap();
        assert_eq!((w.item, client().vr_headset), (VR_HEADSET, false), "Off by default");
        assert_eq!(w.page_note(page).unwrap(), "Takes effect at next start");
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        // the warning first: a press asks, a row left asks again, the second turns it on
        assert_eq!((client().vr_headset, w.page_note(page).unwrap().as_str(), cues.last()), (false, "Press again if you accept", Some(&11)));
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        w.key(&vui, &mut r, &mut o, key::UP, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(!client().vr_headset, "left and come back to: asked again");
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert_eq!((client().vr_headset, value_text(&vui, VR_HEADSET)), (true, Some(wide(vui.words.get(551, vui.language)))));
        // View Lock asks too, and is off again at once; Voice Commands turns
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!((w.item, client().vr_lock, w.page_note(page).unwrap().as_str()), (VR_LOCK, false, "Moving your head moves nothing"));
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert_eq!((client().vr_lock, w.page_note(page).unwrap().as_str()), (false, "Can cause nausea: press again"));
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(client().vr_lock);
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(!client().vr_lock, "off at once");
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!((w.item, client().vr_voice, w.page_note(page).unwrap().as_str()), (VR_VOICE, false, "Say \"voice help\" for the list"));
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(client().vr_voice);
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!((w.item, w.page_note(page).unwrap().as_str(), client().vr_fill), (VR_FILL, "No black bars on the PC screen", true));
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(!client().vr_fill);
        // the other page: turning and the hands
        go(&mut w, &vui, &mut o, "VR Controls");
        let page = w.cat.unwrap();
        let mut turn = |k: i32| {
            w.key(&vui, &mut r, &mut o, if k > 0 { key::RIGHT } else { key::LEFT }, 0, &mut cues, &mut ups);
            (client().snap_turn, String::from_utf16(&value_text(&vui, SNAP_TURN).unwrap()).unwrap())
        };
        assert_eq!([1, 1, 1].map(&mut turn), [(45, "45 Degrees".into()), (0, "Smooth".into()), (30, "30 Degrees".into())]);
        assert_eq!([-1, -1].map(&mut turn), [(0, "Smooth".into()), (45, "45 Degrees".into())]);
        assert_eq!((w.item, w.page_note(page).unwrap().as_str()), (SNAP_TURN, "Turning in the headset"));
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        let way = || String::from_utf16(&value_text(&vui, VR_TURN).unwrap()).unwrap();
        assert_eq!((w.item, way().as_str(), w.page_note(page).unwrap().as_str()), (VR_TURN, "Right Is Right", "Which way the stick turns"));
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert_eq!((client().vr_turn_game, way().as_str()), (true, "As in the Game"));
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        let hand = || String::from_utf16(&value_text(&vui, VR_HAND).unwrap()).unwrap();
        assert_eq!(hand(), "Right Hand");
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert_eq!(hand(), "Left Hand");
        assert_eq!((w.item, w.page_note(page).unwrap().as_str()), (VR_HAND, "The hand that points"));
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!((w.item, client().vr_ring, w.page_note(page).unwrap().as_str()), (VR_RING, true, "Hold the pointing hand's grip"));
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(!client().vr_ring);
        let kept = || String::from_utf8(testing::kept("client.opt").unwrap_or_default()).unwrap();
        assert!(!kept().contains("vr_headset"), "the control");
        save(&o);
        assert!(kept().contains("vr_headset=on\n") && kept().contains("snap_turn=45\n") && kept().contains("vr_turn=game\n") && kept().contains("vr_ring=off\n") && kept().contains("vr_fill=off\n"), "{}", kept());
        testing::reset(false);
    }

    /// VR Headset's page says all of its warning, in the rows it has; off
    /// again takes one press.
    #[cfg(windows)]
    #[test]
    fn the_vr_page_warns() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{client, set_client, testing};
        testing::reset(false);
        for said in ["nausea", "dizziness", "surroundings", "stop at once", "unfinished"] {
            assert!(VR_WARNING.contains(said), "{said}");
        }
        assert!(VR_WARNING_HEAD.contains("EARLY ALPHA"));
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 3;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        go(&mut w, &vui, &mut o, "VR (Early Alpha)");
        assert_eq!(w.window2.rows, menu_rows(VR.len() + 1 + VR_WARNING_ROWS as usize), "room for it");
        set_client(crate::settings::ClientOptions { vr_headset: true, ..client() });
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(!client().vr_headset, "off at once");
        testing::reset(false);
    }

    /// Texture Packs' page has its warning over its rows, and a click on a
    /// row still answers for that row.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_texture_packs_page_warns_over_its_rows() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 3;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        go(&mut w, &vui, &mut o, "Texture Packs");
        let lead = PACK_WARNING_ROWS + 1;
        assert_eq!(w.lead(), lead);
        assert_eq!(w.window2.rows, menu_rows(TEXTURES.len() + lead as usize), "room for it");
        for k in 0..TEXTURES.len() as i32 {
            let at = w.hits.middle_of(LABEL + k).unwrap();
            let row = rows_rect(&w.window2, &vui, &r, 40, k + 1 + lead, 100, 1);
            assert!((row[1] as f32..row[3] as f32).contains(&at[1]), "row {k} under the warning");
        }
        let at = w.hits.middle_of(LABEL + 2 * HIT_ROWS + 1).unwrap();
        for k in w.point(at) {
            w.key(&vui, &mut r, &mut o, k, 0, &mut cues, &mut ups);
        }
        assert_eq!((w.item, crate::settings::client().pack_memory), (PACK_MEMORY, 512), "Pack Memory's right side");
        go(&mut w, &vui, &mut o, "Display");
        assert_eq!(w.lead(), 0, "no other page moves");
        crate::settings::testing::reset(false);
    }

    /// Slow in Background (petition 1634): On by default (since 2026-12-08),
    /// turned by left and right on its page, this window's alone (another
    /// window's place kept as it was), and back with Triangle on the menu.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn slow_in_background_is_on_and_this_windows() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 3;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        go(&mut w, &vui, &mut o, "Multi-boxing");
        assert_eq!(w.item, SLOW_UNFOCUSED, "its first row");
        assert!(crate::settings::slow_unfocused(), "on by default");
        assert_eq!(value_text(&vui, SLOW_UNFOCUSED), Some(wide(vui.words.get(551, vui.language))));
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(!crate::settings::slow_unfocused(), "off");
        assert_eq!(value_text(&vui, SLOW_UNFOCUSED), Some(wide(vui.words.get(552, vui.language))));
        assert_eq!(crate::settings::client().slow_unfocused.iter().filter(|&&on| !on).count(), 1, "this window's alone");
        w.key(&vui, &mut r, &mut o, key::LEFT, 0, &mut cues, &mut ups);
        assert!(crate::settings::slow_unfocused(), "and back: two values");
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        // the page, System's menu, the folders, then Triangle on the menu
        for _ in 0..4 {
            w.key(&vui, &mut r, &mut o, key::TRIANGLE, 0, &mut cues, &mut ups);
        }
        assert!(crate::settings::slow_unfocused(), "Triangle on the menu puts it back");
        crate::settings::testing::reset(false);
    }

    /// Extended's rows are its pages' between them (and the Sound page's,
    /// `SOUND_ROWS`), every one on one page and none twice in either
    /// interface, each with its label, short enough to stand clear of its
    /// value, no page more than `MENU_MOST`, the folders as `folders_fit`
    /// asks; each page the interfaces split lists both's rows and no other.
    #[test]
    fn every_row_on_one_page_and_no_page_scrolls() {
        let listed = |cats: &[Category]| {
            let mut v: Vec<i32> = cats.iter().flat_map(|c| c.items.iter().copied()).collect();
            v.sort();
            v
        };
        // Check the menus the player can actually open in each profile.
        crate::settings::testing::reset(false);
        crate::touch::note_used();
        set_mercs_here(true);
        let mut available = Vec::new();
        for pc in [false, true] {
            crate::settings::set_ui_mode(pc).unwrap();
            let categories: Vec<_> = (0..CATEGORIES.len()).filter(|&i| page_shown(i)).map(category).collect();
            let mut rows = listed(&categories);
            rows.extend(SOUND_ROWS);
            rows.sort();
            assert!(rows.windows(2).all(|pair| pair[0] != pair[1]), "duplicate row, pc={pc}");
            assert!(pages_fit(&categories));
            available.extend(rows);
        }
        available.sort();
        available.dedup();
        // An Android app has no Texture Folder.
        let all: Vec<i32> = EXTENDED_ITEMS.iter().map(|&(i, _)| i)
            .filter(|&i| !(cfg!(target_os = "android") && i == 55)).collect();
        let mut all_sorted = all.clone();
        all_sorted.sort();
        assert_eq!(available, all_sorted);
        assert!(EXTENDED_ITEMS.iter().all(|&(i, l)| !l.is_empty() && label_of(i) == l));
        // the longest a label has been drawn clear of its value: 21 letters
        for &(_, l) in EXTENDED_ITEMS {
            assert!(l.chars().count() <= 21, "{l}: longer than a row's label has room for");
        }
        for (name, union, pc, pad) in [("Action Bars", ACTION_BARS, ACTION_BARS_PC, ACTION_BARS_PAD), ("Chat Window", CHAT_WINDOW, CHAT_WINDOW_PC, CHAT_WINDOW_PAD), ("Casting & Targeting", AUTO_CAST_PAGE, AUTO_CAST_PAGE, AUTO_CAST_PAD)] {
            assert!(union.iter().all(|i| pc.contains(i) || pad.contains(i)) && pc.iter().chain(pad).all(|i| union.contains(i)), "{name}: both interfaces' rows");
            let at = |i: &i32| union.iter().position(|u| u == i).unwrap();
            assert!(pc.windows(2).all(|w| at(&w[0]) < at(&w[1])) && pad.windows(2).all(|w| at(&w[0]) < at(&w[1])), "{name}: in its order");
        }
        assert!(folders_fit(CATEGORIES));
        // a menu's entry on one row of its 300-wide window: "Auto-Cast &
        // Targeting" (21 letters) wrapped there, "Attacks & Weapons" fits
        for c in CATEGORIES {
            for name in c.folder.iter().copied().chain([c.name]) {
                assert!(name.chars().count() + 2 <= 21, "{name}: longer than a menu's row has room for (with a folder's \" >\")");
            }
        }
        let short = [Category { name: "Display", items: &[13, 20], note: Note::None, folder: F_GRAPHICS }];
        assert_ne!(listed(&short), all_sorted, "the control: rows left out");
        let long = [Category { name: "Display", items: &[13; MENU_MOST + 1], note: Note::None, folder: F_GRAPHICS }];
        assert!(!pages_fit(&long), "the control: a page too tall for the window");
        let deep = [Category { name: "Display", items: &[13], note: Note::None, folder: &["Graphics", "Video", "Display"] }];
        assert!(!folders_fit(&deep), "the control: a folder three deep");
        let page = |name: &'static str, folder: &'static [&'static str]| Category { name, items: &[13], note: Note::None, folder };
        assert!(!folders_fit(&[page("A", F_GRAPHICS), page("B", F_HUD), page("C", F_GRAPHICS)]), "the control: a folder's pages apart");
        assert!(!folders_fit(&[page("A", F_GRAPHICS), page("A", F_HUD)]), "the control: two pages of one name");
        let names = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
        let over: Vec<Category> = (0..FOLDER_MOST + 1).map(|k| page(names[k], F_GRAPHICS)).collect();
        assert!(!folders_fit(&over), "the control: a folder of eleven pages");
        assert!(folders_fit(&over[..FOLDER_MOST]), "and of ten, the most");
        crate::settings::testing::reset(false);
    }

    /// A page of `STANDARD_PAGE_ITEMS` items, one row more than the game's
    /// eight-row pages, keeps its top where theirs is (the Interface page's:
    /// under the options window's title tab) and, without their empty title
    /// bar, ends less than a row lower; the control: centred as the game's
    /// are, its top was half a row higher, over the tab.
    #[test]
    fn a_full_page_keeps_the_title_tab_in_view() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 1;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        assert_eq!(w.window2.rows, 9, "Interface: nine rows (Vibration, the client's Profanity Filter)");
        w.page_window(&vui, &r, 8);
        let (top8, h8) = (w.window2.top_left()[1], w.window2.size[1]);
        w.page_window(&vui, &r, menu_rows(STANDARD_PAGE_ITEMS));
        let (top9, h9) = (w.window2.top_left()[1], w.window2.size[1]);
        assert_eq!((w.window2.rows, w.window2.title_h), (9, 18), "a row more, no title bar");
        assert_eq!(top9, top8, "the top where an eight-row page's is");
        let d = vui.font_height(&r) - 4;
        assert!((0..d).contains(&(h9 - h8)), "less than a row lower at the bottom: {} of {d}", h9 - h8);
        // the control: nine rows laid out as the game's pages are, centred
        let mut game = Window::default();
        game.init(&vui, &r, CENTER, 440, 9, 0);
        game.set_title(Some(&[]));
        assert!(game.top_left()[1] < top8, "centred, it reaches over the tab: {} vs {top8}", game.top_left()[1]);
    }

    /// The client's Controls page: the menu's fifth row opens it; a key
    /// moved there applies at once; Triangle on the menu puts it back (the
    /// control: before it, moved), Save Changes keeps it in keys.opt; F1's
    /// way opens straight on the page, and its Triangle goes to the menu.
    #[test]
    fn the_controls_page() {
        use crate::bindpage::Column;
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{self, testing};
        testing::reset(false);
        let vui = vui();
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        let mut press = |w: &mut WndOptions, o: &mut GameOptions, k: i32| {
            w.key(&vui, &mut NullRaster, o, k, 0, &mut cues, &mut ups);
            w.release(k);
            w.draw(&vui, &mut NullRaster, o, &mut ups);
        };
        w.open(&vui, &NullRaster, &o);
        for k in [key::DOWN, key::DOWN, key::DOWN, key::DOWN, key::CROSS] {
            press(&mut w, &mut o, k);
        }
        assert_eq!((w.sel, w.page), (4, 4), "Controls");
        assert_eq!(w.capturing(), None);
        press(&mut w, &mut o, key::CROSS);
        assert_eq!(w.capturing(), Some(Column::Keyboard), "Walk forward's key awaited");
        w.capture_key(&vui, "up", &mut Vec::new());
        assert_eq!(settings::binds().alias("up"), crate::binds::Alias::To("w"), "at once");
        // Triangle: the menu, then closed and put back
        press(&mut w, &mut o, key::TRIANGLE);
        assert_eq!(w.page, -1);
        assert!(!settings::binds().is_default(), "the control: still moved on the menu");
        press(&mut w, &mut o, key::TRIANGLE);
        assert!(settings::binds().is_default(), "put back");
        assert_eq!(testing::kept("keys.opt"), None);
        // again, kept with Save Changes
        w.open_controls(&vui, &NullRaster, &o);
        assert_eq!((w.sel, w.page), (4, 4), "F1's way: on the page");
        press(&mut w, &mut o, key::CROSS);
        w.capture_key(&vui, "up", &mut Vec::new());
        // down past Macros to Save Changes, Yes
        for k in [key::TRIANGLE, key::DOWN, key::DOWN, key::CROSS, key::LEFT, key::CROSS] {
            press(&mut w, &mut o, k);
        }
        for _ in 0..3 {
            w.draw(&vui, &mut NullRaster, &o, &mut Vec::new());
        }
        assert_eq!(String::from_utf8(testing::kept("keys.opt").unwrap()).unwrap(), "key.walk_forward=up\nkey.menu_up=w\n");
        // Clear only the first cell. Backing out restores the saved swap.
        w.open_controls(&vui, &NullRaster, &o);
        for k in [key::SQUARE, key::TRIANGLE, key::TRIANGLE] {
            press(&mut w, &mut o, k);
        }
        assert_eq!(settings::binds().alias("up"), crate::binds::Alias::To("w"));
        // Save Changes keeps the empty cell and the other half of the swap.
        w.open_controls(&vui, &NullRaster, &o);
        for k in [key::SQUARE, key::TRIANGLE, key::DOWN, key::DOWN, key::CROSS, key::LEFT, key::CROSS] {
            press(&mut w, &mut o, k);
        }
        for _ in 0..3 {
            w.draw(&vui, &mut NullRaster, &o, &mut ups);
        }
        let saved = String::from_utf8(testing::kept("keys.opt").unwrap()).unwrap();
        assert_eq!(saved, "key.walk_forward=\nkey.menu_up=w\n");
        assert_eq!(crate::binds::Binds::from_text(&saved), settings::binds());
        settings::set_binds(Default::default());
        testing::reset(false);
    }

    /// The client's Macros page, the menu's sixth row (the user,
    /// 2026-11-10: "lets also add it as its own menu entry"): ✕ opens it on
    /// Macro 1, ✕ goes into the macro, ✕ on its trigger waits for one (the
    /// window says so: `capturing`), Y held and let go is kept at once, the
    /// grid's ✕ ticks the cursor's button; Triangle backs out a step at a
    /// time and on the menu puts them back; Save Changes keeps them in
    /// keys.opt beside the keys. The menu's ten rows end where its nine did
    /// (the title's menu under it); the controls: the Controls page, a row
    /// up, is still the fifth row, and Save Changes the last.
    #[test]
    fn the_macros_page() {
        use crate::bindpage::Column;
        use crate::binds::Input;
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{self, testing};
        testing::reset(false);
        let vui = vui();
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        let mut press = |w: &mut WndOptions, o: &mut GameOptions, k: i32| {
            w.key(&vui, &mut NullRaster, o, k, 0, &mut cues, &mut ups);
            w.release(k);
            w.draw(&vui, &mut NullRaster, o, &mut ups);
        };
        w.open(&vui, &NullRaster, &o);
        let mut nine = Window::default();
        nine.init(&vui, &NullRaster, CENTER, 300, 9, 0);
        nine.set_title(Some(&[1]));
        assert_eq!((w.window.rows, w.window.bottom_right()[1]), (10, nine.bottom_right()[1]), "a row more, grown upward");
        for _ in 0..5 {
            press(&mut w, &mut o, key::DOWN);
        }
        assert_eq!(w.sel, 5);
        press(&mut w, &mut o, key::CROSS);
        assert_eq!((w.page, w.window2.title.chars()), (5, wide("Macros")), "Macros");
        press(&mut w, &mut o, key::CROSS);
        assert!(w.macros.editing, "into Macro 1");
        press(&mut w, &mut o, key::CROSS);
        assert_eq!(w.capturing(), Some(Column::Trigger), "its trigger awaited");
        w.capture_key(&vui, "y", &mut Vec::new());
        w.capture_key_up(&vui, "y", &mut Vec::new());
        assert_eq!((w.capturing(), settings::binds().macros[0].triggers.clone()), (None, vec![vec![Input::Key("y".into())]]), "kept as it was let go");
        // down to the grid (Add, Clear, the four settings), ✕ ticks ↑
        for _ in 0..7 {
            press(&mut w, &mut o, key::DOWN);
        }
        press(&mut w, &mut o, key::CROSS);
        assert_eq!(settings::binds().macros[0].buttons, crate::input::bit::UP);
        // Triangle: the list, the menu, then closed and put back
        press(&mut w, &mut o, key::TRIANGLE);
        assert!(!w.macros.editing && w.page == 5);
        press(&mut w, &mut o, key::TRIANGLE);
        assert_eq!((w.page, w.sel), (-1, 5));
        press(&mut w, &mut o, key::TRIANGLE);
        assert!(settings::binds().is_default(), "put back");
        // again, kept with Save Changes
        w.open(&vui, &NullRaster, &o);
        w.sel = 5;
        for k in [key::CROSS, key::CROSS, key::CROSS] {
            press(&mut w, &mut o, k);
        }
        w.capture_button(&vui, crate::binds::bit_index(crate::input::bit::L3).unwrap(), &mut Vec::new());
        w.capture_button_up(&vui, crate::binds::bit_index(crate::input::bit::L3).unwrap(), &mut Vec::new());
        for k in [key::TRIANGLE, key::TRIANGLE, key::DOWN, key::CROSS, key::LEFT, key::CROSS] {
            press(&mut w, &mut o, k);
        }
        for _ in 0..3 {
            w.draw(&vui, &mut NullRaster, &o, &mut ups);
        }
        assert_eq!(String::from_utf8(testing::kept("keys.opt").unwrap()).unwrap(), "macro.1.trigger=pad:l3\n");
        // the controls: Controls is the fifth row, Save Changes the seventh
        assert_eq!(MENU[4], -2);
        assert_eq!(MENU.last(), Some(&482));
        settings::set_binds(Default::default());
        testing::reset(false);
    }

    /// A pointer on Extended: a category's row is chosen at once (✕) and
    /// opens its page; while a page is open the categories behind it answer
    /// nothing. On a page a label is reached by up and down (the selected
    /// one's steps it on), a value's halves are left and right, each
    /// slider's sides of its knob are; nothing where no row was drawn.
    #[test]
    fn a_pointer_on_the_extended_pages() {
        use crate::pointer::testing::{NullRaster, mid, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &r, &o);
        w.sel = 3;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        let group = |w: &WndOptions, k: i32| mid(rows_rect(&w.window4, &vui, &NullRaster, 40, k + 1, 200, 1));
        let category = |w: &WndOptions, k: i32| mid(rows_rect(&w.window5, &vui, &NullRaster, 40, k + 1, 200, 1));
        let label = |w: &WndOptions, k: i32| mid(rows_rect(&w.window2, &vui, &NullRaster, 40, k + 1, 100, 1));
        let y = |w: &WndOptions, k: i32| w.window2.row_center(&vui, &NullRaster, k + 1)[1] as f32;
        let down = |n: usize, last: i32| std::iter::repeat_n(key::DOWN, n).chain([last]).collect::<Vec<_>>();
        let tops = top_folders();
        let at = |name: &str| tops.iter().position(|&f| f == name).unwrap() as i32;
        // the folders: Chat chosen at once
        assert_eq!(w.point(group(&w, at("Chat"))), vec![key::CROSS]);
        assert_eq!(w.grp_sel, at("Chat"), "Chat");
        assert_eq!(w.point(group(&w, at("Map & Quests"))), vec![key::CROSS]);
        assert_eq!(w.grp_sel, at("Map & Quests"), "Map & Quests");
        assert!(w.point([5.0, 5.0]).is_empty());
        w.point(group(&w, at("Gameplay")));
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        let gameplay = at("Gameplay") as usize;
        assert_eq!((w.grp, w.cat), (Some(gameplay), None), "Gameplay's menu");
        // the folders' menu is not drawn under it: its place is Gameplay's
        // (a shorter window, so a folder's row there is a page's or nothing)
        for k in 0..tops.len() as i32 {
            let behind = w.point(group(&w, k));
            assert!(behind.is_empty() || behind == vec![key::CROSS], "{behind:?}");
            assert_eq!((w.grp, w.grp_sel), (Some(gameplay), gameplay as i32), "a row there is a page's, not a folder's");
        }
        w.cat_sel = 0;
        // Gameplay's menu: Camera chosen at once
        let pages = entries(&["Gameplay"]);
        let camera = pages.iter().position(|e| e.name() == "Camera").unwrap() as i32;
        let loot = pages.iter().position(|e| e.name() == "Loot & Inventory").unwrap() as i32;
        assert_eq!(w.point(category(&w, loot)), vec![key::CROSS]);
        assert_eq!(w.cat_sel, loot, "Loot & Inventory");
        assert_eq!(w.point(category(&w, camera)), vec![key::CROSS]);
        assert_eq!(w.cat_sel, camera, "Camera");
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!(w.cat.map(|c| CATEGORIES[c].name), Some("Camera"), "Camera's page");
        for k in 0..pages.len() as i32 {
            assert!(w.hits.at(category(&w, k)).is_none_or(|h| h >= LABEL), "entry {k} behind the page answers nothing");
        }
        let width = w.window2.size[0];
        let left = w.window2.top_left()[0] as f32;
        let frame = left + (width - 176) as f32;
        let slider = left + (width - 180) as f32;
        // Camera: Camera Distance, two turn speeds, Screen Shake, First Person Body
        assert_eq!(w.point(label(&w, 3)), vec![key::DOWN; 3], "Screen Shake's label");
        assert_eq!(w.point(label(&w, 0)), vec![key::RIGHT], "Camera Distance's, selected: stepped on");
        // Camera Distance at 11 of 8..50: its knob near the left end
        assert_eq!(w.point([slider + 30.0, y(&w, 0)]), vec![key::RIGHT]);
        assert_eq!(w.point([slider + 2.0, y(&w, 0)]), vec![key::LEFT]);
        // Both speeds at 100 of 25..300: three steps from the left
        for row in [1, 2] {
            assert_eq!(w.point([slider + 70.0, y(&w, row)]), down(row as usize, key::RIGHT));
            assert_eq!(w.point([slider + 2.0, y(&w, row)]), down(row as usize, key::LEFT));
        }
        assert_eq!(w.point([frame + 110.0, y(&w, 3)]), down(3, key::RIGHT), "Screen Shake's value");
        assert_eq!(w.point([frame + 20.0, y(&w, 3)]), down(3, key::LEFT));
        assert_eq!(w.point([frame + 110.0, y(&w, 4)]), down(4, key::RIGHT), "First Person Body's value (ticket 4021)");
        assert!(w.point([frame + 110.0, y(&w, 5)]).is_empty(), "the row under the last: nothing");
        assert!(w.point([slider + 70.0, y(&w, 6)]).is_empty(), "the legend's row: nothing");
        // Movement & Travel: A/D Keys' value (petition 2909)
        go(&mut w, &vui, &mut o, "Movement & Travel");
        assert_eq!(w.point([frame + 110.0, y(&w, 0)]), vec![key::RIGHT], "A/D Keys' value");
        // Display: Display Mode's value, Frame Rate Limit's, VSync's, then
        // Brightness at 5 of 10 (its knob mid-bar)
        go(&mut w, &vui, &mut o, "Display");
        assert_eq!(w.point([frame + 20.0, y(&w, 0)]), vec![key::LEFT], "Display Mode's value, left");
        assert_eq!(w.point([frame + 110.0, y(&w, 1)]), down(1, key::RIGHT), "Frame Rate Limit's value");
        assert_eq!(w.point([frame + 110.0, y(&w, 2)]), down(2, key::RIGHT), "VSync's value");
        assert_eq!(w.point([slider + 10.0, y(&w, 3)]), down(3, key::LEFT), "Brightness down");
        assert_eq!(w.point([slider + 130.0, y(&w, 3)]), down(3, key::RIGHT), "Brightness up");
        // Max Brightness at its 100, the right end: anywhere left of it down
        assert_eq!(w.point([slider + 2.0, y(&w, 4)]), down(4, key::LEFT), "Max Brightness down");
        // Saturation at 100 of 0..200 (its knob mid-bar)
        assert_eq!(w.point([slider + 10.0, y(&w, 5)]), down(5, key::LEFT), "Saturation down");
        assert_eq!(w.point([slider + 130.0, y(&w, 5)]), down(5, key::RIGHT), "Saturation up");
        // Field of View at the game's 55 of 45..95: its knob a fifth of the way
        assert_eq!(w.point([slider + 2.0, y(&w, 6)]), down(6, key::LEFT));
        assert_eq!(w.point([slider + 110.0, y(&w, 6)]), down(6, key::RIGHT));
        assert!(w.point([frame + 110.0, y(&w, DISPLAY.len() as i32)]).is_empty(), "the row under the last: nothing");
        // World: Fog at 5 of 10 (its knob mid-bar)
        go(&mut w, &vui, &mut o, "World");
        assert_eq!(w.point([slider + 10.0, y(&w, 0)]), vec![key::LEFT], "Fog thinner");
        assert_eq!(w.point([slider + 130.0, y(&w, 0)]), vec![key::RIGHT], "Fog thicker");
        // Effects: Ambient Effects' and Weather's at all of it (their knobs
        // at the right end), Ground Fog Style's value
        go(&mut w, &vui, &mut o, "Effects");
        assert_eq!(w.point([slider + 10.0, y(&w, 2)]), down(2, key::LEFT), "Ambient Effects less");
        assert_eq!(w.point([frame + 20.0, y(&w, 3)]), down(3, key::LEFT), "Ground Fog Style's value");
        assert_eq!(w.point([slider + 10.0, y(&w, 4)]), down(4, key::LEFT), "Weather less");
        // Foliage: Foliage Shown at all of it
        go(&mut w, &vui, &mut o, "Foliage");
        assert_eq!(w.point([slider + 10.0, y(&w, 0)]), vec![key::LEFT], "Foliage Shown less");
        // Characters: Characters Shown's knob at its left end (the game's
        // 24), then at 128 near its middle
        go(&mut w, &vui, &mut o, "Characters");
        assert_eq!(w.point([slider + 30.0, y(&w, 0)]), vec![key::RIGHT]);
        assert_eq!(w.point([slider - 2.0, y(&w, 0)]), vec![key::LEFT], "left of the knob at the bar's end");
        crate::settings::set_client(ClientOptions { entity_slots: 128, ..crate::settings::client() });
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!(w.point([slider + 30.0, y(&w, 0)]), vec![key::LEFT], "left of the knob at 128");
        assert_eq!(w.point([slider + 110.0, y(&w, 0)]), vec![key::RIGHT], "right of it");
        // Draw Distance: its knob at the left end (the game's 100),
        // then at 1000 at the right end
        assert_eq!(w.point([slider + 30.0, y(&w, 1)]), down(1, key::RIGHT));
        crate::settings::set_client(ClientOptions { entity_view: 1000, ..crate::settings::client() });
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!(w.point([slider + 110.0, y(&w, 1)]), down(1, key::LEFT), "left of the knob at 1000");
        assert_eq!(w.point([frame + 110.0, y(&w, 2)]), down(2, key::RIGHT), "Level of Detail's value");
        // HUD > Name Plates: Name Distance's knob at the left end (the game's
        // 22), then at 200 at the right end
        go(&mut w, &vui, &mut o, "Name Plates");
        assert_eq!(w.point([slider + 30.0, y(&w, 0)]), vec![key::RIGHT]);
        assert_eq!(w.point([slider - 2.0, y(&w, 0)]), vec![key::LEFT], "left of the knob at the bar's end");
        crate::settings::set_client(ClientOptions { name_distance: 200, ..crate::settings::client() });
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!(w.point([slider + 110.0, y(&w, 0)]), vec![key::LEFT], "left of the knob at 200");
        go(&mut w, &vui, &mut o, "Chat Tabs");
        assert_eq!(w.window2.title.chars(), wide("Chat > Chat Tabs"), "a long page in its menu's place: titled with its folder");
        let bottom = |window: &Window| window.top_left()[1] + window.size[1];
        assert!(w.window2.top_left()[1] > 24, "the page and its title fit on screen");
        assert_eq!(bottom(&w.window2), bottom(&w.window), "keeps the title screen's menu clear");
        assert_eq!(w.point([frame + 110.0, y(&w, 9)]), down(9, key::RIGHT), "System's value");
        let raid = w.point([frame + 110.0, y(&w, 10)]);
        assert_eq!(raid, down(10, key::RIGHT), "Raid's value on the last row");
        for k in raid {
            w.key(&vui, &mut r, &mut o, k, 0, &mut cues, &mut ups);
        }
        let routes = crate::settings::client().chat_tabs;
        assert_eq!(routes[crate::chat::Kind::Raid.index()], 1);
        assert_eq!(routes[crate::chat::Kind::System.index()], 0);
        // System > Multi-boxing: Controller Focus's halves, Capture Controller's
        go(&mut w, &vui, &mut o, "Multi-boxing");
        let focus = MULTIBOX.iter().position(|&i| i == 16).unwrap();
        let first = |n: usize, last: i32| if n == 0 { vec![last] } else { down(n, last) };
        assert_eq!(w.point([frame + 20.0, y(&w, focus as i32)]), first(focus, key::LEFT), "Controller Focus's value, left");
        assert_eq!(w.point([frame + 110.0, y(&w, focus as i32 + 1)]), down(focus + 1, key::RIGHT), "Capture Controller's, right");
        crate::settings::testing::reset(false);
    }

    /// The ray tracing rows' notes (Ray Tracing, Traced Light, Traced
    /// Reflections). Where the game's DirectX 12 cannot trace (kept from a
    /// start that stopped once), Vulkan is said to be needed and tried, never
    /// the card unable; a try that failed says how to try again. Ray
    /// Tracing on without Sun Shadows or Dynamic Lighting says which it
    /// needs, and the other two say "Needs Ray Tracing on" only while it is
    /// off. The controls: a card that cannot trace, and what each does
    /// where all is on.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn the_ray_tracing_notes_say_what_is_needed() {
        let all = ClientOptions { dynamic_lighting: true, sun_shadows: true, ray_tracing: true, traced_light: 2, traced_reflections: true, improved_water: true, ..ClientOptions::default() };
        let notes = |c: &ClientOptions, t: Tracer| [ray_note(c, t), traced_note(c, t), reflect_note(c, t)];
        assert_eq!(notes(&all, Tracer::Here), ["No shadow maps drawn", "Sun and sky light traced", "Water mirrors by a ray"], "all on, traced");
        assert_eq!(notes(&all, Tracer::Vulkan(true)), ["Needs Vulkan; tries it"; 3], "DirectX 12 kept: Vulkan tried");
        let off = ClientOptions { ray_tracing: false, ..all };
        assert_eq!(notes(&off, Tracer::Vulkan(true)), ["Needs Vulkan; tries it"; 3], "and before Ray Tracing is on");
        assert_eq!(notes(&all, Tracer::Vulkan(false)), ["Needs Vulkan"; 3], "an API chosen by hand: not tried");
        assert_eq!(notes(&all, Tracer::VulkanFailed), ["Vulkan failed; Off, On retries"; 3]);
        assert_eq!(notes(&all, Tracer::No), ["This card cannot trace"; 3], "the control: nothing here traces");
        // what the options lack
        let no_sun = ClientOptions { sun_shadows: false, ..all };
        assert_eq!(notes(&no_sun, Tracer::Here), ["Needs Sun Shadows on"; 3], "Ray Tracing on, Sun Shadows off");
        let no_dynamic = ClientOptions { dynamic_lighting: false, ..all };
        assert_eq!(notes(&no_dynamic, Tracer::Here), ["Needs Dynamic Lighting"; 3]);
        assert_eq!(notes(&off, Tracer::Here), ["No shadow maps drawn", "Needs Ray Tracing on", "Needs Ray Tracing on"], "Ray Tracing off");
        let dry = ClientOptions { improved_water: false, ..all };
        assert_eq!(reflect_note(&dry, Tracer::Here), "Needs Improved Water on");
        // each off says what it does, needing nothing
        let none = ClientOptions { ray_tracing: false, traced_light: 0, traced_reflections: false, sun_shadows: false, ..all };
        assert_eq!(notes(&none, Tracer::Here), ["No shadow maps drawn", "Light traced, not painted", "Water mirrors by a ray"]);
        assert_eq!(traced_note(&ClientOptions { traced_light: 1, ..all }, Tracer::Here), "Shade where sky is hidden");
    }

    /// The notes beside a page's Back legend: what this window reads on
    /// Multi-boxing's and the touch pages', what this server gives on
    /// Characters' while Characters Shown or Distance is chosen (not on Level
    /// of Detail), the faction followed on Status Windows' while a Faction
    /// Tracker row is (not on Buff Window), where the sound plays on the
    /// Sound page's Playback Device, none on Display's (the control).
    #[test]
    fn each_note_on_its_page() {
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        crate::touch::note_used();
        set_mercs_here(true);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions { server_note: Some("This server: 24 (the game's)".into()), faction_note: Some("Following: Freeport".into()), ..Default::default() };
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        let note = |w: &WndOptions, c: usize| w.page_note(c);
        w.open(&vui, &r, &o);
        w.sel = 3;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        let by_name = |n: &str| CATEGORIES.iter().position(|c| c.name == n).unwrap();
        for (page, kind) in [
            ("One-Handed", Note::OneHand),
            ("Color Vision", Note::ColorVision),
            ("Name Tags", Note::ColorVision),
            ("Custom Con Colors", Note::CustomColors),
            ("Custom Combat", Note::CustomColors),
            ("Custom Names", Note::CustomColors),
            ("Custom Map", Note::CustomColors),
            ("Custom Chat", Note::CustomColors),
            ("Multi-boxing", Note::Reads),
            ("Size & Opacity", Note::Reads),
            ("Touch Layout", Note::TouchLayout),
            ("Characters", Note::Server),
            ("Image Quality", Note::Scale),
            ("Lighting & Shadows", Note::Lighting),
            ("Effects", Note::Lighting),
            ("DPS Meter", Note::Meter),
            ("Visibility", Note::Mercs),
            ("Numbers & DPS Meter", Note::Mercs),
            ("Chat Window", Note::Links),
            ("Chat Tabs", Note::ChatTabs),
            ("HUD Layout", Note::Hud),
            ("Mouse", Note::Hud),
            ("Action Bars", Note::Hud),
            ("Status Windows", Note::Faction),
            ("Movement & Travel", Note::Movement),
            ("Texture Packs", Note::Textures),
            ("Saving & Sharing", Note::Shortcuts),
            ("Preset", Note::Preset),
            ("World", Note::World),
            ("Language", Note::Language),
            // ray tracing's page, where its rows have come (client pull request 92)
            ("Ray Tracing", Note::Lighting),
            ("VR (Early Alpha)", Note::Vr),
            ("VR Controls", Note::VrControls),
        ] {
            match CATEGORIES.iter().position(|c| c.name == page) {
                Some(c) => assert_eq!(CATEGORIES[c].note, kind, "{page}"),
                None => assert_eq!(page, "Ray Tracing", "{page}: a page of this tree"),
            }
        }
        let listed = 32 + CATEGORIES.iter().any(|c| c.name == "Ray Tracing") as usize;
        assert_eq!(CATEGORIES.iter().filter(|c| c.note != Note::None).count(), listed, "the notes only");
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Texture Packs: nothing to say while both are off (a test keeps
            // no folder, so with Texture Packs on there is none to read)
            assert_eq!(note(&w, by_name("Texture Packs")), None, "both off: no note");
            crate::settings::set_client(crate::settings::ClientOptions { texture_packs: true, ..crate::settings::client() });
            assert_eq!(note(&w, by_name("Texture Packs")).as_deref(), Some("No folder here"), "on, with no folder to read");
            crate::settings::set_client(crate::settings::ClientOptions { texture_packs: false, ..crate::settings::client() });
        }
        go(&mut w, &vui, &mut o, "Characters");
        assert_eq!(note(&w, by_name("Characters")).as_deref(), Some("This server: 24 (the game's)"), "Characters Shown: the server's");
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.key(&vui, &mut r, &mut o, key::DOWN, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        assert_eq!((w.item, note(&w, by_name("Characters"))), (12, None), "Level of Detail: no note");
        go(&mut w, &vui, &mut o, "Status Windows");
        assert_eq!((w.item, note(&w, by_name("Status Windows"))), (83, None), "Buff Window: not the faction's");
        for item in [FACTION_TRACK, FACTION_TRACK_STYLE] {
            for k in path_to(&w, item) {
                w.key(&vui, &mut r, &mut o, k, 0, &mut cues, &mut ups);
                w.draw(&vui, &mut r, &o, &mut ups);
            }
            assert_eq!(note(&w, by_name("Status Windows")).as_deref(), Some("Following: Freeport"), "{}: the faction's", label_of(item));
        }
        go(&mut w, &vui, &mut o, "Multi-boxing");
        assert_eq!(note(&w, by_name("Multi-boxing")), Some(crate::input::reads()), "Multi-boxing: what this window reads");
        assert_eq!(note(&w, by_name("Display")), None, "the control: none on Display's");
        // no output in a test (no device opened): said so
        assert_eq!(output_note(), "No output now", "Playback Device: where it plays");
        crate::settings::testing::reset(false);
    }

    /// Texture Folder (55) on a computer: its value Open; right, left and ✕
    /// each show the Frontiers disc's folder in the `textures` beside the
    /// program (sound 8), made with its replacements, the page saying
    /// where, and no setting changes; the control: with no folder (a run
    /// that keeps no settings) sound 9 and nothing shown.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn the_texture_folder_row_shows_the_folder() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::texpack::{Beside, Place, testing};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        let d = std::env::temp_dir().join(format!("eqoa-options-texture-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        testing::set_place(Some(Place { dir: d.join("textures"), also: None, beside: Beside::Program("eqoa.exe".into()), moved: None, why: None }));
        let textures = CATEGORIES.iter().position(|c| c.name == "Texture Packs").unwrap();
        w.open(&vui, &r, &o);
        w.sel = 3;
        w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
        w.draw(&vui, &mut r, &o, &mut ups);
        for k in path_to(&w, 55) {
            w.key(&vui, &mut r, &mut o, k, 0, &mut cues, &mut ups);
            w.draw(&vui, &mut r, &o, &mut ups);
        }
        assert_eq!((w.cat, w.item), (Some(textures), 55), "Open Texture Folder, before Rebuild Pack Cache");
        assert_eq!(w.page_note(textures).as_deref(), Some("Beside eqoa.exe"));
        for k in [key::RIGHT, key::LEFT, key::CROSS] {
            cues.clear();
            w.key(&vui, &mut r, &mut o, k, 0, &mut cues, &mut ups);
            w.draw(&vui, &mut r, &o, &mut ups);
            assert_eq!(cues, vec![8], "shown ({k})");
        }
        let folder = d.join("textures").join(esf::pcsx2::SERIAL);
        assert_eq!(testing::shown(), vec![folder.clone(); 3]);
        assert!(folder.join("replacements").is_dir(), "made as PCSX2 makes it");
        assert_eq!(crate::settings::client(), ClientOptions::default(), "no setting changed");
        testing::set_place(None);
        cues.clear();
        w.key(&vui, &mut r, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert_eq!((cues, testing::shown()), (vec![9], vec![]), "the control: no folder");
        crate::settings::testing::reset(false);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The rows a server turns off (`settings::qol`, go-eqoa-server's
    /// `world.vanilla_ui`): each reads Off, says "Off on this server" beside
    /// Back and does not change (sound 9); every row of each addition is one
    /// of them, and no other row is. With none off, the same row turns and
    /// says nothing, the player's choice there as it was.
    #[test]
    fn rows_the_server_turns_off_say_so_and_do_not_change() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{self, qol, testing};
        testing::reset(false);
        let vui = vui();
        let mut o = GameOptions { auto_attack: 0, ..GameOptions::default() };
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        w.open(&vui, &NullRaster, &o);
        w.draw(&vui, &mut NullRaster, &o, &mut Vec::new());
        for k in [key::DOWN, key::DOWN, key::DOWN, key::CROSS] {
            w.key(&vui, &mut NullRaster, &mut o, k, 0, &mut cues, &mut ups);
        }
        let off_rows = [44, 45, 85, TARGET_LEVEL, TARGET_OF_TARGET, 70, 71, 72, 64, 65, 66, 67, 68, 69, 80, 81, 86, HEALTH_NUMBERS, 83, BUFF_TIMERS, BLOOD_COUNT, STAT_WINDOW, STAT_MAXES, 58, GROUP_EFFECTS, NPC_DEBUFFS, 78, AUTO_HEAL_GROUP, AUTO_TAKE_TURNS, 79, AUTO_TARGET_SWAP, 22, 90, SPELL_BAR_LAYOUT, UTILITY_LAYOUT, SPELL_BAR_SIZE, ITEM_ICONS, BAR_COUNTS, ITEM_QUICKBARS, SPELL_COOLDOWNS, MOUSEOVER_CAST, AUTO_LOOT, ATTACK_ABILITIES, DPS_COLUMNS, DPS_SORT, DPS_HIDE_MERCS, DPS_MERC_ROWS, DPS_LINES, crate::numcolor::TAKEN_ITEM, COMBAT_TEXT, COACH_TALK, STRAFE_SPEED];
        qol::set_off(0xFFF);
        for &(item, _) in EXTENDED_ITEMS.iter() {
            assert_eq!(qol::item_off(item, TARGET_LEVEL), off_rows.contains(&item), "row {item}");
        }
        let off_text = Some(wide(vui.words.get(552, vui.language)));
        for item in [44, TARGET_LEVEL, TARGET_OF_TARGET, 70, 86, HEALTH_NUMBERS, 83, BUFF_TIMERS, BLOOD_COUNT, STAT_WINDOW, STAT_MAXES, 58, GROUP_EFFECTS, NPC_DEBUFFS, 78, AUTO_HEAL_GROUP, AUTO_LOOT, ATTACK_ABILITIES, 90, SPELL_BAR_LAYOUT, UTILITY_LAYOUT, ITEM_QUICKBARS] {
            for k in path_to(&w, item) {
                w.key(&vui, &mut NullRaster, &mut o, k, 0, &mut cues, &mut ups);
                w.draw(&vui, &mut NullRaster, &o, &mut ups);
            }
            assert_eq!(w.item, item);
            assert_eq!(value_text(&vui, item), off_text, "row {item} reads Off");
            assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some(OFF_HERE), "row {item} says so");
            let before = settings::client();
            for k in [key::RIGHT, key::LEFT] {
                cues.clear();
                w.key(&vui, &mut NullRaster, &mut o, k, 0, &mut cues, &mut ups);
                assert_eq!((settings::client(), cues.as_slice()), (before, &[9][..]), "row {item} does not change");
            }
        }
        assert_eq!(value_text(&vui, 64), Some(wide("Default")), "a number's colour the game's");
        assert_eq!(value_text(&vui, 22), Some(wide("2")), "the game's two bars");
        assert_eq!(value_text(&vui, ITEM_ICONS), Some(wide("Slot")), "the game's slot icons");
        // the Map, the Minimap and Item Links: off by default here, said, and
        // turned
        for item in [41, 42, 73] {
            for k in path_to(&w, item) {
                w.key(&vui, &mut NullRaster, &mut o, k, 0, &mut cues, &mut ups);
                w.draw(&vui, &mut NullRaster, &o, &mut ups);
            }
            assert_eq!(value_text(&vui, item), off_text, "row {item} Off by default");
            assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some(DEFAULT_OFF_HERE), "row {item} says so");
            cues.clear();
            w.key(&vui, &mut NullRaster, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
            assert_eq!(cues, [11], "row {item} turns");
        }
        assert!(settings::map() && settings::minimap() && settings::item_links(), "on here, as turned");
        // an [OG] account's (qol::LOCKED): the three read Off, say "Off on
        // this server" and do not turn
        qol::set_off(0x7FFF);
        for item in [41, 42, 73] {
            for k in path_to(&w, item) {
                w.key(&vui, &mut NullRaster, &mut o, k, 0, &mut cues, &mut ups);
                w.draw(&vui, &mut NullRaster, &o, &mut ups);
            }
            assert_eq!(value_text(&vui, item), off_text, "row {item} Off, locked");
            assert_eq!(w.page_note(w.cat.unwrap()).as_deref(), Some(OFF_HERE), "row {item} says so");
            let before = settings::client();
            cues.clear();
            w.key(&vui, &mut NullRaster, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
            assert_eq!((settings::client(), cues.as_slice()), (before, &[9][..]), "row {item} does not turn");
        }
        qol::set_off(0xFFF);
        // the next connection's server says nothing: the player's own, on,
        // and no note
        qol::set_off(0);
        assert!(settings::map() && settings::minimap() && settings::item_links(), "the player's choices, on, as they were");
        assert_eq!(w.page_note(w.cat.unwrap()), None, "nothing said");
        w.key(&vui, &mut NullRaster, &mut o, key::RIGHT, 0, &mut cues, &mut ups);
        assert!(!settings::item_links(), "Item Links turns");
        qol::set_off(qol::ITEM_LINKS);
        assert!(settings::item_links(), "here they are still on");
        qol::set_off(0);
    }

    /// Sun Shadows' note: only while they are on and Dynamic Lighting is
    /// off (they are drawn only with it); none with both on, none off.
    #[test]
    fn sun_shadows_say_what_they_need() {
        let with = |sun_shadows: bool, dynamic_lighting: bool| sun_note(&ClientOptions { sun_shadows, dynamic_lighting, ..Default::default() });
        assert_eq!(with(true, false).as_deref(), Some("Sun Shadows need Dynamic Lighting"));
        assert_eq!(with(true, true), None, "both on: drawn");
        assert_eq!(with(false, false), None);
        assert_eq!(with(false, true), None);
    }

    /// Light Shadows' note: the same, of them alone (Sun Shadows' says
    /// nothing of them, nor theirs of Sun Shadows).
    #[test]
    fn light_shadows_say_what_they_need() {
        let with = |light_shadows: bool, dynamic_lighting: bool| light_note(&ClientOptions { light_shadows, dynamic_lighting, ..Default::default() });
        assert_eq!(with(true, false).as_deref(), Some("Light Shadows need Dynamic Lighting"));
        assert_eq!(with(true, true), None, "both on: drawn");
        assert_eq!(with(false, false), None);
        assert_eq!(with(false, true), None);
        assert_eq!(sun_note(&ClientOptions { light_shadows: true, ..Default::default() }), None, "Sun Shadows' note not theirs");
        assert_eq!(light_note(&ClientOptions { sun_shadows: true, ..Default::default() }), None, "nor theirs Sun Shadows'");
    }

    /// Controller's page names the size the touch pad is drawn at while a
    /// touch size or Touch Edge is chosen and the window has no room for the
    /// size asked, naming which when only one is; otherwise, and on any other
    /// row, none (the page says what this window reads). With the real
    /// layout: a phone held upright has no room for buttons at 200%, one held
    /// wide has for sticks at 200%.
    #[test]
    fn controllers_page_says_the_touch_size_drawn_where_less_than_asked() {
        let o = crate::touch::Opts { stick: 2.0, buttons: 1.5, ..Default::default() };
        let note = |item: i32, d: Option<[f32; 2]>| touch_note(item, &o, |_| d);
        assert_eq!(note(59, Some([1.6834, 1.5])).as_deref(), Some("Sticks drawn at 168% here"));
        assert_eq!(note(60, Some([2.0, 1.25])).as_deref(), Some("Buttons drawn at 125% here"));
        assert_eq!(note(62, Some([1.2, 1.2])).as_deref(), Some("Drawn at 120% here"));
        assert_eq!(note(62, Some([1.5, 1.5])).as_deref(), Some("Sticks drawn at 150% here"), "the sticks down to the buttons' size");
        assert_eq!(note(59, Some([2.0, 1.5])), None, "as asked");
        assert_eq!(note(61, Some([1.0, 1.0])), None, "not on Touch Opacity");
        assert_eq!(note(16, Some([1.0, 1.0])), None);
        assert_eq!(note(59, None), None, "no window drawn yet");
        let real = |item: i32, o: crate::touch::Opts, size: (u32, u32)| touch_note(item, &o, |o| Some(crate::touch::layout(size, o).drawn));
        let upright = real(60, crate::touch::Opts { buttons: 2.0, ..Default::default() }, (1080, 2400));
        assert!(upright.as_deref().is_some_and(|n| n.starts_with("Buttons drawn at 1") && n.ends_with("% here")), "{upright:?}");
        assert_eq!(real(59, crate::touch::Opts { stick: 2.0, ..Default::default() }, (2400, 1080)), None);
    }

    /// Number Colors' page draws a chosen row's value in its colour over a
    /// black shadow (it reads on the window, a light one too), and a Default
    /// row's as every value is drawn, in the window's black with no shadow
    /// (the control: every row Default draws no colour at all).
    #[test]
    fn number_colors_values_are_drawn_in_their_colour() {
        use crate::pointer::testing::{NullRaster, vui};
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
                [0, 0, 640, 448]
            }
            fn set_viewport(&mut self, _: [i32; 4]) {}
        }
        impl crate::ui::Layout for Texts {}
        let page = |choices: [u8; crate::numcolor::ROWS]| -> Vec<([i32; 2], [f32; 4], String)> {
            crate::settings::testing::reset(false);
            let mut c = crate::settings::client();
            c.number_colors = choices;
            crate::settings::set_client(c);
            let vui = vui();
            let mut r = NullRaster;
            let mut o = GameOptions::default();
            let mut w = WndOptions::default();
            let (mut cues, mut ups) = (Vec::new(), Vec::new());
            w.open(&vui, &r, &o);
            w.sel = 3;
            w.key(&vui, &mut r, &mut o, key::CROSS, 0, &mut cues, &mut ups);
            go(&mut w, &vui, &mut o, "Number Colors");
            let mut t = Texts::default();
            w.draw(&vui, &mut t, &o, &mut ups);
            t.0
        };
        let red = [1.0, 48.0 / 255.0, 48.0 / 255.0, 1.0];
        let drawn = page([0, crate::numcolor::from_key("red").unwrap(), 0, 0, 0, 0, 0, 0, 0]);
        let of = |s: &str| drawn.iter().filter(|d| d.2 == s).cloned().collect::<Vec<_>>();
        let reds = of("Red");
        assert_eq!(reds.len(), 2, "its shadow and itself: {drawn:?}");
        assert_eq!((reds[0].1, reds[1].1), ([0.0, 0.0, 0.0, 1.0], red), "a black shadow under it, then it in red");
        assert_eq!(reds[0].0, [reds[1].0[0] + 2, reds[1].0[1] + 2], "the shadow 2 down and right");
        let defaults = of("Default");
        assert_eq!(defaults.len(), 6, "six rows Default (Damage Taken's too; the merc's two are on Mercenaries), no shadows: {defaults:?}");
        assert!(defaults.iter().all(|d| d.1 == UI_COLORS[0]), "Default in the window's black");
        let plain = page([0; crate::numcolor::ROWS]);
        assert!(plain.iter().filter(|d| d.2 == "Default").all(|d| d.1 == UI_COLORS[0]) && plain.iter().filter(|d| d.2 == "Default").count() == NUMBER_COLORS.len());
        for p in crate::numcolor::LABELS.iter() {
            assert_eq!(plain.iter().any(|d| d.2 == *p), !p.starts_with("Merc"), "{p}'s label on the page, but the merc's");
        }
        crate::settings::testing::reset(false);
    }

    /// Settings Transfer's graphics (`settings::transfer::GRAPHICS_KEYS`)
    /// are Graphics' rows (the spec's list checked against `CATEGORIES`):
    /// each row of a Graphics category moved left and right changes lines of
    /// those keys alone, and every key is some row's (but Show FPS, on
    /// System > Performance: kept with the device's graphics). Display (the window's), Texture Folder and Rebuild Pack Cache
    /// keep nothing. The control: a UI row's line is not a graphics key.
    #[test]
    fn graphics_rows_are_the_transfers_graphics_keys() {
        use crate::settings::{self, testing, transfer::GRAPHICS_KEYS};
        use std::collections::BTreeSet;
        let lines = |t: String| -> BTreeSet<String> { t.lines().map(str::to_string).collect() };
        let changed_keys = |item: i32| -> BTreeSet<String> {
            let mut keys = BTreeSet::new();
            let c = CATEGORIES.iter().position(|c| c.items.contains(&item)).unwrap();
            for d in [1, -1] {
                testing::reset(false);
                let mut w = WndOptions { page: 3, cat: Some(c), row: CATEGORIES[c].items.iter().position(|&i| i == item).unwrap() as i32, item, ..Default::default() };
                let mut o = GameOptions::default();
                let before = lines(settings::client().to_text());
                w.change(&mut o, d, &mut Vec::new(), &mut Vec::new());
                // a Graphics Preset row's: its second press (`preset_press`)
                if preset_of_row(item).is_some() {
                    w.change(&mut o, d, &mut Vec::new(), &mut Vec::new());
                }
                let after = lines(settings::client().to_text());
                keys.extend(before.symmetric_difference(&after).map(|l| l.split_once('=').map_or(l.clone(), |(k, _)| k.to_string())));
            }
            keys
        };
        let mut seen = BTreeSet::new();
        for c in CATEGORIES.iter().filter(|c| c.folder[0] == F_GRAPHICS[0]) {
            for &item in c.items.iter().filter(|&&i| !matches!(i, 33 | 55 | PACK_REBUILD)) {
                let keys = changed_keys(item);
                assert!(!keys.is_empty(), "{}'s row {item} changes a line", c.name);
                for k in &keys {
                    assert!(GRAPHICS_KEYS.contains(&k.as_str()), "{}'s row {item}: {k} is not a graphics key", c.name);
                }
                seen.extend(keys);
            }
        }
        let want: BTreeSet<String> = GRAPHICS_KEYS.iter().filter(|&&k| k != "show_fps").map(|k| k.to_string()).collect();
        assert_eq!(seen, want, "every graphics key a Graphics row's");
        let ui = changed_keys(89);
        assert!(ui.iter().all(|k| !GRAPHICS_KEYS.contains(&k.as_str())) && !ui.is_empty(), "the control: Chat Always Shown, {ui:?}");
        testing::reset(false);
    }

    /// Settings Transfer's rows (`acctsettings`). On the title (nothing
    /// offered, not in the world) Save and Load say "Not on this server" and
    /// every row's ✕ (and Save's, Copy's and Paste's left and right) is
    /// refused, sound 9, saying why and asking play for nothing: the control.
    /// Offered and in the world: Save's ✕, left and right ask play to save;
    /// Load says None saved until the list comes, then steps round it, its
    /// first ✕ asks first, the second asks play to load, a step or the row
    /// left starts over; Copy and Paste ask play. What was loaded
    /// (`loaded`) is what Triangle on the menu puts back, a change after it
    /// put back as ever.
    #[test]
    fn the_settings_transfer_rows() {
        use crate::acctsettings::{NOT_HERE, Row};
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{self, testing};
        testing::reset(false);
        let vui = vui();
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        let press = |w: &mut WndOptions, o: &mut GameOptions, k: i32, cues: &mut Vec<i32>, ups: &mut Vec<OptionsUp>| {
            w.key(&vui, &mut NullRaster, o, k, 0, cues, ups);
            w.draw(&vui, &mut NullRaster, o, ups);
        };
        w.open(&vui, &NullRaster, &o);
        w.draw(&vui, &mut NullRaster, &o, &mut ups);
        for k in [key::DOWN, key::DOWN, key::DOWN, key::CROSS] {
            press(&mut w, &mut o, k, &mut cues, &mut ups);
        }
        for k in path_to(&w, TRANSFER_SAVE) {
            press(&mut w, &mut o, k, &mut cues, &mut ups);
        }
        let note = |w: &WndOptions| w.page_note(w.cat.unwrap()).unwrap_or_default();
        assert_eq!((w.item, CATEGORIES[w.cat.unwrap()].name, CATEGORIES[w.cat.unwrap()].folder), (TRANSFER_SAVE, "Saving & Sharing", F_SYSTEM));
        ups.clear();
        // the title's: refused, said
        for (row, item, why) in [(Row::Save, TRANSFER_SAVE, NOT_HERE), (Row::Load, TRANSFER_LOAD, NOT_HERE), (Row::Copy, TRANSFER_COPY, "Only in the world"), (Row::CopyUi, TRANSFER_COPY_UI, "Only in the world"), (Row::CopyKeys, TRANSFER_COPY_KEYS, "Only in the world"), (Row::Paste, TRANSFER_PASTE, "Only in the world")] {
            assert_eq!(w.item, item);
            if matches!(row, Row::Save | Row::Load) {
                assert_eq!(w.transfer.value(row), NOT_HERE);
            }
            for k in [key::CROSS, key::RIGHT, key::LEFT] {
                cues.clear();
                press(&mut w, &mut o, k, &mut cues, &mut ups);
                assert_eq!(cues, [9], "{row:?} {k}");
            }
            press(&mut w, &mut o, key::CROSS, &mut cues, &mut ups);
            assert_eq!(note(&w), why, "{row:?}");
            press(&mut w, &mut o, key::DOWN, &mut cues, &mut ups);
        }
        assert!(ups.is_empty(), "nothing asked of play on the title: {ups:?}");
        // offered, in the world
        w.transfer.offered = true;
        w.transfer.in_world = true;
        for k in path_to(&w, TRANSFER_SAVE) {
            press(&mut w, &mut o, k, &mut cues, &mut ups);
        }
        assert_eq!((w.item, w.transfer.value(Row::Save)), (TRANSFER_SAVE, "Controller".to_string()));
        for k in [key::CROSS, key::RIGHT] {
            cues.clear();
            press(&mut w, &mut o, k, &mut cues, &mut ups);
            assert_eq!((cues.as_slice(), ups.as_slice(), note(&w).as_str()), (&[8][..], &[OptionsUp::Transfer(Row::Save)][..], "Saving..."));
            ups.clear();
        }
        press(&mut w, &mut o, key::DOWN, &mut cues, &mut ups);
        assert_eq!((w.item, w.transfer.value(Row::Load)), (TRANSFER_LOAD, "None saved".to_string()));
        cues.clear();
        press(&mut w, &mut o, key::CROSS, &mut cues, &mut ups);
        press(&mut w, &mut o, key::RIGHT, &mut cues, &mut ups);
        assert_eq!((cues.as_slice(), note(&w).as_str()), (&[9, 9][..], "None saved on this account"));
        let set = |name: &str| net::session::AccountSet { name: name.into(), bytes: 1000, saved_at: 1_796_601_600 };
        w.transfer.set_list(vec![set("pc"), set("touch")]);
        assert!(w.transfer.value(Row::Load).starts_with("PC - "));
        cues.clear();
        press(&mut w, &mut o, key::RIGHT, &mut cues, &mut ups);
        assert!(w.transfer.value(Row::Load).starts_with("Touch - ") && cues == [11], "a step");
        press(&mut w, &mut o, key::CROSS, &mut cues, &mut ups);
        assert_eq!((cues.last(), note(&w).as_str(), ups.len()), (Some(&11), "|x again to load it", 0), "the first ✕ asks");
        press(&mut w, &mut o, key::DOWN, &mut cues, &mut ups);
        press(&mut w, &mut o, key::UP, &mut cues, &mut ups);
        assert_eq!(note(&w), "Keeps your graphics", "the row left: over");
        press(&mut w, &mut o, key::CROSS, &mut cues, &mut ups);
        press(&mut w, &mut o, key::LEFT, &mut cues, &mut ups);
        assert!(w.transfer.value(Row::Load).starts_with("PC - ") && ups.is_empty(), "a step: over");
        press(&mut w, &mut o, key::CROSS, &mut cues, &mut ups);
        cues.clear();
        press(&mut w, &mut o, key::CROSS, &mut cues, &mut ups);
        assert_eq!((cues.as_slice(), ups.as_slice(), note(&w).as_str()), (&[8][..], &[OptionsUp::Transfer(Row::Load)][..], "Loading..."), "the second loads");
        ups.clear();
        for (row, note_text) in [(Row::Copy, "Copies your options"), (Row::CopyUi, "Copies your UI layout"), (Row::CopyKeys, "Copies keys and macros")] {
            press(&mut w, &mut o, key::DOWN, &mut cues, &mut ups);
            assert_eq!((w.transfer.value(row).as_str(), note(&w).as_str()), ("Copy", note_text), "{row:?}");
            press(&mut w, &mut o, key::CROSS, &mut cues, &mut ups);
        }
        press(&mut w, &mut o, key::DOWN, &mut cues, &mut ups);
        press(&mut w, &mut o, key::LEFT, &mut cues, &mut ups);
        assert_eq!(ups, [OptionsUp::Transfer(Row::Copy), OptionsUp::Transfer(Row::CopyUi), OptionsUp::Transfer(Row::CopyKeys), OptionsUp::Transfer(Row::Paste)]);
        // a set loaded is Triangle's baseline; a change after it is put back
        let mut c = settings::client();
        c.chat_always = true;
        settings::set_client(c);
        o.battle = 7;
        w.loaded(&o);
        let mut c = settings::client();
        c.auto_loot = true;
        settings::set_client(c);
        while w.page != -1 {
            press(&mut w, &mut o, key::TRIANGLE, &mut cues, &mut ups);
        }
        press(&mut w, &mut o, key::TRIANGLE, &mut cues, &mut ups);
        assert!(ups.contains(&OptionsUp::Apply));
        assert_eq!((o.battle, settings::client().chat_always, settings::client().auto_loot), (7, true, false), "what was loaded stays, what came after does not");
        testing::reset(false);
    }

    /// Every Extended row is one item, and each category's rows are rows:
    /// two branches that took the same number for a row (Lighting's) fail
    /// here, where a second match arm would only warn.
    #[test]
    fn every_extended_row_has_its_own_item() {
        let mut items: Vec<i32> = EXTENDED_ITEMS.iter().map(|r| r.0).collect();
        items.sort_unstable();
        let n = items.len();
        items.dedup();
        assert_eq!(items.len(), n, "an item named twice in EXTENDED_ITEMS");
        for c in ALL_CATEGORIES.iter() {
            for i in c.items {
                assert!(EXTENDED_ITEMS.iter().any(|r| r.0 == *i), "{}'s item {i} has no row", c.name);
            }
        }
        let listed: Vec<i32> = ALL_CATEGORIES.iter().flat_map(|c| c.items.iter().copied()).collect();
        let mut once = listed.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), listed.len(), "an item on two pages");
    }

    /// Auto Save Options (a player's ticket 2002). Off (the control, the
    /// game's): Faction Messages (held) and Damage Numbers changed on Game's
    /// page, Triangle to the menu keeps nothing, Triangle there puts them
    /// back and nothing is written. Turned on on Other > General's page, the
    /// step back off that page keeps it at once; the same changes then kept
    /// by the step back off Game's page, Faction Messages taken as Save's Yes
    /// takes it; a step back with nothing changed writes nothing; Triangle on
    /// the menu saves ("Saving...", then applied) and puts nothing back.
    /// (Planted: `keep` returning at once, or the menu's Triangle putting
    /// them back with it on, fails it.)
    #[test]
    fn auto_save_options_keeps_changes_on_a_step_back() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{self, testing};
        testing::reset(false);
        let vui = vui();
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let mut ups = Vec::new();
        let mut press = |w: &mut WndOptions, o: &mut GameOptions, k: i32, ups: &mut Vec<OptionsUp>| {
            w.key(&vui, &mut NullRaster, o, k, 0, &mut Vec::new(), ups);
            w.draw(&vui, &mut NullRaster, o, ups);
        };
        let game_page = [key::CROSS, key::RIGHT, key::DOWN, key::DOWN, key::RIGHT];
        // off: the game's
        assert!(!settings::auto_save(), "off by default");
        w.open(&vui, &NullRaster, &o);
        for k in game_page {
            press(&mut w, &mut o, k, &mut ups);
        }
        assert_eq!((w.edit[0], o.no_damage), (0, 1), "Faction Messages held off, Damage Numbers off");
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        assert_eq!(w.page, -1, "the menu");
        assert_eq!(testing::kept("game.opt"), None, "nothing kept by the step back");
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        assert_eq!((o.no_faction, o.no_damage, w.save_count), (0, 0, 0), "put back, no save");
        assert_eq!(ups.last(), Some(&OptionsUp::Apply));
        assert_eq!(testing::kept("game.opt"), None, "nothing written");
        // turned on, by its row: kept by the step back off its page
        w.open(&vui, &NullRaster, &o);
        press(&mut w, &mut o, key::DOWN, &mut ups);
        press(&mut w, &mut o, key::DOWN, &mut ups);
        press(&mut w, &mut o, key::DOWN, &mut ups);
        press(&mut w, &mut o, key::CROSS, &mut ups);
        for k in path_to(&w, AUTO_SAVE) {
            press(&mut w, &mut o, k, &mut ups);
        }
        assert_eq!(w.item, AUTO_SAVE);
        press(&mut w, &mut o, key::RIGHT, &mut ups);
        assert!(settings::auto_save(), "on");
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        let kept = String::from_utf8(testing::kept("client.opt").expect("kept at the step back")).unwrap();
        assert!(kept.ends_with("auto_save_options=on\n"), "{kept}");
        assert_eq!((w.grp, w.cat), (top_folders().iter().position(|&f| f == "System"), None), "System's menu");
        for _ in 0..2 {
            press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        }
        assert_eq!((w.page, w.sel), (-1, 3), "the menu, on Extended");
        // Game's page: kept by the step back, the held setting taken
        for _ in 0..3 {
            press(&mut w, &mut o, key::UP, &mut ups);
        }
        // (the toggle's save wrote game.opt as well: Save Changes writes all three)
        testing::forget("game.opt");
        for k in game_page {
            press(&mut w, &mut o, k, &mut ups);
        }
        assert_eq!(testing::kept("game.opt"), None, "not yet: still on the page");
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        let game = GameOptions::from_card(&testing::kept("game.opt").expect("kept at the step back")).unwrap();
        assert_eq!((game.no_faction, game.no_damage), (1, 1), "both kept");
        assert_eq!(o.no_faction, 1, "Faction Messages taken as Save's Yes takes it");
        // a step back with nothing changed writes nothing
        testing::forget("game.opt");
        press(&mut w, &mut o, key::CROSS, &mut ups);
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        assert_eq!(testing::kept("game.opt"), None, "nothing changed, nothing written");
        // Triangle on the menu: saved as Save Changes' Yes, nothing put back
        ups.clear();
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        assert_eq!(w.save_count, 3, "Saving... (one frame drawn)");
        assert!(!w.message.visible, "no box");
        for _ in 0..3 {
            w.draw(&vui, &mut NullRaster, &o, &mut ups);
        }
        assert_eq!(ups.last(), Some(&OptionsUp::Apply));
        assert!(!ups.iter().any(|u| matches!(u, OptionsUp::Volume(..))), "nothing put back");
        assert_eq!((o.no_faction, o.no_damage), (1, 1), "as changed");
        let game = GameOptions::from_card(&testing::kept("game.opt").expect("saved")).unwrap();
        assert_eq!((game.no_faction, game.no_damage), (1, 1));
        assert!(settings::auto_save());
        testing::reset(false);
    }

    /// The volumes are kept the moment they change (the owner, 2026-11-17:
    /// "players turn off sound or turn it down and the sounds or music comes
    /// back"): with Auto Save off, the Sound page's Fx Volume to 0 and Music
    /// Volume to 30%, then Triangle out with no Save Changes: the device keeps
    /// them (no volume put back), the window's game.opt holds them for the
    /// next world entry and start, and the next open's Triangle keeps them.
    #[test]
    fn volumes_kept_without_save_changes() {
        use crate::pointer::testing::{NullRaster, vui};
        use crate::settings::{self, testing};
        testing::reset(false);
        let vui = vui();
        let mut o = GameOptions::default();
        let mut w = WndOptions::default();
        let mut ups = Vec::new();
        let press = |w: &mut WndOptions, o: &mut GameOptions, k: i32, ups: &mut Vec<OptionsUp>| {
            w.key(&vui, &mut NullRaster, o, k, 0, &mut Vec::new(), ups);
            w.draw(&vui, &mut NullRaster, o, ups);
        };
        assert!(!settings::auto_save());
        w.open(&vui, &NullRaster, &o);
        for k in [key::DOWN, key::DOWN, key::CROSS, key::DOWN] {
            press(&mut w, &mut o, k, &mut ups);
        }
        assert_eq!(w.item, 3, "Fx Volume");
        // nine tenths to 0.1, four finer steps to silence (`volume_step`)
        for _ in 0..13 {
            press(&mut w, &mut o, key::LEFT, &mut ups);
        }
        press(&mut w, &mut o, key::DOWN, &mut ups);
        assert_eq!(w.item, 4, "Music Volume");
        for _ in 0..7 {
            press(&mut w, &mut o, key::LEFT, &mut ups);
        }
        assert_eq!(o.fx_volume, F::ZERO, "0 is silent");
        let music = o.music_volume;
        assert!((music.0 - 0.3).abs() < 1e-5, "{music:?}");
        assert_eq!(ups.iter().filter(|u| matches!(u, OptionsUp::Volume(0, _))).last(), Some(&OptionsUp::Volume(0, F::ZERO)));
        assert_eq!(ups.last(), Some(&OptionsUp::Volume(1, music)));
        let kept = GameOptions::from_card(&testing::kept("game.opt").expect("kept at the change")).unwrap();
        assert_eq!((kept.fx_volume, kept.music_volume), (F::ZERO, music));
        assert_eq!(settings::game_options().fx_volume, F::ZERO, "what the next world entry reads");
        // Triangle to the menu and out: no Save Changes, nothing louder put back
        ups.clear();
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        assert_eq!(ups.last(), Some(&OptionsUp::Apply));
        assert_eq!((o.fx_volume, o.music_volume), (F::ZERO, music), "as turned down");
        assert!(ups.iter().all(|u| !matches!(u, OptionsUp::Volume(..)) || *u == OptionsUp::Volume(0, F::ZERO) || *u == OptionsUp::Volume(1, music)), "{ups:?}");
        // a new run: the options read back as kept; another open and Triangle keeps them
        let mut o = settings::game_options();
        assert_eq!((o.fx_volume, o.music_volume), (F::ZERO, music));
        w.open(&vui, &NullRaster, &o);
        ups.clear();
        press(&mut w, &mut o, key::TRIANGLE, &mut ups);
        assert_eq!((o.fx_volume, o.music_volume), (F::ZERO, music));
        // the other settings' unsaved changes stay unsaved
        assert_eq!(GameOptions::from_card(&testing::kept("game.opt").unwrap()).unwrap().no_damage, GameOptions::default().no_damage);
        testing::reset(false);
    }

    /// World Distance's row: Retail, 1.5x, 2x, 3x round and back (2x the most
    /// in a page and on a phone); a value off the steps steps from Retail.
    /// The control: a step back from Retail is the farthest.
    #[test]
    fn world_distance_steps_round() {
        let most = crate::settings::world_distance_most();
        let mut v = 100u16;
        let mut seen = vec![v];
        loop {
            v = world_distance_step(v, 1);
            if v == 100 {
                break;
            }
            seen.push(v);
        }
        let want: Vec<u16> = [100u16, 150, 200, 300].into_iter().filter(|&x| x <= most).collect();
        assert_eq!(seen, want);
        assert_eq!(world_distance_step(100, -1), most, "the control: back from Retail");
        assert_eq!(world_distance_step(150, -1), 100);
        assert_eq!(world_distance_step(123, 1), 150, "off the steps: from Retail");
        assert_eq!(want.iter().map(|&x| world_distance_name(x)).collect::<Vec<_>>(), ["Retail", "1.5x", "2x", "3x"][..want.len()].to_vec());
    }

    /// Foliage Distance's row: Retail, 1.5x, 2x, 3x round and back (2x the
    /// most in a page and on a phone); a value off the steps steps from
    /// Retail. The control: a step back from Retail is the farthest.
    #[test]
    fn foliage_distance_steps_round() {
        let most = crate::settings::foliage_distance_most();
        let mut v = 100u16;
        let mut seen = vec![v];
        loop {
            v = foliage_distance_step(v, 1);
            if v == 100 {
                break;
            }
            seen.push(v);
        }
        let want: Vec<u16> = [100u16, 150, 200, 300].into_iter().filter(|&x| x <= most).collect();
        assert_eq!(seen, want);
        assert_eq!(foliage_distance_step(100, -1), most, "the control: back from Retail");
        assert_eq!(foliage_distance_step(150, -1), 100);
        assert_eq!(foliage_distance_step(123, 1), 150, "off the steps: from Retail");
        assert_eq!(want.iter().map(|&x| foliage_distance_name(x)).collect::<Vec<_>>(), ["Retail", "1.5x", "2x", "3x"][..want.len()].to_vec());
    }
}
